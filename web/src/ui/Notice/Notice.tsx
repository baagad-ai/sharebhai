import type { ReactNode } from "react";
import styles from "./Notice.module.css";

export type NoticeTone = "info" | "warn" | "bad" | "ok";

export interface NoticeProps {
  tone: NoticeTone;
  title: string;
  icon?: ReactNode;
  action?: ReactNode;
  children?: ReactNode;
}

export function Notice({ tone, title, icon, action, children }: NoticeProps) {
  return (
    <div role={tone === "bad" ? "alert" : "status"} data-ui="notice" data-tone={tone} className={styles.notice}>
      {icon && (
        <span className={styles.icon} aria-hidden="true">
          {icon}
        </span>
      )}
      <div className={styles.text}>
        <strong className={styles.title}>{title}</strong>
        {children && <p className={styles.body}>{children}</p>}
      </div>
      {action && <div className={styles.action}>{action}</div>}
    </div>
  );
}
