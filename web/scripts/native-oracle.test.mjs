import { describe, expect, it } from "vitest";
import { REACH, SCALES, STEPS, checkViewShape, pickClip, restStateIds, settled, stateIds } from "./native-oracle.mjs";

describe("native oracle", () => {
  it("takes the plain rest states and skips live and long ones", () => {
    const source = `{ id: "rest", mode: "rest", render: a }, { id: "live-x", mode: "rest" }, { id: "rest-long", mode: "rest" }, { id: "peek-a", mode: "peek" }`;
    expect(restStateIds(source)).toEqual(["rest"]);
  });
  it("renders the 17 rest states of the real source at four scales", async () => {
    const { readFileSync } = await import("node:fs");
    const ids = restStateIds(readFileSync(new URL("../src/island/p2States.tsx", import.meta.url), "utf8"));
    expect(ids).toHaveLength(17);
    const all = stateIds(readFileSync(new URL("../src/island/p2States.tsx", import.meta.url), "utf8"));
    const count = (mode) => all.filter((st) => st.mode === mode).length;
    expect([count("rest"), count("peek"), count("drop"), count("pick")]).toEqual([17, 11, 1, 3]);
    expect(SCALES).toEqual([1, 1.25, 1.5, 2]);
  });
  it("clips the shell plus the shadow reach", () => {
    expect(pickClip({ x: 56, y: 30, w: 400, h: 48 }, REACH)).toEqual({ x: 0, y: 0, width: 512, height: 160 });
  });
  it("accepts the tagged rest shape and names what is wrong otherwise", () => {
    const ok = { surface: "rest", view: { lead: { kind: "bhai", state: "rest" }, text: "x", tone: "dim", right: "none", phones: 0, transfer: false, error: false } };
    expect(checkViewShape("s", ok)).toEqual([]);
    expect(checkViewShape("s", ok.view)).toHaveLength(1);
    expect(checkViewShape("s", { surface: "rest", view: { ...ok.view, error: "no", lead: { kind: "x" } } })).toHaveLength(2);
    expect(checkViewShape("s", { surface: "rest", view: { ...ok.view, phones: -1 } })).toHaveLength(1);
  });
  it("checks the peek, drop and pick shapes", () => {
    const peek = { lead: { kind: "icon", name: "phone" }, title: "t", role: "status", body: { kind: "none" }, errors: [], actions: [], held: false };
    expect(checkViewShape("p", { surface: "peek", view: peek }, "peek")).toEqual([]);
    expect(checkViewShape("p", { surface: "peek", view: { ...peek, role: "dialog" } }, "peek")).toHaveLength(1);
    expect(checkViewShape("d", { surface: "drop", view: { title: "t", hint: "h", targets: [] } }, "drop")).toEqual([]);
    expect(checkViewShape("d", { surface: "rest", view: { title: "t" } }, "drop")).toHaveLength(1);
    const pick = { heading: "h", shownHeading: "s", hint: "x", cancel: {}, targets: [], errors: [], busy: false };
    expect(checkViewShape("k", { surface: "pick", view: pick }, "pick")).toEqual([]);
    expect(checkViewShape("k", { surface: "pick", view: { ...pick, busy: 1 } }, "pick")).toHaveLength(1);
  });
  it("waits for the copy to settle on the states that click", () => {
    expect(settled("peek-copied", { view: { kind: "item" } })).toBe(false);
    expect(settled("peek-copied", { view: { kind: "copied" } })).toBe(true);
    expect(settled("peek-text", { view: { kind: "item" } })).toBe(true);
  });
  it("takes the fourteen p3 strip states and leaves the menus and the panel to the frames check", async () => {
    const { readFileSync } = await import("node:fs");
    const all = stateIds(readFileSync(new URL("../src/island/p3States.tsx", import.meta.url), "utf8"));
    expect(all.map((st) => st.id)).toEqual(["strip", "strip-failed", "strip-nophone", "strip-nothing", "strip-public", "strip-files", "strip-nomatch", "strip-nopinned", "strip-hover-copy", "strip-hover-tab", "strip-hover-chip", "strip-press-copy", "strip-focus-card", "strip-focus-chip"]);
    expect(all.every((st) => st.mode === "strip")).toBe(true);
    expect(Object.keys(STEPS).every((id) => all.some((st) => st.id === id))).toBe(true);
  });
  it("checks the strip shape and asks for an empty view when there are no cards", () => {
    const strip = { tabs: [], tab: "recent", query: "", pairings: [], cards: [{}], draft: "", filters: [], devices: [], composer: false, publicFix: false, searchFocused: false };
    expect(checkViewShape("s", { surface: "strip", view: strip }, "strip")).toEqual([]);
    expect(checkViewShape("s", { surface: "strip", view: { ...strip, cards: [] } }, "strip")).toHaveLength(1);
    expect(checkViewShape("s", { surface: "strip", view: { ...strip, cards: [], empty: { title: "t", sub: "s" } } }, "strip")).toEqual([]);
    expect(checkViewShape("s", { surface: "strip", view: { ...strip, composer: "yes" } }, "strip")).toHaveLength(1);
    expect(checkViewShape("s", { surface: "strip", view: { ...strip, searchFocused: "yes" } }, "strip")).toHaveLength(1);
  });
});
