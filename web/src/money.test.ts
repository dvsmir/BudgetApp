import { describe, expect, it, test } from "vitest";
import {
  compareAmounts,
  formatMoney,
  formatShown,
  isNegative,
  isPositive,
  isZero,
  negated,
  parseAmount,
  remaining,
} from "./money";

test("reads amounts with a comma, a point and spaces", () => {
  expect(parseAmount("12,50")).toBe("12.50");
  expect(parseAmount("12.5")).toBe("12.50");
  expect(parseAmount(" 1 234,56 ")).toBe("1234.56");
  expect(parseAmount("1 234")).toBe("1234.00");
  expect(parseAmount("007")).toBe("7.00");
  expect(parseAmount("999999999999.99")).toBe("999999999999.99");
});

test("does not guess unclear amounts", () => {
  for (const text of ["1.234", "1,234.56", "1.234,56", "10.005", "", ".", "5.", "abc", "1e3"]) {
    expect(parseAmount(text), text).toBeNull();
  }
  expect(parseAmount("1234567890123")).toBeNull();
});

test("accepts a minus only where it makes sense", () => {
  expect(parseAmount("-5")).toBeNull();
  expect(parseAmount("-5", true)).toBe("-5.00");
  expect(parseAmount("−5", true)).toBe("-5.00");
});

test("calculates the remaining amount exactly", () => {
  expect(remaining("87.40", ["60.00", "20.00"])).toBe("7.40");
  expect(remaining("87.40", ["60.00", "20.00", "7.40"])).toBe("0.00");
  expect(remaining("0.30", ["0.10", "0.20"])).toBe("0.00");
  expect(remaining("10.00", ["10.05"])).toBe("-0.05");
  expect(remaining("999999999999.99", ["0.01"])).toBe("999999999999.98");
});

test("compares amounts", () => {
  expect(isZero("0.00")).toBe(true);
  expect(isPositive("0.01")).toBe(true);
  expect(isPositive("0.00")).toBe(false);
  expect(isPositive(null)).toBe(false);
  expect(isNegative("-0.01")).toBe(true);
});

test("formats money for the language of the browser, with every digit", () => {
  expect(formatMoney("-1234.50", "EUR", "en")).toBe("-€1,234.50");
  expect(formatMoney("1234.50", "EUR", "de")).toBe("1.234,50 €");
  expect(formatMoney("25000000.55", "RUB", "en")).toBe("₽25,000,000.55");
  expect(formatMoney("999999999999.99", "USD", "en")).toBe("$999,999,999,999.99");
});

describe("amounts on the dashboard", () => {
  it("shows rubles whole, rounded from the exact amount", () => {
    expect(formatShown("100.50", "RUB", "en")).toBe("₽101");
    expect(formatShown("201.00", "RUB", "en")).toBe("₽201");
    expect(formatShown("-100.50", "RUB", "en")).toBe("-₽101");
    expect(formatShown("100.5", "EUR", "en")).toBe("€100.50");
    expect(formatShown("123456789012.34", "USD", "en")).toBe("$123,456,789,012.34");
  });

  it("changes the sign and sorts exactly", () => {
    expect(negated("750.00")).toBe("-750.00");
    expect(negated("-30.00")).toBe("30.00");
    expect(negated("0.00")).toBe("0.00");
    const sorted = ["0.10", "-5.00", "999999999999.99", "0.09"].sort(compareAmounts);
    expect(sorted).toEqual(["-5.00", "0.09", "0.10", "999999999999.99"]);
  });
});
