import { describe, expect, it } from "vitest";
import type { FeedItem } from "../shared/feed";
import { appendPage } from "./useServerItems";

const item = (id: number): FeedItem => ({ id, direction: "phone->pc", kind: "text", text: `t${id}`, createdAt: id });

describe("appendPage", () => {
  it("adds the older page after the current one", () => {
    const next = appendPage({ key: "k", items: [item(5), item(4)], next: 4 }, { items: [item(3), item(2)], next: 2 });
    expect(next.items.map((i) => i.id)).toEqual([5, 4, 3, 2]);
    expect(next.next).toBe(2);
  });
  it("never adds an item twice when the same page arrives again", () => {
    const first = appendPage({ key: "k", items: [item(5)], next: 5 }, { items: [item(4), item(3)], next: 3 });
    const again = appendPage(first, { items: [item(4), item(3)], next: 3 });
    expect(again.items.map((i) => i.id)).toEqual([5, 4, 3]);
  });
  it("ends the list when there is no older page", () => {
    expect(appendPage({ key: "k", items: [item(2)], next: 2 }, { items: [item(1)], next: null }).next).toBeNull();
  });
});
