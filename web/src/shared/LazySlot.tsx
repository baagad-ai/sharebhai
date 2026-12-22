import { createContext, useContext, useEffect, useRef, useState, type ReactNode } from "react";

export const LazyRoot = createContext<Element | null>(null);

export const EAGER_SLOTS = 12;
const MARGIN_PX = 400;

type Handler = (near: boolean, height: number) => void;

const handlers = new WeakMap<Element, Handler>();
const byRoot = new WeakMap<Element, Map<number, IntersectionObserver>>();
const viewportObservers = new Map<number, IntersectionObserver>();

function observerFor(root: Element | null, margin: number): IntersectionObserver {
  let observers = root ? byRoot.get(root) : viewportObservers;
  if (!observers) {
    observers = new Map();
    if (root) byRoot.set(root, observers);
  }
  const existing = observers.get(margin);
  if (existing) return existing;
  const io = new IntersectionObserver(
    (entries) => {
      for (const e of entries) handlers.get(e.target)?.(e.isIntersecting, e.boundingClientRect.height);
    },
    { root, rootMargin: `${margin}px` },
  );
  observers.set(margin, io);
  return io;
}

export function LazySlot({
  index,
  estimate,
  eager = EAGER_SLOTS,
  margin = MARGIN_PX,
  className,
  children,
  ...data
}: {
  index: number;
  estimate?: number;
  eager?: number;
  margin?: number;
  className?: string;
  children: ReactNode;
  "data-card-id"?: number;
}) {
  const root = useContext(LazyRoot);
  const host = useRef<HTMLDivElement>(null);
  const stand = useRef<HTMLDivElement>(null);
  const height = useRef(estimate);
  const [live, setLive] = useState(index < eager);

  useEffect(() => {
    const el = live ? host.current?.firstElementChild : stand.current;
    if (!el) return;
    const io = observerFor(root, margin);
    handlers.set(el, (near, h) => {
      if (near) return setLive(true);
      if (host.current?.contains(document.activeElement)) return;
      if (h > 0 && estimate !== undefined) height.current = h;
      setLive(false);
    });
    io.observe(el);
    return () => {
      io.unobserve(el);
      handlers.delete(el);
    };
  }, [root, live, estimate, margin]);

  if (!live) {
    return <div ref={stand} data-lazy="true" aria-hidden="true" style={height.current === undefined ? undefined : { height: height.current }} {...data} />;
  }
  return (
    <div ref={host} className={className} {...data}>
      {children}
    </div>
  );
}
