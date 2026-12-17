import { describe, expect, it } from "vitest";
import {
  ENERGY_OPTIONS,
  ROTATING_OPTIONS,
  energyPatch,
  isEnergy,
  rotatingPatch,
  settingError,
  showBhaiPatch,
  turnOnOutcome,
  PUBLIC_SHARING_LINE,
  offersPublicChoice,
} from "./settingsMap";

describe("Island and Bhai settings", () => {
  it("offers Lively, Calm and Still in that order", () => {
    expect(ENERGY_OPTIONS).toEqual([
      { value: "lively", label: "Lively" },
      { value: "calm", label: "Calm" },
      { value: "still", label: "Still" },
    ]);
  });
  it("offers the four rotating lines with the canvas labels", () => {
    expect(ROTATING_OPTIONS).toEqual([
      { key: "lastItem", label: "Last item" },
      { key: "phonesHere", label: "Phones here" },
      { key: "tips", label: "Tips" },
      { key: "today", label: "Today" },
    ]);
  });
  it("saves Show Bhai as showBhai", () => {
    expect(showBhaiPatch(false)).toEqual({ showBhai: false });
  });
  it("saves the energy as bhaiEnergy", () => {
    expect(energyPatch("still")).toEqual({ bhaiEnergy: "still" });
  });
  it("saves one rotating line without touching the others", () => {
    expect(rotatingPatch("today", true)).toEqual({ rotatingLine: { today: true } });
    expect(rotatingPatch("lastItem", false)).toEqual({ rotatingLine: { lastItem: false } });
  });
  it("only accepts the three energies", () => {
    expect(isEnergy("calm")).toBe(true);
    expect(isEnergy("loud")).toBe(false);
  });
});

describe("settingError", () => {
  it("shows the line the PC gave for that setting", () => {
    const line = "Windows did not accept the change. Try again, or turn it on in Settings \u203a Apps \u203a Startup.";
    expect(settingError({ startWithWindows: line }, "startWithWindows", "")).toBe(line);
    expect(settingError({ startWithWindows: line }, "explorerMenu", "")).toBe("");
  });
  it("falls back to the line from the save that just failed", () => {
    expect(settingError({}, "explorerMenu", "Could not reach sharebhai on this PC. Quit it from the tray and open it again.")).toBe(
      "Could not reach sharebhai on this PC. Quit it from the tray and open it again.",
    );
  });
  it("prefers the PC's line over the local one", () => {
    expect(settingError({ explorerMenu: "A" }, "explorerMenu", "B")).toBe("A");
  });
});

describe("Public network choice", () => {
  it("says it plainly, with the next step", () => {
    expect(PUBLIC_SHARING_LINE).toBe(
      "Sharing on a Public network, as you chose. Set this network to Private in Windows Settings when you can.",
    );
  });
  it("offers the explicit choice only after the server's Public answer", () => {
    expect(offersPublicChoice({ kind: "public", line: "x" })).toBe(true);
    expect(offersPublicChoice({ kind: "failed", line: "x" })).toBe(false);
    expect(offersPublicChoice(null)).toBe(false);
  });
});

describe("turnOnOutcome", () => {
  const ok = { ok: true as const, response: new Response(null, { status: 204 }) };
  const publicLine =
    "This network is set to Public. sharebhai only shares on Private networks. Set this network to Private in Windows Settings, then try again.";
  it("is done when the address opened", () => {
    expect(turnOnOutcome(ok)).toEqual({ kind: "done" });
  });
  it("treats a 409 as the Public answer and shows the server's line unchanged", () => {
    expect(turnOnOutcome({ ok: false, error: publicLine, status: 409 })).toEqual({ kind: "public", line: publicLine });
  });
  it("does not read the error text to find a Public network", () => {
    expect(turnOnOutcome({ ok: false, error: publicLine })).toEqual({ kind: "failed", line: publicLine });
    expect(turnOnOutcome({ ok: false, error: "Anything else.", status: 409 })).toEqual({ kind: "public", line: "Anything else." });
  });
  it("shows any other server line as it is, without a second instruction", () => {
    expect(turnOnOutcome({ ok: false, error: "Could not open the address.", status: 500 })).toEqual({
      kind: "failed",
      line: "Could not open the address.",
    });
  });
});
