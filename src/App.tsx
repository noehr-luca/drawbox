import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { ask, message } from "@tauri-apps/plugin-dialog";
import {
  api,
  baseOf,
  displayName,
  drawingPaths,
  errorText,
  join,
  movedPath,
  parentOf,
  type Settings,
  type TreeNode,
  type WorkspaceChanged,
} from "./api";
import { refocusSoon } from "./boot";
import { Editor, type EditorHandle, type SaveState, type ViewState } from "./components/Editor";
import { SettingsView, type SettingsSection } from "./components/settings/SettingsView";
import { KeyCaps } from "./components/settings/ShortcutsPanel";
import { TooltipLayer } from "./components/Tooltip";
import { SearchPalette } from "./components/SearchPalette";
import { Sidebar, selectedFolder } from "./components/Sidebar";
import { StatusBar } from "./components/StatusBar";
import { TitleBar, type Tab } from "./components/TitleBar";
import { Setup, pickFolder } from "./components/Setup";
import { usePrefs } from "./prefs";
import { matchAction, recording } from "./shortcuts";
import type { CanvasMode } from "./theme";

type Session = {
  workspace: string;
  /** Drawing tabs have a path; the settings tab has kind "settings". */
  tabs: { path?: string; kind?: "settings"; view?: ViewState }[];
  /** Path of the active drawing, or "settings:" for the settings tab. */
  active: string | null;
  expanded: string[];
  sidebarCollapsed: boolean;
  settingsSection?: SettingsSection;
};

const SETTINGS_ACTIVE = "settings:";
const isDrawingTab = (t: Tab) => t.kind !== "settings";

let nextTabId = 1;
const newTabId = () => `tab${nextTabId++}`;

async function showError(e: unknown) {
  await message(errorText(e), { title: "Something went wrong", kind: "error" });
  refocusSoon();
}

export default function App() {
  const { prefs, update: updatePrefs, shortcuts } = usePrefs();
  const [settings, setSettings] = useState<Settings | null>(null);
  const [settingsSection, setSettingsSection] = useState<SettingsSection>("appearance");
  const [tree, setTree] = useState<TreeNode[]>([]);
  const [tabs, setTabs] = useState<Tab[]>([]);
  const [activeId, setActiveId] = useState<string | null>(null);
  const [expanded, setExpanded] = useState<Set<string>>(new Set());
  const [selected, setSelected] = useState<string | null>(null);
  const [renaming, setRenaming] = useState<string | null>(null);
  const [sidebarCollapsed, setSidebarCollapsed] = useState(false);
  const [searchOpen, setSearchOpen] = useState(false);
  const [statuses, setStatuses] = useState<Record<string, SaveState>>({});
  const statusesRef = useRef(statuses);
  statusesRef.current = statuses;
  const [zooms, setZooms] = useState<Record<string, number>>({});
  const [restored, setRestored] = useState(false);
  const initialViews = useRef<Map<string, ViewState>>(new Map());
  const handles = useRef<Map<string, EditorHandle>>(new Map());

  // Refs for event handlers registered once.
  const tabsRef = useRef(tabs);
  tabsRef.current = tabs;
  const activeRef = useRef(activeId);
  activeRef.current = activeId;

  const activeTab = tabs.find((t) => t.id === activeId) ?? null;

  // ------------------------------------------------------ bootstrap
  const refreshTree = useCallback(async () => {
    const t = await api.listTree();
    setTree(t);
    return t;
  }, []);

  const restoreSession = useCallback(
    async (s: Settings) => {
      const t = await refreshTree();
      const existing = drawingPaths(t);
      const raw = await api.loadSession().catch(() => null);
      let session: Session | null = null;
      try {
        session = raw ? (JSON.parse(raw) as Session) : null;
      } catch {
        session = null;
      }
      if (session && session.workspace === s.workspace) {
        const restoredTabs: Tab[] = [];
        let active: string | null = null;
        for (const st of session.tabs) {
          if (st.kind === "settings") {
            if (restoredTabs.some((x) => x.kind === "settings")) continue;
            const tab: Tab = { id: newTabId(), path: "", kind: "settings" };
            restoredTabs.push(tab);
            if (session.active === SETTINGS_ACTIVE) active = tab.id;
            continue;
          }
          const path = st.path ?? "";
          if (!existing.has(path) || restoredTabs.some((x) => x.path === path)) continue;
          const tab: Tab = { id: newTabId(), path };
          if (st.view) initialViews.current.set(tab.id, st.view);
          restoredTabs.push(tab);
          if (path === session.active) active = tab.id;
        }
        if (session.settingsSection) setSettingsSection(session.settingsSection);
        setTabs(restoredTabs);
        setActiveId(active ?? restoredTabs[0]?.id ?? null);
        setExpanded(new Set(session.expanded));
        setSidebarCollapsed(session.sidebarCollapsed);
      } else {
        setTabs([]);
        setActiveId(null);
        setExpanded(new Set());
      }
      setRestored(true);
    },
    [refreshTree],
  );

  useEffect(() => {
    void api.getSettings().then(async (s) => {
      document.title = s.appName;
      setSettings(s);
      if (s.workspace) await restoreSession(s).catch(showError);
    });
  }, [restoreSession]);

  // -------------------------------------------------------- session
  const sessionJson = useCallback(() => {
    if (!settings?.workspace) return null;
    const session: Session = {
      workspace: settings.workspace,
      tabs: tabsRef.current.map((t) =>
        isDrawingTab(t)
          ? { path: t.path, view: handles.current.get(t.id)?.view() ?? initialViews.current.get(t.id) }
          : { kind: "settings" as const },
      ),
      active: (() => {
        const a = tabsRef.current.find((t) => t.id === activeRef.current);
        return a ? (isDrawingTab(a) ? a.path : SETTINGS_ACTIVE) : null;
      })(),
      expanded: [...expanded],
      sidebarCollapsed,
      settingsSection,
    };
    return JSON.stringify(session);
  }, [settings, expanded, sidebarCollapsed, settingsSection]);

  useEffect(() => {
    if (!restored) return;
    const t = window.setTimeout(() => {
      const json = sessionJson();
      if (json) void api.saveSession(json).catch(() => {});
    }, 400);
    return () => window.clearTimeout(t);
  }, [restored, sessionJson, tabs, activeId]);

  // Scroll/zoom changes don't touch React state; persist them periodically.
  useEffect(() => {
    if (!restored) return;
    const i = window.setInterval(() => {
      const json = sessionJson();
      if (json) void api.saveSession(json).catch(() => {});
    }, 5000);
    return () => window.clearInterval(i);
  }, [restored, sessionJson]);

  /** Save every open drawing and the session. Resolves to false if any
   * drawing still has unsaved changes. */
  const flushAll = useCallback(async () => {
    const results = await Promise.all([...handles.current.values()].map((h) => h.flush().catch(() => false)));
    const json = sessionJson();
    if (json) await api.saveSession(json).catch(() => {});
    return results.every(Boolean);
  }, [sessionJson]);

  const flushRef = useRef(flushAll);
  flushRef.current = flushAll;
  useEffect(() => {
    // Closing the window (also Quit on macOS): write pending changes first,
    // and keep the window open if that fails unless the user insists.
    const un = getCurrentWindow().onCloseRequested(async (event) => {
      if (await flushRef.current()) return;
      const quit = await ask(
        "Some drawings have changes that could not be saved. The status bar of each tab shows why. Quit anyway and lose them?",
        { title: "Unsaved changes", kind: "warning", okLabel: "Quit anyway", cancelLabel: "Keep open" },
      );
      if (!quit) {
        event.preventDefault();
        refocusSoon();
      }
    });
    return () => void un.then((f) => f());
  }, []);

  // ----------------------------------------------------------- tabs
  const openPath = useCallback((path: string) => {
    const existing = tabsRef.current.find((t) => isDrawingTab(t) && t.path === path);
    if (existing) {
      setActiveId(existing.id);
      return;
    }
    const tab = { id: newTabId(), path };
    setTabs((ts) => [...ts, tab]);
    setActiveId(tab.id);
  }, []);

  const openSettings = useCallback((section?: SettingsSection) => {
    if (section) setSettingsSection(section);
    const existing = tabsRef.current.find((t) => t.kind === "settings");
    if (existing) {
      setActiveId(existing.id);
      return;
    }
    const tab: Tab = { id: newTabId(), path: "", kind: "settings" };
    tabsRef.current = [...tabsRef.current, tab];
    setTabs(tabsRef.current);
    setActiveId(tab.id);
  }, []);

  const removeTabs = useCallback((ids: string[]) => {
    if (ids.length === 0) return;
    const current = tabsRef.current;
    const remaining = current.filter((t) => !ids.includes(t.id));
    for (const id of ids) {
      const tab = current.find((t) => t.id === id);
      if (tab && isDrawingTab(tab)) void api.closeDrawing(tab.path);
      initialViews.current.delete(id);
    }
    tabsRef.current = remaining;
    setTabs(remaining);
    setActiveId((a) => {
      if (a && !ids.includes(a)) return a;
      const idx = current.findIndex((t) => t.id === a);
      return remaining[Math.min(Math.max(idx, 0), remaining.length - 1)]?.id ?? null;
    });
  }, []);

  const closeTab = useCallback(
    async (id: string) => {
      await handles.current.get(id)?.flush();
      removeTabs([id]);
    },
    [removeTabs],
  );

  const cycleTab = useCallback((delta: number) => {
    const ts = tabsRef.current;
    if (ts.length < 2) return;
    const i = ts.findIndex((t) => t.id === activeRef.current);
    setActiveId(ts[(i + delta + ts.length) % ts.length].id);
  }, []);

  /** A drawing or folder moved (by us or anyone): tabs, selection and
   * expanded folders follow. */
  const applyMove = useCallback((from: string, to: string) => {
    // Update the ref right away: a tree refresh may check tabs before React re-renders.
    const next = tabsRef.current.map((t) =>
      isDrawingTab(t) ? { ...t, path: movedPath(t.path, from, to) ?? t.path } : t,
    );
    tabsRef.current = next;
    setTabs(next);
    setSelected((s) => (s ? (movedPath(s, from, to) ?? s) : s));
    setExpanded((ex) => new Set([...ex].map((p) => movedPath(p, from, to) ?? p)));
  }, []);

  /** Close tabs whose file is gone (deleted or moved away by anyone).
   * Unsaved changes in them are first written to a "(recovered)" drawing;
   * if even that fails, the tab stays open so nothing is lost. */
  const closeMissing = useCallback(
    async (t: TreeNode[]) => {
      const existing = drawingPaths(t);
      const gone = tabsRef.current.filter((tab) => isDrawingTab(tab) && !existing.has(tab.path));
      const close: string[] = [];
      const recovered: string[] = [];
      for (const tab of gone) {
        const kind = statusesRef.current[tab.id]?.kind;
        const handle = handles.current.get(tab.id);
        if (handle && (kind === "dirty" || kind === "saving" || kind === "error")) {
          try {
            recovered.push(`“${displayName(tab.path)}” → “${displayName(await handle.recover())}”`);
          } catch (e) {
            const msg = `File is gone and recovery failed: ${errorText(e)}`;
            setStatuses((m) => ({ ...m, [tab.id]: { kind: "error", message: msg } }));
            continue;
          }
        }
        close.push(tab.id);
      }
      removeTabs(close);
      if (recovered.length) {
        await refreshTree().catch(() => {});
        await message(
          `These drawings were deleted or moved by another program while they had unsaved changes. Their contents were saved as new drawings:\n\n${recovered.join("\n")}`,
          { title: "Unsaved changes recovered", kind: "info" },
        );
        refocusSoon();
      }
    },
    [refreshTree, removeTabs],
  );

  // --------------------------------------------------- file actions
  const expand = (path: string) =>
    setExpanded((ex) => {
      const next = new Set(ex);
      for (let p = path; p; p = parentOf(p)) next.add(p);
      return next;
    });

  const canvasBgRef = useRef(prefs.theme.colors.canvasBg);
  canvasBgRef.current = prefs.theme.colors.canvasBg;

  const actions = useMemo(
    () => ({
      open: openPath,
      newDrawing: async (dir: string) => {
        try {
          const path = await api.createDrawing(dir, canvasBgRef.current);
          await refreshTree();
          expand(dir);
          setSelected(path);
          openPath(path);
        } catch (e) {
          void showError(e);
        }
      },
      newFolder: async (parent: string) => {
        try {
          const path = await api.createFolder(parent);
          await refreshTree();
          expand(parent);
          setSelected(path);
          setRenaming(path);
        } catch (e) {
          void showError(e);
        }
      },
      rename: async (path: string, name: string) => {
        if (name.includes("/") || name.includes("\\")) {
          void showError("Names cannot contain slashes");
          return;
        }
        try {
          const to = await api.moveEntry(path, join(parentOf(path), name));
          applyMove(path, to);
          await refreshTree();
        } catch (e) {
          void showError(e);
        }
      },
      move: async (from: string, toDir: string) => {
        try {
          const to = await api.moveEntry(from, join(toDir, baseOf(from)));
          applyMove(from, to);
          expand(toDir);
          await refreshTree();
        } catch (e) {
          void showError(e);
        }
      },
      remove: async (path: string) => {
        const ok = await ask(`Move “${displayName(path)}” to the trash?`, {
          title: "Move to trash",
          kind: "warning",
          okLabel: "Move to trash",
          cancelLabel: "Cancel",
        });
        refocusSoon();
        if (!ok) return;
        try {
          removeTabs(
            tabsRef.current.filter((t) => isDrawingTab(t) && movedPath(t.path, path, path) !== null).map((t) => t.id),
          );
          await api.deleteEntry(path);
          await closeMissing(await refreshTree());
        } catch (e) {
          void showError(e);
        }
      },
    }),
    [applyMove, closeMissing, openPath, refreshTree, removeTabs],
  );

  // ------------------------------------------------ external changes
  useEffect(() => {
    const un = listen<WorkspaceChanged>("workspace-changed", async ({ payload }) => {
      for (const [from, to] of payload.moves) applyMove(from, to);
      if (payload.tree || payload.moves.length) {
        try {
          await closeMissing(await refreshTree());
        } catch {
          /* workspace gone; the next event or restart will tell */
        }
      }
      for (const path of payload.changed) {
        for (const t of tabsRef.current) {
          if (isDrawingTab(t) && t.path === path) void handles.current.get(t.id)?.syncFromDisk();
        }
      }
    });
    return () => void un.then((f) => f());
  }, [applyMove, closeMissing, refreshTree]);

  // The tree follows the active tab: select it and reveal its folder.
  const activePath = activeTab && isDrawingTab(activeTab) ? activeTab.path : null;
  useEffect(() => {
    if (!activePath) return;
    setSelected(activePath);
    const dir = parentOf(activePath);
    if (dir) expand(dir);
    // expand only touches state setters
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [activePath]);

  // Native dialogs (file pickers, confirmations) leave WebKitGTK without a
  // focused element, so canvas shortcuts stop working until a click. Give
  // focus back to the active editor when the window regains it.
  useEffect(() => {
    const onFocus = () => {
      window.setTimeout(() => {
        const el = document.activeElement;
        if (!el || el === document.body) {
          const id = activeRef.current;
          if (id) handles.current.get(id)?.focus();
        }
      }, 0);
    };
    window.addEventListener("focus", onFocus);
    const onRefocus = () => {
      const id = activeRef.current;
      if (id) handles.current.get(id)?.focus();
    };
    window.addEventListener("app:refocus", onRefocus);
    return () => {
      window.removeEventListener("focus", onFocus);
      window.removeEventListener("app:refocus", onRefocus);
    };
  }, []);

  // Files dropped from a file manager. On Linux, WebKitGTK gives the page
  // neither File objects nor paths for these, so the native drag-drop handler
  // is enabled there (tauri.linux.conf.json) and its paths are routed to the
  // editor under the drop point. Other platforms deliver files to the page
  // and Excalidraw handles them itself.
  useEffect(() => {
    const un = getCurrentWebview().onDragDropEvent((event) => {
      if (event.payload.type !== "drop") return;
      const { paths, position } = event.payload;
      const dpr = window.devicePixelRatio || 1;
      const clientX = position.x / dpr;
      const clientY = position.y / dpr;
      const id = activeRef.current;
      const overEditor = document.elementFromPoint(clientX, clientY)?.closest(".editor");
      if (id && overEditor) handles.current.get(id)?.insertFiles(paths, clientX, clientY);
    });
    return () => void un.then((f) => f());
  }, []);

  // ------------------------------------------------------ shortcuts
  // App shortcuts come from the user's settings (Settings › Shortcuts).
  const shortcutState = useRef({ actions, selectedDir: "", closeTab, cycleTab, shortcuts, openSettings });
  shortcutState.current = {
    actions,
    selectedDir: selectedFolder(tree, selected),
    closeTab,
    cycleTab,
    shortcuts,
    openSettings,
  };
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (recording.active) return;
      const s = shortcutState.current;
      const action = matchAction(e, s.shortcuts);
      if (!action) return;
      e.preventDefault();
      e.stopPropagation();
      const active = activeRef.current;
      switch (action) {
        case "search":
          setSearchOpen(true);
          break;
        case "newDrawing":
          void s.actions.newDrawing(s.selectedDir);
          break;
        case "closeTab":
          if (active) void s.closeTab(active);
          break;
        case "nextTab":
          s.cycleTab(1);
          break;
        case "prevTab":
          s.cycleTab(-1);
          break;
        case "saveNow":
          // Autosave is on; this just saves now (instead of Excalidraw's
          // "save to file" dialog, which this app doesn't use).
          if (active) void handles.current.get(active)?.flush();
          break;
        case "toggleSidebar":
          setSidebarCollapsed((c) => !c);
          break;
        case "openSettings":
          s.openSettings();
          break;
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, []);

  // Excalidraw's Ctrl+S would otherwise open a save dialog when "Save now"
  // is reassigned; keep it inert.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && !e.altKey && e.code === "KeyS" && !recording.active) {
        e.preventDefault();
        e.stopPropagation();
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, []);

  const setCanvasMode = useCallback(
    (mode: CanvasMode) =>
      updatePrefs((p) =>
        p.theme.colors.canvasMode === mode
          ? p
          : { ...p, theme: { ...p.theme, preset: "custom", colors: { ...p.theme.colors, canvasMode: mode } } },
      ),
    [updatePrefs],
  );

  // --------------------------------------------- editor callbacks
  const onStatus = useCallback((id: string, s: SaveState) => setStatuses((m) => ({ ...m, [id]: s })), []);
  const onZoom = useCallback((id: string, z: number) => setZooms((m) => (m[id] === z ? m : { ...m, [id]: z })), []);
  const onHandle = useCallback((id: string, h: EditorHandle | null) => {
    if (h) handles.current.set(id, h);
    else handles.current.delete(id);
  }, []);

  const dirty = useMemo(
    () =>
      new Set(
        Object.entries(statuses)
          .filter(([, s]) => s.kind === "dirty" || s.kind === "saving")
          .map(([id]) => id),
      ),
    [statuses],
  );

  const changeWorkspace = useCallback(async () => {
    try {
      const path = await pickFolder("Choose or create a workspace folder", settings?.workspace ?? undefined);
      if (!path) return;
      if (!(await flushAll())) {
        const go = await ask("Some drawings have changes that could not be saved. Switch workspaces anyway and lose them?", {
          title: "Unsaved changes",
          kind: "warning",
          okLabel: "Switch anyway",
          cancelLabel: "Cancel",
        });
        refocusSoon();
        if (!go) return;
      }
      for (const t of tabsRef.current) void api.closeDrawing(t.path);
      const root = await api.setWorkspace(path);
      const s = { ...(settings as Settings), workspace: root };
      setSettings(s);
      setSelected(null);
      await restoreSession(s);
    } catch (e) {
      void showError(e);
    }
  }, [flushAll, restoreSession, settings]);

  const toggleDecorations = useCallback(async () => {
    if (!settings) return;
    const next = !settings.nativeDecorations;
    try {
      await api.setNativeDecorations(next);
      setSettings({ ...settings, nativeDecorations: next });
    } catch (e) {
      void showError(e);
    }
  }, [settings]);

  // ---------------------------------------------------------- render
  if (!settings) return <div className="app loading" />;

  if (!settings.workspace) {
    return (
      <div className="app no-sidebar">
        <TitleBar
          tabs={[]}
          activeId={null}
          dirty={new Set()}
          minimal
          showWindowControls={!settings.nativeDecorations}
          onActivate={() => {}}
          onClose={() => {}}
          onNew={() => {}}
          onToggleSidebar={() => {}}
        />
        <TooltipLayer />
        <Setup
          appName={settings.appName}
          defaultWorkspace={settings.defaultWorkspace}
          onDone={async (path) => {
            const root = await api.setWorkspace(path);
            const s = { ...settings, workspace: root };
            setSettings(s);
            await restoreSession(s);
          }}
        />
      </div>
    );
  }

  const activeDrawing = activeTab && isDrawingTab(activeTab) ? activeTab : null;
  const active = activeDrawing ? handles.current.get(activeDrawing.id) : undefined;
  const hasSettingsTab = tabs.some((t) => t.kind === "settings");

  return (
    <div className={`app ${sidebarCollapsed ? "no-sidebar" : ""}`}>
      <TitleBar
        tabs={tabs}
        activeId={activeId}
        dirty={dirty}
        showWindowControls={!settings.nativeDecorations}
        onActivate={setActiveId}
        onClose={(id) => void closeTab(id)}
        onNew={() => void actions.newDrawing(selectedFolder(tree, selected))}
        onToggleSidebar={() => setSidebarCollapsed((c) => !c)}
      />
      {!sidebarCollapsed && (
        <Sidebar
          workspaceName={settings.workspace}
          tree={tree}
          expanded={expanded}
          selected={selected}
          activePath={activePath}
          renaming={renaming}
          setRenaming={setRenaming}
          onToggle={(p) =>
            setExpanded((ex) => {
              const next = new Set(ex);
              if (next.has(p)) next.delete(p);
              else next.add(p);
              return next;
            })
          }
          onSelect={setSelected}
          actions={actions}
          onChangeWorkspace={() => void changeWorkspace()}
          onOpenSearch={() => setSearchOpen(true)}
          nativeDecorations={settings.nativeDecorations}
          onToggleDecorations={() => void toggleDecorations()}
          onOpenSettings={() => openSettings()}
        />
      )}
      <main className="editors">
        {tabs.filter(isDrawingTab).map((t) => (
          <Editor
            key={t.id}
            tabId={t.id}
            path={t.path}
            active={t.id === activeId}
            initialView={initialViews.current.get(t.id)}
            canvasMode={prefs.theme.colors.canvasMode}
            onCanvasModeChange={setCanvasMode}
            onStatus={onStatus}
            onZoom={onZoom}
            onHandle={onHandle}
          />
        ))}
        {hasSettingsTab && (
          <SettingsView
            active={activeTab?.kind === "settings"}
            section={settingsSection}
            onSection={setSettingsSection}
          />
        )}
        {tabs.length === 0 && (
          <div className="empty-state">
            <p>No drawing open</p>
            <p className="hint">
              Pick one in the sidebar
              {shortcuts.search && (
                <>
                  , press <KeyCaps keys={shortcuts.search} /> to search
                </>
              )}
              {shortcuts.newDrawing && (
                <>
                  , or <KeyCaps keys={shortcuts.newDrawing} /> for a new drawing
                </>
              )}
              .
            </p>
          </div>
        )}
      </main>
      <StatusBar
        status={activeDrawing ? (statuses[activeDrawing.id] ?? null) : null}
        zoom={activeDrawing ? (zooms[activeDrawing.id] ?? null) : null}
        onZoomOut={() => active?.zoomBy(-0.1)}
        onZoomIn={() => active?.zoomBy(0.1)}
        onZoomReset={() => active?.zoomTo(1)}
        onFit={() => active?.fit()}
      />
      {searchOpen && <SearchPalette onOpen={openPath} onClose={() => setSearchOpen(false)} />}
      <TooltipLayer />
    </div>
  );
}
