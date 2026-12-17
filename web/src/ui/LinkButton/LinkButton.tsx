import type { ButtonHTMLAttributes } from "react";
import styles from "./LinkButton.module.css";

export type LinkButtonProps = Omit<ButtonHTMLAttributes<HTMLButtonElement>, "type">;

export function LinkButton(props: LinkButtonProps) {
  return <button {...props} type="button" data-ui="link-button" className={styles.link} />;
}
