import { Fragment, useEffect, useRef, useState } from "react";
import { updateSettings, type PostResult } from "../../pc/api";
import type { BhaiEnergy, PcState, RotatingLine } from "../../pc/types";
import { fetchFirewall, forgetPublicNetworks, openLan, pickReceiveDir } from "../api";
import { PublicFixView, usePublicFix } from "../PublicFix";
import { isPublicBlocked } from "../publicBlock";
import {
  FILE_LIMITS,
  RETENTION_COUNTS,
  RETENTION_DAYS,
  presetOptions,
  retentionSentence,
  type PresetSet
} from "../state";
import { lastWriteWins, singleFlight } from "../singleFlight";
import { Button, Chip, Icon, LinkButton, Segmented, Switch } from "../../ui";
import { Banner } from "./Banner";
import { ClearUnpinned } from "./ClearUnpinned";
import {
  ENERGY_OPTIONS,
  PUBLIC_SHARING_LINE,
  ROTATING_OPTIONS,
  energyPatch,
  isEnergy,
  offersPublicChoice,
  rotatingPatch,
  settingError,
  showBhaiPatch,
  turnOnOutcome,
  type TurnOnOutcome
} from "./settingsMap";
import aside from "./Aside.module.css";
import styles from "./Settings.module.css";

function SettingRow({
  label,
  help,
  error,
  helpMono = false,
  children,
}: {
  label: string;
  help?: React.ReactNode;
  error?: string;
  helpMono?: boolean;
  children: React.ReactNode;
}) {
  return (
    <div className={styles.row}>
      <span className={styles.label}>
        <b>{label}</b>
        {help && <span className={`${styles.help}${helpMono ? ` ${styles.path}` : ""}`}>{help}</span>}
        {error && (
          <span className={styles.error} role="alert">
            <Icon name="alert" size={16} />
            <span>{error}</span>
          </span>
        )}
      </span>
      <span className={styles.control}>{children}</span>
    </div>
  );
}

function useSettingPost<V>(send: (value: V) => Promise<PostResult>, watch: string, merge: (queued: V, next: V) => V = (_queued, next) => next) {
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [desired, setDesired] = useState<V | null>(null);
  const busyNow = useRef(false);
  const latest = useRef(send);
  latest.current = send;
  const flight = useRef(
    lastWriteWins<V, PostResult>(
      (v) => latest.current(v),
      (r) => {
        setError(r.ok ? "" : r.error);
        if (!r.ok) setDesired(null);
      },
      {
        merge,
        onBusy: (b) => {
          busyNow.current = b;
          setBusy(b);
        },
      },
    ),
  );
  useEffect(() => {
    if (!busyNow.current) setDesired(null);
  }, [watch]);
  const write = (v: V) => {
    setDesired((d) => (d === null ? v : merge(d, v)));
    return flight.current(v);
  };
  return { error, busy, desired, write };
}

type FlagKey = "pcClipboardPush" | "phoneClipboardToPc" | "startWithWindows" | "explorerMenu";

function ToggleRow({
  checked,
  save,
  label,
  help,
  pcError,
}: {
  checked: boolean;
  save: (on: boolean) => Promise<PostResult>;
  label: string;
  help?: string;
  pcError?: string;
}) {
  const { error, desired, write } = useSettingPost(save, String(checked));
  return (
    <div className={styles.row}>
      <Switch
        label={label}
        help={help}
        checked={desired ?? checked}
        error={pcError ?? (error || undefined)}
        errorIcon={<Icon name="alert" size={16} />}
        onChange={(on) => void write(on)}
      />
    </div>
  );
}

function FlagRow({ pc, field, label, help }: { pc: PcState; field: FlagKey; label: string; help?: string }) {
  const pcError = field === "startWithWindows" || field === "explorerMenu" ? settingError(pc.settingErrors, field, "") || undefined : undefined;
  return (
    <ToggleRow checked={pc[field]} save={(on) => updateSettings({ [field]: on })} label={label} help={help} pcError={pcError} />
  );
}

function EnergyRow({ pc }: { pc: PcState }) {
  const { error, desired, write } = useSettingPost((v: BhaiEnergy) => updateSettings(energyPatch(v)), pc.bhaiEnergy);
  return (
    <SettingRow label="Bhai's energy" help="Still is used when Windows reduces motion." error={error}>
      <Segmented
        label="Bhai's energy"
        hideLabel
        options={ENERGY_OPTIONS}
        value={desired ?? pc.bhaiEnergy}
        onChange={(v) => {
          if (isEnergy(v)) void write(v);
        }}
      />
    </SettingRow>
  );
}

function RotatingRow({ pc }: { pc: PcState }) {
  const { error, desired, write } = useSettingPost(
    (lines: Partial<RotatingLine>) => updateSettings({ rotatingLine: lines }),
    JSON.stringify(pc.rotatingLine),
    (queued, next) => ({ ...queued, ...next }),
  );
  return (
    <SettingRow label="Rotating line" help="What the island shows beside Bhai, one at a time." error={error}>
      <fieldset className={styles.checks} aria-label="Rotating line">
        {ROTATING_OPTIONS.map((o) => (
          <label key={o.key} className={styles.check}>
            <input
              type="checkbox"
              checked={desired?.[o.key] ?? pc.rotatingLine[o.key]}
              onChange={(e) => void write(rotatingPatch(o.key, e.target.checked).rotatingLine)}
            />
            <span className={styles.box} aria-hidden="true">
              <Icon name="check" size={16} />
            </span>
            {o.label}
          </label>
        ))}
      </fieldset>
    </SettingRow>
  );
}

function PresetRow({
  label,
  set,
  value,
  field,
}: {
  label: string;
  set: PresetSet;
  value: number;
  field: "retentionDays" | "retentionCount" | "maxFileBytes";
}) {
  const { error, desired, write } = useSettingPost((v: string) => updateSettings({ [field]: Number(v) }), String(value));
  return (
    <SettingRow label={label} error={error}>
      <Segmented
        label={label}
        hideLabel
        options={presetOptions(set, value).map((o) => ({ value: String(o.value), label: o.label }))}
        value={desired ?? String(value)}
        onChange={(v) => void write(v)}
      />
    </SettingRow>
  );
}

function ReceiveDirRow({ dir }: { dir: string }) {
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const change = useRef(
    singleFlight(async () => {
      setBusy(true);
      const r = await pickReceiveDir();
      setBusy(false);
      setError(r.ok ? "" : r.error);
    }),
  );
  return (
    <SettingRow
      label="Save received files in"
      error={error}
      helpMono
      help={dir.split("\\").map((part, i, all) => (
        <Fragment key={i}>
          {part}
          {i < all.length - 1 && (
            <>
              {"\\"}
              <wbr />
            </>
          )}
        </Fragment>
      ))}
    >
      <Button variant="glass" size="compact" icon={<Icon name="folder" size={16} />} busy={busy} onClick={() => void change.current()}>
        Change
      </Button>
    </SettingRow>
  );
}

function WifiBanner({ blocked }: { blocked: boolean }) {
  const [busy, setBusy] = useState(false);
  const [outcome, setOutcome] = useState<Exclude<TurnOnOutcome, { kind: "done" }> | null>(null);
  const [onPublic, setOnPublic] = useState(false);
  const fix = usePublicFix();
  useEffect(() => {
    let dead = false;
    void fetchFirewall().then((r) => {
      if (!dead) setOnPublic(r?.network === "public" && !r.publicAllowed);
    });
    return () => {
      dead = true;
    };
  }, []);
  const turnOn = useRef(
    singleFlight(async () => {
      setBusy(true);
      const next = turnOnOutcome(await openLan(false));
      setBusy(false);
      setOutcome(next.kind === "done" ? null : next);
    }),
  );
  if (blocked || onPublic || offersPublicChoice(outcome)) return <PublicFixView where="settings" {...fix} />;
  return (
    <Banner
      tone="warn"
      icon={<Icon name="wifi" size={24} />}
      title="Wi-Fi sharing is off"
      action={
        <Button variant="primary" busy={busy} onClick={() => void turnOn.current()}>
          Turn on
        </Button>
      }
    >
      <p>Phones can't reach this PC. Windows may ask once to allow sharebhai on private networks.</p>
      {outcome && (
        <p className={styles.bannerError} role="alert">
          {outcome.line}
        </p>
      )}
    </Banner>
  );
}

function PublicChoiceNote() {
  const [problem, setProblem] = useState("");
  const stop = async () => {
    const r = await forgetPublicNetworks();
    setProblem(r.ok ? "" : r.error);
  };
  return (
    <>
      {PUBLIC_SHARING_LINE}{" "}
      <LinkButton onClick={() => void stop()}>Stop sharing on Public networks</LinkButton>
      {problem && <span role="alert"> {problem}</span>}
    </>
  );
}

export function SettingsPage({ pc, heading }: { pc: PcState; heading: React.Ref<HTMLHeadingElement> }) {
  return (
    <>
      <header className={styles.head}>
        <h2 ref={heading} tabIndex={-1}>
          Settings
        </h2>
        <span>Saved as you change them</span>
      </header>
      {!pc.lan.open && <WifiBanner blocked={isPublicBlocked(pc)} />}
      <section className={styles.card} aria-labelledby="set-bhai-h">
        <h3 id="set-bhai-h">Island and Bhai</h3>
        <ToggleRow
          checked={pc.showBhai}
          save={(on) => updateSettings(showBhaiPatch(on))}
          label="Show Bhai"
          help="The face on the island. Off shows the last item instead."
        />
        <EnergyRow pc={pc} />
        <RotatingRow pc={pc} />
      </section>
      <section className={styles.card} aria-labelledby="set-clip-h">
        <h3 id="set-clip-h">Clipboard</h3>
        <FlagRow
          pc={pc}
          field="pcClipboardPush"
          label="Send PC copies to phones"
          help="Copies marked private, like passwords, are never sent."
        />
        <FlagRow
          pc={pc}
          field="phoneClipboardToPc"
          label="Put phone text on this PC's clipboard"
          help="Text a phone shares is ready to paste here."
        />
      </section>
      <section className={styles.card} aria-labelledby="set-win-h">
        <h3 id="set-win-h">Windows</h3>
        <FlagRow pc={pc} field="startWithWindows" label="Start with Windows" help="The island is ready when you sign in." />
        <FlagRow
          pc={pc}
          field="explorerMenu"
          label="Share from the right-click menu"
          help={'Adds "Share with sharebhai" to files in File Explorer.'}
        />
        {pc.lan.open && (
          <SettingRow label="Wi-Fi sharing" help={pc.lan.public ? <PublicChoiceNote /> : "Phones on this Wi-Fi can reach this PC."}>
            <Chip tone="ok">On</Chip>
          </SettingRow>
        )}
      </section>
      <section className={styles.card} aria-labelledby="set-files-h">
        <h3 id="set-files-h">Files</h3>
        <ReceiveDirRow dir={pc.receiveDir} />
        <PresetRow label="Largest file a phone may send" set={FILE_LIMITS} value={pc.maxFileBytes} field="maxFileBytes" />
      </section>
      <section className={styles.card} aria-labelledby="set-hist-h">
        <h3 id="set-hist-h">History</h3>
        <PresetRow label="Keep unpinned items for" set={RETENTION_DAYS} value={pc.retentionDays} field="retentionDays" />
        <PresetRow label="Keep at most" set={RETENTION_COUNTS} value={pc.retentionCount} field="retentionCount" />
      </section>
    </>
  );
}

export function SettingsAside({ pc }: { pc: PcState }) {
  const c = pc.historyCounts;
  return (
    <>
      <h2 className={aside.heading}>On this PC</h2>
      <p className={aside.faint}>History and files stay on this PC. Nothing is sent anywhere else.</p>
      <dl className={aside.facts}>
        <dt>Saved items</dt>
        <dd>{c.total.toLocaleString()}</dd>
        <dt>Pinned</dt>
        <dd>{c.pinned.toLocaleString()}</dd>
        <dt>On the shelf</dt>
        <dd>{c.shelf.toLocaleString()}</dd>
        <dt>Boards</dt>
        <dd>{pc.boards.length.toLocaleString()}</dd>
      </dl>
      <p className={aside.faint}>{retentionSentence(pc.retentionDays, pc.retentionCount)}</p>
      <ClearUnpinned counts={c} />
    </>
  );
}
