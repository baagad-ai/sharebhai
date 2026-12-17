export interface Box {
  left: number;
  top: number;
  width: number;
  height: number;
}

export interface Size {
  width: number;
  height: number;
}

const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(v, Math.max(lo, hi)));

export function placePopover(anchor: Box, size: Size, bounds: Box, gap: number): { left: number; top: number } {
  const right = bounds.left + bounds.width;
  const bottom = bounds.top + bounds.height;
  const flush = clamp(anchor.left + anchor.width - size.width, bounds.left, right - size.width);
  const below = anchor.top + anchor.height + gap;
  if (below + size.height <= bottom) return { left: flush, top: below };
  if (size.height <= bounds.height) {
    const top = clamp(anchor.top + anchor.height - size.height, bounds.top, bottom - size.height);
    const before = anchor.left - gap - size.width;
    if (before >= bounds.left) return { left: before, top };
    const after = anchor.left + anchor.width + gap;
    if (after + size.width <= right) return { left: after, top };
  }
  const above = anchor.top - gap - size.height;
  if (above >= bounds.top) return { left: flush, top: above };
  const roomAbove = anchor.top - bounds.top;
  const roomBelow = bottom - (anchor.top + anchor.height);
  return { left: flush, top: roomAbove > roomBelow ? above : below };
}
