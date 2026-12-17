import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { Button, Field, IconButton, PresenceDot, Progress, SectionLabel } from "./index";

const html = (el: React.ReactElement) => renderToStaticMarkup(el);

describe("Button", () => {
  it("is a real button that does not submit by default", () => {
    const out = html(<Button>Copy</Button>);
    expect(out).toContain("<button");
    expect(out).toContain('type="button"');
    expect(out).toContain('data-ui="button"');
    expect(out).toContain('data-variant="glass"');
  });
  it("carries its variant and size as data attributes", () => {
    const out = html(
      <Button variant="primary" size="compact">
        View
      </Button>,
    );
    expect(out).toContain('data-variant="primary"');
    expect(out).toContain('data-size="compact"');
  });
  it("busy marks the button aria-disabled and says so", () => {
    const out = html(<Button busy>Saving</Button>);
    expect(out).toContain('aria-disabled="true"');
    expect(out).toContain('aria-busy="true"');
  });
});

describe("IconButton", () => {
  it("names itself with aria-label", () => {
    const out = html(
      <IconButton label="Close">
        <svg />
      </IconButton>,
    );
    expect(out).toContain('aria-label="Close"');
    expect(out).toContain('data-ui="icon-button"');
  });
});

describe("Field", () => {
  it("shows a visible label tied to the input", () => {
    const out = html(<Field label="Phone name" defaultValue="Pixel" />);
    expect(out).toMatch(/<label[^>]*for="([^"]+)"[^>]*>Phone name<\/label>/);
    const id = /for="([^"]+)"/.exec(out)![1];
    expect(out).toContain(`id="${id}"`);
  });
  it("hides the label as aria-label and renders a bare input", () => {
    const out = html(<Field label="Search history" hideLabel placeholder="Search" />);
    expect(out).not.toContain("<label");
    expect(out).toContain('aria-label="Search history"');
  });
  it("marks an error invalid and announces it", () => {
    const out = html(<Field label="Name" error="Too long" />);
    expect(out).toContain('aria-invalid="true"');
    expect(out).toContain('role="alert"');
    expect(out).toContain("Too long");
  });
  it("sets the large size as a data attribute", () => {
    expect(html(<Field label="Search" hideLabel size="lg" />)).toContain('data-size="lg"');
  });
});

describe("PresenceDot", () => {
  it("is decorative without a label", () => {
    const out = html(<PresenceDot state="here" />);
    expect(out).toContain('aria-hidden="true"');
    expect(out).toContain('data-state="here"');
  });
  it("is an image with a label", () => {
    const out = html(<PresenceDot state="away" label="Away" />);
    expect(out).toContain('role="img"');
    expect(out).toContain('aria-label="Away"');
  });
});

describe("SectionLabel", () => {
  it("renders the tag asked for with an optional count", () => {
    const out = html(
      <SectionLabel as="h3" count={4}>
        Files
      </SectionLabel>,
    );
    expect(out).toContain("<h3");
    expect(out).toContain("Files");
    expect(out).toContain(">4<");
  });
});

describe("Progress", () => {
  it("exposes a clamped value as a progressbar", () => {
    const out = html(<Progress value={140} label="photo.jpg 100%" />);
    expect(out).toContain('role="progressbar"');
    expect(out).toContain('aria-valuenow="100"');
    expect(out).toContain('aria-label="photo.jpg 100%"');
    expect(out).toContain("scaleX(1)");
  });
});
