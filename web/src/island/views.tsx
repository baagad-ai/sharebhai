import { useContext } from "react";
import { FilesContext } from "./common";
import { Peeks, type PeekProps } from "./Peeks";

export { FilesProvider, type History } from "./common";
export { PairButtons, PairRows } from "./pairs";
export { Strip } from "./strip/Strip";
export { QuickLook } from "./look/QuickLook";
export { Panel } from "./panel/Panel";
export { Capsule as Rest } from "./Capsule";
export { DropView, PickView } from "./Trays";

export function PeekView(props: Omit<PeekProps, "onView" | "thumbFor">) {
  const ctx = useContext(FilesContext);
  return <Peeks {...props} onView={ctx.look} thumbFor={ctx.thumbFor} />;
}
