// Themed tooltips for elements with a `data-tooltip` attribute (native
// `title` tooltips are drawn by GTK and ignore the app theme). One shared,
// fixed-position bubble, so it is never clipped by scrolling containers.
import { useEffect, useRef, useState } from "react";

type Tip = { text: string; x: number; y: number; below: boolean };

const DELAY_MS = 450;

export function TooltipLayer() {
  const [tip, setTip] = useState<Tip | null>(null);
  const timer = useRef<number | null>(null);
  const current = useRef<Element | null>(null);

  useEffect(() => {
    const clear = () => {
      if (timer.current !== null) window.clearTimeout(timer.current);
      timer.current = null;
      current.current = null;
      setTip(null);
    };
    const onOver = (e: PointerEvent) => {
      const el = (e.target as Element | null)?.closest?.("[data-tooltip]") ?? null;
      if (el === current.current) return;
      clear();
      if (!el) return;
      const text = el.getAttribute("data-tooltip");
      if (!text) return;
      current.current = el;
      timer.current = window.setTimeout(() => {
        if (!el.isConnected) return;
        const r = el.getBoundingClientRect();
        const below = r.bottom + 40 < window.innerHeight;
        setTip({ text, x: r.left + r.width / 2, y: below ? r.bottom + 6 : r.top - 6, below });
      }, DELAY_MS);
    };
    document.addEventListener("pointerover", onOver);
    document.addEventListener("pointerdown", clear, true);
    document.addEventListener("keydown", clear, true);
    document.addEventListener("scroll", clear, true);
    window.addEventListener("blur", clear);
    return () => {
      clear();
      document.removeEventListener("pointerover", onOver);
      document.removeEventListener("pointerdown", clear, true);
      document.removeEventListener("keydown", clear, true);
      document.removeEventListener("scroll", clear, true);
      window.removeEventListener("blur", clear);
    };
  }, []);

  if (!tip) return null;
  // Keep the bubble inside the window horizontally.
  const left = Math.min(Math.max(tip.x, 12), window.innerWidth - 12);
  return (
    <div
      className={`tooltip ${tip.below ? "below" : "above"}`}
      role="tooltip"
      style={{ left, top: tip.y }}
      ref={(node) => {
        if (!node) return;
        const r = node.getBoundingClientRect();
        const shift = r.right > window.innerWidth - 8 ? window.innerWidth - 8 - r.right : r.left < 8 ? 8 - r.left : 0;
        if (shift) node.style.marginLeft = `${shift}px`;
      }}
    >
      {tip.text}
    </div>
  );
}
