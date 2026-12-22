import { describe, expect, it } from "vitest";
import type { Transfer } from "../shared/size";
import { ProgressStore } from "./progressStore";

const t = (id: number, done: number): Transfer => ({ id, deviceId: "d", name: `f${id}`, direction: "phone->pc", state: "receiving", done, size: 100 });

describe("ProgressStore", () => {
  it("notifies on a progress update and keeps other entries by reference", () => {
    const s = new ProgressStore();
    let calls = 0;
    s.subscribe(() => calls++);
    s.set(t(1, 10));
    const one = s.getSnapshot()[1];
    s.set(t(2, 5));
    expect(calls).toBe(2);
    expect(s.getSnapshot()[1]).toBe(one);
    expect(s.getSnapshot()[2].done).toBe(5);
  });

  it("keepOnly drops finished transfers and stays silent when nothing is dropped", () => {
    const s = new ProgressStore();
    s.set(t(1, 10));
    s.set(t(2, 10));
    let calls = 0;
    s.subscribe(() => calls++);
    const before = s.getSnapshot();
    s.keepOnly(new Set([1, 2]));
    expect(calls).toBe(0);
    expect(s.getSnapshot()).toBe(before);
    s.keepOnly(new Set([2]));
    expect(calls).toBe(1);
    expect(Object.keys(s.getSnapshot())).toEqual(["2"]);
  });

  it("stops notifying after unsubscribe", () => {
    const s = new ProgressStore();
    let calls = 0;
    const off = s.subscribe(() => calls++);
    off();
    s.set(t(1, 1));
    expect(calls).toBe(0);
  });
});
