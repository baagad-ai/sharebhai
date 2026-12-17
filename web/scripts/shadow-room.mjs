import { readFileSync } from "node:fs";
import path from "node:path";

const VIEWS = [
  "island-preview.html?view=strip",
  "island-preview.html?view=panel",
  "island-preview.html?view=drop",
  "island-preview.html?view=pick",
  "island-preview.html?view=look",
  "island-preview.html?view=p2&state=rest",
  "island-preview.html?view=p2&state=peek-text",
  "setup-preview.html?row=s1",
];

export function windowSize(webRoot) {
  const source = readFileSync(path.join(webRoot, "..", "app", "src", "island.rs"), "utf8");
  const m = source.match(/const LOGICAL: \(f64, f64\) = \(([\d.]+), ([\d.]+)\);/);
  if (!m) throw new Error("app/src/island.rs has no LOGICAL window size");
  return [Number(m[1]), Number(m[2])];
}

export function shadowReach(boxShadow) {
  const reach = { left: 0, right: 0, bottom: 0 };
  for (const layer of boxShadow.split(/,(?![^(]*\))/)) {
    if (layer.includes("inset")) continue;
    const nums = [...layer.matchAll(/(-?[\d.]+)px/g)].map((m) => Number(m[1]));
    if (nums.length < 3) continue;
    const [x, y, blur, spread = 0] = nums;
    const grow = Math.max(0, blur + spread);
    reach.left = Math.max(reach.left, grow - x);
    reach.right = Math.max(reach.right, grow + x);
    reach.bottom = Math.max(reach.bottom, grow + y);
  }
  return reach;
}

const SHAPES = () =>
  [...document.querySelectorAll(".shell, .shade")].map((el) => {
    const r = el.getBoundingClientRect();
    return { cls: el.className, shadow: getComputedStyle(el).boxShadow, x: r.x, y: r.y, w: r.width, h: r.height };
  });

export async function checkShadowRoom(browser, base, webRoot, failures) {
  const [width, height] = windowSize(webRoot);
  const context = await browser.newContext({ viewport: { width, height }, colorScheme: "dark" });
  const page = await context.newPage();
  let frames = 0;
  for (const view of VIEWS) {
    await page.goto(`${base}/${view}`);
    await page.waitForSelector(".shell");
    await page.evaluate(() => document.fonts.ready);
    await page.waitForTimeout(700);
    frames++;
    for (const s of await page.evaluate(SHAPES)) {
      const reach = shadowReach(s.shadow);
      const room = { left: s.x, right: width - (s.x + s.w), bottom: height - (s.y + s.h) };
      for (const side of ["left", "right", "bottom"]) {
        if (reach[side] > room[side] + 0.5) {
          failures.push(
            `shadow room ${view} (${width}x${height} window): the ${s.cls.split(" ")[0]} shadow reaches ${Math.round(reach[side])} px past its ${side} edge but the window leaves ${Math.round(room[side])} px, so the shadow is cut off`,
          );
        }
      }
    }
  }
  await context.close();
  return frames;
}
