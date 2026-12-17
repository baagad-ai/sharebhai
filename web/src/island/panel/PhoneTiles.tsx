import { useContext } from "react";
import type { PairedDevice } from "../../pc/types";
import { deviceModel } from "../state";
import { BhaiFace } from "../BhaiFace";
import { FilesContext } from "../common";
import { Icon, PresenceDot } from "../../ui";
import styles from "./Phones.module.css";

export function PhoneBody({ d, big = false, compact = false }: { d?: PairedDevice; big?: boolean; compact?: boolean }) {
  const ctx = useContext(FilesContext);
  return (
    <span
      className={styles.phone}
      aria-hidden="true"
      data-on={d?.connected || undefined}
      data-big={big || undefined}
      data-compact={compact || undefined}
      data-tablet={d && deviceModel(d.name) === "tablet" ? true : undefined}
      data-ghost={!d || undefined}
    >
      {d ? (
        <BhaiFace state={d.connected ? "rest" : "sleepy"} size={big && !compact ? 64 : compact ? 50 : 38} energy={ctx.energy} show={ctx.showBhai} />
      ) : (
        <Icon name="plus" size={24} />
      )}
    </span>
  );
}

export function PhoneStates({ d }: { d: PairedDevice }) {
  return (
    <>
      <span className={styles.st}>
        <PresenceDot state={d.connected ? "here" : "away"} />
        {d.connected ? "Here now" : "Away"}
      </span>
      <span className={styles.st}>
        <span className={d.secure ? styles.ok : styles.amber}>
          <Icon name={d.secure ? "lock" : "unlock"} size={16} />
        </span>
        {d.secure ? "Secured" : "Not secured"}
      </span>
    </>
  );
}

export function PhoneTile({ d, picked, onPick }: { d: PairedDevice; picked: boolean; onPick: () => void }) {
  return (
    <button type="button" className={styles.tile} aria-pressed={picked} onClick={onPick}>
      <PhoneBody d={d} />
      <b className={styles.name}>{d.name}</b>
      <PhoneStates d={d} />
    </button>
  );
}

export function AddPhoneTile({ onAdd, picked }: { onAdd: () => void; picked: boolean }) {
  return (
    <button type="button" className={styles.tile} data-add data-picked={picked || undefined} onClick={onAdd}>
      <PhoneBody />
      <b className={styles.name}>Add a phone</b>
      <span className={styles.st}>Scan a code with its camera</span>
    </button>
  );
}
