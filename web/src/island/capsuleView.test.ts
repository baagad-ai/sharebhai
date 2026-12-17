import { describe, expect, it } from "vitest";
import type { FeedItem } from "../shared/feed";
import type { PairedDevice, SendOutcome } from "../pc/types";
import { DAY_MS } from "../ui/bhai";
import {
  capsuleView,
  failedSend,
  itemLabel,
  pairedReaction,
  sendReaction,
  type CapsuleInput,
} from "./capsuleView";

const NOW = 1_800_000_000_000;
const pixel: PairedDevice = { id: "d1", name: "Pixel 8", connectedAt: 1, secure: false, connected: true };
const iphone: PairedDevice = { id: "d2", name: "iPhone", connectedAt: 2, secure: false, connected: false };
const link: FeedItem = {
  id: 1,
  direction: "phone->pc",
  kind: "text",
  text: "https://instagram.com/p/C9xQ2",
  createdAt: NOW - 120_000,
  fromDevice: "Pixel 8",
};

const base: CapsuleInput = {
  loaded: true,
  live: true,
  sharingOn: true,
  devices: [pixel, iphone],
  showBhai: true,
  energy: "lively",
  reducedMotion: false,
  blink: false,
  moving: [],
  pendingNames: [],
  failed: null,
  reaction: null,
  glance: null,
  line: { kind: "lastItem", text: "Link from Pixel 8", em: "· 2 min" },
  last: link,
  now: NOW,
  publicBlocked: false,
};
const view = (o: Partial<CapsuleInput> = {}) => capsuleView({ ...base, ...o });
describe("a Public network", () => {
  it("shows in amber with the one-click fix, ahead of the rotating line and the no-phone state", () => {
    const want = { text: "Public Wi-Fi blocks phones", tone: "warn", right: "fix", rotates: false };
    expect(view({ publicBlocked: true })).toMatchObject(want);
    expect(view({ publicBlocked: true, devices: [] })).toMatchObject(want);
    expect(view({ publicBlocked: true, showBhai: false })).toMatchObject(want);
    const lead = view({ publicBlocked: true }).lead;
    expect(lead.kind === "bhai" ? lead.state : lead.name).toBe("worried");
  });
  it("still lets a failed send, a transfer or a reaction speak first", () => {
    expect(view({ publicBlocked: true, reaction: { state: "happy", text: "Sent" } }).text).toBe("Sent");
    expect(view({ publicBlocked: true, notice: "Skipped a private copy" }).text).toBe("Public Wi-Fi blocks phones");
  });
});

const bhai = (o: Partial<CapsuleInput> = {}) => {
  const lead = view(o).lead;
  return lead.kind === "bhai" ? lead.state : lead.name;
};

describe("capsule states", () => {
  it("rests on the rotating line, with no unlabelled presence dots", () => {
    const v = view();
    expect(v).toMatchObject({ text: "Link from Pixel 8", em: "· 2 min", right: "none", rotates: true, tone: "normal" });
    expect(bhai()).toBe("rest");
  });
  it("blinks only at rest", () => {
    expect(bhai({ blink: true })).toBe("blink");
    expect(bhai({ blink: true, pendingNames: ["Pixel 8"] })).toBe("surprised");
    expect(bhai({ blink: true, devices: [iphone] })).toBe("sleepy");
  });
  it("does not blink when Bhai is told to be Still", () => {
    expect(bhai({ blink: true, energy: "still" })).toBe("rest");
    expect(bhai({ blink: true, reducedMotion: true })).toBe("rest");
  });
  it("glances at something that arrived", () => {
    const v = view({ glance: { kind: "lastItem", text: "Photo from iPhone", em: "· now" } });
    expect(v).toMatchObject({ text: "Photo from iPhone", em: "· now", rotates: false });
    expect(bhai({ glance: { kind: "lastItem", text: "x" } })).toBe("glance");
  });
  it("is surprised when a phone asks to join", () => {
    expect(view({ pendingNames: ["Pixel 8"] })).toMatchObject({ text: "Pixel 8 wants to connect", right: "none" });
    expect(bhai({ pendingNames: ["Pixel 8"] })).toBe("surprised");
  });
  it("is busy with one file, with its name and percent", () => {
    const v = view({ moving: [{ id: 1, deviceId: "d1", direction: "phone->pc", name: "report.pdf", size: 100, done: 42, state: "receiving" }] });
    expect(v).toMatchObject({ text: "report.pdf", right: "pct", pct: 42, rotates: false, transfer: true });
    expect(bhai({ moving: [{ id: 1, deviceId: "d1", direction: "phone->pc", name: "r", size: 100, done: 42, state: "receiving" }] })).toBe("busy");
  });
  it("is busy with many files, with the average percent", () => {
    const t = (id: number, done: number) => ({ id, deviceId: "d1", direction: "phone->pc" as const, name: `f${id}`, size: 100, done, state: "receiving" as const });
    expect(view({ moving: [t(1, 36), t(2, 100), t(3, 68)] })).toMatchObject({ text: "3 files moving", pct: 68 });
  });
  it("is happy with the send result", () => {
    const v = view({ reaction: { state: "happy", text: "Sent to iPhone" } });
    expect(v).toMatchObject({ text: "Sent to iPhone", right: "none" });
    expect(bhai({ reaction: { state: "happy", text: "x" } })).toBe("happy");
  });
  it("winks at the first pairing", () => {
    expect(bhai({ reaction: { state: "wink", text: "Pixel 8 is connected" } })).toBe("wink");
  });
  it("turns a wink into a smile when Bhai is calm", () => {
    expect(bhai({ energy: "calm", reaction: { state: "wink", text: "x" } })).toBe("happy");
  });
  it("is worried with Retry when a send failed, and nothing outranks it", () => {
    const failed = { text: "Couldn't send report.pdf", itemId: 4 };
    const v = view({ failed, pendingNames: ["Pixel 8"], reaction: { state: "happy", text: "x" } });
    expect(v).toMatchObject({ text: "Couldn't send report.pdf", tone: "bad", right: "retry", error: true, rotates: false });
    expect(bhai({ failed })).toBe("worried");
  });
  it("shows the quiet notice at rest", () => {
    expect(view({ notice: "Skipped a private copy" })).toMatchObject({ text: "Skipped a private copy", tone: "dim", right: "none" });
    expect(bhai({ notice: "Skipped a private copy" })).toBe("rest");
  });
  it("is sleepy while connecting and reconnecting", () => {
    expect(view({ loaded: false })).toMatchObject({ text: "Connecting", tone: "dim" });
    expect(view({ live: false })).toMatchObject({ text: "Reconnecting", tone: "dim" });
    expect(bhai({ live: false })).toBe("sleepy");
  });
  it("offers Add your phone when none is paired", () => {
    expect(view({ devices: [] })).toMatchObject({ text: "No phone yet", right: "add", tone: "dim" });
    expect(bhai({ devices: [] })).toBe("sleepy");
  });
  it("sleeps when every phone is away and still shows the line", () => {
    expect(bhai({ devices: [iphone], line: { kind: "away", text: "iPhone is away" } })).toBe("sleepy");
    expect(view({ devices: [iphone], line: { kind: "away", text: "iPhone is away" } }).text).toBe("iPhone is away");
  });
  it("sleeps when sharing is off", () => {
    expect(bhai({ sharingOn: false })).toBe("sleepy");
  });
  it("falls back to the last item, then to a plain line, when no line is on", () => {
    expect(view({ line: null })).toMatchObject({ text: "Link from Pixel 8", em: "· 2 min", rotates: false });
    expect(view({ line: null, last: null })).toMatchObject({ text: "Nothing shared yet", tone: "dim" });
  });
  it("keeps the transfer and the error out of the rotation", () => {
    expect(view({ failed: { text: "x", itemId: 1 } }).rotates).toBe(false);
  });
});

describe("Bhai off", () => {
  const off = { showBhai: false };
  it("shows the kind icon and the last item, not Bhai", () => {
    const v = view(off);
    expect(v.lead).toEqual({ kind: "icon", name: "link" });
    expect(v).toMatchObject({ text: "instagram.com/p/C9xQ2", em: "· Pixel 8", right: "none", rotates: false });
  });
  it("uses a file icon for a file", () => {
    const photo: FeedItem = { ...link, text: "beach.jpg", file: { name: "beach.jpg", size: 1, mime: "image/jpeg", state: "done", thumb: true } };
    expect(view({ ...off, last: photo }).lead).toEqual({ kind: "icon", name: "image" });
    expect(view({ ...off, last: photo }).text).toBe("beach.jpg");
  });
  it("still says when something failed or is moving", () => {
    expect(view({ ...off, failed: { text: "Couldn't send report.pdf", itemId: 1 } })).toMatchObject({ lead: { kind: "icon", name: "alert" }, right: "retry" });
  });
  it("names an empty history", () => {
    expect(view({ ...off, last: null }).text).toBe("Nothing shared yet");
  });
});

describe("labels", () => {
  it("names an item by kind and phone", () => {
    expect(itemLabel(link)).toBe("Link from Pixel 8");
    expect(itemLabel({ ...link, text: "hello" })).toBe("Text from Pixel 8");
    expect(itemLabel({ ...link, file: { name: "a.jpg", size: 1, mime: "image/png", state: "done", thumb: false } })).toBe("Photo from Pixel 8");
    expect(itemLabel({ ...link, direction: "pc->phone", fromDevice: undefined, text: "hello" })).toBe("Text from this PC");
  });
});

describe("send results", () => {
  const sent: SendOutcome = { id: 2, kind: "sent", text: "Sent to iPhone", itemId: null };
  it("reacts once to each new sent result", () => {
    expect(sendReaction(sent, 1)).toEqual({ state: "happy", text: "Sent to iPhone" });
    expect(sendReaction(sent, 2)).toBeNull();
    expect(sendReaction({ id: 0, kind: "none", text: "", itemId: null }, 0)).toBeNull();
  });
  const failed: SendOutcome = { id: 3, kind: "failed", text: "Couldn't send report.pdf", itemId: 7 };
  const file = (state: string): FeedItem => ({
    id: 7,
    direction: "pc->phone",
    kind: "file",
    text: "report.pdf",
    createdAt: NOW,
    file: { name: "report.pdf", size: 5, mime: "application/pdf", state, thumb: false },
  });
  it("stays failed while the item is failed", () => {
    expect(failedSend(failed, [file("failed")])).toEqual({ text: "Couldn't send report.pdf", itemId: 7 });
  });
  it("clears once the item is offered again or gone", () => {
    expect(failedSend(failed, [file("offered")])).toBeNull();
    expect(failedSend(failed, [])).toBeNull();
    expect(failedSend(sent, [file("failed")])).toBeNull();
  });
});

describe("pairing reaction", () => {
  it("does nothing when no phone is new", () => {
    expect(pairedReaction(new Set(["d1", "d2"]), [pixel, iphone], 0, null, NOW)).toBeNull();
  });
  it("winks for a new phone when it has not winked today", () => {
    expect(pairedReaction(new Set(["d2"]), [pixel, iphone], 0, null, NOW)).toEqual({ state: "wink", text: "Pixel 8 is connected" });
    expect(pairedReaction(new Set(["d2"]), [pixel, iphone], NOW - DAY_MS, null, NOW)?.state).toBe("wink");
  });
  it("smiles instead inside a day, and never winks twice in a row", () => {
    expect(pairedReaction(new Set(["d2"]), [pixel, iphone], NOW - DAY_MS + 1, null, NOW)?.state).toBe("happy");
    expect(pairedReaction(new Set(["d2"]), [pixel, iphone], 0, "wink", NOW)?.state).toBe("happy");
  });
});
