import { ICON_SHAPES, type Shape } from "../ui/Icon/shapes";
import type { IconName, IconSize } from "../ui";
import styles from "./home.module.css";

export function singlePath(shapes: readonly Shape[]): string {
  return shapes
    .map((s) => {
      if (s.t === "path") return s.d;
      if (s.t === "circle") return `M${s.cx - s.r} ${s.cy}a${s.r} ${s.r} 0 1 0 ${2 * s.r} 0a${s.r} ${s.r} 0 1 0 ${-2 * s.r} 0`;
      const { x, y, w, h, r } = s;
      return `M${x + r} ${y}H${x + w - r}A${r} ${r} 0 0 1 ${x + w} ${y + r}V${y + h - r}A${r} ${r} 0 0 1 ${x + w - r} ${y + h}H${x + r}A${r} ${r} 0 0 1 ${x} ${y + h - r}V${y + r}A${r} ${r} 0 0 1 ${x + r} ${y}Z`;
    })
    .join("");
}

export function Glyph({ name, size = 20 }: { name: IconName; size?: IconSize }) {
  return (
    <svg
      aria-hidden="true"
      data-ui="icon"
      className={styles.glyph}
      viewBox="0 0 24 24"
      width={size}
      height={size}
      fill="none"
      stroke="currentColor"
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <path d={singlePath(ICON_SHAPES[name] as readonly Shape[])} />
    </svg>
  );
}
