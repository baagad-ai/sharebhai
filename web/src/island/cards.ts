import type { FeedItem } from "../shared/feed";
import type { Transfer } from "../shared/size";
import { FILES_STAY, isShelved } from "./state";

export type CardAction = "copy" | "view" | "cancel" | "send-to" | "remove" | "retry" | "more";
export type CopyState = "idle" | "ok" | "fail";

export function cardActionsFor(item: FeedItem, live: Record<number, Transfer>): CardAction[] {
  if (isShelved(item)) return ["send-to", "remove"];
  const file = item.file;
  if (!file) return ["copy", "more"];
  const state = live[item.id]?.state ?? file.state;
  if (state === "receiving" || state === "sending") return ["cancel", "more"];
  if (state === "done") return ["view", "more"];
  if (state === "failed") return item.direction === "pc->phone" ? ["retry", "more"] : ["more"];
  return ["more"];
}

export const copyStatus = (state: CopyState): string =>
  state === "fail" ? "Could not copy. Select the text and press Ctrl+C." : "";

export interface ConfirmCopy {
  question: string;
  detail: string;
  safeLabel: string;
  riskyLabel: string;
}

export function deleteCopy(item: FeedItem): ConfirmCopy {
  const file = item.file;
  return {
    question: file ? `Delete ${file.name}?` : "Delete this item?",
    detail: file ? `Removes it from history only. ${FILES_STAY}` : "Removes it from history.",
    safeLabel: "Keep it",
    riskyLabel: "Yes, delete",
  };
}

export function bulkDeleteCopy(count: number): ConfirmCopy {
  return {
    question: `Delete ${count} items from history?`,
    detail: "Files stay on this PC.",
    safeLabel: "Keep",
    riskyLabel: `Yes, delete ${count}`,
  };
}
