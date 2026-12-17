import type { ReactNode } from "react";
import { Icon } from "../ui";

function Mock({ caption, wide = false, title, glyph, children }: { caption: string; wide?: boolean; title: string; glyph: "shield" | "wifi"; children: ReactNode }) {
  return (
    <div className="fr-win">
      <div className="fr-wcap">{caption}</div>
      <div className="fr-wd" data-wide={wide || undefined} aria-hidden="true">
        <div className="fr-wt">
          <Icon name={glyph} size={16} />
          {title}
        </div>
        {children}
      </div>
    </div>
  );
}

const Box = ({ on = false, ring = false, round = false }: { on?: boolean; ring?: boolean; round?: boolean }) => (
  <span className="fr-wbox" data-on={on || undefined} data-ring={ring || undefined} data-round={round || undefined}>
    {on && !round && <Icon name="check" size={16} />}
  </span>
);

export function UacPrompt() {
  return (
    <Mock caption="What Windows will ask" glyph="shield" title="User Account Control">
      <div className="fr-wb">
        <h4>Do you want to allow this app to make changes to your device?</h4>
        <p>
          <b>sharebhai</b>
        </p>
      </div>
      <div className="fr-wf">
        <span className="fr-wbtn" data-primary data-ring>
          Yes
        </span>
        <span className="fr-wbtn">No</span>
      </div>
    </Mock>
  );
}

export function FirewallDialog({ caption = "What Windows will show" }: { caption?: string }) {
  return (
    <Mock caption={caption} glyph="shield" title="Windows Security">
      <div className="fr-wb">
        <h4>Do you want to allow public and private networks to access this app?</h4>
        <p>Windows Firewall has blocked some features of sharebhai on all public and private networks.</p>
        <div className="fr-wc">
          <Box on ring />
          Private networks, such as my home or work network
        </div>
        <div className="fr-wc">
          <Box />
          Public networks, such as those in airports and cafés
        </div>
      </div>
      <div className="fr-wf">
        <span className="fr-wbtn" data-primary data-ring>
          Allow
        </span>
        <span className="fr-wbtn">Cancel</span>
      </div>
    </Mock>
  );
}

export function AllowedApps() {
  return (
    <Mock caption="What to change in Windows" glyph="shield" title="Allowed apps" wide>
      <div className="fr-wb">
        <h4>Allow apps to communicate through Windows Defender Firewall</h4>
        <div className="fr-wtable">
          <b>Name</b>
          <b>Private</b>
          <b>Public</b>
          <span>Remote Desktop</span>
          <Box />
          <Box />
          <span className="fr-wmine" data-ring>
            sharebhai
          </span>
          <Box on ring />
          <Box />
          <span>Skype</span>
          <Box />
          <Box />
        </div>
      </div>
    </Mock>
  );
}

export function NetworkProfile() {
  return (
    <Mock caption="What to change in Windows" glyph="wifi" title="Wi-Fi › HomeNet">
      <div className="fr-wb">
        <h4>Network profile type</h4>
        <div className="fr-wc">
          <Box round />
          <div>
            <b>Public network (Recommended)</b>
            <div className="fr-wsub">Your device is not discoverable on the network.</div>
          </div>
        </div>
        <div className="fr-wc" data-ring>
          <Box round on />
          <div>
            <b>Private network</b>
            <div className="fr-wsub">For a network you trust, such as at home or work.</div>
          </div>
        </div>
      </div>
    </Mock>
  );
}
