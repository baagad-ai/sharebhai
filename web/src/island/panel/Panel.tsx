import { memo, useCallback, useContext, useEffect, useMemo, useRef, useState } from "react";
import type { PairedDevice, PcState, PendingRequest } from "../../pc/types";
import {
  KIND_FILTERS,
  groupByDay,
  isListSection,
  isShelved,
  listSummary,
  localList,
  phonesSummary,
  reachState,
  sameSection,
  serverQuery,
  showsKindChips,
  type EmptyAction,
  type KindFilter,
  type Section
} from "../state";
import { useServerItems } from "../useServerItems";
import { LazyRoot, LazySlot } from "../../shared/LazySlot";
import { useNow } from "../../shared/useNow";
import { BhaiFace } from "../BhaiFace";
import { Button, Field, FilterChips, Icon, Mark, PresenceDot, SectionLabel, Wordmark, type IconName } from "../../ui";
import { Card } from "../cards/Card";
import { BulkBar } from "../cards/BulkBar";
import { FilesContext, NOW_MS, useSlashSearch, type History } from "../common";
import { PairRows } from "../pairs";
import { pruneSelection, rangeStep, rangeTo, select, type SelectMode, type Selection } from "../selection";
import type { FeedItem } from "../../shared/feed";
import { Banner } from "./Banner";
import { askToSecure } from "../api";
import { EmptyList } from "./EmptyList";
import { ItemAside } from "./ItemAside";
import { PhoneDetail } from "./PhoneDetail";
import { AddPhoneTile, PhoneTile } from "./PhoneTiles";
import { SecurityAside, SecurityPage, useSecureInfo } from "./SecurityPage";
import { SettingsAside, SettingsPage } from "./SettingsPage";
import { panelEmpty, selectedAside } from "./panelText";
import { PublicFix } from "../PublicFix";
import { PUBLIC_TITLE, isPublicBlocked } from "../publicBlock";
import aside from "./Aside.module.css";
import phones from "./Phones.module.css";
import styles from "./Panel.module.css";

const NONE: Selection = { ids: [], anchor: null };
const NO_ITEMS: FeedItem[] = [];
const CARD_ESTIMATE_PX = 186;

const titleOf = (section: Section) =>
  section.kind === "board"
    ? section.name
    : section.kind === "pinned"
      ? "Pinned"
      : section.kind === "received"
        ? "Received"
        : section.kind === "sent"
          ? "Sent"
          : section.kind === "moving"
            ? "Moving now"
            : "Everything";

function PanelBase({
  history,
  devices,
  pending,
  onClose,
  addPhoneView,
  startAtAddPhone = false,
  pc,
}: {
  pc?: PcState;
  history: History;
  devices: PairedDevice[];
  pending: PendingRequest[];
  onClose: () => void;
  addPhoneView?: React.ReactNode;
  startAtAddPhone?: boolean;
}) {
  const now = useNow(NOW_MS);
  const [wallEl, setWallEl] = useState<HTMLDivElement | null>(null);
  const ctx = useContext(FilesContext);
  const [section, setSection] = useState<Section>(startAtAddPhone ? { kind: "addphone" } : { kind: "all" });
  const [phoneId, setPhoneId] = useState<string | null>(null);
  const phone = devices.find((d) => d.id === phoneId) ?? devices[0];
  const secure = useSecureInfo(section.kind === "security" && !!pc?.httpsUrl);
  const [q, setQ] = useState("");
  const [picked, setPicked] = useState<Selection>(NONE);
  const lists = isListSection(section);
  const search = useSlashSearch(lists);
  const [filter, setFilter] = useState<KindFilter>("all");
  const heading = useRef<HTMLHeadingElement>(null);
  const refocus = useRef<number | null>(null);
  const chips = showsKindChips(section);
  const kind = chips ? filter : "all";
  const query = serverQuery(section, q, kind);
  const found = useServerItems(query, history.rev);
  const serverItems = found.items;
  const serverOnly = query !== null;
  const list = useMemo(
    () => serverItems ?? (serverOnly ? NO_ITEMS : localList(history.feed, section, kind, q)),
    [serverItems, serverOnly, history.feed, section, kind, q],
  );
  const counts = useMemo(
    () => ({
      received: localList(history.feed, { kind: "received" }).length,
      sent: localList(history.feed, { kind: "sent" }).length,
      moving: localList(history.feed, { kind: "moving" }).length,
    }),
    [history.feed],
  );
  const count = (k: "received" | "sent" | "moving") => counts[k];
  const groups = useMemo(
    () =>
      [
        { label: "On the shelf", items: list.filter(isShelved) },
        ...groupByDay(list.filter((i) => !isShelved(i)), now),
      ].filter((g) => g.items.length > 0),
    [list, now],
  );
  const starts = useMemo(() => groups.map((_, n) => groups.slice(0, n).reduce((sum, g) => sum + g.items.length, 0)), [groups]);
  const order = useMemo(() => groups.flatMap((g) => g.items.map((i) => i.id)), [groups]);
  const kept = useMemo(() => pruneSelection(picked, order), [picked, order]);
  const selection = kept.ids;
  const selectedIds = useMemo(() => new Set(selection), [selection]);
  const focus = selection.length === 1 ? list.find((i) => i.id === selection[0]) : undefined;
  const boardList = history.boards;
  const boards = useMemo(() => boardList.map((b) => b.name), [boardList]);
  const latest = useRef({ kept, order });
  latest.current = { kept, order };
  const onPick = useCallback((id: number, mode: SelectMode) => setPicked(select(latest.current.kept, latest.current.order, id, mode)), []);

  useEffect(() => {
    if (refocus.current === null) return;
    const id = refocus.current;
    refocus.current = null;
    document.querySelector<HTMLElement>(`[data-card-id="${id}"] [data-ui="card"]`)?.focus();
  });

  const reset = () => setPicked(NONE);
  const go = (s: Section) => {
    setSection(s);
    reset();
    setQ("");
  };
  const clearSelection = () => {
    reset();
    heading.current?.focus();
  };
  const onKeyCapture = (e: React.KeyboardEvent) => {
    if (!e.shiftKey || !(e.target instanceof HTMLElement) || !e.target.matches('[data-ui="card"]')) return;
    const id = Number(e.target.closest("[data-card-id]")?.getAttribute("data-card-id"));
    if (!order.includes(id)) return;
    if (e.key === " ") {
      e.preventDefault();
      e.stopPropagation();
      setPicked(rangeTo(kept, order, id));
      return;
    }
    const delta = e.key === "ArrowDown" || e.key === "ArrowRight" ? 1 : e.key === "ArrowUp" || e.key === "ArrowLeft" ? -1 : 0;
    if (delta === 0) return;
    const step = rangeStep(kept, order, id, delta);
    if (!step) return;
    e.preventDefault();
    e.stopPropagation();
    setPicked(step.selection);
    refocus.current = step.target;
  };

  const blocked = isPublicBlocked(pc);
  const nav = (s: Section, label: string, icon: IconName, n?: number, alert?: string) => (
    <button key={label} type="button" className={styles.item} aria-current={sameSection(section, s)} onClick={() => go(s)}>
      <Icon name={icon} size={20} />
      <span className={styles.label}>{label}</span>
      {n !== undefined && n > 0 && <em className={styles.count}>{n}</em>}
      {alert && <PresenceDot state="busy" label={alert} />}
    </button>
  );
  const title = titleOf(section);
  const empty = panelEmpty(section, q, devices.length, kind, blocked);
  const reach = pc ? reachState(pc, devices) : null;
  const noAside = (section.kind === "devices" && devices.length === 0) || section.kind === "addphone";
  const asideLabel =
    section.kind === "devices" && phone ? phone.name : section.kind === "security" ? "Certificate" : section.kind === "settings" ? "On this PC" : "Details";

  return (
    <div className={styles.panel} data-aside={noAside ? "none" : undefined}>
      <nav className={styles.nav} aria-label="Sections">
        <div className={styles.brand}>
          <Mark size={28} />
          <Wordmark height={18} label="sharebhai" />
        </div>
        <SectionLabel>Clipboard</SectionLabel>
        {nav({ kind: "all" }, "Everything", "all", history.counts.total)}
        {nav({ kind: "pinned" }, "Pinned", "pin", history.counts.pinned)}
        <SectionLabel>Files</SectionLabel>
        {nav({ kind: "received" }, "Received", "download", count("received"))}
        {nav({ kind: "sent" }, "Sent", "up", count("sent"))}
        {nav({ kind: "moving" }, "Moving now", "clock", count("moving"))}
        {history.boards.length > 0 && <SectionLabel>Boards</SectionLabel>}
        {history.boards.map((b) => nav({ kind: "board", name: b.name }, b.name, "board", b.count))}
        <SectionLabel>Phones</SectionLabel>
        {nav({ kind: "devices" }, "Paired", "phones", devices.length)}
        {addPhoneView && nav({ kind: "addphone" }, "Add a phone", "plus")}
        <SectionLabel>This PC</SectionLabel>
        {nav({ kind: "security" }, "Security", "shield")}
        {nav({ kind: "settings" }, "Settings", "gear", undefined, blocked ? PUBLIC_TITLE : undefined)}
        <div className={styles.foot}>
          <Button variant="glass" size="compact" icon={<Icon name="x" size={16} />} onClick={onClose}>
            Close · Esc
          </Button>
        </div>
      </nav>
      <section className={styles.main}>
        {section.kind === "addphone" ? (
          <div className={`${styles.wall} addphone`}>{addPhoneView}</div>
        ) : lists ? (
          <>
            <div className={styles.tools}>
              {selection.length > 1 ? (
                <BulkBar ids={selection} boards={boards} clear={clearSelection} />
              ) : (
                <Field
                  ref={search}
                  label="Search"
                  hideLabel
                  pill
                  size="lg"
                  leading={<Icon name="search" size={16} />}
                  hotkey="/"
                  value={q}
                  onChange={(e) => {
                    setQ(e.target.value);
                    reset();
                  }}
                  placeholder={`Search ${title === "Everything" ? "everything you have copied or shared" : title}`}
                />
              )}
              {chips && (
                <FilterChips
                  label="Show"
                  options={KIND_FILTERS}
                  value={filter}
                  onChange={(id) => {
                    setFilter(id as KindFilter);
                    reset();
                  }}
                />
              )}
            </div>
            <PairRows pending={pending} />
            {blocked && section.kind === "all" && <PublicFix where="panel" />}
            <div ref={setWallEl} className={styles.wall} onKeyDownCapture={onKeyCapture}>
              <header className={styles.pageHead}>
                <h2 ref={heading} tabIndex={-1}>
                  {title}
                </h2>
                <span>{listSummary(section, list.length, found.hasMore)}</span>
              </header>
              <LazyRoot.Provider value={wallEl}>
                {groups.map((g, gi) => (
                  <section key={g.label} className={styles.group} aria-label={g.label}>
                    <h3 className={styles.day}>{g.label}</h3>
                    <div className={styles.grid}>
                      {g.items.map((item, i) => (
                        <LazySlot key={item.id} index={starts[gi] + i} estimate={CARD_ESTIMATE_PX} className={styles.cell} data-card-id={item.id}>
                          <Card
                            item={item}
                            now={now}
                            boards={boards}
                            selected={selectedIds.has(item.id)}
                            selecting={selection.length > 0}
                            onSelect={onPick}
                          />
                        </LazySlot>
                      ))}
                    </div>
                  </section>
                ))}
              </LazyRoot.Provider>
              {found.hasMore && (
                <Button variant="glass" className={styles.more} onClick={() => void found.more()}>
                  Show older
                </Button>
              )}
              {list.length === 0 &&
                (found.failed ? (
                  <div className={styles.status}>
                    <p role="alert">Could not load the list from this PC. Choose Try again.</p>
                    <Button variant="glass" size="compact" icon={<Icon name="refresh" size={16} />} onClick={found.retry}>
                      Try again
                    </Button>
                  </div>
                ) : q.trim() && found.items === null ? (
                  <p className={styles.status} role="status">
                    Searching
                  </p>
                ) : (
                  <EmptyList
                    empty={empty}
                    onAct={(a: EmptyAction) =>
                      a === "clear"
                        ? (setQ(""), setFilter("all"))
                        : a === "all"
                          ? go({ kind: "all" })
                          : a === "phones"
                            ? go({ kind: "devices" })
                            : go({ kind: addPhoneView ? "addphone" : "devices" })
                    }
                  />
                ))}
            </div>
          </>
        ) : section.kind === "devices" ? (
          <div className={styles.wall}>
            <header className={styles.pageHead}>
              <h2 ref={heading} tabIndex={-1}>
                Phones
              </h2>
              <span>{phonesSummary(devices)}</span>
            </header>
            <PairRows pending={pending} />
            {blocked ? (
              <PublicFix where="panel" />
            ) : reach && (
              <Banner
                tone={reach.on ? "ok" : "warn"}
                icon={<Icon name="wifi" size={24} />}
                title={reach.title}
                action={
                  !reach.on && (
                    <Button variant="glass" onClick={() => go({ kind: "settings" })}>
                      Open Settings
                    </Button>
                  )
                }
              >
                <p>
                  {reach.address ? (
                    <>
                      {reach.body.slice(0, reach.body.indexOf(reach.address))}
                      <span className={aside.mono}>{reach.address}</span>.
                    </>
                  ) : (
                    reach.body
                  )}
                </p>
              </Banner>
            )}
            <div className={phones.tiles}>
              {devices.map((d) => (
                <PhoneTile key={d.id} d={d} picked={d.id === phone?.id} onPick={() => setPhoneId(d.id)} />
              ))}
              {addPhoneView && <AddPhoneTile picked={devices.length === 0} onAdd={() => go({ kind: "addphone" })} />}
            </div>
            {reach?.hint && <p className={styles.faint}>{reach.hint}</p>}
            {devices.length === 0 && (
              <div className={phones.none}>
                <BhaiFace state="sleepy" size={96} energy={ctx.energy} show={ctx.showBhai} />
                <p>No phones yet. Add one: it scans a code from this PC with its camera.</p>
              </div>
            )}
          </div>
        ) : section.kind === "security" ? (
          <div className={styles.wall}>
            {pc ? (
              <SecurityPage
                pc={pc}
                info={secure.info}
                failed={secure.failed}
                onRetry={secure.retry}
                heading={heading}
                onAddPhone={addPhoneView ? () => go({ kind: "addphone" }) : undefined}
                onAskToSecure={askToSecure}
              />
            ) : (
              <p className={styles.status}>Waiting for the PC. Close the panel and open it again.</p>
            )}
          </div>
        ) : (
          <div className={styles.wall}>
            {pc ? <SettingsPage pc={pc} heading={heading} /> : <p className={styles.status}>Waiting for the PC. Close the panel and open it again.</p>}
          </div>
        )}
      </section>
      {!noAside && (
        <aside className={styles.aside} aria-label={asideLabel}>
          {lists && selection.length > 1 ? (
            <>
              <h2 className={aside.heading}>{selectedAside(selection.length).title}</h2>
              <p className={aside.soft}>{selectedAside(selection.length).text}</p>
            </>
          ) : lists && focus ? (
            <ItemAside
              key={focus.id}
              focus={focus}
              boards={boards}
              now={now}
              days={history.retentionDays}
              count={history.retentionCount}
            />
          ) : section.kind === "devices" && phone ? (
            <PhoneDetail d={phone} feed={history.feed} now={now} onAskToSecure={askToSecure} />
          ) : section.kind === "security" && pc ? (
            <SecurityAside pc={pc} info={secure.info} failed={secure.failed} onRetry={secure.retry} setInfo={secure.setInfo} />
          ) : section.kind === "settings" && pc ? (
            <SettingsAside pc={pc} />
          ) : (
            <p className={aside.empty}>{lists ? "Pick something to see it in full." : ""}</p>
          )}
        </aside>
      )}
    </div>
  );
}

export const Panel = memo(PanelBase);
