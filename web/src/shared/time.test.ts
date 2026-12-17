import { describe, expect, it } from "vitest";
import { formatCountdown, remainingFraction } from "./time";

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
