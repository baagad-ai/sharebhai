import { useState } from "react";
import type { ReactNode } from "react";
import type { PairedDevice, PcState } from "../pc/types";
import type { FeedItem } from "../shared/feed";
import { staticProgress } from "../pc/progressStore";
import { FilesProvider, type FilesCtx, type History } from "./common";
import { matchesKind, type KindFilter } from "./state";
import { Panel } from "./views";

export interface P4State {
  id: string;
  render: () => ReactNode;
}

const NOW = Date.now();
const startOfToday = new Date(NOW).setHours(0, 0, 0, 0);
const min = (n: number) => Math.max(startOfToday, NOW - n * 60_000);
const yesterday = (hour: number) => startOfToday - 24 * 3_600_000 + hour * 3_600_000;

export const PUBLIC_LINE =
  "This network is set to Public. sharebhai only shares on Private networks. Set this network to Private in Windows Settings, then try again.";

const pixel: PairedDevice = { id: "d1", name: "Pixel 8", connectedAt: new Date(2026, 11, 8, 10, 0).getTime(), secure: true, connected: true };
const iphone: PairedDevice = { id: "d2", name: "iPhone", connectedAt: new Date(2026, 11, 9, 10, 0).getTime(), secure: false, connected: false };
const both = [pixel, iphone];

const file = (id: number, name: string, mime: string, size: number, over: Partial<FeedItem>, thumb = false, state = "done"): FeedItem => ({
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

const text = (id: number, t: string, createdAt: number, over: Partial<FeedItem> = {}): FeedItem => ({
  id,
  direction: "phone->pc",
  kind: "text",
  text: t,
  createdAt,
  fromDevice: "Pixel 8",
  ...over,
});

export const FEED: FeedItem[] = [
  file(30, "invoice-0412.pdf", "application/pdf", 240_000, { direction: "pc->phone", fromDevice: "Pixel 8", deviceId: "d1", createdAt: min(300) }, false, "shelf"),
  text(29, "https://instagram.com/p/C9xQ2-travel-reel", min(12), { fromDevice: "iPhone" }),
  file(28, "beach.jpg", "image/jpeg", 4_200_000, { createdAt: min(10) }, true),
  text(27, "Meet at the east gate at 6. Gate code 4471.", min(4)),
  text(26, "Wi-Fi password for the studio: blue-heron-42", yesterday(20), { direction: "pc->phone", fromDevice: undefined, pinned: true }),
  file(25, "report-march.pdf", "application/pdf", 5_000_000, { direction: "pc->phone", fromDevice: "Pixel 8", deviceId: "d1", createdAt: yesterday(18) }),
  file(24, "trail.jpg", "image/jpeg", 3_100_000, { createdAt: yesterday(15) }, true),
].sort((a, b) => b.id - a.id);

export const MOVING_FEED: FeedItem[] = [
  file(43, "clip.mp4", "video/mp4", 48_000_000, { createdAt: min(2) }, false, "receiving"),
  file(42, "report.pdf", "application/pdf", 5_000_000, { direction: "pc->phone", fromDevice: "Pixel 8", deviceId: "d1", createdAt: min(3) }, false, "sending"),
  text(41, "Meet at the east gate at 6.", min(5)),
];

export const BULK_FEED: FeedItem[] = [
  file(14, "beach.jpg", "image/jpeg", 4_200_000, { createdAt: min(2) }, true),
  file(13, "trail.jpg", "image/jpeg", 3_100_000, { createdAt: min(3) }, true),
  file(12, "sunset.jpg", "image/jpeg", 2_800_000, { createdAt: min(4) }, true),
  text(11, "Meet at the east gate at 6.", min(5)),
];

const thumbs = ["/ui/media/beach-480.webp", "/ui/media/cafe-480.webp", "/ui/media/dosa-480.webp"];

const history = (feed: FeedItem[], total = 48, pinned = 3): History => ({
  feed,
  boards: [
    { name: "Trip to Goa", count: total === 0 ? 0 : 6 },
    { name: "Recipes", count: total === 0 ? 0 : 4 },
  ],
  counts: { total, unpinned: total - pinned, pinned, shelf: feed.some((i) => i.file?.state === "shelf") ? 1 : 0 },
  rev: 1,
  retentionDays: 30,
  retentionCount: 2000,
});

export const pcFixture = (over: Partial<PcState> = {}): PcState =>
  ({
    lanUrl: "http://192.168.1.24:8787/",
    pairUrl: "http://192.168.1.24:8787/#t=abc",
    pairingExpiresAt: 0,
    pending: [],
    devices: both,
    feed: [],
    clips: {},
    pcClipboardPush: true,
    phoneClipboardToPc: true,
    serverWarnings: [],
    retentionDays: 30,
    retentionCount: 2000,
    historyRev: 1,
    historyCounts: { total: 48, unpinned: 45, pinned: 3, shelf: 1 },
    boards: [
      { name: "Trip to Goa", count: 6 },
      { name: "Recipes", count: 4 },
    ],
    maxFileBytes: 4 * 1024 ** 3,
    setupDone: true,
    lanEnabled: true,
    lan: { open: true, bound: true, error: null, public: false, publicBlocked: false },
    explorerMenu: true,
    startWithWindows: true,
    settingErrors: {},
    showBhai: true,
    bhaiEnergy: "calm",
    rotatingLine: { lastItem: true, phonesHere: true, tips: true, today: false },
    lastWinkAt: 0,
    lastTipAt: 0,
    todayCount: 3,
    notice: { id: 0, text: "" },
    sendOutcome: { id: 0, kind: "none", text: "", itemId: 0 },
    pick: null,
    receiveDir: "C:\\Users\\Priya\\Downloads\\sharebhai",
    transfers: [],
    privateSkippedAt: 0,
    httpsUrl: "https://192.168.1.24:8443",
    ...over,
  }) as PcState;

const base = (devices: PairedDevice[], over: Partial<FilesCtx> = {}): FilesCtx => ({
  progress: staticProgress({}),
  devices,
  look: () => {},
  thumbFor: (id) => thumbs[id % thumbs.length],
  contentFor: () => thumbs[0],
  receiveDir: "C:\\Users\\Priya\\Downloads\\sharebhai",
  showBhai: true,
  energy: "calm",
  ...over,
});

interface PanelProps {
  feed: FeedItem[];
  devices?: PairedDevice[];
  pc?: Partial<PcState>;
  total?: number;
  pinned?: number;
}

function Live({ feed, devices = both, pc = {}, total, pinned }: PanelProps) {
  const [state, setState] = useState<PcState>(() => pcFixture({ devices, ...pc }));
  const w = window as unknown as { __setPc?: (patch: Partial<PcState>) => void };
  w.__setPc = (patch) => setState((cur) => ({ ...cur, ...patch }));
  const w2 = window as unknown as { __applySettings?: (body: Record<string, unknown>) => void };
  w2.__applySettings = (body) =>
    setState((cur) => {
      const next = { ...cur, ...body } as PcState;
      if (body.rotatingLine) next.rotatingLine = { ...cur.rotatingLine, ...(body.rotatingLine as object) };
      return next;
    });
  return (
    <FilesProvider value={base(state.devices, { showBhai: state.showBhai, energy: state.bhaiEnergy })}>
      <Panel
        pc={state}
        history={history(feed, total, pinned)}
        devices={state.devices}
        pending={[]}
        onClose={() => {}}
        addPhoneView={<div />}
      />
    </FilesProvider>
  );
}

const panel = (p: PanelProps) => () => <Live {...p} />;

export const P4_STATES: P4State[] = [
  { id: "everything", render: panel({ feed: FEED }) },
  { id: "empty", render: panel({ feed: [], total: 0, pinned: 0, devices: [] }) },
  { id: "phones", render: panel({ feed: FEED }) },
  { id: "phone-edit", render: panel({ feed: FEED }) },
  { id: "phone-remove", render: panel({ feed: FEED }) },
  { id: "phones-none", render: panel({ feed: [], devices: [], pc: { lanEnabled: false, lan: { open: false, bound: false, error: null, public: false, publicBlocked: false } } }) },
  { id: "security", render: panel({ feed: FEED }) },
  { id: "security-new", render: panel({ feed: FEED }) },
  { id: "settings", render: panel({ feed: FEED }) },
  { id: "public-blocked", render: panel({ feed: [], total: 0, pinned: 0, pc: { lan: { open: false, bound: false, error: "This network is set to Public.", public: false, publicBlocked: true } } }) },
  { id: "phones-public", render: panel({ feed: FEED, pc: { lan: { open: false, bound: false, error: "This network is set to Public.", public: false, publicBlocked: true } } }) },
  { id: "settings-public-blocked", render: panel({ feed: FEED, pc: { lan: { open: false, bound: false, error: "This network is set to Public.", public: false, publicBlocked: true } } }) },
  {
    id: "settings-public-chosen",
    render: panel({ feed: FEED, pc: { lan: { open: true, bound: true, error: null, public: true, publicBlocked: false } } }),
  },
  { id: "settings-clear", render: panel({ feed: FEED }) },
  {
    id: "settings-states",
    render: panel({
      feed: FEED,
      pc: {
        lan: { open: false, bound: false, error: null, public: false, publicBlocked: false },
        startWithWindows: false,
        settingErrors: { startWithWindows: "Windows did not accept the change. Try again, or turn it on in Settings \u203a Apps \u203a Startup." },
      },
    }),
  },
  { id: "settings-nothing", render: panel({ feed: FEED, pc: { historyCounts: { total: 3, unpinned: 0, pinned: 3, shelf: 0 } } }) },
  { id: "bulk", render: panel({ feed: BULK_FEED, total: 4, pinned: 0 }) },
  { id: "moving", render: panel({ feed: MOVING_FEED, total: 3, pinned: 0 }) },
];

export interface PreviewCalls {
  url: string;
  method: string;
  body: unknown;
}

export function installP4Api(): void {
  const real = window.fetch.bind(window);
  const calls: PreviewCalls[] = [];
  const w = window as unknown as {
    __calls: PreviewCalls[];
    __gets: string[];
    __lanPublic: boolean;
    __network: string;
    __failForget: boolean;
    __privateAnswer: string;
    __publicAllowed: boolean;
    __failItems: boolean;
    __failSecure: boolean;
    __secureOk: boolean;
    __older: boolean;
    __settingsDelay: number;
  };
  w.__calls = calls;
  w.__gets = [];
  w.__lanPublic = false;
  w.__network = "private";
  w.__failForget = false;
  w.__privateAnswer = "declined";
  w.__publicAllowed = false;
  w.__failItems = false;
  w.__failSecure = false;
  w.__secureOk = false;
  w.__older = false;
  w.__settingsDelay = 0;
  window.fetch = async (input, init) => {
    const url = typeof input === "string" ? input : input instanceof URL ? input.href : input.url;
    if (!url.startsWith("/pc/api/")) return real(input, init);
    const method = init?.method ?? "GET";
    const body = init?.body ? JSON.parse(String(init.body)) : undefined;
    if (method === "POST") calls.push({ url, method, body });
    else w.__gets.push(url);
    if (url.startsWith("/pc/api/items?")) {
      const params = new URL(url, location.origin).searchParams;
      if (w.__failItems) return new Response("Could not read the list.", { status: 500 });
      if (w.__older) {
        if (!params.get("before")) return Response.json({ items: FEED.slice(0, 3), next: 99 });
        await new Promise((resolve) => setTimeout(resolve, 300));
        return Response.json({ items: FEED.slice(2, 6), next: null });
      }
      const kind = (params.get("filter") ?? "all") as KindFilter;
      const q = (params.get("q") ?? "").toLowerCase();
      const source = new URLSearchParams(location.search).get("state") === "bulk" ? BULK_FEED : FEED;
      const feed = source.filter((i) => matchesKind(i, kind) && i.text.toLowerCase().includes(q));
      return Response.json({ items: feed, next: null });
    }
    if (url === "/pc/api/secure" && method === "GET" && w.__failSecure) return new Response("no", { status: 500 });
    if (url === "/pc/api/secure" && method === "GET") {
      return Response.json({
        fingerprintShort: "7F3A 91C2 0B5E 44D8",
        fingerprintSha256: "7F:3A:91:C2:0B:5E:44:D8:11:22:33:44:55:66:77:88:99:AA:BB:CC:DD:EE:FF:00:12:34:56:78:9A:BC:DE:F0",
        caCreatedAt: new Date(2026, 11, 8, 9, 0).getTime(),
        httpsUrl: "https://192.168.1.24:8443",
        hasAddress: true,
        devicesSecure: [],
      });
    }
    if (url === "/pc/api/secure/regenerate") {
      await new Promise((resolve) => setTimeout(resolve, 300));
      return Response.json({
        fingerprintShort: "AB12 CD34 EF56 7890",
        fingerprintSha256: "AB:12",
        caCreatedAt: Date.now(),
        httpsUrl: "https://192.168.1.24:8443",
        hasAddress: true,
        devicesSecure: [],
      });
    }
    if (url === "/pc/api/devices/d2/secure") {
      if (!w.__secureOk) {
        return new Response("Open sharebhai on the phone, on this Wi-Fi. Then choose Secure this phone again.", { status: 409 });
      }
      return new Response(null, { status: 204 });
    }
    if (url === "/pc/api/firewall" && method === "GET") {
      return Response.json({ state: "pending", network: w.__network, publicAllowed: w.__publicAllowed });
    }
    if (url === "/pc/api/network/make-private") {
      if (w.__privateAnswer === "done") w.__network = "private";
      return Response.json({ result: w.__privateAnswer });
    }
    if (url === "/pc/api/lan/forget-public" && w.__failForget) {
      return new Response("Could not save the change, so nothing changed. Try again.", { status: 500 });
    }
    if (url === "/pc/api/lan/open" && w.__lanPublic) {
      if (!(body as { allowPublic?: boolean } | undefined)?.allowPublic) return new Response(PUBLIC_LINE, { status: 409 });
      w.__lanPublic = false;
    }
    if (url === "/pc/api/settings" && w.__settingsDelay) await new Promise((resolve) => setTimeout(resolve, w.__settingsDelay));
    if (url === "/pc/api/settings" && body) (window as unknown as { __applySettings?: (b: unknown) => void }).__applySettings?.(body);
    const slow = ["/pc/api/items/delete", "/pc/api/items/pin", "/pc/api/items/clear-unpinned", "/pc/api/secure/regenerate"];
    if (slow.includes(url) || url.endsWith("/revoke")) await new Promise((resolve) => setTimeout(resolve, 300));
    return new Response(null, { status: 204 });
  };
}
