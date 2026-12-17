import { describe, expect, it } from "vitest";
import { fmtBytes, limitLabel, percent, uploadProblem } from "./size";

describe("sizes and progress", () => {
  it("writes short sizes", () => {
    expect(fmtBytes(0)).toBe("0 B");
    expect(fmtBytes(999)).toBe("999 B");
    expect(fmtBytes(1500)).toBe("1.5 KB");
    expect(fmtBytes(4_200_000)).toBe("4.2 MB");
    expect(fmtBytes(5_000_000)).toBe("5.0 MB");
    expect(fmtBytes(3_100_000)).toBe("3.1 MB");
    expect(fmtBytes(9_960_000)).toBe("10 MB");
    expect(fmtBytes(48_000_000)).toBe("48 MB");
    expect(fmtBytes(12_400_000)).toBe("12 MB");
    expect(fmtBytes(250_000_000)).toBe("250 MB");
    expect(fmtBytes(4_000_000_000)).toBe("4.0 GB");
    expect(fmtBytes(-1)).toBe("");
  });
  it("rounds progress down and keeps it in range", () => {
    expect(percent(0, 100)).toBe(0);
    expect(percent(99, 100)).toBe(99);
    expect(percent(999, 1000)).toBe(99);
    expect(percent(200, 100)).toBe(100);
    expect(percent(5, 0)).toBe(0);
  });
  it("refuses files the PC would refuse", () => {
    expect(uploadProblem(0, 100)).toContain("empty");
    expect(uploadProblem(101, 100)).toContain("over 100 B");
    expect(uploadProblem(100, 100)).toBe("");
    expect(uploadProblem(5, 0)).toBe("");
  });
});

describe("limit label", () => {
  it("writes a limit set in binary units the way the PC settings write it", () => {
    expect(limitLabel(4 * 1024 ** 3)).toBe("4 GB");
    expect(limitLabel(300 * 1024 ** 2)).toBe("300 MB");
    expect(limitLabel(1024 ** 4)).toBe("1 TB");
  });
  it("keeps decimal units for any other number", () => {
    expect(limitLabel(100)).toBe("100 B");
    expect(limitLabel(1_000_000_000)).toBe("1 GB");
  });
  it("names the limit in the too-large message with the canvas wording", () => {
    expect(uploadProblem(4 * 1024 ** 3 + 1, 4 * 1024 ** 3)).toBe("That file is over 4 GB, the limit set on the PC.");
  });
});

