import { useEffect, useRef, useState } from "react";
import { copyText } from "../../pc/clipboard";
import { fetchSecure } from "../../pc/api";

export function useCopy(text: string) {
  const [done, setDone] = useState<"idle" | "ok" | "fail">("idle");
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  useEffect(() => () => clearTimeout(timer.current), []);
  const copy = async () => {
    const ok = await copyText(text);
    setDone(ok ? "ok" : "fail");
    clearTimeout(timer.current);
    timer.current = setTimeout(() => setDone("idle"), ok ? 1400 : 4000);
  };
  return { copied: done === "ok", failed: done === "fail", copy };
}

export function useFingerprint(): string | null {
  const [short, setShort] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    void fetchSecure().then((s) => live && setShort(s?.fingerprintShort ?? null));
    return () => {
      live = false;
    };
  }, []);
  return short;
}
