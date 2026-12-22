import { mkdirSync, readFileSync } from "node:fs";
import path from "node:path";

export const MIN_TARGET = 24;
const MINIMAL_MAX_W = { none: 64, one: 96 };

const EXPECT = {
  rest: { names: ["Bhai, Rest", "1 phone connected"], absent: ["Link from Pixel 8", "Add your phone"] },
  blink: { names: ["Bhai, Blink", "1 phone connected"] },
  "phones-two": { text: ["2"], names: ["Bhai, Rest", "2 phones connected"] },
  "phones-many": { text: ["3"], names: ["Bhai, Rest", "3 phones connected"] },
  glance: { text: ["Photo from iPhone", "· now"], names: ["Bhai, Glance"] },
  surprised: { text: ["Pixel 8 wants to connect"], names: ["Bhai, Surprised"] },
  "busy-one": { text: ["report.pdf", "42%"], names: ["Bhai, Busy"] },
  "busy-many": { text: ["3 files moving", "68%"], names: ["Bhai, Busy"] },
  happy: { text: ["Sent to iPhone"], names: ["Bhai, Happy"] },
  wink: { text: ["Pixel 8 is connected"], names: ["Bhai, Wink"] },
  worried: { text: ["Couldn't send report.pdf", "Retry"], names: ["Bhai, Worried"] },
  notice: { text: ["Skipped a private copy"], names: ["Bhai, Rest"] },
  public: { text: ["Public Wi-Fi blocks phones", "Make Private"], names: ["Bhai, Worried"], variants: { "Make Private": "primary" }, fits: true },
  "sleepy-connecting": { text: ["Connecting"], names: ["Bhai, Sleepy"] },
  "sleepy-reconnecting": { text: ["Reconnecting"], names: ["Bhai, Sleepy"] },
  "sleepy-nophone": { names: ["Bhai, Sleepy"], absent: ["No phone yet", "Add your phone", "phone connected"] },
  "bhai-off": { names: ["1 phone connected"], absent: ["instagram.com"], noBhai: true },
  "live-reaction": { names: ["Bhai, Rest", "1 phone connected"] },
  "live-retry": { text: ["Couldn't send report.pdf", "Retry"], names: ["Bhai, Worried"] },
  "live-peek-hold": { text: ["Text from Pixel 8"], names: ["Bhai, Glance"] },
  "live-pair": { text: ["Deny", "Allow"], names: ["Bhai, Surprised"], role: "alertdialog", order: ["Deny", "Allow"], primaries: ["Allow"] },
  "live-pick-busy": { text: ["Send report.pdf to"], names: ["Bhai, Glance"], role: "dialog", listbox: true },
  "peek-pair": {
    text: ["Pixel 8 wants to connect", "Code 4719. Check it matches the phone.", "Deny", "Allow"],
    names: ["Bhai, Surprised"],
    role: "alertdialog",
    pairSub: true,
    order: ["Deny", "Allow"],
    primaries: ["Allow"],
  },
  "peek-text": { text: ["Text from Pixel 8", "On your clipboard too", "Meet at the east gate at 6. Gate code 4471.", "Copy"], names: ["Bhai, Glance"], primaries: ["Copy"] },
  "peek-copied": { settle: "Copied", text: ["Text from Pixel 8", "Copied"], names: ["Bhai, Happy"], variants: { Copied: "done" } },
  "peek-blocked": {
    settle: "Could not copy",
    text: ["Text from Pixel 8", "4 min ago", "Could not copy. Select the text and press Ctrl+C.", "Copy"],
    names: ["Bhai, Worried"],
    variants: { Copy: "glass" },
  },
  "peek-link": { text: ["Link from iPhone", "now", "instagram.com", "/p/C9xQ2-travel-reel", "Copy", "Open"], names: ["Bhai, Glance"], order: ["Copy", "Open"], primaries: ["Open"] },
  "peek-file": { text: ["beach.jpg", "From iPhone · 4.2 MB · saved to Downloads", "Show in folder", "View"], names: ["Bhai, Happy"], order: ["Show in folder", "View"], primaries: ["View"] },
  "peek-sending": { text: ["Sending report.pdf to Pixel 8", "2.1 of 5.0 MB", "Cancel"], names: ["Bhai, Busy", "Sending report.pdf"], variants: { Cancel: "quiet" } },
  "peek-missed": { text: ["Drop onto a device or Keep on shelf", "The file was let go outside the targets."], names: ["Bhai, Glance"] },
  "peek-folder": { text: ["Folders are skipped. Only files can be sent."], names: ["Bhai, Worried"] },
  "peek-long": { names: ["Bhai, Glance"], primaries: ["Copy"] },
  "peek-file-long": { names: ["Bhai, Happy"], primaries: ["View"] },
  drop: { text: ["Drop to send", "Esc cancels", "report.pdf", "+2", "All phones", "2 phones", "Pixel 8", "Ready", "iPhone", "Waits until it opens sharebhai", "Keep on shelf", "Choose later"], names: ["Bhai, Glance"], role: "region", passive: true },
  pick: {
    text: ["Send 3 files to", "1 folder skipped. Only files can be sent.", "Cancel · Esc", "All phones", "Pixel 8", "iPhone", "Keep on shelf"],
    names: ["Bhai, Glance"],
    role: "dialog",
    listbox: true,
    variants: { "Cancel · Esc": "quiet" },
  },
  "pick-none": {
    text: ["Send report.pdf to", "Cancel · Esc", "Add a phone", "No phone is paired yet", "Keep on shelf", "Could not keep report.pdf. The file is no longer there."],
    names: ["Bhai, Sleepy"],
    role: "dialog",
    listbox: true,
  },
  "pick-long": { names: ["Bhai, Glance"], role: "dialog", listbox: true },
};

export const P2_IDS = Object.keys(EXPECT);

export function p2StateIds(webRoot) {
  const source = readFileSync(path.join(webRoot, "src/island/p2States.tsx"), "utf8");
  return [...source.matchAll(/\{\s*id: "([^"]+)",\s*mode:/g)].map((m) => m[1]);
}

export const probe = ({ min, scope: scopeSelector }) => {
  const problems = [];
  const shell = document.querySelector(".shell");
  if (!shell) return ["no .shell on the page"];
  const scope = scopeSelector ? shell.querySelector(scopeSelector) : shell;
  if (!scope) return [`no ${scopeSelector} on the page`];
  const sr = shell.getBoundingClientRect();
  const name = (el) => {
    const label = el.getAttribute("aria-label");
    if (label) return label.trim();
    const by = el.getAttribute("aria-labelledby");
    if (by) return by.split(/\s+/).map((id) => document.getElementById(id)?.textContent ?? "").join(" ").trim();
    return (el.textContent ?? "").trim();
  };
  const describe = (el) => `${el.tagName.toLowerCase()} "${name(el).slice(0, 30)}"`;
  const visible = (el) => {
    const s = getComputedStyle(el);
    const r = el.getBoundingClientRect();
    return s.visibility !== "hidden" && s.display !== "none" && r.width > 1 && r.height > 1;
  };
  const boxes = [...scope.querySelectorAll('button, [role="option"], [role="img"], [data-ui="chip"], [data-ui="progress"], img')].filter(visible);
  for (const el of boxes) {
    const r = el.getBoundingClientRect();
    if (r.left < sr.left - 0.5 || r.right > sr.right + 0.5 || r.top < sr.top - 0.5 || r.bottom > sr.bottom + 0.5) {
      problems.push(`${describe(el)} sticks out of the island shape`);
    }
  }
  for (const el of scope.querySelectorAll("button, [role=option]")) {
    if (!visible(el)) continue;
    const r = el.getBoundingClientRect();
    if (r.width < min - 0.5 || r.height < min - 0.5) problems.push(`${describe(el)} is ${Math.round(r.width)}x${Math.round(r.height)}, under ${min}x${min}`);
    if (!name(el)) problems.push(`${el.tagName.toLowerCase()} has no accessible name`);
  }
  for (const el of scope.querySelectorAll('[role="img"], [role="dialog"], [role="alertdialog"], [role="listbox"], [role="progressbar"], ul[aria-label]')) {
    if (!el.getAttribute("aria-label") && !el.getAttribute("aria-labelledby")) problems.push(`${el.getAttribute("role") ?? el.tagName} has no accessible name`);
  }
  const meets = (a, b) => Math.min(a.right, b.right) - Math.max(a.left, b.left) > 1 && Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top) > 1;
  const clipBoxes = (el) => {
    const out = [];
    for (let n = el; n && n !== document.body; n = n.parentElement) {
      const o = getComputedStyle(n);
      if (n === shell || o.overflowX !== "visible" || o.overflowY !== "visible") out.push(n.getBoundingClientRect());
    }
    return out;
  };
  const controls = [...scope.querySelectorAll('button, [role="option"], [role="img"], [data-ui="chip"]')].filter(visible);
  const walker = document.createTreeWalker(scope, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    if (!node.nodeValue.trim()) continue;
    const parent = node.parentElement;
    if (!parent || !visible(parent)) continue;
    const range = document.createRange();
    range.selectNodeContents(node);
    const clips = clipBoxes(parent);
    for (const raw of range.getClientRects()) {
      if (raw.width < 0.5 || raw.height < 0.5) continue;
      if (!clips.every((c) => meets(raw, c))) continue;
      const r = {
        left: Math.max(raw.left, ...clips.map((c) => c.left)),
        right: Math.min(raw.right, ...clips.map((c) => c.right)),
        top: Math.max(raw.top, ...clips.map((c) => c.top)),
        bottom: Math.min(raw.bottom, ...clips.map((c) => c.bottom)),
      };
      for (const c of controls) {
        if (c.contains(node)) continue;
        if (c.matches('[role="option"]') && c.contains(parent)) continue;
        if (meets(r, c.getBoundingClientRect())) problems.push(`text "${node.nodeValue.trim().slice(0, 30)}" overlaps ${describe(c)}`);
      }
    }
  }
  for (let i = 0; i < controls.length; i++) {
    for (let j = i + 1; j < controls.length; j++) {
      const a = controls[i];
      const b = controls[j];
      if (a.contains(b) || b.contains(a)) continue;
      if (meets(a.getBoundingClientRect(), b.getBoundingClientRect())) problems.push(`${describe(a)} overlaps ${describe(b)}`);
    }
  }
  if (shell.scrollHeight > shell.clientHeight + 1) problems.push(`content is taller than the shape (${shell.scrollHeight} > ${shell.clientHeight})`);
  return problems;
};

const facts = () => {
  const shell = document.querySelector(".shell");
  const buttons = [...shell.querySelectorAll("button")].map((b) => ({
    text: (b.textContent ?? "").trim(),
    variant: b.getAttribute("data-variant"),
  }));
  const names = [...shell.querySelectorAll('[role="img"]')].map((e) => e.getAttribute("aria-label") ?? "");
  const progress = [...shell.querySelectorAll('[role="progressbar"]')].map((e) => e.getAttribute("aria-label") ?? "");
  const roots = [...shell.querySelectorAll("[role]")].map((e) => e.getAttribute("role"));
  const sub = shell.querySelector('[data-ui="peek"] b + span');
  const code = sub?.querySelector("span");
  let pairSub = null;
  if (sub && code && sub.firstChild?.nodeType === Node.TEXT_NODE) {
    const range = document.createRange();
    range.selectNodeContents(sub.firstChild);
    const head = range.getBoundingClientRect();
    const c = code.getBoundingClientRect();
    const mid = c.top + c.height / 2;
    pairSub = {
      lines: Math.round(sub.getBoundingClientRect().height / parseFloat(getComputedStyle(sub).lineHeight)),
      codeDisplay: getComputedStyle(code).display,
      codeOnHeadLine: mid >= head.top && mid <= head.bottom,
    };
  }
  return {
    pairSub,
    text: (shell.textContent ?? "").replace(/\s+/g, " "),
    buttons,
    names: [...names, ...progress],
    roles: roots,
    bhai: shell.querySelectorAll('[data-ui="bhai"]').length,
    clipped: [...shell.querySelectorAll("*")]
      .filter((e) => e.children.length === 0 && e.textContent.trim() && e.scrollWidth > e.clientWidth + 1 && getComputedStyle(e).overflow !== "visible")
      .map((e) => e.textContent.trim()),
    activeFaces: [...shell.querySelectorAll('[data-ui="bhai"]')].map((b) => b.getAttribute("data-state")),
    options: shell.querySelectorAll('[data-ui="target"]').length,
    targetIds: [...shell.querySelectorAll("[data-target]")].map((e) => e.getAttribute("data-target")),
  };
};

function checkExpectations(id, expect, f, failures, label) {
  const bad = (msg) => failures.push(`${label}: ${msg}`);
  for (const t of expect.text ?? []) if (!f.text.includes(t)) bad(`missing text "${t}"`);
  for (const t of expect.absent ?? []) if (f.text.includes(t) || f.names.some((x) => x.includes(t))) bad(`"${t}" should not show`);
  for (const n of expect.names ?? []) if (!f.names.some((x) => x.includes(n))) bad(`missing accessible name "${n}"`);
  if (expect.pairSub) {
    const s = f.pairSub;
    if (!s) bad("the pair peek has no code inside its sub line");
    else {
      if (s.lines > 2) bad(`the pair sub line wraps onto ${s.lines} lines, at most 2 are allowed`);
      if (s.codeDisplay !== "inline") bad(`the pair code is display:${s.codeDisplay}, it must stay inline`);
      if (!s.codeOnHeadLine) bad('the pair code is not on the same line as "Code"');
    }
  }
  if (expect.noBhai && f.bhai > 0) bad("Bhai is shown but Show Bhai is off");
  if (expect.fits) for (const t of f.clipped) bad(`"${t}" is cut off`);
  if (!expect.noBhai && f.bhai === 0) bad("Bhai is missing");
  if (expect.role && !f.roles.includes(expect.role)) bad(`missing role ${expect.role}`);
  if (expect.listbox && !f.roles.includes("listbox")) bad("the target list is not a listbox in choose mode");
  if (expect.passive && f.roles.includes("listbox")) bad("the drop tray target list must be passive, not a listbox");
  if (expect.order) {
    const at = expect.order.map((t) => f.buttons.findIndex((b) => b.text.includes(t)));
    if (at.some((i) => i < 0) || at.some((v, i) => i > 0 && v < at[i - 1])) bad(`buttons are not in the order ${expect.order.join(", ")}`);
  }
  if (expect.primaries) {
    const got = f.buttons.filter((b) => b.variant === "primary").map((b) => b.text);
    if (got.length !== expect.primaries.length || expect.primaries.some((t) => !got.some((g) => g.includes(t)))) {
      bad(`primary buttons are [${got.join(", ")}], expected [${expect.primaries.join(", ")}]`);
    }
  }
  for (const [text, variant] of Object.entries(expect.variants ?? {})) {
    const b = f.buttons.find((x) => x.text.includes(text));
    if (!b || b.variant !== variant) bad(`button "${text}" is ${b?.variant ?? "missing"}, expected ${variant}`);
  }
  if (f.text.includes("undefined") || f.text.includes("NaN")) bad("the text contains undefined or NaN");
}

async function checkFocus(page, label, failures) {
  if ((await page.locator(".shell button").count()) === 0) return;
  const ring = () =>
    page.evaluate(() => {
      const el = document.activeElement;
      if (!el || el === document.body) return "nothing took focus";
      const s = getComputedStyle(el);
      const shown = (s.boxShadow && s.boxShadow !== "none") || (s.outlineStyle !== "none" && parseFloat(s.outlineWidth) > 0);
      return shown ? "" : el.tagName.toLowerCase() + ' "' + (el.textContent ?? "").trim().slice(0, 24) + '" shows no focus ring';
    });
  let problem = await ring();
  if (problem === "nothing took focus") {
    await page.keyboard.press("Tab");
    problem = await ring();
  }
  if (problem) failures.push(label + ": " + problem);
}

export async function checkIslandP2(browser, base, webRoot, failures, size) {
  const ids = p2StateIds(webRoot);
  for (const id of P2_IDS) if (!ids.includes(id)) failures.push(`island p2 ${id}: no such state in src/island/p2States.tsx`);
  for (const id of ids) if (!P2_IDS.includes(id)) failures.push(`island p2 ${id}: state has no expectations in scripts/island-p2-check.mjs`);
  const outDir = process.env.ISLAND_P2_PNG_DIR;
  if (outDir) mkdirSync(outDir, { recursive: true });
  const context = await browser.newContext({ viewport: { width: size[0], height: size[1] }, colorScheme: "dark" });
  const page = await context.newPage();
  let frames = 0;
  for (const id of ids) {
    if (!EXPECT[id]) continue;
    await page.goto(`${base}/island-preview.html?view=p2&state=${id}`);
    await page.waitForSelector(".shell .in > *");
    await page.evaluate(() => document.fonts.ready);
    const settle = EXPECT[id].settle;
    if (settle) {
      try {
        await page.waitForFunction((t) => (document.querySelector(".shell")?.textContent ?? "").includes(t), settle, { timeout: 8000 });
      } catch {
        failures.push(`island p2 ${id}, ${size[0]}px: the state never showed "${settle}" within 8 s`);
        continue;
      }
    }
    if (!settle) await page.waitForTimeout(700);
    frames++;
    const label = `island p2 ${id}, ${size[0]}px`;
    for (const p of await page.evaluate(probe, { min: MIN_TARGET })) failures.push(`${label}: ${p}`);
    checkExpectations(id, EXPECT[id], await page.evaluate(facts), failures, label);
    await checkFocus(page, label, failures);
    if (outDir && !id.startsWith("live-")) {
      await page.evaluate(() => document.activeElement?.blur?.());
      await page.waitForTimeout(150);
      const box = await page.locator(".shell").boundingBox();
      const pad = 28;
      const x = Math.max(0, box.x - pad);
      const y = Math.max(0, box.y - pad);
      await page.screenshot({
        path: path.join(outDir, `p2-${id}.png`),
        clip: { x, y, width: Math.min(size[0] - x, box.width + pad * 2), height: Math.min(size[1] - y, box.height + pad * 2) },
      });
    }
  }
  await context.close();
  await checkMinimal(browser, base, size, failures);
  await checkBehaviours(browser, base, size, failures);
  return frames;
}

async function openAt(browser, base, size, state, clock) {
  const context = await browser.newContext({ viewport: { width: size[0], height: size[1] }, colorScheme: "dark" });
  const page = await context.newPage();
  if (clock) await page.clock.install({ time: Date.now() });
  await page.goto(base + "/island-preview.html?view=p2&state=" + state);
  await page.waitForSelector(".shell .in > *");
  return { context, page };
}

const log = (page, key) => page.evaluate((k) => (window.p2log ?? {})[k] ?? 0, key);
const lineText = async (page) => {
  const line = page.locator('[data-ui="capsule-line"]');
  return (await line.count()) === 0 ? "" : ((await line.textContent()) ?? "").trim();
};
const faceOf = (page) => page.locator('[data-ui="bhai"]').first().getAttribute("data-state");

async function checkMinimal(browser, base, size, failures) {
  const bad = (msg) => failures.push("island minimal rest: " + msg);
  const widthOf = async (state, quiet = true) => {
    const { context, page } = await openAt(browser, base, size, state, true);
    await page.waitForTimeout(700);
    const box = await page.locator(".shell").boundingBox();
    await page.clock.runFor(120000);
    if (quiet && (await lineText(page)) !== "") bad(state + " grew a line after two minutes");
    await context.close();
    return Math.round(box.width);
  };
  const none = await widthOf("sleepy-nophone");
  const one = await widthOf("rest");
  const many = await widthOf("phones-many");
  const busy = await widthOf("busy-one", false);
  if (none > MINIMAL_MAX_W.none) bad("no phone is " + none + " px wide, expected at most " + MINIMAL_MAX_W.none);
  if (one > MINIMAL_MAX_W.one) bad("one phone is " + one + " px wide, expected at most " + MINIMAL_MAX_W.one);
  if (!(none < one && one < many)) bad("widths should grow with the glyph and the number, got " + [none, one, many].join(", "));
  if (busy <= many) bad("a transfer should be wider than the resting island, got " + busy + " against " + many);
}

async function checkBehaviours(browser, base, size, failures) {
  const bad = (what, msg) => failures.push("island " + what + ": " + msg);
  {
    const { context, page } = await openAt(browser, base, size, "live-reaction", true);
    await page.evaluate(() => window.p2.pair());
    await page.waitForTimeout(100);
    const said = await lineText(page);
    if (!said.includes("iPhone is connected")) bad("reaction", 'a new phone did not say "iPhone is connected", got "' + said + '"');
    if ((await faceOf(page)) !== "wink") bad("reaction", "a first pairing did not wink, Bhai is " + (await faceOf(page)));
    if ((await log(page, "wink")) !== 1) bad("reaction", "the wink was not recorded once");
    await page.clock.runFor(1300);
    if ((await lineText(page)).includes("connected")) bad("reaction", "the wink was still showing after 1.3 s");
    await page.evaluate(() => window.p2.sent());
    await page.waitForTimeout(100);
    if (!(await lineText(page)).includes("Sent to iPhone") || (await faceOf(page)) !== "happy") bad("reaction", "a sent result did not show Sent to iPhone with Happy Bhai");
    await page.clock.runFor(1300);
    if ((await lineText(page)).includes("Sent to")) bad("reaction", "Sent to iPhone was still showing after 1.3 s");
    await page.evaluate(() => window.p2.fail());
    await page.waitForTimeout(100);
    if (!(await lineText(page)).includes("Couldn't send report.pdf") || (await faceOf(page)) !== "worried") bad("reaction", "a failed send did not show Worried with the failure line");
    await page.evaluate(() => window.p2.fixed());
    await page.waitForTimeout(100);
    if ((await lineText(page)).includes("Couldn't send")) bad("reaction", "the failure stayed after the item was offered again");
    await context.close();
  }
  {
    const { context, page } = await openAt(browser, base, size, "live-retry", false);
    const retry = page.getByRole("button", { name: "Retry" });
    await retry.click();
    await page.waitForTimeout(150);
    if (!(await lineText(page)).includes("no longer on this PC")) bad("retry", "a refused retry did not show the server's sentence");
    if ((await retry.count()) !== 1 || (await retry.isDisabled())) bad("retry", "Retry is not available again after a refused retry");
    const lineBox = await page.locator('[data-ui="capsule-line"]').evaluate((el) => ({ h: el.scrollHeight, c: el.clientHeight }));
    if (lineBox.h > lineBox.c + 1) bad("retry", "the error line is taller than two lines");
    await retry.click();
    await page.waitForTimeout(150);
    if ((await log(page, "retry")) !== 2) bad("retry", "the second press did not retry");
    if ((await lineText(page)).includes("no longer on this PC")) bad("retry", "the error stayed after a retry that was accepted");
    await context.close();
  }
  {
    const { context, page } = await openAt(browser, base, size, "live-peek-hold", false);
    await page.getByRole("button", { name: "Copy" }).focus();
    if ((await log(page, "holdOn")) < 1) bad("peek hold", "focus on the peek did not hold it open");
    await page.evaluate(() => document.activeElement?.blur?.());
    if ((await log(page, "holdOff")) < 1) bad("peek hold", "leaving the peek with focus did not release the hold");
    await context.close();
  }
  {
    const { context, page } = await openAt(browser, base, size, "live-pair", false);
    const posts = [];
    await page.route("**/pc/api/pairing/r1/approve", (route) => {
      posts.push("approve");
      route.fulfill({ status: 204 });
    });
    await page.route("**/pc/api/pairing/r1/deny", (route) => {
      posts.push("deny");
      route.fulfill({ status: 500, body: "Could not deny. Try again." });
    });
    const focused = await page.evaluate(() => (document.activeElement?.textContent ?? "").trim());
    if (focused !== "Deny") bad("pair peek", 'focus should start on Deny when the window has focus, it is on "' + focused + '"');
    await page.getByRole("button", { name: "Deny" }).click();
    await page.waitForTimeout(200);
    const alert = (await page.locator('[role="alert"]').textContent()) ?? "";
    if (!alert.includes("Could not deny")) bad("pair peek", "a refused Deny did not show its error");
    if (await page.getByRole("button", { name: "Allow" }).isDisabled()) bad("pair peek", "the buttons stayed disabled after a refused Deny");
    await page.getByRole("button", { name: "Allow" }).click();
    await page.getByRole("button", { name: "Allow" }).click({ force: true, timeout: 500 }).catch(() => {});
    await page.waitForTimeout(200);
    const approvals = posts.filter((p) => p === "approve").length;
    if (approvals !== 1) bad("pair peek", "Allow posted " + approvals + " times, expected once");
    if (!(await page.getByRole("button", { name: "Allow" }).isDisabled())) bad("pair peek", "Allow is still active while the request is being sent");
    await context.close();
  }
  {
    const { context, page } = await openAt(browser, base, size, "live-pick-busy", false);
    await page.waitForTimeout(200);
    await page.keyboard.press("Enter");
    await page.keyboard.press("Enter");
    await page.keyboard.press("Enter");
    await page.waitForTimeout(100);
    const during = await page.evaluate(() => ({ disabled: document.activeElement?.getAttribute("aria-disabled"), role: document.activeElement?.getAttribute("role") }));
    const chosen = await log(page, "chosen");
    if (chosen !== 1) bad("picker", "repeated Enter sent " + chosen + " times, expected once");
    if (during.disabled !== "true" || during.role !== "option") bad("picker", "while sending, the focused target should stay focused and be aria-disabled");
    await page.waitForTimeout(800);
    const after = await page.evaluate(() => document.activeElement?.getAttribute("aria-disabled"));
    if (after === "true") bad("picker", "the targets stayed disabled after the send finished");
    await context.close();
  }
}
