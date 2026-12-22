import { describe, expect, it } from "vitest";
import { hostedAction, hostedLeaving, inIsland, parseSurface } from "./hosted";

describe("the hosted surface", () => {
  it("reads the surface from the address", () => {
    expect(parseSurface("")).toBeNull();
    expect(parseSurface("?surface=panel")).toEqual({ kind: "panel" });
    expect(parseSurface("?surface=addphone")).toEqual({ kind: "addPhone" });
    expect(parseSurface("?surface=setup")).toEqual({ kind: "setup" });
    expect(parseSurface("?surface=tour")).toEqual({ kind: "tour" });
    expect(parseSurface("?surface=look&item=42")).toEqual({ kind: "look", itemId: 42 });
  });

  it("refuses what it does not know", () => {
    expect(parseSurface("?surface=strip")).toBeNull();
    expect(parseSurface("?surface=look")).toBeNull();
    expect(parseSurface("?surface=look&item=abc")).toBeNull();
    expect(parseSurface("?surface=look&item=-3")).toBeNull();
    expect(parseSurface("?surface=panel&item=1")).toEqual({ kind: "panel" });
  });

  it("starts the island reducer in the mode the surface lives in", () => {
    expect(hostedAction({ kind: "setup" })).toEqual({ t: "setup-open" });
    expect(hostedAction({ kind: "tour" })).toEqual({ t: "setup-open" });
    expect(hostedAction({ kind: "panel" })).toEqual({ t: "open-panel" });
    expect(hostedAction({ kind: "addPhone" })).toEqual({ t: "open-panel" });
    expect(hostedAction({ kind: "look", itemId: 1 })).toEqual({ t: "open-panel" });
  });

  it("draws nothing once a hosted page has left the panel, so no collapse is ever animated", () => {
    expect(hostedLeaving({ kind: "panel" }, "strip")).toBe(true);
    expect(hostedLeaving({ kind: "panel" }, "rest")).toBe(true);
    expect(hostedLeaving({ kind: "setup" }, "rest")).toBe(true);
    expect(hostedLeaving({ kind: "panel" }, "panel")).toBe(false);
    expect(hostedLeaving({ kind: "setup" }, "setup")).toBe(false);
    expect(hostedLeaving(null, "strip")).toBe(false);
    expect(hostedLeaving(null, "rest")).toBe(false);
  });
});

describe("opening a surface inside the island", () => {
  const kinds = [
    { kind: "panel" },
    { kind: "addPhone" },
    { kind: "setup" },
    { kind: "tour" },
    { kind: "look", itemId: 9 },
  ] as const;

  it("changes the island's own state for every surface and never asks for a host window", () => {
    for (const surface of kinds) {
      const plan = inIsland(surface);
      expect(plan.action).toEqual(hostedAction(surface));
      expect("host" in plan).toBe(false);
    }
  });

  it("carries the extras each surface needs", () => {
    expect(inIsland({ kind: "addPhone" })).toMatchObject({ addPhone: true, tour: null, lookId: null });
    expect(inIsland({ kind: "tour" })).toMatchObject({ addPhone: false, tour: "replay", lookId: null });
    expect(inIsland({ kind: "look", itemId: 9 })).toMatchObject({ addPhone: false, tour: null, lookId: 9 });
    expect(inIsland({ kind: "setup" })).toMatchObject({ addPhone: false, tour: null, lookId: null });
  });
});
