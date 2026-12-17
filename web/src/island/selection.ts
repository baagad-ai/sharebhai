import { toggleSelect } from "./state";

export type SelectMode = "replace" | "toggle" | "range";

export interface Selection {
  ids: number[];
  anchor: number | null;
}

export function select(current: Selection, order: number[], id: number, mode: SelectMode): Selection {
  if (mode === "replace") return { ids: toggleSelect(current.ids, id, false), anchor: id };
  if (mode === "toggle") return { ids: toggleSelect(current.ids, id, true), anchor: id };
  const from = current.anchor === null ? -1 : order.indexOf(current.anchor);
  const to = order.indexOf(id);
  if (from < 0 || to < 0) return { ids: [id], anchor: id };
  return { ids: order.slice(Math.min(from, to), Math.max(from, to) + 1), anchor: current.anchor };
}

export function rangeTo(current: Selection, order: number[], id: number): Selection {
  return select(current, order, id, "range");
}

export function rangeStep(
  current: Selection,
  order: number[],
  from: number,
  delta: 1 | -1,
): { selection: Selection; target: number } | null {
  const at = order.indexOf(from);
  if (at < 0) return null;
  const target = order[Math.min(order.length - 1, Math.max(0, at + delta))];
  const base: Selection = current.anchor !== null && order.includes(current.anchor) ? current : { ids: [from], anchor: from };
  return { selection: select(base, order, target, "range"), target };
}

export function pruneSelection(current: Selection, listed: number[]): Selection {
  const shown = new Set(listed);
  const ids = current.ids.filter((id) => shown.has(id));
  const anchor = current.anchor !== null && shown.has(current.anchor) ? current.anchor : null;
  if (ids.length === current.ids.length && anchor === current.anchor) return current;
  return { ids, anchor };
}
