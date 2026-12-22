import cases from "../../../../fixtures/island-logic/cardText.json";
import type { PairedDevice } from "../../pc/types";
import type { FeedItem } from "../../shared/feed";
import type { Transfer } from "../../shared/size";
import { runSharedCases } from "../sharedCases";
import { cardMeta, failedLine, isFailed, kindIcon, kindLabel, nameInRow, pickLabel, senderOf, stateOf, transitionLine } from "./cardText";

runSharedCases(cases, {
  kindLabel,
  kindIcon,
  nameInRow,
  cardMeta: (item: FeedItem, ctx: { now: number; live: Record<number, Transfer>; devices: PairedDevice[] }) => cardMeta(item, ctx),
  isFailed,
  stateOf,
  failedLine,
  senderOf,
  pickLabel,
  transitionLine: (before: string | null, after: string, item: FeedItem) => transitionLine(before ?? undefined, after, item),
});
