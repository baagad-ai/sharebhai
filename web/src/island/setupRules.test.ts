import cases from "../../../fixtures/island-logic/setup.json";
import { runSharedCases } from "./sharedCases";
import { shouldRunSetup } from "./setupRules";

runSharedCases(cases, { shouldRunSetup });
