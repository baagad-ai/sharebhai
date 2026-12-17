import { describe, expect, it } from "vitest";
import { pruneSelection, rangeStep, rangeTo, select, type Selection } from "./selection";

const order = [10, 11, 12, 13, 14, 15];
const none: Selection = { ids: [], anchor: null };

describe("select", () => {
  it("a plain click selects that one and anchors on it", () => {
    expect(select(none, order, 12, "replace")).toEqual({ ids: [12], anchor: 12 });
    expect(select({ ids: [10, 11], anchor: 10 }, order, 12, "replace")).toEqual({ ids: [12], anchor: 12 });
  });
  it("Ctrl click adds and removes one at a time", () => {
    const a = select(none, order, 11, "toggle");
    const b = select(a, order, 13, "toggle");
    expect(b).toEqual({ ids: [11, 13], anchor: 13 });
    expect(select(b, order, 11, "toggle").ids).toEqual([13]);
  });
  it("Shift click selects the range from the anchor, in list order", () => {
    const first = select(none, order, 11, "replace");
    expect(select(first, order, 14, "range")).toEqual({ ids: [11, 12, 13, 14], anchor: 11 });
  });
  it("Shift click works backwards and keeps the anchor", () => {
    const first = select(none, order, 14, "replace");
    const back = select(first, order, 11, "range");
    expect(back).toEqual({ ids: [11, 12, 13, 14], anchor: 14 });
    expect(select(back, order, 13, "range")).toEqual({ ids: [13, 14], anchor: 14 });
  });
  it("Shift click with no anchor selects just that card", () => {
    expect(select(none, order, 12, "range")).toEqual({ ids: [12], anchor: 12 });
  });
  it("Shift click with an anchor that left the list starts again", () => {
    expect(select({ ids: [99], anchor: 99 }, order, 12, "range")).toEqual({ ids: [12], anchor: 12 });
  });
});

describe("rangeStep (Shift+Arrow)", () => {
  it("starts a range at the focused card and extends it one card at a time", () => {
    const first = rangeStep(none, order, 11, 1);
    expect(first).toEqual({ selection: { ids: [11, 12], anchor: 11 }, target: 12 });
    const second = rangeStep(first!.selection, order, 12, 1);
    expect(second).toEqual({ selection: { ids: [11, 12, 13], anchor: 11 }, target: 13 });
  });
  it("shrinks the range when it goes back toward the anchor", () => {
    const grown = { ids: [11, 12, 13], anchor: 11 };
    expect(rangeStep(grown, order, 13, -1)).toEqual({ selection: { ids: [11, 12], anchor: 11 }, target: 12 });
  });
  it("goes backwards from the anchor and keeps list order", () => {
    const first = rangeStep({ ids: [13], anchor: 13 }, order, 13, -1);
    expect(first).toEqual({ selection: { ids: [12, 13], anchor: 13 }, target: 12 });
  });
  it("stops at the ends of the list", () => {
    expect(rangeStep({ ids: [15], anchor: 15 }, order, 15, 1)).toEqual({ selection: { ids: [15], anchor: 15 }, target: 15 });
    expect(rangeStep(none, order, 10, -1)).toEqual({ selection: { ids: [10], anchor: 10 }, target: 10 });
  });
  it("does nothing for a card that is not in the list", () => {
    expect(rangeStep(none, order, 99, 1)).toBeNull();
  });
});

describe("rangeTo (Shift+Space)", () => {
  it("selects from the anchor to the focused card", () => {
    expect(rangeTo({ ids: [11], anchor: 11 }, order, 14)).toEqual({ ids: [11, 12, 13, 14], anchor: 11 });
  });
  it("selects only the focused card when there is no anchor", () => {
    expect(rangeTo(none, order, 12)).toEqual({ ids: [12], anchor: 12 });
  });
});

describe("pruneSelection", () => {
  it("drops ids that are no longer listed and keeps the order", () => {
    expect(pruneSelection({ ids: [11, 12, 13], anchor: 11 }, [11, 13, 14])).toEqual({ ids: [11, 13], anchor: 11 });
  });
  it("drops the anchor when its card is gone", () => {
    expect(pruneSelection({ ids: [11, 12], anchor: 11 }, [12, 13])).toEqual({ ids: [12], anchor: null });
  });
  it("returns the same selection when everything is still listed", () => {
    const sel = { ids: [11, 12], anchor: 11 };
    expect(pruneSelection(sel, [10, 11, 12])).toBe(sel);
  });
});
