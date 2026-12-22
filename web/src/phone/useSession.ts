import { useCallback, useEffect, useReducer, useRef, useState, useSyncExternalStore } from "react";
import { ProgressStore, type ProgressSource } from "../pc/progressStore";
import { mergeFeed, type FeedItem } from "../shared/feed";
import { claimHandoff, handoffFromHash } from "./secureApi";
import { deviceNameFromAgent, initialPairState, pairReducer, pollDelay, realModel, type ModelSource, type PairState } from "./pairing";
import type { Transfer } from "../shared/size";
import { clipReports, type ClipReport } from "./clips";
import { secureDoneFlag } from "./secureDoneFlag";
import { UploadStore, sendFileXhr, type Upload } from "./uploads";

const SESSION = "ps_session";
const REQUEST = "ps_request";
const MAX_BYTES = 1024 * 1024;

type ServerMessage =
  | { type: "ready"; device: { id: string; name: string }; maxFileBytes?: number }
  | { type: "name"; name: string }
  | { type: "progress"; transfer: Transfer }
  | { type: "history"; items: FeedItem[] }
  | { type: "item"; item: FeedItem }
  | { type: "secure" }
  | { type: "error"; status: number; error: string };

export interface Session {
  state: PairState;
  items: FeedItem[];
  progress: ProgressSource;
  uploads: Upload[];
  /** Send files to the PC, one after another. */
  sendFiles: (files: File[]) => void;
  cancelUpload: (key: number) => void;
  resendUpload: (key: number) => void;
  removeUpload: (key: number) => void;
  clearUploads: () => void;
  /** Ask the PC for a download address and start the browser's download. */
  download: (id: number) => Promise<string>;
  /** A short problem to show near the composer, or "". */
  problem: string;
  /** Returns true when the text was sent. */
  send: (text: string) => boolean;
  /** Tell the PC this phone copied a clip it sent. */
  reportCopied: (item: FeedItem) => void;
  /** Rises each time the PC asks this phone to secure itself. */
  secureAsk: number;
}

/** Same protocol as the old static/phone.js: pair by token, poll, then a WebSocket. */
export function useSession(): Session {
  const [state, dispatch] = useReducer(pairReducer, initialPairState);
  const [items, setItems] = useState<FeedItem[]>([]);
  const [problem, setProblem] = useState("");
  const [secureAsk, setSecureAsk] = useState(0);
  const socketRef = useRef<WebSocket | null>(null);
  const [progress] = useState(() => new ProgressStore());
  const maxBytes = useRef(0);
  const [store] = useState(
    () =>
      new UploadStore({
        maxBytes: () => maxBytes.current,
        hasSession: () => localStorage.getItem(SESSION) !== null,
        send: (file, hooks) => sendFileXhr(file, localStorage.getItem(SESSION) ?? "", hooks),
      }),
  );
  const uploads = useSyncExternalStore(store.subscribe, store.getSnapshot);

  useEffect(() => {
    let alive = true;
    let retry = 0;
    let retryTimer: ReturnType<typeof setTimeout> | undefined;

    const needScan = (reason?: string) => dispatch({ type: "need-scan", reason });

    function connect(token: string) {
      const scheme = location.protocol === "https:" ? "wss://" : "ws://";
      const ws = new WebSocket(`${scheme}${location.host}/api/ws`);
      socketRef.current = ws;
      dispatch({ type: "connecting" });
      ws.onopen = () => ws.send(JSON.stringify({ type: "auth", token }));
      ws.onmessage = (e: MessageEvent<string>) => {
        if (!alive) return;
        let m: ServerMessage;
        try {
          m = JSON.parse(e.data) as ServerMessage;
        } catch {
          return;
        }
        if (m.type === "ready") {
          retry = 0;
          maxBytes.current = m.maxFileBytes ?? 0;
          setProblem("");
          dispatch({ type: "ready", name: m.device.name });
          const agent = (navigator as Navigator & { userAgentData?: ModelSource }).userAgentData;
          void realModel(agent, window.isSecureContext).then((model) => {
            if (model && ws.readyState === WebSocket.OPEN) ws.send(JSON.stringify({ type: "model", model }));
          });
        } else if (m.type === "name") {
          dispatch({ type: "renamed", name: m.name });
        } else if (m.type === "history") {
          setItems((prev) => mergeFeed(prev, m.items));
          report(ws, clipReports(m.items, "synced"));
        } else if (m.type === "item") {
          setItems((prev) => mergeFeed(prev, [m.item]));
          report(ws, clipReports([m.item], "synced"));
        } else if (m.type === "progress") {
          progress.set(m.transfer);
        } else if (m.type === "secure") {
          setSecureAsk((n) => n + 1);
        } else if (m.type === "error") {
          setProblem(m.error);
        }
      };
      ws.onclose = (e: CloseEvent) => {
        if (socketRef.current === ws) socketRef.current = null;
        if (!alive) return;
        if (e.code === 4401) {
          localStorage.removeItem(SESSION);
          void start();
          return;
        }
        dispatch({ type: "dropped" });
        const wait = Math.min(1000 * 2 ** retry++, 10000);
        retryTimer = setTimeout(() => {
          if (alive && localStorage.getItem(SESSION) === token) connect(token);
        }, wait);
      };
    }

    async function poll(id: string, code: string) {
      dispatch({ type: "waiting", code });
      let attempt = 0;
      while (alive) {
        if (document.visibilityState === "hidden") {
          await new Promise<void>((r) => document.addEventListener("visibilitychange", () => r(), { once: true }));
          attempt = 0;
        }
        await new Promise((r) => setTimeout(r, pollDelay(attempt++)));
        if (!alive) return;
        let r: Response;
        try {
          r = await fetch(`/api/pair/${encodeURIComponent(id)}`);
        } catch {
          continue;
        }
        if (r.status === 404) {
          localStorage.removeItem(REQUEST);
          return needScan("That request is gone. Scan the code again.");
        }
        if (!r.ok) continue;
        const j = (await r.json()) as { state: string; sessionToken?: string };
        if (j.state === "pending") continue;
        localStorage.removeItem(REQUEST);
        if (j.state === "approved" && j.sessionToken) {
          localStorage.setItem(SESSION, j.sessionToken);
          return connect(j.sessionToken);
        }
        if (j.state === "approved") return needScan("Approved, but this phone missed the key. Scan the code again.");
        if (j.state === "denied") return needScan("The PC owner said no. Scan the code again to retry.");
        return needScan("The request expired. Scan the code again.");
      }
    }

    async function start() {
      // Arriving on the https address from the secure flow: swap the one-time
      // code for this same device's session key.
      const code = handoffFromHash(location.hash);
      if (code) {
        history.replaceState(null, "", location.pathname);
        const r = await claimHandoff(code);
        if (!r.ok) {
          localStorage.removeItem(SESSION);
          return needScan(`${r.error}. Open the secure address again from your phone's sharebhai page.`);
        }
        localStorage.setItem(SESSION, r.sessionToken);
        secureDoneFlag.mark();
        return connect(r.sessionToken);
      }
      const stored = localStorage.getItem(SESSION);
      if (stored) return connect(stored);
      const m = /[#&]t=([^&]+)/.exec(location.hash);
      if (m) {
        const token = decodeURIComponent(m[1]);
        history.replaceState(null, "", location.pathname);
        localStorage.removeItem(REQUEST);
        dispatch({ type: "requesting" });
        let r: Response;
        try {
          r = await fetch("/api/pair", {
            method: "POST",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({ token, deviceName: deviceNameFromAgent(navigator.userAgent) }),
          });
        } catch {
          return needScan("Could not reach your PC. Check that both are on the same Wi-Fi, then scan again.");
        }
        if (!r.ok) return needScan(`${await r.text()}. Scan the code again.`);
        const j = (await r.json()) as { requestId: string; code: string };
        localStorage.setItem(REQUEST, JSON.stringify({ id: j.requestId, code: j.code }));
        return poll(j.requestId, j.code);
      }
      const pending = localStorage.getItem(REQUEST);
      if (pending) {
        try {
          const p = JSON.parse(pending) as { id: string; code: string };
          return poll(p.id, p.code);
        } catch {
          localStorage.removeItem(REQUEST);
        }
      }
      needScan();
    }

    void start();
    return () => {
      alive = false;
      clearTimeout(retryTimer);
      const ws = socketRef.current;
      socketRef.current = null;
      ws?.close();
    };
  }, [progress]);

  const send = useCallback((text: string): boolean => {
    const ws = socketRef.current;
    if (!text.trim() || !ws || ws.readyState !== WebSocket.OPEN) return false;
    if (new Blob([text]).size > MAX_BYTES) {
      setProblem("That text is over 1 MB");
      return false;
    }
    setProblem("");
    ws.send(JSON.stringify({ type: "text", text }));
    return true;
  }, []);

  const sendFiles = useCallback((files: File[]) => store.add(files), [store]);
  const cancelUpload = useCallback((key: number) => store.cancel(key), [store]);
  const resendUpload = useCallback((key: number) => store.resend(key), [store]);
  const removeUpload = useCallback((key: number) => store.remove(key), [store]);
  const clearUploads = useCallback(() => store.clearFinished(), [store]);

  const download = useCallback(async (id: number): Promise<string> => {
    const session = localStorage.getItem(SESSION);
    if (!session) return "Not connected. Scan the code on your PC to pair this phone.";
    let r: Response;
    try {
      r = await fetch(`/api/files/${id}/ticket`, { method: "POST", headers: { Authorization: `Bearer ${session}` } });
    } catch {
      return "Could not reach your PC. Check it is on and on this Wi-Fi, then try again.";
    }
    if (!r.ok) return "That file is no longer available";
    const { url } = (await r.json()) as { url: string };
    // The browser's own downloader takes over: it shows progress and can resume.
    const a = document.createElement("a");
    a.href = url;
    a.download = "";
    document.body.append(a);
    a.click();
    a.remove();
    return "";
  }, []);

  const reportCopied = useCallback((item: FeedItem) => {
    const ws = socketRef.current;
    if (ws) report(ws, clipReports([item], "copied"));
  }, []);

  return { state, items, progress, uploads, sendFiles, cancelUpload, resendUpload, removeUpload, clearUploads, download, problem, send, reportCopied, secureAsk };
}

function report(ws: WebSocket, reports: ClipReport[]) {
  if (ws.readyState !== WebSocket.OPEN) return;
  for (const r of reports) ws.send(JSON.stringify(r));
}
