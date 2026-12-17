import type { FeedItem } from "../shared/feed";

export type ClipReport = { type: "clip"; id: number; state: "synced" | "copied" };

export function clipReports(items: FeedItem[], state: ClipReport["state"]): ClipReport[] {
  return items
    .filter((i) => i.direction === "pc->phone" && !i.file)
    .map((i) => ({ type: "clip", id: i.id, state }));
}
