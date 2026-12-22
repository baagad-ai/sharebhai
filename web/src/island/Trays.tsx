import { useEffect, useRef, useState } from "react";
import type { PostResult } from "../pc/api";
import type { BhaiEnergy, PairedDevice, PcState } from "../pc/types";
import { Bhai, BHAI_LABEL, Button, Chip, Icon, TargetList, type Target } from "../ui";
import type { BhaiState } from "../ui/bhai";
import { dropView, pickView, type DropModel, type PickModel, type TargetModel } from "./surfaceViews";
import styles from "./Trays.module.css";
import { useReducedMotion } from "./useReducedMotion";

function toTargets(list: TargetModel[]): Target[] {
  return list.map((t) => ({ id: t.id, title: t.title, sub: t.sub, icon: <Icon name={t.icon} size={20} />, tone: t.tone }));
}

function usePublish<T>(model: T, publish: ((model: T) => void) | undefined) {
  const key = publish ? JSON.stringify(model) : "";
  useEffect(() => {
    if (publish) publish(model);
  }, [key]);
}

function Face({ state }: { state?: BhaiState }) {
  if (!state) return null;
  return <Bhai state={state} size={40} label={BHAI_LABEL[state]} />;
}

export interface DropViewProps {
  devices: PairedDevice[];
  hot: string | null;
  files?: { name: string; more: number } | null;
  showBhai?: boolean;
  energy?: BhaiEnergy;
  onModel?: (model: DropModel) => void;
}

export function DropView({ devices, hot, files = null, showBhai = true, energy = "calm", onModel }: DropViewProps) {
  const reducedMotion = useReducedMotion();
  const model = dropView(devices, hot, files, { showBhai, energy, reducedMotion });
  usePublish(model, onModel);
  const dragged = model.chip;
  return (
    <div className={styles.tray} data-ui="tray" role="region" aria-label="Drop files to send">
      <div className={styles.head}>
        <Face state={model.face} />
        <b className={styles.title}>{model.title}</b>
        {dragged && (
          <span className={styles.file} data-ui="dragged-file">
            <Icon name="file" size={16} />
            <span className={styles.name}>{dragged.name}</span>
            {dragged.more > 0 && <Chip tone="neutral">+{dragged.more}</Chip>}
          </span>
        )}
        <span className={styles.hint}>{model.hint}</span>
      </div>
      <TargetList label="Send to" layout="row" mode="passive" targets={toTargets(model.targets)} hot={hot} />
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
  onModel?: (model: PickModel) => void;
}

export function PickView({ pick, devices, onChoose, onCancel, showBhai = true, energy = "calm", onModel }: PickViewProps) {
  const root = useRef<HTMLDivElement>(null);
  const [failure, setFailure] = useState("");
  const [busy, setBusy] = useState(false);
  const working = useRef(false);
  const reducedMotion = useReducedMotion();
  const model = pickView(pick, devices, failure, busy, { showBhai, energy, reducedMotion });
  usePublish(model, onModel);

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
  return (
    <div ref={root} className={styles.tray} data-ui="tray" role="dialog" aria-label={model.heading}>
      <div className={styles.head}>
        <Face state={model.face} />
        <div className={styles.who}>
          <b className={styles.title} title={model.heading}>
            {model.shownHeading}
          </b>
          {model.skipped && <span className={styles.sub}>{model.skipped}</span>}
        </div>
        <span className={styles.cancel}>
          <Button variant={model.cancel.variant} onClick={onCancel}>
            {model.cancel.label}
          </Button>
        </span>
      </div>
      <TargetList
        label={model.heading}
        layout="row"
        mode="choose"
        targets={toTargets(model.targets)}
        hot={model.hot}
        busy={busy}
        onChoose={choose}
        onCancel={onCancel}
      />
      {model.errors.map((line) => (
        <div key={line} className={styles.error} role="alert">
          <Icon name="alert" size={16} />
          {line}
        </div>
      ))}
      <p className={styles.footer}>{model.hint}</p>
    </div>
  );
}
