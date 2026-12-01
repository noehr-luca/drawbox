import { describe, expect, it } from "vitest";
import { BUILTIN_PRESETS, COLOR_FIELDS, contrast, hexToHsv, hsvToHex, normalizeHex, themeTokens } from "../theme";

describe("theme", () => {
  it("normalises hex input", () => {
    expect(normalizeHex("#ABC")).toBe("#aabbcc");
    expect(normalizeHex("a1b2c3")).toBe("#a1b2c3");
    expect(normalizeHex(" #A1B2C3 ")).toBe("#a1b2c3");
    expect(normalizeHex("#12345")).toBeNull();
    expect(normalizeHex("red")).toBeNull();
  });

  it("round-trips colours through HSV", () => {
    for (const c of ["#000000", "#ffffff", "#5b9cf5", "#3b6fb8", "#ff0000"]) {
      expect(hsvToHex(...hexToHsv(c))).toBe(c);
    }
  });

  it("built-in presets are complete and readable", () => {
    const ids = BUILTIN_PRESETS.map((p) => p.id);
    expect(new Set(ids).size).toBe(ids.length);
    expect(ids).toContain("graphite");
    for (const p of BUILTIN_PRESETS) {
      for (const f of COLOR_FIELDS) expect(normalizeHex(p.colors[f.key]), `${p.id}.${f.key}`).toBe(p.colors[f.key]);
      // Body text must stay readable on the app and sidebar backgrounds (WCAG AA).
      expect(contrast(p.colors.text, p.colors.appBg), p.id).toBeGreaterThanOrEqual(4.5);
      expect(contrast(p.colors.text, p.colors.sidebarBg), p.id).toBeGreaterThanOrEqual(4.5);
      const tokens = themeTokens(p.colors);
      expect(contrast(tokens["--on-accent"], p.colors.accent), p.id).toBeGreaterThanOrEqual(3);
    }
  });
});
