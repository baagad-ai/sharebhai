const SEEN = new Set<string>();

export function preloadImages(urls: string[]): void {
  for (const u of urls) {
    if (SEEN.has(u)) continue;
    SEEN.add(u);
    const img = new Image();
    img.src = u;
    void img.decode().catch(() => undefined);
  }
}

export const TOUR_IMAGES = [
  "/ui/media/beach-480.webp",
  "/ui/media/cafe-480.webp",
];
