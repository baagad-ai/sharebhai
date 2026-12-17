import { describe, expect, it } from "vitest";
import { lastWriteWins, singleFlight } from "./singleFlight";

describe("singleFlight", () => {
  it("runs the work once while it is still pending", async () => {
    let runs = 0;
    let release!: () => void;
    const guarded = singleFlight(
      () =>
        new Promise<void>((resolve) => {
          runs++;
          release = resolve;
        }),
    );
    const first = guarded();
    const second = guarded();
    expect(runs).toBe(1);
    expect(second).toBe(first);
    release();
    await first;
  });
  it("runs again once the first call has finished", async () => {
    let runs = 0;
    const guarded = singleFlight(async () => {
      runs++;
    });
    await guarded();
    await guarded();
    expect(runs).toBe(2);
  });
  it("runs again after the work failed", async () => {
    let runs = 0;
    const guarded = singleFlight(async () => {
      runs++;
      throw new Error("no");
    });
    await expect(guarded()).rejects.toThrow("no");
    await expect(guarded()).rejects.toThrow("no");
    expect(runs).toBe(2);
  });
});

describe("lastWriteWins", () => {
  const gate = () => {
    let release!: () => void;
    const wait = new Promise<void>((resolve) => {
      release = resolve;
    });
    return { wait, release };
  };
  it("sends the newest value after the one in flight, and nothing in between", async () => {
    const sent: number[] = [];
    const first = gate();
    const write = lastWriteWins<number, number>(
      async (v) => {
        sent.push(v);
        if (v === 1) await first.wait;
        return v;
      },
      () => {},
    );
    const done = write(1);
    void write(2);
    void write(3);
    expect(sent).toEqual([1]);
    first.release();
    await done;
    expect(sent).toEqual([1, 3]);
  });
  it("combines queued values with merge, so no choice is lost", async () => {
    const sent: Record<string, boolean>[] = [];
    const first = gate();
    const write = lastWriteWins<Record<string, boolean>, void>(
      async (v) => {
        sent.push(v);
        if (sent.length === 1) await first.wait;
      },
      () => {},
      { merge: (a, b) => ({ ...a, ...b }) },
    );
    const done = write({ a: true });
    void write({ b: true });
    void write({ b: false, c: true });
    first.release();
    await done;
    expect(sent).toEqual([{ a: true }, { b: false, c: true }]);
  });
  it("reports every result and busy only from the first send to the last", async () => {
    const events: string[] = [];
    const first = gate();
    const write = lastWriteWins<number, string>(
      async (v) => {
        if (v === 1) await first.wait;
        return `r${v}`;
      },
      (r) => events.push(r),
      { onBusy: (b) => events.push(b ? "busy" : "idle") },
    );
    const done = write(1);
    void write(2);
    first.release();
    await done;
    expect(events).toEqual(["busy", "r1", "r2", "idle"]);
  });
  it("sends straight away once it is idle again", async () => {
    const sent: number[] = [];
    const write = lastWriteWins<number, void>(async (v) => void sent.push(v), () => {});
    await write(1);
    await write(2);
    expect(sent).toEqual([1, 2]);
  });
});
