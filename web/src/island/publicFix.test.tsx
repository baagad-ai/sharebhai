import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { PublicFixView, type PublicFixViewProps } from "./PublicFix";
import { isPublicBlocked, presenceOf } from "./publicBlock";
import { DeviceLine } from "./strip/Strip";

const html = (el: React.ReactElement) => renderToStaticMarkup(el);
const noop = () => {};
const lan = (o: Partial<{ open: boolean; publicBlocked: boolean }>) => ({
  lan: { open: false, bound: false, error: null, public: false, publicBlocked: false, ...o },
});
const view = (o: Partial<PublicFixViewProps> = {}) =>
  html(
    <PublicFixView
      where="strip"
      fix={{ busy: false, result: null }}
      share={{ busy: false, error: "" }}
      onMakePrivate={noop}
      onShareAnyway={noop}
      {...o}
    />,
  );

describe("the Public network block", () => {
  it("is on only while the network address stayed closed because the network is Public", () => {
    expect(isPublicBlocked(lan({ publicBlocked: true }))).toBe(true);
    expect(isPublicBlocked(lan({ publicBlocked: true, open: true }))).toBe(false);
    expect(isPublicBlocked(lan({}))).toBe(false);
    expect(isPublicBlocked(null)).toBe(false);
  });

  it("names a phone that cannot connect, instead of calling it away", () => {
    expect(presenceOf(true, true)).toEqual({ state: "here", label: "Here now" });
    expect(presenceOf(false, false)).toEqual({ state: "away", label: "Away" });
    expect(presenceOf(false, true)).toEqual({ state: "blocked", label: "Can't connect" });
  });

  it("leads with one click to make the network Private, says Windows will ask, and keeps Share anyway quiet", () => {
    const out = view();
    expect(out).toMatch(/Phones can(?:'|&#x27;)t reach this PC/);
    expect(out).toContain("This Wi-Fi is set to Public.");
    expect(out).toContain("Windows asks for your permission once.");
    expect(out).toMatch(/data-variant="primary"[^>]*>(?:(?!<\/button>).)*Make this network Private/);
    expect(out).toContain("Share anyway");
    expect(out).not.toMatch(/data-variant="primary"[^>]*>(?:(?!<\/button>).)*Share anyway/);
    expect(out).not.toContain("Choose <b>Private network</b>");
  });

  it("shows the Settings steps only after Windows was declined", () => {
    const out = view({ fix: { busy: false, result: "declined" } });
    expect(out).toContain("Windows did not change the network. You can do it by hand below.");
    expect(out).toContain("Choose <b>Private network</b>.");
  });

  it("says it is waiting while Windows asks", () => {
    expect(view({ fix: { busy: true, result: null } })).toContain("Waiting for you to answer Windows.");
  });

  it("offers Share here anyway with its risk in Settings, never as the primary", () => {
    const out = view({ where: "settings" });
    expect(out).toContain("Share here anyway");
    expect(out).toContain("Others on this Wi-Fi can find this PC. New phones still need your OK here.");
    expect(out).not.toContain(">Turn on<");
    expect(out).not.toMatch(/data-variant="primary"[^>]*>(?:(?!<\/button>).)*Share here anyway/);
  });

  it("shows why sharing anyway failed", () => {
    expect(view({ share: { busy: false, error: "Could not listen" } })).toContain("Could not listen");
  });
});

describe("the strip footer", () => {
  const phone = { id: "d1", name: "Android phone", connectedAt: 1, secure: false, connected: false };
  it("says Can't connect in amber while the network is Public", () => {
    const out = html(<DeviceLine devices={[phone]} blocked />);
    expect(out).toMatch(/Android phone · Can(?:'|&#x27;)t connect/);
    expect(out).toContain('data-state="blocked"');
    expect(out).not.toContain("Away");
  });
  it("says Away or Here now otherwise", () => {
    expect(html(<DeviceLine devices={[phone]} blocked={false} />)).toContain("Android phone · Away");
    expect(html(<DeviceLine devices={[{ ...phone, connected: true }]} blocked={false} />)).toContain("Android phone · Here now");
  });
});
