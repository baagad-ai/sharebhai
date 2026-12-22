import http from "node:http";
import { readFileSync, writeFileSync, mkdirSync, existsSync } from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";

const [, , webDir, outDir, statesArg, scalesArg] = process.argv;
const states = (statesArg ?? "rest,sleepy-nophone,busy-many,worried").split(",");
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

const OVERRIDES = {
  emoji: { base: "rest", text: "Photo from Pixel \u{1F600} \u{1F389}" },
  hindi: { base: "rest", text: "\u092A\u094D\u0930\u093F\u092F\u093E \u0915\u093E \u092B\u093C\u094B\u0928 Pixel 8" },
  mixed: { base: "rest", text: "Priya \u2764\uFE0F \u092A\u094D\u0930\u093F\u092F\u093E sent a link" },
};
const WIDTH = 512;
const HEIGHT = 160;
mkdirSync(outDir, { recursive: true });
const browser = await chromium.launch({ args: ["--disable-lcd-text", "--force-color-profile=srgb"] });
for (const scale of scales) {
  const ctx = await browser.newContext({ viewport: { width: WIDTH, height: HEIGHT }, deviceScaleFactor: scale });
  for (const state of states) {
    const page = await ctx.newPage();
    const override = OVERRIDES[state];
    await page.goto(`${base}/island-preview.html?view=p2&state=${override ? override.base : state}`);
    await page.addStyleTag({
      content:
        "html,body{background:transparent!important}.shell,.shade{top:30px!important}*,*::before,*::after{animation:none!important;transition:none!important}",
    });
    await page.evaluate(() => document.fonts.ready);
    await page.waitForSelector("[data-ui=capsule]");
    if (override) {
      await page.evaluate((text) => {
        const line = document.querySelector("[data-ui=capsule-line] > span");
        line.firstChild.data = text;
      }, override.text);
      await page.evaluate(() => document.fonts.ready);
    }
    await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
    const boxes = await page.evaluate((s) => {
      const out = [];
      const cap = document.querySelector("[data-ui=capsule]");
      const walker = document.createTreeWalker(cap, NodeFilter.SHOW_TEXT);
      for (let n = walker.nextNode(); n; n = walker.nextNode()) {
        if (!n.textContent.trim()) continue;
        const range = document.createRange();
        range.selectNodeContents(n);
        for (const r of range.getClientRects()) out.push({ kind: "text", text: n.textContent, x: r.x * s, y: r.y * s, w: r.width * s, h: r.height * s });
      }
      for (const el of cap.querySelectorAll("svg,button,[role=progressbar]")) {
        const r = el.getBoundingClientRect();
        out.push({ kind: el.tagName.toLowerCase(), text: "", x: r.x * s, y: r.y * s, w: r.width * s, h: r.height * s });
      }
      return { boxes: out, text: cap.textContent };
    }, scale);
    const tag = `${state}@${scale}`;
    await page.screenshot({ path: path.join(outDir, `${tag}.png`), omitBackground: true });
    writeFileSync(path.join(outDir, `${tag}.boxes.json`), JSON.stringify(boxes, null, 1));
    console.log(tag, JSON.stringify(boxes.text));
    await page.close();
  }
  await ctx.close();
}
await browser.close();
server.close();
