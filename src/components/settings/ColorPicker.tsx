// In-app colour picker popover (the webview's native <input type=color>
// opens a GTK dialog that ignores the app theme). Saturation/value square,
// hue slider and theme swatches; every change applies immediately.
import { useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent, type PointerEvent } from "react";
import { createPortal } from "react-dom";
import { hexToHsv, hsvToHex, normalizeHex } from "../../theme";

type Props = {
  anchor: HTMLElement;
  label: string;
  value: string;
  swatches: string[];
  onChange: (hex: string) => void;
  onClose: () => void;
};

const WIDTH = 244;
const clamp = (v: number) => Math.min(1, Math.max(0, v));

export function ColorPicker({ anchor, label, value, swatches, onChange, onClose }: Props) {
  const [hsv, setHsv] = useState(() => hexToHsv(value));
  const [pos, setPos] = useState<{ left: number; top: number } | null>(null);
  const root = useRef<HTMLDivElement>(null);
  const svRef = useRef<HTMLDivElement>(null);
  const hueRef = useRef<HTMLDivElement>(null);

  // Follow outside changes (hex field, reset) without losing the hue of greys.
  useEffect(() => {
    if (hsvToHex(...hsv) !== value) setHsv(hexToHsv(value));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [value]);

  const set = (next: [number, number, number]) => {
    setHsv(next);
    const hex = hsvToHex(...next);
    if (hex !== value) onChange(hex);
  };

  // Place below the swatch, right-aligned; flip above when there's no room.
  useLayoutEffect(() => {
    const r = anchor.getBoundingClientRect();
    const h = root.current?.offsetHeight ?? 300;
    const left = Math.min(Math.max(8, r.right - WIDTH), window.innerWidth - WIDTH - 8);
    const below = r.bottom + 6 + h <= window.innerHeight - 8;
    setPos({ left, top: below ? r.bottom + 6 : Math.max(8, r.top - 6 - h) });
  }, [anchor]);

  useEffect(() => {
    const onDown = (e: Event) => {
      const t = e.target as Node;
      if (!root.current?.contains(t) && !anchor.contains(t)) onClose();
    };
    const onKey = (e: globalThis.KeyboardEvent) => {
      if (e.key === "Escape" || (e.key === "Enter" && !(e.target instanceof HTMLInputElement))) {
        e.preventDefault();
        e.stopPropagation();
        onClose();
        anchor.focus();
      }
    };
    const onScroll = (e: Event) => {
      if (!root.current?.contains(e.target as Node)) onClose();
    };
    document.addEventListener("pointerdown", onDown, true);
    window.addEventListener("keydown", onKey, true);
    document.addEventListener("scroll", onScroll, true);
    window.addEventListener("resize", onClose);
    window.addEventListener("blur", onClose);
    return () => {
      document.removeEventListener("pointerdown", onDown, true);
      window.removeEventListener("keydown", onKey, true);
      document.removeEventListener("scroll", onScroll, true);
      window.removeEventListener("resize", onClose);
      window.removeEventListener("blur", onClose);
    };
  }, [anchor, onClose]);

  useEffect(() => svRef.current?.focus({ preventScroll: true }), []);

  const drag = (ref: { current: HTMLDivElement | null }, apply: (x: number, y: number) => void) => (e: PointerEvent) => {
    const el = ref.current;
    if (!el || e.button !== 0) return;
    e.preventDefault();
    el.focus({ preventScroll: true });
    el.setPointerCapture(e.pointerId);
    const move = (ev: { clientX: number; clientY: number }) => {
      const r = el.getBoundingClientRect();
      apply(clamp((ev.clientX - r.left) / r.width), clamp((ev.clientY - r.top) / r.height));
    };
    move(e);
    const onMove = (ev: globalThis.PointerEvent) => move(ev);
    const onUp = () => {
      el.removeEventListener("pointermove", onMove);
      el.removeEventListener("pointerup", onUp);
      el.removeEventListener("pointercancel", onUp);
    };
    el.addEventListener("pointermove", onMove);
    el.addEventListener("pointerup", onUp);
    el.addEventListener("pointercancel", onUp);
  };

  const [h, s, v] = hsv;
  const step = (e: KeyboardEvent) => (e.shiftKey ? 0.1 : 0.01);
  const onSvKey = (e: KeyboardEvent) => {
    const d = step(e);
    const map: Record<string, [number, number]> = {
      ArrowLeft: [-d, 0],
      ArrowRight: [d, 0],
      ArrowUp: [0, d],
      ArrowDown: [0, -d],
    };
    const m = map[e.key];
    if (!m) return;
    e.preventDefault();
    set([h, clamp(s + m[0]), clamp(v + m[1])]);
  };
  const onHueKey = (e: KeyboardEvent) => {
    const d = e.shiftKey ? 30 : 3;
    const delta = e.key === "ArrowLeft" || e.key === "ArrowDown" ? -d : e.key === "ArrowRight" || e.key === "ArrowUp" ? d : 0;
    if (!delta) return;
    e.preventDefault();
    set([(h + delta + 360) % 360, s, v]);
  };

  const unique = [...new Set(swatches.map((c) => normalizeHex(c)).filter((c): c is string => !!c))];

  return createPortal(
    <div
      ref={root}
      className="color-picker"
      role="dialog"
      aria-label={`${label} colour`}
      style={{ width: WIDTH, left: pos?.left ?? -9999, top: pos?.top ?? 0, visibility: pos ? undefined : "hidden" }}
    >
      <div
        ref={svRef}
        className="cp-sv"
        style={{ background: `hsl(${h} 100% 50%)` }}
        tabIndex={0}
        role="slider"
        aria-label="Saturation and brightness"
        aria-valuetext={`saturation ${Math.round(s * 100)}%, brightness ${Math.round(v * 100)}%`}
        onPointerDown={drag(svRef, (x, y) => set([h, x, 1 - y]))}
        onKeyDown={onSvKey}
      >
        <div className="cp-sv-white" />
        <div className="cp-sv-black" />
        <span className="cp-thumb" style={{ left: `${s * 100}%`, top: `${(1 - v) * 100}%`, background: value }} />
      </div>
      <div
        ref={hueRef}
        className="cp-hue"
        tabIndex={0}
        role="slider"
        aria-label="Hue"
        aria-valuemin={0}
        aria-valuemax={360}
        aria-valuenow={Math.round(h)}
        onPointerDown={drag(hueRef, (x) => set([x * 359.9, s, v]))}
        onKeyDown={onHueKey}
      >
        <span className="cp-thumb" style={{ left: `${(h / 360) * 100}%`, top: "50%", background: `hsl(${h} 100% 50%)` }} />
      </div>
      {unique.length > 0 && (
        <div className="cp-swatches" aria-label="Theme colours">
          {unique.map((c) => (
            <button
              key={c}
              className={`cp-swatch ${c === value ? "active" : ""}`}
              style={{ background: c }}
              aria-label={c}
              data-tooltip={c}
              onClick={() => {
                setHsv(hexToHsv(c));
                if (c !== value) onChange(c);
              }}
            />
          ))}
        </div>
      )}
    </div>,
    document.body,
  );
}
