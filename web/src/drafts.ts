import type { Currency, LineType } from "./api";
import { choices, type Lists } from "./data";
import { today } from "./dates";

/** A line of a transaction as it is being typed. */
export interface DraftLine {
  key: number;
  amount: string;
  categoryId: number | null;
  tagIds: number[];
  note: string;
}

/** The fields of the form for income, expenses and refunds. */
export interface TransactionDraft {
  type: LineType;
  total: string;
  accountId: number | null;
  date: string;
  payee: string;
  note: string;
  lines: DraftLine[];
}

/** The fields of the form for transfers. */
export interface TransferDraft {
  fromId: number | null;
  toId: number | null;
  sent: string;
  received: string;
  left: string;
  arrived: string;
  categoryId: number | null;
  note: string;
}

/** What a new form has before anything is typed. */
export interface Start {
  accountId: number | null;
  date: string;
}

/**
 * Passed between the two forms when the type changes. Each gets its own fields back, so that
 * changing the type by mistake loses nothing.
 */
export interface Carried {
  start: Start;
  transaction?: TransactionDraft;
  transfer?: TransferDraft;
}

const LAST_ACCOUNT = "lastAccount";

export function rememberAccount(id: number) {
  localStorage.setItem(LAST_ACCOUNT, String(id));
}

/** Today and the account that was used last, or the only one. */
export function usualStart(lists: Lists): Start {
  const accounts = choices(lists.accounts.filter((account) => account.type === "onBudget"));
  const last = Number(localStorage.getItem(LAST_ACCOUNT));
  const usual = accounts.length === 1 ? accounts[0] : accounts.find(({ id }) => id === last);
  return { accountId: usual?.id ?? null, date: today() };
}

export function emptyLine(key: number): DraftLine {
  return { key, amount: "", categoryId: null, tagIds: [], note: "" };
}

export function emptyTransaction(type: LineType, start: Start): TransactionDraft {
  return { type, total: "", ...start, payee: "", note: "", lines: [emptyLine(0)] };
}

export function emptyTransfer(date: string): TransferDraft {
  return {
    fromId: null,
    toId: null,
    sent: "",
    received: "",
    left: date,
    arrived: date,
    categoryId: null,
    note: "",
  };
}

/** What a new transfer to an account starts with. The money leaves the only account it can. */
export function transferTo(
  lists: Lists,
  accountId: number,
  currency: Currency,
  amount: string,
): Carried {
  const own = choices(lists.accounts).filter(
    (account) => account.type === "onBudget" && account.currency === currency,
  );
  const start = usualStart(lists);
  const fromId = own.length === 1 ? own[0]!.id : null;
  return { start, transfer: { ...emptyTransfer(start.date), fromId, toId: accountId, sent: amount } };
}

/** Income and expenses have different categories, so a change between them empties the choice. */
export function withType(draft: TransactionDraft, type: LineType): TransactionDraft {
  const lines =
    (draft.type === "income") === (type === "income")
      ? draft.lines
      : draft.lines.map((line) => ({ ...line, categoryId: null, tagIds: [] }));
  return { ...draft, type, lines };
}

/** Money of an expense leaves the account, and any other money arrives in it. */
export function toTransfer(
  { type, accountId, date, total, note }: TransactionDraft,
  before?: TransferDraft,
): TransferDraft {
  const draft = before ?? emptyTransfer(date);
  const other = (id: number | null) => (id === accountId ? null : id);
  return {
    ...draft,
    ...(type === "expense"
      ? { fromId: accountId, toId: other(draft.toId) }
      : { fromId: other(draft.fromId), toId: accountId }),
    sent: total,
    left: date,
    arrived: draft.arrived === draft.left ? date : draft.arrived,
    note,
  };
}

export function toTransaction(
  { fromId, toId, left, sent, note }: TransferDraft,
  type: LineType,
  carried: Carried,
  lists: Lists,
): TransactionDraft {
  const draft = carried.transaction ?? emptyTransaction(type, carried.start);
  // Only accounts of the budget have income and expenses.
  const accountId = (type === "expense" ? [fromId, toId] : [toId, fromId]).find((id) =>
    lists.accounts.some((account) => account.id === id && account.type === "onBudget"),
  );
  return {
    ...withType(draft, type),
    total: sent,
    accountId: accountId ?? draft.accountId,
    date: left,
    note,
  };
}

/** Whether a user typed or chose anything. Blank lines and the type of a new entry do not count. */
export function isTyped(now: TransactionDraft, first: TransactionDraft, isNew: boolean): boolean {
  const content = ({ type, lines, ...rest }: TransactionDraft) =>
    JSON.stringify([
      rest,
      isNew || type,
      lines
        .map(({ amount, categoryId, tagIds, note }) => [amount, categoryId, tagIds, note])
        .filter((line) => line.some((value) => value && String(value) !== "")),
    ]);
  return content(now) !== content(first);
}
