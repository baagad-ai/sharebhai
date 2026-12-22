import { describe, expect, it } from "vitest";
import cases from "../../../fixtures/island-logic/bhai.json";
import { runSharedCases } from "../island/sharedCases";
import {
  BHAI_GLOW,
  BHAI_LABEL,
  BHAI_STATES,
  BLINK_MAX_MS,
  BLINK_MIN_MS,
  DAY_MS,
  REACTION_HOLD_MS,
  applyEnergy,
  mayWink,
  nextBlinkDelay,
  resolveBhai,
  shouldBlink,
  type BhaiEnergy,
} from "./bhai";

runSharedCases(cases, {
  resolveBhai,
  nextBlinkDelay: (random: number) => nextBlinkDelay(() => random),
  shouldBlink,
  mayWink,
  applyEnergy,
  bhaiGlow: (state: keyof typeof BHAI_GLOW) => BHAI_GLOW[state],
  bhaiLabel: (state: keyof typeof BHAI_LABEL) => BHAI_LABEL[state],
  constants: () => ({ reactionHoldMs: REACTION_HOLD_MS, dayMs: DAY_MS, blinkMinMs: BLINK_MIN_MS, blinkMaxMs: BLINK_MAX_MS }),
});

describe("resolveBhai", () => {
  it("only ever returns one of the ten states", () => {
    const bools = [false, true];
    for (const error of bools)
      for (const surprised of bools)
        for (const busy of bools)
          for (const happy of bools)
            for (const wink of bools)
              for (const glance of bools)
                for (const listening of bools)
                  for (const phoneConnected of bools)
                    for (const sharingOn of bools) {
                      const state = resolveBhai({ error, surprised, busy, happy, wink, glance, listening, phoneConnected, sharingOn });
                      expect(BHAI_STATES).toContain(state);
                      expect(state).not.toBe("blink");
                    }
  });
});

describe("blink", () => {
  it("never blinks outside Rest, at any energy", () => {
    const energies: BhaiEnergy[] = ["lively", "calm", "still"];
    for (const state of BHAI_STATES) {
      for (const energy of energies) {
        for (const reduced of [false, true]) {
          if (state !== "rest") expect(shouldBlink(state, energy, reduced)).toBe(false);
        }
      }
    }
  });
});

describe("constants", () => {
  it("has the ten canvas states", () => {
    expect([...BHAI_STATES].sort()).toEqual(
      ["blink", "busy", "glance", "happy", "listening", "rest", "sleepy", "surprised", "wink", "worried"],
    );
  });
});
