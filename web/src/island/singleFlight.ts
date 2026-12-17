export function singleFlight<T>(work: () => Promise<T>): () => Promise<T> {
  let pending: Promise<T> | null = null;
  return () => {
    if (pending) return pending;
    const run = work().finally(() => {
      pending = null;
    });
    pending = run;
    return run;
  };
}

export function lastWriteWins<V, R>(
  send: (value: V) => Promise<R>,
  onResult: (result: R) => void,
  options: { merge?: (queued: V, next: V) => V; onBusy?: (busy: boolean) => void } = {},
): (value: V) => Promise<void> {
  const merge = options.merge ?? ((_queued: V, next: V) => next);
  let flying = false;
  let queued: { value: V } | null = null;
  return async (value) => {
    if (flying) {
      queued = { value: queued ? merge(queued.value, value) : value };
      return;
    }
    flying = true;
    options.onBusy?.(true);
    try {
      let current = value;
      for (;;) {
        onResult(await send(current));
        if (!queued) break;
        current = queued.value;
        queued = null;
      }
    } finally {
      flying = false;
      options.onBusy?.(false);
    }
  };
}
