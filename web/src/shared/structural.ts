export function shareStructure<T>(prev: unknown, next: T): T {
  if (prev === next) return next;
  if (Array.isArray(next) && Array.isArray(prev)) {
    let same = prev.length === next.length;
    const out = next.map((n, i) => {
      const v = shareStructure(prev[i], n);
      if (v !== prev[i]) same = false;
      return v;
    });
    return (same ? prev : out) as T;
  }
  if (next !== null && prev !== null && typeof next === "object" && typeof prev === "object" && !Array.isArray(prev)) {
    const p = prev as Record<string, unknown>;
    const n = next as Record<string, unknown>;
    const keys = Object.keys(n);
    let same = Object.keys(p).length === keys.length;
    const out: Record<string, unknown> = {};
    for (const k of keys) {
      const v = shareStructure(p[k], n[k]);
      if (v !== p[k] || !(k in p)) same = false;
      out[k] = v;
    }
    return (same ? prev : out) as T;
  }
  return next;
}
