import cases from "../../../fixtures/island-logic/targets.json";
import { runSharedCases } from "./sharedCases";
import { dropTargets, pickHeading, pickTargets } from "./state";
import { draggedLabel, firstHot, pickErrors, targetLook } from "./trayLogic";

type Dev = { id: string; name: string; connected?: boolean };

runSharedCases(cases, {
  dropTargets,
  pickTargets,
  pickHeading: (count: number, name: string) => pickHeading({ count, name }),
  targetLook,
  firstHotPick: (devices: Dev[]) => firstHot(pickTargets(devices), devices),
  pickErrorsFor: (errors: Record<string, string> | null, devices: Dev[]) => pickErrors(errors ?? undefined, pickTargets(devices)),
  draggedLabel,
});
