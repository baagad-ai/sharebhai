export async function cancelPairRequest(requestId: string): Promise<boolean> {
  try {
    const r = await fetch(`/api/pair/${encodeURIComponent(requestId)}`, { method: "DELETE" });
    return r.ok;
  } catch {
    return false;
  }
}

interface RequestStore {
  getItem(key: string): string | null;
  removeItem(key: string): void;
}

export async function cancelWaiting(store: RequestStore, cancel: (id: string) => Promise<boolean> = cancelPairRequest): Promise<void> {
  const raw = store.getItem("ps_request");
  store.removeItem("ps_request");
  if (raw === null) return;
  let id: unknown;
  try {
    id = (JSON.parse(raw) as { id?: unknown }).id;
  } catch {
    return;
  }
  if (typeof id === "string") await cancel(id);
}
