import type { ReactNode } from "react";
import type { PairedDevice } from "../pc/types";
import type { FeedItem } from "../shared/feed";
import type { Transfer } from "../shared/size";
import { staticProgress } from "../pc/progressStore";
import { FilesProvider, type FilesCtx, type History } from "./common";
import { Panel, QuickLook, Strip } from "./views";
import { publishStrip } from "./p2States";

export type P3Mode = "strip" | "panel";

export interface P3State {
  id: string;
  mode: P3Mode;
  render: () => ReactNode;
}

const NOW = Date.now();
const min = (n: number) => NOW - n * 60_000;

const device = (id: string, name: string, connected: boolean): PairedDevice => ({
  id,
  name,
  connectedAt: min(600),
  secure: false,
  connected,
});

const pixel = device("d1", "Pixel 8", true);
const iphone = device("d2", "iPhone", false);
const both = [pixel, iphone];

const text = (id: number, t: string, ago: number, from = "Pixel 8", over: Partial<FeedItem> = {}): FeedItem => ({
  id,
  direction: "phone->pc",
  kind: "text",
  text: t,
  createdAt: min(ago),
  fromDevice: from,
  ...over,
});

const upload = (id: number, name: string, mime: string, over: Partial<FeedItem> = {}, thumb = false, state = "done", size = 4_200_000): FeedItem => ({
  id,
  direction: "phone->pc",
  kind: "file",
  text: name,
  createdAt: min(10),
  fromDevice: "iPhone",
  deviceId: "d2",
  file: { name, size, mime, state, thumb },
  ...over,
});

const gate = text(4, "Meet at the east gate at 6. Gate code 4471.", 4);
const link = text(3, "https://instagram.com/p/C9xQ2-travel-reel", 12, "iPhone");
const beach = upload(2, "beach.jpg", "image/jpeg", {}, true);
const sending = upload(
  1,
  "report.pdf",
  "application/pdf",
  { direction: "pc->phone", fromDevice: "Pixel 8", deviceId: "d1" },
  false,
  "sending",
  5_000_000,
);
const failed = upload(5, "report.pdf", "application/pdf", { direction: "pc->phone", fromDevice: "iPhone", createdAt: min(1) }, false, "failed", 5_000_000);

const sentReport = upload(6, "report.pdf", "application/pdf", { direction: "pc->phone", fromDevice: "Pixel 8", deviceId: "d1", createdAt: min(8) });

const live: Record<number, Transfer> = {
  1: { id: 1, deviceId: "d1", direction: "pc->phone", name: "report.pdf", size: 5_000_000, done: 2_100_000, state: "sending" },
};

const history = (feed: FeedItem[], pinned = 3): History => ({
  feed,
  boards: [{ name: "Work", count: 2 }, { name: "Recipes", count: 1 }],
  counts: { total: feed.length, unpinned: feed.length, pinned, shelf: 0 },
  rev: 1,
  retentionDays: 30,
  retentionCount: 500,
});

const thumbs = ["/ui/media/beach-480.webp", "/ui/media/cafe-480.webp", "/ui/media/dosa-480.webp"];

const base = (over: Partial<FilesCtx> = {}): FilesCtx => ({
  progress: staticProgress({}),
  devices: both,
  look: () => {},
  thumbFor: (id) => thumbs[id % thumbs.length],
  contentFor: () => thumbs[0],
  receiveDir: "C:\\Users\\Sam\\Downloads\\sharebhai",
  showBhai: true,
  energy: "lively",
  ...over,
});

const stripOf = (feed: FeedItem[], devices = both, ctx: Partial<FilesCtx> = {}, pinned = 3, publicBlocked = false) => (
  <FilesProvider value={base({ devices, ...ctx })}>
    <Strip history={history(feed, pinned)} devices={devices} pending={[]} onOpenPanel={() => {}} onAddPhone={() => {}} publicBlocked={publicBlocked} onModel={publishStrip} />
  </FilesProvider>
);

const trail = upload(12, "trail.jpg", "image/jpeg", { createdAt: min(3) }, true);
const sunset = upload(11, "sunset.jpg", "image/jpeg", { createdAt: min(4) }, true);
const bulkFeed = [text(14, "Meet at the east gate at 6.", 4), upload(13, "beach.jpg", "image/jpeg", { createdAt: min(2) }, true), trail, sunset];

const panelOf = (feed: FeedItem[], look?: FeedItem, ctx: Partial<FilesCtx> = {}) => (
  <FilesProvider value={base(ctx)}>
    <Panel history={history(feed, 0)} devices={both} pending={[]} onClose={() => {}} />
    {look && <QuickLook item={look} onClose={() => {}} />}
  </FilesProvider>
);

const zip = upload(21, "photos-march.zip", "application/zip", { createdAt: min(5) });
const photoLook = upload(22, "beach.jpg", "image/jpeg", { createdAt: min(30) }, true);
const pdfGone = upload(23, "report.pdf", "application/pdf", { createdAt: min(6) });

export const MISSING_IDS = [23];

export const P3_STATES: P3State[] = [
  { id: "strip", mode: "strip", render: () => stripOf([gate, link, beach, sending], both, { progress: staticProgress(live) }) },
  { id: "strip-failed", mode: "strip", render: () => stripOf([failed, gate, link, beach], both, {}) },
  { id: "strip-nophone", mode: "strip", render: () => stripOf([], [], {}, 0) },
  { id: "strip-nothing", mode: "strip", render: () => stripOf([], both, {}, 0) },
  { id: "strip-public", mode: "strip", render: () => stripOf([], both.map((d) => ({ ...d, connected: false })), {}, 0, true) },
  { id: "strip-files", mode: "strip", render: () => stripOf([gate, link, beach], both, {}, 0) },
  { id: "strip-nomatch", mode: "strip", render: () => stripOf([gate, link, beach], both, {}, 0) },
  { id: "strip-nopinned", mode: "strip", render: () => stripOf([gate, link, beach], both, {}, 0) },
  { id: "strip-hover-copy", mode: "strip", render: () => stripOf([gate, link, beach, sending], both, { progress: staticProgress(live) }) },
  { id: "strip-hover-tab", mode: "strip", render: () => stripOf([gate, link, beach, sending], both, { progress: staticProgress(live) }) },
  { id: "strip-hover-chip", mode: "strip", render: () => stripOf([gate, link, beach, sending], both, { progress: staticProgress(live) }) },
  { id: "strip-press-copy", mode: "strip", render: () => stripOf([gate, link, beach, sending], both, { progress: staticProgress(live) }) },
  { id: "strip-focus-card", mode: "strip", render: () => stripOf([gate, link, beach, sending], both, { progress: staticProgress(live) }) },
  { id: "strip-focus-chip", mode: "strip", render: () => stripOf([gate, link, beach, sending], both, { progress: staticProgress(live) }) },
  { id: "menu", mode: "strip", render: () => stripOf([gate, link, beach, sending], both, { progress: staticProgress(live) }) },
  { id: "menu-arriving", mode: "strip", render: () => stripOf([gate, link, beach, sending], both, { progress: staticProgress(live) }) },
  { id: "menu-send", mode: "strip", render: () => stripOf([gate, link, beach, sentReport]) },
  { id: "menu-board", mode: "strip", render: () => stripOf([gate, link, beach, sending], both, { progress: staticProgress(live) }) },
  { id: "menu-delete", mode: "strip", render: () => stripOf([gate, link, beach, sending], both, { progress: staticProgress(live) }) },
  { id: "bulk", mode: "panel", render: () => panelOf(bulkFeed) },
  { id: "bulk-delete", mode: "panel", render: () => panelOf(bulkFeed) },
  { id: "look", mode: "panel", render: () => panelOf(bulkFeed, photoLook) },
  { id: "look-cannot", mode: "panel", render: () => panelOf(bulkFeed, photoLook, { contentFor: () => "/ui/media/not-there.webp" }) },
  { id: "look-plain", mode: "panel", render: () => panelOf(bulkFeed, zip) },
  { id: "look-missing", mode: "panel", render: () => panelOf(bulkFeed, pdfGone) },
];

export function installPreviewApi(): void {
  const real = window.fetch.bind(window);
  window.fetch = async (input, init) => {
    const url = typeof input === "string" ? input : input instanceof URL ? input.href : input.url;
    if (url.startsWith("/pc/api/items?")) return Response.json({ items: [], next: null });
    const exists = /^\/pc\/api\/files\/(\d+)\/exists$/.exec(url);
    if (exists) return Response.json({ exists: !MISSING_IDS.includes(Number(exists[1])) });
    if (url === "/pc/api/items/5/retry") return new Response("That file is no longer on this PC. Delete this item from history.", { status: 409 });
    if (url.startsWith("/pc/api/")) return new Response("", { status: 204 });
    return real(input, init);
  };
}
