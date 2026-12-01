import { describe, expect, it } from "vitest";
import { baseOf, displayName, drawingPaths, join, movedPath, osBaseName, parentOf } from "../api";

describe("workspace paths", () => {
  it("split and join workspace-relative paths", () => {
    expect(parentOf("a/b/c.excalidraw")).toBe("a/b");
    expect(parentOf("c.excalidraw")).toBe("");
    expect(baseOf("a/b/c.excalidraw")).toBe("c.excalidraw");
    expect(join("", "x")).toBe("x");
    expect(join("a", "x")).toBe("a/x");
    expect(displayName("a/Plan.Excalidraw")).toBe("Plan");
  });

  it("follow moves of files and folders", () => {
    expect(movedPath("a/b.excalidraw", "a/b.excalidraw", "c.excalidraw")).toBe("c.excalidraw");
    expect(movedPath("a/x/y.excalidraw", "a", "z")).toBe("z/x/y.excalidraw");
    expect(movedPath("ab/y.excalidraw", "a", "z")).toBeNull();
  });

  it("name OS folders on every platform", () => {
    expect(osBaseName("/home/me/Documents/Drawbox")).toBe("Drawbox");
    expect(osBaseName("C:\\Users\\me\\Documents\\Drawbox")).toBe("Drawbox");
    expect(osBaseName("C:\\Users\\me\\Drawbox\\")).toBe("Drawbox");
    expect(osBaseName("/Users/me/Drawbox/")).toBe("Drawbox");
  });

  it("collect drawings from the tree", () => {
    const tree = [
      { name: "f", path: "f", kind: "folder" as const, children: [{ name: "a.excalidraw", path: "f/a.excalidraw", kind: "drawing" as const }] },
      { name: "b.excalidraw", path: "b.excalidraw", kind: "drawing" as const },
    ];
    expect([...drawingPaths(tree)].sort()).toEqual(["b.excalidraw", "f/a.excalidraw"]);
  });
});
