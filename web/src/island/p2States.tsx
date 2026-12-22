import { useState, type ReactNode } from "react";
import type { PairedDevice, PendingRequest, SendOutcome } from "../pc/types";
import type { FeedItem } from "../shared/feed";
import type { Transfer } from "../shared/size";
import { Capsule } from "./Capsule";
import type { CapsuleView } from "./capsuleView";
import type { DropModel, PeekModel, PickModel } from "./surfaceViews";
import type { StripModel } from "./stripViews";
import { useReaction } from "./useReaction";
import { DropView, PickView } from "./Trays";
import { PeekView } from "./views";

export type P2Mode = "rest" | "peek" | "drop" | "pick";

export interface P2State {
  id: string;
  mode: P2Mode;
  after?: "copy-ok" | "copy-fail";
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
const iphoneHere = device("d2", "iPhone", true);
const tablet = device("d4", "Galaxy Tab", true);
const both = [pixel, iphone];

const link: FeedItem = {
  id: 1,
  direction: "phone->pc",
  kind: "text",
  text: "https://instagram.com/p/C9xQ2-travel-reel",
  createdAt: min(2),
  fromDevice: "Pixel 8",
};
const gate: FeedItem = {
  id: 2,
  direction: "phone->pc",
  kind: "text",
  text: "Meet at the east gate at 6. Gate code 4471.",
  createdAt: min(4),
  fromDevice: "Pixel 8",
};
const freshLink: FeedItem = { ...link, id: 3, fromDevice: "iPhone", createdAt: NOW - 3000 };
const photo: FeedItem = {
  id: 4,
  direction: "phone->pc",
  kind: "file",
  text: "beach.jpg",
  createdAt: NOW - 3000,
  fromDevice: "iPhone",
  file: { name: "beach.jpg", size: 4_200_000, mime: "image/jpeg", state: "done", thumb: true },
};
const failedFile: FeedItem = {
  id: 5,
  direction: "pc->phone",
  kind: "file",
  text: "report.pdf",
  createdAt: min(1),
  fromDevice: "iPhone",
  file: { name: "report.pdf", size: 5_000_000, mime: "application/pdf", state: "failed", thumb: false },
};

const request: PendingRequest = { id: "r1", deviceName: "Pixel 8", code: "4719", createdAt: NOW };
const sentOutcome: SendOutcome = { id: 1, kind: "sent", text: "Sent to iPhone", itemId: null };
const failedOutcome: SendOutcome = { id: 2, kind: "failed", text: "Couldn't send report.pdf", itemId: 5 };

const moving = (id: number, name: string, done: number, size: number, direction: Transfer["direction"] = "phone->pc"): Transfer => ({
  id,
  deviceId: "d1",
  direction,
  name,
  size,
  done,
  state: direction === "phone->pc" ? "receiving" : "sending",
});

const ok = async () => ({ ok: true as const, response: new Response(null, { status: 204 }) });

export interface IslandViewWindow {
  __islandView?: { surface: "rest" | "peek" | "drop" | "pick" | "strip"; view: CapsuleView | PeekModel | DropModel | PickModel | StripModel };
}

export const publishStrip = (view: StripModel) => {
  (window as IslandViewWindow).__islandView = { surface: "strip", view };
};

const publish = (surface: "rest" | "peek" | "drop" | "pick") => (view: CapsuleView | PeekModel | DropModel | PickModel) => {
  (window as IslandViewWindow).__islandView = { surface, view };
};
const publishView = publish("rest");
const publishPeek = publish("peek");
const publishDrop = publish("drop");
const publishPick = publish("pick");

const capsule = (props: Partial<Parameters<typeof Capsule>[0]> = {}, hold: Parameters<typeof Capsule>[0]["hold"] = {}) => (
  <Capsule feed={[link]} devices={both} live loaded energy="lively" onRetry={ok} hold={hold} onView={publishView} {...props} />
);

const expose = (api: Record<string, unknown>) => Object.assign(window, { p2: api });
const bump = (key: string) => {
  const w = window as unknown as { p2log?: Record<string, number> };
  w.p2log = { ...w.p2log, [key]: (w.p2log?.[key] ?? 0) + 1 };
};

function LiveReaction() {
  const [devices, setDevices] = useState<PairedDevice[]>([pixel]);
  const [outcome, setOutcome] = useState<SendOutcome>({ id: 0, kind: "none", text: "", itemId: null });
  const [feed, setFeed] = useState<FeedItem[]>([link]);
  const reaction = useReaction({
    loaded: true,
    devices,
    outcome,
    lastWinkAt: 0,
    onWink: () => bump("wink"),
  });
  expose({
    pair: () => setDevices([pixel, iphone]),
    sent: () => setOutcome({ id: 1, kind: "sent", text: "Sent to iPhone", itemId: null }),
    fail: () => {
      setFeed([failedFile, link]);
      setOutcome(failedOutcome);
    },
    fixed: () => setFeed([{ ...failedFile, file: { ...failedFile.file!, state: "offered" } }, link]),
  });
  return <Capsule feed={feed} devices={devices} live loaded energy="lively" outcome={outcome} reaction={reaction} onRetry={ok} />;
}

function LiveRetry() {
  const [tries, setTries] = useState(0);
  return (
    <Capsule
      feed={[failedFile, link]}
      devices={both}
      live
      loaded
      energy="lively"
      outcome={failedOutcome}
      onRetry={async () => {
        bump("retry");
        setTries(tries + 1);
        return tries === 0
          ? { ok: false as const, error: "That file is no longer on this PC. Delete this item from history." }
          : ok();
      }}
    />
  );
}

const slow = () => {
  bump("chosen");
  return new Promise<{ ok: true; response: Response }>((resolve) => setTimeout(() => resolve({ ok: true, response: new Response(null, { status: 204 }) }), 600));
};

const LONG_PHONE = "Pixel 8 Pro of a person with a very long name";
const longPhone = device("d3", LONG_PHONE, true);
const longText: FeedItem = {
  ...gate,
  id: 6,
  fromDevice: LONG_PHONE,
  text: "Flight BA 142 lands at 18:05, terminal 5. Gate changes will be on the board. Please do not wait at arrivals, the taxi is booked and the driver has your name on a sign. Call me if anything changes before then.",
};
const longName: FeedItem = {
  ...photo,
  id: 7,
  text: "Screenshot_2026-12-11_at_17.41.22_final_final_v3_really_long_name_for_the_overlap_check.jpg",
  fromDevice: LONG_PHONE,
  file: { name: "Screenshot_2026-12-11_at_17.41.22_final_final_v3_really_long_name_for_the_overlap_check.jpg", size: 4_200_000, mime: "image/jpeg", state: "done", thumb: true },
};

export const P2_STATES: P2State[] = [
  { id: "rest", mode: "rest", render: () => capsule() },
  { id: "blink", mode: "rest", render: () => capsule({}, { blink: true }) },
  { id: "phones-two", mode: "rest", render: () => capsule({ devices: [pixel, iphoneHere] }) },
  { id: "phones-many", mode: "rest", render: () => capsule({ devices: [pixel, iphoneHere, tablet] }) },
  { id: "glance", mode: "rest", render: () => capsule({ glance: { text: "Photo from iPhone", em: "· now" } }) },
  { id: "surprised", mode: "rest", render: () => capsule({ pending: [request] }) },
  { id: "busy-one", mode: "rest", render: () => capsule({ moving: [moving(1, "report.pdf", 2_100_000, 5_000_000)] }) },
  {
    id: "busy-many",
    mode: "rest",
    render: () =>
      capsule({ moving: [moving(1, "a.pdf", 36, 100), moving(2, "b.pdf", 100, 100), moving(3, "c.pdf", 68, 100)] }),
  },
  { id: "happy", mode: "rest", render: () => capsule({ reaction: { state: "happy", text: "Sent to iPhone" }, outcome: sentOutcome }) },
  { id: "wink", mode: "rest", render: () => capsule({ reaction: { state: "wink", text: "Pixel 8 is connected" } }) },
  { id: "worried", mode: "rest", render: () => capsule({ feed: [failedFile, link], outcome: failedOutcome }) },
  { id: "notice", mode: "rest", render: () => capsule({ notice: "Skipped a private copy" }) },
  { id: "public", mode: "rest", render: () => capsule({ publicBlocked: true }) },
  { id: "sleepy-connecting", mode: "rest", render: () => capsule({ loaded: false, devices: [], feed: [] }) },
  { id: "sleepy-reconnecting", mode: "rest", render: () => capsule({ live: false }) },
  { id: "sleepy-nophone", mode: "rest", render: () => capsule({ devices: [], feed: [] }) },
  { id: "bhai-off", mode: "rest", render: () => capsule({ showBhai: false }) },
  { id: "live-reaction", mode: "rest", render: () => <LiveReaction /> },
  { id: "live-retry", mode: "rest", render: () => <LiveRetry /> },
  {
    id: "live-peek-hold",
    mode: "peek",
    render: () => <PeekView onModel={publishPeek} peek={{ kind: "item", itemId: 2 }} item={gate} toClipboard energy="lively" onHold={(h) => bump(h ? "holdOn" : "holdOff")} />,
  },
  {
    id: "live-pair",
    mode: "peek",
    render: () => <PeekView onModel={publishPeek} peek={{ kind: "pair", requestId: "r1" }} request={request} toClipboard={false} energy="lively" />,
  },
  {
    id: "live-pick-busy",
    mode: "pick",
    render: () => <PickView onModel={publishPick} pick={{ count: 1, name: "report.pdf", folders: 0 }} devices={both} onChoose={slow} onCancel={() => {}} energy="lively" />,
  },
  {
    id: "peek-pair",
    mode: "peek",
    render: () => <PeekView onModel={publishPeek} peek={{ kind: "pair", requestId: "r1" }} request={request} toClipboard={false} energy="lively" />,
  },
  {
    id: "peek-text",
    mode: "peek",
    render: () => <PeekView onModel={publishPeek} peek={{ kind: "item", itemId: 2 }} item={{ ...gate, createdAt: NOW - 4_000 }} toClipboard energy="lively" />,
  },
  {
    id: "peek-copied",
    mode: "peek",
    after: "copy-ok",
    render: () => <PeekView onModel={publishPeek} peek={{ kind: "item", itemId: 2 }} item={{ ...gate, createdAt: NOW - 4_000 }} toClipboard energy="lively" />,
  },
  {
    id: "peek-blocked",
    mode: "peek",
    after: "copy-fail",
    render: () => <PeekView onModel={publishPeek} peek={{ kind: "item", itemId: 2 }} item={gate} toClipboard energy="lively" />,
  },
  {
    id: "peek-link",
    mode: "peek",
    render: () => <PeekView onModel={publishPeek} peek={{ kind: "item", itemId: 3 }} item={freshLink} toClipboard={false} energy="lively" />,
  },
  {
    id: "peek-file",
    mode: "peek",
    render: () => (
      <PeekView onModel={publishPeek} peek={{ kind: "item", itemId: 4 }} item={photo} toClipboard={false} receiveDir="C:\\Users\\Sam\\Downloads" energy="lively" />
    ),
  },
  {
    id: "peek-sending",
    mode: "peek",
    render: () => (
      <PeekView
        onModel={publishPeek}
        peek={{ kind: "notice", id: 1, text: "Sending report.pdf to Pixel 8" }}
        toClipboard={false}
        sending={moving(9, "report.pdf", 2_100_000, 5_000_000, "pc->phone")}
        energy="lively"
      />
    ),
  },
  {
    id: "peek-missed",
    mode: "peek",
    render: () => <PeekView onModel={publishPeek} peek={{ kind: "notice", id: 2, text: "Drop onto a device or Keep on shelf" }} toClipboard={false} energy="lively" />,
  },
  {
    id: "peek-folder",
    mode: "peek",
    render: () => <PeekView onModel={publishPeek} peek={{ kind: "notice", id: 3, text: "Folders are skipped. Only files can be sent." }} toClipboard={false} energy="lively" />,
  },
  {
    id: "peek-long",
    mode: "peek",
    render: () => <PeekView onModel={publishPeek} peek={{ kind: "item", itemId: 6 }} item={longText} toClipboard energy="lively" />,
  },
  {
    id: "peek-file-long",
    mode: "peek",
    render: () => <PeekView onModel={publishPeek} peek={{ kind: "item", itemId: 7 }} item={longName} toClipboard={false} receiveDir="C:\\Users\\Sam\\Downloads" energy="lively" />,
  },
  {
    id: "drop",
    mode: "drop",
    render: () => <DropView onModel={publishDrop} devices={both} hot="d1" files={{ name: "report.pdf", more: 2 }} energy="lively" />,
  },
  {
    id: "pick",
    mode: "pick",
    render: () => (
      <PickView onModel={publishPick} pick={{ count: 3, name: "report.pdf", folders: 1 }} devices={both} onChoose={ok} onCancel={() => {}} energy="lively" />
    ),
  },
  {
    id: "pick-none",
    mode: "pick",
    render: () => (
      <PickView
        onModel={publishPick}
        pick={{ count: 1, name: "report.pdf", folders: 0, errors: { shelf: "Could not keep report.pdf. The file is no longer there." } }}
        devices={[]}
        onChoose={ok}
        onCancel={() => {}}
        energy="lively"
      />
    ),
  },
  {
    id: "pick-long",
    mode: "pick",
    render: () => (
      <PickView
        onModel={publishPick}
        pick={{ count: 1, name: longName.text, folders: 0, errors: { d3: "That phone is no longer paired. Pair it again, then send again." } }}
        devices={[longPhone, iphone]}
        onChoose={ok}
        onCancel={() => {}}
        energy="lively"
      />
    ),
  },
];
