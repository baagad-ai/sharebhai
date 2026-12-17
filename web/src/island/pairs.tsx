import { useState } from "react";
import { approve, deny, type PostResult } from "../pc/api";
import type { PendingRequest } from "../pc/types";
import { DeviceIcon } from "./common";

export function PairButtons({ request }: { request: PendingRequest }) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const decide = async (action: (id: string) => Promise<PostResult>) => {
    setBusy(true);
    const r = await action(request.id);
    if (!r.ok) {
      setBusy(false);
      setError(r.error);
    }
  };
  return (
    <>
      {error && <span className="err" role="alert">{error}</span>}
      <button type="button" className="btn solid" disabled={busy} onClick={() => decide(approve)}>
        Allow
      </button>
      <button type="button" className="btn" disabled={busy} onClick={() => decide(deny)}>
        Deny
      </button>
    </>
  );
}

export function PairRows({ pending }: { pending: PendingRequest[] }) {
  if (pending.length === 0) return null;
  return (
    <ul className="pairs" aria-label="Devices asking to connect">
      {pending.map((p) => (
        <li key={p.id}>
          <DeviceIcon />
          <span className="pair-name">
            <b>{p.deviceName}</b> wants to connect · code <span className="mono">{p.code}</span>
          </span>
          <PairButtons request={p} />
        </li>
      ))}
    </ul>
  );
}
