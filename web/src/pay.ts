import type { Currency, PayDetails, Payer, PayGroup, PayIncome, PayInput, PayslipRead } from "./api";
import { isPositive, isZero, negated, parseAmount, remaining, sumOf } from "./money";

export const EARNED: { value: PayGroup; label: string }[] = [
  { value: "pay", label: "Pay" },
  { value: "allowance", label: "Allowance" },
];
export const DEDUCTED: { value: PayGroup; label: string }[] = [
  { value: "tax", label: "Taxes" },
  { value: "pension", label: "Pension" },
  { value: "commission", label: "Commission" },
  { value: "other", label: "Other deduction" },
];
export const isEarned = (group: PayGroup | null) => EARNED.some(({ value }) => value === group);

/** A line of pay details as it is being typed. */
export interface PayDraftLine {
  key: number;
  description: string;
  amount: string;
  /** None while the user still has to choose. */
  group: PayGroup | null;
  /** For a line of a payslip, whether it is a deduction there. It keeps its side. */
  deduction?: boolean;
}

export interface PayDraft {
  payer: string;
  period: string;
  date: string;
  currency: Currency;
  lines: PayDraftLine[];
  /** Transactions that the user chose. None until then, so that a single one that fits is. */
  chosen: number[] | null;
}

const withKeys = (lines: Omit<PayDraftLine, "key">[]): PayDraftLine[] =>
  lines.map((line, key) => ({ ...line, key }));

/** A new entry by hand. It starts with the lines that a known payer had the last time. */
export function emptyPay(
  start: { payer: string; date: string; currency: Currency; transaction?: number },
  payers: Payer[],
): PayDraft {
  const { transaction, ...rest } = start;
  return {
    ...rest,
    period: "",
    lines: usualLines(start.payer, payers) ?? firstLines(),
    chosen: transaction === undefined ? null : [transaction],
  };
}

const firstLines = () =>
  withKeys([
    { description: "Client payment", group: "pay", amount: "" },
    { description: "Service commission", group: "commission", amount: "" },
    { description: "Conversion commission", group: "commission", amount: "" },
  ]);

/** The lines of the latest pay details of a payer without their amounts. */
export function usualLines(name: string, payers: Payer[]): PayDraftLine[] | null {
  const key = (text: string) => text.trim().replace(/\s+/g, " ").toLowerCase();
  const known = payers.find(({ payer }) => key(payer) === key(name));
  return known ? withKeys(known.lines.map((line) => ({ ...line, amount: "" }))) : null;
}

export function draftOfSaved(saved: PayDetails): PayDraft {
  return {
    payer: saved.payer,
    period: saved.period ?? "",
    date: saved.date,
    currency: saved.currency,
    lines: withKeys(saved.lines),
    chosen: saved.transactions.length > 0 ? saved.transactions.map(({ id }) => id) : null,
  };
}

export function draftOfPayslip(read: PayslipRead): PayDraft {
  return {
    payer: read.payer,
    period: read.period,
    date: read.date,
    currency: read.currency,
    lines: withKeys(read.lines.map((line) => ({ ...line, group: line.group ?? null }))),
    chosen: null,
  };
}

/** Groups that the user chose for the same descriptions of another payslip a moment ago. */
export type Learned = Record<string, PayGroup>;
export const learnedKey = ({ description, deduction }: PayDraftLine) =>
  `${deduction ? "-" : "+"}${description.replace(/ \(retroactive\)$/, "").toLowerCase()}`;

export interface PayCheck {
  /** The lines with an amount, as they are saved. */
  lines: PayInput["lines"];
  /** What is missing to equal the income, and the empty line that gets it. */
  offered: { amount: string; key: number | null } | null;
  gross: string;
  deducted: string;
  net: string;
  /** Why the lines cannot be saved yet. */
  problem: string | null;
}

/**
 * Adds up the lines. When the income is chosen, the first empty line that can make the net amount
 * equal to it gets the missing amount: the pay when only deductions are entered, and otherwise a
 * deduction. The service checks everything again.
 */
export function checkPay(lines: PayDraftLine[], income: PayIncome[]): PayCheck {
  const typed = lines.filter((line) => line.amount.trim() !== "");
  const read = typed.map((line) => ({ ...line, amount: parseAmount(line.amount, true) }));
  const known = read.filter((line): line is typeof line & { amount: string } => line.amount !== null);
  const earns = (line: PayDraftLine) => (line.group ? isEarned(line.group) : !line.deduction);
  const sum = (lines: PayDraftLine[], earned: boolean) =>
    sumOf(lines.filter((line) => earns(line) === earned).map((line) => line.amount));

  const arrived = sumOf(income.map(({ amount }) => amount));
  const blank = (fits: (group: PayGroup) => boolean) =>
    lines.find((line) => line.amount.trim() === "" && line.group !== null && fits(line.group));
  let offered: PayCheck["offered"] = null;
  if (income.length > 0 && known.length > 0 && read.length === known.length) {
    if (!known.some(earns)) {
      const amount = sumOf([arrived, sum(known, false)]);
      offered = { amount, key: blank((group) => group === "pay")?.key ?? null };
    } else {
      const deduction = blank((group) => !isEarned(group));
      const amount = remaining(sum(known, true), [sum(known, false), arrived]);
      offered = deduction ? { amount, key: deduction.key } : null;
    }
    if (!isPositive(offered?.amount ?? null)) offered = null;
  }

  // As they are saved, with the offered amount in its place.
  const found: PayDraftLine[] = known.slice();
  if (offered) {
    const { amount, key } = offered;
    const place = lines.findIndex((line) => line.key === key);
    const line = lines[place] ?? { key: -1, description: "Pay", group: "pay" as const };
    const before = lines.slice(0, Math.max(place, 0)).filter((l) => l.amount.trim() !== "");
    found.splice(before.length, 0, { ...line, amount });
  }
  const gross = sum(found, true);
  const deducted = sum(found, false);
  const net = remaining(gross, [deducted]);
  const ready = found
    .filter((line) => line.group !== null)
    .map(({ description, group, amount }) => ({ description, group: group!, amount }));
  const problem =
    read.length > known.length
      ? "An amount cannot be read."
      : found.some((line) => line.group === null)
        ? "Choose a group for each line."
        : found.some((line) => line.description.trim() === "")
          ? "Enter a description for each line."
          : found.some((line) => isZero(line.amount))
            ? "An amount must not be zero."
            : ready.length === 0
              ? "Enter the amounts."
              : !isPositive(net)
                ? "The deductions must be less than the gross amount."
                : null;
  return { lines: ready, offered, gross, deducted, net, problem };
}

/** What arrived minus the net amount. */
export const differenceOf = (net: string, income: PayIncome[]) =>
  sumOf([...income.map(({ amount }) => amount), negated(net)]);

/** Saved pay details are listed in the year in which the money arrived. */
export const yearOf = (saved: PayDetails) =>
  Number((saved.transactions[0]?.date ?? saved.date).slice(0, 4));

/** The Deductions page of a year. */
export const deductionsAddress = (year: number) => `/deductions?year=${year}`;
