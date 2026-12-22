import type { BhaiEnergy, PendingRequest, PickState } from "../pc/types";
import type { FeedItem } from "../shared/feed";
import { fmtBytes, type Transfer } from "../shared/size";
import { applyEnergy, type BhaiState } from "../ui/bhai";
import type { ButtonVariant } from "../ui/Button/Button";
import type { IconName } from "../ui/Icon/Icon";
import type { TargetTone } from "../ui/TargetList/TargetList";
import type { Lead } from "./capsuleView";
import { middleEllipsis, noticePeek, pairSub, peekSub, peekTitle, savedTo, sizeProgress } from "./peekText";
import { dropTargets, isLink, linkParts, pickHeading, pickTargets, type DropTarget, type Peek } from "./state";
import { DROP_HINT, PICK_HINT, draggedLabel, firstHot, pickErrors, targetLook } from "./trayLogic";

export const PEEK_NAME_MAX = 34;
export const PICK_NAME_MAX = 44;

export type ActionId =
  | { kind: "deny" }
  | { kind: "allow" }
  | { kind: "copy" }
  | { kind: "open" }
  | { kind: "showInFolder" }
  | { kind: "view"; itemId: number }
  | { kind: "cancelTransfer"; transferId: number }
  | { kind: "cancelPick" };

export interface ButtonModel {
  action: ActionId;
  label: string;
  icon?: IconName;
  variant: ButtonVariant;
  disabled: boolean;
}

export type PeekKind = "item" | "pair" | "notice" | "sending" | "missed" | "folder" | "copied" | "blocked";
export type PeekBody =
  | { kind: "none" }
  | { kind: "text"; text: string }
  | { kind: "link"; host: string; rest: string }
  | { kind: "thumb"; itemId: number }
  | { kind: "progress"; value: number; label: string }
  | { kind: "code"; code: string };

export interface PeekModel {
  kind: PeekKind;
  role: "status" | "alertDialog";
  label?: string;
  lead: Lead;
  title: string;
  fullTitle?: string;
  sub?: string;
  body: PeekBody;
  errors: string[];
  actions: ButtonModel[];
  held: boolean;
}

export interface TargetModel {
  id: string;
  title: string;
  sub: string;
  icon: IconName;
  tone: TargetTone;
}

export interface DropModel {
  face?: BhaiState;
  title: string;
  chip?: { name: string; more: number };
  hint: string;
  targets: TargetModel[];
  hot?: string;
}

export interface PickModel {
  face?: BhaiState;
  heading: string;
  shownHeading: string;
  skipped?: string;
  cancel: ButtonModel;
  targets: TargetModel[];
  hot?: string;
  busy: boolean;
  errors: string[];
  hint: string;
}

export interface Look {
  showBhai: boolean;
  energy: BhaiEnergy;
  reducedMotion: boolean;
}

export type CopyState = "idle" | "done" | "failed";

export interface PeekViewInput extends Look {
  peek: Peek;
  item?: FeedItem | null;
  request?: PendingRequest | null;
  toClipboard: boolean;
  receiveDir?: string | null;
  sending?: Transfer | null;
  copy: CopyState;
  error?: string | null;
  busy: boolean;
  held: boolean;
  now: number;
}

const button = (action: ActionId, label: string, icon: IconName | undefined, variant: ButtonVariant, disabled = false): ButtonModel => ({
  action,
  label,
  icon,
  variant,
  disabled,
});

export function peekView(i: PeekViewInput): PeekModel | null {
  const lead = (state: BhaiState, icon: IconName): Lead =>
    i.showBhai ? { kind: "bhai", state: applyEnergy(state, i.energy, i.reducedMotion) } : { kind: "icon", name: icon };
  const errors = (lines: string[]) => (i.error ? [...lines, i.error] : lines);
  const held = i.held;

  if (i.peek.kind === "pair") {
    const request = i.request;
    if (!request) return null;
    return {
      kind: "pair",
      role: "alertDialog",
      label: "A device wants to connect",
      lead: lead("surprised", "phone"),
      title: `${request.deviceName} wants to connect`,
      sub: pairSub(request.code),
      body: { kind: "code", code: request.code },
      errors: errors([]),
      actions: [
        button({ kind: "deny" }, "Deny", undefined, "glass", i.busy),
        button({ kind: "allow" }, "Allow", "check", "primary", i.busy),
      ],
      held,
    };
  }

  if (i.peek.kind === "notice") {
    const text = i.peek.text;
    const n = noticePeek(text);
    const progress = n.state === "busy" ? i.sending : null;
    const kind: PeekKind =
      n.state === "busy" ? "sending" : n.state === "glance" ? "missed" : n.state === "worried" && text.startsWith("Folders") ? "folder" : "notice";
    return {
      kind,
      role: "status",
      lead: lead(n.state, n.state === "worried" ? "alert" : "send"),
      title: n.title,
      sub: progress ? sizeProgress(progress.done, progress.size) : n.sub,
      body: progress
        ? { kind: "progress", value: Math.fround(progress.size > 0 ? (progress.done / progress.size) * 100 : 0), label: `Sending ${progress.name}` }
        : { kind: "none" },
      errors: errors([]),
      actions: progress ? [button({ kind: "cancelTransfer", transferId: progress.id }, "Cancel", undefined, "quiet")] : [],
      held,
    };
  }

  const item = i.item;
  if (!item) return null;
  if (item.file) {
    const folder = i.receiveDir ? savedTo(i.receiveDir) : "";
    const place = folder ? ` · saved to ${folder}` : "";
    return {
      kind: "item",
      role: "status",
      lead: lead("happy", "file"),
      title: middleEllipsis(item.file.name, PEEK_NAME_MAX),
      fullTitle: item.file.name,
      sub: `From ${item.fromDevice ?? "a phone"} · ${fmtBytes(item.file.size)}${place}`,
      body: item.file.thumb ? { kind: "thumb", itemId: item.id } : { kind: "none" },
      errors: errors([]),
      actions: [
        button({ kind: "showInFolder" }, "Show in folder", "folder", "glass"),
        button({ kind: "view", itemId: item.id }, "View", "eye", "primary"),
      ],
      held,
    };
  }

  const link = isLink(item.text);
  const [state, kind]: [BhaiState, PeekKind] =
    i.copy === "done" ? ["happy", "copied"] : i.copy === "failed" ? ["worried", "blocked"] : ["glance", "item"];
  const copy =
    i.copy === "done"
      ? button({ kind: "copy" }, "Copied", undefined, "done")
      : button({ kind: "copy" }, "Copy", "copy", link || i.copy === "failed" ? "glass" : "primary");
  const actions = link ? [copy, button({ kind: "open" }, "Open", "open", "primary")] : [copy];
  const parts = linkParts(item.text);
  return {
    kind,
    role: "status",
    lead: lead(state, link ? "link" : "text"),
    title: peekTitle(item),
    sub: peekSub(item, { toClipboard: i.toClipboard, copyFailed: i.copy === "failed", now: i.now }),
    body: link ? { kind: "link", host: parts.host, rest: parts.rest } : { kind: "text", text: item.text },
    errors: errors(i.copy === "failed" ? ["Could not copy. Select the text and press Ctrl+C."] : []),
    actions,
    held,
  };
}

export type Device = { id: string; name: string; connected?: boolean };

const targetModels = (list: DropTarget[], devices: Device[]): TargetModel[] =>
  list.map((t) => {
    const look = targetLook(t.id, devices);
    return { id: t.id, title: t.title, sub: t.line, icon: look.icon, tone: look.tone };
  });

const face = (state: BhaiState, look: Look): BhaiState | undefined =>
  look.showBhai ? applyEnergy(state, look.energy, look.reducedMotion) : undefined;

export function dropView(devices: Device[], hot: string | null, files: { name: string; more: number } | null, look: Look): DropModel {
  return {
    face: face("glance", look),
    title: "Drop to send",
    chip: draggedLabel(files) ?? undefined,
    hint: DROP_HINT,
    targets: targetModels(dropTargets(devices), devices),
    hot: hot ?? undefined,
  };
}

export function pickView(pick: PickState, devices: Device[], failure: string | null, busy: boolean, look: Look): PickModel {
  const list = pickTargets(devices);
  const errors = pickErrors(pick.errors, list);
  if (failure && !errors.includes(failure)) errors.push(failure);
  const skipped =
    pick.folders === 0 ? undefined : `${pick.folders === 1 ? "1 folder" : `${pick.folders} folders`} skipped. Only files can be sent.`;
  return {
    face: face(devices.length === 0 ? "sleepy" : "glance", look),
    heading: pickHeading(pick),
    shownHeading: pickHeading({ ...pick, name: middleEllipsis(pick.name, PICK_NAME_MAX) }),
    skipped,
    cancel: button({ kind: "cancelPick" }, "Cancel · Esc", undefined, "quiet"),
    targets: targetModels(list, devices),
    hot: firstHot(list, devices),
    busy,
    errors,
    hint: PICK_HINT,
  };
}
