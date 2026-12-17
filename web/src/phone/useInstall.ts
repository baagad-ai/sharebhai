import { useCallback, useEffect, useState } from "react";

interface InstallEvent extends Event {
  prompt(): Promise<void>;
}

export const INSTALL_DISMISSED = "ps_install_dismissed";

export function isStandalone(): boolean {
  return window.matchMedia("(display-mode: standalone)").matches;
}

export function useInstall(secure: boolean) {
  const [event, setEvent] = useState<InstallEvent | null>(null);
  const [dismissed, setDismissed] = useState(() => localStorage.getItem(INSTALL_DISMISSED) === "1");

  useEffect(() => {
    if (!secure) return;
    const onPrompt = (e: Event) => {
      e.preventDefault();
      setEvent(e as InstallEvent);
    };
    const onInstalled = () => setEvent(null);
    window.addEventListener("beforeinstallprompt", onPrompt);
    window.addEventListener("appinstalled", onInstalled);
    return () => {
      window.removeEventListener("beforeinstallprompt", onPrompt);
      window.removeEventListener("appinstalled", onInstalled);
    };
  }, [secure]);

  const run = useCallback(async () => {
    if (!event) return;
    setEvent(null);
    await event.prompt();
  }, [event]);

  const dismiss = useCallback(() => {
    localStorage.setItem(INSTALL_DISMISSED, "1");
    setDismissed(true);
  }, []);

  return { available: secure && event !== null && !isStandalone(), offer: secure && event !== null && !dismissed && !isStandalone(), run, dismiss };
}
