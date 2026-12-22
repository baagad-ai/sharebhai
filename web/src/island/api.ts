// Saved-history calls. Every POST goes through pc/api (X-PS header, loopback).
import { post } from "../pc/api";
import type { FeedItem } from "../shared/feed";
import type { ElevateResult } from "./setupRules";

export const pinItems = (ids: number[], pinned: boolean) => post("/pc/api/items/pin", { ids, pinned });
/** An empty name takes the items off their board. */
export const boardItems = (ids: number[], board: string) => post("/pc/api/items/board", { ids, board });
export const deleteItems = (ids: number[]) => post("/pc/api/items/delete", { ids });
export const clearUnpinned = () => post("/pc/api/items/clear-unpinned", {});

export const thumbUrl = (id: number) => `/pc/api/files/${id}/thumb`;
export const contentUrl = (id: number) => `/pc/api/files/${id}/content`;
export const openFile = (id: number) => post(`/pc/api/files/${id}/open`);
export const revealFile = (id: number) => post(`/pc/api/files/${id}/reveal`);
export const cancelFile = (id: number) => post(`/pc/api/files/${id}/cancel`);
/** Offer a received file to one device, several, or all. */
export const sendFile = (id: number, target: "all" | string[]) =>
  post(`/pc/api/files/${id}/send`, target === "all" ? { all: true } : { devices: target });

export const webReady = () => post("/pc/api/island/web", { event: "ready" });
export const webLeave = (to: "strip" | "rest") => post("/pc/api/island/web", { event: "leave", to });

export const retryItem = (id: number) => post(`/pc/api/items/${id}/retry`);

export const openUrl = (url: string) => post("/pc/api/open-url", { url });

export async function fileExists(id: number): Promise<boolean | null> {
  try {
    const r = await fetch(`/pc/api/files/${id}/exists`);
    if (!r.ok) return null;
    return ((await r.json()) as { exists: boolean }).exists;
  } catch {
    return null;
  }
}

/** Ask the PC to open its folder dialog. `dir` is null when the person cancelled. */
export async function pickReceiveDir(): Promise<{ ok: true; dir: string | null } | { ok: false; error: string }> {
  const r = await post("/pc/api/receive-dir/pick");
  if (!r.ok) return r;
  if (r.response.status === 204) return { ok: true, dir: null };
  const body = (await r.response.json()) as { receiveDir?: string };
  return { ok: true, dir: body.receiveDir ?? null };
}

/** Open the network address: the step after which Windows may ask about the firewall. */
export const askToSecure = (id: string) => post(`/pc/api/devices/${encodeURIComponent(id)}/secure`);
export const openLan = (allowPublic = false) => post("/pc/api/lan/open", allowPublic ? { allowPublic: true } : undefined);

export const forgetPublicNetworks = () => post("/pc/api/lan/forget-public");

/** Open Windows' Allowed apps page (the PC decides what to open). */
export const openFirewallSettings = () => post("/pc/api/firewall/open-settings");

async function elevate(path: string): Promise<ElevateResult> {
  const r = await post(path);
  if (!r.ok) return "failed";
  try {
    const body = (await r.response.json()) as { result?: string };
    return body.result === "done" || body.result === "declined" ? body.result : "failed";
  } catch {
    return "failed";
  }
}

export const allowFirewall = () => elevate("/pc/api/firewall/allow");

export const makeNetworkPrivate = () => elevate("/pc/api/network/make-private");

export async function fetchFirewall(): Promise<{ state: string; network: string; publicAllowed: boolean } | null> {
  try {
    const r = await fetch("/pc/api/firewall");
    return r.ok ? ((await r.json()) as { state: string; network: string; publicAllowed: boolean }) : null;
  } catch {
    return null;
  }
}

export type ItemFilter = "media" | "files" | "received" | "sent" | "text" | "links";

export interface Page {
  items: FeedItem[];
  /** Pass as `before` for the next page; null on the last one. */
  next: number | null;
}

export async function searchItems(p: {
  q?: string;
  board?: string;
  pinned?: boolean;
  before?: number;
  limit?: number;
  filter?: string;
}): Promise<Page | null> {
  const qs = new URLSearchParams();
  if (p.q) qs.set("q", p.q);
  if (p.board) qs.set("board", p.board);
  if (p.pinned) qs.set("pinned", "true");
  if (p.filter) qs.set("filter", p.filter);
  if (p.before) qs.set("before", String(p.before));
  qs.set("limit", String(p.limit ?? 100));
  try {
    const r = await fetch(`/pc/api/items?${qs}`);
    return r.ok ? ((await r.json()) as Page) : null;
  } catch {
    return null;
  }
}
