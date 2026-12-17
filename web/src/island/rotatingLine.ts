import type { RotatingLine } from "../pc/types";
import { ago } from "./state";

export const ROTATE_MS = 8000;
export const FADE_MS = 160;
export const LAST_ITEM_WINDOW_MS = 10 * 60_000;
export const TIP_GAP_MS = 60 * 60_000;
export const TIP = "Drop a file on me to send it";
export type LineKind = "lastItem" | "phonesHere" | "away" | "tip" | "today";

const ORDER: readonly LineKind[] = ["lastItem", "phonesHere", "away", "tip", "today"];

export interface Line {
  kind: LineKind;
  text: string;
  em?: string;
}

export interface LineInput {
  now: number;
  settings: RotatingLine;
  last: { label: string; at: number } | null;
  devices: { name: string; connected?: boolean }[];
  lastTipAt: number;
  todayCount: number;
}

export function nameList(names: string[]): string {
  if (names.length <= 1) return names.join("");
  return `${names.slice(0, -1).join(", ")} and ${names[names.length - 1]}`;
}

function presenceLine(names: string[], word: string): string {
  if (names.length > 3) return `${names.length} phones are ${word}`;
  return `${nameList(names)} ${names.length === 1 ? "is" : "are"} ${word}`;
}

export const hereLine = (here: string[]) => presenceLine(here, "here");

export function rotatingLine(input: LineInput): Line[] {
  const { now, settings, last, devices, lastTipAt, todayCount } = input;
  const here = devices.filter((d) => d.connected).map((d) => d.name);
  const lines: Line[] = [];
  if (settings.lastItem && last && now - last.at <= LAST_ITEM_WINDOW_MS) {
    lines.push({ kind: "lastItem", text: last.label, em: `· ${ago(last.at, now)}` });
  }
  if (settings.phonesHere && here.length > 0) {
    lines.push({ kind: "phonesHere", text: hereLine(here) });
  }
  if (settings.phonesHere && here.length === 0 && devices.length > 0) {
    lines.push({ kind: "away", text: presenceLine(devices.map((d) => d.name), "away") });
  }
  if (settings.tips && now - lastTipAt >= TIP_GAP_MS) {
    lines.push({ kind: "tip", text: TIP });
  }
  if (settings.today && todayCount > 0) {
    lines.push({
      kind: "today",
      text: `${todayCount} ${todayCount === 1 ? "thing" : "things"} shared today`,
    });
  }
  return lines;
}

export function nextLine(lines: Line[], current: LineKind | null): Line | null {
  if (lines.length === 0) return null;
  if (current === null) return lines[0];
  const at = ORDER.indexOf(current);
  return lines.find((l) => ORDER.indexOf(l.kind) > at) ?? lines[0];
}

export function currentLine(lines: Line[], current: LineKind | null): Line | null {
  return lines.find((l) => l.kind === current) ?? nextLine(lines, current);
}

export interface RotationHolds {
  hover: boolean;
  focus: boolean;
  transfer: boolean;
  error: boolean;
}

export const rotationHeld = (h: RotationHolds): boolean => h.hover || h.focus || h.transfer || h.error;
