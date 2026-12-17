export interface FeedItem {
  id: number;
  direction: "phone->pc" | "pc->phone";
  kind: string;
  text: string;
  createdAt: number;
  fromDevice?: string;
  /** Saved history: pinned items never expire. */
  pinned?: boolean;
  /** Free-text board name. */
  board?: string;
  /** For a file: the paired device it came from or is for. */
  deviceId?: string;
  file?: FileMeta;
}

/** What a page may know about a file. The path on the PC is never sent. */
export interface FileMeta {
  name: string;
  size: number;
  mime: string;
  /** receiving, sending, offered or done. */
  state: string;
  /** A thumbnail was made on the PC. */
  thumb: boolean;
}

/**
 * Adds items the feed has not seen, keeps ids ascending and caps the length by
 * dropping the oldest. Returns the same array when nothing is new, so React can
 * skip the render.
 */
export function mergeFeed(current: FeedItem[], incoming: FeedItem[], max = 200): FeedItem[] {
  const seen = new Set(current.map((i) => i.id));
  const fresh: FeedItem[] = [];
  for (const item of incoming) {
    if (seen.has(item.id)) continue;
    seen.add(item.id);
    fresh.push(item);
  }
  if (fresh.length === 0) return current;
  const merged = [...current, ...fresh].sort((a, b) => a.id - b.id);
  return merged.length > max ? merged.slice(merged.length - max) : merged;
}
