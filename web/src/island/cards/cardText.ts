import type { PairedDevice } from "../../pc/types";
import type { FeedItem } from "../../shared/feed";
import type { Transfer } from "../../shared/size";
import { fmtBytes } from "../../shared/size";
import type { IconName } from "../../ui";
import { sizeProgress } from "../peekText";
import { ago, deliveryLine, isLink, isMedia, isShelved, progressOf } from "../state";

export type CardKind = "Text" | "Link" | "Photo" | "Video" | "File";

export const senderOf = (i: FeedItem): string => (i.direction === "phone->pc" ? (i.fromDevice ?? "A phone") : "This PC");

export function kindLabel(item: FeedItem): CardKind {
  if (item.file) {
    if (item.file.mime.startsWith("image/")) return "Photo";
    return item.file.mime.startsWith("video/") ? "Video" : "File";
  }
  return isLink(item.text) ? "Link" : "Text";
}

export function kindIcon(item: FeedItem): IconName {
  switch (kindLabel(item)) {
    case "Photo":
      return "image";
    case "Video":
      return "video";
    case "File":
      return "file";
    case "Link":
      return "link";
    default:
      return "text";
  }
}

export interface MetaContext {
  now: number;
  live: Record<number, Transfer>;
  devices: PairedDevice[];
}

export const stateOf = (item: FeedItem, live: Record<number, Transfer>): string => live[item.id]?.state ?? item.file?.state ?? "";

export const isFailed = (item: FeedItem, live: Record<number, Transfer>): boolean => stateOf(item, live) === "failed";

export const failedLine = (item: FeedItem): string => {
  const name = item.file?.name ?? "this item";
  return item.direction === "pc->phone" ? `Couldn't send ${name}` : `Couldn't receive ${name}. Ask the phone to send it again.`;
};

const STARTED: Record<string, string> = { receiving: "Receiving", sending: "Sending" };
const FINISHED: Record<string, string> = { receiving: "Received", sending: "Sent" };

export function transitionLine(before: string | undefined, after: string, item: FeedItem): string {
  if (!before || before === after) return "";
  const name = item.file?.name ?? "this item";
  if (after === "failed") return failedLine(item);
  if (STARTED[after]) return `${STARTED[after]} ${name}`;
  if (after === "done" && FINISHED[before]) return `${FINISHED[before]} ${name}`;
  return "";
}

export const nameInRow = (item: FeedItem): boolean => !!item.file && (isShelved(item) || !isMedia(item.file.mime));

export const pickLabel = (item: FeedItem): string => `Select ${(item.file?.name ?? item.text).slice(0, 40)}`;

export function cardMeta(item: FeedItem, ctx: MetaContext): string {
  const file = item.file;
  const board = item.board ?? null;
  if (!file) {
    const head = item.direction === "phone->pc" ? `From ${senderOf(item)}` : "From this PC";
    return [`${head} · ${ago(item.createdAt, ctx.now)}`, board].filter(Boolean).join(" · ");
  }
  const state = stateOf(item, ctx.live);
  const other = item.fromDevice ?? ctx.devices.find((d) => d.id === item.deviceId)?.name ?? "a phone";
  if (state === "receiving" || state === "sending") {
    const { done, size } = progressOf(item, ctx.live);
    const dir = state === "sending" ? `To ${other}` : `From ${other}`;
    return [`${dir} · ${sizeProgress(done, size)}`, board].filter(Boolean).join(" · ");
  }
  const connected = !!ctx.devices.find((d) => d.id === item.deviceId)?.connected;
  if (isShelved(item)) return ["Kept on the shelf · choose a phone", board].filter(Boolean).join(" · ");
  const toPhone = item.direction === "pc->phone";
  const where =
    state === "failed"
      ? `${toPhone ? "To" : "From"} ${other}`
      : toPhone
        ? state === "done" && nameInRow(item)
          ? `To ${other}`
          : deliveryLine(item, connected, state)
        : other;
  const size = fmtBytes(file.size);
  const parts = toPhone && state === "done" && nameInRow(item) ? [where, size] : [nameInRow(item) ? "" : file.name, size, where];
  return [...parts, board].filter(Boolean).join(" · ");
}
