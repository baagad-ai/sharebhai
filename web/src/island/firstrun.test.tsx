import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import {
  BLOCKED_STEPS,
  publicBlocksQr,
  blockedCheckLine,
  publicCheckLine,
  firewallDelay,
  qrExpired,
  setupStepOf,
} from "./setupRules";
import {
  ConnectedScreen,
  FirewallScreen,
  QrScreen,
  RequestScreen,
  TourCardScreen,
  TourOfferScreen,
  WelcomeScreen,
  type FirewallScreenProps,
} from "./SetupScreens";

const html = (el: React.ReactElement) => renderToStaticMarkup(el);
const noop = () => {};

const firewall = (over: Partial<FirewallScreenProps>): FirewallScreenProps => ({
  view: "explain",
  error: null,
  check: { busy: false, checked: false, failed: false },
  actionError: "",
  onContinue: noop,
  onSkipStep: noop,
  onContinueAnyway: noop,
  onOpenFirewall: noop,
  onAllowFirewall: noop,
  onMakePrivate: noop,
  fix: { busy: false, result: null },
  onCheckAgain: noop,
  onAllowPublic: noop,
  onPhoneConnects: noop,
  onSkipSetup: noop,
  ...over,
});

const qr = (over: Partial<Parameters<typeof QrScreen>[0]>) =>
  QrScreen({
    src: "/pc/api/qr.svg",
    address: "192.168.1.24:8787",
    expired: false,
    error: "",
    copied: false,
    onCopy: noop,
    onNewCode: noop,
    onSkipStep: noop,
    onSkipSetup: noop,
    ...over,
  });

describe("step captions", () => {
  it("numbers the setup pages, and leaves Connected without pills", () => {
    expect(setupStepOf("welcome")).toEqual({ current: 1, total: 3 });
    for (const s of ["fw-checking", "fw-explain", "fw-waiting", "fw-allowed", "fw-blocked", "fw-public"]) {
      expect(setupStepOf(s)).toEqual({ current: 2, total: 3 });
    }
    expect(setupStepOf("qr")).toEqual({ current: 3, total: 3 });
    expect(setupStepOf("request")).toEqual({ current: 3, total: 3 });
    expect(setupStepOf("connected")).toBeNull();
  });
  it("prints STEP n OF 3 on the setup screens and n OF 4 on the tour", () => {
    expect(html(<WelcomeScreen folder={null} onStart={noop} onSkipSetup={noop} />)).toContain("STEP 1 OF 3");
    expect(html(<FirewallScreen {...firewall({})} />)).toContain("STEP 2 OF 3");
    expect(html(qr({}))).toContain("STEP 3 OF 3");
    const request = { id: "r", deviceName: "Pixel 8", code: "4719" };
    expect(html(<RequestScreen request={request} error="" busy={null} onAllow={noop} onDeny={noop} onSkipSetup={noop} />)).toContain(
      "STEP 3 OF 3",
    );
    for (const n of [1, 2, 3, 4] as const) {
      expect(html(<TourCardScreen index={n} onNext={noop} onSkip={noop} />)).toContain(`${n} OF 4`);
    }
    expect(html(<ConnectedScreen name="Pixel 8" fingerprint="7F3A91C20B5E44D8" onDone={noop} />)).not.toContain("OF 3");
  });
  it("puts Skip setup and Esc at the top of every setup screen but Connected", () => {
    expect(html(<WelcomeScreen folder={null} onStart={noop} onSkipSetup={noop} />)).toContain("Skip\u00a0setup\u00a0·\u00a0Esc");
    expect(html(<FirewallScreen {...firewall({ view: "blocked" })} />)).toContain("Skip\u00a0setup\u00a0·\u00a0Esc");
    expect(html(<ConnectedScreen name="Pixel 8" fingerprint={null} onDone={noop} />)).not.toContain("Skip setup");
  });
});

describe("blocked step", () => {
  it("has the three hand steps from the canvas", () => {
    expect(BLOCKED_STEPS.map((s) => s.join(""))).toEqual([
      "Open Allowed apps.",
      "Choose Change settings.",
      "Tick Private next to sharebhai, then OK.",
    ]);
  });
  it("leads with one click to allow sharebhai and Continue anyway, and no hand steps or Check again yet", () => {
    const out = html(<FirewallScreen {...firewall({ view: "blocked" })} />);
    expect(out).toContain("Windows blocked sharebhai");
    expect(out).toContain('data-state="worried"');
    expect(out).toMatch(/data-variant="primary"[^>]*>(?:(?!<\/button>).)*Allow sharebhai/);
    expect(out).toContain("Continue anyway");
    expect(out).not.toContain("Do it by hand");
    expect(out).not.toContain("Open firewall settings");
    expect(out).not.toContain("Check again");
  });
  it("shows the hand steps and the firewall settings only after the prompt was declined or failed", () => {
    for (const result of ["declined", "failed"] as const) {
      const out = html(<FirewallScreen {...firewall({ view: "blocked", fix: { busy: false, result } })} />);
      expect(out).toMatch(/<details[^>]* open/);
      expect(out).toContain("Do it by hand");
      expect(out).toContain("Open firewall settings");
      expect(out).toContain("Check again");
      expect(out).toContain("<b>Allowed apps</b>");
      expect(out).toContain("You can do it by hand below.");
    }
  });
  it("shows what Check again found, not the declined line, once a check ran", () => {
    for (const view of ["blocked", "public"] as const) {
      const out = html(
        <FirewallScreen {...firewall({ view, fix: { busy: false, result: "declined" }, check: { busy: false, checked: true, failed: false } })} />,
      );
      expect(out).toContain(view === "blocked" ? "Still blocked." : "Still set to Public.");
      expect(out).not.toContain("You can do it by hand below.");
    }
  });
  it("is busy while Windows asks", () => {
    const out = html(<FirewallScreen {...firewall({ view: "blocked", fix: { busy: true, result: null } })} />);
    expect(out).toContain("Waiting for you to answer Windows.");
    expect(out).toMatch(/aria-busy="true"[^>]*>(?:(?!<\/button>).)*Allow sharebhai/);
  });
  it("makes Check again visibly busy and then says what it found", () => {
    const declined = { busy: false, result: "declined" } as const;
    const busy = html(<FirewallScreen {...firewall({ view: "blocked", fix: declined, check: { busy: true, checked: false, failed: false } })} />);
    expect(busy).toContain('aria-busy="true"');
    expect(busy).toContain("Checking");
    const done = html(<FirewallScreen {...firewall({ view: "blocked", fix: { busy: false, result: null }, check: { busy: false, checked: true, failed: false } })} />);
    expect(done).toContain(blockedCheckLine({ busy: false, checked: true, failed: false }));
  });
  it("words the result of a check", () => {
    expect(blockedCheckLine({ busy: true, checked: false, failed: false })).toBe("Checking Windows.");
    expect(blockedCheckLine({ busy: false, checked: false, failed: false })).toBe("");
    expect(blockedCheckLine({ busy: false, checked: true, failed: false })).toBe(
      "Still blocked. Finish the steps above, then check again.",
    );
    expect(blockedCheckLine({ busy: false, checked: true, failed: true })).toBe(
      "Could not read the firewall from Windows. Check again in a moment.",
    );
    expect(publicCheckLine({ busy: false, checked: true, failed: false })).toBe(
      "Still set to Public. Choose Make this network Private.",
    );
  });
});

describe("the public network rule", () => {
  it("stops the QR on a Public network unless the person agreed", () => {
    expect(publicBlocksQr("public", false)).toBe(true);
    expect(publicBlocksQr("public", true)).toBe(false);
    for (const n of ["private", "domain", "unknown", undefined] as const) expect(publicBlocksQr(n, false)).toBe(false);
  });
});

describe("errors name the next action", () => {
  it("tells the blocked and public steps to try again", () => {
    for (const view of ["blocked", "public"] as const) {
      const out = html(
        <FirewallScreen {...firewall({ view, fix: { busy: false, result: "declined" }, actionError: "Windows could not open Settings." })} />,
      );
      expect(out).toContain("Windows could not open Settings.");
      expect(out).toContain("Try again, or follow the steps below.");
    }
  });
  it("tells the request to choose again", () => {
    const request = { id: "r", deviceName: "Pixel 8", code: "4719" };
    const out = html(<RequestScreen request={request} error="Could not reach the PC." busy={null} onAllow={noop} onDeny={noop} onSkipSetup={noop} />);
    expect(out).toContain("Choose Allow or Deny again.");
  });
  it("shows a failed New code with its next action", () => {
    const out = html(qr({ expired: true, error: "Could not reach sharebhai on this PC." }));
    expect(out).toContain("Could not reach sharebhai on this PC.");
    expect(out).toContain("Choose New code to try again.");
  });
});

describe("live regions", () => {
  it("keeps the status line in the page even when it is empty", () => {
    expect(html(<FirewallScreen {...firewall({ view: "blocked" })} />)).toMatch(/<(?=[^>]*class="fr-status")(?=[^>]*role="status")[^>]*>/);
  });
  it("announces an expired code from a status region that is always there", () => {
    expect(html(qr({}))).toContain('role="status" aria-live="polite" class="sr-only"');
    expect(html(qr({ expired: true }))).toContain("This code expired. Choose New code.");
  });
});

describe("firewall screens", () => {
  it("explains once, with one click to allow sharebhai and Skip for now", () => {
    const out = html(<FirewallScreen {...firewall({})} />);
    expect(out).toContain("Let your phone reach this PC");
    expect(out).toContain("sharebhai adds a firewall rule for Private networks only. Windows asks for your permission once.");
    expect(out).toContain("What Windows will ask");
    expect(out).toContain("Do you want to allow this app to make changes to your device?");
    expect(out).not.toContain("Windows Firewall has blocked");
    expect(out).toContain("Nothing leaves your Wi-Fi.");
    expect(out).toMatch(/data-variant="primary"[^>]*>(?:(?!<\/button>).)*Allow sharebhai/);
    expect(out).toContain("Skip for now");
    expect(out).not.toContain(">Continue<");
  });
  it("offers Windows' own prompt as the fallback once the admin prompt was declined", () => {
    const out = html(<FirewallScreen {...firewall({ fix: { busy: false, result: "declined" } })} />);
    expect(out).toContain("Windows did not add the rule. You can do it by hand below.");
    expect(out).toContain("Another way");
    expect(out).toContain("Windows will show its own prompt. Tick <b>Private networks</b>, then choose <b>Allow</b>.");
    expect(out).toContain(">Continue<");
    expect(out).toContain("If Windows asks");
    expect(out).toContain("Windows Firewall has blocked");
    expect(out).not.toContain("make changes to your device");
  });
  it("shows a quiet check while it reads Windows, with no step to do", () => {
    for (const view of ["checking", "skip"] as const) {
      const out = html(<FirewallScreen {...firewall({ view })} />);
      expect(out).toContain("Checking this PC");
      expect(out).not.toContain("Allow sharebhai");
      expect(out).not.toContain("Make this network Private");
    }
  });
  it("names the error when the address could not open", () => {
    const out = html(<FirewallScreen {...firewall({ view: "failed", error: "No address" })} />);
    expect(out).toContain("Could not open the network address");
    expect(out).toContain("Check this PC is on Wi-Fi, then choose Continue again.");
  });
  it("waits with Bhai Listening", () => {
    const out = html(<FirewallScreen {...firewall({ view: "waiting" })} />);
    expect(out).toContain("Waiting for Windows");
    expect(out).toContain('data-state="listening"');
    expect(out).toContain("My phone can connect, continue");
  });
  it("moves on from Allowed with Bhai Happy", () => {
    const out = html(<FirewallScreen {...firewall({ view: "allowed" })} />);
    expect(out).toContain('data-state="happy"');
    expect(out).toContain("Windows will let your phone reach this PC on Private networks.");
    expect(out).toContain("Moves on in a moment.");
  });
  it("leads with one click to make the network Private and keeps the public override as a link button", () => {
    const out = html(<FirewallScreen {...firewall({ view: "public" })} />);
    expect(out).toContain('data-state="worried"');
    expect(out).toContain("This network is set to Public");
    expect(out).toMatch(/data-variant="primary"[^>]*>(?:(?!<\/button>).)*Make this network Private/);
    expect(out).not.toContain("Open network settings");
    expect(out).not.toContain("Choose <b>Private network</b>");
    expect(out).not.toContain("Check again");
    expect(out).toMatch(/data-ui="link-button"[^>]*>Share on this public network anyway/);
  });
  it("shows the Settings steps only after the prompt was declined", () => {
    const out = html(<FirewallScreen {...firewall({ view: "public", fix: { busy: false, result: "declined" } })} />);
    expect(out).toContain("Windows did not change the network. You can do it by hand below.");
    expect(out).toContain("Choose <b>Private network</b>.");
    expect(out).toContain("Check again");
    expect(out).toContain('class="fr-details fr-fallback"');
  });
});

describe("QR screen", () => {
  it("lasts two minutes and says it is waiting", () => {
    const out = html(qr({}));
    expect(out).toContain("Add your phone");
    expect(out).toContain("Open your phone camera and scan.");
    expect(out).toContain("Waiting for a scan. The code lasts two minutes.");
    expect(out).toContain("Copy link");
    expect(out).toContain("Skip for now");
    expect(out).toContain('data-state="listening"');
    expect(out).not.toContain("New code");
  });
  it("shows Sleepy and New code twice once the code expired", () => {
    const out = html(qr({ expired: true }));
    expect(out).toContain('data-state="sleepy"');
    expect(out).toContain("This code expired.");
    expect(out).toMatch(/Codes only last a couple of minutes, so an old photo of the screen can(?:'|&#x27;)t be used\./);
    expect(out.match(/<button[^>]*>(?:(?!<\/button>).)*New code/g)).toHaveLength(2);
    expect(out).toContain('data-dim="true"');
  });
  it("stays expired for every later time and recovers when the PC sends a new expiry", () => {
    const expiresAt = 1_000_000;
    expect(qrExpired(expiresAt, expiresAt - 1)).toBe(false);
    expect(qrExpired(expiresAt, expiresAt)).toBe(true);
    expect(qrExpired(expiresAt, expiresAt + 10 * 60_000)).toBe(true);
    expect(qrExpired(expiresAt + 120_000, expiresAt + 5_000)).toBe(false);
  });
});

describe("firewall check rhythm", () => {
  it("asks every 1.5 s at first, then every 5 s, then every 15 s while nothing changes", () => {
    expect([0, 4, 5, 10, 11, 40].map(firewallDelay)).toEqual([1500, 1500, 5000, 5000, 15000, 15000]);
  });
});

describe("request, connected and tour offer", () => {
  it("asks Does your phone show this code with Allow and Deny", () => {
    const request = { id: "r", deviceName: "Pixel 8", code: "4719" };
    const out = html(<RequestScreen request={request} error="" busy={null} onAllow={noop} onDeny={noop} onSkipSetup={noop} />);
    expect(out).toContain('data-state="surprised"');
    expect(out).toContain("Pixel 8 wants to connect");
    expect(out).toContain("Does your phone show this code?");
    expect(out).toContain("4719");
    expect(out).toContain("Allow");
    expect(out).toContain("Deny");
  });
  it("winks and shows the fingerprint when there is one", () => {
    const out = html(<ConnectedScreen name="Pixel 8" fingerprint="7F3A91C20B5E44D8" onDone={noop} />);
    expect(out).toContain('data-state="wink"');
    expect(out).toContain("Pixel 8 is connected");
    expect(out).toContain("You can send text, links and files between Pixel 8 and this PC now.");
    expect(out).toMatch(/This PC(?:'|&#x27;)s fingerprint/);
    expect(out).toContain("7F3A");
    expect(out).toContain("Done");
  });
  it("says the fingerprint is not ready when there is none", () => {
    const out = html(<ConnectedScreen name="Pixel 8" fingerprint={null} onDone={noop} />);
    expect(out).toContain("Fingerprint not ready yet. It appears once HTTPS is on.");
    expect(out).not.toContain('data-ui="fingerprint"');
  });
  it("offers the tour with Bhai Happy", () => {
    const out = html(<TourOfferScreen onTake={noop} onNotNow={noop} />);
    expect(out).toContain('data-state="happy"');
    expect(out).toContain("You are all set");
    expect(out).toContain("Pixel 8 is connected");
    expect(out).toContain("Take a quick tour");
    expect(out).toContain("Not now");
  });
});

describe("tour cards", () => {
  it("draws the demo art of each card", () => {
    expect(html(<TourCardScreen index={1} onNext={noop} onSkip={noop} />)).toContain("Photo from Pixel 8");
    const two = html(<TourCardScreen index={2} onNext={noop} onSkip={noop} />);
    expect(two).toContain("Keep on shelf");
    expect(two).toContain("report.pdf");
    const three = html(<TourCardScreen index={3} onNext={noop} onSkip={noop} />);
    expect(three).toContain("Shift");
    expect(three).toContain("Space");
    const four = html(<TourCardScreen index={4} onNext={noop} onSkip={noop} />);
    expect(four).toContain("Skipped a private copy");
    expect(four).toContain("Bank login");
    expect(four).toContain("••••••••");
  });
  it("ends on Done and drops Skip tour", () => {
    expect(html(<TourCardScreen index={4} onNext={noop} onSkip={noop} />)).not.toContain("Skip tour");
    expect(html(<TourCardScreen index={4} onNext={noop} onSkip={noop} />)).toContain(">Done<");
    expect(html(<TourCardScreen index={1} onNext={noop} onSkip={noop} />)).toContain("Skip tour");
  });
});
