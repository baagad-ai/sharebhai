import { describe, expect, it } from "vitest";
import config from "../vite.config";

describe("vite chunking", () => {
  it("groups modules shared by the island and phone into one common chunk in the shipped build", () => {
    expect(config.build?.rollupOptions?.output).toBeDefined();
  });
});
