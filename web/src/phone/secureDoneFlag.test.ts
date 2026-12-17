import { describe, expect, it, vi } from "vitest";
import { SecureDoneFlag } from "./secureDoneFlag";

function memory(initial: Record<string, string> = {}) {
  const data = new Map(Object.entries(initial));
  return {
    getItem: (k: string) => data.get(k) ?? null,
    setItem: (k: string, v: string) => void data.set(k, v),
    removeItem: (k: string) => void data.delete(k),
  };
}

describe("SecureDoneFlag", () => {
  it("tells a page that is already showing when the hand-off is claimed", () => {
    const flag = new SecureDoneFlag(memory());
    const seen = vi.fn();
    flag.subscribe(seen);
    expect(flag.pending()).toBe(false);
    flag.mark();
    expect(seen).toHaveBeenCalledTimes(1);
    expect(flag.pending()).toBe(true);
  });

  it("is pending on a reload in the same tab until Done is pressed", () => {
    const store = memory();
    new SecureDoneFlag(store).mark();
    const again = new SecureDoneFlag(store);
    expect(again.pending()).toBe(true);
    const seen = vi.fn();
    again.subscribe(seen);
    again.clear();
    expect(again.pending()).toBe(false);
    expect(seen).toHaveBeenCalledTimes(1);
  });

  it("stops notifying after unsubscribe", () => {
    const flag = new SecureDoneFlag(memory());
    const seen = vi.fn();
    const off = flag.subscribe(seen);
    off();
    flag.mark();
    expect(seen).not.toHaveBeenCalled();
  });
});
