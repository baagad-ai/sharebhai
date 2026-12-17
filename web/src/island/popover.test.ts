import { describe, expect, it } from "vitest";
import { placePopover, type Box } from "./popover";

const bounds = { left: 0, top: 0, width: 1000, height: 396 };
const size = { width: 248, height: 260 };
const meets = (a: Box, b: Box) =>
  Math.min(a.left + a.width, b.left + b.width) - Math.max(a.left, b.left) > 0 && Math.min(a.top + a.height, b.top + b.height) - Math.max(a.top, b.top) > 0;
const at = (anchor: Box, sz = size, b = bounds) => {
  const p = placePopover(anchor, sz, b, 4);
  return { ...p, width: sz.width, height: sz.height };
};

describe("placePopover", () => {
  it("opens below the anchor, right edges together", () => {
    const anchor = { left: 600, top: 100, width: 28, height: 28 };
    expect(at(anchor)).toMatchObject({ left: 628 - 248, top: 132 });
  });
  it("goes beside the anchor before it goes above", () => {
    const anchor = { left: 600, top: 300, width: 28, height: 28 };
    const p = at(anchor);
    expect(p.left + 248).toBeLessThanOrEqual(anchor.left);
    expect(p.top).toBeGreaterThanOrEqual(0);
    expect(p.top + 260).toBeLessThanOrEqual(396);
  });
  it("goes above only when there is no room beside either", () => {
    const narrow = { left: 0, top: 0, width: 260, height: 396 };
    const anchor = { left: 220, top: 300, width: 28, height: 28 };
    const p = at(anchor, size, narrow);
    expect(meets(p, anchor)).toBe(false);
    expect(p.top + 260).toBeLessThanOrEqual(anchor.top);
  });
  it("never covers the anchor, even when nothing fits", () => {
    const small = { left: 0, top: 0, width: 300, height: 200 };
    const tall = { width: 248, height: 260 };
    for (const anchor of [
      { left: 130, top: 90, width: 28, height: 28 },
      { left: 10, top: 10, width: 28, height: 28 },
      { left: 260, top: 170, width: 28, height: 28 },
    ]) {
      expect(meets(at(anchor, tall, small), anchor)).toBe(false);
    }
  });
  it("stays inside the bounds on every side when it can", () => {
    expect(at({ left: 0, top: 0, width: 28, height: 28 }).left).toBe(0);
    expect(at({ left: 990, top: 100, width: 28, height: 28 }).left + 248).toBeLessThanOrEqual(1000);
  });
});
