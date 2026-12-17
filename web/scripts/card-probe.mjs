export const overlapProbe = (card) => {
  const out = [];
  const describe = (el) => `${el.tagName.toLowerCase()} "${(el.getAttribute("aria-label") || el.textContent || "").trim().slice(0, 30)}"`;
  const clipBoxes = (el, card) => {
    const boxes = [];
    for (let n = el; n; n = n.parentElement) {
      const o = getComputedStyle(n);
      if (n === card || o.overflowX !== "visible" || o.overflowY !== "visible") boxes.push(n.getBoundingClientRect());
      if (n === card) break;
    }
    return boxes;
  };
  const meets = (a, b) => Math.min(a.right, b.right) - Math.max(a.left, b.left) > 1 && Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top) > 1;
  {
    const bar = card.querySelector('[data-ui="card-actions"]');
    const name = describe(card);
    if (!bar) return [`${name} has no [data-ui=card-actions]`];
    const style = getComputedStyle(bar);
    if (style.visibility !== "visible" || Number(style.opacity) < 0.99) {
      return [`${name}: the actions are not shown (visibility ${style.visibility}, opacity ${style.opacity})`];
    }
    const acts = [...bar.children].map((c) => ({ el: c, box: c.getBoundingClientRect() }));
    const cardBox = card.getBoundingClientRect();
    for (const a of acts) {
      if (a.box.left < cardBox.left - 0.5 || a.box.right > cardBox.right + 0.5 || a.box.bottom > cardBox.bottom + 0.5) {
        out.push(`${name}: ${describe(a.el)} sticks out of the card`);
      }
    }
    const walker = document.createTreeWalker(card, NodeFilter.SHOW_TEXT);
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      if (!node.nodeValue.trim() || bar.contains(node)) continue;
      const range = document.createRange();
      range.selectNodeContents(node);
      const clips = clipBoxes(node.parentElement, card);
      for (const r of range.getClientRects()) {
        if (r.width < 0.5 || r.height < 0.5) continue;
        if (!clips.every((c) => meets(r, c))) continue;
        for (const a of acts) {
          if (meets(r, a.box)) {
            out.push(`${name}: text "${node.nodeValue.trim().slice(0, 30)}" is under ${describe(a.el)}`);
          }
        }
      }
    }
  }
  return out;
};
