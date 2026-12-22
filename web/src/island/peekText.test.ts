import cases from "../../../fixtures/island-logic/peek.json";
import { fmtBytes } from "../shared/size";
import { COPIED_MS, PEEK_MS, pairSub, middleEllipsis, noticePeek, peekAge, peekHeld, peekSub, peekTitle, savedTo, sizeProgress } from "./peekText";
import { runSharedCases } from "./sharedCases";

runSharedCases(cases, {
  constants: () => ({ peekMs: PEEK_MS, copiedMs: COPIED_MS }),
  peekTitle,
  pairSub,
  peekAge,
  peekSub,
  sizeProgress,
  noticePeek,
  peekHeld,
  savedTo,
  middleEllipsis,
  fmtBytes,
});
