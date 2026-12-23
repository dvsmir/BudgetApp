/** Today on this device, as `2026-12-13`. */
export function today(now = new Date()): string {
  return isoDate(now.getFullYear(), now.getMonth(), now.getDate());
}

/** The current month on this device, as `2026-12`. */
export function currentMonth(now = new Date()): string {
  return today(now).slice(0, 7);
}

/** An offset of -1 means the month before. */
export function shiftMonth(month: string, offset: number): string {
  const [year, number] = month.split("-").map(Number) as [number, number];
  return isoDate(year, number - 1 + offset, 1).slice(0, 7);
}

/** First and last day of a month. */
export function daysOf(month: string): { from: string; to: string } {
  const [year, number] = month.split("-").map(Number) as [number, number];
  return { from: isoDate(year, number - 1, 1), to: isoDate(year, number, 0) };
}

function isoDate(year: number, monthIndex: number, day: number): string {
  // UTC avoids a shift to the day before or after.
  return new Date(Date.UTC(year, monthIndex, day)).toISOString().slice(0, 10);
}

/** A month with its year, such as "December 2026", or only its name. */
export function formatMonth(month: string, style: "full" | "name" = "full", locale?: string) {
  return new Intl.DateTimeFormat(locale, {
    month: "long",
    year: style === "full" ? "numeric" : undefined,
    timeZone: "UTC",
  }).format(new Date(`${month}-01T00:00:00Z`));
}

/** Short enough for a column, such as "13 Dec 2026". */
export function formatShortDate(date: string, locale?: string): string {
  return new Intl.DateTimeFormat(locale, {
    day: "2-digit",
    month: "short",
    year: "numeric",
    timeZone: "UTC",
  }).format(new Date(`${date}T00:00:00Z`));
}

/** A date below a heading with its year, such as "13 Dec". */
export function formatDay(date: string, locale?: string): string {
  return new Intl.DateTimeFormat(locale, {
    day: "2-digit",
    month: "short",
    timeZone: "UTC",
  }).format(new Date(`${date}T00:00:00Z`));
}

export function formatDate(date: string, locale?: string): string {
  return new Intl.DateTimeFormat(locale, {
    weekday: "short",
    day: "numeric",
    month: "long",
    year: "numeric",
    timeZone: "UTC",
  }).format(new Date(`${date}T00:00:00Z`));
}

/** The short name of a month from 1 to 12, such as "Feb". */
export function shortMonth(number: number, locale?: string): string {
  return new Intl.DateTimeFormat(locale, { month: "short", timeZone: "UTC" }).format(
    new Date(Date.UTC(2000, number - 1, 1)),
  );
}
