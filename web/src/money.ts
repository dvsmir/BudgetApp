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

/** What the lines do not cover yet. */
export function remaining(total: string, lines: string[]): string {
  const rest = lines.reduce((left, line) => left - toCents(line), toCents(total));
  return fromCents(rest);
}

/** The sum of amounts in one currency. */
export function sumOf(amounts: string[]): string {
  return fromCents(amounts.reduce((sum, amount) => sum + toCents(amount), 0n));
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

/** EUR and USD with cents, RUB in whole rubles. Only what is shown is rounded. */
export function formatShown(amount: string, currency: Currency, locale?: string): string {
  return new Intl.NumberFormat(locale, {
    style: "currency",
    currency,
    currencyDisplay: "narrowSymbol",
    maximumFractionDigits: currency === "RUB" ? 0 : 2,
    minimumFractionDigits: currency === "RUB" ? 0 : 2,
    roundingMode: "halfExpand",
  }).format(amount as `${number}`);
}

/** Without decimals, for an estimate that is rounded anyway. */
export function formatRounded(amount: string, currency: Currency, locale?: string): string {
  return new Intl.NumberFormat(locale, {
    style: "currency",
    currency,
    currencyDisplay: "narrowSymbol",
    maximumFractionDigits: 0,
  }).format(amount as `${number}`);
}

/** With a plus when it is above zero, for something that changed. */
export function formatSigned(amount: string, currency: Currency, locale?: string): string {
  return (isPositive(amount) ? "+" : "") + formatShown(amount, currency, locale);
}

/** The amount with the other sign. Only the text changes. */
export function negated(amount: string): string {
  if (isZero(amount)) {
    return amount.replace("-", "");
  }
  return amount.startsWith("-") ? amount.slice(1) : `-${amount}`;
}

/** For sorting: below zero when `a` is smaller. */
export function compareAmounts(a: string, b: string): number {
  const difference = toCents(a) - toCents(b);
  return difference < 0n ? -1 : difference > 0n ? 1 : 0;
}
