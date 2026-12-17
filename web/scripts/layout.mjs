import { spawn, spawnSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import net from "node:net";
import { fileURLToPath } from "node:url";
import path from "node:path";
import { checkIslandP2 } from "./island-p2-check.mjs";
import { checkIslandP3 } from "./island-p3-check.mjs";
import { checkIslandP4 } from "./island-p4-check.mjs";
import { checkShadowRoom } from "./shadow-room.mjs";
import { overlapProbe } from "./card-probe.mjs";
import { INTERACTIVE, STATIC_PROBE, checkControlBehaviour, checkControlMetrics, checkFocusRings } from "./ui-controls-check.mjs";

const webRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const viteBin = path.join(webRoot, "node_modules", "vite", "bin", "vite.js");
const outDir = "dist-layout";

const PHONE_SIZES = [
  [390, 844],
  [820, 1180],
];
const ISLAND_SIZE = [1280, 800];
const PHONE_THEMES = ["dark"];
const PHONE_MIN_TARGET = 44;
const ISLAND_MIN_TARGET = 24;
const ISLAND_VIEWS = ["strip", "panel", "drop", "pick", "look"];
const SETUP_ROWS = ["s0", "s1", "s2", "s2d", "s3", "s4", "s5", "s6", "s6d", "s7", "s7d", "s8", "s9", "s10", "s11", "s12", "s13", "s14", "s15", "s16"];
const SETUP_COPY = {
  s1: ["Skip setup · Esc", "STEP 1 OF 3", "Welcome to sharebhai", "Change", "Get started"],
  s0: ["STEP 2 OF 3", "Checking this PC"],
  s2: ["STEP 2 OF 3", "sharebhai adds a firewall rule for Private networks only. Windows asks for your permission once.", "Nothing leaves your Wi-Fi.", "Allow sharebhai", "Skip for now", "What Windows will ask"],
  s2d: ["Windows did not add the rule. You can do it by hand below.", "Another way", "Windows will show its own prompt. Tick Private networks, then choose Allow.", "Continue", "Allow sharebhai", "If Windows asks"],
  s3: ["Could not open the network address", "Continue", "Skip for now"],
  s4: ["Waiting for Windows", "My phone can connect, continue"],
  s5: ["Allowed", "Moves on in a moment."],
  s6: ["Windows blocked sharebhai", "Allow sharebhai", "Continue anyway"],
  s6d: ["Windows did not add the rule. You can do it by hand below.", "Do it by hand", "Open Allowed apps.", "Choose Change settings.", "Tick Private next to sharebhai, then OK.", "Open firewall settings", "Check again", "Continue anyway"],
  s7: ["This network is set to Public", "Make this network Private", "Share on this public network anyway"],
  s7d: ["Windows did not change the network. You can do it by hand below.", "Do it by hand", "Open Settings, then Network & internet.", "Choose Private network.", "Check again", "Share on this public network anyway"],
  s8: ["STEP 3 OF 3", "Add your phone", "Waiting for a scan. The code lasts two minutes.", "Copy link", "Skip for now"],
  s9: ["This code expired.", "New code", "Skip for now"],
  s10: ["Pixel 8 wants to connect", "Does your phone show this code?", "4719", "Allow", "Deny"],
  s11: ["Pixel 8 is connected", "This PC's fingerprint", "Done"],
  s12: ["You are all set", "Pixel 8 is connected", "Take a quick tour", "Not now"],
  s13: ["1 OF 4", "Copy here, paste there", "Photo from Pixel 8", "Next", "Skip tour"],
  s14: ["2 OF 4", "Pixel 8", "Keep on shelf", "report.pdf"],
  s15: ["3 OF 4", "Ctrl", "Shift", "Space", "Link from Pixel 8"],
  s16: ["4 OF 4", "Skipped a private copy", "Bank login", "Done"],
};

const FIRSTRUN_PROBE = () => {
  const out = [];
  const fr = document.querySelector(".fr");
  if (!fr) return ["no .fr on the page"];
  const col1 = fr.querySelector(".fr-col1");
  if (col1.scrollHeight > col1.clientHeight + 1) out.push("the left column overflows by " + (col1.scrollHeight - col1.clientHeight) + " px");
  const col2 = fr.querySelector(".fr-col2");
  if (col2.scrollWidth > col2.clientWidth + 1 || col2.scrollHeight > col2.clientHeight + 1) out.push("the art overflows its panel");
  const shell = document.querySelector(".shell.s-setup").getBoundingClientRect();
  if (Math.round(shell.width) !== 900 || Math.round(shell.height) !== 560) out.push("the setup shell is " + Math.round(shell.width) + "x" + Math.round(shell.height) + ", the board draws 900x560");
  return out;
};

async function checkSetupFlow(browser, base, failures) {
  const context = await browser.newContext({ viewport: { width: 1280, height: 800 }, colorScheme: "dark" });
  const page = await context.newPage();
  const calls = { refresh: 0, approve: 0, lan: [], allow: 0 };
  let fw = { state: "pending", network: "private" };
  let refreshFails = true;
  await page.route("**/pc/api/firewall", (route) => route.fulfill({ json: fw }));
  await page.route("**/pc/api/lan/open", (route) => {
    calls.lan.push(route.request().postData());
    route.fulfill({ json: { open: true } });
  });
  await page.route("**/pc/api/firewall/allow", (route) => {
    calls.allow++;
    route.fulfill({ json: { result: "declined" } });
  });
  await page.route("**/pc/api/secure", (route) => route.fulfill({ json: { fingerprintShort: "7F3A91C20B5E44D8" } }));
  await page.route("**/pc/api/qr.svg*", (route) =>
    route.fulfill({ contentType: "image/svg+xml", body: "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 1 1'/>" }),
  );
  await page.route("**/pc/api/pairing/refresh", (route) => {
    calls.refresh++;
    if (refreshFails) route.fulfill({ status: 500, body: "Could not make a new code. Try again." });
    else route.fulfill({ status: 204 });
  });
  await page.route("**/pc/api/pairing/*/approve", async (route) => {
    calls.approve++;
    await new Promise((resolve) => setTimeout(resolve, 400));
    route.fulfill({ status: 204 });
  });
  const label = "setup flow";
  const fail = (message) => failures.push(label + ": " + message);
  const headingFocused = async (text) => {
    try {
      await page.waitForFunction(
        (t) => document.activeElement?.tagName === "H2" && document.activeElement.textContent.trim() === t,
        text,
        { timeout: 5000 },
      );
    } catch {
      fail('focus did not move to the heading "' + text + '"');
    }
  };
  const escSkips = async (where) => {
    await page.evaluate(() => delete document.body.dataset.went);
    await page.keyboard.press("Escape");
    const went = await page.evaluate(() => document.body.dataset.went);
    if (went !== "skip") fail("Esc did not skip setup on " + where);
    await page.evaluate(() => delete document.body.dataset.went);
  };
  const setPc = (patch) => page.evaluate((p) => window.__setPc(p), patch);

  await page.goto(base + "/setup-preview.html?flow=1");
  await page.waitForSelector(".fr h2");
  await headingFocused("Welcome to sharebhai");
  await escSkips("Welcome");
  await page.locator("button", { hasText: "Get started" }).click();
  await headingFocused("Let your phone reach this PC");
  await escSkips("the firewall explanation");
  if (await page.locator("button", { hasText: /^Continue$/ }).count()) fail("the firewall explanation offers Continue before the admin prompt was declined");
  await page.locator("button", { hasText: "Allow sharebhai" }).click();
  await page.waitForSelector("text=Another way");
  if (calls.allow !== 1) fail("Allow sharebhai asked the PC " + calls.allow + " times, expected once");
  if (calls.lan.length !== 0) fail("a declined admin prompt opened the address");
  await page.locator("button", { hasText: /^Continue$/ }).click();
  await headingFocused("Waiting for Windows");
  await escSkips("Waiting for Windows");
  if (calls.lan.length !== 1 || calls.lan[0] !== null) fail("Continue sent " + JSON.stringify(calls.lan) + " to open the address, it must send no allowPublic");
  fw = { state: "blocked", network: "private" };
  await headingFocused("Windows blocked sharebhai");
  await escSkips("Windows blocked");
  await page.locator("button", { hasText: "Check again" }).focus();
  await page.keyboard.press("Enter");
  const busyFocus = await page.evaluate(() => ({ tag: document.activeElement?.tagName, busy: document.activeElement?.getAttribute("aria-busy"), text: document.activeElement?.textContent }));
  if (busyFocus.tag !== "BUTTON" || busyFocus.busy !== "true") fail("Check again lost focus while busy: " + JSON.stringify(busyFocus));
  fw = { state: "allowed", network: "private" };
  await headingFocused("Allowed");
  await escSkips("Allowed");
  await headingFocused("Add your phone");
  await escSkips("the QR");

  await setPc({ lan: { open: true, bound: true, error: null }, pairingExpiresAt: 1 });
  await page.waitForSelector(".fr-qrover button");
  await page.locator(".fr-qrover button").click();
  await page.waitForSelector("text=Could not make a new code. Try again.");
  if (!(await page.locator(".fr").innerText()).includes("Choose New code to try again.")) fail("a failed New code names no next action");
  refreshFails = false;
  await page.locator(".fr-acts button", { hasText: "New code" }).click();
  await page.waitForFunction(() => !document.body.innerText.includes("Could not make a new code"));
  if (calls.refresh !== 2) fail("New code called the PC " + calls.refresh + " times, expected 2");

  await setPc({ pairingExpiresAt: Date.now() + 120000, pending: [{ id: "r1", deviceName: "Pixel 8", code: "4719", createdAt: 0 }] });
  await headingFocused("Pixel 8 wants to connect");
  await escSkips("the pairing request");
  await page.locator("button", { hasText: "Allow" }).focus();
  await page.keyboard.press("Enter");
  await page.keyboard.press("Enter");
  await page.locator("button", { hasText: "Allow" }).click({ force: true });
  await page.waitForTimeout(700);
  if (calls.approve !== 1) fail("Allow was submitted " + calls.approve + " times, expected once");
  const allowFocus = await page.evaluate(() => document.activeElement?.textContent?.trim());
  if (allowFocus !== "Allow") fail('Allow lost focus while busy, focus is on "' + allowFocus + '"');
  await setPc({ pending: [{ id: "r2", deviceName: "iPhone", code: "8842", createdAt: 1 }] });
  await headingFocused("iPhone wants to connect");
  const again = await page.locator("button", { hasText: "Allow" }).evaluate((el) => ({ disabled: el.disabled, aria: el.getAttribute("aria-disabled") }));
  if (again.disabled || again.aria) fail("Allow stays disabled for the next request: " + JSON.stringify(again));

  await setPc({ pending: [], devices: [{ id: "d1", name: "iPhone", connectedAt: 0, secure: false, connected: true }] });
  await headingFocused("iPhone is connected");
  if (!(await page.locator(".fr").innerText()).includes("7F3A")) fail("Connected shows no fingerprint");
  await context.close();

  const second = await browser.newContext({ viewport: { width: 1280, height: 800 }, colorScheme: "dark" });
  const open = await second.newPage();
  const sent = [];
  const asked = [];
  await open.route("**/pc/api/firewall", (route) => route.fulfill({ json: { state: "pending", network: "public" } }));
  await open.route("**/pc/api/firewall/allow", (route) => {
    asked.push("allow");
    route.fulfill({ json: { result: "declined" } });
  });
  await open.route("**/pc/api/network/make-private", (route) => {
    asked.push("private");
    route.fulfill({ json: { result: "declined" } });
  });
  await open.route("**/pc/api/lan/open", (route) => {
    sent.push(route.request().postData());
    route.fulfill({ json: { open: true } });
  });
  await open.goto(base + "/setup-preview.html?flow=open");
  await open.waitForSelector(".fr h2");
  await open.locator("button", { hasText: "Get started" }).click();
  try {
    await open.waitForSelector("h2:has-text('This network is set to Public')", { timeout: 4000 });
  } catch {
    failures.push("setup flow: an open address on a Public network skipped the Public step");
  }
  if (await open.locator("details").count()) failures.push("setup flow: the Public step shows hand steps before the admin prompt");
  await open.locator("button", { hasText: "Make this network Private" }).click();
  await open.waitForSelector("text=Choose Private network.");
  await open.locator('[data-ui="link-button"]', { hasText: "Share on this public network anyway" }).click();
  await open.locator("button", { hasText: "Allow sharebhai" }).click();
  await open.locator("button", { hasText: /^Continue$/ }).click();
  await open.waitForTimeout(300);
  if (asked.join(",") !== "private,allow") failures.push("setup flow: the admin prompts asked were " + JSON.stringify(asked) + ", expected private then allow");
  if (sent.length !== 1 || sent[0] !== '{"allowPublic":true}') failures.push("setup flow: Share anyway then Continue sent " + JSON.stringify(sent) + ", expected allowPublic true");
  await second.close();

  const third = await browser.newContext({ viewport: { width: 1280, height: 800 }, colorScheme: "dark" });
  const done = await third.newPage();
  const opened = [];
  await done.route("**/pc/api/firewall", (route) => route.fulfill({ json: { state: "allowed", network: "private", publicAllowed: false } }));
  await done.route("**/pc/api/lan/open", (route) => {
    opened.push(route.request().postData());
    route.fulfill({ json: { open: true } });
  });
  await done.goto(base + "/setup-preview.html?flow=1");
  await done.waitForSelector(".fr h2");
  await done.evaluate(() => {
    window.__headings = [];
    new MutationObserver(() => {
      const h = document.querySelector(".fr h2")?.textContent?.trim();
      if (h && window.__headings.at(-1) !== h) window.__headings.push(h);
    }).observe(document.body, { subtree: true, childList: true, characterData: true });
  });
  await done.locator("button", { hasText: "Get started" }).click();
  try {
    await done.waitForSelector("h2:has-text('Add your phone')", { timeout: 4000 });
  } catch {
    failures.push("setup flow: an allowed firewall on a Private network did not go straight to the QR");
  }
  const seen = await done.evaluate(() => window.__headings);
  const shown = seen.filter((h) => !["Welcome to sharebhai", "Checking this PC", "Add your phone"].includes(h));
  if (shown.length) failures.push("setup flow: an already-allowed PC showed " + JSON.stringify(shown));
  if (opened.length !== 1 || opened[0] !== null) failures.push("setup flow: the skip opened the address with " + JSON.stringify(opened));
  await third.close();
}

const PANEL_SETUP_ROWS = ["s2", "s2d", "s6", "s6d", "s7", "s7d", "s8"];
const PANEL_PAGE_WIDTHS = [560, 1000];
const PANEL_SETUP_PROBE = () => {
  const out = [];
  const col1 = document.querySelector(".fr-col1").getBoundingClientRect();
  const col2 = document.querySelector(".fr-col2")?.getBoundingClientRect();
  const page = document.querySelector(".addphone").getBoundingClientRect();
  if (col1.width < 320) out.push(`the text column is ${Math.round(col1.width)}px wide, under 320`);
  for (const el of document.querySelectorAll(".fr-col1 > *")) {
    const b = el.getBoundingClientRect();
    if (b.width === 0) continue;
    const what = (el.textContent || el.tagName).trim().slice(0, 32);
    if (b.right > col1.right + 1) out.push(`"${what}" runs past the text column`);
    if (col2 && b.left < col2.right - 1 && b.right > col2.left + 1 && b.top < col2.bottom - 1 && b.bottom > col2.top + 1) out.push(`"${what}" overlaps the picture`);
  }
  if (col2 && col2.right > page.right + 1) out.push("the picture runs past the page");
  const bg = getComputedStyle(document.querySelector(".shell.s-panel")).backgroundColor;
  const alpha = /rgba\([^)]*,\s*([\d.]+)\)/.exec(bg);
  if (alpha && Number(alpha[1]) < 1) out.push(`the panel surface is ${bg}, so the window behind reads through it`);
  return out;
};

async function checkPanelSetup(browser, base, failures) {
  const context = await browser.newContext({ viewport: { width: 1280, height: 900 }, colorScheme: "dark" });
  const page = await context.newPage();
  for (const width of PANEL_PAGE_WIDTHS) {
    for (const row of PANEL_SETUP_ROWS) {
      await page.goto(`${base}/setup-preview.html?row=${row}&panel=${width}`);
      await page.waitForSelector(".fr h2");
      await settle(page);
      for (const problem of await page.evaluate(PANEL_SETUP_PROBE)) failures.push(`setup ${row} in the panel, ${width}px page: ${problem}`);
    }
  }
  await context.close();
}

async function checkSetupFocus(page, failures, label) {
  await page.evaluate(() => document.activeElement?.blur?.());
  const count = await page.locator(".fr button, .fr summary").count();
  for (let i = 0; i < count + 1; i++) {
    await page.keyboard.press("Tab");
    const ring = await page.evaluate(() => {
      const el = document.activeElement;
      if (!el || el === document.body || !el.closest(".fr")) return "outside";
      const s = getComputedStyle(el);
      return s.boxShadow !== "none" || (s.outlineStyle !== "none" && parseFloat(s.outlineWidth) > 0) ? "ok" : "none:" + (el.textContent || "").trim().slice(0, 24);
    });
    if (ring.startsWith("none")) failures.push(label + ": no visible focus on " + ring.slice(5));
  }
}

const INLINE_TEXT_LINK_EXEMPT_SELECTORS = [];

const TARGETS = 'button, a[href], input, [role="button"]';

const fail = (message) => {
  console.error(`layout: ${message}`);
  process.exit(1);
};

function stateIds() {
  const source = readFileSync(path.join(webRoot, "src/phone/states.tsx"), "utf8");
  const ids = [...source.matchAll(/^\s*\{ id: "([^"]+)"/gm)].map((m) => m[1]);
  if (ids.length === 0) fail("no phone preview states found in src/phone/states.tsx");
  return ids;
}

function freePort() {
  return new Promise((resolve, reject) => {
    const server = net.createServer();
    server.once("error", reject);
    server.listen(0, "127.0.0.1", () => {
      const { port } = server.address();
      server.close(() => resolve(port));
    });
  });
}

function build() {
  const result = spawnSync(process.execPath, [viteBin, "build", "--mode", "layout"], {
    cwd: webRoot,
    stdio: "inherit",
  });
  if (result.status !== 0) fail("vite build for the preview pages failed");
}

function checkLayerOrder() {
  const dir = path.join(webRoot, outDir, "assets");
  const problems = [];
  let layered = 0;
  for (const file of readdirSync(dir).filter((f) => f.endsWith(".css"))) {
    const css = readFileSync(path.join(dir, file), "utf8");
    const first = (name) => css.search(new RegExp(`@layer ${name}[{,;]`));
    const order = ["tokens", "base", "legacy", "components"].map(first);
    if (order[0] < 0) continue;
    layered++;
    const present = order.filter((i) => i >= 0);
    if (present.some((v, i) => i > 0 && v < present[i - 1])) {
      problems.push(`${file}: cascade layers are declared out of order (tokens, base, legacy, components). Import src/island/styles.css before any component.`);
    }
  }
  if (layered === 0) problems.push("no built stylesheet declares the tokens layer, so the cascade layers are gone. Check that Vite keeps @import ... layer().");
  return problems;
}

async function serve(port) {
  const child = spawn(
    process.execPath,
    [viteBin, "preview", "--outDir", outDir, "--host", "127.0.0.1", "--port", String(port), "--strictPort"],
    { cwd: webRoot, stdio: ["ignore", "ignore", "inherit"] },
  );
  let exited = false;
  child.once("exit", () => {
    exited = true;
  });
  for (let i = 0; i < 100; i++) {
    if (exited) fail("vite preview exited before it was ready");
    try {
      const res = await fetch(`http://127.0.0.1:${port}/phone-preview.html`);
      if (res.ok) return child;
    } catch {
      await new Promise((r) => setTimeout(r, 100));
    }
  }
  child.kill();
  fail("vite preview did not become ready");
}

function measure(page, exempt, checkTargets, min) {
  return page.evaluate(
    ({ targets, exempt, min, checkTargets }) => {
      const scrolling = document.scrollingElement;
      const problems = [];
      if (scrolling.scrollWidth > window.innerWidth) {
        problems.push(`horizontal overflow: scrollWidth ${scrolling.scrollWidth} > innerWidth ${window.innerWidth}`);
      }
      const describe = (el) => {
        const text = (el.getAttribute("aria-label") || el.textContent || el.getAttribute("href") || "").trim().slice(0, 40);
        const cls = typeof el.className === "string" && el.className ? `.${el.className.trim().split(/\s+/).join(".")}` : "";
        return `${el.tagName.toLowerCase()}${cls} "${text}"`;
      };
      for (const el of checkTargets ? document.querySelectorAll(targets) : []) {
        if (exempt && el.matches(exempt)) continue;
        if (el instanceof HTMLInputElement && el.type === "hidden") continue;
        const style = getComputedStyle(el);
        if (style.visibility === "hidden" || style.display === "none") continue;
        const rect = el.getBoundingClientRect();
        if (rect.width <= 1 || rect.height <= 1) continue;
        if (rect.width < min - 0.5 || rect.height < min - 0.5) {
          problems.push(`${describe(el)} is ${Math.round(rect.width)}x${Math.round(rect.height)}, below ${min}x${min}`);
        }
      }
      return problems;
    },
    { targets: TARGETS, exempt: exempt.join(", "), min, checkTargets },
  );
}

const PHONE_PROBE = (min) => {
  const out = [];
  const shown = (el) => {
    const style = getComputedStyle(el);
    const r = el.getBoundingClientRect();
    return style.visibility !== "hidden" && style.display !== "none" && r.width > 1 && r.height > 1;
  };
  const name = (el) => `${el.tagName.toLowerCase()} "${(el.getAttribute("aria-label") || el.textContent || "").trim().slice(0, 30)}"`;
  const extra = [...document.querySelectorAll("textarea, summary")].filter(shown);
  for (const el of extra) {
    const r = el.getBoundingClientRect();
    if (r.height < min - 0.5) out.push(`${name(el)} is ${Math.round(r.width)}x${Math.round(r.height)}, below ${min} tall`);
  }
  const all = [...document.querySelectorAll('button, a[href], input, textarea, summary, [role="button"]')].filter(shown);
  const dock = document.querySelector('[data-ui="dock"]');
  for (let i = 0; i < all.length; i++) {
    for (let j = i + 1; j < all.length; j++) {
      const a = all[i];
      const b = all[j];
      if (a.contains(b) || b.contains(a)) continue;
      if (dock && dock.contains(a) !== dock.contains(b)) continue;
      const ra = a.getBoundingClientRect();
      const rb = b.getBoundingClientRect();
      const w = Math.min(ra.right, rb.right) - Math.max(ra.left, rb.left);
      const h = Math.min(ra.bottom, rb.bottom) - Math.max(ra.top, rb.top);
      if (w > 1 && h > 1) out.push(`${name(a)} overlaps ${name(b)}`);
    }
  }
  const sheet = document.querySelector('[data-ui="sheet"]');
  if (sheet && sheet.scrollWidth > sheet.clientWidth + 1) out.push("the sheet scrolls sideways");
  return out;
};

async function checkCards(page, label, failures) {
  const cards = page.locator('[data-ui="card"]');
  const count = await cards.count();
  if (count === 0) failures.push(`${label}: no [data-ui=card] on the page`);
  for (let i = 0; i < count; i++) {
    const card = cards.nth(i);
    await card.scrollIntoViewIfNeeded();
    await page.mouse.move(0, 0);
    await card.hover();
    await page.waitForTimeout(420);
    for (const p of await card.evaluate(overlapProbe)) failures.push(`${label}, card ${i} hover: ${p}`);
    await page.mouse.move(0, 0);
    await card.focus();
    await page.waitForTimeout(420);
    for (const p of await card.evaluate(overlapProbe)) failures.push(`${label}, card ${i} focus: ${p}`);
  }
  await page.mouse.move(0, 0);
}

async function checkCopyFailure(page, label, failures) {
  const copyButton = page.locator('[data-ui="card-actions"] button', { hasText: /^Copy$/ });
  const card = page.locator('[data-ui="card"]').filter({ has: copyButton }).first();
  const pinned = await card.elementHandle();
  await card.scrollIntoViewIfNeeded();
  await card.hover();
  await page.waitForTimeout(420);
  await card.locator('[data-ui="card-actions"] button', { hasText: /^Copy$/ }).click();
  await page.waitForTimeout(420);
  const inActions = await pinned.$eval('[data-ui="card-actions"]', (el) => el.textContent);
  if (/Could not copy/.test(inActions)) failures.push(`${label}: the copy failure text is inside the Copy button`);
  const status = (await pinned.$('[role="status"]')) ? await pinned.$eval('[role="status"]', (el) => el.textContent) : "";
  if (!/Could not copy/.test(status)) failures.push(`${label}: the copy failure is not in the status line (got "${status}")`);
  for (const p of await pinned.evaluate(overlapProbe)) failures.push(`${label}, after a failed copy: ${p}`);
}

async function checkConfirms(page, label, failures) {
  const focused = () =>
    page.evaluate(() => {
      const el = document.activeElement;
      return { text: (el?.textContent ?? "").trim(), inDialog: !!el?.closest('[role="alertdialog"]') };
    });
  const withMore = page.locator('[data-ui="card"]').filter({ has: page.locator("[aria-haspopup]") }).first();
  await withMore.scrollIntoViewIfNeeded();
  await withMore.hover();
  await page.waitForTimeout(420);
  await withMore.locator("[aria-haspopup]").click();
  await page.locator('[role="menuitem"]', { hasText: /^Delete$/ }).click();
  await page.waitForTimeout(200);
  const card = await focused();
  if (!card.inDialog) failures.push(`${label}: the card confirm is not an alertdialog`);
  if (!/^Keep/.test(card.text)) failures.push(`${label}: the card confirm focuses "${card.text}", it must focus the safe choice (Keep it)`);
  await page.keyboard.press("Escape");
  if ((await page.locator('[role="alertdialog"]').count()) !== 0) failures.push(`${label}: Escape did not cancel the card confirm`);
  await page.mouse.move(0, 0);

  for (const n of [0, 1]) {
    const pick = page.locator('[data-ui="card-pick"]').nth(n);
    await pick.scrollIntoViewIfNeeded();
    await pick.click();
  }
  await page.locator('[data-ui="bulk"] button', { hasText: /^Delete$/ }).click();
  await page.waitForTimeout(200);
  const bulk = await focused();
  if (!bulk.inDialog) failures.push(`${label}: the bulk confirm is not an alertdialog`);
  if (!/^Keep/.test(bulk.text)) failures.push(`${label}: the bulk confirm focuses "${bulk.text}", it must focus the safe choice (Keep)`);
  await page.keyboard.press("Escape");
  if ((await page.locator('[role="alertdialog"]').count()) !== 0) failures.push(`${label}: Escape did not cancel the bulk confirm`);
}

async function checkChips(page, label, failures) {
  const chips = page.locator('.kinds button, [data-ui="filter-chips"] button');
  const count = await chips.count();
  if (count < 3) failures.push(`${label}: expected the three kind chips, found ${count}`);
  for (let i = 0; i < count; i++) {
    const hidden = await chips.nth(i).evaluate((el) => {
      const s = getComputedStyle(el);
      const r = el.getBoundingClientRect();
      return s.position === "absolute" || Number(s.opacity) < 0.99 || s.pointerEvents === "none" || r.width < 1 || r.height < 1;
    });
    if (hidden) failures.push(`${label}: filter chip ${i} is hidden or cannot be clicked`);
  }
}

async function settle(page) {
  await page.evaluate(() => document.fonts.ready);
  await page.waitForTimeout(150);
}

async function main() {
  if (!existsSync(viteBin)) fail("web dependencies are missing. Run: npm --prefix web ci");
  const { chromium } = await import("playwright");
  let browser;
  try {
    browser = await chromium.launch();
  } catch (error) {
    fail(
      `Playwright Chromium is not installed or will not start (${String(error.message).split("\n")[0]}). Fix: npx --prefix web playwright install chromium`,
    );
  }

  build();
  const layerProblems = checkLayerOrder();
  if (layerProblems.length > 0) {
    for (const p of layerProblems) console.error(`layout: ${p}`);
    process.exit(1);
  }
  const port = await freePort();
  const server = await serve(port);
  const base = `http://127.0.0.1:${port}`;
  const failures = [];
  let frames = 0;

  try {
    if (process.argv.includes("--shadow-only")) {
      frames = await checkShadowRoom(browser, base, webRoot, failures);
      if (failures.length > 0) {
        for (const f of failures) console.error(`layout: ${f}`);
        console.error(`layout: ${failures.length} problem(s) in ${frames} shadow frames`);
        process.exit(1);
      }
      console.log(`layout: ${frames} shadow frames ok`);
      return;
    }
    if (process.argv.includes("--p2-only")) {
      frames = await checkIslandP2(browser, base, webRoot, failures, ISLAND_SIZE);
      if (failures.length > 0) {
        for (const f of failures) console.error(`layout: ${f}`);
        console.error(`layout: ${failures.length} problem(s) in ${frames} island frames`);
        process.exit(1);
      }
      console.log(`layout: ${frames} island frames ok`);
      return;
    }
    if (process.argv.includes("--p4-only")) {
      frames = await checkIslandP4(browser, base, webRoot, failures, ISLAND_SIZE);
      if (failures.length > 0) {
        for (const f of failures) console.error(`layout: ${f}`);
        console.error(`layout: ${failures.length} problem(s) in ${frames} panel frames`);
        process.exit(1);
      }
      console.log(`layout: ${frames} panel frames ok`);
      return;
    }
    frames += await checkShadowRoom(browser, base, webRoot, failures);
    const ids = stateIds();
    for (const theme of PHONE_THEMES) {
      for (const [width, height] of PHONE_SIZES) {
        const context = await browser.newContext({ viewport: { width, height }, colorScheme: theme });
        const page = await context.newPage();
        for (const id of ids) {
          await page.goto(`${base}/phone-preview.html?state=${id}`);
          await page.waitForSelector("#root > *");
          await settle(page);
          frames++;
          for (const problem of await measure(page, INLINE_TEXT_LINK_EXEMPT_SELECTORS, true, PHONE_MIN_TARGET)) {
            failures.push(`state ${id}, ${width}px, ${theme}: ${problem}`);
          }
          for (const problem of await page.evaluate(PHONE_PROBE, PHONE_MIN_TARGET)) {
            failures.push(`state ${id}, ${width}px, ${theme}: ${problem}`);
          }
          if (process.env.PHONE_SHOTS_DIR && width === 390) {
            await page.screenshot({ path: path.join(process.env.PHONE_SHOTS_DIR, `p6-${id}.png`), fullPage: true });
          }
        }
        await context.close();
      }
    }

    const [iw, ih] = ISLAND_SIZE;
    {
      const context = await browser.newContext({ viewport: { width: iw, height: ih }, colorScheme: "dark" });
      await context.addInitScript(() => {
        Object.defineProperty(navigator, "clipboard", { value: { writeText: () => Promise.reject(new Error("blocked")) }, configurable: true });
        document.execCommand = () => false;
      });
      const page = await context.newPage();
      for (const view of ISLAND_VIEWS) {
        await page.goto(`${base}/island-preview.html?view=${view}`);
        await page.waitForSelector(".shell .in > *");
        await settle(page);
        await page.waitForTimeout(500);
        frames++;
        const label = `island ${view}, ${iw}px`;
        for (const problem of await measure(page, [], true, ISLAND_MIN_TARGET)) failures.push(`${label}: ${problem}`);
        if (view === "strip" || view === "panel") {
          await checkChips(page, label, failures);
          await checkCards(page, label, failures);
          await checkCopyFailure(page, label, failures);
        }
        if (view === "panel") {
          await checkConfirms(page, label, failures);
        }
      }
      await context.close();
    }
    frames += await checkIslandP2(browser, base, webRoot, failures, ISLAND_SIZE);
    frames += await checkIslandP3(browser, base, webRoot, failures, ISLAND_SIZE);
    frames += await checkIslandP4(browser, base, webRoot, failures, ISLAND_SIZE);
    {
      const probe = async (scheme) => {
        const context = await browser.newContext({ viewport: { width: iw, height: ih }, colorScheme: scheme });
        const page = await context.newPage();
        await page.goto(`${base}/island-preview.html?view=strip`);
        await page.waitForSelector(".shell .in > *");
        const look = await page.evaluate(() => ({
          scheme: getComputedStyle(document.documentElement).colorScheme,
          shell: getComputedStyle(document.querySelector(".shell")).backgroundColor,
          ink: getComputedStyle(document.querySelector(".shell")).color,
        }));
        await context.close();
        return look;
      };
      const light = await probe("light");
      const dark = await probe("dark");
      if (light.scheme !== "dark" || JSON.stringify(light) !== JSON.stringify(dark)) {
        failures.push(`island is not dark only: a light OS preference gives ${JSON.stringify(light)}, dark gives ${JSON.stringify(dark)}`);
      }
    }
    {
      const context = await browser.newContext({ viewport: { width: 1440, height: 1000 }, colorScheme: "dark" });
      const page = await context.newPage();
      await page.goto(`${base}/ui-preview.html`);
      await page.waitForSelector("main.pv");
      await settle(page);
      await page.waitForTimeout(300);
      frames++;
      for (const problem of await page.evaluate(STATIC_PROBE, INTERACTIVE)) failures.push(`ui controls: ${problem}`);
      await page.evaluate(() => document.activeElement?.blur?.());
      if (process.env.UI_PREVIEW_PNG) await page.screenshot({ path: process.env.UI_PREVIEW_PNG, fullPage: true });
      await checkControlMetrics(page, failures, "ui controls");
      await checkFocusRings(page, failures, "ui controls");
      await checkControlBehaviour(page, failures, "ui controls");
      await context.close();
    }
    {
      const context = await browser.newContext({ viewport: { width: iw, height: ih }, colorScheme: "dark" });
      const page = await context.newPage();
      await page.goto(`${base}/tour-preview.html?offer=1`);
      await page.waitForSelector(".fr");
      const seen = [];
      for (let step = 0; step < 10; step++) {
        await settle(page);
        const title = await page.locator(".fr h2").first().textContent();
        seen.push(title);
        frames++;
        const label = `island tour "${title}", ${iw}px`;
        for (const problem of await measure(page, [], true, ISLAND_MIN_TARGET)) failures.push(`${label}: ${problem}`);
        for (const problem of await page.evaluate(FIRSTRUN_PROBE)) failures.push(`${label}: ${problem}`);
        const next = page.locator('.fr button:has-text("Next"), .fr button:has-text("Take a quick tour"), .fr button:has-text("Done")');
        if ((await next.count()) === 0) break;
        await next.first().click();
        if (await page.evaluate(() => document.body.dataset.closed === "1")) break;
      }
      const want = ["You are all set", "Copy here, paste there", "Drag a file, or right-click it", "One shortcut, one hover", "It stays yours"];
      if (JSON.stringify(seen) !== JSON.stringify(want)) failures.push(`tour walked ${JSON.stringify(seen)}, expected ${JSON.stringify(want)}`);
      if (!(await page.evaluate(() => document.body.dataset.closed === "1"))) failures.push("the tour did not close on Done");
      await context.close();
    }
    {
      const context = await browser.newContext({ viewport: { width: iw, height: ih }, colorScheme: "dark" });
      const page = await context.newPage();
      let refreshed = 0;
      await page.route("**/pc/api/pairing/refresh", (route) => {
        refreshed++;
        route.fulfill({ status: 204 });
      });
      for (const row of SETUP_ROWS) {
        await page.goto(`${base}/setup-preview.html?row=${row}`);
        await page.waitForSelector(".fr h2");
        await settle(page);
        await page.waitForTimeout(450);
        frames++;
        const label = `setup ${row}, ${iw}px`;
        for (const problem of await measure(page, [], true, ISLAND_MIN_TARGET)) failures.push(`${label}: ${problem}`);
        for (const problem of await page.evaluate(FIRSTRUN_PROBE)) failures.push(`${label}: ${problem}`);
        const text = (await page.locator(".fr").innerText()).replace(/\u00a0/g, " ");
        for (const phrase of SETUP_COPY[row]) if (!text.toLowerCase().includes(phrase.toLowerCase())) failures.push(`${label}: the screen does not say "${phrase}"`);
        await checkSetupFocus(page, failures, label);
        if (process.env.SETUP_PNG_DIR) {
          await page.mouse.move(0, 0);
          await page.evaluate(() => document.activeElement?.blur?.());
          await page.locator(".shell.s-setup").screenshot({ path: path.join(process.env.SETUP_PNG_DIR, `p5-${row}.png`) });
        }
        if (row === "s9") {
          await page.locator(".fr-qrover button").click();
          await page.waitForTimeout(150);
          if (refreshed !== 1) failures.push(`${label}: New code over the QR did not call the PC once (calls: ${refreshed})`);
          await page.locator(".fr-acts button", { hasText: "New code" }).click();
          await page.waitForTimeout(150);
          if (refreshed !== 2) failures.push(`${label}: the large New code button did not call the PC (calls: ${refreshed})`);
        }
        if (row === "s6") {
          if ((await page.locator("details").count()) !== 0) failures.push(`${label}: the hand steps show before the admin prompt was declined`);
          if (await page.locator("button", { hasText: "Check again" }).count()) failures.push(`${label}: Check again shows before the admin prompt was declined`);
        }
        if (row === "s6d") {
          await page.locator("button", { hasText: "Check again" }).click();
          const busy = await page.locator("button[aria-busy=true]").count();
          if (busy !== 1) failures.push(`${label}: Check again is not visibly busy`);
          await page.waitForTimeout(1000);
          if (!(await page.locator(".fr-status").innerText()).includes("Still blocked")) failures.push(`${label}: Check again shows no result`);
        }
        if (row === "s6d" || row === "s7d" || row === "s2d") {
          if ((await page.locator("details[open]").count()) !== 1) failures.push(`${label}: the hand steps are not open after a declined prompt`);
        }
        if (row === "s1") {
          await page.locator("button", { hasText: "Skip setup" }).click();
          if ((await page.evaluate(() => document.body.dataset.went)) !== "skip") failures.push(`${label}: Skip setup did nothing`);
        }
      }
      await context.close();
    }
    await checkSetupFlow(browser, base, failures);
    frames += 2;
    await checkPanelSetup(browser, base, failures);
    frames += PANEL_SETUP_ROWS.length * PANEL_PAGE_WIDTHS.length;
  } finally {
    await browser.close();
    server.kill();
  }

  if (failures.length > 0) {
    for (const f of failures) console.error(`layout: ${f}`);
    console.error(`layout: ${failures.length} problem(s) in ${frames} frames`);
    process.exit(1);
  }
  console.log(`layout: ${frames} frames ok`);
}

await main();
