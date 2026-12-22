import { useEffect, useRef } from "react";
import { Button } from "../ui";
import { olderLabel } from "./logic";

export function RevealMore({ remaining, onMore }: { remaining: number; onMore: (focus: boolean) => void }) {
  const host = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    const el = host.current;
    if (!el || typeof IntersectionObserver === "undefined") return;
    const io = new IntersectionObserver((entries) => entries.some((e) => e.isIntersecting) && onMore(document.activeElement === el), { rootMargin: "600px 0px" });
    io.observe(el);
    return () => io.disconnect();
  }, [onMore, remaining]);
  return (
    <Button ref={host} size="touch" wide onClick={() => onMore(true)}>
      {olderLabel(remaining)}
    </Button>
  );
}
