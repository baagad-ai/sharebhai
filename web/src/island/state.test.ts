import { describe, expect, it } from "vitest";
import type { FeedItem } from "../shared/feed";
import type { PendingRequest } from "../pc/types";
import {
  activeTransfers,
  ago,
  clearConfirm,
  clearCopy,
  clipLine,
  clipRows,
  clipWord,
  emptyList,
  linkParts,
  urlBreaks,
  listSummary,
  presenceLabel,
  deliveryLine,
  fingerprintGroups,
  pairedOn,
  securedSummary,
  shortDir,
  reachState,
  recentFrom,
  keptLine,
  whenLine,
  KIND_FILTERS,
  phonesSummary,
  fileIconKind,
  fileMenuOf,
  dayLabel,
  detectArrival,
  FILE_LIMITS,
  RETENTION_COUNTS,
  RETENTION_DAYS,
  presetOptions,
  deviceModel,
  nameEdit,
  MAX_DEVICE_NAME,
  dropTargets,
  groupByDay,
  initialState,
  isLink,
  localList,
  matchesKind,
  progressOf,
  matchesQuery,
  pickHeading,
  pickTargets,
  reduce,
  shelfFirst,
  retentionSentence,
  serverQuery,
  showsKindChips,
  skipNoticeLeft,
  toggleSelect,
  type Action,
  type IslandState,
} from "./state";

const item = (id: number, over: Partial<FeedItem> = {}): FeedItem => ({
  id,
  direction: "phone->pc",
  kind: "text",
  text: `t${id}`,
  createdAt: 1_000 * id,
  fromDevice: "iPhone",
  ...over,
});
const req = (id: string): PendingRequest => ({ id, deviceName: "Pixel", code: "1234", createdAt: 1 });
const run = (s: IslandState, ...a: Action[]) => a.reduce(reduce, s);

describe("island modes", () => {
  it("hover opens the strip from rest only, and leaving closes it", () => {
    expect(run(initialState, { t: "hover-open" }).mode).toBe("strip");
    expect(run(initialState, { t: "hover-close" }).mode).toBe("rest");
    expect(run(initialState, { t: "open-panel" }, { t: "hover-close" }).mode).toBe("panel");
  });
  it("Escape steps back one level", () => {
    expect(run(initialState, { t: "open-panel" }, { t: "escape" }).mode).toBe("strip");
    expect(run(initialState, { t: "open-panel" }, { t: "escape" }, { t: "escape" }).mode).toBe("rest");
    expect(run(initialState, { t: "escape" }).mode).toBe("rest");
  });
  it("the hotkey toggles the strip", () => {
    expect(run(initialState, { t: "toggle" }).mode).toBe("strip");
    expect(run(initialState, { t: "toggle" }, { t: "toggle" }).mode).toBe("rest");
    expect(run(initialState, { t: "open-panel" }, { t: "toggle" }).mode).toBe("rest");
  });
  it("a peek does not take over an open strip, and a held peek stays", () => {
    const strip = run(initialState, { t: "toggle" });
    expect(reduce(strip, { t: "peek", peek: { kind: "item", itemId: 1 } })).toBe(strip);
    const peek = run(initialState, { t: "peek", peek: { kind: "item", itemId: 1 } });
    expect(peek.mode).toBe("peek");
    expect(run(peek, { t: "hold", held: true }, { t: "peek-timeout" }).mode).toBe("peek");
    expect(
      run(peek, { t: "hold", held: true }, { t: "hold", held: false }, { t: "peek-timeout" }).mode,
    ).toBe("rest");
    expect(run(peek, { t: "hold", held: true }, { t: "dismiss" }).mode).toBe("rest");
    const pair = run(initialState, { t: "peek", peek: { kind: "pair", requestId: "a" } });
    expect(reduce(pair, { t: "peek", peek: { kind: "item", itemId: 3 } })).toBe(pair);
  });
});

describe("arrivals", () => {
  it("records the first snapshot without a peek", () => {
    const r = detectArrival(null, [item(1), item(2)], [req("a")]);
    expect(r.peek).toBeNull();
    expect(r.seen.lastItemId).toBe(2);
  });
  it("peeks at a new item from a phone, not one from this PC", () => {
    const { seen } = detectArrival(null, [item(1)], []);
    expect(detectArrival(seen, [item(1), item(2)], []).peek).toEqual({ kind: "item", itemId: 2 });
    expect(detectArrival(seen, [item(1), item(2, { direction: "pc->phone" })], []).peek).toBeNull();
  });
  it("a new pairing request beats a new item, and is only announced once", () => {
    const { seen } = detectArrival(null, [item(1)], []);
    const r = detectArrival(seen, [item(1), item(2)], [req("a")]);
    expect(r.peek).toEqual({ kind: "pair", requestId: "a" });
    expect(detectArrival(r.seen, [item(1), item(2)], [req("a")]).peek).toBeNull();
  });
});

describe("feed helpers", () => {
  it("searches the text and the device name", () => {
    expect(matchesQuery(item(1, { text: "Hello World" }), "world")).toBe(true);
    expect(matchesQuery(item(1), "iphone")).toBe(true);
    expect(matchesQuery(item(1), "zzz")).toBe(false);
    expect(matchesQuery(item(1), "  ")).toBe(true);
  });
  it("tells a whole link from text", () => {
    expect(isLink("https://example.com/a?b=1")).toBe(true);
    expect(isLink("see https://example.com")).toBe(false);
  });
  it("guesses a tablet by name", () => {
    expect(deviceModel("Priya's iPad")).toBe("tablet");
    expect(deviceModel("Pixel 8")).toBe("phone");
  });
  it("groups by calendar day, newest first", () => {
    const now = new Date(2026, 11, 9, 15).getTime();
    const at = (d: number, h: number) => new Date(2026, 11, d, h).getTime();
    const groups = groupByDay(
      [
        item(1, { createdAt: at(8, 9) }),
        item(2, { createdAt: at(9, 8) }),
        item(3, { createdAt: at(9, 12) }),
      ],
      now,
    );
    expect(groups.map((g) => g.label)).toEqual(["Today", "Yesterday"]);
    expect(groups[0].items.map((i) => i.id)).toEqual([3, 2]);
    expect(dayLabel(at(5, 9), now)).not.toBe("Today");
  });
  it("writes short ages", () => {
    expect(ago(1000, 1000 + 10_000)).toBe("now");
    expect(ago(0, 5 * 60_000)).toBe("5 min");
    expect(ago(0, 3 * 3600_000)).toBe("3 h");
  });
});

describe("saved history helpers", () => {
  const f = (id: number, over: Partial<FeedItem> = {}) => item(id, over);
  it("lists a section from the snapshot, newest first", () => {
    const feed = [f(1, { pinned: true }), f(2), f(3, { board: "Work" }), f(4, { pinned: true, board: "Work" })];
    expect(localList(feed, { kind: "all" }).map((i) => i.id)).toEqual([4, 3, 2, 1]);
    expect(localList(feed, { kind: "pinned" }).map((i) => i.id)).toEqual([4, 1]);
    expect(localList(feed, { kind: "board", name: "Work" }).map((i) => i.id)).toEqual([4, 3]);
  });
  it("asks the server for searches and boards only", () => {
    expect(serverQuery({ kind: "all" }, "  ")).toBeNull();
    expect(serverQuery({ kind: "pinned" }, "")).toBeNull();
    expect(serverQuery({ kind: "all" }, " milk ")).toEqual({ q: "milk" });
    expect(serverQuery({ kind: "pinned" }, "milk")).toEqual({ q: "milk", pinned: true });
    expect(serverQuery({ kind: "board", name: "Work" }, "")).toEqual({ q: "", board: "Work" });
  });
  it("selects one, or several with a modifier", () => {
    expect(toggleSelect([], 5, false)).toEqual([5]);
    expect(toggleSelect([1, 2], 5, false)).toEqual([5]);
    expect(toggleSelect([1], 2, true)).toEqual([1, 2]);
    expect(toggleSelect([1, 2], 1, true)).toEqual([2]);
  });
  it("states the count and that pins stay before clearing", () => {
    const c = clearConfirm({ total: 15, unpinned: 12, pinned: 3 });
    expect(c.canClear).toBe(true);
    expect(c.message).toContain("Delete 12 items from history?");
    expect(c.message).toContain("Files stay");
    expect(c.message).toContain("3 items you pinned will stay");
    expect(c.button).toBe("Delete 12");
    expect(clearConfirm({ total: 1, unpinned: 1, pinned: 0 }).message).toContain("Delete 1 item from history?");
    expect(clearConfirm({ total: 2, unpinned: 0, pinned: 2 }).canClear).toBe(false);
  });
  it("shows the private-copy line for six seconds", () => {
    expect(skipNoticeLeft(0, 10_000)).toBe(0);
    expect(skipNoticeLeft(10_000, 12_000)).toBe(4000);
    expect(skipNoticeLeft(10_000, 20_000)).toBe(0);
  });
  it("says what retention does", () => {
    expect(retentionSentence(30, 2000)).toBe("Unpinned items are kept for 30 days or the newest 2,000. Pins stay.");
    expect(retentionSentence(1, 10)).toContain("1 day ");
  });
});

describe("files in the island", () => {
  const file = (id: number, over: Partial<FeedItem["file"] & object> = {}, dir: FeedItem["direction"] = "phone->pc"): FeedItem => ({
    ...item(id, { direction: dir, kind: "file", text: `f${id}.jpg` }),
    file: { name: `f${id}.jpg`, size: 1000, mime: "image/jpeg", state: "done", thumb: true, ...over },
  });
  const tr = (id: number, done: number, state: "receiving" | "sending" | "done" = "receiving") => ({
    id, deviceId: "d", direction: "phone->pc" as const, name: "x", size: 1000, done, state,
  });

  it("announces a received file once, when it is done, not while it arrives", () => {
    const { seen } = detectArrival(null, [item(1)], []);
    const arriving = [item(1), file(2, { state: "receiving" })];
    const a = detectArrival(seen, arriving, []);
    expect(a.peek).toBeNull();
    const done = [item(1), file(2, { state: "done" })];
    const b = detectArrival(a.seen, done, []);
    expect(b.peek).toEqual({ kind: "item", itemId: 2 });
    expect(detectArrival(b.seen, done, []).peek).toBeNull();
  });
  it("does not announce a file this PC sent, or one already done at start", () => {
    const first = detectArrival(null, [file(5)], []);
    expect(first.peek).toBeNull();
    expect(detectArrival(first.seen, [file(5), file(6, {}, "pc->phone")], []).peek).toBeNull();
  });
  it("filters photos and videos from other files", () => {
    const pdf = file(3, { mime: "application/pdf" });
    expect(matchesKind(file(1), "media")).toBe(true);
    expect(matchesKind(pdf, "media")).toBe(false);
    expect(matchesKind(pdf, "files")).toBe(true);
    expect(matchesKind(item(9), "files")).toBe(false);
    expect(matchesKind(item(9), "all")).toBe(true);
  });
  it("builds the Received, Sent and Moving lists", () => {
    const feed = [item(1), file(2), file(3, {}, "pc->phone"), file(4, { state: "receiving" })];
    expect(localList(feed, { kind: "received" }).map((i) => i.id)).toEqual([4, 2]);
    expect(localList(feed, { kind: "sent" }).map((i) => i.id)).toEqual([3]);
    expect(localList(feed, { kind: "moving" }).map((i) => i.id)).toEqual([4]);
    expect(serverQuery({ kind: "received" }, "")).toEqual({ q: "", filter: "received" });
    expect(serverQuery({ kind: "all" }, "", "media")).toEqual({ q: "", filter: "media" });
    expect(serverQuery({ kind: "all" }, "", "all")).toBeNull();
  });
  it("searches and filters Moving now from the local list, never from the server", () => {
    const moving = [
      file(1, { state: "receiving", name: "beach.jpg" }),
      file(2, { state: "sending", name: "plan.pdf", mime: "application/pdf" }),
      file(3, { state: "done", name: "beach-done.jpg" }),
    ];
    expect(serverQuery({ kind: "moving" }, "beach")).toBeNull();
    expect(serverQuery({ kind: "moving" }, "", "files")).toBeNull();
    expect(localList(moving, { kind: "moving" }, "all", "beach").map((i) => i.id)).toEqual([1]);
    expect(localList(moving, { kind: "moving" }, "files").map((i) => i.id)).toEqual([2]);
    expect(localList(moving, { kind: "moving" }, "all", "  ").map((i) => i.id)).toEqual([2, 1]);
  });
  it("shows the kind chips only where the kind can be combined with the list", () => {
    for (const kind of ["all", "pinned", "moving"] as const) expect(showsKindChips({ kind })).toBe(true);
    expect(showsKindChips({ kind: "board", name: "Work" })).toBe(true);
    for (const kind of ["received", "sent", "devices", "security", "settings"] as const) expect(showsKindChips({ kind })).toBe(false);
  });
  it("shows what is moving from live progress over the snapshot", () => {
    const snap = [tr(1, 100), tr(2, 0, "sending")];
    const live = { 1: tr(1, 600), 2: tr(2, 1000, "done"), 3: tr(3, 5) };
    expect(activeTransfers(snap, live).map((t) => [t.id, t.done])).toEqual([[1, 600], [3, 5]]);
  });
  it("reads progress, finished files count as complete", () => {
    expect(progressOf(file(1, { state: "receiving" }), { 1: tr(1, 250) })).toEqual({ done: 250, size: 1000, pct: 25 });
    expect(progressOf(file(2), {}).pct).toBe(100);
    expect(progressOf(file(3, { state: "receiving" }), {}).pct).toBe(0);
  });
  it("says when an offer waits for the phone", () => {
    const sent = { ...file(1, { state: "offered" }, "pc->phone"), fromDevice: "Priya's iPhone" };
    expect(deliveryLine(sent, false, "offered")).toBe("Waits until Priya's iPhone opens sharebhai");
    expect(deliveryLine(sent, true, "offered")).toBe("Ready for Priya's iPhone to download");
    expect(deliveryLine(sent, true, "done")).toBe("Sent to Priya's iPhone");
  });
  it("picks a glass icon by type", () => {
    expect(fileIconKind("image/png")).toBe("photo");
    expect(fileIconKind("video/mp4")).toBe("video");
    expect(fileIconKind("application/pdf")).toBe("file");
  });
});

describe("drop tray and notices", () => {
  const f = (id: number, state: string, dir: FeedItem["direction"] = "pc->phone"): FeedItem => ({
    ...item(id, { direction: dir, kind: "file" }),
    file: { name: `f${id}`, size: 1, mime: "image/png", state, thumb: false },
  });
  it("opens the tray for a drag and closes it when the drag leaves", () => {
    expect(run(initialState, { t: "drag-enter" }).mode).toBe("drop");
    expect(run(initialState, { t: "open-panel" }, { t: "drag-enter" }).mode).toBe("drop");
    expect(run(initialState, { t: "drag-enter" }, { t: "drag-leave" }).mode).toBe("rest");
    expect(run(initialState, { t: "drag-leave" }).mode).toBe("rest");
    // Esc backs out of the tray, and a peek cannot take it over.
    expect(run(initialState, { t: "drag-enter" }, { t: "escape" }).mode).toBe("rest");
    const tray = run(initialState, { t: "drag-enter" });
    expect(reduce(tray, { t: "peek", peek: { kind: "notice", id: 1, text: "x" } })).toBe(tray);
  });
  it("shows a notice once, after the first snapshot, and never over a pairing request", () => {
    const first = detectArrival(null, [], [], { id: 3, text: "old" });
    expect(first.peek).toBeNull();
    expect(detectArrival(first.seen, [], [], { id: 3, text: "old" }).peek).toBeNull();
    const next = detectArrival(first.seen, [], [], { id: 4, text: "Sending 3 files to Pixel 8" });
    expect(next.peek).toEqual({ kind: "notice", id: 4, text: "Sending 3 files to Pixel 8" });
    expect(detectArrival(next.seen, [], [], { id: 4, text: "Sending 3 files to Pixel 8" }).peek).toBeNull();
    const pair = detectArrival(first.seen, [], [req("a")], { id: 5, text: "z" });
    expect(pair.peek).toEqual({ kind: "pair", requestId: "a" });
    const waiting = run(initialState, { t: "peek", peek: { kind: "pair", requestId: "a" } });
    expect(reduce(waiting, { t: "peek", peek: { kind: "notice", id: 6, text: "z" } })).toBe(waiting);
  });
  it("puts the shelf first, and keeps it out of Sent", () => {
    const feed = [f(1, "done"), f(2, "shelf"), f(3, "offered"), f(4, "shelf")];
    expect(shelfFirst(feed).map((i) => i.id)).toEqual([2, 4, 1, 3]);
    expect(localList(feed, { kind: "sent" }).map((i) => i.id)).toEqual([3, 1]);
  });
  it("lists the tray targets with their status, the shelf last", () => {
    expect(dropTargets([]).map((t) => t.id)).toEqual(["shelf"]);
    expect(dropTargets([{ id: "a", name: "Pixel 8" }]).map((t) => t.id)).toEqual(["a", "shelf"]);
    const t = dropTargets([
      { id: "a", name: "Pixel 8", connected: true },
      { id: "b", name: "iPad", connected: false },
    ]);
    expect(t.map((x) => x.id)).toEqual(["all", "a", "b", "shelf"]);
    expect(t[1].line).toBe("Ready");
    expect(t[2].line).toBe("Waits until it opens sharebhai");
    expect(t[0].title).toBe("All phones");
    expect(t[0].line).toBe("2 phones");
  });
  it("opens the Send to picker over anything, and only Esc handled by the page closes it", () => {
    expect(run(initialState, { t: "pick-open" }).mode).toBe("pick");
    expect(run(initialState, { t: "open-panel" }, { t: "pick-open" }).mode).toBe("pick");
    const picking = run(initialState, { t: "pick-open" });
    expect(reduce(picking, { t: "escape" })).toBe(picking);
    expect(reduce(picking, { t: "peek", peek: { kind: "notice", id: 1, text: "x" } })).toBe(picking);
    expect(reduce(picking, { t: "setup-open" })).toBe(picking);
    expect(run(picking, { t: "pick-close" }).mode).toBe("rest");
    expect(run(initialState, { t: "pick-close" }).mode).toBe("rest");
  });
  it("lists the picker targets: Add a phone first when none is paired", () => {
    expect(pickTargets([]).map((x) => x.id)).toEqual(["add", "shelf"]);
    expect(pickTargets([{ id: "a", name: "Pixel 8" }]).map((x) => x.id)).toEqual(["a", "shelf"]);
  });
  it("says what is being sent", () => {
    expect(pickHeading({ count: 1, name: "photo.jpg" })).toBe("Send photo.jpg to");
    expect(pickHeading({ count: 3, name: "photo.jpg" })).toBe("Send 3 files to");
  });
});

import {
  BLOCKED_STEPS,
  connectedName,
  firewallView,
  fixLine,
  PUBLIC_STEPS,
  publicCheckLine,
  showsHandSteps,
  qrExpired,
  shortAddress,
  fitsWindow,
  shouldRunSetup,
  stepLabel,
} from "./setupRules";

describe("setup rules", () => {
  it("runs once on a fresh install and never again once done, skipped or paired", () => {
    expect(shouldRunSetup(null, false)).toBe(false);
    expect(shouldRunSetup({ setupDone: false, devices: [] }, false)).toBe(true);
    expect(shouldRunSetup({ setupDone: true, devices: [] }, false)).toBe(false);
    expect(shouldRunSetup({ setupDone: false, devices: [] }, true)).toBe(false);
    const phone = { id: "a", name: "Pixel", connectedAt: 1, secure: false };
    expect(shouldRunSetup({ setupDone: false, devices: [phone] }, false)).toBe(false);
  });
  it("chooses the firewall view from what Windows said", () => {
    const base = { opened: false, asked: true, error: null, fw: null, allowPublic: false };
    expect(firewallView(base)).toBe("explain");
    expect(firewallView({ ...base, asked: false })).toBe("checking");
    expect(firewallView({ ...base, fw: { state: "pending", network: "public", publicAllowed: false } })).toBe("public");
    expect(firewallView({ ...base, fw: { state: "pending", network: "public", publicAllowed: false }, allowPublic: true })).toBe("explain");
    expect(firewallView({ ...base, fw: { state: "pending", network: "public", publicAllowed: true } })).toBe("explain");
    const opened = { ...base, opened: true };
    expect(firewallView({ ...opened, fw: { state: "pending", network: "private", publicAllowed: false } })).toBe("waiting");
    expect(firewallView({ ...opened, fw: { state: "unknown", network: "unknown", publicAllowed: false } })).toBe("waiting");
    expect(firewallView({ ...opened, fw: { state: "allowed", network: "private", publicAllowed: false } })).toBe("allowed");
    expect(firewallView({ ...opened, fw: { state: "blocked", network: "private", publicAllowed: false } })).toBe("blocked");
    expect(firewallView({ ...opened, error: "No address", fw: null })).toBe("failed");
  });
  it("never shows a step that is already done, for every state Windows can report", () => {
    const states = ["allowed", "blocked", "pending", "unknown"] as const;
    const networks = ["private", "public", "domain", "unknown"] as const;
    for (const state of states)
      for (const network of networks)
        for (const publicAllowed of [false, true])
          for (const allowPublic of [false, true]) {
            const fw = { state, network, publicAllowed };
            const view = firewallView({ opened: false, asked: true, error: null, fw, allowPublic });
            const publicBlocks = network === "public" && !publicAllowed && !allowPublic;
            const label = JSON.stringify({ fw, allowPublic, view });
            if (publicBlocks) expect(view, label).toBe("public");
            else if (state === "allowed") expect(view, label).toBe("skip");
            else if (state === "blocked") expect(view, label).toBe("blocked");
            else expect(view, label).toBe("explain");
          }
  });
  it("words what happened with the Windows permission prompt", () => {
    const idle = { busy: false, result: null };
    expect(fixLine("firewall", idle)).toBe("");
    expect(fixLine("network", { busy: true, result: null })).toBe("Waiting for you to answer Windows.");
    expect(fixLine("network", { busy: false, result: "done" })).toBe("Done. Checking Windows.");
    expect(fixLine("network", { busy: false, result: "declined" })).toBe(
      "Windows did not change the network. You can do it by hand below.",
    );
    expect(fixLine("firewall", { busy: false, result: "declined" })).toBe(
      "Windows did not add the rule. You can do it by hand below.",
    );
    expect(fixLine("firewall", { busy: false, result: "failed" })).toBe(
      "Windows could not make the change. You can do it by hand below.",
    );
    expect(showsHandSteps(idle)).toBe(false);
    expect(showsHandSteps({ busy: true, result: null })).toBe(false);
    expect(showsHandSteps({ busy: false, result: "done" })).toBe(false);
    expect(showsHandSteps({ busy: false, result: "declined" })).toBe(true);
    expect(showsHandSteps({ busy: false, result: "failed" })).toBe(true);
    expect(PUBLIC_STEPS.map((s) => s.join(""))).toEqual([
      "Open Settings, then Network & internet.",
      "Open this network's properties.",
      "Choose Private network.",
    ]);
  });
  it("names the phone that appeared after the QR was shown", () => {
    const devices = [
      { id: "a", name: "Old iPad" },
      { id: "b", name: "Pixel 8" },
    ];
    expect(connectedName(devices, new Set(["a", "b"]))).toBeNull();
    expect(connectedName(devices, new Set(["a"]))).toBe("Pixel 8");
    expect(connectedName(devices, new Set())).toBe("Pixel 8");
  });
  it("words and numbers", () => {
    expect(stepLabel(2, 3)).toBe("Step 2 of 3");
    expect(qrExpired(0, 5)).toBe(false);
    expect(qrExpired(10, 9)).toBe(false);
    expect(qrExpired(10, 10)).toBe(true);
    expect(shortAddress("http://192.168.1.4:8787/")).toBe("192.168.1.4:8787");
    expect(BLOCKED_STEPS).toHaveLength(3);
    expect(BLOCKED_STEPS.map((s) => s.join(""))).toEqual([
      "Open Allowed apps.",
      "Choose Change settings.",
      "Tick Private next to sharebhai, then OK.",
    ]);
  });
});

describe("the setup card fits the window", () => {
  it("keeps room for the shadow under the card", () => {
    expect(fitsWindow(600, 860)).toBe(true);
    expect(fitsWindow(790, 860)).toBe(true);
    expect(fitsWindow(791, 860)).toBe(false);
  });
  it("asks a short window to shrink the frames", () => {
    expect(fitsWindow(557, 600)).toBe(false);
  });
});

describe("the tour", () => {
  it("has four short cards with their own ids", async () => {
    const { TOUR_CARDS } = await import("./tourData");
    expect(TOUR_CARDS).toHaveLength(4);
    expect(new Set(TOUR_CARDS.map((c) => c.id)).size).toBe(4);
    TOUR_CARDS.forEach((c) => expect(c.line.length).toBeLessThanOrEqual(120));
  });
  it("builds a history the real strip can draw", async () => {
    const { tourFeed, tourHistory } = await import("./tourData");
    const f = tourFeed(1_000_000);
    const h = tourHistory([f.note, f.clip, f.photo]);
    expect(h.counts.total).toBe(3);
    expect(f.photo.file?.state).toBe("done");
  });
});

describe("phonesSummary", () => {
  const p = (name: string, connected?: boolean) => ({ name, connected });
  it("names the phones that are here and the ones that are away", () => {
    expect(phonesSummary([p("Pixel 8", true), p("iPhone", false)])).toBe("Pixel 8 here now, iPhone away");
    expect(phonesSummary([p("Pixel 8", true), p("iPhone", true)])).toBe("Pixel 8 and iPhone here now");
    expect(phonesSummary([p("Pixel 8", false), p("iPhone")])).toBe("Pixel 8 and iPhone away");
    expect(phonesSummary([p("Pixel 8", true)])).toBe("Pixel 8 here now");
    expect(phonesSummary([p("iPhone", false)])).toBe("iPhone away");
  });
  it("lists three phones with commas and an and", () => {
    expect(phonesSummary([p("Pixel 8", true), p("iPad", true), p("iPhone", true)])).toBe("Pixel 8, iPad and iPhone here now");
  });
  it("falls back to counts when there are too many names to read", () => {
    const many = [p("A", true), p("B", true), p("C", false), p("D", false)];
    expect(phonesSummary(many)).toBe("2 here now, 2 away");
  });
  it("says there are no phones yet", () => {
    expect(phonesSummary([])).toBe("No phones yet");
  });
});

describe("recentFrom", () => {
  const item = (id: number, fromDevice?: string, direction = "phone->pc") =>
    ({ id, text: `t${id}`, createdAt: id, direction, fromDevice }) as unknown as Parameters<typeof recentFrom>[0][number];
  it("keeps only what that phone sent, newest first, up to the limit", () => {
    const feed = [item(1, "Pixel 8"), item(5, "iPhone"), item(3, "Pixel 8"), item(4, undefined, "pc->phone"), item(2, "Pixel 8")];
    expect(recentFrom(feed, "Pixel 8", 2).map((i) => i.id)).toEqual([3, 2]);
  });
  it("is empty when the phone sent nothing", () => {
    expect(recentFrom([item(1, "iPhone")], "Pixel 8", 4)).toEqual([]);
  });
});

describe("reachState", () => {
  const base = { lanUrl: "http://192.168.1.5:8787", lanEnabled: true, lan: { open: true, bound: true, error: null, public: false, publicBlocked: false } };
  it("names the address when phones can reach the PC", () => {
    expect(reachState(base, [{ connected: true }])).toEqual({
      on: true,
      title: "Open on your Wi-Fi",
      body: "Phones on the same Wi-Fi reach this PC at 192.168.1.5.",
      address: "192.168.1.5",
      hint: null,
    });
  });
  it("explains Away when a phone is not here", () => {
    expect(reachState(base, [{ connected: false }]).hint).toBe(
      "A phone shows Away until sharebhai is open on it and it is on this Wi-Fi.",
    );
  });
  it("points to Settings when Wi-Fi sharing is off", () => {
    expect(reachState({ ...base, lanEnabled: false }, [])).toEqual({
      on: false,
      title: "Wi-Fi sharing is off",
      body: "Phones can't reach this PC until you turn it on in Settings.",
      address: null,
      hint: null,
    });
  });
  it("shows the error when the address could not open", () => {
    const r = reachState({ ...base, lan: { open: false, bound: false, error: "Port 8787 is in use.", public: false, publicBlocked: false } }, []);
    expect(r.on).toBe(false);
    expect(r.title).toBe("Phones can't reach this PC right now");
    expect(r.body).toBe("Port 8787 is in use.");
  });
});

describe("securedSummary", () => {
  it("says when there are no phones", () => {
    expect(securedSummary([])).toBe("No phones yet");
  });
  it("counts secured phones", () => {
    expect(securedSummary([{ secure: true }, { secure: false }])).toBe("1 of 2 phones secured");
    expect(securedSummary([{ secure: false }])).toBe("Not secured yet");
  });
  it("says when every phone is secured", () => {
    expect(securedSummary([{ secure: true }])).toBe("Secured");
    expect(securedSummary([{ secure: true }, { secure: true }])).toBe("Both phones secured");
    expect(securedSummary([{ secure: true }, { secure: true }, { secure: true }])).toBe("All 3 phones secured");
  });
});

describe("fingerprintGroups", () => {
  it("splits the short fingerprint into its four groups", () => {
    expect(fingerprintGroups("634D F9A2 21A3 36A5")).toEqual(["634D", "F9A2", "21A3", "36A5"]);
  });
});

describe("shortDir", () => {
  it("keeps the last two folders of a Windows path", () => {
    expect(shortDir("C:\\Users\\pat\\Downloads\\sharebhai")).toBe("Downloads\\sharebhai");
  });
  it("keeps a short path whole", () => {
    expect(shortDir("D:\\Inbox")).toBe("D:\\Inbox");
    expect(shortDir("D:\\")).toBe("D:\\");
  });
});

describe("pairedOn", () => {
  it("gives the short date the canvas shows", () => {
    expect(pairedOn(new Date(2026, 11, 8, 14, 0).getTime())).toBe("8 Dec 2026");
    expect(pairedOn(new Date(2027, 0, 10, 9, 5).getTime())).toBe("10 Jan 2027");
  });
});

describe("keptLine", () => {
  const at = new Date(2026, 11, 11, 10, 0).getTime();
  const item = (over: object) => ({ id: 1, text: "x", createdAt: at, ...over }) as unknown as Parameters<typeof keptLine>[0];
  it("tells an unpinned item when it goes, or that the newest 2,000 are kept", () => {
    expect(keptLine(item({}), 30, 2000)).toBe("Until 10 Jan, or the newest 2,000");
  });
  it("names the year when the date is a year away", () => {
    expect(keptLine(item({}), 365, 500)).toBe("Until 11 Dec 2027, or the newest 500");
  });
  it("says a pin stays", () => {
    expect(keptLine(item({ pinned: true }), 30, 2000)).toBe("Pinned, so it stays");
  });
  it("says a shelved file stays on the shelf", () => {
    expect(keptLine(item({ file: { name: "a.pdf", size: 1, mime: "application/pdf", state: "shelf", thumb: false } }), 30, 2000)).toBe(
      "On the shelf, so it stays",
    );
  });
});

describe("whenLine", () => {
  const now = new Date(2026, 11, 11, 15, 0).getTime();
  it("reads Today, Yesterday or a short date, then the 24 hour time", () => {
    expect(whenLine(new Date(2026, 11, 11, 14, 32).getTime(), now)).toBe("Today, 14:32");
    expect(whenLine(new Date(2026, 11, 10, 9, 5).getTime(), now)).toBe("Yesterday, 09:05");
    expect(whenLine(new Date(2026, 11, 8, 18, 0).getTime(), now)).toBe("8 Dec, 18:00");
  });
});

describe("panel kind filters", () => {
  const text = { id: 1, text: "hello", direction: "phone->pc" } as unknown as FeedItem;
  const link = { id: 2, text: "https://example.com/a", direction: "phone->pc" } as unknown as FeedItem;
  const photo = { id: 3, text: "a.jpg", file: { name: "a.jpg", size: 1, mime: "image/jpeg", state: "done", thumb: true } } as unknown as FeedItem;
  it("offers All, Text, Links, Photos and videos, Files in that order", () => {
    expect(KIND_FILTERS.map((k) => k.label)).toEqual(["All", "Text", "Links", "Photos and videos", "Files"]);
    expect(KIND_FILTERS.map((k) => k.id)).toEqual(["all", "text", "links", "media", "files"]);
  });
  it("keeps plain text, only links, and no files for the text and links kinds", () => {
    expect([text, link, photo].filter((i) => matchesKind(i, "text"))).toEqual([text]);
    expect([text, link, photo].filter((i) => matchesKind(i, "links"))).toEqual([link]);
  });
  it("asks the server for the text and links kinds", () => {
    expect(serverQuery({ kind: "all" }, "", "text")).toEqual({ q: "", filter: "text" });
    expect(serverQuery({ kind: "pinned" }, "x", "links")).toEqual({ q: "x", pinned: true, filter: "links" });
  });
});

describe("panel sections without a list", () => {
  it("show no cards for the phones, security and settings pages", () => {
    const feed = [item(1)];
    for (const kind of ["devices", "addphone", "security", "settings"] as const) {
      expect(localList(feed, { kind })).toEqual([]);
    }
  });
});

describe("presetOptions", () => {
  it("lists the presets as they are when the saved value is one of them", () => {
    expect(presetOptions(RETENTION_DAYS, 30).map((o) => o.value)).toEqual([7, 30, 90, 365]);
    expect(presetOptions(RETENTION_DAYS, 30).find((o) => o.value === 30)?.label).toBe("30 days");
  });
  it("adds a saved value that is not a preset, in order, so nothing is lost", () => {
    const opts = presetOptions(RETENTION_COUNTS, 1234);
    expect(opts.map((o) => o.value)).toEqual([500, 1234, 2000, 10000]);
    expect(opts[1].label).toBe("1,234 items");
  });
  it("labels the file limits and keeps the 1 TiB cap as No limit", () => {
    const opts = presetOptions(FILE_LIMITS, 4 * 1024 ** 3);
    expect(opts.map((o) => o.label)).toEqual(["100 MB", "1 GB", "4 GB", "No limit"]);
    expect(opts[3].value).toBe(1_099_511_627_776);
  });
  it("shows an odd file limit in plain bytes units", () => {
    const opts = presetOptions(FILE_LIMITS, 300 * 1024 ** 2);
    expect(opts.map((o) => o.label)).toEqual(["100 MB", "300 MB", "1 GB", "4 GB", "No limit"]);
  });
});

describe("clip states", () => {
  const phones = [
    { id: "a", name: "Pixel 8", connected: true },
    { id: "b", name: "iPhone", connected: false },
  ];
  const mine = item(7, { direction: "pc->phone", fromDevice: undefined });
  const clips = { "7": { a: "synced", b: "waiting", gone: "copied" } } as const;

  it("lists each paired phone with its state and presence and skips phones no longer paired", () => {
    expect(clipRows(mine, clips, phones)).toEqual([
      { id: "a", name: "Pixel 8", state: "synced", here: true },
      { id: "b", name: "iPhone", state: "waiting", here: false },
    ]);
  });
  it("has no rows for phone items, files, or clips the server does not track", () => {
    expect(clipRows(item(7), clips, phones)).toEqual([]);
    expect(clipRows(item(8, { direction: "pc->phone" }), clips, phones)).toEqual([]);
    expect(clipRows({ ...mine, file: { name: "a", size: 1, mime: "x", state: "done" } } as FeedItem, clips, phones)).toEqual([]);
  });
  it("words each state by whether the phone is here", () => {
    expect(clipWord("waiting", true)).toBe("Arriving");
    expect(clipWord("waiting", false)).toBe("Gets it when it opens");
    expect(clipWord("synced", false)).toBe("On the phone");
    expect(clipWord("copied", true)).toBe("Copied");
  });
  it("makes one honest line until every phone has copied it", () => {
    expect(clipLine(clipRows(mine, clips, phones))).toBe("On Pixel 8 · To iPhone on open");
    const mixed = [
      { id: "a", name: "Pixel 8", state: "copied" as const, here: true },
      { id: "b", name: "iPhone", state: "waiting" as const, here: true },
    ];
    expect(clipLine(mixed)).toBe("Copied on Pixel 8 · To iPhone now");
  });
  it("groups phones in the same state so the line stays short", () => {
    const rows = [
      { id: "a", name: "Pixel 8", state: "waiting" as const, here: false },
      { id: "b", name: "iPhone 15", state: "waiting" as const, here: false },
      { id: "c", name: "iPad", state: "synced" as const, here: true },
    ];
    expect(clipLine(rows)).toBe("On iPad · To Pixel 8, iPhone 15 on open");
  });
  it("says nothing when all are copied or there are no rows", () => {
    expect(clipLine([{ id: "a", name: "Pixel 8", state: "copied", here: true }])).toBe("");
    expect(clipLine([])).toBe("");
  });
});

describe("presence", () => {
  it("names a phone with its own state", () => {
    expect(presenceLabel({ name: "Pixel 8", connected: true })).toBe("Pixel 8, here now");
    expect(presenceLabel({ name: "iPhone 15" })).toBe("iPhone 15, away");
  });
});

describe("links", () => {
  it("splits a link into its host and the rest", () => {
    expect(linkParts("https://www.figma.com/design/abc123/Island?node-id=12-34")).toEqual({
      host: "figma.com",
      rest: "/design/abc123/Island?node-id=12-34",
    });
    expect(linkParts("http://example.com/")).toEqual({ host: "example.com", rest: "" });
    expect(linkParts("https://example.com:8080")).toEqual({ host: "example.com:8080", rest: "" });
  });
  it("leaves text that is not a link whole", () => {
    expect(linkParts("hello world")).toEqual({ host: "hello world", rest: "" });
  });
});

describe("urlBreaks", () => {
  it("splits an address after slashes, question marks and ampersands only", () => {
    expect(urlBreaks("/design/abc123/Island-glass-pass?node-id=12-34&x=1")).toEqual([
      "/",
      "design/",
      "abc123/",
      "Island-glass-pass?",
      "node-id=12-34&",
      "x=1",
    ]);
  });
  it("keeps a plain word whole", () => {
    expect(urlBreaks("abc")).toEqual(["abc"]);
    expect(urlBreaks("")).toEqual([]);
  });
});

describe("list summary", () => {
  it("counts items and files by section", () => {
    expect(listSummary({ kind: "all" }, 7, false)).toBe("7 items");
    expect(listSummary({ kind: "all" }, 1, false)).toBe("1 item");
    expect(listSummary({ kind: "received" }, 2, false)).toBe("2 files");
    expect(listSummary({ kind: "sent" }, 1, false)).toBe("1 file");
    expect(listSummary({ kind: "all" }, 40, true)).toBe("40+ items");
    expect(listSummary({ kind: "all" }, 0, false)).toBe("0 items");
    expect(listSummary({ kind: "received" }, 0, false)).toBe("0 files");
  });
});

describe("empty list", () => {
  it("keeps each section's words and names one action", () => {
    expect(emptyList({ kind: "all" }, "", 0)).toMatchObject({ action: "pair" });
    expect(emptyList({ kind: "all" }, "", 2)).toEqual({
      heading: "Nothing here yet",
      text: "Copy something on this PC, or share from a paired phone.",
      action: "phones",
    });
    expect(emptyList({ kind: "pinned" }, "", 2)).toEqual({
      heading: "Nothing pinned yet",
      text: "Use More on a card to pin it.",
      action: "all",
    });
    expect(emptyList({ kind: "received" }, "", 2).text).toBe("Use Send files on a paired phone.");
    expect(emptyList({ kind: "moving" }, "", 2).action).toBe("all");
    expect(emptyList({ kind: "board", name: "Trip" }, "", 2).text).toBe("Use More on a card to add it here.");
  });
  it("offers to clear a search that finds nothing", () => {
    expect(emptyList({ kind: "all" }, "zzz", 2)).toEqual({
      heading: "Nothing matches \"zzz\"",
      text: "Try fewer words.",
      action: "clear",
    });
  });
});

describe("nameEdit", () => {
  it("saves a changed name, trimmed", () => {
    expect(nameEdit("Android phone", "  Asha's phone ")).toEqual({ kind: "save", name: "Asha's phone" });
  });
  it("does nothing for an empty or unchanged name", () => {
    expect(nameEdit("Pixel 8", "   ")).toEqual({ kind: "empty" });
    expect(nameEdit("Pixel 8", "")).toEqual({ kind: "empty" });
    expect(nameEdit("Pixel 8", " Pixel 8 ")).toEqual({ kind: "same" });
  });
  it("cuts a name at the limit the PC enforces", () => {
    const r = nameEdit("a", "x".repeat(MAX_DEVICE_NAME + 20));
    expect(r.kind === "save" && r.name.length).toBe(MAX_DEVICE_NAME);
  });
});

describe("publicCheckLine", () => {
  it("says nothing before a check, and that it is checking while one runs", () => {
    expect(publicCheckLine({ busy: false, checked: false, failed: false })).toBe("");
    expect(publicCheckLine({ busy: true, checked: false, failed: false })).toBe("Checking your network.");
    expect(publicCheckLine({ busy: true, checked: true, failed: true })).toBe("Checking your network.");
  });
  it("says it is still Public, with the next action, after a check", () => {
    expect(publicCheckLine({ busy: false, checked: true, failed: false })).toBe(
      "Still set to Public. Choose Make this network Private.",
    );
  });
  it("says so when Windows could not be asked", () => {
    expect(publicCheckLine({ busy: false, checked: true, failed: true })).toContain("Could not read");
  });
});

describe("the file card menu", () => {
  const file = (state: string, mime: string, direction: FeedItem["direction"] = "phone->pc") =>
    item(1, { kind: "file", direction, file: { name: "a", size: 10, mime, state } as FeedItem["file"] });
  const live = (state: string): Record<number, never> => ({ 1: { id: 1, state } as never });

  it("offers every file action for a finished file, whatever its type or direction", () => {
    for (const mime of ["video/mp4", "image/jpeg", "application/pdf"]) {
      expect(fileMenuOf(file("done", mime), {}).fileActions).toBe(true);
      expect(fileMenuOf(file("done", mime, "pc->phone"), {}).fileActions).toBe(true);
    }
  });
  it("trusts the live state over a stale feed row, so a finished video is not shortchanged", () => {
    expect(fileMenuOf(file("receiving", "video/mp4"), live("done")).fileActions).toBe(true);
  });
  it("says why file actions are missing while a file moves", () => {
    const m = fileMenuOf(file("done", "video/mp4"), live("receiving"));
    expect(m.fileActions).toBe(false);
    expect(m.note).toMatch(/finished/);
  });
  it("keeps file actions for a file sent from the PC that the phone has not fetched yet", () => {
    expect(fileMenuOf(file("offered", "image/png", "pc->phone"), {}).fileActions).toBe(true);
  });
  it("says why a received file that never arrived has no file actions", () => {
    const m = fileMenuOf(file("failed", "video/mp4"), {});
    expect(m.fileActions).toBe(false);
    expect(m.note).toMatch(/did not arrive/);
  });
  it("has no file actions or note for text", () => {
    expect(fileMenuOf(item(2), {})).toEqual({ fileActions: false, note: null });
  });
});

describe("clearCopy", () => {
  it("asks the canvas question with the count and the files-stay line", () => {
    expect(clearCopy({ unpinned: 45 })).toEqual({
      question: "Delete 45 items from history?",
      detail: "Files stay where they are on this PC. This cannot be undone.",
      safeLabel: "Keep them",
      riskyLabel: "Delete 45",
    });
  });
  it("uses the singular for one item", () => {
    expect(clearCopy({ unpinned: 1 }).question).toBe("Delete 1 item from history?");
  });
});
