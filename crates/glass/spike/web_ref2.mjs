import http from "node:http";
import { readFileSync, writeFileSync, mkdirSync, existsSync } from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";

const [, , webDir, outDir, statesArg, scalesArg] = process.argv;
const states = statesArg.split(",");
const scales = (scalesArg ?? "1,1.5").split(",").map(Number);
const dist = path.join(webDir, "dist-layout");
const { chromium } = await import(pathToFileURL(path.join(webDir, "node_modules/playwright/index.mjs")).href);

const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".woff2": "font/woff2", ".svg": "image/svg+xml", ".png": "image/png" };
const server = http.createServer((req, res) => {
  const url = new URL(req.url, "http://127.0.0.1");
  const file = path.join(dist, decodeURIComponent(url.pathname));
  if (!file.startsWith(dist) || !existsSync(file)) {
    res.writeHead(404).end();
    return;
  }
  res.writeHead(200, { "content-type": types[path.extname(file)] ?? "application/octet-stream" }).end(readFileSync(file));
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const base = `http://127.0.0.1:${server.address().port}`;

const REACH = { left: 56, top: 30, right: 56, bottom: 82 };
const PLACE =
  "html,body{background:transparent!important}.shell,.shade{top:30px!important}*,*::before,*::after{animation:none!important;transition:none!important}";
mkdirSync(outDir, { recursive: true });
const browser = await chromium.launch({ args: ["--disable-lcd-text", "--force-color-profile=srgb"] });
for (const scale of scales) {
  for (const state of states) {
    const ctx = await browser.newContext({ viewport: { width: 1200, height: 700 }, deviceScaleFactor: scale });
    const page = await ctx.newPage();
    await page.goto(`${base}/island-preview.html?view=p2&state=${state}`);
    await page.addStyleTag({ content: PLACE });
    await page.waitForSelector(".shell");
    await page.evaluate(() => document.fonts.ready);
    const size = await page.evaluate(() => {
      const r = document.querySelector(".shell").getBoundingClientRect();
      return { w: r.width, h: r.height };
    });
    await page.setViewportSize({ width: Math.round(size.w + REACH.left + REACH.right), height: Math.round(size.h + REACH.top + REACH.bottom) });
    await page.evaluate(() => document.fonts.ready);
    await page.waitForTimeout(300);
    const measured = await page.evaluate(() => {
      const r = document.querySelector(".shell").getBoundingClientRect();
      return { x: r.x, y: r.y, w: r.width, h: r.height };
    });
    const clip = { x: 0, y: 0, width: Math.round(measured.w + REACH.left + REACH.right), height: Math.round(measured.h + REACH.top + REACH.bottom) };
    const tag = `${state}@${scale}`;
    await page.screenshot({ path: path.join(outDir, `${tag}.png`), omitBackground: true, clip, animations: "disabled", caret: "hide" });
    const boxes = await page.evaluate(({ x, y }) => window.__islandBoxes(x, y), { x: 0, y: 0 });
    const shown = await page.evaluate(() => ({
      text: document.querySelector(".shell").innerText,
      buttons: [...document.querySelectorAll(".shell button")].map((b) => b.textContent),
    }));
    const list = [
      ...boxes.text.map((t) => ({ kind: "text", text: t.text, x: t.x * scale, y: t.y * scale, w: t.w * scale, h: t.h * scale })),
      ...boxes.controls.map((c) => ({ kind: c.kind, text: "", x: c.x * scale, y: c.y * scale, w: c.w * scale, h: c.h * scale })),
    ];
    writeFileSync(path.join(outDir, `${tag}.boxes.json`), JSON.stringify({ boxes: list, text: shown.text, clip, shell: measured, shown }, null, 1));
    console.log(tag, JSON.stringify({ w: measured.w, h: measured.h, text: shown.text.replace(/\n/g, " | "), buttons: shown.buttons }));
    await ctx.close();
  }
}
await browser.close();
server.close();
