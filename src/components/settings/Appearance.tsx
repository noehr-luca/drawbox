import { useCallback, useEffect, useRef, useState } from "react";
import { findPreset, type Prefs, usePrefs } from "../../prefs";
import {
  BUILTIN_PRESETS,
  type CanvasMode,
  type ColorKey,
  COLOR_FIELDS,
  DEFAULT_PRESET,
  normalizeHex,
  type ThemeColors,
} from "../../theme";
import { Icon } from "../icons";
import { ColorPicker } from "./ColorPicker";

/** Roughly how Excalidraw's dark mode shows a canvas colour
 * (it renders with `filter: invert(93%) hue-rotate(180deg)`). */
function darkCanvas(hex: string): string {
  const n = normalizeHex(hex) ?? "#ffffff";
  const ch = [1, 3, 5].map((i) => parseInt(n.slice(i, i + 2), 16));
  const inv = ch.map((v) => Math.round(v * 0.07 + (255 - v) * 0.93));
  return `#${inv.map((v) => v.toString(16).padStart(2, "0")).join("")}`;
}

/** A miniature of the app window in the given colours. */
export function ThemePreview({ c }: { c: ThemeColors }) {
  const canvas = c.canvasMode === "dark" ? darkCanvas(c.canvasBg) : c.canvasBg;
  const ink = c.canvasMode === "dark" ? "#d8d8d8" : "#1e1e1e";
  return (
    <div className="tp" style={{ background: c.appBg, borderColor: c.border }} aria-hidden>
      <div className="tp-header" style={{ background: c.headerBg, borderColor: c.border }}>
        <span className="tp-tab tp-tab-active" style={{ background: c.sidebarBg, boxShadow: `inset 0 2px 0 ${c.accent}` }} />
        <span className="tp-tab" style={{ background: c.hover }} />
      </div>
      <div className="tp-body">
        <div className="tp-sidebar" style={{ background: c.sidebarBg, borderColor: c.border }}>
          <span className="tp-line" style={{ background: c.textMuted, width: "70%" }} />
          <span className="tp-row" style={{ background: c.selection }}>
            <span className="tp-line" style={{ background: c.text, width: "60%", opacity: 0.9 }} />
          </span>
          <span className="tp-line" style={{ background: c.textMuted, width: "55%" }} />
          <span className="tp-line" style={{ background: c.textMuted, width: "65%" }} />
        </div>
        <div className="tp-canvas" style={{ background: canvas }}>
          <span className="tp-shape" style={{ borderColor: ink, background: "#a5d8ff" }} />
          <span className="tp-shape tp-ellipse" style={{ borderColor: ink, background: "#b2f2bb" }} />
          <span className="tp-arrow" style={{ background: ink }} />
        </div>
      </div>
      <div className="tp-status" style={{ background: c.headerBg, borderColor: c.border }}>
        <span className="tp-dot" style={{ background: c.accent }} />
      </div>
    </div>
  );
}

function ColorField({
  label,
  hint,
  value,
  baseValue,
  swatches,
  onChange,
}: {
  label: string;
  hint: string;
  value: string;
  baseValue: string;
  swatches: string[];
  onChange: (v: string) => void;
}) {
  const [draft, setDraft] = useState(value);
  const [open, setOpen] = useState(false);
  const swatchRef = useRef<HTMLButtonElement>(null);
  const close = useCallback(() => setOpen(false), []);
  useEffect(() => setDraft(value), [value]);
  const valid = normalizeHex(draft) !== null;
  const changed = value.toLowerCase() !== baseValue.toLowerCase();
  const commit = () => {
    const v = normalizeHex(draft);
    if (v) onChange(v);
    else setDraft(value);
  };
  return (
    <div className="color-row">
      <div className="setting-label">
        <span>{label}</span>
        <small>{hint}</small>
      </div>
      <button
        ref={swatchRef}
        className={`swatch ${open ? "open" : ""}`}
        style={{ background: value }}
        data-tooltip={open ? undefined : "Pick a colour"}
        aria-label={`Pick ${label} colour`}
        aria-expanded={open}
        onClick={() => setOpen((o) => !o)}
      />
      {open && swatchRef.current && (
        <ColorPicker
          anchor={swatchRef.current}
          label={label}
          value={value}
          swatches={swatches}
          onChange={onChange}
          onClose={close}
        />
      )}
      <input
        className={`hex-input ${valid ? "" : "invalid"}`}
        value={draft}
        spellCheck={false}
        maxLength={7}
        aria-label={`${label} hex value`}
        onChange={(e) => {
          setDraft(e.target.value);
          const v = normalizeHex(e.target.value);
          if (v && e.target.value.replace("#", "").length === 6) onChange(v);
        }}
        onBlur={commit}
        onKeyDown={(e) => {
          if (e.key === "Enter") commit();
          if (e.key === "Escape") setDraft(value);
        }}
      />
      <button
        className="icon-button small"
        disabled={!changed}
        data-tooltip={changed ? `Reset to ${baseValue}` : "Unchanged"}
        aria-label={`Reset ${label}`}
        onClick={() => onChange(baseValue)}
      >
        <Icon.Reset width={14} height={14} />
      </button>
    </div>
  );
}

export function Appearance() {
  const { prefs, update } = usePrefs();
  const { colors, preset } = prefs.theme;
  const base = findPreset(prefs, prefs.theme.base)?.colors ?? DEFAULT_PRESET.colors;
  const [naming, setNaming] = useState(false);
  const [name, setName] = useState("");

  const selectPreset = (id: string) => {
    if (id === "custom") {
      update((p) => ({ ...p, theme: { ...p.theme, preset: "custom" } }));
      return;
    }
    const found = findPreset(prefs, id);
    if (!found) return;
    update((p) => ({ ...p, theme: { preset: id, base: id, colors: { ...found.colors } } }));
  };

  const setColor = (key: ColorKey, v: string) =>
    update((p) => ({ ...p, theme: { ...p.theme, preset: "custom", colors: { ...p.theme.colors, [key]: v } } }));

  const setCanvasMode = (mode: CanvasMode) =>
    update((p) =>
      p.theme.colors.canvasMode === mode
        ? p
        : { ...p, theme: { ...p.theme, preset: "custom", colors: { ...p.theme.colors, canvasMode: mode } } },
    );

  const resetTheme = () =>
    update((p) => {
      const b = findPreset(p, p.theme.base) ?? DEFAULT_PRESET;
      return { ...p, theme: { preset: p.theme.base, base: p.theme.base, colors: { ...b.colors } } };
    });

  const savePreset = () => {
    const n = name.trim() || "My theme";
    const id = Math.random().toString(36).slice(2, 10);
    update((p: Prefs) => ({
      ...p,
      userPresets: [...p.userPresets, { id, name: n, colors: { ...p.theme.colors } }],
      theme: { preset: `user:${id}`, base: `user:${id}`, colors: { ...p.theme.colors } },
    }));
    setNaming(false);
    setName("");
  };

  const deletePreset = (id: string) =>
    update((p) => {
      const key = `user:${id}`;
      const theme =
        p.theme.preset === key || p.theme.base === key
          ? { ...p.theme, preset: p.theme.preset === key ? "custom" : p.theme.preset, base: DEFAULT_PRESET.id }
          : p.theme;
      return { ...p, userPresets: p.userPresets.filter((u) => u.id !== id), theme };
    });

  const cards = [
    ...BUILTIN_PRESETS.map((p) => ({ id: p.id, name: p.name, colors: p.colors, user: false })),
    ...prefs.userPresets.map((p) => ({ id: `user:${p.id}`, name: p.name, colors: p.colors, user: true })),
    { id: "custom", name: "Custom", colors, user: false },
  ];
  const groups = [...new Set(COLOR_FIELDS.filter((f) => f.group !== "Canvas").map((f) => f.group))];
  const swatches = [
    ...COLOR_FIELDS.map((f) => base[f.key]),
    ...COLOR_FIELDS.map((f) => colors[f.key]),
    "#ffffff",
    "#000000",
  ];
  const isModified = JSON.stringify(colors) !== JSON.stringify(base);

  return (
    <div className="settings-section">
      <header className="settings-header">
        <h1>Appearance</h1>
        <p>Choose a theme or fine-tune every colour. Changes apply instantly and are saved automatically.</p>
      </header>

      <section className="settings-group">
        <h2>Theme</h2>
        <div className="preset-grid" role="radiogroup" aria-label="Theme presets">
          {cards.map((card) => (
            <div key={card.id} className={`preset-card ${preset === card.id ? "selected" : ""}`}>
              <button
                className="preset-select"
                role="radio"
                aria-checked={preset === card.id}
                onClick={() => selectPreset(card.id)}
              >
                <ThemePreview c={card.colors} />
                <span className="preset-name">
                  {preset === card.id && <Icon.Check width={13} height={13} />}
                  {card.name}
                </span>
              </button>
              {card.user && (
                <button
                  className="preset-delete icon-button small"
                  data-tooltip="Delete preset"
                  aria-label={`Delete ${card.name}`}
                  onClick={() => deletePreset(card.id.slice(5))}
                >
                  <Icon.Trash width={13} height={13} />
                </button>
              )}
            </div>
          ))}
        </div>
        <div className="settings-actions">
          {naming ? (
            <form
              className="inline-form"
              onSubmit={(e) => {
                e.preventDefault();
                savePreset();
              }}
            >
              <input
                autoFocus
                className="text-input"
                placeholder="Preset name"
                value={name}
                maxLength={40}
                onChange={(e) => setName(e.target.value)}
                onKeyDown={(e) => e.key === "Escape" && setNaming(false)}
              />
              <button type="submit" className="primary-button">
                Save preset
              </button>
              <button type="button" className="secondary-button" onClick={() => setNaming(false)}>
                Cancel
              </button>
            </form>
          ) : (
            <>
              <button className="secondary-button" onClick={() => setNaming(true)}>
                <Icon.Plus width={14} height={14} /> Save as preset…
              </button>
              <button className="secondary-button" disabled={!isModified} onClick={resetTheme}>
                <Icon.Reset width={14} height={14} /> Reset theme
              </button>
            </>
          )}
          <span className="settings-note">
            Resets return to <strong>{findPreset(prefs, prefs.theme.base)?.name ?? DEFAULT_PRESET.name}</strong>.
          </span>
        </div>
      </section>

      <section className="settings-group">
        <h2>Canvas</h2>
        <div className="color-row">
          <div className="setting-label">
            <span>Canvas mode</span>
            <small>Excalidraw’s light or dark rendering (also Alt+Shift+D on the canvas)</small>
          </div>
          <div className="segmented" role="radiogroup" aria-label="Canvas mode">
            {(["light", "dark"] as CanvasMode[]).map((m) => (
              <button
                key={m}
                role="radio"
                aria-checked={colors.canvasMode === m}
                className={colors.canvasMode === m ? "active" : ""}
                onClick={() => setCanvasMode(m)}
              >
                {m === "light" ? <Icon.Sun width={14} height={14} /> : <Icon.Moon width={14} height={14} />}
                {m === "light" ? "Light" : "Dark"}
              </button>
            ))}
          </div>
        </div>
        {COLOR_FIELDS.filter((f) => f.group === "Canvas").map((f) => (
          <ColorField
            key={f.key}
            label={f.label}
            hint={f.hint}
            value={colors[f.key]}
            baseValue={base[f.key]}
            swatches={swatches}
            onChange={(v) => setColor(f.key, v)}
          />
        ))}
      </section>

      {groups.map((g) => (
        <section className="settings-group" key={g}>
          <h2>{g}</h2>
          {COLOR_FIELDS.filter((f) => f.group === g).map((f) => (
            <ColorField
              key={f.key}
              label={f.label}
              hint={f.hint}
              value={colors[f.key]}
              baseValue={base[f.key]}
              swatches={swatches}
              onChange={(v) => setColor(f.key, v)}
            />
          ))}
        </section>
      ))}
    </div>
  );
}
