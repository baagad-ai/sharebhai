import cases from "../../../fixtures/island-logic/strip-views.json";
import { cardView, stripView } from "./stripViews";
import { runSharedCases } from "./sharedCases";

runSharedCases(cases, {
  cardView,
  stripView,
});
