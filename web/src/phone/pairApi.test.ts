import { afterEach, describe, expect, it, vi } from "vitest";
import { cancelPairRequest, cancelWaiting } from "./pairApi";

afterEach(() => vi.unstubAllGlobals());

describe("cancelPairRequest", () => {
  it("sends DELETE for the waiting phone's own request", async () => {
    const spy = vi.fn().mockResolvedValue(new Response(null, { status: 204 }));
    vi.stubGlobal("fetch", spy);
    expect(await cancelPairRequest("a/b c")).toBe(true);
    expect(spy).toHaveBeenCalledWith("/api/pair/a%2Fb%20c", { method: "DELETE" });
  });

  it("is false when the PC cannot be reached or no longer knows the request", async () => {
    vi.stubGlobal("fetch", vi.fn().mockResolvedValue(new Response("", { status: 404 })));
    expect(await cancelPairRequest("x")).toBe(false);
    vi.stubGlobal("fetch", vi.fn().mockRejectedValue(new Error("down")));
    expect(await cancelPairRequest("x")).toBe(false);
  });
});

describe("cancelWaiting", () => {
  const store = (raw: string | null) => {
    const m = new Map<string, string>(raw === null ? [] : [["ps_request", raw]]);
    return { getItem: (k: string) => m.get(k) ?? null, removeItem: (k: string) => void m.delete(k), has: (k: string) => m.has(k) };
  };

  it("tells the PC about the kept request and forgets it", async () => {
    const s = store(JSON.stringify({ id: "r1", code: "4719" }));
    const cancel = vi.fn().mockResolvedValue(true);
    await cancelWaiting(s, cancel);
    expect(cancel).toHaveBeenCalledWith("r1");
    expect(s.has("ps_request")).toBe(false);
  });

  it("forgets the request even when the PC cannot be reached", async () => {
    const s = store(JSON.stringify({ id: "r1", code: "4719" }));
    await cancelWaiting(s, vi.fn().mockResolvedValue(false));
    expect(s.has("ps_request")).toBe(false);
  });

  it("does nothing to the network when no request is kept or the record is broken", async () => {
    const cancel = vi.fn();
    await cancelWaiting(store(null), cancel);
    const broken = store("{nope");
    await cancelWaiting(broken, cancel);
    expect(cancel).not.toHaveBeenCalled();
    expect(broken.has("ps_request")).toBe(false);
  });
});

