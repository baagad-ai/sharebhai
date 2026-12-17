import { useEffect, useRef, useState } from "react";
import type { FeedItem } from "../shared/feed";
import { searchItems } from "./api";
import { singleFlight } from "./singleFlight";

export interface ServerQuery {
  q: string;
  board?: string;
  pinned?: boolean;
  filter?: string;
}

export interface Loaded {
  key: string;
  items: FeedItem[];
  next: number | null;
}

export function appendPage(cur: Loaded, page: { items: FeedItem[]; next: number | null }): Loaded {
  const seen = new Set(cur.items.map((i) => i.id));
  return { key: cur.key, items: [...cur.items, ...page.items.filter((i) => !seen.has(i.id))], next: page.next };
}

/**
 * Items from the server's saved history for a search or a board, newest first.
 * Starts over on a new query or when saved history changes (`rev`). Returns
 * null items until the first page for this query has arrived.
 */
export function useServerItems(query: ServerQuery | null, rev: number) {
  const [loaded, setLoaded] = useState<Loaded | null>(null);
  const [failedKey, setFailedKey] = useState("");
  const [tick, setTick] = useState(0);
  const key = JSON.stringify(query);

  useEffect(() => {
    if (!query) return;
    let dead = false;
    const t = setTimeout(
      async () => {
        const page = await searchItems({ ...query, limit: 100 });
        if (dead) return;
        if (page) {
          setFailedKey("");
          setLoaded({ key, items: page.items, next: page.next });
        } else setFailedKey(key);
      },
      query.q ? 180 : 0,
    );
    return () => {
      dead = true;
      clearTimeout(t);
    };
  }, [key, rev, tick]);

  const latest = useRef({ query, loaded, key });
  latest.current = { query, loaded, key };
  const more = useRef(
    singleFlight(async () => {
      const { query: q, loaded: cur, key: k } = latest.current;
      if (!q || !cur || cur.key !== k || cur.next === null) return;
      const page = await searchItems({ ...q, before: cur.next, limit: 100 });
      if (page) setLoaded((now) => (now && now.key === k ? appendPage(now, page) : now));
    }),
  );

  const ready = query && loaded && loaded.key === key ? loaded : null;
  return {
    items: ready ? ready.items : null,
    hasMore: !!ready && ready.next !== null,
    more: more.current,
    failed: !ready && failedKey === key,
    retry: () => {
      setFailedKey("");
      setTick((n) => n + 1);
    },
  };
}
