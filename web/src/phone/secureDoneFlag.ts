import { clearSecureDone, markSecureDone, secureDonePending, tabStore, type FlowStore } from "./secureFlow";

export class SecureDoneFlag {
  private listeners = new Set<() => void>();

  constructor(private readonly store: FlowStore) {}

  subscribe = (fn: () => void): (() => void) => {
    this.listeners.add(fn);
    return () => this.listeners.delete(fn);
  };

  pending = (): boolean => secureDonePending(this.store);

  mark(): void {
    markSecureDone(this.store);
    this.emit();
  }

  clear(): void {
    clearSecureDone(this.store);
    this.emit();
  }

  private emit(): void {
    for (const fn of this.listeners) fn();
  }
}

export const secureDoneFlag = new SecureDoneFlag(tabStore);
