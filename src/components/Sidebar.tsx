// Workspace tree: folders first, alphabetical (sorted by the backend),
// expandable, with context actions and drag-to-move.
import { useEffect, useState, type DragEvent, type MouseEvent } from "react";
import { displayName, join, osBaseName, parentOf, type TreeNode } from "../api";
import { ContextMenu, type MenuItem } from "./ContextMenu";
import { Icon } from "./icons";

const DND_TYPE = "application/x-drawing-path";

export type SidebarActions = {
  open: (path: string) => void;
  newDrawing: (dir: string) => void;
  newFolder: (parent: string) => void;
  rename: (path: string, newName: string) => void;
  remove: (path: string) => void;
  move: (from: string, toDir: string) => void;
};

type Props = {
  workspaceName: string;
  tree: TreeNode[];
  expanded: Set<string>;
  selected: string | null;
  activePath: string | null;
  renaming: string | null;
  setRenaming: (path: string | null) => void;
  onToggle: (path: string) => void;
  onSelect: (path: string | null) => void;
  actions: SidebarActions;
  onChangeWorkspace: () => void;
  onOpenSearch: () => void;
  nativeDecorations: boolean;
  onToggleDecorations: () => void;
  onOpenSettings: () => void;
};

type Menu = { x: number; y: number; items: MenuItem[] };

export function Sidebar(props: Props) {
  const { tree, expanded, selected, activePath, actions } = props;
  const [menu, setMenu] = useState<Menu | null>(null);
  const [dropTarget, setDropTarget] = useState<string | null>(null);

  // A drop or cancelled drag anywhere ends the highlight (the dragged row
  // may have been unmounted by the move, so its dragend never fires).
  useEffect(() => {
    const clear = () => setDropTarget(null);
    window.addEventListener("drop", clear);
    window.addEventListener("dragend", clear);
    return () => {
      window.removeEventListener("drop", clear);
      window.removeEventListener("dragend", clear);
    };
  }, []);

  const menuFor = (node: TreeNode | null): MenuItem[] => {
    if (!node) {
      return [
        { label: "New drawing", onSelect: () => actions.newDrawing("") },
        { label: "New folder", onSelect: () => actions.newFolder("") },
      ];
    }
    const common: MenuItem[] = [
      { label: "Rename", onSelect: () => props.setRenaming(node.path) },
      { label: "Move to trash", danger: true, onSelect: () => actions.remove(node.path) },
    ];
    if (node.kind === "folder") {
      return [
        { label: "New drawing", onSelect: () => actions.newDrawing(node.path) },
        { label: "New folder", onSelect: () => actions.newFolder(node.path) },
        "separator",
        ...common,
      ];
    }
    return [
      { label: "Open", onSelect: () => actions.open(node.path) },
      { label: "New drawing here", onSelect: () => actions.newDrawing(parentOf(node.path)) },
      "separator",
      ...common,
    ];
  };

  const openMenu = (e: MouseEvent, node: TreeNode | null) => {
    e.preventDefault();
    e.stopPropagation();
    props.onSelect(node?.path ?? null);
    setMenu({ x: e.clientX, y: e.clientY, items: menuFor(node) });
  };

  // ------------------------------------------------------- drag & drop
  const canDrop = (from: string, toDir: string) =>
    from !== toDir && parentOf(from) !== toDir && !toDir.startsWith(from + "/");

  const onDragOver = (e: DragEvent, toDir: string) => {
    if (!e.dataTransfer.types.includes(DND_TYPE)) return;
    e.preventDefault();
    e.stopPropagation();
    e.dataTransfer.dropEffect = "move";
    setDropTarget(toDir);
  };

  const onDrop = (e: DragEvent, toDir: string) => {
    const from = e.dataTransfer.getData(DND_TYPE);
    setDropTarget(null);
    if (!from) return;
    e.preventDefault();
    e.stopPropagation();
    if (canDrop(from, toDir)) actions.move(from, toDir);
  };

  const renderNode = (node: TreeNode, depth: number) => {
    const isFolder = node.kind === "folder";
    const isOpen = expanded.has(node.path);
    const classes = [
      "tree-row",
      selected === node.path ? "selected" : "",
      activePath === node.path ? "active" : "",
      dropTarget === node.path ? "drop-target" : "",
    ].join(" ");
    return (
      <li key={node.path} role="treeitem" aria-expanded={isFolder ? isOpen : undefined}>
        <div
          className={classes}
          style={{ paddingLeft: 8 + depth * 14 }}
          draggable={props.renaming !== node.path}
          data-tooltip={node.path}
          onDragStart={(e) => {
            e.dataTransfer.setData(DND_TYPE, node.path);
            e.dataTransfer.effectAllowed = "move";
          }}
          onDragEnd={() => setDropTarget(null)}
          onDragOver={isFolder ? (e) => onDragOver(e, node.path) : undefined}
          onDragLeave={isFolder ? () => setDropTarget((t) => (t === node.path ? null : t)) : undefined}
          onDrop={isFolder ? (e) => onDrop(e, node.path) : undefined}
          onClick={() => {
            props.onSelect(node.path);
            if (isFolder) props.onToggle(node.path);
            else actions.open(node.path);
          }}
          onContextMenu={(e) => openMenu(e, node)}
        >
          <span className={`chevron ${isOpen ? "open" : ""}`}>{isFolder && <Icon.Chevron width={12} height={12} />}</span>
          {isFolder ? <Icon.Folder className="tree-icon" /> : <Icon.Drawing className="tree-icon" />}
          {props.renaming === node.path ? (
            <RenameInput
              initial={isFolder ? node.name : displayName(node.path)}
              onDone={(name) => {
                props.setRenaming(null);
                if (name && name !== (isFolder ? node.name : displayName(node.path))) actions.rename(node.path, name);
              }}
            />
          ) : (
            <span className="tree-name">{isFolder ? node.name : displayName(node.path)}</span>
          )}
        </div>
        {isFolder && isOpen && node.children && node.children.length > 0 && (
          <ul role="group">{node.children.map((c) => renderNode(c, depth + 1))}</ul>
        )}
      </li>
    );
  };

  return (
    <aside className="sidebar">
      <div className="sidebar-header">
        <span className="sidebar-title" data-tooltip={props.workspaceName}>
          {osBaseName(props.workspaceName)}
        </span>
        <button className="icon-button" data-tooltip="Search" onClick={props.onOpenSearch}>
          <Icon.Search />
        </button>
        <button className="icon-button" data-tooltip="New folder" onClick={() => actions.newFolder(selectedFolder(tree, selected))}>
          <Icon.NewFolder />
        </button>
        <button
          className="icon-button"
          data-tooltip="More"
          onClick={(e) =>
            setMenu({
              x: e.clientX,
              y: e.clientY,
              items: [
                { label: "Settings…", onSelect: props.onOpenSettings },
                "separator",
                { label: "Change workspace folder…", onSelect: props.onChangeWorkspace },
                {
                  label: props.nativeDecorations ? "Use custom title bar" : "Use native window frame",
                  onSelect: props.onToggleDecorations,
                },
              ],
            })
          }
        >
          <Icon.More />
        </button>
      </div>
      <div
        className={`tree ${dropTarget === "" ? "drop-target" : ""}`}
        role="tree"
        onContextMenu={(e) => openMenu(e, null)}
        onClick={(e) => e.target === e.currentTarget && props.onSelect(null)}
        onDragOver={(e) => onDragOver(e, "")}
        onDragLeave={(e) => e.target === e.currentTarget && setDropTarget(null)}
        onDrop={(e) => onDrop(e, "")}
      >
        {tree.length === 0 ? (
          <div className="tree-empty">
            No drawings yet.
            <button className="link-button" onClick={() => actions.newDrawing("")}>
              Create one
            </button>
          </div>
        ) : (
          <ul>{tree.map((n) => renderNode(n, 0))}</ul>
        )}
      </div>
      {menu && <ContextMenu {...menu} onClose={() => setMenu(null)} />}
    </aside>
  );
}

function RenameInput({ initial, onDone }: { initial: string; onDone: (name: string | null) => void }) {
  const [value, setValue] = useState(initial);
  return (
    <input
      className="rename-input"
      autoFocus
      value={value}
      onFocus={(e) => e.currentTarget.select()}
      onChange={(e) => setValue(e.target.value)}
      onClick={(e) => e.stopPropagation()}
      onKeyDown={(e) => {
        e.stopPropagation();
        if (e.key === "Enter") onDone(value.trim());
        if (e.key === "Escape") onDone(null);
      }}
      onBlur={() => onDone(value.trim())}
    />
  );
}

/** Folder that "new" actions target: the selected folder, or the parent of
 * the selected drawing, or the root. */
export function selectedFolder(tree: TreeNode[], selected: string | null): string {
  if (!selected) return "";
  const find = (nodes: TreeNode[]): TreeNode | null => {
    for (const n of nodes) {
      if (n.path === selected) return n;
      const c = n.children && find(n.children);
      if (c) return c;
    }
    return null;
  };
  const node = find(tree);
  if (!node) return "";
  return node.kind === "folder" ? node.path : parentOf(node.path);
}

export { join };
