import { useMemo, useSyncExternalStore } from "react";
import type { Transfer } from "../shared/size";

export type Moving = Record<number, Transfer>;

export interface ProgressSource {
  subscribe: (fn: () => void) => () => void;
  getSnapshot: () => Moving;
}

const NONE: Moving = {};

export class ProgressStore implements ProgressSource {
  private all: Moving = NONE;
  private listeners = new Set<() => void>();

  subscribe = (fn: () => void): (() => void) => {
    this.listeners.add(fn);
    return () => this.listeners.delete(fn);
  };

  getSnapshot = (): Moving => this.all;

  set(t: Transfer): void {
    this.all = { ...this.all, [t.id]: t };
    this.emit();
  }

  keepOnly(ids: ReadonlySet<number>): void {
    const kept = Object.entries(this.all).filter(([id]) => ids.has(Number(id)));
    if (kept.length === Object.keys(this.all).length) return;
    this.all = kept.length === 0 ? NONE : Object.fromEntries(kept);
    this.emit();
  }

  private emit(): void {
    for (const fn of this.listeners) fn();
  }
}

export function staticProgress(all: Moving): ProgressSource {
  return { subscribe: () => () => {}, getSnapshot: () => all };
}

export function useMoving(source: ProgressSource): Moving {
  return useSyncExternalStore(source.subscribe, source.getSnapshot, source.getSnapshot);
}

export function useMovingOf(source: ProgressSource, id: number): Moving {
  const t = useSyncExternalStore(
    source.subscribe,
    () => source.getSnapshot()[id],
    () => source.getSnapshot()[id],
  );
  return useMemo(() => (t ? { [id]: t } : NONE), [id, t]);
}
