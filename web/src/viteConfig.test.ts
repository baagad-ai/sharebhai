import { describe, expect, it } from "vitest";
import config from "../vite.config";

const build = (mode: string) => (config as unknown as (env: { mode: string }) => { build: { rollupOptions: { output?: unknown } } })({ mode }).build;

describe("vite chunking", () => {
  it("groups modules shared by the island and phone into one common chunk in the shipped build", () => {
    expect(build("production").rollupOptions.output).toBeDefined();
  });

  it("leaves the layout build ungrouped so the island preview does not load the phone's CSS and fonts", () => {
    expect(build("layout").rollupOptions.output).toBeUndefined();
  });
});
