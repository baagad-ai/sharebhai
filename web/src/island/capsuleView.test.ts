import cases from "../../../fixtures/island-logic/capsule.json";
import { capsuleView, failedSend, itemContent, itemLabel, pairedReaction, sendReaction } from "./capsuleView";
import { runSharedCases } from "./sharedCases";
import { isLink, linkParts } from "./state";
import type { PairedDevice } from "../pc/types";
import type { BhaiState } from "../ui/bhai";

runSharedCases(cases, {
  capsuleView,
  itemLabel,
  itemContent,
  linkParts,
  isLink,
  sendReaction,
  failedSend,
  pairedReaction: (known: string[], devices: PairedDevice[], lastWinkAt: number, previous: BhaiState | null, now: number) =>
    pairedReaction(new Set(known), devices, lastWinkAt, previous, now),
});
