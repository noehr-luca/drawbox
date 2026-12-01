import { describe, expect, it } from "vitest";
import { DEFAULT_PREFS, findPreset, parsePrefs } from "../prefs";
import { BUILTIN_PRESETS, DEFAULT_PRESET } from "../theme";

describe("preferences", () => {
  it("start with the Graphite theme", () => {
    expect(DEFAULT_PRESET.id).toBe("graphite");
    const fresh = parsePrefs(null);
    expect(fresh.theme.preset).toBe("graphite");
    expect(fresh.theme.base).toBe("graphite");
    expect(fresh.theme.colors).toEqual(BUILTIN_PRESETS.find((p) => p.id === "graphite")!.colors);
    expect(fresh).toEqual(DEFAULT_PREFS);
  });

  it("fall back to defaults for corrupt or foreign files", () => {
    for (const text of ["", "not json", "[]", "42", '{"theme": "nope"}']) {
      const p = parsePrefs(text);
      expect(p.theme.preset).toBe("graphite");
      expect(p.userPresets).toEqual([]);
    }
  });

  it("keep valid values and drop invalid ones", () => {
    const p = parsePrefs(
      JSON.stringify({
        theme: { preset: "nord", base: "nord", colors: { accent: "#ABC", text: "red", canvasMode: "dark" } },
        userPresets: [{ id: "x", name: "Mine", colors: { appBg: "#000000" } }, { nope: true }],
        shortcuts: { search: "Ctrl+K", notAnAction: "Ctrl+Q", newDrawing: 5 },
      }),
    );
    expect(p.theme.preset).toBe("nord");
    expect(p.theme.colors.accent).toBe("#aabbcc");
    expect(p.theme.colors.text).toBe(DEFAULT_PRESET.colors.text);
    expect(p.theme.colors.canvasMode).toBe("dark");
    expect(p.userPresets).toHaveLength(1);
    expect(p.userPresets[0].colors.appBg).toBe("#000000");
    expect(p.shortcuts).toEqual({ search: "Ctrl+K" });
    expect(findPreset(p, "user:x")?.name).toBe("Mine");
    expect(findPreset(p, "graphite")?.name).toBe("Graphite");
  });
});
