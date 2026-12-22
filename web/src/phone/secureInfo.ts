import { useEffect, useState } from "react";
import { loadSecureInfo, type SecureInfo } from "./secureApi";

export interface SecureState {
  info: SecureInfo | null;
  why: string;
}

export function useSecureInfo(connected: boolean): SecureState {
  const [state, setState] = useState<SecureState>({ info: null, why: "" });
  const onHttps = location.protocol === "https:";
  useEffect(() => {
    if (onHttps || !connected) return;
    void loadSecureInfo().then((r) => setState(r.ok ? { info: r.info, why: "" } : { info: null, why: r.error }));
  }, [onHttps, connected]);
  return state;
}
