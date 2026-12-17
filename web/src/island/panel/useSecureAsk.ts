import { useState } from "react";
import type { PostResult } from "../../pc/api";

export type AskToSecure = (id: string) => Promise<PostResult>;

export function useSecureAsk(id: string, onAskToSecure: AskToSecure) {
  const [ask, setAsk] = useState<{ busy: boolean; sent: boolean; error: string }>({ busy: false, sent: false, error: "" });
  const start = async () => {
    if (ask.busy) return;
    setAsk({ busy: true, sent: false, error: "" });
    const r = await onAskToSecure(id);
    setAsk({ busy: false, sent: r.ok, error: r.ok ? "" : r.error });
  };
  return { ask, start };
}
