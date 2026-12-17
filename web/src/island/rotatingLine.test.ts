import { describe, expect, it } from "vitest";
import {
  FADE_MS,
  LAST_ITEM_WINDOW_MS,
  ROTATE_MS,
  TIP,
  TIP_GAP_MS,
  currentLine,
  nextLine,
  rotatingLine,
  rotationHeld,
  type LineInput,
} from "./rotatingLine";

const NOW = 1_800_000_000_000;
const base: LineInput = {
  now: NOW,
  settings: { lastItem: true, phonesHere: true, tips: true, today: false },
  last: { label: "Link from Pixel 8", at: NOW - 2 * 60_000 },
  devices: [
    { name: "Pixel 8", connected: true },
    { name: "iPhone", connected: false },
  ],
  lastTipAt: 0,
  todayCount: 6,
};
const kinds = (i: Partial<LineInput>) => rotatingLine({ ...base, ...i }).map((l) => l.kind);

describe("timings", () => {
  it("rotates every 8 s with a 160 ms fade", () => {
    expect(ROTATE_MS).toBe(8000);
    expect(FADE_MS).toBe(160);
    expect(LAST_ITEM_WINDOW_MS).toBe(600_000);
    expect(TIP_GAP_MS).toBe(3_600_000);
  });
});

describe("last item", () => {
  it("shows the item with its age while it is at most 10 minutes old", () => {
    const [first] = rotatingLine(base);
    expect(first).toEqual({ kind: "lastItem", text: "Link from Pixel 8", em: "· 2 min" });
  });
  it("says now for a fresh item", () => {
    expect(rotatingLine({ ...base, last: { label: "Photo from iPhone", at: NOW - 5000 } })[0].em).toBe("· now");
  });
  it("drops out after 10 minutes", () => {
    expect(kinds({ last: { label: "x", at: NOW - LAST_ITEM_WINDOW_MS } })).toContain("lastItem");
    expect(kinds({ last: { label: "x", at: NOW - LAST_ITEM_WINDOW_MS - 1 } })).not.toContain("lastItem");
  });
  it("is gone when there is no item or the setting is off", () => {
    expect(kinds({ last: null })).not.toContain("lastItem");
    expect(kinds({ settings: { ...base.settings, lastItem: false } })).not.toContain("lastItem");
  });
});

describe("phones here and the prompt", () => {
  it("names the phones that are here", () => {
    const two = [
      { name: "Pixel 8", connected: true },
      { name: "iPhone", connected: true },
    ];
    expect(rotatingLine({ ...base, devices: two }).find((l) => l.kind === "phonesHere")?.text).toBe("Pixel 8 and iPhone are here");
    expect(rotatingLine(base).find((l) => l.kind === "phonesHere")?.text).toBe("Pixel 8 is here");
  });
  it("counts when many are here", () => {
    const many = ["a", "b", "c", "d"].map((name) => ({ name, connected: true }));
    expect(rotatingLine({ ...base, devices: many }).find((l) => l.kind === "phonesHere")?.text).toBe("4 phones are here");
  });
  it("says who is away, never asks to scan, when every paired phone is away", () => {
    const away = (names: string[]) => rotatingLine({ ...base, devices: names.map((name) => ({ name, connected: false })) });
    expect(away(["iPhone"]).find((l) => l.kind === "away")?.text).toBe("iPhone is away");
    expect(away(["Pixel 8", "iPhone"]).find((l) => l.kind === "away")?.text).toBe("Pixel 8 and iPhone are away");
    expect(away(["a", "b", "c", "d"]).find((l) => l.kind === "away")?.text).toBe("4 phones are away");
    expect(away(["iPhone"]).some((l) => l.kind === "phonesHere" || /scan/i.test(l.text))).toBe(false);
  });
  it("follows the Phones here setting", () => {
    const off = { ...base.settings, phonesHere: false };
    expect(kinds({ settings: off })).toEqual(["lastItem", "tip"]);
    expect(kinds({ settings: off, devices: [] })).toEqual(["lastItem", "tip"]);
  });
});

describe("tip", () => {
  it("shows when none was shown in the last hour", () => {
    expect(rotatingLine(base).find((l) => l.kind === "tip")?.text).toBe(TIP);
    expect(kinds({ lastTipAt: NOW - TIP_GAP_MS })).toContain("tip");
  });
  it("is held back inside the hour", () => {
    expect(kinds({ lastTipAt: NOW - TIP_GAP_MS + 1 })).not.toContain("tip");
  });
  it("follows the Tips setting", () => {
    expect(kinds({ settings: { ...base.settings, tips: false } })).not.toContain("tip");
  });
});

describe("today", () => {
  it("is off by default", () => {
    expect(kinds({})).not.toContain("today");
  });
  it("shows the real count when switched on", () => {
    const on = { ...base.settings, today: true };
    expect(rotatingLine({ ...base, settings: on }).find((l) => l.kind === "today")?.text).toBe("6 things shared today");
    expect(rotatingLine({ ...base, settings: on, todayCount: 1 }).find((l) => l.kind === "today")?.text).toBe("1 thing shared today");
  });
  it("is hidden at 0", () => {
    expect(kinds({ settings: { ...base.settings, today: true }, todayCount: 0 })).not.toContain("today");
  });
});

describe("order and stepping", () => {
  it("lists Last item, Phones here, Tip, Today in that order", () => {
    expect(kinds({ settings: { ...base.settings, today: true } })).toEqual(["lastItem", "phonesHere", "tip", "today"]);
  });
  it("is empty when every line is off", () => {
    expect(kinds({ settings: { lastItem: false, phonesHere: false, tips: false, today: false } })).toEqual([]);
  });
  it("steps to the next line and wraps around", () => {
    const lines = rotatingLine({ ...base, settings: { ...base.settings, today: true } });
    expect(nextLine(lines, "lastItem")?.kind).toBe("phonesHere");
    expect(nextLine(lines, "today")?.kind).toBe("lastItem");
    expect(nextLine(lines, null)?.kind).toBe("lastItem");
    expect(nextLine([], "tip")).toBeNull();
  });
  it("skips on from a line that has just dropped out", () => {
    const lines = rotatingLine({ ...base, lastTipAt: NOW, settings: { ...base.settings, today: true } });
    expect(nextLine(lines, "tip")?.kind).toBe("today");
    expect(currentLine(lines, "tip")?.kind).toBe("today");
    expect(currentLine(lines, "phonesHere")?.kind).toBe("phonesHere");
  });
});

describe("holds", () => {
  const none = { hover: false, focus: false, transfer: false, error: false };
  it("rotates when nothing holds it", () => {
    expect(rotationHeld(none)).toBe(false);
  });
  it.each(["hover", "focus", "transfer", "error"] as const)("holds on %s", (key) => {
    expect(rotationHeld({ ...none, [key]: true })).toBe(true);
  });
});
