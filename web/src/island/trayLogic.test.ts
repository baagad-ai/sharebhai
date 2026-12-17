import { describe, expect, it } from "vitest";
import { dropTargets, pickTargets } from "./state";
import { draggedLabel, firstHot, pickErrors, targetLook } from "./trayLogic";

const devices = [
  { id: "d1", name: "Pixel 8", connected: true },
  { id: "d2", name: "iPhone", connected: false },
];

describe("target looks", () => {
  it("gives each kind of target its icon and tone", () => {
    expect(targetLook("all", devices)).toEqual({ icon: "phones", tone: "default" });
    expect(targetLook("shelf", devices)).toEqual({ icon: "shelf", tone: "default" });
    expect(targetLook("add", [])).toEqual({ icon: "plus", tone: "add" });
    expect(targetLook("d1", devices)).toEqual({ icon: "phone", tone: "default" });
    expect(targetLook("d2", devices)).toEqual({ icon: "phone", tone: "away" });
  });
});

describe("first hot target", () => {
  it("starts on the first phone that is here", () => {
    expect(firstHot(pickTargets(devices), devices)).toBe("d1");
  });
  it("starts on the first target when no phone is here, or none is paired", () => {
    const away = [{ id: "d2", name: "iPhone", connected: false }];
    expect(firstHot(pickTargets(away), away)).toBe("d2");
    expect(firstHot(pickTargets([]), [])).toBe("add");
  });
  it("offers All phones from two phones", () => {
    expect(dropTargets(devices).map((t) => t.id)).toEqual(["all", "d1", "d2", "shelf"]);
  });
});

describe("pick errors", () => {
  const targets = pickTargets(devices);
  it("is empty when nothing failed", () => {
    expect(pickErrors(undefined, targets)).toEqual([]);
    expect(pickErrors({}, targets)).toEqual([]);
  });
  it("lists each failing target's line in target order, once", () => {
    const errors = { shelf: "Could not keep report.pdf. The file is no longer there.", d2: "That phone is no longer paired. Pair it again, then send again." };
    expect(pickErrors(errors, targets)).toEqual([errors.d2, errors.shelf]);
    expect(pickErrors({ d1: "same", d2: "same" }, targets)).toEqual(["same"]);
  });
  it("keeps a line for a target that is no longer listed", () => {
    expect(pickErrors({ gone: "That phone is no longer paired. Pair it again, then send again." }, targets)).toHaveLength(1);
  });
});

describe("dragged files", () => {
  it("names the first file and how many more", () => {
    expect(draggedLabel({ name: "report.pdf", more: 2 })).toEqual({ name: "report.pdf", more: 2 });
    expect(draggedLabel({ name: "report.pdf", more: 0 })).toEqual({ name: "report.pdf", more: 0 });
  });
  it("shows nothing when the PC sent no name", () => {
    expect(draggedLabel(null)).toBeNull();
    expect(draggedLabel({ name: "", more: 3 })).toBeNull();
  });
});
