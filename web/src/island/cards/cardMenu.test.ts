import cases from "../../../../fixtures/island-logic/cardMenu.json";
import { runSharedCases } from "../sharedCases";
import { cardMenuRows, sendTargets } from "./cardMenu";

runSharedCases(cases, { cardMenuRows, sendTargets });
