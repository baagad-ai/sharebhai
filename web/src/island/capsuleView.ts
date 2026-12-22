import type { FeedItem } from "../shared/feed";
import { percent, type Transfer } from "../shared/size";
import type { PairedDevice, SendOutcome } from "../pc/types";
import {
  applyEnergy,
  mayWink,
  resolveBhai,
  type BhaiEnergy,
  type BhaiState,
} from "../ui/bhai";
import type { IconName } from "../ui/Icon/Icon";
import { linkParts, isLink } from "./state";
import { PUBLIC_CAPSULE } from "./publicBlock";

export const CONNECTING = "Connecting";
export const RECONNECTING = "Reconnecting";

export type Right = "pct" | "none" | "retry" | "fix";
export type Tone = "normal" | "dim" | "bad" | "warn";
export type Lead = { kind: "bhai"; state: BhaiState } | { kind: "icon"; name: IconName };

export interface CapsuleView {
  lead: Lead;
  text: string;
  em?: string;
  tone: Tone;
  right: Right;
  pct?: number;
  phones: number;
  transfer: boolean;
  error: boolean;
}

export interface Glance {
  text: string;
  em?: string;
}

export const capsuleShape = (v: CapsuleView): string =>
  `${Math.min(v.phones, 2)}:${v.text === "" ? "bare" : "text"}:${v.right}`;

export interface Reaction {
  state: "happy" | "wink";
  text: string;
}

export interface Failed {
  text: string;
  itemId: number;
}

export interface CapsuleInput {
  loaded: boolean;
  live: boolean;
  sharingOn: boolean;
  devices: PairedDevice[];
  showBhai: boolean;
  energy: BhaiEnergy;
  reducedMotion: boolean;
  blink: boolean;
  moving: Transfer[];
  pendingNames: string[];
  failed: Failed | null;
  reaction: Reaction | null;
  glance: Glance | null;
  notice?: string;
  last: FeedItem | null;
  publicBlocked: boolean;
}

const mediaWord = (mime: string) => (mime.startsWith("image/") ? "Photo" : mime.startsWith("video/") ? "Video" : "File");

export function kindWord(item: FeedItem): string {
  if (item.file) return mediaWord(item.file.mime);
  return isLink(item.text) ? "Link" : "Text";
}

export function itemLabel(item: FeedItem): string {
  const who = item.fromDevice;
  if (item.direction === "phone->pc") return `${kindWord(item)} from ${who ?? "a phone"}`;
  return who ? `${kindWord(item)} to ${who}` : `${kindWord(item)} from this PC`;
}

const itemIcon = (item: FeedItem): IconName => {
  if (item.file) return item.file.mime.startsWith("image/") ? "image" : item.file.mime.startsWith("video/") ? "video" : "file";
  return isLink(item.text) ? "link" : "text";
};

export function itemContent(item: FeedItem): string {
  if (item.file) return item.file.name;
  const { host, rest } = linkParts(item.text);
  return `${host}${rest}`;
}

export function capsuleView(i: CapsuleInput): CapsuleView {
  const phoneConnected = i.devices.some((d) => d.connected);
  const moving = i.live ? i.moving : [];
  const here = (state: BhaiState): Lead => {
    if (i.showBhai) return { kind: "bhai", state: applyEnergy(state, i.energy, i.reducedMotion) };
    return { kind: "icon", name: plainIcon(state) };
  };
  const plainIcon = (state: BhaiState): IconName => {
    if (state === "worried") return "alert";
    if (state === "surprised") return "phone";
    if (state === "busy") return i.last ? itemIcon(i.last) : "file";
    if (state === "happy" || state === "wink") return "check";
    return i.last ? itemIcon(i.last) : "phone";
  };
  const base = (
    state: BhaiState,
    text: string,
    tone: Tone,
    right: Right,
    extra: Partial<CapsuleView> = {},
  ): CapsuleView => ({
    lead: here(state),
    text,
    tone,
    right,
    phones: 0,
    transfer: false,
    error: false,
    ...extra,
  });

  if (!i.loaded) return base("sleepy", CONNECTING, "dim", "none");
  if (!i.live) return base("sleepy", RECONNECTING, "dim", "none");

  const state = resolveBhai({
    error: !!i.failed,
    surprised: i.pendingNames.length > 0,
    busy: moving.length > 0,
    happy: i.reaction?.state === "happy",
    wink: i.reaction?.state === "wink",
    glance: !!i.glance,
    phoneConnected,
    sharingOn: i.sharingOn,
  });

  if (i.failed) return base(state, i.failed.text, "bad", "retry", { error: true });
  if (i.pendingNames.length > 0) return base(state, `${i.pendingNames[0]} wants to connect`, "normal", "none");
  if (moving.length > 0) {
    const done = moving.reduce((sum, t) => sum + percent(t.done, t.size), 0) / moving.length;
    const text = moving.length > 1 ? `${moving.length} files moving` : moving[0].name;
    return base("busy", text, "normal", "pct", { pct: Math.floor(done), transfer: true });
  }
  if (i.reaction) return base(state, i.reaction.text, "normal", "none");
  if (i.publicBlocked) return base("worried", PUBLIC_CAPSULE, "warn", "fix");
  if (i.glance) return base(state, i.glance.text, "normal", "none", { em: i.glance.em });
  if (i.notice) return base(state === "sleepy" ? "sleepy" : "rest", i.notice, "dim", "none");
  const blinking = i.blink && state === "rest";
  return base(blinking ? "blink" : state, "", "normal", "none", {
    phones: i.devices.filter((d) => d.connected).length,
  });
}

export function sendReaction(outcome: SendOutcome, seenId: number): Reaction | null {
  if (outcome.kind !== "sent" || outcome.id <= seenId) return null;
  return { state: "happy", text: outcome.text };
}

export function failedSend(outcome: SendOutcome, feed: FeedItem[]): Failed | null {
  if (outcome.kind !== "failed" || outcome.itemId === null) return null;
  const item = feed.find((f) => f.id === outcome.itemId);
  return item?.file?.state === "failed" ? { text: outcome.text, itemId: outcome.itemId } : null;
}

export function pairedReaction(
  known: ReadonlySet<string>,
  devices: PairedDevice[],
  lastWinkAt: number,
  previous: BhaiState | null,
  now: number,
): Reaction | null {
  const fresh = devices.filter((d) => !known.has(d.id));
  if (fresh.length === 0) return null;
  const name = fresh[fresh.length - 1].name;
  const wink = mayWink(lastWinkAt > 0 ? lastWinkAt : null, previous, now);
  return { state: wink ? "wink" : "happy", text: `${name} is connected` };
}
