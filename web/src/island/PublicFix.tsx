import { useEffect, useRef, useState } from "react";
import { makeNetworkPrivate, openLan } from "./api";
import { Banner } from "./panel/Banner";
import { PUBLIC_ASKS, PUBLIC_BODY, PUBLIC_RISK, PUBLIC_TITLE } from "./publicBlock";
import { PUBLIC_STEPS, fixLine, showsHandSteps, type Fix } from "./setupRules";
import { singleFlight } from "./singleFlight";
import { Button, Icon, LinkButton } from "../ui";
import styles from "./panel/Banner.module.css";

export interface ShareState {
  busy: boolean;
  error: string;
}

export interface PublicFixViewProps {
  where: "strip" | "panel" | "settings";
  fix: Fix;
  share: ShareState;
  onMakePrivate: () => void;
  onShareAnyway: () => void;
}

export function usePublicFix() {
  const [fix, setFix] = useState<Fix>({ busy: false, result: null });
  const [share, setShare] = useState<ShareState>({ busy: false, error: "" });
  const makePrivate = useRef(
    singleFlight(async () => {
      setFix({ busy: true, result: null });
      const result = await makeNetworkPrivate();
      if (result === "done") await openLan(false);
      setFix({ busy: false, result });
    }),
  );
  const shareAnyway = useRef(
    singleFlight(async () => {
      setShare({ busy: true, error: "" });
      const r = await openLan(true);
      setShare({ busy: false, error: r.ok ? "" : r.error });
    }),
  );
  useEffect(() => {
    const again = () => {
      if (document.visibilityState === "visible") void openLan(false);
    };
    window.addEventListener("focus", again);
    document.addEventListener("visibilitychange", again);
    return () => {
      window.removeEventListener("focus", again);
      document.removeEventListener("visibilitychange", again);
    };
  }, []);
  return {
    fix,
    share,
    onMakePrivate: () => void makePrivate.current(),
    onShareAnyway: () => void shareAnyway.current(),
  };
}

export function PublicFixView({ where, fix, share, onMakePrivate, onShareAnyway }: PublicFixViewProps) {
  const line = fixLine("network", fix);
  const settings = where === "settings";
  return (
    <Banner
      tone="warn"
      icon={<Icon name="wifi" size={24} />}
      title={PUBLIC_TITLE}
      action={
        <>
          {!settings && (
            <LinkButton disabled={share.busy || fix.busy} onClick={onShareAnyway}>
              Share anyway
            </LinkButton>
          )}
          <Button variant="primary" icon={<Icon name="shield" size={16} />} busy={fix.busy} onClick={onMakePrivate}>
            Make this network Private
          </Button>
        </>
      }
    >
      <p>
        {PUBLIC_BODY} {PUBLIC_ASKS}
      </p>
      {line && (
        <p className={styles.status} role="status">
          {line}
        </p>
      )}
      {showsHandSteps(fix) && (
        <ol className={styles.steps}>
          {PUBLIC_STEPS.map(([before, bold, after]) => (
            <li key={bold}>
              {before}
              <b>{bold}</b>
              {after}
            </li>
          ))}
        </ol>
      )}
      {share.error && (
        <p className={styles.error} role="alert">
          {share.error}
        </p>
      )}
      {settings && (
        <p className={styles.risk}>
          <LinkButton disabled={share.busy || fix.busy} onClick={onShareAnyway}>
            Share here anyway
          </LinkButton>{" "}
          {PUBLIC_RISK}
        </p>
      )}
    </Banner>
  );
}

export function PublicFix({ where }: { where: PublicFixViewProps["where"] }) {
  const state = usePublicFix();
  return <PublicFixView where={where} {...state} />;
}
