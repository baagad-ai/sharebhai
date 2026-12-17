import type { BhaiState } from "../../ui";
import { emptyList, type EmptyAction, type KindFilter, type Section } from "../state";

export interface PanelEmptyAction {
  id: EmptyAction;
  label: string;
  variant: "primary" | "glass";
}

export interface PanelEmpty {
  bhai: BhaiState;
  heading: string;
  text: string;
  actions: PanelEmptyAction[];
}

const LABEL: Record<EmptyAction, string> = {
  pair: "Add your phone",
  phones: "Open Phones",
  all: "Show everything",
  clear: "Clear search",
};

export function panelEmpty(section: Section, q: string, deviceCount: number, filter: KindFilter = "all", blocked = false): PanelEmpty {
  if (q.trim()) {
    const e = emptyList(section, q, deviceCount);
    return { bhai: "glance", heading: e.heading, text: e.text, actions: [{ id: e.action, label: LABEL[e.action], variant: "primary" }] };
  }
  if (filter !== "all") {
    return {
      bhai: "glance",
      heading: "Nothing of this type",
      text: "Choose All to see everything.",
      actions: [{ id: "clear", label: LABEL.all, variant: "primary" }],
    };
  }
  if (section.kind === "all" && deviceCount > 0) {
    return {
      bhai: "rest",
      heading: "Nothing to show",
      text: "Copy something on this PC, or share from a paired phone. It appears here.",
      actions: blocked ? [] : [{ id: "phones", label: LABEL.phones, variant: "glass" }],
    };
  }
  if (section.kind === "all") {
    return {
      bhai: "sleepy",
      heading: "Nothing to show",
      text: "What you copy or share appears here, and opens in full.",
      actions: [
        { id: "pair", label: LABEL.pair, variant: "primary" },
        { id: "phones", label: LABEL.phones, variant: "glass" },
      ],
    };
  }
  const e = emptyList(section, q, deviceCount);
  return { bhai: "rest", heading: e.heading, text: e.text, actions: [{ id: e.action, label: LABEL[e.action], variant: "primary" }] };
}

export const selectedAside = (n: number): { title: string; text: string } => ({
  title: `${n} selected`,
  text: "Use the toolbar above to pin them, add them to a board or delete them.",
});
