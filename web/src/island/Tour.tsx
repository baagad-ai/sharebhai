import { useLayoutEffect, useState } from "react";
import { useStepFocus } from "./Setup";
import { TourCardScreen, TourOfferScreen } from "./SetupScreens";

export function Tour({
  offer,
  onClose,
  onStep,
}: {
  offer: boolean;
  onClose: () => void;
  onStep?: (s: string) => void;
}) {
  const [n, setN] = useState(offer ? 0 : 1);
  const heading = useStepFocus(String(n));
  useLayoutEffect(() => {
    onStep?.(n === 0 ? "tour-offer" : `tour-${n}`);
  }, [n, onStep]);

  if (n === 0) {
    return <TourOfferScreen headingRef={heading} onTake={() => setN(1)} onNotNow={onClose} />;
  }
  const index = n as 1 | 2 | 3 | 4;
  return (
    <TourCardScreen
      key={index}
      index={index}
      headingRef={heading}
      onNext={() => (index === 4 ? onClose() : setN(index + 1))}
      onSkip={onClose}
    />
  );
}
