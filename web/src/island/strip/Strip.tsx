import { memo, useContext, useEffect, useMemo, useState } from "react";
import { sendText } from "../../pc/api";
import type { PairedDevice, PendingRequest } from "../../pc/types";
import { serverQuery, type Section } from "../state";
import { useServerItems } from "../useServerItems";
import { LazyRoot, LazySlot } from "../../shared/LazySlot";
import { useNow } from "../../shared/useNow";
import { BhaiFace } from "../BhaiFace";
import { useReducedMotion } from "../useReducedMotion";
import { Card } from "../cards/Card";
import { FilesContext, NOW_MS, useSlashSearch, type History } from "../common";
import { PairRows } from "../pairs";
import { BHAI_LABEL, Bhai, Button, Field, FilterChips, Icon, LinkButton, PresenceDot, Tabs, tabDomId } from "../../ui";
import styles from "./Strip.module.css";
import { stripList, stripView, type StripModel } from "../stripViews";
import type { Transfer } from "../../shared/size";
import { PublicFix } from "../PublicFix";
import { presenceOf } from "../publicBlock";

const PANEL_ID = "strip-feed";

type StripKind = "all" | "media" | "files";

const NO_LIVE: Record<number, Transfer> = {};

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

type DeviceRow = StripModel["devices"][number];

function DeviceRows({ rows, onAddPhone }: { rows: DeviceRow[]; onAddPhone?: () => void }) {
  return (
    <div className={styles.devices} data-ui="device-line">
      {rows.map((d) => (
        <span key={d.id} className={styles.device} data-state={d.presence}>
          {d.presence === "blocked" ? <Icon name="alert" size={16} /> : <PresenceDot state={d.presence} />}
          {d.name} · {d.label}
        </span>
      ))}
      {onAddPhone && (
        <span className={styles.add}>
          <LinkButton onClick={onAddPhone}>Add another phone</LinkButton>
        </span>
      )}
    </div>
  );
}

export function DeviceLine({ devices, blocked, onAddPhone }: { devices: PairedDevice[]; blocked: boolean; onAddPhone?: () => void }) {
  const rows = devices.map((d) => {
    const p = presenceOf(d.connected, blocked);
    return { id: d.id, name: d.name, presence: p.state, label: p.label };
  });
  return <DeviceRows rows={rows} onAddPhone={onAddPhone} />;
}

function StripBase({
  history,
  devices,
  pending,
  onOpenPanel,
  onAddPhone,
  publicBlocked = false,
  onModel,
}: {
  history: History;
  devices: PairedDevice[];
  pending: PendingRequest[];
  onOpenPanel: () => void;
  onAddPhone?: () => void;
  publicBlocked?: boolean;
  onModel?: (model: StripModel) => void;
}) {
  const ctx = useContext(FilesContext);
  const now = useNow(NOW_MS);
  const [cardsEl, setCardsEl] = useState<HTMLDivElement | null>(null);
  const [q, setQ] = useState("");
  const [tab, setTab] = useState<"recent" | "pinned">("recent");
  const search = useSlashSearch(true);
  const [searchFocused, setSearchFocused] = useState(false);
  const [filter, setFilter] = useState<StripKind>("all");
  const section: Section = { kind: tab === "pinned" ? "pinned" : "all" };
  const query = serverQuery(section, q, filter);
  const found = useServerItems(query, history.rev);
  const serverItems = found.items;
  const list = useMemo(
    () => stripList({ tab, query: q, filter, feed: history.feed, serverItems }),
    [serverItems, q, filter, history.feed, tab],
  );
  const reducedMotion = useReducedMotion();
  const live = onModel ? ctx.progress.getSnapshot() : NO_LIVE;
  const model = stripView({
    tab,
    query: q,
    filter,
    draft: "",
    feed: history.feed,
    serverItems,
    devices,
    pending,
    live,
    pinnedCount: history.counts.pinned,
    showBhai: ctx.showBhai ?? true,
    energy: ctx.energy ?? "calm",
    reducedMotion,
    publicBlocked,
    searchFocused,
    now,
  });
  const key = onModel ? JSON.stringify(model) : "";
  useEffect(() => {
    if (onModel) onModel(model);
  }, [key]);
  const boardList = history.boards;
  const boards = useMemo(() => boardList.map((b) => b.name), [boardList]);
  const empty = model.empty;
  const act = () => {
    if (empty?.action === "clear") setQ("");
    else if (empty?.action === "all") setFilter("all");
    else onAddPhone?.();
  };
  return (
    <div className={styles.strip} data-ui="strip">
      <header className={styles.head}>
        {model.face && <Bhai state={model.face} size={40} label={BHAI_LABEL[model.face]} />}
        <Tabs
          label="History"
          panelId={PANEL_ID}
          value={tab}
          onChange={(id) => setTab(id === "pinned" ? "pinned" : "recent")}
          tabs={model.tabs.map((t) => (t.count === null ? { id: t.tab, label: t.label } : { id: t.tab, label: t.label, count: t.count }))}
        />
        <FilterChips label="Show" options={model.filters.map((f) => ({ id: f.filter, label: f.label }))} value={filter} onChange={(id) => setFilter(id as StripKind)} />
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
          onFocus={() => setSearchFocused(true)}
          onBlur={() => setSearchFocused(false)}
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
          <LazyRoot.Provider value={cardsEl}>
            <div ref={setCardsEl} className={styles.cards}>
              {list.map((item, i) => (
                <LazySlot key={item.id} index={i} className={styles.slot}>
                  <Card item={item} now={now} boards={boards} />
                </LazySlot>
              ))}
            </div>
          </LazyRoot.Provider>
        ) : (
          empty && (
            <div className={styles.empty} data-ui="strip-empty" data-face={empty.face}>
              <BhaiFace state={empty.face ?? "rest"} size={64} energy={ctx.energy} show={ctx.showBhai} />
              <div className={styles.emptyText}>
                <b>{empty.title}</b>
                <p>{empty.sub}</p>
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
          )
        )}
      </div>
      {model.publicFix && <PublicFix where="strip" />}
      {model.composer && <Composer />}
      {model.composer && <DeviceRows rows={model.devices} onAddPhone={onAddPhone} />}
    </div>
  );
}

export const Strip = memo(StripBase);
