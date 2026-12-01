// Design tokens and theme presets.
//
// Every colour in the UI comes from CSS custom properties on :root. A theme
// is a small set of user-editable base colours; applyTheme() derives the rest
// (surfaces, accent variants, text on accent, shadows) and writes them all,
// so a change is visible everywhere at once.

export type CanvasMode = "light" | "dark";

export type ThemeColors = {
  appBg: string;
  sidebarBg: string;
  headerBg: string;
  accent: string;
  text: string;
  textMuted: string;
  border: string;
  hover: string;
  selection: string;
  canvasMode: CanvasMode;
  canvasBg: string;
};

export type ColorKey = Exclude<keyof ThemeColors, "canvasMode">;

export type ThemePreset = { id: string; name: string; colors: ThemeColors };

export const BUILTIN_PRESETS: ThemePreset[] = [
  {
    id: "midnight",
    name: "Midnight Blue",
    colors: {
      appBg: "#0f1526",
      sidebarBg: "#121a2f",
      headerBg: "#0b1020",
      accent: "#6c63e6",
      text: "#d3dbec",
      textMuted: "#8592ad",
      border: "#222c45",
      hover: "#1c2540",
      selection: "#6c63e6",
      canvasMode: "light",
      canvasBg: "#ffffff",
    },
  },
  {
    id: "graphite",
    name: "Graphite",
    colors: {
      appBg: "#1d1e20",
      sidebarBg: "#242528",
      headerBg: "#18191b",
      accent: "#5b9cf5",
      text: "#e3e4e6",
      textMuted: "#9b9da3",
      border: "#34363a",
      hover: "#2e3034",
      selection: "#3b6fb8",
      canvasMode: "light",
      canvasBg: "#ffffff",
    },
  },
  {
    id: "amoled",
    name: "AMOLED",
    colors: {
      appBg: "#000000",
      sidebarBg: "#000000",
      headerBg: "#000000",
      accent: "#8f7dff",
      text: "#ececec",
      textMuted: "#8c8c8c",
      border: "#1f1f1f",
      hover: "#141414",
      selection: "#3d3373",
      canvasMode: "dark",
      canvasBg: "#ffffff",
    },
  },
  {
    id: "nord",
    name: "Nord",
    colors: {
      appBg: "#2e3440",
      sidebarBg: "#3b4252",
      headerBg: "#272c36",
      accent: "#88c0d0",
      text: "#eceff4",
      textMuted: "#a3acbf",
      border: "#4c566a",
      hover: "#434c5e",
      selection: "#5e81ac",
      canvasMode: "light",
      canvasBg: "#eceff4",
    },
  },
  {
    id: "light",
    name: "Light",
    colors: {
      appBg: "#f5f6f9",
      sidebarBg: "#eceef3",
      headerBg: "#e3e6ed",
      accent: "#6c63e6",
      text: "#1f2430",
      textMuted: "#5f6779",
      border: "#d2d6df",
      hover: "#dde1ea",
      selection: "#6c63e6",
      canvasMode: "light",
      canvasBg: "#ffffff",
    },
  },
];

/** The theme a fresh install starts with. */
export const DEFAULT_PRESET = BUILTIN_PRESETS.find((p) => p.id === "graphite") ?? BUILTIN_PRESETS[0];

export const COLOR_FIELDS: { key: ColorKey; label: string; hint: string; group: string }[] = [
  { key: "appBg", label: "Application background", hint: "Behind everything, empty states", group: "Interface" },
  { key: "sidebarBg", label: "Sidebar background", hint: "Workspace tree and panels", group: "Interface" },
  { key: "headerBg", label: "Header and tabs", hint: "Title bar, tab strip, status bar", group: "Interface" },
  { key: "accent", label: "Accent", hint: "Active tab, focus rings, buttons", group: "Interface" },
  { key: "text", label: "Primary text", hint: "Names, headings, menu items", group: "Text" },
  { key: "textMuted", label: "Secondary text", hint: "Hints, paths, icons", group: "Text" },
  { key: "border", label: "Borders and separators", hint: "Panel edges, dividers", group: "Lines and states" },
  { key: "hover", label: "Hover", hint: "Rows and buttons under the pointer", group: "Lines and states" },
  { key: "selection", label: "Selection", hint: "Selected tree item, highlighted results", group: "Lines and states" },
  { key: "canvasBg", label: "Default canvas background", hint: "Used for new drawings", group: "Canvas" },
];

// ------------------------------------------------------------ colours

export const HEX_RE = /^#[0-9a-fA-F]{6}$/;

/** Accept "#abc", "abc", "#aabbcc", "aabbcc"; return "#aabbcc" or null. */
export function normalizeHex(input: string): string | null {
  let s = input.trim().replace(/^#/, "");
  if (/^[0-9a-fA-F]{3}$/.test(s)) s = s.replace(/./g, (c) => c + c);
  return /^[0-9a-fA-F]{6}$/.test(s) ? `#${s.toLowerCase()}` : null;
}

function rgb(hex: string): [number, number, number] {
  const h = normalizeHex(hex) ?? "#000000";
  return [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16)) as [number, number, number];
}

function toHex([r, g, b]: number[]): string {
  return `#${[r, g, b].map((v) => Math.round(Math.min(255, Math.max(0, v))).toString(16).padStart(2, "0")).join("")}`;
}

/** Linear mix: t=0 -> a, t=1 -> b. */
export function mix(a: string, b: string, t: number): string {
  const x = rgb(a);
  const y = rgb(b);
  return toHex(x.map((v, i) => v + (y[i] - v) * t));
}

export function alpha(hex: string, a: number): string {
  const [r, g, b] = rgb(hex);
  return `rgba(${r}, ${g}, ${b}, ${a})`;
}

/** Hue 0..360, saturation and value 0..1. */
export function hexToHsv(hex: string): [number, number, number] {
  const [r, g, b] = rgb(hex).map((v) => v / 255);
  const max = Math.max(r, g, b);
  const d = max - Math.min(r, g, b);
  let h = 0;
  if (d) {
    if (max === r) h = ((g - b) / d) % 6;
    else if (max === g) h = (b - r) / d + 2;
    else h = (r - g) / d + 4;
    h = (h * 60 + 360) % 360;
  }
  return [h, max ? d / max : 0, max];
}

export function hsvToHex(h: number, s: number, v: number): string {
  const f = (n: number) => {
    const k = (n + h / 60) % 6;
    return (v - v * s * Math.max(0, Math.min(k, 4 - k, 1))) * 255;
  };
  return toHex([f(5), f(3), f(1)]);
}

/** WCAG relative luminance, 0..1. */
export function luminance(hex: string): number {
  const [r, g, b] = rgb(hex).map((v) => {
    const c = v / 255;
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

export function contrast(a: string, b: string): number {
  const [l1, l2] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (l1 + 0.05) / (l2 + 0.05);
}

/** Readable text colour on top of `bg`. */
export function onColor(bg: string): string {
  return contrast(bg, "#ffffff") >= contrast(bg, "#111318") ? "#ffffff" : "#111318";
}

export function isDarkTheme(c: ThemeColors): boolean {
  return luminance(c.appBg) < 0.25;
}

/** All CSS custom properties for a theme, base and derived. */
export function themeTokens(c: ThemeColors): Record<string, string> {
  const dark = isDarkTheme(c);
  const surface = dark ? mix(c.sidebarBg, c.text, 0.05) : mix(c.sidebarBg, "#ffffff", 0.7);
  return {
    "--app-bg": c.appBg,
    "--sidebar-bg": c.sidebarBg,
    "--header-bg": c.headerBg,
    "--surface": surface,
    "--surface-raised": dark ? mix(surface, c.text, 0.05) : "#ffffff",
    "--input-bg": dark ? mix(c.appBg, "#000000", 0.25) : "#ffffff",
    "--accent": c.accent,
    "--accent-strong": dark ? mix(c.accent, "#ffffff", 0.15) : mix(c.accent, "#000000", 0.12),
    "--accent-soft": alpha(c.accent, dark ? 0.22 : 0.16),
    "--on-accent": onColor(c.accent),
    "--text": c.text,
    "--text-muted": c.textMuted,
    "--text-strong": dark ? mix(c.text, "#ffffff", 0.5) : mix(c.text, "#000000", 0.4),
    "--border": c.border,
    "--hover": c.hover,
    "--selection": c.selection,
    "--on-selection": onColor(c.selection),
    "--selection-soft": alpha(c.selection, dark ? 0.22 : 0.16),
    "--canvas-bg": c.canvasBg,
    "--backdrop": dark ? "rgba(0, 0, 0, 0.5)" : "rgba(20, 24, 34, 0.28)",
    "--shadow": dark ? "0 12px 32px rgba(0, 0, 0, 0.5)" : "0 12px 32px rgba(20, 24, 34, 0.18)",
    "--danger": dark ? "#f07070" : "#c93030",
    "--danger-bg": dark ? "#b83a3a" : "#d94343",
    "--on-danger": "#ffffff",
    "--ok": dark ? "#57c78a" : "#23955a",
    "--scrollbar": alpha(c.textMuted, 0.35),
  };
}

export function applyTheme(c: ThemeColors) {
  const root = document.documentElement;
  for (const [k, v] of Object.entries(themeTokens(c))) root.style.setProperty(k, v);
  root.style.colorScheme = isDarkTheme(c) ? "dark" : "light";
  root.dataset.theme = isDarkTheme(c) ? "dark" : "light";
}
