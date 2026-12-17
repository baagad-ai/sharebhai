import type { ReactNode } from "react";
import styles from "./Banner.module.css";

export function Banner({
  tone,
  icon,
  title,
  action,
  children,
}: {
  tone: "ok" | "warn";
  icon: ReactNode;
  title: string;
  action?: ReactNode;
  children?: ReactNode;
}) {
  return (
    <section data-ui="banner" data-tone={tone} className={styles.banner} aria-label={title}>
      <span className={styles.icon} aria-hidden="true">
        {icon}
      </span>
      <div className={styles.text}>
        <b className={styles.title}>{title}</b>
        {children}
      </div>
      {action && <div className={styles.action}>{action}</div>}
    </section>
  );
}
