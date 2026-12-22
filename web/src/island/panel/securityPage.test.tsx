import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import type { PcState, SecureSummary } from "../../pc/types";
import { SecurityAside, SecurityPage } from "./SecurityPage";

const pc = (devices: PcState["devices"] = []) => ({ httpsUrl: "https://192.168.1.24:8443/", devices, serverWarnings: [] }) as unknown as PcState;

const info = (over: Partial<SecureSummary> = {}): SecureSummary => ({
  fingerprintShort: "7F3A 91C2 0B5E 44D8",
  fingerprintSha256: "7F:3A",
  caCreatedAt: 0,
  httpsUrl: "https://192.168.1.24:8443/",
  hasAddress: true,
  devicesSecure: [],
  ...over,
});

const page = (devices: PcState["devices"], onAddPhone?: () => void) =>
  renderToStaticMarkup(
    <SecurityPage
      pc={pc(devices)}
      info={info()}
      failed={false}
      onRetry={() => {}}
      onAskToSecure={async () => ({ ok: true, response: new Response(null, { status: 204 }) })}
      onAddPhone={onAddPhone}
      heading={null}
    />,
  );

const aside = (i: SecureSummary) => renderToStaticMarkup(<SecurityAside pc={pc()} info={i} failed={false} onRetry={() => {}} setInfo={() => {}} />);

describe("Security page, Phones section", () => {
  it("names a next action when there are no phones", () => {
    const html = page([], () => {});
    expect(html).toContain("No phones yet. Add a phone, then secure it from the phone.");
    expect(html).toMatch(/<button[^>]*data-add[^>]*>.*<b[^>]*>Add a phone<\/b>/s);
  });
  it("shows no action when the panel has no Add a phone page to open", () => {
    expect(page([])).not.toContain("data-add");
  });
  it("leads with Secure this phone, not with instructions, for a phone on plain HTTP", () => {
    const html = page([{ id: "d1", name: "Android phone", connectedAt: 1, secure: false, connected: false }]);
    expect(html).toMatch(/data-variant="primary"[^>]*>(?:(?!<\/button>).)*Secure this phone/s);
    expect(html).toContain("Uses plain HTTP until you secure it");
    expect(html).not.toContain("How to secure it");
  });
});

describe("Security aside address", () => {
  it("shows the address and an enabled Copy address when the PC is on Wi-Fi", () => {
    const html = aside(info());
    expect(html).toContain("https://192.168.1.24:8443<");
    expect(html).not.toContain("8443/");
    expect(html).not.toContain("No Wi-Fi address yet");
    expect(html).not.toMatch(/<button[^>]*disabled[^>]*>[^<]*(<[^>]+>)*[^<]*Copy address/);
  });
  it("says which phones use the secure address and which use plain HTTP", () => {
    expect(aside(info())).toContain("Secured phones use this address. The others use plain HTTP until you secure them.");
  });
  it("keeps Make a new certificate in a closed Advanced area", () => {
    const html = aside(info());
    expect(html).toMatch(/<details(?![^>]*open)[^>]*><summary[^>]*>Advanced<\/summary>(?:(?!<\/details>).)*Make a new certificate/s);
    expect(html).not.toMatch(/<b[^>]*>Make a new certificate<\/b>/);
  });
  it("asks for Wi-Fi and disables Copy address when the PC has no LAN address", () => {
    const html = aside(info({ httpsUrl: "https://127.0.0.1:8443/", hasAddress: false }));
    expect(html).toContain("No Wi-Fi address yet. Connect this PC to Wi-Fi.");
    expect(html).not.toContain("127.0.0.1");
    expect(html).toMatch(/<button[^>]*disabled(?:="")?[^>]*>(?:(?!<\/button>).)*Copy address/s);
  });
});
