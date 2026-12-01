// Quick search (Ctrl+P): fuzzy over names, paths and text inside drawings.
import { useEffect, useRef, useState } from "react";
import { api, errorText, parentOf, type SearchHit } from "../api";
import { Icon } from "./icons";

type Props = { onOpen: (path: string) => void; onClose: () => void };

export function SearchPalette({ onOpen, onClose }: Props) {
  const [query, setQuery] = useState("");
  const [hits, setHits] = useState<SearchHit[]>([]);
  const [index, setIndex] = useState(0);
  const [error, setError] = useState<string | null>(null);
  const listRef = useRef<HTMLUListElement>(null);

  useEffect(() => {
    let stale = false;
    const t = window.setTimeout(() => {
      api
        .search(query)
        .then((h) => {
          if (stale) return;
          setHits(h);
          setIndex(0);
          setError(null);
        })
        .catch((e) => !stale && setError(errorText(e)));
    }, 60);
    return () => {
      stale = true;
      window.clearTimeout(t);
    };
  }, [query]);

  useEffect(() => {
    listRef.current?.children[index]?.scrollIntoView({ block: "nearest" });
  }, [index]);

  const choose = (hit: SearchHit | undefined) => {
    if (!hit) return;
    onClose();
    onOpen(hit.path);
  };

  return (
    <div className="palette-backdrop" onMouseDown={onClose}>
      <div className="palette" onMouseDown={(e) => e.stopPropagation()} role="dialog" aria-label="Search drawings">
        <div className="palette-input">
          <Icon.Search />
          <input
            autoFocus
            placeholder="Search drawings by name, folder or text…"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "ArrowDown") {
                e.preventDefault();
                setIndex((i) => Math.min(i + 1, hits.length - 1));
              } else if (e.key === "ArrowUp") {
                e.preventDefault();
                setIndex((i) => Math.max(i - 1, 0));
              } else if (e.key === "Enter") {
                e.preventDefault();
                choose(hits[index]);
              } else if (e.key === "Escape") {
                e.preventDefault();
                onClose();
              }
            }}
          />
        </div>
        <ul className="palette-results" ref={listRef} role="listbox">
          {hits.map((h, i) => (
            <li
              key={h.path}
              role="option"
              aria-selected={i === index}
              className={i === index ? "selected" : undefined}
              onMouseEnter={() => setIndex(i)}
              onClick={() => choose(h)}
            >
              <div className="hit-main">
                <span className="hit-name">{h.name}</span>
                <span className="hit-path">{parentOf(h.path)}</span>
              </div>
              {h.snippet && <div className="hit-snippet">“{h.snippet}”</div>}
            </li>
          ))}
          {hits.length === 0 && !error && <li className="palette-empty">No matching drawings</li>}
          {error && <li className="palette-empty">{error}</li>}
        </ul>
      </div>
    </div>
  );
}
