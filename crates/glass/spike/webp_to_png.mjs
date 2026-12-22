import { chromium } from "playwright";
import { readFileSync, writeFileSync } from "node:fs";

const [src, dest] = process.argv.slice(2);
const bytes = readFileSync(src).toString("base64");
const browser = await chromium.launch();
const page = await browser.newPage();
const url = await page.evaluate(async (b64) => {
  const blob = await (await fetch(`data:image/webp;base64,${b64}`)).blob();
  const bitmap = await createImageBitmap(blob);
  const canvas = document.createElement("canvas");
  canvas.width = bitmap.width;
  canvas.height = bitmap.height;
  canvas.getContext("2d").drawImage(bitmap, 0, 0);
  return canvas.toDataURL("image/png");
}, bytes);
writeFileSync(dest, Buffer.from(url.split(",")[1], "base64"));
await browser.close();
