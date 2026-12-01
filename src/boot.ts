// Runs before Excalidraw's modules are evaluated (first import in main.tsx).
//
// 1. Serve Excalidraw's fonts from our own origin instead of a CDN.
// 2. Route Excalidraw's file dialogs (image insert, export image, library
//    import/export) through Tauri's dialog + fs plugins. Excalidraw uses
//    browser-fs-access, which picks the File System Access API when
//    `window.showOpenFilePicker` exists (checked once, at module load).
//    WebKitGTK has no such API, and its `<a download>` fallback for saving
//    silently does nothing in a Tauri webview, so we provide the API here.

import { open, save } from "@tauri-apps/plugin-dialog";
import { readFile, writeFile } from "@tauri-apps/plugin-fs";
import { openUrl } from "@tauri-apps/plugin-opener";

declare global {
  interface Window {
    EXCALIDRAW_ASSET_PATH?: string | string[];
  }
}

window.EXCALIDRAW_ASSET_PATH = "/";

type PickerType = { description?: string; accept?: Record<string, string[] | string> };
type PickerOptions = {
  suggestedName?: string;
  types?: PickerType[];
  multiple?: boolean;
};

export const MIME_BY_EXT: Record<string, string> = {
  png: "image/png",
  jpg: "image/jpeg",
  jpeg: "image/jpeg",
  gif: "image/gif",
  webp: "image/webp",
  svg: "image/svg+xml",
  bmp: "image/bmp",
  ico: "image/x-icon",
  avif: "image/avif",
  jfif: "image/jpeg",
  excalidraw: "application/vnd.excalidraw+json",
  excalidrawlib: "application/vnd.excalidrawlib+json",
  json: "application/json",
};

function extensionsOf(types: PickerType[] | undefined): string[] {
  const exts = new Set<string>();
  for (const t of types ?? []) {
    for (const [mime, list] of Object.entries(t.accept ?? {})) {
      const arr = Array.isArray(list) ? list : [list];
      arr.forEach((e) => e && exts.add(e.replace(/^\./, "")));
      if (arr.length === 0) {
        // Mime only: map back to known extensions.
        for (const [ext, m] of Object.entries(MIME_BY_EXT)) if (m === mime) exts.add(ext);
      }
    }
  }
  return [...exts];
}

function filters(types: PickerType[] | undefined) {
  const extensions = extensionsOf(types);
  if (extensions.length === 0) return undefined;
  const name = types?.find((t) => t.description)?.description || "Files";
  return [{ name, extensions }];
}

function baseName(path: string): string {
  return path.split(/[\\/]/).pop() || path;
}

function abortError(): DOMException {
  // browser-fs-access and Excalidraw treat AbortError as "user cancelled".
  return new DOMException("The user aborted a request.", "AbortError");
}

function fileHandle(path: string) {
  const name = baseName(path);
  return {
    kind: "file" as const,
    name,
    async getFile(): Promise<File> {
      const bytes = await readFile(path);
      const ext = name.split(".").pop()?.toLowerCase() ?? "";
      return new File([bytes], name, { type: MIME_BY_EXT[ext] ?? "" });
    },
    async createWritable() {
      const chunks: Uint8Array[] = [];
      const toBytes = async (chunk: unknown): Promise<Uint8Array> => {
        if (chunk instanceof Uint8Array) return chunk;
        if (chunk instanceof Blob) return new Uint8Array(await chunk.arrayBuffer());
        if (chunk instanceof ArrayBuffer) return new Uint8Array(chunk);
        if (ArrayBuffer.isView(chunk)) return new Uint8Array(chunk.buffer, chunk.byteOffset, chunk.byteLength);
        if (typeof chunk === "string") return new TextEncoder().encode(chunk);
        if (chunk && typeof chunk === "object" && "data" in chunk) return toBytes((chunk as { data: unknown }).data);
        throw new TypeError("unsupported chunk");
      };
      const stream = new WritableStream<unknown>({
        async write(chunk) {
          chunks.push(await toBytes(chunk));
        },
        async close() {
          const size = chunks.reduce((n, c) => n + c.length, 0);
          const all = new Uint8Array(size);
          let off = 0;
          for (const c of chunks) {
            all.set(c, off);
            off += c.length;
          }
          await writeFile(path, all);
        },
      });
      // FileSystemWritableFileStream also has write(); browser-fs-access uses
      // it for promised blobs, and pipeTo() for real ones.
      return Object.assign(stream, {
        async write(data: unknown) {
          const w = stream.getWriter();
          try {
            await w.write(data);
          } finally {
            w.releaseLock();
          }
        },
      });
    },
    async queryPermission() {
      return "granted";
    },
    async requestPermission() {
      return "granted";
    },
    async isSameEntry(other: { name?: string }) {
      return other?.name === name;
    },
  };
}

const w = window as unknown as Record<string, unknown>;

/** Ask the app to give keyboard focus back to the editor after a native
 * dialog (WebKitGTK leaves nothing focused). */
export function refocusSoon() {
  window.setTimeout(() => window.dispatchEvent(new Event("app:refocus")), 50);
}

w.showOpenFilePicker = async (opts: PickerOptions = {}) => {
  const picked = await open({ multiple: !!opts.multiple, filters: filters(opts.types) }).finally(refocusSoon);
  if (!picked) throw abortError();
  const paths = Array.isArray(picked) ? picked : [picked];
  return paths.map(fileHandle);
};

w.showSaveFilePicker = async (opts: PickerOptions = {}) => {
  const path = await save({ defaultPath: opts.suggestedName, filters: filters(opts.types) }).finally(refocusSoon);
  if (!path) throw abortError();
  return fileHandle(path);
};

// 3. External links (Excalidraw's help dialog, "Browse libraries", element
//    links) open in the system browser. The webview itself never navigates
//    away and makes no network requests.
const isExternal = (href: string) => /^(https?:|mailto:)/i.test(href);

document.addEventListener(
  "click",
  (e) => {
    const a = (e.target as Element | null)?.closest?.("a[href]") as HTMLAnchorElement | null;
    if (!a || !isExternal(a.href)) return;
    e.preventDefault();
    e.stopPropagation();
    openUrl(a.href).catch((err) => console.error("could not open link", err));
  },
  true,
);

window.open = ((url?: string | URL) => {
  const href = url?.toString() ?? "";
  if (isExternal(href)) openUrl(href).catch((err) => console.error("could not open link", err));
  return null;
}) as typeof window.open;

