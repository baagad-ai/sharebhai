import { useEffect, useRef, useState } from "react";
import { boardItems, deleteItems, pinItems } from "../api";
import type { PostResult } from "../../pc/api";
import { bulkDeleteCopy } from "../cards";
import { Button, Confirm, Icon, IconButton } from "../../ui";
import { BoardForm } from "./BoardForm";
import styles from "./BulkBar.module.css";

type Mode = "" | "board" | "delete";

export function BulkBar({ ids, boards, clear }: { ids: number[]; boards: string[]; clear: () => void }) {
  const [mode, setMode] = useState<Mode>("");
  const [name, setName] = useState("");
  const [error, setError] = useState("");
  const back = useRef<Mode | null>(null);
  const triggers = useRef<Record<"board" | "delete", HTMLButtonElement | null>>({ board: null, delete: null });
  useEffect(() => {
    if (mode === "" && back.current) triggers.current[back.current]?.focus();
    back.current = mode === "" ? null : mode;
  }, [mode]);
  const [busy, setBusy] = useState(false);
  const flight = useRef<Promise<void> | null>(null);
  const run = (send: () => Promise<PostResult>, then: () => void) => {
    if (flight.current) return flight.current;
    setBusy(true);
    setError("");
    const work = (async () => {
      const r = await send();
      if (r.ok) then();
      else setError(r.error);
    })().finally(() => {
      flight.current = null;
      setBusy(false);
    });
    flight.current = work;
    return work;
  };
  return (
    <div className={styles.bulk} data-ui="bulk">
      <div className={styles.bar} role="toolbar" aria-label="Selected items">
        <b className={styles.count}>{ids.length} selected</b>
        <span className={styles.acts}>
          <Button
            variant="glass"
            size="compact"
            icon={<Icon name="pin" size={16} />}
            busy={busy}
            onClick={() => void run(() => pinItems(ids, true), clear)}
          >
            Pin
          </Button>
          <Button
            ref={(el) => {
              triggers.current.board = el;
            }}
            variant="glass"
            size="compact"
            icon={<Icon name="board" size={16} />}
            onClick={() => setMode("board")}
          >
            Add to board
          </Button>
          <Button
            ref={(el) => {
              triggers.current.delete = el;
            }}
            variant="danger"
            size="compact"
            icon={<Icon name="trash" size={16} />}
            onClick={() => setMode("delete")}
          >
            Delete
          </Button>
          <IconButton label="Clear selection" size="compact" kind="quiet" onClick={clear}>
            <Icon name="x" size={16} />
          </IconButton>
        </span>
      </div>
      {mode === "board" && (
        <div className={`${styles.under} ${styles.form}`}>
          <BoardForm
            name={name}
            setName={setName}
            boards={boards}
            onSave={(n) =>
              void run(
                () => boardItems(ids, n),
                () => {
                  setMode("");
                  clear();
                },
              )
            }
            onBack={() => setMode("")}
          />
        </div>
      )}
      {mode === "delete" && (
        <div className={styles.under}>
          <Confirm
            inline
            {...bulkDeleteCopy(ids.length)}
            busy={busy}
            onSafe={() => setMode("")}
            onRisky={() => void run(() => deleteItems(ids), clear)}
          />
        </div>
      )}
      {error && (
        <p className={styles.error} role="alert">
          {error}
        </p>
      )}
    </div>
  );
}
