import { describe, expect, it } from "vitest";
import { mergeFeed, type FeedItem } from "./feed";

const item = (id: number, text = "t"): FeedItem => ({
  id,
  direction: "pc->phone",
  kind: "text",
  text,
  createdAt: id * 1000,
});

describe("mergeFeed", () => {
  it("adds new items in id order", () => {
    expect(mergeFeed([item(1), item(3)], [item(2)]).map((i) => i.id)).toEqual([1, 2, 3]);
  });
  it("ignores items it already has and keeps the same array", () => {
    const cur = [item(1)];
    expect(mergeFeed(cur, [item(1, "again")])).toBe(cur);
  });
  it("drops the oldest past the cap", () => {
    const merged = mergeFeed([item(1), item(2)], [item(3), item(4)], 3);
    expect(merged.map((i) => i.id)).toEqual([2, 3, 4]);
  });
  it("dedupes inside one batch", () => {
    expect(mergeFeed([], [item(5), item(5)])).toHaveLength(1);
  });
});
