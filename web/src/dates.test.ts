import { expect, test } from "vitest";
import { currentMonth, daysOf, formatDate, formatMonth, shiftMonth, today } from "./dates";

test("today is the date on this device, also near midnight", () => {
  expect(today(new Date(2026, 11, 13, 0, 1))).toBe("2026-12-13");
  expect(today(new Date(2026, 11, 13, 23, 59))).toBe("2026-12-13");
});

test("months have the right first and last day", () => {
  expect(daysOf("2028-02")).toEqual({ from: "2028-02-01", to: "2028-02-29" });
  expect(daysOf("2025-12")).toEqual({ from: "2025-12-01", to: "2025-12-31" });
});

test("months follow each other over the end of a year", () => {
  expect(currentMonth(new Date(2026, 11, 31, 23, 59))).toBe("2026-12");
  expect(shiftMonth("2026-12", 1)).toBe("2027-01");
  expect(shiftMonth("2026-01", -1)).toBe("2025-12");
  expect(formatMonth("2026-12", "full", "en-GB")).toBe("December 2026");
  expect(formatMonth("2026-12", "name", "en-GB")).toBe("December");
});

test("dates are shown without a shift", () => {
  expect(formatDate("2026-12-13", "en-GB")).toMatch(/^Sun,? 13 December 2026$/);
});
