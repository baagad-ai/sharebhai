import { describe, expect, it } from "vitest";
import {
  BHAI_STATES,
  DAY_MS,
  REACTION_HOLD_MS,
  applyEnergy,
  mayWink,
  nextBlinkDelay,
  resolveBhai,
  shouldBlink,
  type BhaiEnergy,
  type BhaiFlags,
} from "./bhai";

const calm: BhaiFlags = { phoneConnected: true, sharingOn: true };

describe("resolveBhai priority", () => {
  it("rests when a phone is here and sharing is on", () => {
    expect(resolveBhai(calm)).toBe("rest");
  });

  it("sleeps when no phone is connected or sharing is off", () => {
    expect(resolveBhai({ phoneConnected: false, sharingOn: true })).toBe("sleepy");
    expect(resolveBhai({ phoneConnected: true, sharingOn: false })).toBe("sleepy");
  });

  it("follows Worried > Surprised > Busy > Happy or Wink > Glance > Listening > Rest", () => {
    const all: BhaiFlags = { ...calm, error: true, surprised: true, busy: true, happy: true, glance: true, listening: true };
    expect(resolveBhai(all)).toBe("worried");
    expect(resolveBhai({ ...all, error: false })).toBe("surprised");
    expect(resolveBhai({ ...all, error: false, surprised: false })).toBe("busy");
    expect(resolveBhai({ ...all, error: false, surprised: false, busy: false })).toBe("happy");
    expect(resolveBhai({ ...all, error: false, surprised: false, busy: false, happy: false })).toBe("glance");
    expect(resolveBhai({ ...calm, listening: true })).toBe("listening");
  });

  it("shows Wink in the Happy slot when the reaction is a wink", () => {
    expect(resolveBhai({ ...calm, wink: true })).toBe("wink");
    expect(resolveBhai({ ...calm, happy: true, wink: true })).toBe("wink");
  });

  it("never shows Happy or Wink while there is an error", () => {
    for (const happy of [false, true]) {
      for (const wink of [false, true]) {
        for (const busy of [false, true]) {
          expect(resolveBhai({ ...calm, error: true, happy, wink, busy })).toBe("worried");
        }
      }
    }
  });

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
  it("waits 4 to 9 seconds", () => {
    expect(nextBlinkDelay(() => 0)).toBe(4000);
    expect(nextBlinkDelay(() => 0.5)).toBe(6500);
    expect(nextBlinkDelay(() => 0.999999)).toBeLessThan(9000);
    expect(nextBlinkDelay(() => 0.999999)).toBeGreaterThan(8990);
  });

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

  it("blinks at Rest when lively or calm, never when still or reduced motion is on", () => {
    expect(shouldBlink("rest", "lively", false)).toBe(true);
    expect(shouldBlink("rest", "calm", false)).toBe(true);
    expect(shouldBlink("rest", "still", false)).toBe(false);
    expect(shouldBlink("rest", "lively", true)).toBe(false);
    expect(shouldBlink("rest", "calm", true)).toBe(false);
  });
});

describe("wink", () => {
  const now = 10 * DAY_MS;

  it("is allowed when there has been no wink yet", () => {
    expect(mayWink(null, null, now)).toBe(true);
  });

  it("is allowed at most once a day", () => {
    expect(mayWink(now - 1000, "happy", now)).toBe(false);
    expect(mayWink(now - DAY_MS + 1, "happy", now)).toBe(false);
    expect(mayWink(now - DAY_MS, "happy", now)).toBe(true);
  });

  it("is never allowed twice in a row", () => {
    expect(mayWink(now - 3 * DAY_MS, "wink", now)).toBe(false);
    expect(mayWink(null, "wink", now)).toBe(false);
    expect(mayWink(now - 3 * DAY_MS, "happy", now)).toBe(true);
  });
});

describe("applyEnergy", () => {
  it("lively keeps every state", () => {
    for (const state of BHAI_STATES) expect(applyEnergy(state, "lively", false)).toBe(state);
  });

  it("calm keeps blink and reactions but turns glance into rest and wink into happy", () => {
    expect(applyEnergy("blink", "calm", false)).toBe("blink");
    expect(applyEnergy("happy", "calm", false)).toBe("happy");
    expect(applyEnergy("glance", "calm", false)).toBe("rest");
    expect(applyEnergy("wink", "calm", false)).toBe("happy");
    expect(applyEnergy("worried", "calm", false)).toBe("worried");
  });

  it("still allows no blink, glance or wink but still shows state changes", () => {
    expect(applyEnergy("blink", "still", false)).toBe("rest");
    expect(applyEnergy("glance", "still", false)).toBe("rest");
    expect(applyEnergy("wink", "still", false)).toBe("happy");
    for (const state of ["rest", "listening", "busy", "surprised", "happy", "worried", "sleepy"] as const) {
      expect(applyEnergy(state, "still", false)).toBe(state);
    }
  });

  it("reduced motion forces still", () => {
    for (const energy of ["lively", "calm", "still"] as const) {
      expect(applyEnergy("blink", energy, true)).toBe("rest");
      expect(applyEnergy("glance", energy, true)).toBe("rest");
      expect(applyEnergy("wink", energy, true)).toBe("happy");
      expect(applyEnergy("busy", energy, true)).toBe("busy");
    }
  });
});

describe("constants", () => {
  it("holds a reaction for 1200 ms, the same as --sb-dur-react-hold", () => {
    expect(REACTION_HOLD_MS).toBe(1200);
  });

  it("has the ten canvas states", () => {
    expect([...BHAI_STATES].sort()).toEqual(
      ["blink", "busy", "glance", "happy", "listening", "rest", "sleepy", "surprised", "wink", "worried"],
    );
  });
});
