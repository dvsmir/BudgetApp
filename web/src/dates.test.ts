import { expect, test } from "vitest";
import { formatDate, month, today } from "./dates";

test("today is the date on this device, also near midnight", () => {
  expect(today(new Date(2026, 11, 13, 0, 1))).toBe("2026-12-13");
  expect(today(new Date(2026, 11, 13, 23, 59))).toBe("2026-12-13");
});

test("months have the right first and last day", () => {
  expect(month(0, new Date(2028, 1, 10))).toEqual({ from: "2028-02-01", to: "2028-02-29" });
  expect(month(-1, new Date(2026, 0, 31))).toEqual({ from: "2025-12-01", to: "2025-12-31" });
});

test("dates are shown without a shift", () => {
  expect(formatDate("2026-12-13", "en-GB")).toMatch(/^Sun,? 13 December 2026$/);
});
