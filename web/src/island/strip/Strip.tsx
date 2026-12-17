import { useContext, useState } from "react";
import { sendText } from "../../pc/api";
import type { PairedDevice, PendingRequest } from "../../pc/types";
import { localList, serverQuery, shelfFirst, type Section } from "../state";
import { useServerItems } from "../useServerItems";
import { BhaiFace } from "../BhaiFace";
import { Card } from "../cards/Card";
import { FilesContext, useNow, useSlashSearch, type History } from "../common";
import { PairRows } from "../pairs";
import { Button, Field, FilterChips, Icon, LinkButton, PresenceDot, Tabs, tabDomId } from "../../ui";
import styles from "./Strip.module.css";
import { stripEmpty } from "./stripEmpty";
import { PublicFix } from "../PublicFix";
import { presenceOf } from "../publicBlock";

const PANEL_ID = "strip-feed";

type StripKind = "all" | "media" | "files";

const KINDS: { id: StripKind; label: string }[] = [
  { id: "all", label: "All" },
  { id: "media", label: "Photos and videos" },
  { id: "files", label: "Files" },
];

function Composer() {
  const [text, setText] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!text.trim() || busy) return;
    setBusy(true);
    const r = await sendText(text);
    setBusy(false);
    if (r.ok) {
      setText("");
      setError("");
    } else setError(r.error);
  };
  return (
    <form className={styles.composer} onSubmit={submit}>
      <Field
        label="Send text to your devices"
        hideLabel
        pill
        size="lg"
        value={text}
        onChange={(e) => setText(e.target.value)}
        placeholder="Send text to your devices"
        maxLength={100_000}
      />
      {error && (
        <span className={styles.error} role="alert">
          {error}
        </span>
      )}
      <Button variant="primary" type="submit" icon={<Icon name="send" size={16} />} disabled={busy || !text.trim()}>
        Send
      </Button>
    </form>
  );
}

export function DeviceLine({ devices, blocked, onAddPhone }: { devices: PairedDevice[]; blocked: boolean; onAddPhone?: () => void }) {
  return (
    <div className={styles.devices} data-ui="device-line">
      {devices.map((d) => {
        const p = presenceOf(d.connected, blocked);
        return (
          <span key={d.id} className={styles.device} data-state={p.state}>
            {p.state === "blocked" ? <Icon name="alert" size={16} /> : <PresenceDot state={p.state} />}
            {d.name} · {p.label}
          </span>
        );
      })}
      {onAddPhone && (
        <span className={styles.add}>
          <LinkButton onClick={onAddPhone}>Add another phone</LinkButton>
        </span>
      )}
    </div>
  );
}

export function Strip({
  history,
  devices,
  pending,
  onOpenPanel,
  onAddPhone,
  publicBlocked = false,
}: {
  history: History;
  devices: PairedDevice[];
  pending: PendingRequest[];
  onOpenPanel: () => void;
  onAddPhone?: () => void;
  publicBlocked?: boolean;
}) {
  const ctx = useContext(FilesContext);
  const now = useNow(true);
  const [q, setQ] = useState("");
  const [tab, setTab] = useState<"recent" | "pinned">("recent");
  const search = useSlashSearch(true);
  const [filter, setFilter] = useState<StripKind>("all");
  const section: Section = { kind: tab === "pinned" ? "pinned" : "all" };
  const query = serverQuery(section, q, filter);
  const found = useServerItems(query, history.rev);
  const list = shelfFirst(found.items ?? (query ? [] : localList(history.feed, section)));
  const boards = history.boards.map((b) => b.name);
  const empty = stripEmpty({ tab, query: q, searching: !!q.trim() && found.items === null, deviceCount: devices.length, filter });
  const act = () => {
    if (empty.action === "clear") setQ("");
    else if (empty.action === "all") setFilter("all");
    else onAddPhone?.();
  };
  return (
    <div className={styles.strip} data-ui="strip">
      <header className={styles.head}>
        <BhaiFace state="rest" size={40} energy={ctx.energy} show={ctx.showBhai} />
        <Tabs
          label="History"
          panelId={PANEL_ID}
          value={tab}
          onChange={(id) => setTab(id === "pinned" ? "pinned" : "recent")}
          tabs={[
            { id: "recent", label: "Recent" },
            { id: "pinned", label: "Pinned", count: history.counts.pinned },
          ]}
        />
        <FilterChips label="Show" options={KINDS} value={filter} onChange={(id) => setFilter(id as StripKind)} />
        <Field
          ref={search}
          label="Search history"
          hideLabel
          pill
          className={styles.search}
          leading={<Icon name="search" size={16} />}
          hotkey={q ? undefined : "/"}
          value={q}
          onChange={(e) => setQ(e.target.value)}
          placeholder="Search"
        />
        <Button variant="glass" size="compact" icon={<Icon name="board" size={16} />} onClick={onOpenPanel}>
          Open all
        </Button>
      </header>
      <div className={styles.pairs}>
        <PairRows pending={pending} />
      </div>
      <div id={PANEL_ID} role="tabpanel" aria-labelledby={tabDomId(PANEL_ID, tab)} className={styles.feed} data-empty={list.length === 0 || undefined}>
        {list.length > 0 ? (
          <div className={styles.cards}>
            {list.map((item) => (
              <Card key={item.id} item={item} now={now} boards={boards} />
            ))}
          </div>
        ) : (
          <div className={styles.empty} data-ui="strip-empty" data-face={empty.face}>
            <BhaiFace state={empty.face} size={64} energy={ctx.energy} show={ctx.showBhai} />
            <div className={styles.emptyText}>
              <b>{empty.heading}</b>
              <p>{empty.text}</p>
            </div>
            {empty.action && (
              <Button
                variant={empty.action === "pair" ? "primary" : "glass"}
                icon={empty.action === "pair" ? <Icon name="plus" size={16} /> : undefined}
                onClick={act}
              >
                {empty.actionLabel}
              </Button>
            )}
          </div>
        )}
      </div>
      {publicBlocked && <PublicFix where="strip" />}
      {devices.length > 0 && <Composer />}
      {devices.length > 0 && <DeviceLine devices={devices} blocked={publicBlocked} onAddPhone={onAddPhone} />}
    </div>
  );
}
