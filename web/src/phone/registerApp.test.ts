import { describe, expect, it, vi } from "vitest";
import { registerApp } from "./registerApp";

function fakeDoc() {
  const appended: { rel?: string; href?: string }[] = [];
  return {
    appended,
    doc: {
      createElement: () => ({}) as HTMLLinkElement,
      head: { appendChild: (n: unknown) => appended.push(n as { rel?: string; href?: string }) } as unknown as HTMLHeadElement,
    },
  };
}

describe("registerApp", () => {
  it("links the manifest and registers the worker on https", () => {
    const { doc, appended } = fakeDoc();
    const register = vi.fn().mockResolvedValue(undefined);
    registerApp(doc, { serviceWorker: { register } }, { protocol: "https:" });
    expect(appended).toEqual([{ rel: "manifest", href: "/manifest.webmanifest" }]);
    expect(register).toHaveBeenCalledWith("/sw.js");
  });
  it("does nothing on plain http, so the browser never offers to install it", () => {
    const { doc, appended } = fakeDoc();
    const register = vi.fn();
    registerApp(doc, { serviceWorker: { register } }, { protocol: "http:" });
    expect(appended).toEqual([]);
    expect(register).not.toHaveBeenCalled();
  });
  it("survives a browser without service workers or a refused registration", async () => {
    const { doc } = fakeDoc();
    expect(() => registerApp(doc, {}, { protocol: "https:" })).not.toThrow();
    const register = vi.fn().mockRejectedValue(new Error("untrusted certificate"));
    registerApp(doc, { serviceWorker: { register } }, { protocol: "https:" });
    await Promise.resolve();
  });
});
