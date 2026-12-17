import type { ReactNode } from "react";
import styles from "./SectionLabel.module.css";

export function SectionLabel({
  as: Tag = "span",
  count,
  children,
}: {
  as?: "h2" | "h3" | "span";
  count?: number;
  children: ReactNode;
}) {
  return (
    <Tag data-ui="section-label" className={styles.label}>
      <span>{children}</span>
      {count !== undefined && <span className={styles.count}>{count}</span>}
    </Tag>
  );
}
