// Persists Excalidraw's library in the app data dir (library.excalidrawlib),
// shared by all open editors.
import type { LibraryPersistenceAdapter } from "@excalidraw/excalidraw/data/library";
import { api } from "./api";

let cache: { libraryItems: unknown[] } | null = null;

export const libraryAdapter: LibraryPersistenceAdapter = {
  async load() {
    if (cache) return cache as never;
    const text = await api.loadLibrary().catch(() => null);
    if (!text) return null;
    try {
      const parsed = JSON.parse(text);
      // .excalidrawlib v2 uses `libraryItems`; v1 used `library`.
      cache = { libraryItems: parsed.libraryItems ?? parsed.library ?? [] };
      return cache as never;
    } catch {
      return null;
    }
  },
  async save(data) {
    cache = { libraryItems: data.libraryItems as unknown[] };
    await api.saveLibrary(
      JSON.stringify({ type: "excalidrawlib", version: 2, source: "local", libraryItems: data.libraryItems }, null, 2),
    );
  },
};
