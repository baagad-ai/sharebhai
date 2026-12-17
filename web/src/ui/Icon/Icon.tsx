import styles from "./Icon.module.css";
import { ICON_SHAPES, type Shape } from "./shapes";

export type IconName = keyof typeof ICON_SHAPES;
export type IconSize = 16 | 20 | 24;

export const ICON_NAMES = Object.keys(ICON_SHAPES) as IconName[];

export interface IconProps {
  name: IconName;
  size?: IconSize;
  label?: string;
}

function draw(shape: Shape, key: number) {
  if (shape.t === "path") return <path key={key} d={shape.d} />;
  if (shape.t === "rect") return <rect key={key} x={shape.x} y={shape.y} width={shape.w} height={shape.h} rx={shape.r} />;
  return <circle key={key} cx={shape.cx} cy={shape.cy} r={shape.r} />;
}

export function Icon({ name, size = 20, label }: IconProps) {
  const a11y = label ? ({ role: "img", "aria-label": label } as const) : ({ "aria-hidden": true } as const);
  return (
    <svg
      {...a11y}
      data-ui="icon"
      className={styles.icon}
      viewBox="0 0 24 24"
      width={size}
      height={size}
      fill="none"
      stroke="currentColor"
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      {(ICON_SHAPES[name] as readonly Shape[]).map(draw)}
    </svg>
  );
}
