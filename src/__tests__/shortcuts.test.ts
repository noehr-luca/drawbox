import { describe, expect, it } from "vitest";
import {
  APP_ACTIONS,
  defaultShortcuts,
  eventToShortcut,
  findConflict,
  matchAction,
  normalizeShortcut,
  resolveShortcuts,
  validateShortcut,
} from "../shortcuts";

const key = (code: string, mods: Partial<KeyboardEvent> = {}) =>
  ({ code, key: "", ctrlKey: false, metaKey: false, altKey: false, shiftKey: false, ...mods }) as KeyboardEvent;

describe("shortcuts", () => {
  it("normalise modifier order and case", () => {
    expect(normalizeShortcut("shift+ctrl+p")).toBe("Ctrl+Shift+P");
    expect(normalizeShortcut("Cmd+P")).toBe("Ctrl+P");
    expect(normalizeShortcut("Ctrl++")).toBe("Ctrl+=");
  });

  it("treat Cmd (macOS) like Ctrl", () => {
    expect(eventToShortcut(key("KeyP", { metaKey: true }))).toBe("Ctrl+P");
    expect(matchAction(key("KeyP", { metaKey: true }), defaultShortcuts())).toBe("search");
    expect(matchAction(key("KeyP", { ctrlKey: true }), defaultShortcuts())).toBe("search");
  });

  it("use physical keys, independent of Shift", () => {
    expect(eventToShortcut(key("Digit1", { ctrlKey: true, shiftKey: true }))).toBe("Ctrl+Shift+1");
    expect(eventToShortcut(key("ShiftLeft", { shiftKey: true }))).toBeNull();
  });

  it("reject shortcuts that would swallow typing", () => {
    expect(validateShortcut("P")).not.toBeNull();
    expect(validateShortcut("Shift+P")).not.toBeNull();
    expect(validateShortcut("Ctrl+Escape")).not.toBeNull();
    expect(validateShortcut("Alt+P")).toBeNull();
    expect(validateShortcut("F5")).toBeNull();
  });

  it("detect conflicts with app and Excalidraw shortcuts", () => {
    const s = defaultShortcuts();
    expect(findConflict("Ctrl+N", s, "search")).toMatchObject({ kind: "app" });
    expect(findConflict("Ctrl+Z", s, "search")).toMatchObject({ kind: "excalidraw", label: "Undo" });
    expect(findConflict("Ctrl+Alt+J", s, "search")).toBeNull();
  });

  it("have unique, valid defaults", () => {
    const all = APP_ACTIONS.map((a) => normalizeShortcut(a.defaultKeys));
    expect(new Set(all).size).toBe(all.length);
    for (const a of APP_ACTIONS) expect(validateShortcut(a.defaultKeys)).toBeNull();
    expect(resolveShortcuts({ search: "" }).search).toBe("");
  });
});
