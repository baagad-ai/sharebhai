import { describe, expect, it } from "vitest";
import { clipReports } from "./clips";
import type { FeedItem } from "../shared/feed";

const item = (id: number, over: Partial<FeedItem> = {}): FeedItem => ({
  id,
  direction: "pc->phone",
  kind: "text",
  text: `t${id}`,
  createdAt: id,
  ...over,
});

describe("clipReports", () => {
  it("reports each PC text or link as synced", () => {
    expect(clipReports([item(1), item(2, { kind: "link" })], "synced")).toEqual([
      { type: "clip", id: 1, state: "synced" },
      { type: "clip", id: 2, state: "synced" },
    ]);
  });

  it("skips phone text and files", () => {
    const file = item(3, { kind: "file", file: { name: "a.pdf", size: 1, mime: "application/pdf", state: "offered" } as FeedItem["file"] });
    expect(clipReports([item(1, { direction: "phone->pc" }), file], "synced")).toEqual([]);
  });

  it("reports a copy", () => {
    expect(clipReports([item(4)], "copied")).toEqual([{ type: "clip", id: 4, state: "copied" }]);
  });
});
