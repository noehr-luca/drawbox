// User preferences (theme, saved theme presets, shortcuts), stored as
// preferences.json in the app data dir and shared through React context.
import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { api } from "./api";
import { type ActionId, APP_ACTIONS, resolveShortcuts, type Shortcuts } from "./shortcuts";
import {
  applyTheme,
  BUILTIN_PRESETS,
  type CanvasMode,
  COLOR_FIELDS,
  DEFAULT_PRESET,
  normalizeHex,
  type ThemeColors,
  type ThemePreset,
} from "./theme";

export type Prefs = {
  version: 1;
  theme: {
    /** Selected card: a built-in id, "user:<id>" for a saved preset, or "custom". */
    preset: string;
    /** Preset the current colours started from; "reset" goes back to it. */
    base: string;
    colors: ThemeColors;
  };
  userPresets: ThemePreset[];
  /** Overrides of the default app shortcuts ("" = unassigned). */
  shortcuts: Partial<Record<ActionId, string>>;
};

export const DEFAULT_PREFS: Prefs = {
  version: 1,
  theme: { preset: DEFAULT_PRESET.id, base: DEFAULT_PRESET.id, colors: { ...DEFAULT_PRESET.colors } },
  userPresets: [],
  shortcuts: {},
};

function sanitizeColors(raw: unknown, fallback: ThemeColors): ThemeColors {
  const r = (raw ?? {}) as Record<string, unknown>;
  const out = { ...fallback };
  for (const f of COLOR_FIELDS) {
    const v = typeof r[f.key] === "string" ? normalizeHex(r[f.key] as string) : null;
    if (v) out[f.key] = v;
  }
  out.canvasMode = r.canvasMode === "dark" ? "dark" : ("light" as CanvasMode);
  return out;
}

/** Parse stored preferences, keeping only valid values. */
export function parsePrefs(text: string | null): Prefs {
  if (!text) return structuredClone(DEFAULT_PREFS);
  try {
    const raw = JSON.parse(text);
    const userPresets: ThemePreset[] = Array.isArray(raw?.userPresets)
      ? raw.userPresets
          .filter((p: unknown) => p && typeof (p as ThemePreset).id === "string")
          .map((p: ThemePreset) => ({
            id: p.id,
            name: String(p.name || "Custom"),
            colors: sanitizeColors(p.colors, DEFAULT_PRESET.colors),
          }))
      : [];
    const shortcuts: Partial<Record<ActionId, string>> = {};
    for (const a of APP_ACTIONS) {
      const v = raw?.shortcuts?.[a.id];
      if (typeof v === "string") shortcuts[a.id] = v;
    }
    return {
      version: 1,
      theme: {
        preset: typeof raw?.theme?.preset === "string" ? raw.theme.preset : DEFAULT_PRESET.id,
        base: typeof raw?.theme?.base === "string" ? raw.theme.base : DEFAULT_PRESET.id,
        colors: sanitizeColors(raw?.theme?.colors, DEFAULT_PRESET.colors),
      },
      userPresets,
      shortcuts,
    };
  } catch {
    return structuredClone(DEFAULT_PREFS);
  }
}

export async function loadPrefs(): Promise<Prefs> {
  return parsePrefs(await api.loadPreferences().catch(() => null));
}

/** Built-in and saved presets by id ("user:<id>" for saved ones). */
export function findPreset(prefs: Prefs, id: string): ThemePreset | undefined {
  if (id.startsWith("user:")) {
    const p = prefs.userPresets.find((u) => `user:${u.id}` === id);
    return p ? { ...p, id } : undefined;
  }
  return BUILTIN_PRESETS.find((p) => p.id === id);
}

/** A customised theme whose colours match its base preset again is that
 * preset (e.g. after resetting the one changed colour). */
function settleTheme(p: Prefs): Prefs {
  if (p.theme.preset !== "custom") return p;
  const base = findPreset(p, p.theme.base);
  if (!base) return p;
  const same = (Object.keys(base.colors) as (keyof ThemeColors)[]).every(
    (k) => base.colors[k].toLowerCase() === p.theme.colors[k].toLowerCase(),
  );
  return same ? { ...p, theme: { ...p.theme, preset: p.theme.base } } : p;
}

type PrefsContextValue = {
  prefs: Prefs;
  update: (fn: (p: Prefs) => Prefs) => void;
  shortcuts: Shortcuts;
};

const PrefsContext = createContext<PrefsContextValue | null>(null);

export function PrefsProvider({ initial, children }: { initial: Prefs; children: ReactNode }) {
  const [prefs, setPrefs] = useState(initial);
  const first = useRef(true);

  // Apply the theme on every change; the whole UI reads CSS variables.
  useEffect(() => applyTheme(prefs.theme.colors), [prefs.theme.colors]);

  // Persist (debounced) after the initial load.
  useEffect(() => {
    if (first.current) {
      first.current = false;
      return;
    }
    const t = window.setTimeout(() => {
      void api.savePreferences(JSON.stringify(prefs, null, 2)).catch((e) => console.error("saving preferences", e));
    }, 250);
    return () => window.clearTimeout(t);
  }, [prefs]);

  const update = useCallback((fn: (p: Prefs) => Prefs) => setPrefs((p) => settleTheme(fn(p))), []);
  const shortcuts = useMemo(() => resolveShortcuts(prefs.shortcuts), [prefs.shortcuts]);
  const value = useMemo(() => ({ prefs, update, shortcuts }), [prefs, update, shortcuts]);
  return <PrefsContext.Provider value={value}>{children}</PrefsContext.Provider>;
}

export function usePrefs(): PrefsContextValue {
  const v = useContext(PrefsContext);
  if (!v) throw new Error("usePrefs outside PrefsProvider");
  return v;
}
