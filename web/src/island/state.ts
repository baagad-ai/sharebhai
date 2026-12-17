// Pure logic for the Island: which shape it has, what just arrived, how the
// feed is searched and grouped. No React and no DOM, so it can be tested.
import type { FeedItem } from "../shared/feed";
import type { Transfer } from "../shared/size";
import { percent } from "../shared/size";
import type { ClipState, PcState, PendingRequest } from "../pc/types";

export type Mode = "rest" | "peek" | "strip" | "panel" | "drop" | "pick" | "setup";
export type Peek =
  | { kind: "item"; itemId: number }
  | { kind: "pair"; requestId: string }
  /** A short line from the PC: what a drop or a right-click send did. */
  | { kind: "notice"; id: number; text: string };

export interface IslandState {
  mode: Mode;
  peek: Peek | null;
  /** The pointer is over a peek: keep it open. */
  held: boolean;
}

export type Action =
  | { t: "hover-open" } // the 160 ms hover timer fired
  | { t: "hover-close" } // the 450 ms leave timer fired
  | { t: "escape" }
  | { t: "toggle" } // the global hotkey
  | { t: "open-panel" }
  | { t: "peek"; peek: Peek }
  | { t: "peek-timeout" } // the auto-dismiss timer; ignored while held
  | { t: "dismiss" } // the thing the peek was about is gone
  | { t: "hold"; held: boolean }
  | { t: "drag-enter" } // a file is being dragged toward the island
  | { t: "drag-leave" }
  | { t: "pick-open" } // files from Send to are waiting for a target
  | { t: "pick-close" }
  | { t: "setup-open" } // the first run walks through setup
  | { t: "setup-close" };

export const initialState: IslandState = { mode: "rest", peek: null, held: false };

const rest = (s: IslandState): IslandState => ({ ...s, mode: "rest", peek: null, held: false });

export function reduce(s: IslandState, a: Action): IslandState {
  switch (a.t) {
    case "hover-open":
      return s.mode === "rest" ? { ...s, mode: "strip" } : s;
    case "hover-close":
      return s.mode === "strip" ? rest(s) : s;
    case "escape":
      if (s.mode === "pick") return s;
      if (s.mode === "panel") return { ...s, mode: "strip" };
      return s.mode === "rest" ? s : rest(s);
    case "toggle":
      return s.mode === "strip" || s.mode === "panel"
        ? rest(s)
        : { ...s, mode: "strip", peek: null, held: false };
    case "open-panel":
      return { ...s, mode: "panel", peek: null, held: false };
    case "peek":
      // A peek never takes over a strip or panel that the user opened, and a
      // waiting pairing request is not pushed aside by a new item.
      if (s.mode === "peek" && s.peek?.kind === "pair" && a.peek.kind !== "pair") return s;
      return s.mode === "rest" || s.mode === "peek" ? { ...s, mode: "peek", peek: a.peek } : s;
    case "peek-timeout":
      return s.mode === "peek" && !s.held ? rest(s) : s;
    case "dismiss":
      return s.mode === "peek" ? rest(s) : s;
    case "hold":
      return s.mode === "peek" ? { ...s, held: a.held } : s;
    case "drag-enter":
      return { ...s, mode: "drop", peek: null, held: false };
    case "drag-leave":
      return s.mode === "drop" ? rest(s) : s;
    case "pick-open":
      return { ...s, mode: "pick", peek: null, held: false };
    case "pick-close":
      return s.mode === "pick" ? rest(s) : s;
    case "setup-open":
      if (s.mode === "pick") return s;
      return { ...s, mode: "setup", peek: null, held: false };
    case "setup-close":
      return s.mode === "setup" ? rest(s) : s;
  }
}

export interface Seen {
  lastItemId: number;
  pairs: ReadonlySet<string>;
  /** Received files already announced as done. */
  doneFiles: ReadonlySet<number>;
  /** The newest notice already shown. */
  noticeId: number;
}

const isDoneReceived = (i: FeedItem) =>
  i.direction === "phone->pc" && i.file?.state === "done";

/**
 * Compares a fresh snapshot with what was already shown. A new pairing
 * request wins over a new item from a phone. The first call (seen null) only
 * records what exists, so opening the island does not replay old items.
 */
export function detectArrival(
  seen: Seen | null,
  feed: FeedItem[],
  pending: PendingRequest[],
  notice: { id: number; text: string } = { id: 0, text: "" },
): { peek: Peek | null; seen: Seen } {
  const lastItemId = feed.reduce((m, i) => Math.max(m, i.id), 0);
  const pairs = new Set(pending.map((p) => p.id));
  const doneNow = new Set(feed.filter(isDoneReceived).map((i) => i.id));
  if (!seen) {
    return { peek: null, seen: { lastItemId, pairs, doneFiles: doneNow, noticeId: notice.id } };
  }
  let peek: Peek | null = null;
  const newPair = pending.find((p) => !seen.pairs.has(p.id));
  if (newPair) {
    peek = { kind: "pair", requestId: newPair.id };
  } else if (notice.id > seen.noticeId && notice.text) {
    peek = { kind: "notice", id: notice.id, text: notice.text };
  } else {
    // New text from a phone, or a received file that has just finished.
    // A file that is still arriving is shown as moving, not announced.
    const fresh = feed.filter(
      (i) =>
        i.direction === "phone->pc" &&
        (i.file ? isDoneReceived(i) && !seen.doneFiles.has(i.id) : i.id > seen.lastItemId),
    );
    if (fresh.length) peek = { kind: "item", itemId: fresh[fresh.length - 1].id };
  }
  return {
    peek,
    seen: {
      lastItemId: Math.max(lastItemId, seen.lastItemId),
      pairs,
      doneFiles: doneNow,
      noticeId: Math.max(notice.id, seen.noticeId),
    },
  };
}

export function matchesQuery(item: FeedItem, q: string): boolean {
  const s = q.trim().toLowerCase();
  if (!s) return true;
  return item.text.toLowerCase().includes(s) || (item.fromDevice ?? "").toLowerCase().includes(s);
}

/** One whole http(s) address, nothing else. */
export function isLink(text: string): boolean {
  return /^https?:\/\/\S+$/i.test(text.trim());
}

export type GlassKind = "text" | "link";
export const kindOf = (item: Pick<FeedItem, "text">): GlassKind =>
  isLink(item.text) ? "link" : "text";

export const MAX_DEVICE_NAME = 64;

export type NameEdit = { kind: "save"; name: string } | { kind: "same" } | { kind: "empty" };

export function nameEdit(current: string, draft: string): NameEdit {
  const name = draft.trim().slice(0, MAX_DEVICE_NAME).trim();
  if (!name) return { kind: "empty" };
  return name === current ? { kind: "same" } : { kind: "save", name };
}

export function deviceModel(name: string): "phone" | "tablet" {
  return /ipad|tablet|tab\b|galaxy tab|kindle/i.test(name) ? "tablet" : "phone";
}

const startOfDay = (ms: number) => {
  const d = new Date(ms);
  return new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
};

export function dayLabel(ms: number, now: number): string {
  const days = Math.round((startOfDay(now) - startOfDay(ms)) / 86_400_000);
  if (days <= 0) return "Today";
  if (days === 1) return "Yesterday";
  return new Date(ms).toLocaleDateString(undefined, {
    weekday: "long",
    day: "numeric",
    month: "long",
  });
}

/** Newest first, grouped by calendar day. */
export function groupByDay(
  items: FeedItem[],
  now: number,
): { label: string; items: FeedItem[] }[] {
  const sorted = [...items].sort((a, b) => b.createdAt - a.createdAt || b.id - a.id);
  const groups: { label: string; items: FeedItem[] }[] = [];
  for (const item of sorted) {
    const label = dayLabel(item.createdAt, now);
    const last = groups[groups.length - 1];
    if (last && last.label === label) last.items.push(item);
    else groups.push({ label, items: [item] });
  }
  return groups;
}

export function ago(ms: number, now: number): string {
  const s = Math.max(0, Math.round((now - ms) / 1000));
  if (s < 45) return "now";
  if (s < 3600) return `${Math.max(1, Math.round(s / 60))} min`;
  if (s < 86_400) return `${Math.round(s / 3600)} h`;
  return `${Math.round(s / 86_400)} d`;
}

// ---------- Saved history: sections, selection, confirmation ----------

export type Section =
  | { kind: "all" }
  | { kind: "pinned" }
  | { kind: "received" }
  | { kind: "sent" }
  | { kind: "moving" }
  | { kind: "board"; name: string }
  | { kind: "devices" }
  | { kind: "addphone" }
  | { kind: "security" }
  | { kind: "settings" };

export const isListSection = (s: Section) =>
  s.kind !== "devices" && s.kind !== "addphone" && s.kind !== "security" && s.kind !== "settings";

export const sameSection = (a: Section, b: Section) =>
  a.kind === b.kind && (a.kind !== "board" || a.name === (b as { name: string }).name);

/**
 * What a section shows from the snapshot alone (the newest items plus all pins),
 * newest first. A search, or a board, asks the server instead, because the
 * snapshot does not hold everything.
 */
export function localList(feed: FeedItem[], section: Section, filter: KindFilter = "all", q = ""): FeedItem[] {
  const needle = q.trim().toLowerCase();
  const matchesText = (i: FeedItem) => !needle || `${i.text} ${i.file?.name ?? ""}`.toLowerCase().includes(needle);
  const newest = [...feed].sort((a, b) => b.id - a.id).filter((i) => matchesKind(i, filter) && matchesText(i));
  switch (section.kind) {
    case "received":
      return newest.filter((i) => i.file && i.direction === "phone->pc");
    case "sent":
      return newest.filter((i) => i.file && i.direction === "pc->phone" && !isShelved(i));
    case "moving":
      return newest.filter((i) => isMoving(i));
    case "pinned":
      return newest.filter((i) => i.pinned);
    case "board":
      return newest.filter((i) => i.board === section.name);
    case "devices":
    case "addphone":
    case "security":
    case "settings":
      return [];
    default:
      return newest;
  }
}

/** What to ask the server for, or null when the snapshot is enough. */
export function serverQuery(
  section: Section,
  q: string,
  filter: KindFilter = "all",
): { q: string; board?: string; pinned?: boolean; filter?: string } | null {
  const text = q.trim();
  const kind = filter === "all" ? undefined : filter;
  if (section.kind === "moving") return null;
  if (section.kind === "board") return { q: text, board: section.name, filter: kind };
  // Received and Sent are file lists the server can answer completely.
  if (section.kind === "received" || section.kind === "sent") return { q: text, filter: section.kind };
  if (!text && !kind) return null;
  const base = section.kind === "pinned" ? { q: text, pinned: true } : { q: text };
  return kind ? { ...base, filter: kind } : base;
}

export const showsKindChips = (s: Section) => s.kind === "all" || s.kind === "pinned" || s.kind === "moving" || s.kind === "board";

export type KindFilter = "all" | "text" | "links" | "media" | "files";

export const KIND_FILTERS: { id: KindFilter; label: string }[] = [
  { id: "all", label: "All" },
  { id: "text", label: "Text" },
  { id: "links", label: "Links" },
  { id: "media", label: "Photos and videos" },
  { id: "files", label: "Files" },
];

/** On the shelf: kept for later, still where it was on this PC. */
export const isShelved = (i: FeedItem) => i.file?.state === "shelf";

/** The shelf first (newest first), then everything else in the order given. */
export function shelfFirst(list: FeedItem[]): FeedItem[] {
  return [...list.filter(isShelved), ...list.filter((i) => !isShelved(i))];
}

/** A target in the drop tray. */
export interface DropTarget {
  id: string;
  title: string;
  line: string;
}

/** What the tray offers: All phones (from two phones), one per phone, the shelf. */
export function dropTargets(devices: { id: string; name: string; connected?: boolean }[]): DropTarget[] {
  const phone = (d: (typeof devices)[number]): DropTarget => ({
    id: d.id,
    title: d.name,
    line: d.connected ? "Ready" : "Waits until it opens sharebhai",
  });
  return [
    ...(devices.length > 1
      ? [{ id: "all", title: "All phones", line: `${devices.length} phones` }]
      : []),
    ...devices.map(phone),
    { id: "shelf", title: "Keep on shelf", line: "Choose later" },
  ];
}

/** What the Send to picker offers: the tray's targets, or Add a phone first when none is paired. */
export function pickTargets(devices: { id: string; name: string; connected?: boolean }[]): DropTarget[] {
  const targets = dropTargets(devices);
  return devices.length === 0
    ? [{ id: "add", title: "Add a phone", line: "No phone is paired yet" }, ...targets]
    : targets;
}

/** The picker's heading: what is being sent. */
export function pickHeading(pick: { count: number; name: string }): string {
  return pick.count === 1 ? `Send ${pick.name} to` : `Send ${pick.count} files to`;
}

const NAMED_PHONES_MAX = 3;

const phoneNames = (names: string[]): string =>
  names.length < 2 ? (names[0] ?? "") : `${names.slice(0, -1).join(", ")} and ${names[names.length - 1]}`;

export function phonesSummary(devices: { name: string; connected?: boolean }[]): string {
  if (devices.length === 0) return "No phones yet";
  const here = devices.filter((d) => d.connected);
  const away = devices.filter((d) => !d.connected);
  if (devices.length > NAMED_PHONES_MAX) {
    return [here.length ? `${here.length} here now` : "", away.length ? `${away.length} away` : ""].filter(Boolean).join(", ");
  }
  return [
    here.length ? `${phoneNames(here.map((d) => d.name))} here now` : "",
    away.length ? `${phoneNames(away.map((d) => d.name))} away` : "",
  ]
    .filter(Boolean)
    .join(", ");
}

export const recentFrom = (feed: FeedItem[], name: string, limit: number): FeedItem[] =>
  feed
    .filter((i) => i.direction === "phone->pc" && i.fromDevice === name)
    .sort((a, b) => b.createdAt - a.createdAt)
    .slice(0, limit);

export function reachState(
  pc: Pick<PcState, "lanUrl" | "lanEnabled" | "lan">,
  devices: { connected?: boolean }[],
): { on: boolean; title: string; body: string; address: string | null; hint: string | null } {
  if (!pc.lanEnabled) {
    return {
      on: false,
      title: "Wi-Fi sharing is off",
      body: "Phones can't reach this PC until you turn it on in Settings.",
      address: null,
      hint: null,
    };
  }
  if (!pc.lan.open) {
    return {
      on: false,
      title: "Phones can't reach this PC right now",
      body: pc.lan.error ?? "The network address did not open. Check this PC is on Wi-Fi, then quit sharebhai from the tray and open it again.",
      address: null,
      hint: null,
    };
  }
  const address = new URL(pc.lanUrl).hostname;
  return {
    on: true,
    title: "Open on your Wi-Fi",
    body: `Phones on the same Wi-Fi reach this PC at ${address}.`,
    address,
    hint: devices.some((d) => !d.connected)
      ? "A phone shows Away until sharebhai is open on it and it is on this Wi-Fi."
      : null,
  };
}

export function securedSummary(devices: { secure?: boolean }[]): string {
  const n = devices.length;
  const secured = devices.filter((d) => d.secure).length;
  if (n === 0) return "No phones yet";
  if (n === 1) return secured ? "Secured" : "Not secured yet";
  if (secured === n) return n === 2 ? "Both phones secured" : `All ${n} phones secured`;
  if (secured === 0) return "No phone secured yet";
  return `${secured} of ${n} phones secured`;
}

export const fingerprintGroups = (short: string): string[] => short.trim().split(/\s+/);

export function shortDir(path: string): string {
  const parts = path.split("\\").filter(Boolean);
  return parts.length > 2 ? parts.slice(-2).join("\\") : path;
}

const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

const shortDate = (d: Date, withYear: boolean) => `${d.getDate()} ${MONTHS[d.getMonth()]}${withYear ? ` ${d.getFullYear()}` : ""}`;

export const pairedOn = (at: number) => shortDate(new Date(at), true);

const hhmm = (d: Date) => `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;

export function whenLine(at: number, now: number): string {
  const d = new Date(at);
  const day = dayLabel(at, now);
  const head = day === "Today" || day === "Yesterday" ? day : shortDate(d, d.getFullYear() !== new Date(now).getFullYear());
  return `${head}, ${hhmm(d)}`;
}

export function keptLine(item: FeedItem, days: number, count: number): string {
  if (item.pinned) return "Pinned, so it stays";
  if (isShelved(item)) return "On the shelf, so it stays";
  const goes = new Date(item.createdAt + days * 86_400_000);
  return `Until ${shortDate(goes, days > 300)}, or the newest ${count.toLocaleString("en")}`;
}

export const isMedia = (mime: string) => mime.startsWith("image/") || mime.startsWith("video/");
export const isMoving = (i: FeedItem) => i.file?.state === "receiving" || i.file?.state === "sending";

export function matchesKind(i: FeedItem, filter: KindFilter): boolean {
  if (filter === "all") return true;
  if (filter === "text") return !i.file && !isLink(i.text);
  if (filter === "links") return !i.file && isLink(i.text);
  if (!i.file) return false;
  return filter === "media" ? isMedia(i.file.mime) : !isMedia(i.file.mime);
}

/** The glass icon a file card falls back to when there is no thumbnail. */
export function fileIconKind(mime: string): "photo" | "video" | "file" {
  if (mime.startsWith("image/")) return "photo";
  if (mime.startsWith("video/")) return "video";
  return "file";
}

/** Files moving now: the snapshot's list, newer facts from live progress on top. */
export function activeTransfers(snapshot: Transfer[], live: Record<number, Transfer>): Transfer[] {
  const byId = new Map<number, Transfer>(snapshot.map((t) => [t.id, t]));
  for (const t of Object.values(live)) byId.set(t.id, t);
  return [...byId.values()]
    .filter((t) => t.state === "receiving" || t.state === "sending")
    .sort((a, b) => a.id - b.id);
}

/** What the card's More menu can offer for a file, and why not when it cannot. */
export function fileMenuOf(i: FeedItem, live: Record<number, Transfer>): { fileActions: boolean; note: string | null } {
  const f = i.file;
  if (!f) return { fileActions: false, note: null };
  const state = live[i.id]?.state ?? f.state;
  if (state === "receiving" || state === "sending") {
    return { fileActions: false, note: "Open, Show in folder and Send to… work once the file has finished." };
  }
  if (i.direction === "pc->phone" || state === "done") return { fileActions: true, note: null };
  return { fileActions: false, note: "This file did not arrive, so there is nothing to open." };
}

/** Progress of one item, from live facts when there are any. */
export function progressOf(i: FeedItem, live: Record<number, Transfer>): { done: number; size: number; pct: number } {
  const size = i.file?.size ?? 0;
  const t = live[i.id];
  const done = t ? t.done : i.file?.state === "done" ? size : 0;
  return { done, size, pct: percent(done, size) };
}

/** One quiet line about where a file sent from the PC stands. */
export function deliveryLine(i: FeedItem, connected: boolean, state: string): string {
  const who = i.fromDevice ?? "the phone";
  switch (state) {
    case "offered":
      return connected ? `Ready for ${who} to download` : `Waits until ${who} opens sharebhai`;
    case "sending":
      return `Sending to ${who}`;
    case "done":
      return `Sent to ${who}`;
    default:
      return "";
  }
}

/** Ctrl, Cmd or Shift click adds to or removes from the selection; a plain click replaces it. */
export function toggleSelect(selected: number[], id: number, additive: boolean): number[] {
  if (!additive) return selected.length === 1 && selected[0] === id ? selected : [id];
  return selected.includes(id) ? selected.filter((x) => x !== id) : [...selected, id];
}

/** The sentence before Clear unpinned runs: the count, and that pins stay. */
export const FILES_STAY = "Files stay where they are on this PC.";

export function clearConfirm(counts: { total: number; unpinned: number; pinned: number; shelf?: number }): {
  canClear: boolean;
  message: string;
  button: string;
} {
  const pinned = counts.pinned;
  const n = counts.unpinned;
  const items = (k: number) => `${k} ${k === 1 ? "item" : "items"}`;
  return {
    canClear: n > 0,
    message:
      n > 0
        ? `Delete ${items(n)} from history? ${pinned > 0 ? `${items(pinned)} you pinned will stay.` : "Nothing is pinned."} ${counts.shelf ? "The shelf stays too. " : ""}${FILES_STAY} This cannot be undone.`
        : "Nothing to clear. Pinned items are never cleared.",
    button: `Delete ${n}`,
  };
}

export const clearCopy = (counts: { unpinned: number }) => ({
  question: `Delete ${counts.unpinned} ${counts.unpinned === 1 ? "item" : "items"} from history?`,
  detail: `${FILES_STAY} This cannot be undone.`,
  safeLabel: "Keep them",
  riskyLabel: `Delete ${counts.unpinned}`,
});

/** How long the "Skipped a private copy" line stays on the capsule. */
export const SKIP_NOTICE_MS = 6000;
export const skipNoticeLeft = (at: number, now: number): number =>
  at > 0 ? Math.max(0, SKIP_NOTICE_MS - (now - at)) : 0;

export const retentionSentence = (days: number, count: number): string =>
  `Unpinned items are kept for ${days} ${days === 1 ? "day" : "days"} or the newest ${count.toLocaleString("en")}. Pins stay.`;

export interface Preset {
  value: number;
  label: string;
}

const MiB = 1024 ** 2;
const GiB = 1024 ** 3;

const dayLabelOf = (n: number) => `${n} ${n === 1 ? "day" : "days"}`;
const itemLabelOf = (n: number) => `${n.toLocaleString("en")} ${n === 1 ? "item" : "items"}`;
const sizeLabelOf = (n: number) => (n >= GiB ? `${+(n / GiB).toFixed(1)} GB` : `${+(n / MiB).toFixed(0)} MB`);

export interface PresetSet {
  presets: Preset[];
  label: (n: number) => string;
}

const setOf = (values: number[], label: (n: number) => string): PresetSet => ({
  presets: values.map((value) => ({ value, label: label(value) })),
  label,
});

export const RETENTION_DAYS = setOf([7, 30, 90, 365], dayLabelOf);
export const RETENTION_COUNTS = setOf([500, 2000, 10000], itemLabelOf);
export const FILE_LIMITS: PresetSet = {
  presets: [
    { value: 100 * MiB, label: "100 MB" },
    { value: GiB, label: "1 GB" },
    { value: 4 * GiB, label: "4 GB" },
    { value: 1024 * GiB, label: "No limit" },
  ],
  label: sizeLabelOf,
};

/** The presets, plus the saved value when it is not one of them, so a select never hides it. */
export function presetOptions(set: PresetSet, current: number): Preset[] {
  if (set.presets.some((p) => p.value === current)) return set.presets;
  return [...set.presets, { value: current, label: set.label(current) }].sort((a, b) => a.value - b.value);
}

export interface ClipRow {
  id: string;
  name: string;
  state: ClipState;
  here: boolean;
}

/** Each paired phone's state for one PC text clip. Phones that are no longer paired are skipped. */
export function clipRows(
  item: FeedItem,
  clips: Record<string, Record<string, ClipState>>,
  devices: { id: string; name: string; connected?: boolean }[],
): ClipRow[] {
  if (item.direction !== "pc->phone" || item.file) return [];
  const states = clips[String(item.id)];
  if (!states) return [];
  return devices.flatMap((d) =>
    states[d.id] ? [{ id: d.id, name: d.name, state: states[d.id], here: !!d.connected }] : [],
  );
}

export const clipWord = (s: ClipState, here: boolean): string =>
  s === "waiting" ? (here ? "Arriving" : "Gets it when it opens") : s === "synced" ? "On the phone" : "Copied";

/** The card's quiet line; empty once every listed phone has copied the clip. */
export function clipLine(rows: ClipRow[]): string {
  if (rows.every((r) => r.state === "copied")) return "";
  const names = (pick: (r: ClipRow) => boolean) => rows.filter(pick).map((r) => r.name);
  const copied = names((r) => r.state === "copied");
  const synced = names((r) => r.state === "synced");
  const arriving = names((r) => r.state === "waiting" && r.here);
  const away = names((r) => r.state === "waiting" && !r.here);
  const parts: string[] = [];
  if (copied.length) parts.push(`Copied on ${nameList(copied)}`);
  if (synced.length) parts.push(`On ${nameList(synced)}`);
  if (arriving.length) parts.push(`To ${nameList(arriving)} now`);
  if (away.length) parts.push(`To ${nameList(away)} on open`);
  return parts.join(" · ");
}

const nameList = (names: string[]): string => names.join(", ");

export const urlBreaks = (s: string): string[] => s.split(/(?<=[/?&])/).filter(Boolean);

export const presenceLabel = (d: { name: string; connected?: boolean }): string =>
  `${d.name}, ${d.connected ? "here now" : "away"}`;

export function linkParts(text: string): { host: string; rest: string } {
  const t = text.trim();
  if (!isLink(t)) return { host: t, rest: "" };
  try {
    const u = new URL(t);
    const rest = `${u.pathname === "/" ? "" : u.pathname}${u.search}${u.hash}`;
    return { host: u.host.replace(/^www\./i, ""), rest };
  } catch {
    return { host: t, rest: "" };
  }
}

export function listSummary(section: Section, n: number, more: boolean): string {
  const noun = section.kind === "received" || section.kind === "sent" || section.kind === "moving" ? "file" : "item";
  return `${n}${more ? "+" : ""} ${noun}${n === 1 && !more ? "" : "s"}`;
}

export type EmptyAction = "pair" | "phones" | "all" | "clear";

export function emptyList(
  section: Section,
  q: string,
  deviceCount: number,
): { heading: string; text: string; action: EmptyAction } {
  const query = q.trim();
  if (query) return { heading: `Nothing matches "${query}"`, text: "Try fewer words.", action: "clear" };
  const unpaired = deviceCount === 0;
  switch (section.kind) {
    case "pinned":
      return { heading: "Nothing pinned yet", text: "Use More on a card to pin it.", action: "all" };
    case "moving":
      return { heading: "Nothing is moving", text: "Use More on a received file, then Send to.", action: "all" };
    case "board":
      return { heading: "This board is empty", text: "Use More on a card to add it here.", action: "all" };
    case "received":
      return {
        heading: "No files received yet",
        text: "Use Send files on a paired phone.",
        action: unpaired ? "pair" : "phones",
      };
    case "sent":
      return {
        heading: "Nothing sent yet",
        text: "Use More on a received file, then Send to.",
        action: unpaired ? "pair" : "phones",
      };
    default:
      return unpaired
        ? { heading: "Pair a phone to start sending", text: "Scan a code with its camera. It takes a minute.", action: "pair" }
        : {
            heading: "Nothing here yet",
            text: "Copy something on this PC, or share from a paired phone.",
            action: "phones",
          };
  }
}
