import type { BhaiState } from "../../ui";

export interface StripEmpty {
  face: BhaiState;
  heading: string;
  text: string;
  action: "pair" | "clear" | "all" | null;
  actionLabel: string;
}

export interface StripEmptyInput {
  tab: "recent" | "pinned";
  query: string;
  searching: boolean;
  deviceCount: number;
  filter: "all" | "media" | "files";
}

export function stripEmpty({ tab, query, searching, deviceCount, filter }: StripEmptyInput): StripEmpty {
  const q = query.trim();
  if (q && searching) return { face: "rest", heading: "Searching", text: "Looking through your history.", action: null, actionLabel: "" };
  if (q) {
    return { face: "glance", heading: `Nothing matches "${q}"`, text: "Try fewer words.", action: "clear", actionLabel: "Clear search" };
  }
  if (filter !== "all") {
    const what = filter === "media" ? "photos or videos" : "files";
    return {
      face: "rest",
      heading: tab === "pinned" ? `No ${what} pinned yet` : `No ${what} yet`,
      text: "Show all to see everything.",
      action: "all",
      actionLabel: "Show all",
    };
  }
  if (tab === "pinned") {
    return { face: "rest", heading: "Nothing pinned yet", text: "Use More on a card to pin it.", action: null, actionLabel: "" };
  }
  if (deviceCount === 0) {
    return {
      face: "sleepy",
      heading: "Pair a phone to start sending",
      text: "Scan a code with its camera. It takes a minute.",
      action: "pair",
      actionLabel: "Add your phone",
    };
  }
  return {
    face: "rest",
    heading: "Nothing shared yet",
    text: "Copy something on this PC, or send text from a paired phone.",
    action: null,
    actionLabel: "",
  };
}
