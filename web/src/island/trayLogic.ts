import type { PickState } from "../pc/types";
import type { IconName } from "../ui/Icon/Icon";
import type { TargetTone } from "../ui/TargetList/TargetList";
import type { DropTarget } from "./state";

export const DROP_HINT = "Esc cancels";
export const PICK_HINT = "Arrow keys move · Enter sends";

export interface TargetLook {
  icon: IconName;
  tone: TargetTone;
}

export function targetLook(id: string, devices: { id: string; connected?: boolean }[]): TargetLook {
  if (id === "all") return { icon: "phones", tone: "default" };
  if (id === "shelf") return { icon: "shelf", tone: "default" };
  if (id === "add") return { icon: "plus", tone: "add" };
  const device = devices.find((d) => d.id === id);
  return { icon: "phone", tone: device && !device.connected ? "away" : "default" };
}

export function firstHot(targets: DropTarget[], devices: { id: string; connected?: boolean }[]): string {
  const phone = devices.find((d) => d.connected && targets.some((t) => t.id === d.id));
  return phone?.id ?? targets[0].id;
}

export function pickErrors(errors: PickState["errors"], targets: DropTarget[]): string[] {
  if (!errors) return [];
  const known = targets.map((t) => errors[t.id]).filter((line): line is string => !!line);
  const ids = new Set(targets.map((t) => t.id));
  const other = Object.entries(errors)
    .filter(([id]) => !ids.has(id))
    .map(([, line]) => line);
  return [...new Set([...known, ...other])];
}

export function draggedLabel(files: { name: string; more: number } | null): { name: string; more: number } | null {
  if (!files || !files.name) return null;
  return { name: files.name, more: Math.max(0, Math.floor(files.more)) };
}
