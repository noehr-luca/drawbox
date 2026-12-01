// First run: pick a theme and a workspace folder. Both have defaults
// (Graphite, and <Documents>/<App name>), so "Get started" works right away.
import { useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { errorText } from "../api";
import { usePrefs } from "../prefs";
import { BUILTIN_PRESETS } from "../theme";
import { Icon } from "./icons";
import { ThemePreview } from "./settings/Appearance";

type Props = {
  appName: string;
  defaultWorkspace: string | null;
  onDone: (workspace: string) => Promise<void>;
};

export async function pickFolder(title: string, defaultPath?: string): Promise<string | null> {
  const picked = await open({ directory: true, multiple: false, title, defaultPath });
  return typeof picked === "string" ? picked : null;
}

export function Setup({ appName, defaultWorkspace, onDone }: Props) {
  const { prefs, update } = usePrefs();
  const [folder, setFolder] = useState(defaultWorkspace ?? "");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const choose = async () => {
    try {
      const path = await pickFolder("Choose or create a workspace folder", folder || undefined);
      if (path) setFolder(path);
    } catch (e) {
      setError(errorText(e));
    }
  };

  const start = async () => {
    if (!folder) {
      setError("Choose a workspace folder first.");
      return;
    }
    setBusy(true);
    setError(null);
    try {
      await onDone(folder);
    } catch (e) {
      setError(errorText(e));
      setBusy(false);
    }
  };

  return (
    <div className="welcome" data-tauri-drag-region>
      <div className="welcome-card setup-card">
        <h1>Welcome to {appName}</h1>
        <p>
          Your drawings are plain <code>.excalidraw</code> files in a folder, compatible with excalidraw.com. Everything
          below can be changed later in Settings.
        </p>

        <h2 className="setup-heading">Theme</h2>
        <div className="preset-grid setup-presets" role="radiogroup" aria-label="Theme">
          {BUILTIN_PRESETS.map((p) => {
            const selected = prefs.theme.preset === p.id;
            return (
              <div key={p.id} className={`preset-card ${selected ? "selected" : ""}`}>
                <button
                  className="preset-select"
                  role="radio"
                  aria-checked={selected}
                  onClick={() => update((x) => ({ ...x, theme: { preset: p.id, base: p.id, colors: { ...p.colors } } }))}
                >
                  <ThemePreview c={p.colors} />
                  <span className="preset-name">
                    {selected && <Icon.Check width={13} height={13} />}
                    {p.name}
                  </span>
                </button>
              </div>
            );
          })}
        </div>

        <h2 className="setup-heading">Workspace folder</h2>
        <div className="setup-folder">
          <code className="setup-path" data-tooltip={folder}>
            {folder || "No folder chosen"}
          </code>
          <button className="secondary-button" onClick={() => void choose()} disabled={busy}>
            Change…
          </button>
        </div>
        <p className="setup-hint">The folder is created if it doesn’t exist. Existing drawings in it are kept.</p>

        <div className="setup-actions">
          <button className="primary-button" onClick={() => void start()} disabled={busy || !folder}>
            Get started
          </button>
        </div>
        {error && <p className="welcome-error">{error}</p>}
      </div>
    </div>
  );
}
