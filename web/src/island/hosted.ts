import type { Action } from "./state";

export type HostedSurface =
  | { kind: "panel" }
  | { kind: "addPhone" }
  | { kind: "setup" }
  | { kind: "tour" }
  | { kind: "look"; itemId: number };

export function parseSurface(search: string): HostedSurface | null {
  const q = new URLSearchParams(search);
  switch (q.get("surface")) {
    case "panel":
      return { kind: "panel" };
    case "addphone":
      return { kind: "addPhone" };
    case "setup":
      return { kind: "setup" };
    case "tour":
      return { kind: "tour" };
    case "look": {
      const raw = q.get("item") ?? "";
      return /^\d+$/.test(raw) ? { kind: "look", itemId: Number(raw) } : null;
    }
    default:
      return null;
  }
}

export const hostedAction = (surface: HostedSurface): Action =>
  surface.kind === "setup" || surface.kind === "tour" ? { t: "setup-open" } : { t: "open-panel" };

export const hostedLeaving = (hosted: HostedSurface | null, mode: string): boolean =>
  hosted !== null && (mode === "strip" || mode === "rest");

export type InIsland = {
  action: Action;
  lookId: number | null;
  addPhone: boolean;
  tour: "replay" | null;
};

export const inIsland = (surface: HostedSurface): InIsland => ({
  action: hostedAction(surface),
  lookId: surface.kind === "look" ? surface.itemId : null,
  addPhone: surface.kind === "addPhone",
  tour: surface.kind === "tour" ? "replay" : null,
});
