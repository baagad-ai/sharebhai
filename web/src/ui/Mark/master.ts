export type Box = readonly [x: number, y: number, w: number, h: number, r: number];
export type Dot = readonly [cx: number, cy: number, r: number];

export interface Master {
  grid: number;
  tile: Box;
  highlight?: string;
  lift?: Box;
  face: Box;
  softFace?: boolean;
  eyes: readonly [Box, Box];
  lights?: readonly [Dot, Dot];
}

export const SMALL_MASTERS = {
  16: { grid: 16, tile: [0, 0, 16, 16, 4], face: [2, 4, 12, 8, 4], eyes: [[5, 6, 2, 4, 1], [9, 6, 2, 4, 1]] },
  20: { grid: 20, tile: [0, 0, 20, 20, 5], highlight: "M5 0.5H15", face: [2, 5, 16, 10, 5], eyes: [[7, 7, 2, 5, 1], [11, 7, 2, 5, 1]] },
  24: { grid: 24, tile: [0, 0, 24, 24, 6], highlight: "M6 0.5H18", face: [3, 6, 18, 11, 5.5], eyes: [[8, 9, 3, 5, 1.5], [13, 9, 3, 5, 1.5]] },
  30: {
    grid: 30,
    tile: [0, 0, 30, 30, 7.5],
    highlight: "M7.5 0.5H22.5",
    lift: [3.5, 9, 23, 13, 6.5],
    face: [3.5, 8, 23, 13, 6.5],
    eyes: [[10.5, 11, 3, 7, 1.5], [16.5, 11, 3, 7, 1.5]],
  },
  32: {
    grid: 32,
    tile: [0, 0, 32, 32, 8],
    highlight: "M8 0.5H24",
    lift: [4, 9.5, 24, 14, 7],
    face: [4, 8.5, 24, 14, 7],
    eyes: [[11, 12, 3, 7, 1.5], [18, 12, 3, 7, 1.5]],
  },
  36: {
    grid: 36,
    tile: [0, 0, 36, 36, 9],
    highlight: "M9 0.5H27",
    lift: [4.5, 11, 27, 16, 8],
    face: [4.5, 10, 27, 16, 8],
    softFace: true,
    eyes: [[12, 14, 4, 8, 2], [20, 14, 4, 8, 2]],
    lights: [[14.56, 16.4, 0.85], [22.56, 16.4, 0.85]],
  },
  40: {
    grid: 40,
    tile: [0, 0, 40, 40, 10],
    highlight: "M10 0.5H30",
    lift: [5, 12, 30, 18, 9],
    face: [5, 11, 30, 18, 9],
    softFace: true,
    eyes: [[13.5, 15.5, 4, 9, 2], [22.5, 15.5, 4, 9, 2]],
    lights: [[16.06, 17.9, 0.9], [25.06, 17.9, 0.9]],
  },
} as const satisfies Record<number, Master>;

export type SmallSize = keyof typeof SMALL_MASTERS;

export const MASTER_SIZE = 48;

const SMALL_SIZES = Object.keys(SMALL_MASTERS).map(Number) as SmallSize[];

export function markMaster(size: number): SmallSize | "master" {
  if (size >= MASTER_SIZE) return "master";
  const below = SMALL_SIZES.filter((s) => s <= size);
  return below.length ? below[below.length - 1] : 16;
}
