// One Excalidraw instance per open tab. Inactive tabs stay mounted (hidden),
// so each keeps its own undo history, selection, scroll and zoom.
import { memo, useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  CaptureUpdateAction,
  convertToExcalidrawElements,
  Excalidraw,
  MainMenu,
  hashElementsVersion,
  reconcileElements,
  restore,
  restoreElements,
  serializeAsJSON,
  useHandleLibrary,
  viewportCoordsToSceneCoords,
} from "@excalidraw/excalidraw";
import type {
  AppState,
  BinaryFileData,
  BinaryFiles,
  ExcalidrawImperativeAPI,
  ExcalidrawInitialDataState,
  LibraryItems,
} from "@excalidraw/excalidraw/types";
import type { ExcalidrawElement, FileId, OrderedExcalidrawElement } from "@excalidraw/excalidraw/element/types";
import type { RemoteExcalidrawElement } from "@excalidraw/excalidraw/data/reconcile";
import { api, displayName, errorText, type SceneData } from "../api";
import { MIME_BY_EXT } from "../boot";
import { libraryAdapter } from "../library";

export type SaveState = { kind: "saved" | "dirty" | "saving" | "error" | "loading"; message?: string };

export type ViewState = { scrollX: number; scrollY: number; zoom: number };

/** What App can do with an open editor. */
export type EditorHandle = {
  /** Save now. Resolves to true when everything in the editor is on disk. */
  flush: () => Promise<boolean>;
  /** Write the editor's scene to a new "(recovered)" drawing; returns its path. */
  recover: () => Promise<string>;
  syncFromDisk: () => Promise<void>;
  zoomBy: (delta: number) => void;
  zoomTo: (value: number) => void;
  fit: () => void;
  view: () => ViewState | null;
  focus: () => void;
  /** Insert image files dropped from a file manager at a viewport point. */
  insertFiles: (paths: string[], clientX: number, clientY: number) => void;
};

type Props = {
  tabId: string;
  path: string;
  active: boolean;
  initialView?: ViewState;
  canvasMode: "light" | "dark";
  onCanvasModeChange: (mode: "light" | "dark") => void;
  onStatus: (tabId: string, s: SaveState) => void;
  onZoom: (tabId: string, zoom: number) => void;
  onHandle: (tabId: string, h: EditorHandle | null) => void;
};

const SAVE_DELAY_MS = 1000;
/** After a failed save, retry with growing delays up to this. */
const MAX_RETRY_MS = 30_000;

/** Changes only when something that ends up in the file changes. Selection,
 * pointer moves, scrolling etc. leave it alone. */
function signature(elements: readonly ExcalidrawElement[], appState: AppState, files: BinaryFiles) {
  return `${hashElementsVersion(elements)}|${appState.viewBackgroundColor}|${appState.gridModeEnabled}|${Object.keys(files).length}`;
}

const IMAGE_EXTS = ["png", "jpg", "jpeg", "gif", "webp", "svg", "bmp", "ico", "avif", "jfif"];
const MAX_DROPPED_IMAGE_SIDE = 600;

function readAsDataURL(blob: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const r = new FileReader();
    r.onload = () => resolve(r.result as string);
    r.onerror = () => reject(r.error);
    r.readAsDataURL(blob);
  });
}

/** Insert image files (dropped from a file manager) at a viewport point,
 * using Excalidraw's public API. Paths that aren't images are skipped. */
async function insertDroppedImages(x: ExcalidrawImperativeAPI, allPaths: string[], clientX: number, clientY: number) {
  const paths = allPaths.filter((p) => IMAGE_EXTS.includes(p.split(".").pop()?.toLowerCase() ?? ""));
  const { x: sceneX, y: sceneY } = viewportCoordsToSceneCoords({ clientX, clientY }, x.getAppState());
  let offset = 0;
  for (const path of paths) {
    const ext = path.split(".").pop()?.toLowerCase() ?? "";
    const mimeType = MIME_BY_EXT[ext] ?? "image/png";
    const bytes = await invoke<ArrayBuffer>("read_dropped_file", { path });
    const dataURL = await readAsDataURL(new Blob([bytes], { type: mimeType }));
    const img = new Image();
    img.src = dataURL;
    await img.decode();
    const scale = Math.min(1, MAX_DROPPED_IMAGE_SIDE / Math.max(img.naturalWidth, img.naturalHeight, 1));
    const width = Math.max(1, Math.round(img.naturalWidth * scale));
    const height = Math.max(1, Math.round(img.naturalHeight * scale));
    const fileId = crypto.randomUUID() as FileId;
    x.addFiles([{ id: fileId, dataURL: dataURL as BinaryFileData["dataURL"], mimeType: mimeType as BinaryFileData["mimeType"], created: Date.now() }]);
    const [element] = convertToExcalidrawElements([
      { type: "image", fileId, x: sceneX - width / 2 + offset, y: sceneY - height / 2 + offset, width, height },
    ]);
    x.updateScene({
      elements: [...x.getSceneElementsIncludingDeleted(), element],
      captureUpdate: CaptureUpdateAction.IMMEDIATELY,
    });
    offset += 20;
  }
}

function serialize(x: ExcalidrawImperativeAPI): string {
  return serializeAsJSON(x.getSceneElementsIncludingDeleted(), x.getAppState(), x.getFiles(), "local");
}

function EditorImpl({
  tabId,
  path,
  active,
  initialView,
  canvasMode,
  onCanvasModeChange,
  onStatus,
  onZoom,
  onHandle,
}: Props) {
  const [excalidrawAPI, setExcalidrawAPI] = useState<ExcalidrawImperativeAPI | null>(null);
  const [initialData, setInitialData] = useState<ExcalidrawInitialDataState | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);

  const pathRef = useRef(path);
  pathRef.current = path;
  const apiRef = useRef<ExcalidrawImperativeAPI | null>(null);
  apiRef.current = excalidrawAPI;
  const savedSig = useRef<string | null>(null);
  const timer = useRef<number | null>(null);
  const saving = useRef<Promise<void> | null>(null);
  const retryDelay = useRef(0);
  /** False once the tab is closed: no more scheduled saves. */
  const alive = useRef(true);
  const lastZoom = useRef<number>(0);
  const canvasModeRef = useRef(canvasMode);
  canvasModeRef.current = canvasMode;

  const status = useCallback((s: SaveState) => onStatus(tabId, s), [onStatus, tabId]);

  useHandleLibrary({ excalidrawAPI, adapter: libraryAdapter });

  // ---------------------------------------------------------- load
  useEffect(() => {
    let cancelled = false;
    status({ kind: "loading" });
    api
      .openDrawing(pathRef.current)
      .then((text) => {
        if (cancelled) return;
        const data = restore(JSON.parse(text), null, null, { repairBindings: true });
        const view = initialView
          ? { scrollX: initialView.scrollX, scrollY: initialView.scrollY, zoom: { value: initialView.zoom } }
          : {};
        setInitialData({
          elements: data.elements,
          files: data.files,
          appState: { ...data.appState, ...view } as ExcalidrawInitialDataState["appState"],
          scrollToContent: !initialView,
        });
        status({ kind: "saved" });
      })
      .catch((e) => {
        if (cancelled) return;
        setLoadError(errorText(e));
        status({ kind: "error", message: errorText(e) });
      });
    return () => {
      cancelled = true;
    };
    // Load once per tab; renames only change pathRef.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // --------------------------------------------------------- merge in
  /** Apply a merged scene from Rust with Excalidraw's own reconcile, so
   * edits made while the request was in flight are not lost. */
  const applyRemote = useCallback((scene: SceneData) => {
    const x = apiRef.current;
    if (!x) return;
    const wasClean = savedSig.current === signature(x.getSceneElementsIncludingDeleted(), x.getAppState(), x.getFiles());
    const remote = restoreElements(scene.elements as ExcalidrawElement[], null, {
      repairBindings: true,
    }) as RemoteExcalidrawElement[];
    const local = x.getSceneElementsIncludingDeleted() as OrderedExcalidrawElement[];
    const elements = reconcileElements(local, remote, x.getAppState());
    const files = Object.values(scene.files ?? {}) as BinaryFileData[];
    if (files.length) x.addFiles(files);
    x.updateScene({ elements, captureUpdate: CaptureUpdateAction.NEVER });
    if (wasClean) {
      // Nothing of ours was pending: the editor now equals the file.
      savedSig.current = signature(x.getSceneElementsIncludingDeleted(), x.getAppState(), x.getFiles());
    }
  }, []);

  // ------------------------------------------------------------ save
  const save = useCallback(async (): Promise<boolean> => {
    if (timer.current !== null) {
      window.clearTimeout(timer.current);
      timer.current = null;
    }
    if (saving.current) {
      await saving.current;
    }
    const x = apiRef.current;
    // Not loaded yet (or failed to load): nothing of ours to lose.
    if (!x) return true;
    const sig = signature(x.getSceneElementsIncludingDeleted(), x.getAppState(), x.getFiles());
    if (sig === savedSig.current) return true;
    let failed = false;
    const run = (async () => {
      status({ kind: "saving" });
      try {
        const res = await api.saveDrawing(pathRef.current, serialize(x));
        savedSig.current = sig;
        retryDelay.current = 0;
        if (res.merged) applyRemote(res.merged);
        const now = signature(x.getSceneElementsIncludingDeleted(), x.getAppState(), x.getFiles());
        status({ kind: now === savedSig.current ? "saved" : "dirty" });
      } catch (e) {
        failed = true;
        status({ kind: "error", message: `Not saved: ${errorText(e)}` });
      }
    })();
    saving.current = run;
    await run;
    saving.current = null;
    // Changes made during the save get their own round; failed saves are
    // retried with growing delays until they succeed.
    const after = signature(x.getSceneElementsIncludingDeleted(), x.getAppState(), x.getFiles());
    if (alive.current && after !== savedSig.current && timer.current === null) {
      const delay = failed
        ? (retryDelay.current = Math.min(MAX_RETRY_MS, Math.max(2000, retryDelay.current * 2)))
        : SAVE_DELAY_MS;
      timer.current = window.setTimeout(() => void save(), delay);
    }
    return !failed && after === savedSig.current;
  }, [applyRemote, status]);

  const recover = useCallback(async () => {
    const x = apiRef.current;
    if (!x) throw new Error("The drawing is not loaded");
    const path = await api.recoverDrawing(pathRef.current, serialize(x));
    savedSig.current = signature(x.getSceneElementsIncludingDeleted(), x.getAppState(), x.getFiles());
    return path;
  }, []);

  const onChange = useCallback(
    (elements: readonly ExcalidrawElement[], appState: AppState, files: BinaryFiles) => {
      // Excalidraw's own dark-mode toggle (Alt+Shift+D) updates the setting.
      if (active && appState.theme !== canvasModeRef.current) onCanvasModeChange(appState.theme);
      const z = appState.zoom.value;
      if (z !== lastZoom.current) {
        lastZoom.current = z;
        onZoom(tabId, z);
      }
      const sig = signature(elements, appState, files);
      if (savedSig.current === null) {
        // First onChange after load: this is the baseline.
        savedSig.current = sig;
        return;
      }
      if (sig === savedSig.current) return;
      status({ kind: "dirty" });
      // Not debounced: at most ~1 s of work is ever unsaved, even while
      // drawing continuously.
      if (timer.current === null && !saving.current) {
        timer.current = window.setTimeout(() => void save(), SAVE_DELAY_MS);
      }
    },
    [active, onCanvasModeChange, onZoom, save, status, tabId],
  );

  const syncFromDisk = useCallback(async () => {
    const x = apiRef.current;
    if (!x) return;
    if (saving.current) await saving.current;
    try {
      const merged = await api.syncDrawing(pathRef.current, serialize(x));
      if (merged) applyRemote(merged);
    } catch (e) {
      status({ kind: "error", message: errorText(e) });
    }
  }, [applyRemote, status]);

  // ------------------------------------------------------------ zoom
  const zoomTo = useCallback((value: number) => {
    const x = apiRef.current;
    if (!x) return;
    const s = x.getAppState();
    const next = Math.min(30, Math.max(0.1, Math.round(value * 100) / 100));
    // Keep the viewport centre fixed.
    const cx = s.width / 2;
    const cy = s.height / 2;
    const sceneX = cx / s.zoom.value - s.scrollX;
    const sceneY = cy / s.zoom.value - s.scrollY;
    x.updateScene({
      appState: {
        zoom: { value: next as AppState["zoom"]["value"] },
        scrollX: cx / next - sceneX,
        scrollY: cy / next - sceneY,
      },
      captureUpdate: CaptureUpdateAction.NEVER,
    });
  }, []);

  // ---------------------------------------------------------- handle
  useEffect(() => {
    if (!excalidrawAPI) return;
    const handle: EditorHandle = {
      flush: save,
      recover,
      syncFromDisk,
      zoomTo,
      zoomBy: (d) => zoomTo(excalidrawAPI.getAppState().zoom.value + d),
      fit: () => excalidrawAPI.scrollToContent(undefined, { fitToContent: true, animate: true }),
      view: () => {
        const s = excalidrawAPI.getAppState();
        return { scrollX: s.scrollX, scrollY: s.scrollY, zoom: s.zoom.value };
      },
      focus: () => {
        (document.querySelector(`[data-tab="${tabId}"] .excalidraw`) as HTMLElement | null)?.focus();
      },
      insertFiles: (paths, clientX, clientY) => {
        insertDroppedImages(excalidrawAPI, paths, clientX, clientY).catch((err) =>
          status({ kind: "error", message: `Could not insert dropped file: ${errorText(err)}` }),
        );
      },
    };
    onHandle(tabId, handle);
    return () => onHandle(tabId, null);
  }, [excalidrawAPI, onHandle, recover, save, status, syncFromDisk, tabId, zoomTo]);

  // Becoming visible: recompute canvas offsets, pick up library changes
  // made in other tabs, take keyboard focus.
  useEffect(() => {
    if (!active || !excalidrawAPI) return;
    excalidrawAPI.refresh();
    onZoom(tabId, excalidrawAPI.getAppState().zoom.value);
    void Promise.resolve(libraryAdapter.load({ source: "load" })).then((data) => {
      if (data) excalidrawAPI.updateLibrary({ libraryItems: data.libraryItems as LibraryItems, merge: false });
    });
    const t = window.setTimeout(() => {
      (document.querySelector(`[data-tab="${tabId}"] .excalidraw`) as HTMLElement | null)?.focus();
    }, 0);
    return () => window.clearTimeout(t);
  }, [active, excalidrawAPI, onZoom, tabId]);

  // Save pending work when the tab goes away.
  useEffect(() => {
    alive.current = true;
    return () => {
      alive.current = false;
      void save();
    };
  }, [save]);

  if (loadError) {
    return (
      <div className="editor-message" data-tab={tabId} style={{ display: active ? undefined : "none" }}>
        <p>Could not open {displayName(path)}</p>
        <pre>{loadError}</pre>
      </div>
    );
  }

  return (
    <div className="editor" data-tab={tabId} style={{ display: active ? undefined : "none" }}>
      {initialData && (
        <Excalidraw
          excalidrawAPI={setExcalidrawAPI}
          initialData={initialData}
          onChange={onChange}
          name={displayName(path)}
          theme={canvasMode}
          autoFocus
          UIOptions={{
            canvasActions: {
              loadScene: false,
              saveToActiveFile: false,
              export: false,
              saveAsImage: true,
              clearCanvas: true,
              changeViewBackgroundColor: true,
              toggleTheme: true,
            },
          }}
        >
          <MainMenu>
            <MainMenu.DefaultItems.SaveAsImage />
            <MainMenu.DefaultItems.CommandPalette />
            <MainMenu.DefaultItems.SearchMenu />
            <MainMenu.DefaultItems.Help />
            <MainMenu.DefaultItems.ClearCanvas />
            <MainMenu.Separator />
            <MainMenu.DefaultItems.ChangeCanvasBackground />
          </MainMenu>
        </Excalidraw>
      )}
    </div>
  );
}

export const Editor = memo(EditorImpl);
