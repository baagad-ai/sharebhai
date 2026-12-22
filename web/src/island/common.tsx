import { createContext, useContext, useEffect, useRef } from "react";
import type { FeedItem } from "../shared/feed";
import type { BhaiEnergy, ClipState, PairedDevice, PcState } from "../pc/types";
import { staticProgress, useMoving, useMovingOf, type ProgressSource } from "../pc/progressStore";
import { Icon, type IconName, type IconSize } from "../ui";
import { fileIconKind } from "./state";

export interface FilesCtx {
  progress: ProgressSource;
  devices: PairedDevice[];
  clips?: Record<string, Record<string, ClipState>>;
  look: (id: number) => void;
  receiveDir?: string;
  showBhai?: boolean;
  energy?: BhaiEnergy;
  thumbFor?: (id: number) => string | undefined;
  contentFor?: (id: number) => string | undefined;
}
export const FilesContext = createContext<FilesCtx>({ progress: staticProgress({}), devices: [], look: () => {} });
export const NOW_MS = 60_000;

export const FilesProvider = FilesContext.Provider;

export const useAllProgress = () => useMoving(useContext(FilesContext).progress);
export const useProgressOf = (id: number) => useMovingOf(useContext(FilesContext).progress, id);

const FILE_ICON: Record<ReturnType<typeof fileIconKind>, IconName> = { photo: "image", video: "video", file: "file" };

export function FileIcon({ mime, size = 24 }: { mime: string; size?: IconSize }) {
  return <Icon name={FILE_ICON[fileIconKind(mime)]} size={size} />;
}

export const extOf = (name: string) => (name.includes(".") ? name.split(".").pop()!.slice(0, 5).toUpperCase() : "");

export function DeviceIcon({ size = 24 }: { size?: IconSize }) {
  return <Icon name="phone" size={size} />;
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
