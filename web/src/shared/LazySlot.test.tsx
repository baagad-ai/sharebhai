import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { EAGER_SLOTS, LazySlot } from "./LazySlot";

describe("LazySlot", () => {
  it("renders the first slots in full so the list never opens blank", () => {
    const html = renderToStaticMarkup(
      <LazySlot index={EAGER_SLOTS - 1} estimate={120}>
        <article>card</article>
      </LazySlot>,
    );
    expect(html).toContain("<article>card</article>");
    expect(html).not.toContain("data-lazy");
  });

  it("stands in with a hidden spacer of the estimated height until the slot is near the screen", () => {
    const html = renderToStaticMarkup(
      <LazySlot index={EAGER_SLOTS} estimate={120}>
        <article>card</article>
      </LazySlot>,
    );
    expect(html).not.toContain("card");
    expect(html).toContain('data-lazy="true"');
    expect(html).toContain('aria-hidden="true"');
    expect(html).toMatch(/style="height:120px;?"/);
  });

  it("keeps the data attribute on the spacer too, so a card id still finds its place", () => {
    const html = renderToStaticMarkup(
      <LazySlot index={EAGER_SLOTS} estimate={120} className="cell" data-card-id={9}>
        <article>card</article>
      </LazySlot>,
    );
    expect(html).toContain('data-card-id="9"');
    expect(html.match(/<div/g)).toHaveLength(1);
  });

  it("keeps the data attribute and class on the host so selection and focus lookups still work", () => {
    const html = renderToStaticMarkup(
      <LazySlot index={0} className="cell" data-card-id={7}>
        <article>card</article>
      </LazySlot>,
    );
    expect(html).toContain('class="cell"');
    expect(html).toContain('data-card-id="7"');
  });

  it("lets a page ask for a smaller eager window", () => {
    const html = renderToStaticMarkup(
      <LazySlot index={6} estimate={120} eager={6}>
        <article>card</article>
      </LazySlot>,
    );
    expect(html).toContain('data-lazy="true"');
  });
});
