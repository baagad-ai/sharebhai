import { useId } from "react";
import styles from "./Mark.module.css";
import { MASTER_SIZE, SMALL_MASTERS, markMaster, type Box, type Dot, type Master } from "./master";
import { WORDMARK_PATH, WORDMARK_VIEWBOX } from "./wordmark";

export interface MarkProps {
  size?: number;
  label?: string;
}

const rect = (b: Box, className: string | undefined, extra: Record<string, string | number> = {}) => (
  <rect className={className} x={b[0]} y={b[1]} width={b[2]} height={b[3]} rx={b[4]} {...extra} />
);

const dot = (d: Dot, key: number) => <circle key={key} data-part="light" className={styles.light} cx={d[0]} cy={d[1]} r={d[2]} />;

function a11y(label?: string) {
  return label ? ({ role: "img", "aria-label": label } as const) : ({ "aria-hidden": true } as const);
}

function MasterMark({ size, label }: { size: number; label?: string }) {
  const id = useId();
  const tile = `${id}-tile`;
  const face = `${id}-face`;
  const sheen = `${id}-sheen`;
  const rim = `${id}-rim`;
  const lift = `${id}-lift`;
  return (
    <svg {...a11y(label)} data-ui="mark" data-master="master" className={styles.mark} viewBox={`0 0 ${MASTER_SIZE} ${MASTER_SIZE}`} width={size} height={size}>
      <defs>
        <linearGradient id={tile} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" className={styles.tileTop} />
          <stop offset="1" className={styles.tileBottom} />
        </linearGradient>
        <linearGradient id={face} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" className={styles.faceTop} />
          <stop offset="1" className={styles.faceBottom} />
        </linearGradient>
        <linearGradient id={sheen} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" className={styles.glassTop} stopOpacity="0.35" />
          <stop offset="0.5" className={styles.glassTop} stopOpacity="0" />
        </linearGradient>
        <linearGradient id={rim} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" className={styles.glassTop} stopOpacity="0.55" />
          <stop offset="1" className={styles.glassTop} stopOpacity="0.1" />
        </linearGradient>
        <filter id={lift} x="-30%" y="-40%" width="160%" height="200%">
          <feDropShadow className={styles.dropShadow} dx="0" dy="1.6" stdDeviation="1.4" floodOpacity="0.45" />
        </filter>
      </defs>
      <rect x="1" y="1" width="46" height="46" rx="11" fill={`url(#${tile})`} />
      <rect x="1" y="1" width="46" height="46" rx="11" fill={`url(#${sheen})`} />
      <rect x="1.4" y="1.4" width="45.2" height="45.2" rx="10.6" fill="none" stroke={`url(#${rim})`} strokeWidth="0.8" />
      <g filter={`url(#${lift})`}>
        <rect x="6" y="13" width="36" height="21" rx="10.5" fill={`url(#${face})`} />
      </g>
      {rect([16.5, 19.5, 5, 10, 2.5], styles.eye)}
      {rect([26.5, 19.5, 5, 10, 2.5], styles.eye)}
      <circle data-part="light" className={styles.light} cx="19.6" cy="22.25" r="1" fillOpacity="0.9" />
      <circle data-part="light" className={styles.light} cx="29.6" cy="22.25" r="1" fillOpacity="0.9" />
    </svg>
  );
}

export function Mark({ size = 32, label }: MarkProps) {
  const pick = markMaster(size);
  if (pick === "master") return <MasterMark size={size} label={label} />;
  return <SmallMark pick={pick} size={size} label={label} />;
}

function SmallMark({ pick, size, label }: { pick: keyof typeof SMALL_MASTERS; size: number; label?: string }) {
  const id = useId();
  const m: Master = SMALL_MASTERS[pick];
  const tile = `${id}-tile`;
  const face = `${id}-face`;
  return (
    <svg {...a11y(label)} data-ui="mark" data-master={pick} className={styles.mark} viewBox={`0 0 ${m.grid} ${m.grid}`} width={size} height={size}>
      <defs>
        <linearGradient id={tile} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" className={styles.tileTop} />
          <stop offset="1" className={styles.tileBottom} />
        </linearGradient>
        {m.softFace && (
          <linearGradient id={face} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0" className={styles.faceTop} />
            <stop offset="1" className={styles.faceBottom} />
          </linearGradient>
        )}
      </defs>
      {rect(m.tile, undefined, { fill: `url(#${tile})` })}
      {m.highlight && <path className={styles.highlight} d={m.highlight} strokeWidth="1" />}
      {m.lift && <rect data-part="lift" className={styles.lift} x={m.lift[0]} y={m.lift[1]} width={m.lift[2]} height={m.lift[3]} rx={m.lift[4]} />}
      {rect(m.face, m.softFace ? undefined : styles.face, m.softFace ? { fill: `url(#${face})` } : {})}
      {m.eyes.map((e, i) => (
        <rect key={i} className={styles.eye} x={e[0]} y={e[1]} width={e[2]} height={e[3]} rx={e[4]} />
      ))}
      {m.lights?.map(dot)}
    </svg>
  );
}

export function Wordmark({ height = 20, label }: { height?: number; label?: string }) {
  const [, , w, h] = WORDMARK_VIEWBOX.split(" ").map(Number);
  return (
    <svg {...a11y(label)} data-ui="wordmark" viewBox={WORDMARK_VIEWBOX} width={Math.round((height * w) / h)} height={height}>
      <path fill="currentColor" d={WORDMARK_PATH} />
    </svg>
  );
}
