import { createContext, useEffect, useRef, useState } from "react";
import type { FeedItem } from "../shared/feed";
import type { BhaiEnergy, ClipState, PairedDevice, PcState } from "../pc/types";
import type { Transfer } from "../shared/size";
import { Icon, type IconName, type IconSize } from "../ui";
import { fileIconKind } from "./state";

export interface FilesCtx {
  progress: Record<number, Transfer>;
  devices: PairedDevice[];
  clips?: Record<string, Record<string, ClipState>>;
  look: (id: number) => void;
  receiveDir?: string;
  showBhai?: boolean;
  energy?: BhaiEnergy;
  thumbFor?: (id: number) => string | undefined;
  contentFor?: (id: number) => string | undefined;
}
export const FilesContext = createContext<FilesCtx>({ progress: {}, devices: [], look: () => {} });
export const FilesProvider = FilesContext.Provider;

const FILE_ICON: Record<ReturnType<typeof fileIconKind>, IconName> = { photo: "image", video: "video", file: "file" };

export function FileIcon({ mime, size = 24 }: { mime: string; size?: IconSize }) {
  return <Icon name={FILE_ICON[fileIconKind(mime)]} size={size} />;
}

export const extOf = (name: string) => (name.includes(".") ? name.split(".").pop()!.slice(0, 5).toUpperCase() : "");

export function DeviceIcon({ size = 24 }: { size?: IconSize }) {
  return <Icon name="phone" size={size} />;
}

export function useNow(active: boolean): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (!active) return;
    setNow(Date.now());
    const t = setInterval(() => setNow(Date.now()), 30_000);
    return () => clearInterval(t);
  }, [active]);
  return now;
}

export { senderOf as from } from "./cards/cardText";

export interface History {
  feed: FeedItem[];
  boards: PcState["boards"];
  counts: PcState["historyCounts"];
  rev: number;
  retentionDays: number;
  retentionCount: number;
}

export function useSlashSearch(active: boolean) {
  const ref = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (!active) return;
    const key = (e: KeyboardEvent) => {
      const t = e.target;
      const typing = t instanceof HTMLInputElement || t instanceof HTMLTextAreaElement;
      if (e.key === "/" && !typing) {
        e.preventDefault();
        ref.current?.focus();
      }
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [active]);
  return ref;
}
