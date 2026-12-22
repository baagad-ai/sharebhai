import type { BhaiEnergy, PairedDevice, PendingRequest } from "../pc/types";
import type { FeedItem } from "../shared/feed";
import type { Transfer } from "../shared/size";
import { applyEnergy, type BhaiState } from "../ui/bhai";
import type { IconName } from "../ui/Icon/Icon";
import { cardActionsFor, type CardAction } from "./cards";
import { cardMeta, failedLine, kindIcon, kindLabel, nameInRow, pickLabel, senderOf, stateOf } from "./cards/cardText";
import { stripEmpty, type StripEmpty } from "./strip/stripEmpty";
import { isLink, linkParts, localList, progressOf, serverQuery, shelfFirst, type Section } from "./state";
import { presenceOf } from "./publicBlock";
import { peekView, type Look, type PeekModel } from "./surfaceViews";

export type CardActionName = "copy" | "view" | "cancel" | "sendTo" | "remove" | "retry" | "more";

export interface CardModel {
  itemId: number;
  icon: IconName;
  kind: string;
  title: string;
  meta: string;
  thumb?: number;
  progress?: number;
  failed: boolean;
  pinned: boolean;
  actions: CardActionName[];
  fileName?: string;
  nameInRow: boolean;
  ext?: string;
  link?: { host: string; rest: string };
  failedLine?: string;
  aria: string;
  pickLabel: string;
}

export interface CardContext {
  now: number;
  live: Record<number, Transfer>;
  devices: PairedDevice[];
}

const extOf = (name: string): string => (name.includes(".") ? name.split(".").pop()!.slice(0, 5).toUpperCase() : "");

const actionName = (a: CardAction): CardActionName => (a === "send-to" ? "sendTo" : a);

export function cardView(item: FeedItem, ctx: CardContext): CardModel {
  const state = stateOf(item, ctx.live);
  const moving = state === "receiving" || state === "sending";
  const failed = state === "failed";
  const file = item.file;
  const ext = file && !file.thumb ? extOf(file.name) : "";
  return {
    itemId: item.id,
    icon: kindIcon(item),
    kind: kindLabel(item),
    title: file ? file.name : item.text,
    meta: cardMeta(item, ctx),
    thumb: file?.thumb ? item.id : undefined,
    progress: file && moving ? progressOf(item, ctx.live).pct : undefined,
    failed,
    pinned: !!item.pinned,
    actions: cardActionsFor(item, ctx.live).map(actionName),
    fileName: file?.name,
    nameInRow: nameInRow(item),
    ext: ext || undefined,
    link: !file && isLink(item.text) ? linkParts(item.text) : undefined,
    failedLine: failed ? failedLine(item) : undefined,
    aria: `${senderOf(item)}: ${item.text.slice(0, 80)}`,
    pickLabel: pickLabel(item),
  };
}

export type StripTab = "recent" | "pinned";
export type StripFilter = "all" | "media" | "files";

export interface StripEmptyModel {
  title: string;
  sub: string;
  face?: BhaiState;
  action?: "pair" | "clear" | "all";
  actionLabel?: string;
}

export interface StripModel {
  face?: BhaiState;
  tabs: { tab: StripTab; label: string; count: number | null }[];
  tab: StripTab;
  query: string;
  pairings: PeekModel[];
  cards: CardModel[];
  empty?: StripEmptyModel;
  draft: string;
  filters: { filter: StripFilter; label: string; selected: boolean }[];
  devices: { id: string; name: string; presence: "here" | "away" | "blocked"; label: string }[];
  composer: boolean;
  publicFix: boolean;
  searchFocused: boolean;
}

export interface StripViewInput extends Look {
  tab: StripTab;
  query: string;
  filter: StripFilter;
  draft: string;
  feed: FeedItem[];
  serverItems?: FeedItem[] | null;
  devices: PairedDevice[];
  pending: PendingRequest[];
  live: Record<number, Transfer>;
  pinnedCount: number;
  publicBlocked: boolean;
  searchFocused?: boolean;
  now: number;
}

const FILTERS: { filter: StripFilter; label: string }[] = [
  { filter: "all", label: "All" },
  { filter: "media", label: "Photos and videos" },
  { filter: "files", label: "Files" },
];

export function stripList(i: Pick<StripViewInput, "tab" | "query" | "filter" | "feed" | "serverItems">): FeedItem[] {
  const section: Section = { kind: i.tab === "pinned" ? "pinned" : "all" };
  const query = serverQuery(section, i.query, i.filter);
  if (i.serverItems) return shelfFirst(i.serverItems);
  if (query !== null) return [];
  return shelfFirst(localList(i.feed, section, i.filter, ""));
}

export function stripView(i: StripViewInput): StripModel {
  const list = stripList(i);
  const searching = i.query.trim() !== "" && !i.serverItems;
  const ctx: CardContext = { now: i.now, live: i.live, devices: i.devices };
  const cards = list.map((item) => cardView(item, ctx));
  let empty: StripEmptyModel | undefined;
  if (cards.length === 0) {
    const e: StripEmpty = stripEmpty({ tab: i.tab, query: i.query, searching, deviceCount: i.devices.length, filter: i.filter });
    empty = { title: e.heading, sub: e.text, face: e.face, action: e.action ?? undefined, actionLabel: e.actionLabel || undefined };
  }
  const pairings = i.pending
    .map((request) =>
      peekView({
        peek: { kind: "pair", requestId: request.id },
        request,
        toClipboard: false,
        copy: "idle",
        busy: false,
        held: false,
        showBhai: i.showBhai,
        energy: i.energy as BhaiEnergy,
        reducedMotion: i.reducedMotion,
        now: i.now,
      }),
    )
    .filter((p): p is PeekModel => p !== null);
  return {
    face: i.showBhai ? applyEnergy("rest", i.energy, i.reducedMotion) : undefined,
    tabs: [
      { tab: "recent", label: "Recent", count: null },
      { tab: "pinned", label: "Pinned", count: i.pinnedCount },
    ],
    tab: i.tab,
    query: i.query,
    pairings,
    cards,
    empty,
    draft: i.draft,
    filters: FILTERS.map((f) => ({ ...f, selected: f.filter === i.filter })),
    devices: i.devices.map((d) => {
      const p = presenceOf(d.connected, i.publicBlocked);
      return { id: d.id, name: d.name, presence: p.state, label: p.label };
    }),
    composer: i.devices.length > 0,
    publicFix: i.publicBlocked,
    searchFocused: i.searchFocused === true,
  };
}
