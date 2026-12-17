import { describe, expect, it, vi } from "vitest";
import {
  FLOW_KEY,
  FLOW_MAX_AGE_MS,
  SECURED_KEY,
  checkTrust,
  clearFlow,
  flowReducer,
  loadFlow,
  markSecured,
  saveFlow,
  wasSecured,
  welcomeBack,
  SECURE_DONE_KEY,
  clearSecureDone,
  markSecureDone,
  secureDonePending,
  type FlowState,
} from "./secureFlow";

function memory(initial: Record<string, string> = {}) {
  const data = new Map(Object.entries(initial));
  return {
    getItem: (k: string) => data.get(k) ?? null,
    setItem: (k: string, v: string) => void data.set(k, v),
    removeItem: (k: string) => void data.delete(k),
    has: (k: string) => data.has(k),
  };
}

const FP = "A1B2 C3D4 E5F6 0718";
const NOW = 1_800_000_000_000;
const flow = (over: Partial<FlowState> = {}): FlowState => ({ step: "install", platform: "android", fingerprint: FP, ...over });

describe("flowReducer", () => {
  it("moves to the chosen step and keeps the rest", () => {
    expect(flowReducer(flow({ step: "check" }), { type: "goto", step: "install" })).toEqual(flow({ step: "install" }));
  });
  it("changes platform without changing the step", () => {
    expect(flowReducer(flow(), { type: "platform", platform: "ios" })).toEqual(flow({ platform: "ios" }));
  });
});

describe("the stop state", () => {
  it("opens when the fingerprints are different and keeps the rest", () => {
    expect(flowReducer(flow({ step: "check" }), { type: "differ" })).toEqual(flow({ step: "check", stopped: true }));
  });
  it("leaves the stop state when the person goes to a step", () => {
    const stopped = flow({ step: "check", stopped: true });
    expect(flowReducer(stopped, { type: "goto", step: "check" }).stopped).toBeUndefined();
  });
  it("is never saved, so a reload starts the flow again", () => {
    const s = memory();
    saveFlow(s, flow({ step: "check" }), NOW);
    expect(s.has(FLOW_KEY)).toBe(true);
    saveFlow(s, flow({ step: "check", stopped: true }), NOW);
    expect(s.has(FLOW_KEY)).toBe(false);
  });
});

describe("the secure done screen", () => {
  it("is pending after a claim until Done is pressed", () => {
    const s = memory();
    expect(secureDonePending(s)).toBe(false);
    markSecureDone(s);
    expect(secureDonePending(s)).toBe(true);
    expect(secureDonePending(s)).toBe(true);
    clearSecureDone(s);
    expect(secureDonePending(s)).toBe(false);
    expect(s.has(SECURE_DONE_KEY)).toBe(false);
  });
  it("is not pending when storage fails or holds something else", () => {
    expect(secureDonePending(memory({ [SECURE_DONE_KEY]: "no" }))).toBe(false);
    const broken = { getItem: () => { throw new Error("x"); }, setItem: () => { throw new Error("x"); }, removeItem: () => { throw new Error("x"); } };
    expect(() => markSecureDone(broken)).not.toThrow();
    expect(secureDonePending(broken)).toBe(false);
    expect(() => clearSecureDone(broken)).not.toThrow();
  });
});

describe("saveFlow and loadFlow", () => {
  it("round trips a flow that is past the intro", () => {
    const s = memory();
    saveFlow(s, flow(), NOW);
    expect(loadFlow(s, FP, NOW + 1000)).toEqual(flow());
  });
  it("does not persist the intro step and clears an older save", () => {
    const s = memory();
    saveFlow(s, flow(), NOW);
    saveFlow(s, flow({ step: "intro" }), NOW);
    expect(s.has(FLOW_KEY)).toBe(false);
  });
  it("ignores a save made for a different certificate and removes it", () => {
    const s = memory();
    saveFlow(s, flow(), NOW);
    expect(loadFlow(s, "FFFF FFFF FFFF FFFF", NOW)).toBeNull();
    expect(s.has(FLOW_KEY)).toBe(false);
  });
  it("ignores a stale save", () => {
    const s = memory();
    saveFlow(s, flow(), NOW);
    expect(loadFlow(s, FP, NOW + FLOW_MAX_AGE_MS + 1)).toBeNull();
    expect(s.has(FLOW_KEY)).toBe(false);
  });
  it("ignores a save dated in the future", () => {
    const s = memory();
    saveFlow(s, flow(), NOW + 10 * 60_000);
    expect(loadFlow(s, FP, NOW)).toBeNull();
  });
  it.each([
    ["not json", "{nope"],
    ["null", "null"],
    ["an array", "[]"],
    ["a number", "7"],
    ["wrong version", JSON.stringify({ v: 2, step: "install", platform: "android", fingerprint: FP, at: NOW })],
    ["unknown step", JSON.stringify({ v: 1, step: "done", platform: "android", fingerprint: FP, at: NOW })],
    ["intro step", JSON.stringify({ v: 1, step: "intro", platform: "android", fingerprint: FP, at: NOW })],
    ["unknown platform", JSON.stringify({ v: 1, step: "install", platform: "windows", fingerprint: FP, at: NOW })],
    ["numeric fingerprint", JSON.stringify({ v: 1, step: "install", platform: "android", fingerprint: 5, at: NOW })],
    ["missing time", JSON.stringify({ v: 1, step: "install", platform: "android", fingerprint: FP })],
    ["string time", JSON.stringify({ v: 1, step: "install", platform: "android", fingerprint: FP, at: "now" })],
    ["prototype pollution", '{"__proto__":{"step":"open"},"v":1}'],
  ])("ignores tampered storage: %s", (_name, raw) => {
    const s = memory({ [FLOW_KEY]: raw });
    expect(loadFlow(s, FP, NOW)).toBeNull();
    expect(s.has(FLOW_KEY)).toBe(false);
  });
  it("clearFlow removes the save", () => {
    const s = memory();
    saveFlow(s, flow(), NOW);
    clearFlow(s);
    expect(loadFlow(s, FP, NOW)).toBeNull();
  });
  it("survives storage that throws", () => {
    const broken = {
      getItem: () => {
        throw new Error("denied");
      },
      setItem: () => {
        throw new Error("denied");
      },
      removeItem: () => {
        throw new Error("denied");
      },
    };
    expect(() => saveFlow(broken, flow(), NOW)).not.toThrow();
    expect(loadFlow(broken, FP, NOW)).toBeNull();
    expect(() => clearFlow(broken)).not.toThrow();
  });
});

describe("markSecured and wasSecured", () => {
  it("remembers that this phone finished securing", () => {
    const s = memory();
    expect(wasSecured(s)).toBe(false);
    markSecured(s, NOW);
    expect(wasSecured(s)).toBe(true);
  });
  it.each(["", "true", "{}", "[]", '{"v":2,"at":1}', '{"v":1}', '{"v":1,"at":"x"}'])("ignores tampered value %j", (raw) => {
    expect(wasSecured(memory({ [SECURED_KEY]: raw }))).toBe(false);
  });
});

describe("checkTrust", () => {
  it("is true when the https address answers", async () => {
    const f = vi.fn().mockResolvedValue({ type: "opaque" });
    expect(await checkTrust("https://192.168.1.5:8443/", f)).toBe(true);
    expect(f).toHaveBeenCalledTimes(1);
    const [url, init] = f.mock.calls[0];
    expect(url).toBe("https://192.168.1.5:8443/api/health");
    expect(init.mode).toBe("no-cors");
    expect(init.cache).toBe("no-store");
  });
  it("is false when the browser refuses the certificate", async () => {
    expect(await checkTrust("https://192.168.1.5:8443/", vi.fn().mockRejectedValue(new TypeError("Failed to fetch")))).toBe(false);
  });
  it("never calls out for an address that is not https", async () => {
    const f = vi.fn();
    expect(await checkTrust("http://192.168.1.5:8443/", f)).toBe(false);
    expect(await checkTrust("javascript:alert(1)", f)).toBe(false);
    expect(await checkTrust("", f)).toBe(false);
    expect(f).not.toHaveBeenCalled();
  });
});

describe("welcomeBack", () => {
  it("says what to do next for each step", () => {
    expect(welcomeBack("check")).toMatch(/fingerprint/i);
    expect(welcomeBack("install")).toMatch(/certificate/i);
    expect(welcomeBack("open")).toMatch(/secure address/i);
    for (const s of ["check", "install", "open"] as const) expect(welcomeBack(s).startsWith("Welcome back.")).toBe(true);
  });
});
