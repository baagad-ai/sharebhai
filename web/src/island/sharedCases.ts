import { expect, it } from "vitest";

export interface SharedCase {
  name: string;
  fn: string;
  args: unknown[];
  expected: unknown;
  match?: "subset";
}

export interface SharedCases {
  cases: SharedCase[];
}

type Fns = Record<string, (...args: any[]) => unknown>;

export function runSharedCases(file: unknown, fns: Fns): void {
  const { cases } = file as SharedCases;
  for (const c of cases) {
    it(`${c.fn}: ${c.name}`, () => {
      const fn = fns[c.fn];
      expect(fn, `no adapter for ${c.fn}`).toBeTypeOf("function");
      const actual = JSON.parse(JSON.stringify(fn(...c.args) ?? null));
      if (c.match === "subset") expect(actual).toMatchObject(c.expected as object);
      else expect(actual).toEqual(c.expected);
    });
  }
}
