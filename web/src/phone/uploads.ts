import { percent, uploadProblem } from "../shared/size";
import { canRetryUpload, type UploadFailure } from "./logic";

export type UploadStatus = "queued" | "sending" | "done" | "error";

export interface Upload {
  key: number;
  name: string;
  size: number;
  file: File;
  status: UploadStatus;
  sent: number;
  error?: string;
  retryable?: boolean;
}

export type SendResult = { ok: true } | { ok: false; cancelled: true } | { ok: false; failure: UploadFailure; message: string };

export interface SendHooks {
  onProgress: (loaded: number, total: number) => void;
  signal: AbortSignal;
}

export type SendFile = (file: File, hooks: SendHooks) => Promise<SendResult>;

const REFUSED = "The PC refused the file. Try again, or try a smaller file.";
const DROPPED = "The connection dropped. Try again.";
const NOT_CONNECTED = "Not connected. Scan the code on your PC to pair this phone.";

export function uploadPercent(u: Pick<Upload, "sent" | "size">): number {
  return percent(u.sent, u.size);
}

export function sendFileXhr(file: File, session: string, hooks: SendHooks, Xhr: typeof XMLHttpRequest = XMLHttpRequest): Promise<SendResult> {
  return new Promise((resolve) => {
    const xhr = new Xhr();
    xhr.open("PUT", `/api/upload?name=${encodeURIComponent(file.name)}`);
    xhr.setRequestHeader("Authorization", `Bearer ${session}`);
    xhr.upload.onprogress = (e) => {
      if (e.lengthComputable) hooks.onProgress(e.loaded, e.total);
    };
    xhr.onload = () => {
      if (xhr.status >= 200 && xhr.status < 300) return resolve({ ok: true });
      resolve({ ok: false, failure: { kind: "http", status: xhr.status }, message: xhr.responseText || REFUSED });
    };
    xhr.onerror = () => resolve({ ok: false, failure: { kind: "network" }, message: DROPPED });
    xhr.onabort = () => resolve({ ok: false, cancelled: true });
    if (hooks.signal.aborted) return resolve({ ok: false, cancelled: true });
    hooks.signal.addEventListener("abort", () => xhr.abort(), { once: true });
    xhr.send(file);
  });
}

export const MAX_PARALLEL_UPLOADS = 3;
export const LARGE_UPLOAD_BYTES = 8 * 1024 * 1024;

export interface UploadStoreOptions {
  send: SendFile;
  maxBytes: () => number;
  hasSession: () => boolean;
}

export class UploadStore {
  private list: Upload[] = [];
  private listeners = new Set<() => void>();
  private aborts = new Map<number, AbortController>();
  private next = 1;

  constructor(private readonly opts: UploadStoreOptions) {}

  subscribe = (fn: () => void): (() => void) => {
    this.listeners.add(fn);
    return () => this.listeners.delete(fn);
  };

  getSnapshot = (): Upload[] => this.list;

  add(files: File[]): void {
    for (const file of files) {
      const key = this.next++;
      const upload: Upload = { key, name: file.name, size: file.size, file, status: "queued", sent: 0 };
      const why = uploadProblem(file.size, this.opts.maxBytes());
      if (why) {
        this.list = [...this.list, { ...upload, status: "error", error: why, retryable: canRetryUpload({ kind: "local" }) }];
      } else if (!this.opts.hasSession()) {
        this.list = [...this.list, { ...upload, status: "error", error: NOT_CONNECTED, retryable: canRetryUpload({ kind: "local" }) }];
      } else {
        this.list = [...this.list, upload];
      }
    }
    this.emit();
    this.pump();
  }

  resend(key: number): void {
    const u = this.list.find((x) => x.key === key);
    if (!u || u.status !== "error" || !u.retryable) return;
    this.patch(key, { status: "queued", sent: 0, error: undefined, retryable: undefined });
    this.pump();
  }

  cancel(key: number): void {
    const running = this.aborts.get(key);
    if (running) return running.abort();
    this.remove(key);
  }

  remove(key: number): void {
    this.list = this.list.filter((u) => u.key !== key || u.status === "sending");
    this.emit();
  }

  clearFinished(): void {
    this.list = this.list.filter((u) => u.status === "sending" || u.status === "queued");
    this.emit();
  }

  private pump(): void {
    while (this.aborts.size < MAX_PARALLEL_UPLOADS) {
      const largeRunning = this.list.some((u) => this.aborts.has(u.key) && u.size >= LARGE_UPLOAD_BYTES);
      const next = this.list.find(
        (u) => u.status === "queued" && !this.aborts.has(u.key) && (u.size < LARGE_UPLOAD_BYTES || !largeRunning),
      );
      if (!next) return;
      void this.run(next.key);
    }
  }

  private async run(key: number): Promise<void> {
    const u = this.list.find((x) => x.key === key);
    if (!u || u.status !== "queued") return;
    const ctl = new AbortController();
    this.aborts.set(key, ctl);
    this.patch(key, { status: "sending", sent: 0 });
    let result: SendResult;
    try {
      result = await this.opts.send(u.file, {
        signal: ctl.signal,
        onProgress: (loaded, total) => this.progress(key, u.size, total > 0 ? Math.round((loaded / total) * u.size) : 0),
      });
    } catch {
      result = { ok: false, failure: { kind: "network" }, message: DROPPED };
    } finally {
      this.aborts.delete(key);
    }
    if (result.ok) this.patch(key, { status: "done", sent: u.size });
    else if ("cancelled" in result) {
      this.list = this.list.filter((x) => x.key !== key);
      this.emit();
    } else this.patch(key, { status: "error", error: result.message, retryable: canRetryUpload(result.failure) });
    this.pump();
  }

  private progress(key: number, size: number, sent: number): void {
    const cur = this.list.find((x) => x.key === key);
    if (!cur || percent(cur.sent, size) === percent(sent, size)) return;
    this.patch(key, { sent });
  }

  private patch(key: number, p: Partial<Upload>): void {
    this.list = this.list.map((x) => (x.key === key ? { ...x, ...p } : x));
    this.emit();
  }

  private emit(): void {
    for (const fn of this.listeners) fn();
  }
}
