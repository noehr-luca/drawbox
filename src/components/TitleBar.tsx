// Frameless window title bar: sidebar toggle, tabs, `+`, window controls.
// Empty space is a drag region (data-tauri-drag-region).
import { getCurrentWindow } from "@tauri-apps/api/window";
import { displayName } from "../api";
import { Icon } from "./icons";

export type Tab = { id: string; path: string; kind?: "settings" };

type Props = {
  tabs: Tab[];
  activeId: string | null;
  dirty: Set<string>;
  showWindowControls: boolean;
  /** No tabs or sidebar toggle (first-run screen). */
  minimal?: boolean;
  onActivate: (id: string) => void;
  onClose: (id: string) => void;
  onNew: () => void;
  onToggleSidebar: () => void;
};

export function TitleBar(props: Props) {
  const win = getCurrentWindow();
  return (
    <header
      className="titlebar"
      data-tauri-drag-region
      onDoubleClick={(e) => {
        if (props.showWindowControls && e.target === e.currentTarget) void win.toggleMaximize();
      }}
    >
      {!props.minimal && (
        <button className="icon-button sidebar-toggle" data-tooltip="Toggle sidebar" onClick={props.onToggleSidebar}>
          <Icon.Sidebar />
        </button>
      )}
      <nav className="tabs" role="tablist" data-tauri-drag-region>
        {props.tabs.map((t) => (
          <div
            key={t.id}
            role="tab"
            aria-selected={t.id === props.activeId}
            className={`tab ${t.id === props.activeId ? "active" : ""} ${t.kind === "settings" ? "tab-settings" : ""}`}
            data-tooltip={t.kind === "settings" ? undefined : t.path}
            onMouseDown={(e) => {
              if (e.button === 1) {
                e.preventDefault();
                props.onClose(t.id);
              } else if (e.button === 0) {
                props.onActivate(t.id);
              }
            }}
          >
            {t.kind === "settings" && <Icon.Settings width={13} height={13} className="tab-icon" />}
            <span className="tab-name">{t.kind === "settings" ? "Settings" : displayName(t.path)}</span>
            <button
              className={`tab-close ${props.dirty.has(t.id) ? "dirty" : ""}`}
              data-tooltip="Close"
              onMouseDown={(e) => e.stopPropagation()}
              onClick={() => props.onClose(t.id)}
            >
              <Icon.Close width={12} height={12} />
            </button>
          </div>
        ))}
        {!props.minimal && (
          <button className="icon-button new-tab" data-tooltip="New drawing" onClick={props.onNew}>
            <Icon.Plus />
          </button>
        )}
      </nav>
      {props.showWindowControls && (
        <div className="window-controls">
          <button data-tooltip="Minimise" aria-label="Minimise" onClick={() => void win.minimize()}>
            <Icon.Minimize />
          </button>
          <button data-tooltip="Maximise" aria-label="Maximise" onClick={() => void win.toggleMaximize()}>
            <Icon.Maximize width={14} height={14} />
          </button>
          <button className="close" data-tooltip="Close window" aria-label="Close window" onClick={() => void win.close()}>
            <Icon.Close />
          </button>
        </div>
      )}
    </header>
  );
}
