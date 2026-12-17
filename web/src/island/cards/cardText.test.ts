import { describe, expect, it } from "vitest";
import type { PairedDevice } from "../../pc/types";
import type { FeedItem } from "../../shared/feed";
import type { Transfer } from "../../shared/size";
import { cardMeta, failedLine, isFailed, kindIcon, kindLabel, nameInRow, pickLabel, senderOf, transitionLine } from "./cardText";

const NOW = 1_800_000_000_000;
const devices: PairedDevice[] = [
  { id: "d1", name: "Pixel 8", connectedAt: 1, secure: false, connected: true },
  { id: "d2", name: "iPhone", connectedAt: 1, secure: false, connected: false },
];
const text = (t: string, over: Partial<FeedItem> = {}): FeedItem => ({
  id: 1,
  direction: "phone->pc",
  kind: "text",
  text: t,
  createdAt: NOW - 4 * 60_000,
  fromDevice: "Pixel 8",
  ...over,
});
const file = (name: string, mime: string, state: string, over: Partial<FeedItem> = {}, thumb = false): FeedItem => ({
  id: 2,
  direction: "phone->pc",
  kind: "file",
  text: name,
  createdAt: NOW,
  fromDevice: "iPhone",
  deviceId: "d2",
  file: { name, size: 4_200_000, mime, state, thumb },
  ...over,
});
const ctx = (live: Record<number, Transfer> = {}) => ({ now: NOW, live, devices });

describe("kindLabel", () => {
  it("names the four kinds the canvas shows", () => {
    expect(kindLabel(text("Meet at the east gate"))).toBe("Text");
    expect(kindLabel(text("https://instagram.com/p/C9xQ2"))).toBe("Link");
    expect(kindLabel(file("beach.jpg", "image/jpeg", "done"))).toBe("Photo");
    expect(kindLabel(file("report.pdf", "application/pdf", "done"))).toBe("File");
    expect(kindLabel(file("clip.mp4", "video/mp4", "done"))).toBe("Video");
  });
  it("picks an icon per kind", () => {
    expect(kindIcon(text("hello"))).toBe("text");
    expect(kindIcon(text("https://a.com/x"))).toBe("link");
    expect(kindIcon(file("a.jpg", "image/jpeg", "done"))).toBe("image");
    expect(kindIcon(file("a.pdf", "application/pdf", "done"))).toBe("file");
    expect(kindIcon(file("a.mp4", "video/mp4", "done"))).toBe("video");
  });
});

describe("file name row", () => {
  it("puts the name of a document or a shelf file in its own row, and out of the meta line", () => {
    const doc = file("report.pdf", "application/pdf", "done");
    expect(nameInRow(doc)).toBe(true);
    expect(cardMeta(doc, ctx())).toBe("4.2 MB · iPhone");
    const sent = file("report-march.pdf", "application/pdf", "done", { direction: "pc->phone", fromDevice: "Pixel 8", deviceId: "d1" });
    sent.file!.size = 5_000_000;
    expect(cardMeta(sent, ctx())).toBe("To Pixel 8 · 5.0 MB");
  });
  it("keeps the name in the meta line of a photo, as the board does", () => {
    const photo = file("beach.jpg", "image/jpeg", "done", {}, true);
    expect(nameInRow(photo)).toBe(false);
    expect(cardMeta(photo, ctx())).toBe("beach.jpg · 4.2 MB · iPhone");
  });
  it("shows the name of a shelved photo in its own row too", () => {
    const shelved = file("beach.jpg", "image/jpeg", "shelf", { direction: "pc->phone", fromDevice: undefined, deviceId: undefined }, true);
    expect(nameInRow(shelved)).toBe(true);
    expect(cardMeta(shelved, ctx())).toBe("Kept on the shelf · choose a phone");
  });
  it("never has a name row for text or a link", () => {
    expect(nameInRow(text("hi"))).toBe(false);
  });
});

describe("pickLabel", () => {
  it("names the item and never changes with the selection", () => {
    expect(pickLabel(file("beach.jpg", "image/jpeg", "done"))).toBe("Select beach.jpg");
    expect(pickLabel(text("Meet at the east gate at 6."))).toBe("Select Meet at the east gate at 6.");
    expect(pickLabel(text("x".repeat(100)))).toBe(`Select ${"x".repeat(40)}`);
  });
});

describe("cardMeta", () => {
  it("reads From and the age on text", () => {
    expect(cardMeta(text("Meet at the east gate"), ctx())).toBe("From Pixel 8 · 4 min");
  });
  it("says it came from this PC for text sent from here", () => {
    expect(cardMeta(text("hi", { direction: "pc->phone" }), ctx())).toBe("From this PC · 4 min");
  });
  it("reads name, size and device on a received photo", () => {
    expect(cardMeta(file("beach.jpg", "image/jpeg", "done", {}, true), ctx())).toBe("beach.jpg · 4.2 MB · iPhone");
  });
  it("reads progress to the phone while moving", () => {
    const item = file("report.pdf", "application/pdf", "sending", { direction: "pc->phone", fromDevice: "Pixel 8", deviceId: "d1" });
    item.file!.size = 5_000_000;
    const live: Record<number, Transfer> = {
      2: { id: 2, deviceId: "d1", direction: "pc->phone", name: "report.pdf", size: 5_000_000, done: 2_100_000, state: "sending" },
    };
    expect(cardMeta(item, ctx(live))).toBe("To Pixel 8 · 2.1 of 5.0 MB");
  });
  it("reads progress from the phone while receiving", () => {
    const item = file("a.zip", "application/zip", "receiving");
    item.file!.size = 5_000_000;
    const live: Record<number, Transfer> = {
      2: { id: 2, deviceId: "d2", direction: "phone->pc", name: "a.zip", size: 5_000_000, done: 1_000_000, state: "receiving" },
    };
    expect(cardMeta(item, ctx(live))).toBe("From iPhone · 1.0 of 5.0 MB");
  });
  it("keeps the shelf and the board in the line", () => {
    const shelved = file("a.xlsx", "application/vnd.ms-excel", "shelf", { direction: "pc->phone", fromDevice: undefined, deviceId: undefined });
    expect(cardMeta(shelved, ctx())).toBe("Kept on the shelf · choose a phone");
    expect(cardMeta(text("hi", { board: "Trip" }), ctx())).toBe("From Pixel 8 · 4 min · Trip");
  });
  it("says who a failed send was for", () => {
    const failed = file("report.pdf", "application/pdf", "failed", { direction: "pc->phone", fromDevice: "iPhone" });
    expect(cardMeta(failed, ctx())).toBe("4.2 MB · To iPhone");
  });
});

describe("failed sends", () => {
  it("is failed from the item state or the live transfer", () => {
    const item = file("report.pdf", "application/pdf", "failed", { direction: "pc->phone" });
    expect(isFailed(item, {})).toBe(true);
    expect(isFailed(file("a.pdf", "application/pdf", "done"), {})).toBe(false);
  });
  it("speaks the Worried line with the file name for a send", () => {
    const out = file("report.pdf", "application/pdf", "failed", { direction: "pc->phone" });
    expect(failedLine(out)).toBe("Couldn't send report.pdf");
  });
  it("says how to recover from a failed receive", () => {
    expect(failedLine(file("report.pdf", "application/pdf", "failed"))).toBe("Couldn't receive report.pdf. Ask the phone to send it again.");
  });
  it("names the phone a failed receive came from", () => {
    expect(cardMeta(file("report.pdf", "application/pdf", "failed"), ctx())).toBe("4.2 MB · From iPhone");
  });
});

describe("senderOf", () => {
  it("names the phone, or this PC", () => {
    expect(senderOf(text("x"))).toBe("Pixel 8");
    expect(senderOf(text("x", { fromDevice: undefined }))).toBe("A phone");
    expect(senderOf(text("x", { direction: "pc->phone" }))).toBe("This PC");
  });
});

describe("transitionLine", () => {
  const item = (state: string, dir: FeedItem["direction"] = "phone->pc") => file("beach.jpg", "image/jpeg", state, { direction: dir });
  it("says nothing when the state has not changed, so a percent never speaks", () => {
    expect(transitionLine("receiving", "receiving", item("receiving"))).toBe("");
    expect(transitionLine(undefined, "done", item("done"))).toBe("");
  });
  it("announces the start, then the end", () => {
    expect(transitionLine("done", "receiving", item("receiving"))).toBe("Receiving beach.jpg");
    expect(transitionLine("offered", "sending", item("sending", "pc->phone"))).toBe("Sending beach.jpg");
    expect(transitionLine("receiving", "done", item("done"))).toBe("Received beach.jpg");
    expect(transitionLine("sending", "done", item("done", "pc->phone"))).toBe("Sent beach.jpg");
  });
  it("announces a failure with the same words as the card", () => {
    expect(transitionLine("sending", "failed", item("failed", "pc->phone"))).toBe("Couldn't send beach.jpg");
    expect(transitionLine("receiving", "failed", item("failed"))).toBe("Couldn't receive beach.jpg. Ask the phone to send it again.");
  });
});
