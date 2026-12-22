import cases from "../../../fixtures/island-logic/views.json";
import { dropView, pickView, peekView } from "./surfaceViews";
import { runSharedCases } from "./sharedCases";

runSharedCases(cases, {
  peekView,
  dropView,
  pickView,
});
