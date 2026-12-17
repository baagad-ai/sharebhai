export const INTERACTIVE =
  'button, a[href], input:not([type="hidden"]), [role="option"], [role="tab"], [role="radio"], [role="menuitem"], [role="switch"]';

export const STATIC_PROBE = (selector) => {
  const problems = [];
  const visible = (el) => {
    const s = getComputedStyle(el);
    const r = el.getBoundingClientRect();
    return s.visibility !== "hidden" && s.display !== "none" && r.width > 1 && r.height > 1;
  };
  const describe = (el) => {
    const text = (el.getAttribute("aria-label") || el.textContent || "").trim().slice(0, 30);
    return `${el.tagName.toLowerCase()}[${el.getAttribute("data-ui") || el.getAttribute("role") || ""}] "${text}"`;
  };
  const meets = (a, b) => Math.min(a.right, b.right) - Math.max(a.left, b.left) > 1 && Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top) > 1;

  for (const el of document.querySelectorAll("[data-ui]")) {
    if (["scrim", "progress"].includes(el.getAttribute("data-ui")) || el instanceof SVGElement || !visible(el)) continue;
    const kids = [...el.children].filter((c) => visible(c) && getComputedStyle(c).position !== "absolute");
    for (let i = 0; i < kids.length; i++) {
      for (let j = i + 1; j < kids.length; j++) {
        if (meets(kids[i].getBoundingClientRect(), kids[j].getBoundingClientRect())) {
          problems.push(`${describe(el)}: ${describe(kids[i])} overlaps ${describe(kids[j])}`);
        }
      }
    }
    if (el.matches("button, [data-ui=chip], [data-ui=filter-chip], [data-ui=tab]") && el.scrollWidth > el.clientWidth + 1) {
      problems.push(`${describe(el)}: text is clipped (${el.scrollWidth} > ${el.clientWidth})`);
    }
  }

  for (const el of document.querySelectorAll(selector)) {
    if (!visible(el)) continue;
    const touch = Boolean(el.closest('[data-size="touch"]'));
    const link = el.matches('[data-ui="link-button"]');
    const inGroup = el.matches('[role="tab"]') || (el.matches("input") && Boolean(el.closest('[data-ui="segmented"]')));
    const min = touch ? 44 : link || inGroup ? 24 : 28;
    const r = el.getBoundingClientRect();
    if (r.height < min - 0.5) problems.push(`${describe(el)} is ${Math.round(r.height)} px tall, below ${min}`);

    const labelled = el.getAttribute("aria-labelledby");
    const name =
      el.getAttribute("aria-label") ||
      (labelled ? document.getElementById(labelled)?.textContent : "") ||
      [...(el.labels ?? [])].map((l) => l.textContent).join(" ") ||
      el.textContent ||
      el.getAttribute("title") ||
      "";
    if (!name.trim()) problems.push(`${el.tagName.toLowerCase()}[${el.getAttribute("data-ui") || el.getAttribute("role") || ""}] has no accessible name`);
  }
  return problems;
};

export async function checkFocusRings(page, failures, label) {
  await page.locator("h1").click();
  await page.evaluate(() => {
    document.activeElement?.blur?.();
    window.__shadow = new WeakMap();
    for (const el of document.querySelectorAll("*")) window.__shadow.set(el, getComputedStyle(el).boxShadow);
  });
  const seen = new Set();
  let focused = 0;
  for (let i = 0; i < 200; i++) {
    await page.keyboard.press("Tab");
    await page.waitForTimeout(30);
    const r = await page.evaluate(() => {
      const el = document.activeElement;
      if (!el || el === document.body) return { done: true };
      if (!el.dataset.pvSeen) el.dataset.pvSeen = String(document.querySelectorAll("[data-pv-seen]").length);
      const key = el.dataset.pvSeen;
      const skip = el.hasAttribute("data-force");
      const scope = el.closest('label, [data-ui="field"]') ?? el;
      let changed = false;
      for (const x of [scope, ...scope.querySelectorAll("*")]) {
        const now = getComputedStyle(x).boxShadow;
        if (now !== "none" && now !== window.__shadow.get(x)) changed = true;
      }
      const name = `${el.tagName.toLowerCase()}[${el.getAttribute("data-ui") || el.getAttribute("role") || ""}] "${(el.getAttribute("aria-label") || el.textContent || el.id || "").trim().slice(0, 30)}"`;
      return { key, skip, changed, visible: el.matches(":focus-visible"), name };
    });
    if (r.done || seen.has(r.key)) break;
    seen.add(r.key);
    if (r.skip) continue;
    focused++;
    if (!r.visible) failures.push(`${label}: ${r.name} focused by keyboard but :focus-visible does not match`);
    else if (!r.changed) failures.push(`${label}: ${r.name} shows no focus ring (box-shadow did not change)`);
  }
  if (focused < 25) failures.push(`${label}: only ${focused} elements were reachable by Tab, expected at least 25`);
  await page.evaluate(() => {
    document.activeElement?.blur?.();
    for (const el of document.querySelectorAll("[data-pv-seen]")) el.removeAttribute("data-pv-seen");
  });
}

const activeInfo = (page) =>
  page.evaluate(() => {
    const el = document.activeElement;
    return { id: el?.id ?? "", role: el?.getAttribute("role") ?? "", text: (el?.textContent ?? "").trim(), inDialog: Boolean(el?.closest('[role="dialog"]')) };
  });

export async function checkControlBehaviour(page, failures, label) {
  const expect = (cond, message) => {
    if (!cond) failures.push(`${label}: ${message}`);
  };
  const menuCount = () => page.locator('[role="menu"]').count();

  await page.locator("#menu-opener").click();
  let a = await activeInfo(page);
  expect(a.role === "menuitem" && a.text.startsWith("Show in folder"), `menu opens with focus on its first item, got ${JSON.stringify(a)}`);
  await page.keyboard.press("ArrowDown");
  a = await activeInfo(page);
  expect(a.text.startsWith("Open"), `ArrowDown moves to the next item, got "${a.text}"`);
  await page.keyboard.press("End");
  a = await activeInfo(page);
  expect(a.text.startsWith("Delete"), `End moves to the last item, got "${a.text}"`);
  await page.keyboard.press("ArrowDown");
  a = await activeInfo(page);
  expect(a.text.startsWith("Show in folder"), `ArrowDown wraps to the first item, got "${a.text}"`);
  await page.keyboard.press("Home");
  await page.keyboard.press("Escape");
  a = await activeInfo(page);
  expect((await menuCount()) === 2 && a.id === "menu-opener", "Esc closes the menu and returns focus to the opener");

  await page.locator("#menu-opener").click();
  await page.keyboard.press("Enter");
  expect((await page.locator("#menu-last").textContent()) === "show" && (await menuCount()) === 2, "Enter chooses the first item and closes the menu");

  await page.locator("#menu-opener").click();
  await page.locator("h1").click();
  expect((await menuCount()) === 2, "a click outside closes the menu");

  await page.locator("#sheet-opener").click();
  a = await activeInfo(page);
  expect(a.inDialog, "the sheet takes focus when it opens");
  let escaped = false;
  for (let i = 0; i < 6; i++) {
    await page.keyboard.press("Tab");
    if (!(await activeInfo(page)).inDialog) escaped = true;
  }
  for (let i = 0; i < 6; i++) {
    await page.keyboard.press("Shift+Tab");
    if (!(await activeInfo(page)).inDialog) escaped = true;
  }
  expect(!escaped, "Tab and Shift+Tab stay inside the sheet");
  await page.keyboard.press("Escape");
  a = await activeInfo(page);
  expect((await page.locator('[role="dialog"]').count()) === 0 && a.id === "sheet-opener", "Esc closes the sheet and returns focus to the opener");
  await page.locator("#sheet-opener").click();
  await page.mouse.click(8, 8);
  expect((await page.locator('[role="dialog"]').count()) === 0, "tapping the scrim closes the sheet");

  await page.locator('[role="radiogroup"][aria-label="Filter history"] [role="radio"][tabindex="0"]').focus();
  await page.keyboard.press("ArrowRight");
  const chip = await page.locator('[role="radiogroup"][aria-label="Filter history"] [aria-checked="true"]').textContent();
  expect(chip?.startsWith("Photos"), `ArrowRight selects the next filter chip, got "${chip}"`);

  await page.locator('[role="tablist"] [role="tab"][tabindex="0"]').focus();
  await page.keyboard.press("End");
  expect(((await page.locator('[role="tab"][aria-selected="true"]').textContent()) ?? "").startsWith("Pinned"), "End selects the last tab");

  await page.locator('input[type="radio"]:checked').focus();
  await page.keyboard.press("ArrowRight");
  expect(await page.locator('input[type="radio"][value="still"]').isChecked(), "ArrowRight selects the next segment");

  const picker = '[role="listbox"][aria-label="Send to"]';
  await page.locator(`${picker} [role="option"][tabindex="0"]`).focus();
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("Enter");
  expect((await page.locator("#target-last").textContent()) === "iphone", "arrow then Enter chooses the next target");
  await page.locator(`${picker} [role="option"][tabindex="0"]`).focus();
  await page.keyboard.press("End");
  expect((await page.locator(`${picker} [role="option"][aria-selected="true"]`).textContent())?.startsWith("Keep on shelf"), "End moves the hot target to the last one");
  await page.keyboard.press("Escape");
  expect((await page.locator("#target-last").textContent()) === "cancel", "Esc cancels the picker");
}

export async function checkControlMetrics(page, failures, label) {
  const problems = await page.evaluate(() => {
    const out = [];
    const round = (v) => Math.round(v * 10) / 10;
    for (const tabs of document.querySelectorAll('[data-ui="tabs"]')) {
      const box = tabs.getBoundingClientRect();
      const kids = [...tabs.children].reduce((sum, c) => sum + c.getBoundingClientRect().width, 0);
      if (box.width > kids + 80) out.push("tabs stretch to " + round(box.width) + " px for " + round(kids) + " px of tabs");
      if (Math.abs(box.height - 32) > 0.6) out.push("tabs are " + round(box.height) + " px tall, the board draws 32");
    }
    for (const touch of document.querySelectorAll('[data-ui="button"][data-size="touch"]')) {
      const size = getComputedStyle(touch).fontSize;
      if (size !== "15px") out.push("a touch button label is " + size + ", the board draws 15px");
    }
    for (const seg of document.querySelectorAll('[data-ui="segmented"]')) {
      const h = seg.getBoundingClientRect().height;
      if (Math.abs(h - 32) > 0.6) out.push("segmented is " + round(h) + " px tall, the board draws 32");
    }
    for (const box of document.querySelectorAll('[data-ui="field"]')) {
      const want = box.matches('[data-size="touch"]') ? 44 : 40;
      const h = box.getBoundingClientRect().height;
      if (Math.abs(h - want) > 0.6) out.push("field is " + round(h) + " px tall, the board draws " + want);
    }
    return out;
  });
  for (const p of problems) failures.push(label + ": " + p);
}
