import { useEffect, useMemo, useState } from "react";
import { usePrefs } from "../../prefs";
import {
  type ActionId,
  APP_ACTIONS,
  type Conflict,
  EXCALIDRAW_SHORTCUTS,
  eventToShortcut,
  findConflict,
  recording,
  shortcutParts,
  validateShortcut,
} from "../../shortcuts";
import { Icon } from "../icons";

export function KeyCaps({ keys }: { keys: string }) {
  if (!keys) return <span className="not-assigned">Not assigned</span>;
  return (
    <span className="keycaps">
      {shortcutParts(keys).map((k, i) => (
        <kbd key={i}>{k}</kbd>
      ))}
    </span>
  );
}

type Pending = { action: ActionId; keys: string; conflict: Conflict & { kind: "app" } };

export function ShortcutsPanel() {
  const { prefs, update, shortcuts } = usePrefs();
  const [query, setQuery] = useState("");
  const [recordingId, setRecordingId] = useState<ActionId | null>(null);
  const [error, setError] = useState<{ action: ActionId; text: string } | null>(null);
  const [pending, setPending] = useState<Pending | null>(null);

  const assign = (action: ActionId, keys: string, unassign?: ActionId) =>
    update((p) => {
      const next = { ...p.shortcuts, [action]: keys };
      if (unassign) next[unassign] = "";
      return { ...p, shortcuts: next };
    });

  const reset = (action: ActionId) =>
    update((p) => {
      const next = { ...p.shortcuts };
      delete next[action];
      return { ...p, shortcuts: next };
    });

  // While recording, capture the next key combination (before the app's own
  // shortcut handler, which is suspended via `recording.active`).
  useEffect(() => {
    if (!recordingId) return;
    recording.active = true;
    const onKey = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.key === "Escape" && !e.ctrlKey && !e.altKey && !e.shiftKey) {
        setRecordingId(null);
        return;
      }
      if ((e.key === "Backspace" || e.key === "Delete") && !e.ctrlKey && !e.altKey && !e.shiftKey) {
        assign(recordingId, "");
        setRecordingId(null);
        return;
      }
      const keys = eventToShortcut(e);
      if (!keys) return; // modifier only: keep waiting
      const invalid = validateShortcut(keys);
      if (invalid) {
        setError({ action: recordingId, text: `${keys}: ${invalid}` });
        return;
      }
      const conflict = findConflict(keys, shortcuts, recordingId);
      setRecordingId(null);
      if (!conflict) {
        setError(null);
        assign(recordingId, keys);
      } else if (conflict.kind === "excalidraw") {
        setError({ action: recordingId, text: `${keys} is used by Excalidraw for “${conflict.label}”.` });
      } else {
        setPending({ action: recordingId, keys, conflict });
      }
    };
    const stop = () => setRecordingId(null);
    window.addEventListener("keydown", onKey, true);
    window.addEventListener("blur", stop);
    return () => {
      recording.active = false;
      window.removeEventListener("keydown", onKey, true);
      window.removeEventListener("blur", stop);
    };
    // assign/shortcuts are read at key time
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [recordingId, shortcuts]);

  const q = query.trim().toLowerCase();
  const matches = (label: string, keys: string[]) =>
    !q || label.toLowerCase().includes(q) || keys.some((k) => k.toLowerCase().includes(q));

  const appGroups = useMemo(() => [...new Set(APP_ACTIONS.map((a) => a.category))], []);
  const exGroups = useMemo(() => [...new Set(EXCALIDRAW_SHORTCUTS.map((s) => s.category))], []);
  const customized = APP_ACTIONS.some((a) => prefs.shortcuts[a.id] !== undefined);
  let shown = 0;

  return (
    <div className="settings-section">
      <header className="settings-header">
        <h1>Shortcuts</h1>
        <p>
          Reassign the app’s shortcuts by recording a new key combination. Excalidraw’s drawing shortcuts are built in;
          they’re listed for reference and custom shortcuts can’t take them over.
        </p>
      </header>

      <div className="settings-toolbar">
        <div className="search-field">
          <Icon.Search width={15} height={15} />
          <input
            placeholder="Search shortcuts…"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            aria-label="Search shortcuts"
          />
        </div>
        <button
          className="secondary-button"
          disabled={!customized}
          onClick={() => {
            update((p) => ({ ...p, shortcuts: {} }));
            setError(null);
            setPending(null);
          }}
        >
          <Icon.Reset width={14} height={14} /> Reset all
        </button>
      </div>

      {appGroups.map((g) => {
        const rows = APP_ACTIONS.filter((a) => a.category === g && matches(a.label, [shortcuts[a.id]]));
        if (rows.length === 0) return null;
        shown += rows.length;
        return (
          <section className="settings-group" key={g}>
            <h2>{g}</h2>
            {rows.map((a) => {
              const isRecording = recordingId === a.id;
              const isDefault = prefs.shortcuts[a.id] === undefined;
              return (
                <div key={a.id} className={`shortcut-row ${isRecording ? "recording" : ""}`}>
                  <div className="setting-label">
                    <span>{a.label}</span>
                    {!isDefault && <small>Default: {a.defaultKeys}</small>}
                    {error?.action === a.id && <small className="field-error">{error.text}</small>}
                    {pending?.action === a.id && (
                      <small className="field-warning">
                        {pending.keys} is assigned to “{pending.conflict.action.label}”.{" "}
                        <button
                          className="link-button"
                          onClick={() => {
                            assign(a.id, pending.keys, pending.conflict.action.id);
                            setPending(null);
                          }}
                        >
                          Use it here instead
                        </button>{" "}
                        ·{" "}
                        <button className="link-button" onClick={() => setPending(null)}>
                          Keep current
                        </button>
                      </small>
                    )}
                  </div>
                  <button
                    className={`shortcut-field ${isRecording ? "recording" : ""}`}
                    onClick={() => {
                      setError(null);
                      setPending(null);
                      setRecordingId(isRecording ? null : a.id);
                    }}
                    data-tooltip={isRecording ? undefined : "Click, then press the new shortcut"}
                  >
                    {isRecording ? (
                      <span className="recording-hint">Press keys… Esc cancels, Backspace clears</span>
                    ) : (
                      <KeyCaps keys={shortcuts[a.id]} />
                    )}
                  </button>
                  <button
                    className="icon-button small"
                    disabled={isDefault}
                    data-tooltip={isDefault ? "Default" : `Reset to ${a.defaultKeys}`}
                    aria-label={`Reset ${a.label}`}
                    onClick={() => {
                      reset(a.id);
                      setError(null);
                    }}
                  >
                    <Icon.Reset width={14} height={14} />
                  </button>
                </div>
              );
            })}
          </section>
        );
      })}

      {exGroups.map((g) => {
        const rows = EXCALIDRAW_SHORTCUTS.filter((s) => s.category === g && matches(s.label, s.keys));
        if (rows.length === 0) return null;
        shown += rows.length;
        return (
          <section className="settings-group" key={g}>
            <h2>
              Excalidraw · {g}
              <span className="group-badge">
                <Icon.Lock width={11} height={11} /> built in
              </span>
            </h2>
            {rows.map((s) => (
              <div key={s.label} className="shortcut-row readonly">
                <div className="setting-label">
                  <span>{s.label}</span>
                </div>
                <div className="shortcut-alternatives">
                  {s.keys.map((k, i) => (
                    <span key={k} className="shortcut-alt">
                      {i > 0 && <span className="or">or</span>}
                      <KeyCaps keys={k} />
                    </span>
                  ))}
                </div>
              </div>
            ))}
          </section>
        );
      })}

      {shown === 0 && <p className="settings-empty">No shortcuts match “{query}”.</p>}
    </div>
  );
}
