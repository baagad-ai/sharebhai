import { describe, expect, it } from "vitest";
import {
  canSend,
  deviceNameFromAgent,
  initialPairState,
  realModel,
  pairReducer,
  pollDelay,
  statusLabel,
  type PairState,
} from "./pairing";

describe("pairReducer", () => {
  it("walks the happy path", () => {
    let s: PairState = initialPairState;
    s = pairReducer(s, { type: "requesting" });
    s = pairReducer(s, { type: "waiting", code: "1234" });
    expect(s).toEqual({ phase: "waiting", code: "1234" });
    expect(statusLabel(s)).toBe("Waiting for your PC");
    s = pairReducer(s, { type: "connecting" });
    s = pairReducer(s, { type: "ready", name: "Pixel" });
    expect(statusLabel(s)).toBe("Connected as Pixel");
    expect(canSend(s)).toBe(true);
  });

  it("goes back to scan with a reason", () => {
    const s = pairReducer({ phase: "waiting", code: "1" }, { type: "need-scan", reason: "Denied" });
    expect(s).toEqual({ phase: "scan", reason: "Denied" });
    expect(statusLabel(s)).toBe("Scan on your PC");
    expect(canSend(s)).toBe(false);
  });

  it("shows a new name once connected and ignores it before", () => {
    expect(pairReducer({ phase: "connected", name: "Android phone" }, { type: "renamed", name: "Pixel 8" })).toEqual({
      phase: "connected",
      name: "Pixel 8",
    });
    expect(pairReducer({ phase: "scan" }, { type: "renamed", name: "Pixel 8" })).toEqual({ phase: "scan" });
  });

  it("a dropped socket only matters when connected or connecting", () => {
    expect(pairReducer({ phase: "connected", name: "x" }, { type: "dropped" })).toEqual({ phase: "reconnecting" });
    expect(pairReducer({ phase: "scan" }, { type: "dropped" })).toEqual({ phase: "scan" });
  });
});

describe("pollDelay", () => {
  it("starts at one second, eases off, and caps at four", () => {
    expect([0, 1, 2, 3, 4, 50].map(pollDelay)).toEqual([1000, 1500, 2000, 4000, 4000, 4000]);
  });
});

describe("reconnecting", () => {
  it("stays reconnecting while a retry connects, so the home screen is not swapped out", () => {
    const s = pairReducer({ phase: "reconnecting" }, { type: "connecting" });
    expect(s).toEqual({ phase: "reconnecting" });
  });

  it("returns to connected when the retry is ready", () => {
    expect(pairReducer({ phase: "reconnecting" }, { type: "ready", name: "Pixel" })).toEqual({
      phase: "connected",
      name: "Pixel",
    });
  });
});

describe("deviceNameFromAgent", () => {
  it("reads Android model names", () => {
    expect(deviceNameFromAgent("Mozilla/5.0 (Linux; Android 14; Pixel 8 Build/AP1A) Chrome")).toBe("Pixel 8");
  });
  it("does not name a phone after the reduced user agent placeholder", () => {
    expect(deviceNameFromAgent("Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 Chrome/131 Mobile Safari/537.36")).toBe(
      "Android phone",
    );
  });
  it("names iPhones and iPads", () => {
    expect(deviceNameFromAgent("Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X)")).toBe("iPhone");
    expect(deviceNameFromAgent("Mozilla/5.0 (iPad; CPU OS 18_0 like Mac OS X)")).toBe("iPad");
  });
  it("falls back to Phone", () => {
    expect(deviceNameFromAgent("Mozilla/5.0 (X11; Linux x86_64)")).toBe("Phone");
  });
});

describe("realModel", () => {
  it("reads the model from the high entropy values", async () => {
    const data = { getHighEntropyValues: async (hints: string[]) => (hints[0] === "model" ? { model: " Pixel 8 " } : {}) };
    expect(await realModel(data, true)).toBe("Pixel 8");
  });
  it("gives nothing off a secure context, without the API, with an empty or placeholder model, or when it throws", async () => {
    const ok = { getHighEntropyValues: async () => ({ model: "Pixel 8" }) };
    expect(await realModel(ok, false)).toBeNull();
    expect(await realModel(undefined, true)).toBeNull();
    expect(await realModel({ getHighEntropyValues: async () => ({ model: "" }) }, true)).toBeNull();
    expect(await realModel({ getHighEntropyValues: async () => ({ model: "K" }) }, true)).toBeNull();
    expect(
      await realModel(
        {
          getHighEntropyValues: async () => {
            throw new Error("denied");
          },
        },
        true,
      ),
    ).toBeNull();
  });
});
