import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import {
  BigCode,
  Button,
  Chip,
  Field,
  Fingerprint,
  FilterChips,
  IconButton,
  LinkButton,
  Menu,
  Notice,
  Segmented,
  Sheet,
  Steps,
  Switch,
  Tabs,
  TargetList,
} from "./index";
import buttonCss from "./Button/Button.module.css?raw";
import tokensCss from "./tokens.css?raw";
import fieldCss from "./Field/Field.module.css?raw";
import iconButtonCss from "./IconButton/IconButton.module.css?raw";
import menuCss from "./Menu/Menu.module.css?raw";
import progressCss from "./Progress/Progress.module.css?raw";
import segmentedCss from "./Segmented/Segmented.module.css?raw";
import switchCss from "./Switch/Switch.module.css?raw";
import tabsCss from "./Tabs/Tabs.module.css?raw";

const html = (el: React.ReactElement) => renderToStaticMarkup(el);
const noop = () => {};

describe("Button kinds and sizes", () => {
  it("carries every canvas kind", () => {
    for (const kind of ["primary", "glass", "quiet", "danger", "danger-solid", "done"] as const) {
      expect(html(<Button variant={kind}>Go</Button>)).toContain(`data-variant="${kind}"`);
    }
  });
  it("carries every canvas size and defaults to control", () => {
    for (const size of ["compact", "control", "large", "touch"] as const) {
      expect(html(<Button size={size}>Go</Button>)).toContain(`data-size="${size}"`);
    }
    expect(html(<Button>Go</Button>)).toContain('data-size="control"');
  });
  it("shows a check on the done kind", () => {
    expect(html(<Button variant="done">Copied</Button>)).toContain("<svg");
  });
  it("renders the icon slot before the label", () => {
    const out = html(<Button icon={<i data-icon="send" />}>Send</Button>);
    expect(out.indexOf("data-icon")).toBeLessThan(out.indexOf("Send"));
  });
  it("is aria-disabled and busy together, so it keeps keyboard focus", () => {
    const out = html(<Button busy>Sending</Button>);
    expect(out).toContain('aria-disabled="true"');
    expect(out).toContain('aria-busy="true"');
    expect(out).not.toMatch(/<button[^>]* disabled/);
  });
  it("stays natively disabled when it is disabled", () => {
    expect(html(<Button disabled>Go</Button>)).toMatch(/<button[^>]* disabled/);
  });
});

describe("IconButton", () => {
  it("takes size and kind", () => {
    const out = html(
      <IconButton label="More" size="touch" kind="glass">
        <svg />
      </IconButton>,
    );
    expect(out).toContain('data-size="touch"');
    expect(out).toContain('data-kind="glass"');
    expect(out).toContain('aria-label="More"');
  });
  it("defaults to quiet at control size", () => {
    const out = html(
      <IconButton label="More">
        <svg />
      </IconButton>,
    );
    expect(out).toContain('data-kind="quiet"');
    expect(out).toContain('data-size="control"');
  });
});

describe("LinkButton", () => {
  it("is a real button with link styling", () => {
    const out = html(<LinkButton>Add another phone</LinkButton>);
    expect(out).toContain("<button");
    expect(out).toContain('type="button"');
    expect(out).toContain('data-ui="link-button"');
  });
});

describe("Chip", () => {
  it("always renders its label and the tone", () => {
    const out = html(
      <Chip tone="ok" dot>
        Here now
      </Chip>,
    );
    expect(out).toContain("Here now");
    expect(out).toContain('data-tone="ok"');
    expect(out).toContain("aria-hidden");
  });
  it("leaves the dot out when not asked for", () => {
    expect(html(<Chip tone="away">Away</Chip>)).not.toContain("<i");
  });
});

describe("FilterChips", () => {
  const options = [
    { id: "all", label: "All" },
    { id: "files", label: "Files", count: 3 },
    { id: "none", label: "Links", count: 0 },
  ];
  it("is a radio group with one checked, tabbable chip", () => {
    const out = html(<FilterChips label="Filter history" options={options} value="files" onChange={noop} />);
    expect(out).toContain('role="radiogroup"');
    expect(out).toContain('aria-label="Filter history"');
    expect(out.match(/role="radio"/g)).toHaveLength(3);
    expect(out.match(/aria-checked="true"/g)).toHaveLength(1);
    expect(out.match(/tabindex="0"/g)).toHaveLength(1);
  });
  it("shows a count only when it is above zero", () => {
    const out = html(<FilterChips label="Filter history" options={options} value="all" onChange={noop} />);
    expect(out).toContain(">3<");
    expect(out).not.toContain(">0<");
  });
});

describe("Tabs", () => {
  const tabs = [
    { id: "recent", label: "Recent" },
    { id: "pinned", label: "Pinned", count: 3 },
  ];
  it("is a tablist whose tabs point at one panel", () => {
    const out = html(<Tabs label="History" tabs={tabs} value="pinned" onChange={noop} panelId="panel-1" />);
    expect(out).toContain('role="tablist"');
    expect(out.match(/role="tab"/g)).toHaveLength(2);
    expect(out.match(/aria-controls="panel-1"/g)).toHaveLength(2);
    expect(out.match(/aria-selected="true"/g)).toHaveLength(1);
    expect(out).toContain(">3<");
  });
  it("makes only the selected tab tabbable", () => {
    const out = html(<Tabs label="History" tabs={tabs} value="recent" onChange={noop} panelId="p" />);
    expect(out.match(/tabindex="0"/g)).toHaveLength(1);
    expect(out.match(/tabindex="-1"/g)).toHaveLength(1);
  });
});

describe("Notice", () => {
  it("is a status with a bold title and body", () => {
    const out = html(
      <Notice tone="warn" icon={<svg />} title="Waits until iPhone opens sharebhai">
        It is not on this Wi-Fi right now.
      </Notice>,
    );
    expect(out).toContain('role="status"');
    expect(out).toContain("<strong");
    expect(out).toContain("It is not on this Wi-Fi right now.");
    expect(out).toContain('data-tone="warn"');
  });
  it("is an alert when bad", () => {
    expect(html(<Notice tone="bad" title="Can't reach your PC" />)).toContain('role="alert"');
  });
  it("renders its action", () => {
    expect(html(<Notice tone="info" title="T" action={<button type="button">Retry</button>} />)).toContain("Retry");
  });
});

describe("Field additions", () => {
  it("renders the pill search look with a hotkey hint and a leading icon", () => {
    const out = html(<Field label="Search" hideLabel pill leading={<svg data-lead />} hotkey="/" />);
    expect(out).toContain('data-pill="true"');
    expect(out).toContain("data-lead");
    expect(out).toContain("<kbd");
    expect(out).toContain(">/<");
  });
  it("puts the error under the field with an icon and wires it up", () => {
    const out = html(<Field label="Name" error="Type a name first, up to 64 characters." errorIcon={<svg data-err />} />);
    expect(out).toContain('aria-invalid="true"');
    expect(out).toContain('role="alert"');
    expect(out).toContain("data-err");
    const id = /aria-describedby="([^"]+)"/.exec(out)![1];
    expect(out).toContain(`id="${id}"`);
  });
  it("has a touch size", () => {
    expect(html(<Field label="Message" hideLabel size="touch" />)).toContain('data-size="touch"');
  });
});

describe("Switch", () => {
  it("is a native checkbox with role switch and a label", () => {
    const out = html(<Switch label="Start with Windows" help="The island is ready when you sign in." checked onChange={noop} />);
    expect(out).toContain('type="checkbox"');
    expect(out).toContain('role="switch"');
    expect(out).toContain("checked");
    expect(out).toContain("Start with Windows");
    expect(out).toContain("The island is ready when you sign in.");
  });
  it("says its state in words when asked", () => {
    expect(html(<Switch label="A" checked={false} onChange={noop} showState />)).toContain(">Off<");
    expect(html(<Switch label="A" checked onChange={noop} showState />)).toContain(">On<");
  });
  it("disables itself and says busy", () => {
    const out = html(<Switch label="A" checked onChange={noop} busy />);
    expect(out).toContain("disabled");
    expect(out).toContain('aria-busy="true"');
  });
  it("shows an error under the row and links it", () => {
    const out = html(<Switch label="A" checked onChange={noop} error="Windows did not accept the change." errorIcon={<svg />} />);
    expect(out).toContain('role="alert"');
    expect(out).toContain('aria-invalid="true"');
    expect(out).toContain("Windows did not accept the change.");
    expect(out).toMatch(/aria-describedby="[^"]*-error/);
  });
});

describe("Segmented", () => {
  const options = [
    { value: "lively", label: "Lively" },
    { value: "calm", label: "Calm" },
    { value: "still", label: "Still" },
  ];
  it("uses native radios in a labelled group", () => {
    const out = html(<Segmented label="Bhai's energy" options={options} value="calm" onChange={noop} />);
    expect(out).toContain("<fieldset");
    expect(out).toContain("<legend");
    expect(out.match(/type="radio"/g)).toHaveLength(3);
    expect(out.match(/checked/g)).toHaveLength(1);
    const names = [...out.matchAll(/name="([^"]+)"/g)].map((m) => m[1]);
    expect(new Set(names).size).toBe(1);
  });
  it("keeps the group name for assistive tech when the row already shows the label", () => {
    const out = html(<Segmented label="Bhai's energy" hideLabel options={options} value="calm" onChange={noop} />);
    expect(out).toMatch(/<legend[^>]*data-hidden="true"/);
    expect(out).toMatch(/Bhai(?:'|&#x27;)s energy<\/legend>/);
    expect(html(<Segmented label="Bhai's energy" options={options} value="calm" onChange={noop} />)).not.toContain("data-hidden");
  });
});

describe("Steps", () => {
  it("fills done and current pills and prints the caption", () => {
    const out = html(<Steps current={2} total={3} caption="setup" />);
    expect(out.match(/data-on="true"/g)).toHaveLength(2);
    expect(out.match(/<i /g)).toHaveLength(3);
    expect(out).toContain("STEP 2 OF 3");
  });
  it("prints the tour form", () => {
    expect(html(<Steps current={4} total={10} caption="tour" />)).toContain("4 OF 10");
  });
});

describe("Menu", () => {
  const items = [
    { id: "open", label: "Open", shortcut: "Enter", onSelect: noop },
    { id: "send", label: "Send to…", disabled: true, note: "Works once the file has finished.", onSelect: noop },
    { id: "delete", label: "Delete", danger: true, separatorBefore: true, onSelect: noop },
  ];
  it("is a menu of menuitems", () => {
    const out = html(<Menu label="More" items={items} onClose={noop} />);
    expect(out).toContain('role="menu"');
    expect(out).toContain('aria-label="More"');
    expect(out.match(/role="menuitem"/g)).toHaveLength(3);
    expect(out).toContain('role="separator"');
  });
  it("keeps disabled items visible with their note", () => {
    const out = html(<Menu label="More" items={items} onClose={noop} />);
    expect(out).toContain('aria-disabled="true"');
    expect(out).toContain("Works once the file has finished.");
  });
  it("marks danger items", () => {
    expect(html(<Menu label="More" items={items} onClose={noop} />)).toContain('data-danger="true"');
  });
  it("adds a heading and a Back row for a submenu", () => {
    const out = html(<Menu label="Send to" heading="Send report.pdf to" items={items} onClose={noop} onBack={noop} />);
    expect(out).toContain("Send report.pdf to");
    expect(out).toContain(">Back<");
    expect(out.match(/role="menuitem"/g)).toHaveLength(4);
  });
});

describe("Sheet", () => {
  it("renders nothing when closed", () => {
    expect(html(<Sheet open={false} label="Connection" onClose={noop}>x</Sheet>)).toBe("");
  });
  it("is a modal dialog with a scrim when open", () => {
    const out = html(
      <Sheet open label="Connection" onClose={noop}>
        Body
      </Sheet>,
    );
    expect(out).toContain('role="dialog"');
    expect(out).toContain('aria-modal="true"');
    expect(out).toContain('aria-label="Connection"');
    expect(out).toContain('data-ui="scrim"');
    expect(out).toContain("Body");
  });
});

describe("Fingerprint and BigCode", () => {
  it("shows four mono groups", () => {
    const out = html(<Fingerprint value="7F3A91C20B5E44D8" />);
    for (const g of ["7F3A", "91C2", "0B5E", "44D8"]) expect(out).toContain(g);
    expect(out.match(/data-group/g)).toHaveLength(4);
  });
  it("gives the code a label for screen readers", () => {
    const out = html(<BigCode value="4719" label="Pairing code" />);
    expect(out).toContain('aria-label="Pairing code"');
    expect(out).toContain("4 7 1 9");
    expect(out).toContain(">4719<");
  });
});

describe("TargetList", () => {
  const targets = [
    { id: "p", title: "Pixel 8", sub: "Ready", icon: <svg /> },
    { id: "i", title: "iPhone", sub: "Waits until it opens sharebhai", icon: <svg />, tone: "away" as const },
    { id: "s", title: "Keep on shelf", sub: "Choose later", icon: <svg /> },
  ];
  it("chooses with a roving tabindex on a listbox", () => {
    const out = html(<TargetList label="Send to" mode="choose" layout="row" targets={targets} hot="p" onChoose={noop} onCancel={noop} />);
    expect(out).toContain('role="listbox"');
    expect(out.match(/role="option"/g)).toHaveLength(3);
    expect(out.match(/tabindex="0"/g)).toHaveLength(1);
    expect(out.match(/aria-selected="true"/g)).toHaveLength(1);
    expect(out).toContain("Waits until it opens sharebhai");
    expect(out).toContain('data-layout="row"');
  });
  it("is a plain list that follows the pointer when passive", () => {
    const out = html(<TargetList label="Drop to send" mode="passive" layout="column" targets={targets} hot="i" />);
    expect(out).not.toContain('role="option"');
    expect(out).not.toContain("<button");
    expect(out).toContain('data-hot="true"');
    expect(out).toContain('data-layout="column"');
    expect(out).toContain('data-tone="away"');
  });
});

describe("Menu choosing", () => {
  it("closes after a choice unless the item keeps it open, and never for Back", async () => {
    const { closesAfterChoose } = await import("./Menu/Menu");
    expect(closesAfterChoose({ id: "pin" })).toBe(true);
    expect(closesAfterChoose({ id: "send", keepOpen: true })).toBe(false);
    expect(closesAfterChoose({ id: "back" })).toBe(false);
  });
  it("shows a trailing icon and points a row at a shared note", () => {
    const out = html(
      <Menu
        label="More"
        onClose={noop}
        items={[
          { id: "a", label: "Open", disabled: true, noteOf: "b", onSelect: noop },
          { id: "b", label: "Send to…", trailing: <i data-t="x" />, note: "Works once it finishes.", disabled: true, onSelect: noop },
        ]}
      />,
    );
    expect(out).toContain('data-t="x"');
    const ids = [...out.matchAll(/aria-describedby="([^"]+)"/g)].map((m) => m[1]);
    expect(ids).toHaveLength(2);
    expect(ids[0]).toBe(ids[1]);
    expect(out).toContain(`id="${ids[0]}"`);
  });
});

const sheets: Record<string, string> = {
  "./Field/Field.module.css": fieldCss,
  "./IconButton/IconButton.module.css": iconButtonCss,
  "./Menu/Menu.module.css": menuCss,
  "./Progress/Progress.module.css": progressCss,
  "./Segmented/Segmented.module.css": segmentedCss,
  "./Switch/Switch.module.css": switchCss,
  "./Tabs/Tabs.module.css": tabsCss,
};
const css = (file: string) => sheets[file];

describe("touch button label", () => {
  it("has its own 15 px token and the touch button uses it", () => {
    expect(tokensCss).toContain("--sb-type-button-touch: 500 15px/18px var(--sb-font);");
    expect(buttonCss).toMatch(/\[data-size="touch"\]\s*\{[^}]*font:\s*var\(--sb-type-button-touch\)/);
  });
});

describe("controls match the canvas system board", () => {
  it("keeps Tabs from stretching in a grid or column parent", () => {
    expect(css("./Tabs/Tabs.module.css")).toMatch(/\.tabs\s*\{[^}]*justify-self:\s*start/);
  });
  it("sizes tab and segmented faces to 26 px so each control is 32 px", () => {
    const face = /height:\s*calc\(var\(--sb-h-compact\) - var\(--sb-space-0-5\)\)/;
    expect(css("./Tabs/Tabs.module.css")).toMatch(face);
    expect(css("./Segmented/Segmented.module.css")).toMatch(face);
  });
  it("makes every default Field 40 px and drops the pill padding override", () => {
    const field = css("./Field/Field.module.css");
    expect(field).toMatch(/\.box\s*\{[^}]*height:\s*var\(--sb-h-large\)/);
    expect(field).not.toMatch(/data-pill\][^}]*padding/);
  });
  it("rounds the Progress track and draws a 3 px hairline", () => {
    const progress = css("./Progress/Progress.module.css");
    expect(progress).toMatch(/\.track\s*\{[^}]*border-radius:\s*var\(--sb-r-pill\)/);
    expect(progress).toMatch(/color-mix\(in srgb, var\(--sb-text\) 10%/);
    expect(progress).toMatch(/data-size="hair"\][^}]*height:\s*3px/);
    expect(progress).toMatch(/\.fill\s*\{[^}]*border-radius:\s*inherit/);
  });
  it("draws a real shortcut as a key chip and a hint as plain faint text", () => {
    const items = [
      { id: "open", label: "Open", shortcut: "Enter", onSelect: noop },
      { id: "wait", label: "iPhone", hint: "waits", onSelect: noop },
    ];
    const out = html(<Menu label="More" items={items} onClose={noop} />);
    expect(out).toMatch(/<kbd[^>]*>Enter<\/kbd>/);
    expect(out).not.toMatch(/<kbd[^>]*>waits<\/kbd>/);
    expect(out).toMatch(/<span[^>]*>waits<\/span>/);
  });
  it("pads the menu note and the faint switch help like the board", () => {
    expect(css("./Menu/Menu.module.css")).toMatch(/\.note\s*\{[^}]*padding:\s*var\(--sb-space-2\) var\(--sb-space-3\)/);
    expect(css("./Switch/Switch.module.css")).toMatch(/\.help\s*\{[^}]*color:\s*var\(--sb-faint\)/);
  });
  it("keeps a 6% background on a disabled glass icon button", () => {
    expect(css("./IconButton/IconButton.module.css")).toMatch(/\[data-kind="glass"\]:disabled[^}]*color-mix\(in srgb, var\(--sb-text\) 6%/);
  });
});
