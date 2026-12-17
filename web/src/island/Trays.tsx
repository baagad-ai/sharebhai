import { useEffect, useRef, useState } from "react";
import type { PostResult } from "../pc/api";
import type { BhaiEnergy, PairedDevice, PcState } from "../pc/types";
import { Bhai, BHAI_LABEL, Button, Chip, Icon, TargetList, applyEnergy, type Target } from "../ui";
import { dropTargets, pickHeading, pickTargets, type DropTarget } from "./state";
import styles from "./Trays.module.css";
import { middleEllipsis } from "./peekText";
import { DROP_HINT, PICK_HINT, draggedLabel, firstHot, pickErrors, targetLook } from "./trayLogic";
import { useReducedMotion } from "./useReducedMotion";

function toTargets(list: DropTarget[], devices: PairedDevice[]): Target[] {
  return list.map((t) => {
    const look = targetLook(t.id, devices);
    return { id: t.id, title: t.title, sub: t.line, icon: <Icon name={look.icon} size={20} />, tone: look.tone };
  });
}

function Face({ state, energy, showBhai }: { state: "glance" | "sleepy"; energy: BhaiEnergy; showBhai: boolean }) {
  const reduced = useReducedMotion();
  if (!showBhai) return null;
  const shown = applyEnergy(state, energy, reduced);
  return <Bhai state={shown} size={40} label={BHAI_LABEL[shown]} />;
}

export interface DropViewProps {
  devices: PairedDevice[];
  hot: string | null;
  files?: { name: string; more: number } | null;
  showBhai?: boolean;
  energy?: BhaiEnergy;
}

export function DropView({ devices, hot, files = null, showBhai = true, energy = "calm" }: DropViewProps) {
  const dragged = draggedLabel(files);
  return (
    <div className={styles.tray} data-ui="tray" role="region" aria-label="Drop files to send">
      <div className={styles.head}>
        <Face state="glance" energy={energy} showBhai={showBhai} />
        <b className={styles.title}>Drop to send</b>
        {dragged && (
          <span className={styles.file} data-ui="dragged-file">
            <Icon name="file" size={16} />
            <span className={styles.name}>{dragged.name}</span>
            {dragged.more > 0 && <Chip tone="neutral">+{dragged.more}</Chip>}
          </span>
        )}
        <span className={styles.hint}>{DROP_HINT}</span>
      </div>
      <TargetList label="Send to" layout="row" mode="passive" targets={toTargets(dropTargets(devices), devices)} hot={hot} />
    </div>
  );
}

export interface PickViewProps {
  pick: NonNullable<PcState["pick"]>;
  devices: PairedDevice[];
  onChoose: (id: string) => Promise<PostResult>;
  onCancel: () => void;
  showBhai?: boolean;
  energy?: BhaiEnergy;
}

export function PickView({ pick, devices, onChoose, onCancel, showBhai = true, energy = "calm" }: PickViewProps) {
  const list = pickTargets(devices);
  const root = useRef<HTMLDivElement>(null);
  const [failure, setFailure] = useState("");
  const [busy, setBusy] = useState(false);
  const working = useRef(false);
  const lines = pickErrors(pick.errors, list);
  if (failure && !lines.includes(failure)) lines.push(failure);

  useEffect(() => {
    const focusActive = () => {
      const box = root.current;
      if (box && !box.contains(document.activeElement)) box.querySelector<HTMLElement>('[role="option"][tabindex="0"]')?.focus();
    };
    focusActive();
    window.addEventListener("focus", focusActive);
    return () => window.removeEventListener("focus", focusActive);
  }, []);

  const choose = async (id: string) => {
    if (working.current) return;
    working.current = true;
    setBusy(true);
    setFailure("");
    const r = await onChoose(id);
    working.current = false;
    setBusy(false);
    if (!r.ok) setFailure(r.error);
  };
  const heading = pickHeading(pick);
  const shown = pickHeading({ ...pick, name: middleEllipsis(pick.name, 44) });
  const folders = pick.folders > 0 ? `${pick.folders === 1 ? "1 folder" : `${pick.folders} folders`} skipped. Only files can be sent.` : "";
  return (
    <div ref={root} className={styles.tray} data-ui="tray" role="dialog" aria-label={heading}>
      <div className={styles.head}>
        <Face state={devices.length === 0 ? "sleepy" : "glance"} energy={energy} showBhai={showBhai} />
        <div className={styles.who}>
          <b className={styles.title} title={heading}>
            {shown}
          </b>
          {folders && <span className={styles.sub}>{folders}</span>}
        </div>
        <span className={styles.cancel}>
          <Button variant="quiet" onClick={onCancel}>
            Cancel · Esc
          </Button>
        </span>
      </div>
      <TargetList
        label={heading}
        layout="row"
        mode="choose"
        targets={toTargets(list, devices)}
        hot={firstHot(list, devices)}
        busy={busy}
        onChoose={choose}
        onCancel={onCancel}
      />
      {lines.map((line) => (
        <div key={line} className={styles.error} role="alert">
          <Icon name="alert" size={16} />
          {line}
        </div>
      ))}
      <p className={styles.footer}>{PICK_HINT}</p>
    </div>
  );
}
