import { useLayoutEffect, useRef, useState } from "react";
import type { ReactNode, RefObject } from "react";
import { createPortal } from "react-dom";
import { placePopover } from "../popover";
import styles from "./Popover.module.css";

const GAP = 4;

export function Popover({ anchor, children }: { anchor: RefObject<HTMLElement | null>; children: ReactNode }) {
  const box = useRef<HTMLDivElement>(null);
  const [at, setAt] = useState<{ left: number; top: number } | null>(null);
  const stage = anchor.current?.closest<HTMLElement>("[data-stage]") ?? null;

  useLayoutEffect(() => {
    const el = box.current;
    const from = anchor.current;
    if (!el || !from || !stage) return;
    const place = () => {
      const s = stage.getBoundingClientRect();
      const a = from.getBoundingClientRect();
      const mine = el.getBoundingClientRect();
      setAt(
        placePopover(
          { left: a.left - s.left, top: a.top - s.top, width: a.width, height: a.height },
          { width: mine.width, height: mine.height },
          { left: 0, top: 0, width: s.width, height: s.height },
          GAP,
        ),
      );
    };
    place();
    const watch = new ResizeObserver(place);
    watch.observe(el);
    document.addEventListener("scroll", place, true);
    window.addEventListener("resize", place);
    return () => {
      watch.disconnect();
      document.removeEventListener("scroll", place, true);
      window.removeEventListener("resize", place);
    };
  }, [anchor, stage, children]);

  if (!stage) return null;
  return createPortal(
    <div
      ref={box}
      data-ui="popover"
      className={styles.popover}
      onClick={(e) => e.stopPropagation()}
      style={{ left: at?.left ?? 0, top: at?.top ?? 0, opacity: at ? 1 : 0 }}
    >
      {children}
    </div>,
    stage,
  );
}
