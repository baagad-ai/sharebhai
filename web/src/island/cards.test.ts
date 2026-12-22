import cases from "../../../fixtures/island-logic/cards.json";
import { bulkDeleteCopy, cardActionsFor, copyStatus, deleteCopy, type CopyState } from "./cards";
import { runSharedCases } from "./sharedCases";

runSharedCases(cases, {
  cardActionsFor,
  copyStatus: (state: CopyState) => copyStatus(state),
  deleteCopy,
  bulkDeleteCopy,
});
