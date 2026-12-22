import type { FeedItem } from "../shared/feed";

const safeDecode = (s: string): string => {
  try {
    return decodeURIComponent(s);
  } catch {
    return s;
  }
};

export function displayLink(text: string): { host: string; path: string } {
  try {
    const u = new URL(text.trim());
    const path = `${safeDecode(u.pathname)}${safeDecode(u.search)}${safeDecode(u.hash)}`;
    return { host: u.host.replace(/^www\./, ""), path: path === "/" ? "" : path };
  } catch {
    return { host: text, path: "" };
  }
}

export type PairKind = "scan" | "denied" | "expired" | "unreachable";

export function pairReason(reason?: string): { kind: PairKind; note?: string } {
  if (!reason) return { kind: "scan" };
  if (/said no/i.test(reason)) return { kind: "denied" };
  if (/expired|request is gone/i.test(reason)) return { kind: "expired" };
  if (/could not reach/i.test(reason)) return { kind: "unreachable", note: reason };
  return { kind: "scan", note: reason };
}

export const HINT_KEY = "ps_clip_hint_seen";

interface Store {
  getItem(k: string): string | null;
  setItem(k: string, v: string): void;
}

export function hintOnce(store: Store, secure: boolean): boolean {
  if (secure) return false;
  if (store.getItem(HINT_KEY)) return false;
  store.setItem(HINT_KEY, "1");
  return true;
}

export type ItemKind = "text" | "link" | "photo" | "video" | "file";
export type KindFilter = "all" | "text" | "link" | "photo" | "file";

export function itemKind(item: Pick<FeedItem, "text" | "file">): ItemKind {
  const f = item.file;
  if (f) {
    if (f.mime.startsWith("image/")) return "photo";
    if (f.mime.startsWith("video/")) return "video";
    return "file";
  }
  return /^https?:\/\/\S+$/.test(item.text.trim()) ? "link" : "text";
}

export function filterItems(items: FeedItem[], q: string, filter: KindFilter): FeedItem[] {
  const needle = q.trim().toLowerCase();
  return items.filter((i) => {
    const k = itemKind(i);
    if (filter === "text" && k !== "text") return false;
    if (filter === "link" && k !== "link") return false;
    if (filter === "photo" && k !== "photo" && k !== "video") return false;
    if (filter === "file" && !i.file) return false;
    if (!needle) return true;
    const hay = `${i.file?.name ?? ""} ${i.text} ${k === "link" ? Object.values(displayLink(i.text)).join(" ") : ""}`.toLowerCase();
    return hay.includes(needle);
  });
}

export type UploadFailure = { kind: "local" } | { kind: "http"; status: number } | { kind: "network" };

const FINAL_STATUSES = new Set([401, 403, 413]);

export function canRetryUpload(f: UploadFailure): boolean {
  if (f.kind === "local") return false;
  if (f.kind === "http") return !FINAL_STATUSES.has(f.status);
  return true;
}

export const SLOW_CONNECT_MS = 8000;

export function slowConnect(elapsedMs: number): { title: string; body: string } | null {
  return elapsedMs >= SLOW_CONNECT_MS
    ? { title: "Taking longer than usual", body: "Check this phone is on the same Wi-Fi as your PC." }
    : null;
}

export function noMatches(query: string, total: number): { title: string; extra?: string; action: string } {
  const q = query.trim();
  if (total === 0) return { title: "Nothing to search yet", extra: "Send a text or a file, then search it here.", action: "Close search" };
  if (!q) return { title: "Nothing in this filter", action: "Clear search" };
  return { title: `Nothing matches "${q}"`, action: "Clear search" };
}

export type HeaderFace = "rest" | "busy" | "worried" | "wink";

export function headerFace(s: { away: boolean; sending: boolean; empty: boolean }): HeaderFace {
  if (s.away) return "worried";
  if (s.sending) return "busy";
  if (s.empty) return "wink";
  return "rest";
}

export function extLabel(name: string): string {
  const dot = name.lastIndexOf(".");
  if (dot <= 0 || dot === name.length - 1) return "";
  return name.slice(dot + 1, dot + 5).toUpperCase();
}

export function highlight(text: string, query: string): { text: string; hit: boolean }[] {
  const q = query.trim().toLowerCase();
  if (!q) return [{ text, hit: false }];
  const lower = text.toLowerCase();
  const out: { text: string; hit: boolean }[] = [];
  let at = 0;
  for (let i = lower.indexOf(q); i >= 0; i = lower.indexOf(q, at)) {
    if (i > at) out.push({ text: text.slice(at, i), hit: false });
    out.push({ text: text.slice(i, i + q.length), hit: true });
    at = i + q.length;
  }
  if (at < text.length) out.push({ text: text.slice(at), hit: false });
  return out.length ? out : [{ text, hit: false }];
}

export function secureAskOpens(a: { secure: boolean; hasInfo: boolean }): "flow" | "sheet" | null {
  if (a.secure) return null;
  return a.hasInfo ? "flow" : "sheet";
}

export function holdsPairView(returning: boolean, phase: string): boolean {
  return returning && (phase === "scan" || phase === "connecting" || phase === "requesting");
}

export const REVEAL_FIRST = 12;
export const REVEAL_STEP = 12;

export interface Reveal {
  scope: string;
  limit: number;
}

export function revealLimit(reveal: Reveal, scope: string): number {
  return reveal.scope === scope ? reveal.limit : REVEAL_FIRST;
}

export function revealMore(reveal: Reveal, scope: string): Reveal {
  return { scope, limit: revealLimit(reveal, scope) + REVEAL_STEP };
}

export function olderLabel(remaining: number): string {
  const n = Math.min(remaining, REVEAL_STEP);
  return `Show ${n} older ${n === 1 ? "item" : "items"}`;
}

export function revealFocusTarget(ids: readonly number[], limit: number): number | null {
  return ids[limit] ?? null;
}

export function isBooting(phase: string): boolean {
  return phase !== "connected" && phase !== "reconnecting";
}
