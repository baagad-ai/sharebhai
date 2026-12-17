import { useEffect, useState } from "react";
import { fetchState } from "./api";
import type { Transfer } from "../shared/size";
import type { PcState } from "./types";

const RECONNECT_MS = 2000;
const POLL_MS = 2000;

/**
 * Keeps the PC state fresh: the WebSocket pushes a full snapshot on every
 * change. While the socket is down it polls /pc/api/state and reconnects.
 */
export function useLiveState(): {
  state: PcState | null;
  live: boolean;
  /** Newest progress for each file that moved, by history id. */
  progress: Record<number, Transfer>;
} {
  const [state, setState] = useState<PcState | null>(null);
  const [progress, setProgress] = useState<Record<number, Transfer>>({});
  const [live, setLive] = useState(false);

  useEffect(() => {
    let closed = false;
    let ws: WebSocket | null = null;
    let reconnect: ReturnType<typeof setTimeout> | undefined;
    let poll: ReturnType<typeof setInterval> | undefined;

    const stopPolling = () => {
      clearInterval(poll);
      poll = undefined;
    };
    const startPolling = () => {
      if (poll) return;
      poll = setInterval(async () => {
        const s = await fetchState();
        if (s && !closed) setState(s);
      }, POLL_MS);
    };

    const connect = () => {
      ws = new WebSocket(`ws://${location.host}/pc/api/ws`);
      ws.onopen = () => {
        setLive(true);
        stopPolling();
      };
      ws.onmessage = (e: MessageEvent<string>) => {
        try {
          const m = JSON.parse(e.data) as { type: string; state: PcState; transfer: Transfer };
          if (m.type === "state") {
            setState(m.state);
            // A snapshot is the truth for what is moving; finished ones are dropped.
            setProgress((p) => {
              const live = new Set(m.state.transfers.map((t) => t.id));
              return Object.fromEntries(Object.entries(p).filter(([id]) => live.has(Number(id))));
            });
          } else if (m.type === "progress") {
            setProgress((p) => ({ ...p, [m.transfer.id]: m.transfer }));
          }
        } catch {
          /* ignore a malformed frame */
        }
      };
      ws.onclose = () => {
        if (closed) return;
        setLive(false);
        startPolling();
        reconnect = setTimeout(connect, RECONNECT_MS);
      };
    };

    connect();
    return () => {
      closed = true;
      clearTimeout(reconnect);
      stopPolling();
      ws?.close();
    };
  }, []);

  return { state, live, progress };
}
