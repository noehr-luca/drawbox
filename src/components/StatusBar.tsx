import type { SaveState } from "./Editor";
import { Icon } from "./icons";

type Props = {
  status: SaveState | null;
  zoom: number | null;
  onZoomOut: () => void;
  onZoomIn: () => void;
  onZoomReset: () => void;
  onFit: () => void;
};

const LABEL: Record<SaveState["kind"], string> = {
  saved: "Saved",
  dirty: "Unsaved changes",
  saving: "Saving…",
  error: "Error",
  loading: "Opening…",
};

export function StatusBar({ status, zoom, onZoomOut, onZoomIn, onZoomReset, onFit }: Props) {
  return (
    <footer className="statusbar">
      <div className={`save-state ${status?.kind ?? ""}`} data-tooltip={status?.message}>
        {status && (
          <>
            {status.kind === "error" ? <Icon.Alert width={14} height={14} /> : <Icon.Check width={14} height={14} />}
            <span>{status.kind === "error" && status.message ? `Error: ${status.message}` : LABEL[status.kind]}</span>
          </>
        )}
      </div>
      {zoom !== null && (
        <div className="zoom-controls">
          <button data-tooltip="Zoom out" onClick={onZoomOut}>
            −
          </button>
          <button className="zoom-value" data-tooltip="Reset to 100%" onClick={onZoomReset}>
            {Math.round(zoom * 100)}%
          </button>
          <button data-tooltip="Zoom in" onClick={onZoomIn}>
            +
          </button>
          <button data-tooltip="Fit to content" onClick={onFit}>
            <Icon.Fit width={14} height={14} />
          </button>
        </div>
      )}
    </footer>
  );
}
