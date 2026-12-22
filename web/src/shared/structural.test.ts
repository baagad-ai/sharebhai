import { describe, expect, it } from "vitest";
import { shareStructure } from "./structural";

describe("shareStructure", () => {
  it("returns the previous value when nothing changed, however deep", () => {
    const prev = { feed: [{ id: 1, file: { name: "a" } }, { id: 2 }], boards: [{ name: "Work", count: 2 }], on: true };
    const next = JSON.parse(JSON.stringify(prev));
    expect(shareStructure(prev, next)).toBe(prev);
  });

  it("keeps unchanged branches and replaces only the changed path", () => {
    const prev = { feed: [{ id: 1, text: "a" }, { id: 2, text: "b" }], boards: [{ name: "Work" }] };
    const next = { feed: [{ id: 1, text: "a" }, { id: 2, text: "changed" }], boards: [{ name: "Work" }] };
    const out = shareStructure(prev, next);
    expect(out).not.toBe(prev);
    expect(out.feed).not.toBe(prev.feed);
    expect(out.feed[0]).toBe(prev.feed[0]);
    expect(out.feed[1]).toEqual({ id: 2, text: "changed" });
    expect(out.boards).toBe(prev.boards);
  });

  it("notices added, removed and reordered entries", () => {
    expect(shareStructure([1, 2], [1, 2, 3])).toEqual([1, 2, 3]);
    expect(shareStructure([1, 2, 3], [1, 2])).toEqual([1, 2]);
    expect(shareStructure({ a: 1 }, { a: 1, b: undefined })).toEqual({ a: 1, b: undefined });
    expect(shareStructure({ a: 1, b: 2 }, { a: 1 })).toEqual({ a: 1 });
    const a = { id: 1 };
    const b = { id: 2 };
    expect(shareStructure([a, b], [{ id: 2 }, { id: 1 }])).toEqual([{ id: 2 }, { id: 1 }]);
  });

  it("handles null, primitives and a changed type", () => {
    expect(shareStructure(null, { a: 1 })).toEqual({ a: 1 });
    expect(shareStructure({ a: 1 }, null)).toBeNull();
    expect(shareStructure([1], { a: 1 })).toEqual({ a: 1 });
    expect(shareStructure("x", "y")).toBe("y");
  });
});
