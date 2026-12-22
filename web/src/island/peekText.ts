import type { FeedItem } from "../shared/feed";
import { REACTION_HOLD_MS, type BhaiState } from "../ui/bhai";
import { ago, isLink } from "./state";

export const PEEK_MS = 4800;
export const COPIED_MS = REACTION_HOLD_MS;

export const PAIR_SUB_HEAD = "Code ";
export const PAIR_SUB_TAIL = ". Check it matches the phone.";
export const pairSub = (code: string): string => `${PAIR_SUB_HEAD}${code}${PAIR_SUB_TAIL}`;

export const peekTitle = (item: FeedItem): string =>
  `${isLink(item.text) ? "Link" : "Text"} from ${item.fromDevice ?? "a phone"}`;

export function peekAge(at: number, now: number): string {
  const t = ago(at, now);
  return t === "now" ? t : `${t} ago`;
}

export function peekSub(item: FeedItem, o: { toClipboard: boolean; copyFailed: boolean; now: number }): string {
  return o.toClipboard && !o.copyFailed ? "On your clipboard too" : peekAge(item.createdAt, o.now);
}

export function sizeProgress(done: number, size: number): string {
  const units: [number, string][] = [
    [1e9, "GB"],
    [1e6, "MB"],
    [1e3, "KB"],
  ];
  const [div, unit] = units.find(([d]) => size >= d) ?? [1, "B"];
  const one = (n: number) => (div === 1 ? String(n) : (n / div).toFixed(1));
  return `${one(done)} of ${one(size)} ${unit}`;
}

export interface NoticePeek {
  state: BhaiState;
  title: string;
  sub?: string;
}

export function noticePeek(text: string): NoticePeek {
  if (text.startsWith("Sending ")) return { state: "busy", title: text };
  if (text.startsWith("Kept ")) return { state: "happy", title: text };
  if (text.startsWith("Drop onto ")) {
    return { state: "glance", title: text, sub: "The file was let go outside the targets." };
  }
  return { state: "worried", title: text };
}

export const peekHeld = (o: { hover: boolean; focus: boolean }): boolean => o.hover || o.focus;

export function savedTo(dir: string): string {
  const parts = dir.split(/[\\/]+/).filter(Boolean);
  if (/^[A-Za-z]:$/.test(parts[0] ?? "")) parts.shift();
  if (parts.length === 0) return "";
  if (parts[0].toLowerCase() === "users") {
    parts.splice(0, 2);
    if (parts.length === 0) return "your user folder";
  }
  return parts.slice(-2).join("\\");
}

export function middleEllipsis(name: string, max: number): string {
  if (name.length <= max) return name;
  const ext = /\.[A-Za-z0-9]{1,8}$/.exec(name)?.[0] ?? "";
  const stem = name.slice(0, name.length - ext.length);
  const budget = max - ext.length - 1;
  const tail = Math.min(6, Math.floor(budget / 3));
  const head = budget - tail;
  return `${stem.slice(0, head)}…${tail > 0 ? stem.slice(-tail) : ""}${ext}`;
}
