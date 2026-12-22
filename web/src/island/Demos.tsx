import type { ReactNode } from "react";
import { Bhai, Icon } from "../ui";
import { CapsuleLine, DemoPhone } from "./Frames";

const Kbd = ({ children, big = false, wide = false }: { children: ReactNode; big?: boolean; wide?: boolean }) => (
  <kbd className="fr-kbd" data-big={big || undefined} data-wide={wide || undefined}>
    {children}
  </kbd>
);

export function CopyDemo() {
  return (
    <div className="fr-demo">
      <CapsuleLine state="glance" line="Photo from Pixel 8" em="now" />
      <div className="fr-row">
        <Kbd>Ctrl</Kbd>
        <Kbd>C</Kbd>
        <Icon name="send" size={24} />
        <DemoPhone size="small">
          <Bhai state="happy" size={38} />
        </DemoPhone>
      </div>
    </div>
  );
}

export function DropDemo() {
  return (
    <div className="fr-demo">
      <div className="fr-tray">
        <div className="fr-target" data-hot="true">
          <b>Pixel 8</b>
          <span>Ready</span>
        </div>
        <div className="fr-target">
          <b>Keep on shelf</b>
          <span>Choose later</span>
        </div>
      </div>
      <div className="fr-ghost">
        <Icon name="file" size={24} />
        report.pdf
      </div>
    </div>
  );
}

export function KeysDemo() {
  return (
    <div className="fr-demo">
      <div className="fr-row">
        <Kbd big>Ctrl</Kbd>+<Kbd big>Shift</Kbd>+
        <Kbd big wide>
          Space
        </Kbd>
      </div>
      <CapsuleLine state="glance" line="Link from Pixel 8" />
    </div>
  );
}

export function PrivacyDemo() {
  return (
    <div className="fr-demo">
      <CapsuleLine state="rest" line="Skipped a private copy" dim />
      <div className="fr-vault">
        <Icon name="lock" size={16} />
        Bank login
        <span className="fr-vault-dots">••••••••</span>
      </div>
    </div>
  );
}

export const TOUR_DEMOS = [CopyDemo, DropDemo, KeysDemo, PrivacyDemo] as const;
