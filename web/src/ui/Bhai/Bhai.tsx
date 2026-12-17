import { BHAI_GLOW, BHAI_STATES, type BhaiState } from "../bhai";
import styles from "./Bhai.module.css";
import { FACE_SHAPES } from "./shapes";

export interface BhaiProps {
  state: BhaiState;
  size: number;
  label?: string;
}

type Face = (typeof FACE_SHAPES)[BhaiState][number];

function draw(shape: Face, key: number) {
  switch (shape.t) {
    case "eye":
      return (
        <rect
          key={key}
          className={styles.eye}
          x={shape.x}
          y={shape.y}
          width={shape.w}
          height={shape.h}
          rx={shape.r}
          transform={"rot" in shape ? `rotate(${shape.rot})` : undefined}
        />
      );
    case "disc":
      return <circle key={key} className={styles.eye} cx={shape.cx} cy={shape.cy} r={shape.r} />;
    case "light":
      return <circle key={key} className={styles.light} cx={shape.cx} cy={shape.cy} r={shape.r} />;
    case "stroke":
      return <path key={key} className={styles.stroke} d={shape.d} />;
  }
}

export function Bhai({ state, size, label }: BhaiProps) {
  const height = Math.round(((size * 21) / 36) * 10) / 10;
  const a11y = label ? ({ role: "img", "aria-label": `Bhai, ${label}` } as const) : ({ "aria-hidden": true } as const);
  return (
    <span data-ui="bhai" data-state={state} data-glow={BHAI_GLOW[state]} className={styles.bhai}>
      <svg {...a11y} viewBox="0 0 36 21" width={size} height={height}>
        <rect className={styles.capsule} width="36" height="21" rx="10.5" />
        {BHAI_STATES.map((name) => (
          <g key={name} className={styles.face} data-face={name} data-active={name === state ? "true" : undefined}>
            {(FACE_SHAPES[name] as readonly Face[]).map(draw)}
          </g>
        ))}
      </svg>
    </span>
  );
}
