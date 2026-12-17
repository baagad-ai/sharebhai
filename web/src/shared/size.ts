export function fmtBytes(n: number): string {
  if (!Number.isFinite(n) || n < 0) return "";
  if (n < 1000) return `${n} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let v = n / 1000;
  let i = 0;
  while (v >= 1000 && i < units.length - 1) {
    v /= 1000;
    i++;
  }
  return `${Number(v.toFixed(1)) < 10 ? v.toFixed(1) : Math.round(v)} ${units[i]}`;
}

/** Share done, 0 to 100, whole numbers. */
export function percent(done: number, size: number): number {
  if (size <= 0) return 0;
  return Math.max(0, Math.min(100, Math.floor((done / size) * 100)));
}

const BINARY_LABELS: [number, string][] = [
  [1024 ** 4, "TB"],
  [1024 ** 3, "GB"],
  [1024 ** 2, "MB"],
];

export function limitLabel(n: number): string {
  const hit = BINARY_LABELS.find(([unit]) => n >= unit && n % unit === 0);
  return hit ? `${n / hit[0]} ${hit[1]}` : fmtBytes(n).replace(".0 ", " ");
}

/** A reason a phone should not even start sending this file, or "". */
export function uploadProblem(size: number, max: number): string {
  if (size <= 0) return "That file is empty. Choose another file.";
  if (max > 0 && size > max) return `That file is over ${limitLabel(max)}, the limit set on the PC.`;
  return "";
}

export interface Transfer {
  id: number;
  deviceId: string;
  direction: "phone->pc" | "pc->phone";
  name: string;
  size: number;
  done: number;
  state: "receiving" | "sending" | "offered" | "done" | "failed" | "cancelled";
  error?: string;
}
