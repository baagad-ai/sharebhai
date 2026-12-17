export function registerApp(
  doc: Pick<Document, "head" | "createElement">,
  nav: { serviceWorker?: { register(url: string): Promise<unknown> } },
  loc: Pick<Location, "protocol">,
): void {
  if (loc.protocol !== "https:") return;
  const link = doc.createElement("link");
  link.rel = "manifest";
  link.href = "/manifest.webmanifest";
  doc.head.appendChild(link);
  void nav.serviceWorker?.register("/sw.js").catch(() => undefined);
}
