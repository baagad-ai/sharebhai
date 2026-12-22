import { describe, expect, it } from "vitest";
import arrivalCases from "../../../fixtures/island-logic/arrival.json";
import modesCases from "../../../fixtures/island-logic/modes.json";
import { runSharedCases } from "./sharedCases";
import type { FeedItem } from "../shared/feed";
import type { PendingRequest } from "../pc/types";
import {
  activeTransfers,
  clearConfirm,
  clearCopy,
  emptyList,
  linkParts,
  urlBreaks,
  listSummary,
  presenceLabel,
  fingerprintGroups,
  pairedOn,
  securedSummary,
  shortDir,
  reachState,
  recentFrom,
  keptLine,
  KIND_FILTERS,
  phonesSummary,
  fileIconKind,
  dayLabel,
  detectArrival,
  FILE_LIMITS,
  RETENTION_COUNTS,
  RETENTION_DAYS,
  presetOptions,
  deviceModel,
  nameEdit,
  MAX_DEVICE_NAME,
  groupByDay,
  isLink,
  localList,
  matchesKind,
  matchesQuery,
  reduce,
  retentionSentence,
  serverQuery,
  showsKindChips,
  skipNoticeLeft,
  toggleSelect,
  type Action,
  type IslandState,
  type Seen,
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

const toSeen = (seen: SeenJson | null): Seen | null =>
  seen && { lastItemId: seen.lastItemId, pairs: new Set(seen.pairs), doneFiles: new Set(seen.doneFiles), noticeId: seen.noticeId };
const fromSeen = (seen: Seen) => ({
  lastItemId: seen.lastItemId,
  pairs: [...seen.pairs].sort(),
  doneFiles: [...seen.doneFiles].sort((a, b) => a - b),
  noticeId: seen.noticeId,
});
interface SeenJson {
  lastItemId: number;
  pairs: string[];
  doneFiles: number[];
  noticeId: number;
}
interface Step {
  feed: FeedItem[];
  pending: PendingRequest[];
  notice?: { id: number; text: string };
}

runSharedCases(modesCases, { run: (state: IslandState, actions: Action[]) => actions.reduce(reduce, state) });
runSharedCases(arrivalCases, {
  detectArrival: (seen: SeenJson | null, feed: FeedItem[], pending: PendingRequest[], notice?: { id: number; text: string }) => {
    const r = detectArrival(toSeen(seen), feed, pending, notice);
    return { peek: r.peek, seen: fromSeen(r.seen) };
  },
  arrivalPeeks: (steps: Step[]) => {
    let seen: Seen | null = null;
    return steps.map((st) => {
      const r = detectArrival(seen, st.feed, st.pending, st.notice);
      seen = r.seen;
      return r.peek;
    });
  },
  activeTransfers,
  skipNoticeLeft,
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
});

describe("saved history helpers", () => {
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
  it("says what retention does", () => {
    expect(retentionSentence(30, 2000)).toBe("Unpinned items are kept for 30 days or the newest 2,000. Pins stay.");
    expect(retentionSentence(1, 10)).toContain("1 day ");
  });
});

describe("files in the island", () => {
  it("shows the kind chips only where the kind can be combined with the list", () => {
    for (const kind of ["all", "pinned", "moving"] as const) expect(showsKindChips({ kind })).toBe(true);
    expect(showsKindChips({ kind: "board", name: "Work" })).toBe(true);
    for (const kind of ["received", "sent", "devices", "security", "settings"] as const) expect(showsKindChips({ kind })).toBe(false);
  });
  it("picks a glass icon by type", () => {
    expect(fileIconKind("image/png")).toBe("photo");
    expect(fileIconKind("video/mp4")).toBe("video");
    expect(fileIconKind("application/pdf")).toBe("file");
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
  stepLabel,
} from "./setupRules";

describe("setup rules", () => {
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
