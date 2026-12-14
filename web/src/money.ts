import type { Currency } from "./api";

export const CURRENCIES: Currency[] = ["EUR", "USD", "RUB"];

/**
 * Reads an amount that a person typed. A comma or a point separates decimals, and spaces are
 * ignored. Returns the form that the API expects, or null when the text is not clear.
 */
export function parseAmount(text: string, allowNegative = false): string | null {
  const clean = text.replace(/\s/g, "").replace("−", "-").replace(",", ".");
  const match = /^(-?)(\d{1,12})(?:\.(\d{1,2}))?$/.exec(clean);
  if (!match || (match[1] && !allowNegative)) {
    return null;
  }
  const [, sign, whole, cents = ""] = match;
  return `${sign}${BigInt(whole!)}.${cents.padEnd(2, "0")}`;
}

/** The only calculation in the browser: what the lines do not cover yet. */
export function remaining(total: string, lines: string[]): string {
  const rest = lines.reduce((left, line) => left - toCents(line), toCents(total));
  return fromCents(rest);
}

export function isZero(amount: string): boolean {
  return toCents(amount) === 0n;
}

export function isPositive(amount: string | null): amount is string {
  return amount !== null && toCents(amount) > 0n;
}

export function isNegative(amount: string): boolean {
  return toCents(amount) < 0n;
}

/** Amounts are counted in whole hundredths, because fractions are not exact in JavaScript. */
function toCents(amount: string): bigint {
  return BigInt(amount.replace(".", ""));
}

function fromCents(cents: bigint): string {
  const digits = (cents < 0n ? -cents : cents).toString().padStart(3, "0");
  return `${cents < 0n ? "-" : ""}${digits.slice(0, -2)}.${digits.slice(-2)}`;
}

export function formatMoney(amount: string, currency: Currency, locale?: string): string {
  return new Intl.NumberFormat(locale, {
    style: "currency",
    currency,
    currencyDisplay: "narrowSymbol",
    // Text keeps every digit. The type definition has a narrower form of text.
  }).format(amount as `${number}`);
}
