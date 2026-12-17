import { useCallback, useEffect, useRef, useState } from "react";
import { checkTrust } from "./secureFlow";

export type Trust = "unknown" | "yes" | "no";

export function useTrust(httpsUrl: string | undefined, active: boolean, startedAway: boolean) {
  const [trust, setTrust] = useState<Trust>("unknown");
  const [checking, setChecking] = useState(false);
  const [returned, setReturned] = useState(startedAway);
  const inflight = useRef(false);

  const recheck = useCallback(async () => {
    if (!httpsUrl || inflight.current) return;
    inflight.current = true;
    setChecking(true);
    const ok = await checkTrust(httpsUrl);
    inflight.current = false;
    setChecking(false);
    setTrust(ok ? "yes" : "no");
  }, [httpsUrl]);

  useEffect(() => {
    if (!active) return;
    void recheck();
    const back = () => {
      if (document.visibilityState === "hidden") return;
      setReturned(true);
      void recheck();
    };
    document.addEventListener("visibilitychange", back);
    window.addEventListener("pageshow", back);
    window.addEventListener("focus", back);
    return () => {
      document.removeEventListener("visibilitychange", back);
      window.removeEventListener("pageshow", back);
      window.removeEventListener("focus", back);
    };
  }, [active, recheck]);

  return { trust, checking, returned, recheck };
}
