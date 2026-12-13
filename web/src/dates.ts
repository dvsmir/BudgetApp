/** Today on this device, as `2026-12-13`. */
export function today(now = new Date()): string {
  return isoDate(now.getFullYear(), now.getMonth(), now.getDate());
}

/** First and last day of a month. An offset of -1 means last month. */
export function month(offset: number, now = new Date()): { from: string; to: string } {
  const [year, index] = [now.getFullYear(), now.getMonth() + offset];
  return { from: isoDate(year, index, 1), to: isoDate(year, index + 1, 0) };
}

function isoDate(year: number, monthIndex: number, day: number): string {
  // UTC avoids a shift to the day before or after.
  return new Date(Date.UTC(year, monthIndex, day)).toISOString().slice(0, 10);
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
