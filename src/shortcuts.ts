// App shortcuts (reassignable) and Excalidraw's own shortcuts (fixed, shown
// for reference and used to keep custom shortcuts from colliding with them).
//
// A shortcut is a string like "Ctrl+Shift+P": modifiers in the order
// Ctrl, Alt, Shift, then a key name. Keys come from KeyboardEvent.code so they
// don't depend on Shift ("Ctrl+Shift+1", not "Ctrl+!"). Ctrl also matches Cmd.

export type ActionId =
  | "search"
  | "newDrawing"
  | "closeTab"
  | "nextTab"
  | "prevTab"
  | "toggleSidebar"
  | "saveNow"
  | "openSettings";

export type AppAction = { id: ActionId; label: string; category: string; defaultKeys: string };

export const APP_ACTIONS: AppAction[] = [
  { id: "search", label: "Quick search", category: "Workspace", defaultKeys: "Ctrl+P" },
  { id: "newDrawing", label: "New drawing", category: "Workspace", defaultKeys: "Ctrl+N" },
  { id: "toggleSidebar", label: "Toggle sidebar", category: "Workspace", defaultKeys: "Ctrl+B" },
  { id: "openSettings", label: "Open settings", category: "Workspace", defaultKeys: "Ctrl+," },
  { id: "saveNow", label: "Save now", category: "Workspace", defaultKeys: "Ctrl+S" },
  { id: "closeTab", label: "Close tab", category: "Tabs", defaultKeys: "Ctrl+W" },
  { id: "nextTab", label: "Next tab", category: "Tabs", defaultKeys: "Ctrl+Tab" },
  { id: "prevTab", label: "Previous tab", category: "Tabs", defaultKeys: "Ctrl+Shift+Tab" },
];

export type ExcalidrawShortcut = { label: string; keys: string[]; category: string };

/** Excalidraw 0.18.1's bindings (from its shortcut map and key handlers).
 * Ctrl+S and Ctrl+O are left out: this app removed save/open and owns Ctrl+S. */
export const EXCALIDRAW_SHORTCUTS: ExcalidrawShortcut[] = [
  { category: "Tools", label: "Hand (panning)", keys: ["H"] },
  { category: "Tools", label: "Selection", keys: ["V", "1"] },
  { category: "Tools", label: "Rectangle", keys: ["R", "2"] },
  { category: "Tools", label: "Diamond", keys: ["D", "3"] },
  { category: "Tools", label: "Ellipse", keys: ["O", "4"] },
  { category: "Tools", label: "Arrow", keys: ["A", "5"] },
  { category: "Tools", label: "Line", keys: ["L", "6"] },
  { category: "Tools", label: "Draw", keys: ["P", "7"] },
  { category: "Tools", label: "Text", keys: ["T", "8"] },
  { category: "Tools", label: "Insert image", keys: ["9"] },
  { category: "Tools", label: "Eraser", keys: ["E", "0"] },
  { category: "Tools", label: "Frame", keys: ["F"] },
  { category: "Tools", label: "Laser pointer", keys: ["K"] },
  { category: "Tools", label: "Pick colour from canvas", keys: ["I", "Shift+S", "Shift+G"] },
  { category: "Editing", label: "Undo", keys: ["Ctrl+Z"] },
  { category: "Editing", label: "Redo", keys: ["Ctrl+Shift+Z", "Ctrl+Y"] },
  { category: "Editing", label: "Cut", keys: ["Ctrl+X"] },
  { category: "Editing", label: "Copy", keys: ["Ctrl+C"] },
  { category: "Editing", label: "Paste", keys: ["Ctrl+V"] },
  { category: "Editing", label: "Paste as plain text", keys: ["Ctrl+Shift+V"] },
  { category: "Editing", label: "Copy styles", keys: ["Ctrl+Alt+C"] },
  { category: "Editing", label: "Paste styles", keys: ["Ctrl+Alt+V"] },
  { category: "Editing", label: "Copy to clipboard as PNG", keys: ["Alt+Shift+C"] },
  { category: "Editing", label: "Select all", keys: ["Ctrl+A"] },
  { category: "Editing", label: "Duplicate", keys: ["Ctrl+D"] },
  { category: "Editing", label: "Delete", keys: ["Delete"] },
  { category: "Editing", label: "Group selection", keys: ["Ctrl+G"] },
  { category: "Editing", label: "Ungroup", keys: ["Ctrl+Shift+G"] },
  { category: "Editing", label: "Lock / unlock", keys: ["Ctrl+Shift+L"] },
  { category: "Editing", label: "Add / edit link", keys: ["Ctrl+K"] },
  { category: "Editing", label: "Send backward", keys: ["Ctrl+["] },
  { category: "Editing", label: "Bring forward", keys: ["Ctrl+]"] },
  { category: "Editing", label: "Send to back", keys: ["Ctrl+Shift+["] },
  { category: "Editing", label: "Bring to front", keys: ["Ctrl+Shift+]"] },
  { category: "Editing", label: "Flip horizontal", keys: ["Shift+H", "Alt+H"] },
  { category: "Editing", label: "Flip vertical", keys: ["Shift+V", "Alt+V"] },
  { category: "Editing", label: "Decrease / increase font size", keys: ["Ctrl+Shift+,", "Ctrl+Shift+."] },
  { category: "Editing", label: "Align", keys: ["Ctrl+Shift+Up", "Ctrl+Shift+Down", "Ctrl+Shift+Left", "Ctrl+Shift+Right"] },
  { category: "Editing", label: "Create flowchart node", keys: ["Ctrl+Up", "Ctrl+Down", "Ctrl+Left", "Ctrl+Right"] },
  { category: "Editing", label: "Navigate flowchart", keys: ["Alt+Up", "Alt+Down", "Alt+Left", "Alt+Right"] },
  { category: "Editing", label: "Edit line / arrow points", keys: ["Ctrl+Enter"] },
  { category: "Editing", label: "Reset the canvas", keys: ["Ctrl+Delete"] },
  { category: "View", label: "Zoom in", keys: ["Ctrl+="] },
  { category: "View", label: "Zoom out", keys: ["Ctrl+-"] },
  { category: "View", label: "Reset zoom", keys: ["Ctrl+0"] },
  { category: "View", label: "Zoom to fit all", keys: ["Shift+1"] },
  { category: "View", label: "Zoom to selection", keys: ["Shift+2", "Shift+3"] },
  { category: "View", label: "Toggle grid", keys: ["Ctrl+'"] },
  { category: "View", label: "Zen mode", keys: ["Alt+Z"] },
  { category: "View", label: "View mode", keys: ["Alt+R"] },
  { category: "View", label: "Object snapping", keys: ["Alt+S"] },
  { category: "View", label: "Stats", keys: ["Alt+/"] },
  { category: "View", label: "Dark canvas", keys: ["Alt+Shift+D"] },
  { category: "View", label: "Find on canvas", keys: ["Ctrl+F"] },
  { category: "View", label: "Command palette", keys: ["Ctrl+/", "Ctrl+Shift+P"] },
  { category: "View", label: "Export image", keys: ["Ctrl+Shift+E"] },
  { category: "View", label: "Help", keys: ["Shift+/"] },
];

const CODE_KEYS: Record<string, string> = {
  Comma: ",",
  Period: ".",
  Slash: "/",
  Backslash: "\\",
  Semicolon: ";",
  Quote: "'",
  BracketLeft: "[",
  BracketRight: "]",
  Minus: "-",
  Equal: "=",
  Backquote: "`",
  Space: "Space",
  Tab: "Tab",
  Enter: "Enter",
  NumpadEnter: "Enter",
  Escape: "Escape",
  Backspace: "Backspace",
  Delete: "Delete",
  Insert: "Insert",
  Home: "Home",
  End: "End",
  PageUp: "PageUp",
  PageDown: "PageDown",
  ArrowUp: "Up",
  ArrowDown: "Down",
  ArrowLeft: "Left",
  ArrowRight: "Right",
};

function keyFromCode(code: string): string | null {
  if (/^Key[A-Z]$/.test(code)) return code.slice(3);
  if (/^Digit[0-9]$/.test(code)) return code.slice(5);
  if (/^Numpad[0-9]$/.test(code)) return code.slice(6);
  if (/^F([1-9]|1[0-9]|2[0-4])$/.test(code)) return code;
  return CODE_KEYS[code] ?? null;
}

const MODIFIER_CODES = /^(Control|Shift|Alt|Meta|OS)(Left|Right)?$/;

/** The shortcut string for a key event, or null for modifier-only presses. */
export function eventToShortcut(e: KeyboardEvent): string | null {
  if (MODIFIER_CODES.test(e.code) || ["Control", "Shift", "Alt", "Meta"].includes(e.key)) return null;
  const key = keyFromCode(e.code);
  if (!key) return null;
  const parts: string[] = [];
  if (e.ctrlKey || e.metaKey) parts.push("Ctrl");
  if (e.altKey) parts.push("Alt");
  if (e.shiftKey) parts.push("Shift");
  parts.push(key);
  return parts.join("+");
}

/** Canonical form, so "shift+ctrl+p" and "Ctrl+Shift+P" compare equal. */
export function normalizeShortcut(s: string): string {
  const parts = s.split("+").filter(Boolean);
  // A trailing "+" key (e.g. "Ctrl++") becomes "=", which is how it's typed.
  if (s.endsWith("++")) parts.push("=");
  const mods = new Set(parts.slice(0, -1).map((p) => p.toLowerCase()));
  const key = parts[parts.length - 1] ?? "";
  const out: string[] = [];
  if (mods.has("ctrl") || mods.has("cmd") || mods.has("ctrlorcmd")) out.push("Ctrl");
  if (mods.has("alt")) out.push("Alt");
  if (mods.has("shift")) out.push("Shift");
  out.push(key.length === 1 ? key.toUpperCase() : key);
  return out.join("+");
}

/** Shortcuts must use Ctrl or Alt (or be a function key) so they never
 * swallow plain typing or Excalidraw's single-key tool shortcuts. */
export function validateShortcut(s: string): string | null {
  const parts = s.split("+");
  const key = parts[parts.length - 1];
  const hasCtrlOrAlt = parts.includes("Ctrl") || parts.includes("Alt");
  if (!hasCtrlOrAlt && !/^F\d+$/.test(key)) return "Use Ctrl or Alt with the key (or a function key)";
  if (key === "Escape") return "Escape is reserved for closing dialogs";
  return null;
}

export type Shortcuts = Record<ActionId, string>;

export function defaultShortcuts(): Shortcuts {
  return Object.fromEntries(APP_ACTIONS.map((a) => [a.id, a.defaultKeys])) as Shortcuts;
}

/** Effective shortcuts: defaults with user overrides ("" = unassigned). */
export function resolveShortcuts(overrides: Partial<Record<ActionId, string>>): Shortcuts {
  const s = defaultShortcuts();
  for (const a of APP_ACTIONS) {
    const o = overrides[a.id];
    if (o !== undefined) s[a.id] = o;
  }
  return s;
}

export type Conflict = { kind: "app"; action: AppAction } | { kind: "excalidraw"; label: string };

export function findConflict(keys: string, current: Shortcuts, except: ActionId): Conflict | null {
  const k = normalizeShortcut(keys);
  for (const a of APP_ACTIONS) {
    if (a.id !== except && current[a.id] && normalizeShortcut(current[a.id]) === k) return { kind: "app", action: a };
  }
  for (const x of EXCALIDRAW_SHORTCUTS) {
    if (x.keys.some((xk) => normalizeShortcut(xk) === k)) return { kind: "excalidraw", label: x.label };
  }
  return null;
}

export function matchAction(e: KeyboardEvent, current: Shortcuts): ActionId | null {
  const s = eventToShortcut(e);
  if (!s) return null;
  for (const a of APP_ACTIONS) {
    if (current[a.id] && normalizeShortcut(current[a.id]) === s) return a.id;
  }
  return null;
}

/** Split for display as key caps. */
export function shortcutParts(s: string): string[] {
  if (!s) return [];
  const parts = s.split("+");
  if (s.endsWith("++")) return [...parts.filter(Boolean), "+"];
  return parts;
}

/** While a shortcut field is recording, app shortcuts are suspended. */
export const recording = { active: false };
