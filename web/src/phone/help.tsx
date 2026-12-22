import { Bhai, Icon } from "../ui";
import styles from "./pair.module.css";

export const FIND_CODE_STEPS = [
  "On your PC, click the sharebhai capsule at the top of the screen.",
  "Choose Add a phone.",
  "Open this phone's camera app and point it at the code.",
];

const GRID = 25;

export function qrCells(seed = 7): [number, number][] {
  let s = seed;
  const rand = () => {
    s = (s * 1664525 + 1013904223) >>> 0;
    return s / 0x100000000;
  };
  const cells: [number, number][] = [];
  for (let y = 0; y < GRID; y++) {
    for (let x = 0; x < GRID; x++) {
      const finder = (x < 8 && y < 8) || (x > GRID - 9 && y < 8) || (x < 8 && y > GRID - 9);
      const centre = x >= 10 && x <= 14 && y >= 10 && y <= 14;
      if (finder || centre) continue;
      if (rand() < 0.5) cells.push([x, y]);
    }
  }
  return cells;
}

function Finder({ x, y }: { x: number; y: number }) {
  return (
    <>
      <rect className={styles.qrOn} x={x} y={y} width="7" height="7" rx="1.6" />
      <rect className={styles.qrOff} x={x + 1} y={y + 1} width="5" height="5" rx="1" />
      <rect className={styles.qrOn} x={x + 2} y={y + 2} width="3" height="3" rx="0.7" />
    </>
  );
}

const QR_CELLS = qrCells();

export function Qr() {
  return (
    <svg className={styles.qr} viewBox={`-2 -2 ${GRID + 4} ${GRID + 4}`} aria-hidden="true" focusable="false">
      <defs>
        <linearGradient id="qr-centre" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" className={styles.qrCentreTop} />
          <stop offset="1" className={styles.qrCentreBottom} />
        </linearGradient>
      </defs>
      <rect className={styles.qrOff} x="-2" y="-2" width={GRID + 4} height={GRID + 4} rx="2.5" />
      <Finder x={0} y={0} />
      <Finder x={GRID - 7} y={0} />
      <Finder x={0} y={GRID - 7} />
      {QR_CELLS.map(([x, y]) => (
        <rect key={`${x}-${y}`} className={styles.qrOn} x={x} y={y} width="1" height="1" />
      ))}
      <rect x="10" y="10" width="5" height="5" rx="1.3" fill="url(#qr-centre)" />
    </svg>
  );
}

export function PcArt() {
  return (
    <span className={styles.art} data-ui="pc-art" role="img" aria-label="A PC showing a QR code in sharebhai. Point your phone's camera at it.">
      <span className={styles.artCol}>
        <span className={styles.tile}>
          <Qr />
        </span>
        <span className={styles.mini}>
          <Bhai state="listening" size={18} />
        </span>
      </span>
    </span>
  );
}

export function FindCode() {
  return (
    <details className={styles.find} data-ui="find-code">
      <summary>
        How do I find the code?
        <Icon name="down" />
      </summary>
      <ol className={styles.steps}>
        {FIND_CODE_STEPS.map((s) => (
          <li key={s}>{s}</li>
        ))}
      </ol>
    </details>
  );
}
