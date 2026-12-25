import createClient from "openapi-fetch";
import type { components, paths } from "./api.gen";

type Schemas = components["schemas"];
export type Budget = Schemas["Budget"];
export type Dashboard = Schemas["Dashboard"];
export type CurrencyYear = Schemas["CurrencyYear"];
export type MonthRow = Schemas["MonthRow"];
export type Source = Schemas["Source"];
export type Repaid = Schemas["Repaid"];
export type RepaymentYear = Schemas["RepaymentYear"];
export type Series = Schemas["Series"];
export type Wealth = Schemas["Wealth"];
export type WealthPeriod = Schemas["WealthPeriod"];
export type AccountPeriod = Schemas["AccountPeriod"];
export type Move = Schemas["Move"];
export type Reason = Schemas["Reason"];
export type ValueUpdateItem = Schemas["ValueUpdateItem"];
export type ValueUpdate = Schemas["ValueUpdate"];
export type CurrencyBudget = Schemas["CurrencyBudget"];
export type Amounts = Schemas["Amounts"];
export type MoveInput = Schemas["MoveInput"];
export type PlanRow = Schemas["PlanRow"];
export type Plans = Schemas["Plans"];
export type Account = Schemas["Account"];
export type AccountType = Schemas["AccountType"];
export type Category = Schemas["Category"];
export type CategoryChange = Schemas["CategoryChange"];
export type CategoryGroup = Schemas["CategoryGroup"];
export type CategoryType = Schemas["CategoryType"];
export type Currency = Schemas["Currency"];
export type Entry = Schemas["Entry"];
export type Import = Schemas["Import"];
export type DeductionsYear = Schemas["DeductionsYear"];
export type Trends = Schemas["Trends"];
export type AmountsByYear = Schemas["AmountsByYear"];
export type CurrencyByYear = Schemas["CurrencyByYear"];
export type TrendsTotals = Schemas["TrendsTotals"];
export type WealthHistory = Schemas["WealthHistory"];
export type PayHistory = Schemas["PayHistory"];
export type SourceDeductions = Schemas["SourceDeductions"];
export type PayDetails = Schemas["PayDetails"];
export type PayGroup = Schemas["PayGroup"];
export type PayIncome = Schemas["PayIncome"];
export type PayInput = Schemas["PayInput"];
export type Payer = Schemas["Payer"];
export type PayslipRead = Schemas["PayslipRead"];
export type Candidate = Schemas["Candidate"];
export type ConfigurationLoad = Schemas["ConfigurationLoad"];
export type ImportCheck = Schemas["ImportCheck"];
export type ImportFile = Schemas["ImportFile"];
export type ImportResult = Schemas["ImportResult"];
export type RowChange = Schemas["RowChange"];
export type FilterType = Schemas["FilterType"];
export type Line = Schemas["Line"];
export type LineType = Schemas["LineType"];
export type Tag = Schemas["Tag"];
export type Total = Schemas["Total"];
export type TransactionInput = Schemas["TransactionInput"];
export type Transfer = Schemas["Transfer"];
export type TransferInput = Schemas["TransferInput"];
export type User = Schemas["User"];

export const client = createClient<paths>({
  baseUrl: window.location.origin,
  // The service expects this type for every change, also without a body.
  headers: { "Content-Type": "application/json" },
  fetch: (request) => globalThis.fetch(request),
});

export class ApiError extends Error {
  constructor(
    readonly code: string,
    message: string,
    readonly field?: string | null,
  ) {
    super(message);
  }
}

export type Result<T> = { data?: T; error?: Schemas["ErrorBody"]; response: Response };

/** Returns the data of a request, or throws an `ApiError` that can be shown to the user. */
export async function call<T>(request: Promise<Result<T>>): Promise<T> {
  let result: Result<T>;
  try {
    result = await request;
  } catch {
    throw new ApiError("offline", "The server cannot be reached. Check that you are at home.");
  }
  if (result.response.ok) {
    return result.data as T;
  }
  const { code, message, field } = result.error ?? {};
  throw new ApiError(code ?? "unknown", message ?? "Something went wrong.", field);
}
