// Typed wrappers around the Rust commands (src-tauri/src/lib.rs).
import { invoke } from "@tauri-apps/api/core";

export type TreeNode = {
  name: string;
  path: string;
  kind: "folder" | "drawing";
  children?: TreeNode[];
};

export type Settings = {
  appName: string;
  workspace: string | null;
  /** Suggested on first start (`<Documents>/<App name>`); may not exist yet. */
  defaultWorkspace: string | null;
  nativeDecorations: boolean;
};

export type SearchHit = {
  path: string;
  name: string;
  score: number;
  matched: "name" | "path" | "text";
  snippet?: string;
};

export type SceneData = {
  elements: readonly unknown[];
  appState?: Record<string, unknown>;
  files?: Record<string, unknown>;
};

export type WorkspaceChanged = {
  moves: [string, string][];
  changed: string[];
  tree: boolean;
};

export const api = {
  getSettings: () => invoke<Settings>("get_settings"),
  setWorkspace: (path: string) => invoke<string>("set_workspace", { path }),
  setNativeDecorations: (enabled: boolean) => invoke<void>("set_native_decorations", { enabled }),
  listTree: () => invoke<TreeNode[]>("list_tree"),
  openDrawing: (path: string) => invoke<string>("open_drawing", { path }),
  closeDrawing: (path: string) => invoke<void>("close_drawing", { path }),
  saveDrawing: (path: string, scene: string) =>
    invoke<{ merged: SceneData | null }>("save_drawing", { path, scene }),
  syncDrawing: (path: string, scene: string) => invoke<SceneData | null>("sync_drawing", { path, scene }),
  createDrawing: (dir: string, background?: string) => invoke<string>("create_drawing", { dir, background }),
  createFolder: (parent: string) => invoke<string>("create_folder", { parent }),
  moveEntry: (from: string, to: string) => invoke<string>("move_entry", { from, to }),
  deleteEntry: (path: string) => invoke<void>("delete_entry", { path }),
  recoverDrawing: (path: string, scene: string) => invoke<string>("recover_drawing", { path, scene }),
  search: (query: string, limit = 40) => invoke<SearchHit[]>("search", { query, limit }),
  loadSession: () => invoke<string | null>("load_session"),
  saveSession: (session: string) => invoke<void>("save_session", { session }),
  loadPreferences: () => invoke<string | null>("load_preferences"),
  savePreferences: (preferences: string) => invoke<void>("save_preferences", { preferences }),
  loadLibrary: () => invoke<string | null>("load_library"),
  saveLibrary: (library: string) => invoke<void>("save_library", { library }),
};

// ------------------------------------------------------------- paths

export const parentOf = (path: string) => (path.includes("/") ? path.slice(0, path.lastIndexOf("/")) : "");
export const baseOf = (path: string) => path.slice(path.lastIndexOf("/") + 1);
export const join = (dir: string, name: string) => (dir ? `${dir}/${name}` : name);
export const displayName = (path: string) => baseOf(path).replace(/\.excalidraw$/i, "");

/** Last component of an OS path (either separator, e.g. `C:\\Users\\me\\Drawbox`). */
export const osBaseName = (path: string) => path.replace(/[\\/]+$/, "").split(/[\\/]/).pop() || path;

/** Path after moving `from` to `to` (for `path` itself or anything inside it). */
export function movedPath(path: string, from: string, to: string): string | null {
  if (path === from) return to;
  if (path.startsWith(from + "/")) return to + path.slice(from.length);
  return null;
}

export function drawingPaths(nodes: TreeNode[], out = new Set<string>()): Set<string> {
  for (const n of nodes) {
    if (n.kind === "drawing") out.add(n.path);
    else drawingPaths(n.children ?? [], out);
  }
  return out;
}

export function errorText(e: unknown): string {
  return e instanceof Error ? e.message : String(e);
}
