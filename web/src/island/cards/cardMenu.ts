import type { FeedItem } from "../../shared/feed";
import type { Transfer } from "../../shared/size";
import type { IconName, TargetTone } from "../../ui";
import { fileMenuOf } from "../state";

export type MenuId = "reveal" | "open" | "send" | "pin" | "board" | "unboard" | "delete";

export interface MenuRow {
  id: MenuId;
  label: string;
  icon: IconName;
  disabled?: boolean;
  note?: string;
  noteOf?: MenuId;
  trailing?: "chev";
  danger?: boolean;
  separatorBefore?: boolean;
}

export function cardMenuRows(item: FeedItem, live: Record<number, Transfer>): MenuRow[] {
  const menu = fileMenuOf(item, live);
  const rows: MenuRow[] = [];
  if (item.file) {
    const off = !menu.fileActions;
    rows.push(
      { id: "reveal", label: "Show in folder", icon: "folder", disabled: off, noteOf: menu.note ? "send" : undefined },
      { id: "open", label: "Open", icon: "open", disabled: off, noteOf: menu.note ? "send" : undefined },
      { id: "send", label: "Send to…", icon: "send", disabled: off, note: menu.note ?? undefined, trailing: "chev" },
    );
  }
  rows.push(
    { id: "pin", label: item.pinned ? "Unpin" : "Pin", icon: "pin" },
    { id: "board", label: item.board ? "Change board" : "Add to board", icon: "board" },
  );
  if (item.board) rows.push({ id: "unboard", label: `Remove from ${item.board}`, icon: "x" });
  rows.push({ id: "delete", label: "Delete", icon: "trash", danger: true, separatorBefore: true });
  return rows;
}

export interface SendTarget {
  id: string;
  title: string;
  sub?: string;
  icon: IconName;
  tone: TargetTone;
}

export function sendTargets(devices: { id: string; name: string; connected?: boolean }[], showReady: boolean): SendTarget[] {
  const phones: SendTarget[] = devices.map((d) => ({
    id: d.id,
    title: d.name,
    sub: d.connected ? (showReady ? "Ready" : undefined) : "waits",
    icon: "phone",
    tone: d.connected ? "default" : "away",
  }));
  if (devices.length > 1) phones.push({ id: "all", title: "All phones", icon: "phones", tone: "default" });
  return phones;
}
