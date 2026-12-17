import { describe, expect, it } from "vitest";
import type { FeedItem } from "../../shared/feed";
import { lookFacts, lookStage, needsExistsCheck, previewOf } from "./lookLogic";

const NOW = new Date(2026, 11, 11, 18, 0).getTime();
const item = (over: Partial<FeedItem> = {}, mime = "image/jpeg"): FeedItem => ({
  id: 7,
  direction: "phone->pc",
  kind: "file",
  text: "beach.jpg",
  createdAt: new Date(2026, 11, 11, 14, 32).getTime(),
  fromDevice: "iPhone",
  file: { name: "beach.jpg", size: 4_200_000, mime, state: "done", thumb: true },
  ...over,
});

describe("previewOf", () => {
  it("picks what can be shown inline", () => {
    expect(previewOf("image/png")).toBe("image");
    expect(previewOf("video/mp4")).toBe("video");
    expect(previewOf("application/pdf")).toBe("pdf");
    expect(previewOf("application/zip")).toBe("plain");
    expect(previewOf("")).toBe("plain");
  });
});

describe("lookFacts", () => {
  it("lists From, Size, When and Saved in, with the folder in mono", () => {
    const facts = lookFacts(item(), { now: NOW, receiveDir: "C:\\Users\\Sam\\Downloads\\sharebhai" });
    expect(facts.map((f) => f.label)).toEqual(["From", "Size", "When", "Saved in"]);
    expect(facts[0].value).toBe("iPhone");
    expect(facts[1].value).toBe("4.2 MB");
    expect(facts[2].value).toMatch(/^Today, \d{1,2}[:.]32/);
    expect(facts[3]).toEqual({ label: "Saved in", value: "Downloads\\sharebhai", mono: true });
    expect(facts.filter((f) => f.mono)).toHaveLength(1);
  });
  it("leaves out Saved in when the file was not received here", () => {
    const sent = item({ direction: "pc->phone" });
    expect(lookFacts(sent, { now: NOW, receiveDir: "C:\\a\\b\\c" }).map((f) => f.label)).toEqual(["From", "Size", "When"]);
    expect(lookFacts(item(), { now: NOW }).map((f) => f.label)).toEqual(["From", "Size", "When"]);
  });
  it("says Yesterday for an older day", () => {
    const old = item({ createdAt: new Date(2026, 11, 10, 9, 5).getTime() });
    expect(lookFacts(old, { now: NOW })[2].value).toMatch(/^Yesterday, /);
  });
});

describe("what the stage shows", () => {
  it("shows the preview until something says otherwise", () => {
    expect(lookStage({ preview: "image", exists: null, loadFailed: false })).toBe("preview");
    expect(lookStage({ preview: "image", exists: true, loadFailed: false })).toBe("preview");
    expect(lookStage({ preview: "plain", exists: true, loadFailed: false })).toBe("plain");
  });
  it("is missing only when the server says the file is gone", () => {
    expect(lookStage({ preview: "plain", exists: false, loadFailed: false })).toBe("missing");
    expect(lookStage({ preview: "pdf", exists: false, loadFailed: false })).toBe("missing");
    expect(lookStage({ preview: "image", exists: false, loadFailed: true })).toBe("missing");
  });
  it("says it cannot preview a file that failed to load but is still there", () => {
    expect(lookStage({ preview: "image", exists: true, loadFailed: true })).toBe("cannot");
    expect(lookStage({ preview: "video", exists: null, loadFailed: true })).toBe("cannot");
  });
  it("asks the server for every file type that has finished or been offered", () => {
    const of = (state: string, mime: string) => item({ file: { name: "x", size: 1, mime, state, thumb: false } });
    for (const mime of ["image/png", "video/mp4", "application/pdf", "application/zip", ""]) {
      expect(needsExistsCheck(of("done", mime))).toBe(true);
    }
    expect(needsExistsCheck(of("shelf", "application/zip"))).toBe(true);
    expect(needsExistsCheck(of("offered", "application/zip"))).toBe(true);
    expect(needsExistsCheck(of("receiving", "application/zip"))).toBe(false);
    expect(needsExistsCheck(of("sending", "application/zip"))).toBe(false);
    expect(needsExistsCheck(item({ file: undefined }))).toBe(false);
  });
});
