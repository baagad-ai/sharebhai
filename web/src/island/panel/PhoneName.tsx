import { useEffect, useRef, useState } from "react";
import { renameDevice } from "../../pc/api";
import type { PairedDevice } from "../../pc/types";
import { MAX_DEVICE_NAME, nameEdit } from "../state";
import { Button, Field, Icon } from "../../ui";
import aside from "./Aside.module.css";
import styles from "./Phones.module.css";

export function PhoneName({ d, onEditing }: { d: PairedDevice; onEditing: (editing: boolean) => void }) {
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState(d.name);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const input = useRef<HTMLInputElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const wasEditing = useRef(false);
  useEffect(() => {
    setEditing(false);
    setError("");
  }, [d.id]);
  useEffect(() => {
    onEditing(editing);
    if (editing) {
      input.current?.focus();
      input.current?.select();
    } else if (wasEditing.current) {
      trigger.current?.focus();
    }
    wasEditing.current = editing;
  }, [editing, onEditing]);
  const begin = () => {
    setDraft(d.name);
    setError("");
    setEditing(true);
  };
  const cancel = () => {
    setError("");
    setEditing(false);
  };
  const save = async () => {
    if (busy) return;
    const edit = nameEdit(d.name, draft);
    if (edit.kind === "empty") {
      setError("Type a name first, up to 64 characters. Or choose Cancel to keep the old one.");
      return;
    }
    if (edit.kind === "same") {
      cancel();
      return;
    }
    setBusy(true);
    setError("");
    const r = await renameDevice(d.id, edit.name);
    setBusy(false);
    if (r.ok) setEditing(false);
    else setError(`${r.error} Try Save again, or choose Cancel.`);
  };
  if (!editing) {
    return (
      <div className={styles.nameRow}>
        <h2 className={aside.title}>{d.name}</h2>
        <Button ref={trigger} variant="quiet" size="compact" icon={<Icon name="edit" size={16} />} aria-label={`Rename ${d.name}`} onClick={begin}>
          Rename
        </Button>
      </div>
    );
  }
  return (
    <form
      className={styles.rename}
      onSubmit={(e) => {
        e.preventDefault();
        void save();
      }}
      onKeyDown={(e) => {
        if (e.key === "Escape") {
          e.preventDefault();
          e.stopPropagation();
          cancel();
        }
      }}
    >
      <Field
        ref={input}
        label="Name this phone"
        value={draft}
        maxLength={MAX_DEVICE_NAME}
        autoComplete="off"
        error={error || undefined}
        errorIcon={<Icon name="alert" size={16} />}
        onChange={(e) => setDraft(e.target.value)}
      />
      <div className={aside.row}>
        <Button type="submit" variant="primary" size="compact" busy={busy}>
          {busy ? "Saving" : "Save"}
        </Button>
        <Button variant="quiet" size="compact" disabled={busy} onClick={cancel}>
          Cancel
        </Button>
      </div>
    </form>
  );
}
