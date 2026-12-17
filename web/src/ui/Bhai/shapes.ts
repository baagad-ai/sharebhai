export type FaceShape =
  | { t: "eye"; x: number; y: number; w: number; h: number; r: number; rot?: string }
  | { t: "disc"; cx: number; cy: number; r: number }
  | { t: "light"; cx: number; cy: number; r: number }
  | { t: "stroke"; d: string };

export const FACE_SHAPES = {
  rest: [{ t: "eye", x: 10.5, y: 5.5, w: 5, h: 10, r: 2.5 }, { t: "eye", x: 20.5, y: 5.5, w: 5, h: 10, r: 2.5 }, { t: "light", cx: 13.6, cy: 8.2, r: 1 }, { t: "light", cx: 23.6, cy: 8.2, r: 1 }],
  blink: [{ t: "eye", x: 10.5, y: 10, w: 5, h: 2, r: 1 }, { t: "eye", x: 20.5, y: 10, w: 5, h: 2, r: 1 }],
  glance: [{ t: "eye", x: 13.5, y: 4, w: 5, h: 10, r: 2.5 }, { t: "eye", x: 23.5, y: 4, w: 5, h: 10, r: 2.5 }, { t: "light", cx: 16.6, cy: 6.7, r: 1 }, { t: "light", cx: 26.6, cy: 6.7, r: 1 }],
  happy: [{ t: "stroke", d: "M10.6 12.4q2.4-3.6 4.8 0M20.6 12.4q2.4-3.6 4.8 0" }],
  wink: [{ t: "eye", x: 10.5, y: 5.5, w: 5, h: 10, r: 2.5 }, { t: "light", cx: 13.6, cy: 8.2, r: 1 }, { t: "stroke", d: "M20.6 12.4q2.4-3.6 4.8 0" }],
  surprised: [{ t: "disc", cx: 13, cy: 10.5, r: 3.4 }, { t: "disc", cx: 23, cy: 10.5, r: 3.4 }, { t: "light", cx: 14.2, cy: 9.3, r: 1 }, { t: "light", cx: 24.2, cy: 9.3, r: 1 }],
  busy: [{ t: "eye", x: 7.5, y: 5.5, w: 5, h: 10, r: 2.5 }, { t: "eye", x: 17.5, y: 5.5, w: 5, h: 10, r: 2.5 }, { t: "light", cx: 9.4, cy: 8.2, r: 1 }, { t: "light", cx: 19.4, cy: 8.2, r: 1 }],
  worried: [{ t: "eye", x: 10.5, y: 7.5, w: 5, h: 8, r: 2.5, rot: "-14 13 11.5" }, { t: "eye", x: 20.5, y: 7.5, w: 5, h: 8, r: 2.5, rot: "14 23 11.5" }],
  sleepy: [{ t: "eye", x: 10.5, y: 11, w: 5, h: 3, r: 1.5 }, { t: "eye", x: 20.5, y: 11, w: 5, h: 3, r: 1.5 }],
  listening: [{ t: "eye", x: 10.5, y: 3.5, w: 5, h: 8, r: 2.5 }, { t: "eye", x: 20.5, y: 3.5, w: 5, h: 8, r: 2.5 }, { t: "light", cx: 13.6, cy: 5.8, r: 1 }, { t: "light", cx: 23.6, cy: 5.8, r: 1 }],
} as const satisfies Record<string, readonly FaceShape[]>;
