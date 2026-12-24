import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

const css = readFileSync("src/styles.css", "utf8");
const color = (name: string) => {
  const found = new RegExp(`--${name}: (#[0-9a-f]{6});`).exec(css);
  if (!found) throw new Error(`no color ${name}`);
  return found[1]!;
};

/** Contrast of two colors as defined by WCAG, from 1 to 21. */
function contrast(one: string, other: string): number {
  const light = (hex: string) => {
    const [red, green, blue] = [1, 3, 5].map((at) => {
      const part = parseInt(hex.slice(at, at + 2), 16) / 255;
      return part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4;
    }) as [number, number, number];
    return 0.2126 * red + 0.7152 * green + 0.0722 * blue;
  };
  const [high, low] = [light(one), light(other)].sort((a, b) => b - a) as [number, number];
  return (high + 0.05) / (low + 0.05);
}

test("every text can be read on every background", () => {
  for (const [text, backgrounds] of [
    ["ink", ["bg", "surface", "band", "wash"]],
    ["ink-2", ["bg", "surface", "band", "wash"]],
    ["ink-3", ["bg", "surface"]],
    ["focus", ["bg", "surface", "band", "wash"]],
    ["bad", ["bg", "surface", "band", "wash"]],
    // The main button of a page.
    ["bg", ["focus"]],
  ] as const) {
    for (const background of backgrounds) {
      const found = contrast(color(text), color(background));
      expect(found, `${text} on ${background}`).toBeGreaterThanOrEqual(4.5);
    }
  }
  // The edge of a field has to be found, but not read.
  expect(contrast(color("field"), color("bg"))).toBeGreaterThanOrEqual(3);
});

test("bars can be seen on a panel", () => {
  for (const bar of ["income", "costs", "repayments", "green", "amber"]) {
    expect(contrast(color(bar), color("surface")), bar).toBeGreaterThanOrEqual(3);
  }
});

test("colors are written only once, as variables", () => {
  const rules = css.slice(css.indexOf("*::before"));
  expect(rules.match(/#[0-9a-f]{3,8}\b|rgb|hsl/gi)).toBeNull();
});
