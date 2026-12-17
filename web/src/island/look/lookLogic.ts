import type { FeedItem } from "../../shared/feed";
import { fmtBytes } from "../../shared/size";
import { senderOf } from "../cards/cardText";
import { savedTo } from "../peekText";
import { dayLabel } from "../state";

export type Preview = "image" | "video" | "pdf" | "plain";

export function previewOf(mime: string): Preview {
  if (mime.startsWith("image/")) return "image";
  if (mime.startsWith("video/")) return "video";
  if (mime === "application/pdf") return "pdf";
  return "plain";
}

export interface Fact {
  label: string;
  value: string;
  mono?: boolean;
}

export function lookFacts(item: FeedItem, o: { now: number; receiveDir?: string }): Fact[] {
  const file = item.file!;
  const time = new Date(item.createdAt).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", hour12: false });
  const facts: Fact[] = [
    { label: "From", value: senderOf(item) },
    { label: "Size", value: fmtBytes(file.size) },
    { label: "When", value: `${dayLabel(item.createdAt, o.now)}, ${time}` },
  ];
  if (item.direction === "phone->pc" && o.receiveDir) facts.push({ label: "Saved in", value: savedTo(o.receiveDir), mono: true });
  return facts;
}

export type LookStage = "preview" | "plain" | "missing" | "cannot";

export function lookStage(o: { preview: Preview; exists: boolean | null; loadFailed: boolean }): LookStage {
  if (o.exists === false) return "missing";
  if (o.loadFailed) return "cannot";
  return o.preview === "plain" ? "plain" : "preview";
}

const SETTLED = new Set(["done", "shelf", "offered", "failed"]);

export const needsExistsCheck = (item: FeedItem): boolean => !!item.file && SETTLED.has(item.file.state);
