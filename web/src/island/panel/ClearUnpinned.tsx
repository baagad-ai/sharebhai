import { useEffect, useRef, useState } from "react";
import { clearUnpinned } from "../api";
import { clearConfirm, clearCopy } from "../state";
import type { History } from "../common";
import { Button, Confirm, Icon } from "../../ui";
import aside from "./Aside.module.css";

export function ClearUnpinned({ counts }: { counts: History["counts"] }) {
  const [asking, setAsking] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const trigger = useRef<HTMLButtonElement>(null);
  const was = useRef(false);
  useEffect(() => {
    if (!asking && was.current) trigger.current?.focus();
    was.current = asking;
  }, [asking]);
  const c = clearConfirm(counts);
  if (!c.canClear) return <p className={aside.soft}>{c.message}</p>;
  if (!asking) {
    return (
      <div className={aside.row}>
        <Button ref={trigger} variant="danger" size="compact" icon={<Icon name="trash" size={16} />} onClick={() => setAsking(true)}>
          Clear unpinned items
        </Button>
      </div>
    );
  }
  const run = async () => {
    if (busy) return;
    setBusy(true);
    const r = await clearUnpinned();
    setBusy(false);
    if (r.ok) setAsking(false);
    else setError(r.error);
  };
  return (
    <div className={aside.confirmBox}>
      <Confirm {...clearCopy(counts)} busy={busy} onSafe={() => setAsking(false)} onRisky={() => void run()} />
      {error && (
        <p className={aside.error} role="alert">
          {error}
        </p>
      )}
    </div>
  );
}
