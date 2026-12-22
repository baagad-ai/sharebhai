import { useCallback, useEffect, useRef, useState } from "react";
import type { FeedItem } from "../shared/feed";

const PREF = "ps_autoread";
const LAST = "ps_autoread_last";

export type AutoPref = "on" | "off" | null;

export function autoReadAvailable(ua: string, secure: boolean, canRead: boolean): boolean {
  return /Android/i.test(ua) && secure && canRead;
}

export function shouldSend(text: string, hash: string, last: string | null, fromPc: ReadonlySet<string>): boolean {
  return text.trim() !== "" && hash !== last && !fromPc.has(hash);
}

async function digest(text: string): Promise<string> {
  const bytes = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(text));
  return Array.from(new Uint8Array(bytes), (b) => b.toString(16).padStart(2, "0")).join("");
}

async function digestOf(cache: Map<number, string>, item: FeedItem): Promise<string> {
  const known = cache.get(item.id);
  if (known) return known;
  const hash = await digest(item.text);
  cache.set(item.id, hash);
  return hash;
}

async function readOnce(
  baselineOnly: boolean,
  items: FeedItem[],
  digests: Map<number, string>,
  send: (text: string) => boolean,
  setBlocked: (b: boolean) => void,
): Promise<boolean> {
  let text: string;
  try {
    text = await navigator.clipboard.readText();
  } catch {
    setBlocked(true);
    return false;
  }
  setBlocked(false);
  const hash = await digest(text);
  if (baselineOnly) {
    localStorage.setItem(LAST, hash);
    return true;
  }
  const fromPc = new Set(
    await Promise.all(
      items
        .filter((i) => i.direction === "pc->phone" && !i.file)
        .slice(-20)
        .map((i) => digestOf(digests, i)),
    ),
  );
  if (shouldSend(text, hash, localStorage.getItem(LAST), fromPc) && send(text)) {
    localStorage.setItem(LAST, hash);
  }
  return true;
}

export interface AutoRead {
  available: boolean;
  pref: AutoPref;
  blocked: boolean;
  allow: () => void;
  setOn: (on: boolean) => void;
}

export function useAutoRead(items: FeedItem[], connected: boolean, send: (text: string) => boolean): AutoRead {
  const available = autoReadAvailable(
    navigator.userAgent,
    location.protocol === "https:",
    typeof navigator.clipboard?.readText === "function",
  );
  const [pref, setPref] = useState<AutoPref>(() => {
    const v = localStorage.getItem(PREF);
    return v === "on" || v === "off" ? v : null;
  });
  const [blocked, setBlocked] = useState(false);
  const itemsRef = useRef(items);
  itemsRef.current = items;
  const sendRef = useRef(send);
  sendRef.current = send;

  const digests = useRef(new Map<number, string>());
  const busy = useRef(false);
  const read = useCallback(async (baselineOnly: boolean): Promise<boolean> => {
    if (busy.current) return false;
    busy.current = true;
    try {
      return await readOnce(baselineOnly, itemsRef.current, digests.current, sendRef.current, setBlocked);
    } finally {
      busy.current = false;
    }
  }, []);

  useEffect(() => {
    if (!available || pref !== "on" || !connected) return;
    const check = () => {
      if (document.visibilityState === "visible" && document.hasFocus()) void read(false);
    };
    check();
    window.addEventListener("focus", check);
    document.addEventListener("visibilitychange", check);
    return () => {
      window.removeEventListener("focus", check);
      document.removeEventListener("visibilitychange", check);
    };
  }, [available, pref, connected, read]);

  const setOn = useCallback((on: boolean) => {
    const v = on ? "on" : "off";
    localStorage.setItem(PREF, v);
    setPref(v);
  }, []);

  const allow = useCallback(() => {
    void read(true).then((ok) => ok && setOn(true));
  }, [read, setOn]);

  return { available, pref, blocked, allow, setOn };
}
