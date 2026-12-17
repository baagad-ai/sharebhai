import { describe, expect, it, vi } from "vitest";
import { UploadStore, sendFileXhr, type SendFile, type SendResult } from "./uploads";

const file = (name: string, size = 10) => new File([new Uint8Array(size)], name);

interface Call {
  file: File;
  progress: (loaded: number, total: number) => void;
  signal: AbortSignal;
  finish: (r: SendResult) => void;
}

function rig(max = 0, session = true) {
  const calls: Call[] = [];
  const send: SendFile = (f, hooks) =>
    new Promise<SendResult>((resolve) => {
      calls.push({ file: f, progress: hooks.onProgress, signal: hooks.signal, finish: resolve });
    });
  const store = new UploadStore({ send, maxBytes: () => max, hasSession: () => session });
  return { store, calls };
}
const tick = () => new Promise((r) => setTimeout(r, 0));

describe("UploadStore progress", () => {
  it("reports progress for the request that is running, not by matching sizes", async () => {
    const { store, calls } = rig();
    store.add([file("a.jpg", 1000), file("b.jpg", 1000)]);
    await tick();
    expect(store.getSnapshot().map((u) => u.status)).toEqual(["sending", "queued"]);
    calls[0].progress(620, 1000);
    expect(store.getSnapshot()[0].sent).toBe(620);
    expect(store.getSnapshot()[1].sent).toBe(0);
    calls[0].finish({ ok: true });
    await tick();
    expect(store.getSnapshot().map((u) => u.status)).toEqual(["done", "sending"]);
    expect(calls).toHaveLength(2);
    calls[1].progress(500, 1000);
    expect(store.getSnapshot()[1].sent).toBe(500);
  });

  it("notifies subscribers on every change", async () => {
    const { store, calls } = rig();
    const seen = vi.fn();
    store.subscribe(seen);
    store.add([file("a")]);
    await tick();
    const before = seen.mock.calls.length;
    calls[0].progress(5, 10);
    expect(seen.mock.calls.length).toBe(before + 1);
  });
});

describe("UploadStore failures", () => {
  it("refuses a file over the limit with the binary size written as the PC writes it", () => {
    const { store, calls } = rig(4 * 1024 ** 3);
    const big = file("holiday.mov", 1);
    Object.defineProperty(big, "size", { value: 4 * 1024 ** 3 + 1 });
    store.add([big]);
    const [u] = store.getSnapshot();
    expect(u.status).toBe("error");
    expect(u.error).toBe("That file is over 4 GB, the limit set on the PC.");
    expect(u.retryable).toBe(false);
    expect(calls).toHaveLength(0);
  });

  it("keeps the File and sends the same File again on resend", async () => {
    const { store, calls } = rig();
    const f = file("backup.zip");
    store.add([f]);
    await tick();
    calls[0].finish({ ok: false, failure: { kind: "network" }, message: "The connection dropped. Try again." });
    await tick();
    const [failed] = store.getSnapshot();
    expect(failed.status).toBe("error");
    expect(failed.retryable).toBe(true);
    expect(failed.file).toBe(f);
    store.resend(failed.key);
    await tick();
    expect(calls).toHaveLength(2);
    expect(calls[1].file).toBe(f);
    expect(store.getSnapshot()[0].status).toBe("sending");
    expect(store.getSnapshot()[0].sent).toBe(0);
    expect(store.getSnapshot()[0].error).toBeUndefined();
    calls[1].finish({ ok: true });
    await tick();
    expect(store.getSnapshot()[0].status).toBe("done");
  });

  it("does not resend a file the PC refused for good", async () => {
    const { store, calls } = rig();
    store.add([file("x")]);
    await tick();
    calls[0].finish({ ok: false, failure: { kind: "http", status: 413 }, message: "Too large" });
    await tick();
    const [u] = store.getSnapshot();
    expect(u.retryable).toBe(false);
    store.resend(u.key);
    await tick();
    expect(calls).toHaveLength(1);
  });

  it("says the phone is not connected when there is no session", () => {
    const { store } = rig(0, false);
    store.add([file("x")]);
    expect(store.getSnapshot()[0].error).toBe("Not connected. Scan the code on your PC to pair this phone.");
  });
});

class FakeXhr {
  static last: FakeXhr;
  upload: { onprogress: ((e: { lengthComputable: boolean; loaded: number; total: number }) => void) | null } = { onprogress: null };
  onload: (() => void) | null = null;
  onerror: (() => void) | null = null;
  onabort: (() => void) | null = null;
  status = 0;
  responseText = "";
  headers: Record<string, string> = {};
  opened: [string, string] | null = null;
  body: unknown = null;
  aborted = false;
  constructor() {
    FakeXhr.last = this;
  }
  open(m: string, u: string) {
    this.opened = [m, u];
  }
  setRequestHeader(k: string, v: string) {
    this.headers[k] = v;
  }
  send(b: unknown) {
    this.body = b;
  }
  abort() {
    this.aborted = true;
    this.onabort?.();
  }
}

describe("sendFileXhr", () => {
  const run = (over: Partial<{ signal: AbortSignal }> = {}) => {
    const progress = vi.fn();
    const f = file("my file.jpg");
    const p = sendFileXhr(f, "tok", { onProgress: progress, signal: over.signal ?? new AbortController().signal }, FakeXhr as unknown as typeof XMLHttpRequest);
    return { p, progress, f };
  };

  it("puts the file with the session key and forwards upload progress", async () => {
    const { p, progress, f } = run();
    const x = FakeXhr.last;
    expect(x.opened).toEqual(["PUT", "/api/upload?name=my%20file.jpg"]);
    expect(x.headers.Authorization).toBe("Bearer tok");
    expect(x.body).toBe(f);
    x.upload.onprogress?.({ lengthComputable: true, loaded: 3, total: 10 });
    x.upload.onprogress?.({ lengthComputable: false, loaded: 0, total: 0 });
    expect(progress).toHaveBeenCalledTimes(1);
    expect(progress).toHaveBeenCalledWith(3, 10);
    x.status = 204;
    x.onload?.();
    expect(await p).toEqual({ ok: true });
  });

  it("reports the PC's own message and status on a refusal", async () => {
    const { p } = run();
    const x = FakeXhr.last;
    x.status = 507;
    x.responseText = "The PC disk is full.";
    x.onload?.();
    expect(await p).toEqual({ ok: false, failure: { kind: "http", status: 507 }, message: "The PC disk is full." });
  });

  it("uses a plain message when the refusal has no text", async () => {
    const { p } = run();
    const x = FakeXhr.last;
    x.status = 400;
    x.onload?.();
    expect((await p).ok).toBe(false);
    expect(((await p) as { message: string }).message).toBe("The PC refused the file. Try again, or try a smaller file.");
  });

  it("maps a dropped connection and an abort", async () => {
    const a = run();
    FakeXhr.last.onerror?.();
    expect(await a.p).toEqual({ ok: false, failure: { kind: "network" }, message: "The connection dropped. Try again." });
    const ctl = new AbortController();
    const b = run({ signal: ctl.signal });
    ctl.abort();
    expect(FakeXhr.last.aborted).toBe(true);
    expect(await b.p).toEqual({ ok: false, cancelled: true });
  });

  it("does not send at all when the signal is already aborted", async () => {
    const ctl = new AbortController();
    ctl.abort();
    const { p } = run({ signal: ctl.signal });
    expect(FakeXhr.last.body).toBeNull();
    expect(await p).toEqual({ ok: false, cancelled: true });
  });
});

describe("UploadStore with the real XHR path", () => {
  const xhrStore = () =>
    new UploadStore({
      send: (f, h) => sendFileXhr(f, "tok", h, FakeXhr as unknown as typeof XMLHttpRequest),
      maxBytes: () => 0,
      hasSession: () => true,
    });

  it("a cancel aborts the request and the card goes away, with no retry offered", async () => {
    const store = xhrStore();
    store.add([file("x")]);
    await tick();
    expect(store.getSnapshot()[0].status).toBe("sending");
    store.cancel(store.getSnapshot()[0].key);
    expect(FakeXhr.last.aborted).toBe(true);
    await tick();
    expect(store.getSnapshot()).toEqual([]);
  });

  it("a queued upload can be cancelled and never starts", async () => {
    const { store, calls } = rig();
    store.add([file("a"), file("b")]);
    await tick();
    const second = store.getSnapshot()[1];
    expect(second.status).toBe("queued");
    store.cancel(second.key);
    expect(store.getSnapshot().map((u) => u.name)).toEqual(["a"]);
    calls[0].finish({ ok: true });
    await tick();
    expect(calls).toHaveLength(1);
  });

  it("a queued upload can be removed", async () => {
    const { store } = rig();
    store.add([file("a"), file("b")]);
    await tick();
    store.remove(store.getSnapshot()[1].key);
    expect(store.getSnapshot().map((u) => u.name)).toEqual(["a"]);
  });

  it("a send that throws ends in a retryable error and later uploads still run", async () => {
    const seen: string[] = [];
    let n = 0;
    const store = new UploadStore({
      send: async (f) => {
        seen.push(f.name);
        if (n++ === 0) throw new Error("boom");
        return { ok: true };
      },
      maxBytes: () => 0,
      hasSession: () => true,
    });
    store.add([file("a"), file("b")]);
    await tick();
    await tick();
    const [a, b] = store.getSnapshot();
    expect(a.status).toBe("error");
    expect(a.retryable).toBe(true);
    expect(a.error).toBe("The connection dropped. Try again.");
    expect(b.status).toBe("done");
    expect(seen).toEqual(["a", "b"]);
    store.resend(a.key);
    await tick();
    expect(store.getSnapshot()[0].status).toBe("done");
  });
});
