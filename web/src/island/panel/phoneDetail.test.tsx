import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";
import type { PairedDevice } from "../../pc/types";
import { PhoneDetail } from "./PhoneDetail";

vi.stubGlobal("matchMedia", () => ({ matches: false, addEventListener() {}, removeEventListener() {} }));

const phone = (over: Partial<PairedDevice> = {}) =>
  ({ id: "d1", name: "Android phone", connected: false, secure: false, connectedAt: 0, ...over }) as unknown as PairedDevice;

const detail = (d: PairedDevice) =>
  renderToStaticMarkup(
    <PhoneDetail d={d} feed={[]} now={0} onAskToSecure={async () => ({ ok: true, response: new Response(null, { status: 204 }) })} />,
  );

describe("PhoneDetail", () => {
  it("makes Secure this phone the primary action while the phone is connected", () => {
    expect(detail(phone({ connected: true }))).toMatch(/data-variant="primary"[^>]*>(?:(?!<\/button>).)*Secure this phone/s);
  });
  it("keeps Secure this phone quiet while the phone is away, so it does not compete with the fix", () => {
    expect(detail(phone())).toMatch(/data-variant="glass"[^>]*>(?:(?!<\/button>).)*Secure this phone/s);
  });
  it("glows only while the phone is connected", () => {
    expect(detail(phone())).not.toMatch(/<(?=[^>]*class="_stage)[^>]*data-glow/);
    expect(detail(phone({ connected: true }))).toMatch(/<(?=[^>]*class="_stage)[^>]*data-glow/);
  });
  it("offers nothing to secure once the phone is secured", () => {
    expect(detail(phone({ secure: true }))).not.toContain("Secure this phone");
  });
});
