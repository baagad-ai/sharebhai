import cases from "../../../../fixtures/island-logic/strip.json";
import type { FeedItem } from "../../shared/feed";
import {
  clipLine,
  clipRows,
  clipWord,
  deliveryLine,
  fileMenuOf,
  localList,
  matchesKind,
  progressOf,
  serverQuery,
  shelfFirst,
  type KindFilter,
  type Section,
} from "../state";
import { runSharedCases } from "../sharedCases";
import { stripEmpty } from "./stripEmpty";

runSharedCases(cases, {
  stripEmpty,
  localListIds: (feed: FeedItem[], section: Section, filter: KindFilter, q: string) => localList(feed, section, filter, q).map((i) => i.id),
  serverQuery,
  shelfFirstIds: (feed: FeedItem[]) => shelfFirst(feed).map((i) => i.id),
  matchesKind,
  progressOf,
  deliveryLine,
  fileMenuOf,
  clipRows,
  clipWord,
  clipLine,
});
