#!/bin/sh
# Install the release build for the current user, so the app shows up in the
# application launcher. No root needed.
#
#   scripts/install-local.sh            install (after `npm run tauri build`)
#   scripts/install-local.sh uninstall  remove it again (your drawings stay)
#
# Puts:
#   ~/.local/bin/<name>                                  the app
#   ~/.local/bin/drawing-mcp                             the MCP server
#   ~/.local/share/applications/<name>.desktop           launcher entry
#   ~/.local/share/icons/hicolor/<size>/apps/<name>.png  icons
# where <name> is productName from src-tauri/tauri.conf.json, lowercased.
# On Wayland the window's app id is the binary name, so it matches the
# .desktop file and the dock shows the right icon.
set -eu

ROOT=$(cd "$(dirname "$0")/.." && pwd)
CONF="$ROOT/src-tauri/tauri.conf.json"
PRODUCT=$(node -p "require('$CONF').productName")
VERSION=$(node -p "require('$CONF').version")
NAME=$(printf '%s' "$PRODUCT" | tr '[:upper:]' '[:lower:]' | tr -c 'a-z0-9-\n' '-')

BIN_DIR="${XDG_BIN_HOME:-$HOME/.local/bin}"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}"
APP_DIR="$DATA_DIR/applications"
ICON_DIR="$DATA_DIR/icons/hicolor"
DESKTOP="$APP_DIR/$NAME.desktop"

refresh() {
  command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$APP_DIR" 2>/dev/null || true
  command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -f -t "$ICON_DIR" 2>/dev/null || true
}

if [ "${1:-install}" = "uninstall" ]; then
  rm -f "$BIN_DIR/$NAME" "$BIN_DIR/drawing-mcp" "$DESKTOP"
  for size in 32x32 64x64 128x128 256x256 512x512; do
    rm -f "$ICON_DIR/$size/apps/$NAME.png"
  done
  rm -f "$ICON_DIR/scalable/apps/$NAME.svg"
  refresh
  echo "Removed $PRODUCT. Your drawings and settings are untouched."
  exit 0
fi

APP_BIN="$ROOT/target/release/drawing-app"
MCP_BIN="$ROOT/target/release/drawing-mcp"
if [ ! -x "$APP_BIN" ]; then
  echo "No release build at $APP_BIN. Run: npm run tauri build" >&2
  exit 1
fi

mkdir -p "$BIN_DIR" "$APP_DIR"
install -m 755 "$APP_BIN" "$BIN_DIR/$NAME"
if [ -x "$MCP_BIN" ]; then
  install -m 755 "$MCP_BIN" "$BIN_DIR/drawing-mcp"
fi

ICONS="$ROOT/src-tauri/icons"
install -Dm 644 "$ICONS/32x32.png" "$ICON_DIR/32x32/apps/$NAME.png"
install -Dm 644 "$ICONS/64x64.png" "$ICON_DIR/64x64/apps/$NAME.png"
install -Dm 644 "$ICONS/128x128.png" "$ICON_DIR/128x128/apps/$NAME.png"
install -Dm 644 "$ICONS/128x128@2x.png" "$ICON_DIR/256x256/apps/$NAME.png"
install -Dm 644 "$ICONS/icon.png" "$ICON_DIR/512x512/apps/$NAME.png"
install -Dm 644 "$ICONS/icon.svg" "$ICON_DIR/scalable/apps/$NAME.svg"

cat > "$DESKTOP" <<EOF
[Desktop Entry]
Type=Application
Version=1.0
Name=$PRODUCT
GenericName=Drawing Workspace
Comment=Local-first Excalidraw workspace
Exec="$BIN_DIR/$NAME"
Icon=$NAME
Terminal=false
Categories=Graphics;2DGraphics;VectorGraphics;
Keywords=excalidraw;draw;diagram;whiteboard;sketch;
StartupNotify=true
StartupWMClass=$NAME
X-AppVersion=$VERSION
EOF
chmod 644 "$DESKTOP"
refresh

echo "Installed $PRODUCT $VERSION:"
echo "  app:      $BIN_DIR/$NAME"
[ -x "$MCP_BIN" ] && echo "  MCP:      $BIN_DIR/drawing-mcp"
echo "  launcher: $DESKTOP"
