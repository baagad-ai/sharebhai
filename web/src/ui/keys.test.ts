import { describe, expect, it } from "vitest";
import { rovingNext, trapTab } from "./keys";
import { stepsCaption } from "./Steps/caption";
import { groupFingerprint } from "./Fingerprint/group";

describe("rovingNext", () => {
  it("moves forward and back on a horizontal axis", () => {
    expect(rovingNext("ArrowRight", 0, 3, "horizontal")).toBe(1);
    expect(rovingNext("ArrowLeft", 1, 3, "horizontal")).toBe(0);
  });
  it("ignores the other axis", () => {
    expect(rovingNext("ArrowDown", 0, 3, "horizontal")).toBeNull();
    expect(rovingNext("ArrowRight", 0, 3, "vertical")).toBeNull();
  });
  it("uses all four arrows on both axes", () => {
    expect(rovingNext("ArrowDown", 0, 3, "both")).toBe(1);
    expect(rovingNext("ArrowRight", 0, 3, "both")).toBe(1);
    expect(rovingNext("ArrowUp", 2, 3, "both")).toBe(1);
    expect(rovingNext("ArrowLeft", 2, 3, "both")).toBe(1);
  });
  it("wraps at both ends", () => {
    expect(rovingNext("ArrowRight", 2, 3, "horizontal")).toBe(0);
    expect(rovingNext("ArrowLeft", 0, 3, "horizontal")).toBe(2);
  });
  it("jumps with Home and End", () => {
    expect(rovingNext("Home", 2, 4, "horizontal")).toBe(0);
    expect(rovingNext("End", 0, 4, "vertical")).toBe(3);
  });
  it("returns null for other keys and for an empty list", () => {
    expect(rovingNext("a", 0, 3, "both")).toBeNull();
    expect(rovingNext("ArrowRight", 0, 0, "both")).toBeNull();
  });
});

describe("trapTab", () => {
  it("wraps forward from the last element to the first", () => {
    expect(trapTab(false, 2, 3)).toBe(0);
  });
  it("wraps backward from the first element to the last", () => {
    expect(trapTab(true, 0, 3)).toBe(2);
  });
  it("lets Tab move naturally in the middle", () => {
    expect(trapTab(false, 0, 3)).toBeNull();
    expect(trapTab(true, 2, 3)).toBeNull();
  });
  it("pulls focus in when it is outside the trap", () => {
    expect(trapTab(false, -1, 3)).toBe(0);
    expect(trapTab(true, -1, 3)).toBe(2);
  });
  it("returns null when nothing can take focus", () => {
    expect(trapTab(false, -1, 0)).toBeNull();
  });
});

describe("stepsCaption", () => {
  it("writes the setup form", () => {
    expect(stepsCaption("setup", 2, 3)).toBe("STEP 2 OF 3");
  });
  it("writes the tour form", () => {
    expect(stepsCaption("tour", 4, 10)).toBe("4 OF 10");
  });
});

describe("groupFingerprint", () => {
  it("makes four groups of four", () => {
    expect(groupFingerprint("7f3a91c20b5e44d8")).toEqual(["7F3A", "91C2", "0B5E", "44D8"]);
  });
  it("ignores spaces and colons", () => {
    expect(groupFingerprint("7F3A 91C2:0B5E-44D8")).toEqual(["7F3A", "91C2", "0B5E", "44D8"]);
  });
  it("keeps a short tail as its own group", () => {
    expect(groupFingerprint("7F3A91")).toEqual(["7F3A", "91"]);
  });
});
