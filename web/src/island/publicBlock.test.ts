import cases from "../../../fixtures/island-logic/public.json";
import { runSharedCases } from "./sharedCases";
import { PUBLIC_ASKS, PUBLIC_BODY, PUBLIC_CAPSULE, PUBLIC_RISK, PUBLIC_TITLE, isPublicBlocked, presenceOf } from "./publicBlock";

runSharedCases(cases, {
  isPublicBlocked,
  presenceOf: (connected: boolean | null, blocked: boolean) => presenceOf(connected ?? undefined, blocked),
  strings: () => ({ capsule: PUBLIC_CAPSULE, title: PUBLIC_TITLE, body: PUBLIC_BODY, asks: PUBLIC_ASKS, risk: PUBLIC_RISK }),
});
