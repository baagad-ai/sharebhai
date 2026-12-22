import { describe, expect, it } from "vitest";
import cases from "../../../fixtures/island-logic/time.json";
import { runSharedCases } from "../island/sharedCases";
import { dayLabel, whenLine } from "../island/state";
import { ago, formatCountdown, remainingFraction } from "./time";

const EN = new Intl.DateTimeFormat("en", { weekday: "long", day: "numeric", month: "long" });
interface Wall {
  y: number;
  mo: number;
  d: number;
  h: number;
  mi: number;
}
const local = (w: Wall) => new Date(w.y, w.mo - 1, w.d, w.h, w.mi).getTime();

runSharedCases(cases, {
  ago,
  dayLabel: (at: Wall, now: Wall) => dayLabel(local(at), local(now), EN),
  whenLine: (at: Wall, now: Wall) => whenLine(local(at), local(now), EN),
});

describe("formatCountdown", () => {
  it("formats minutes and padded seconds", () => {
    expect(formatCountdown(125_000)).toBe("2:05");
    expect(formatCountdown(59_400)).toBe("0:59");
  });
  it("never goes negative", () => {
    expect(formatCountdown(-5000)).toBe("0:00");
  });
});

describe("remainingFraction", () => {
  it("clamps between 0 and 1", () => {
    expect(remainingFraction(30_000, 60_000)).toBe(0.5);
    expect(remainingFraction(90_000, 60_000)).toBe(1);
    expect(remainingFraction(-1, 60_000)).toBe(0);
    expect(remainingFraction(10, 0)).toBe(0);
  });
});
