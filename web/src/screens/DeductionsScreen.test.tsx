import { cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { SourceDeductions, DeductionsYear, PayDetails, PayGroup, PayIncome, PayslipRead, Trends } from "../api";
import { category, currencyYear, FakeServer, open, openForm, source, wealthYear } from "../testing";

let server: FakeServer;
const user = userEvent.setup();

beforeEach(() => {
  localStorage.clear();
  server = new FakeServer();
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const line = (description: string, group: PayGroup, amount: string) => ({
  description,
  group,
  amount,
});
const arrival = (id: number, date: string, amount: string, payee = "Example Works"): PayIncome => ({
  id,
  accountId: 1,
  currency: "EUR",
  date,
  payee,
  amount,
});

/** The salary of March: gross 5500.00 and net 3880.00. */
const salary: PayDetails = {
  id: 7,
  payer: "Example Works",
  period: "March 2026",
  date: "2026-03-24",
  currency: "EUR",
  lines: [
    line("Salary", "pay", "5400.00"),
    line("Travel allowance", "allowance", "100.00"),
    line("Wage tax", "tax", "1400.00"),
    line("Pension fund", "pension", "200.00"),
    line("Canteen lunch", "other", "20.00"),
  ],
  gross: "5500.00",
  deducted: "1620.00",
  net: "3880.00",
  state: "matching",
  difference: null,
  transactions: [arrival(50, "2026-03-25", "3880.00")],
  fromPayslip: true,
  createdBy: "Anna",
  version: 2,
};

const nothing = {
  pay: "0.00",
  allowance: "0.00",
  gross: "0.00",
  tax: "0.00",
  pension: "0.00",
  commission: "0.00",
  other: "0.00",
  net: "0.00",
  withoutDetails: "0.00",
  deducted: "0.00",
  arrived: "0.00",
};
/** The salary, a payout of 95.88 for which a client paid 100.00, and one of 70.00 without breakdown. */
const march = {
  ...nothing,
  pay: "5500.00",
  allowance: "100.00",
  gross: "5600.00",
  tax: "1400.00",
  pension: "200.00",
  commission: "4.12",
  other: "20.00",
  net: "3975.88",
  withoutDetails: "70.00",
  deducted: "1624.12",
  arrived: "4045.88",
};
const january = { ...nothing, withoutDetails: "3800.00", arrived: "3800.00" };
type Rows = SourceDeductions["breakdown"];
const kind = (group: PayGroup, name: string, amount: string): Rows[number] => ({
  group,
  name,
  months: Array.from({ length: 12 }, (_, index) => (index === 2 ? amount : "0.00")),
  total: amount,
});
const kinds: Rows = [
  kind("pay", "Salary", "5400.00"),
  kind("pay", "Client payment", "100.00"),
  kind("allowance", "Travel allowance", "100.00"),
  kind("tax", "Wage tax", "1100.00"),
  kind("tax", "Spec tax rate", "300.00"),
  kind("pension", "Pension fund", "200.00"),
  kind("commission", "Service commission", "3.00"),
  kind("commission", "Conversion commission", "1.12"),
  kind("other", "Canteen lunch", "20.00"),
];

function inYear(
  currency: "EUR" | "RUB",
  march: typeof nothing,
  breakdown: Rows = [],
  categoryId = 3,
): SourceDeductions {
  const months = Array.from({ length: 12 }, (_, index) => ({
    // In January a salary arrived without its payslip.
    ...(index === 2 ? march : index === 0 ? january : nothing),
    hasDetails: index === 2 && breakdown.length > 0,
    month: `2025-${String(index + 1).padStart(2, "0")}`,
  }));
  const total = { ...march, withoutDetails: "3870.00", arrived: "7845.88" };
  const missing = [{ id: 40, date: "2025-01-24", payee: "Example Works", amount: "3800.00" }];
  return { categoryId, currency, months, total, breakdown, missing };
}
const income = (given: Partial<DeductionsYear>) => (year: number) => ({
  year,
  firstYear: 2025,
  lastYear: 2026,
  open: [],
  sources: [],
  ...given,
});

const table = (source: string) =>
  screen.getByRole("region", { name: source }).querySelector("table")!;
/** The name of each row with its amounts of the year, of January and of March. */
const rows = (table: HTMLElement) =>
  [...table.querySelectorAll("tbody tr, tfoot tr")].map((row) => {
    const cells = [...row.children].map((cell) => cell.textContent);
    return [cells[0], cells[1], cells[2], cells[4]].join(" | ");
  });
const save = () => screen.getByRole<HTMLButtonElement>("button", { name: "Save" });
const amountOf = (number: number) =>
  screen.getByLabelText<HTMLInputElement>(`Amount of line ${number}`);
const groupOf = (number: number) =>
  screen.getByLabelText<HTMLSelectElement>(`Group of line ${number}`);
const sums = () => [...document.querySelectorAll(".pay-sums dd")].map((sum) => sum.textContent);

// The page

test("the gross amounts and the deductions are two sections above what arrived", async () => {
  server.deductions = income({ sources: [inYear("EUR", march, kinds)] });
  open("/deductions?year=2025", server);
  await screen.findByRole("heading", { name: "Deductions 2025" });
  // January has no payslip, so only what arrived is known.
  expect(rows(table("Salary, EUR"))).toEqual([
    "Gross | +€5,600.00 |  | +€5,600.00",
    "Salary | +€5,400.00 |  | +€5,400.00",
    "Client payment | +€100.00 |  | +€100.00",
    "Travel allowance | +€100.00 |  | +€100.00",
    "Taxes and deductions | -€1,624.12 |  | -€1,624.12",
    "Wage tax | -€1,100.00 |  | -€1,100.00",
    "Spec tax rate | -€300.00 |  | -€300.00",
    "Pension fund | -€200.00 |  | -€200.00",
    "Service commission | -€3.00 |  | -€3.00",
    "Conversion commission | -€1.12 |  | -€1.12",
    "Canteen lunch | -€20.00 |  | -€20.00",
    "Arrived | €7,845.88€3,870.00 without breakdown | €3,800.00 | €4,045.88€70.00 without breakdown",
  ]);
});

test("payments without a payslip are listed, and lead to entering it", async () => {
  server.deductions = income({ sources: [inYear("EUR", march, kinds)] });
  open("/deductions?year=2025", server);
  await user.click(await screen.findByText("Without breakdown: payslip or commissions missing (1)"));
  const link = screen.getByRole("link", { name: /Example Works.*24 Jan 2025.*3,800/ });
  expect(link.getAttribute("href")).toBe("/deductions/new?transaction=40");
});

test("each source has its own table", async () => {
  server.categories.push(category(4, "income", "Lessons"));
  const only = (name: string) => kinds.filter((row) => row.name === name);
  server.deductions = income({
    sources: [
      inYear("EUR", march, only("Wage tax")),
      inYear("EUR", march, only("Service commission"), 4),
    ],
  });
  open("/deductions?year=2025", server);
  await screen.findByRole("region", { name: "Lessons, EUR" });
  const names = (source: string) => rows(table(source)).map((row) => row.split(" | ")[0]);
  const around = (name: string) => ["Gross", "Taxes and deductions", name, "Arrived"];
  expect(names("Salary, EUR")).toEqual(around("Wage tax"));
  expect(names("Lessons, EUR")).toEqual(around("Service commission"));
});

test("currencies have tables of their own", async () => {
  server.deductions = income({
    sources: [inYear("EUR", march, kinds), inYear("RUB", march, kinds)],
  });
  open("/deductions?year=2025", server);
  await screen.findByRole("heading", { name: "Salary, EUR" });
  expect(rows(table("Salary, EUR"))[0]).toBe("Gross | +€5,600.00 |  | +€5,600.00");
  expect(rows(table("Salary, RUB"))[0]).toBe("Gross | +₽5,600 |  | +₽5,600");
});

test("other years can be chosen", async () => {
  server.deductions = income({});
  const page = open("/deductions?year=2026", server);
  await user.click(await screen.findByRole("link", { name: "Previous year" }));
  await screen.findByRole("heading", { name: "Deductions 2025" });
  expect(page.address()).toBe("/deductions?year=2025");
  expect(screen.queryByRole("link", { name: "Previous year" })).toBeNull();
  expect(screen.getByText(/No payment of 2025 is known to have deductions/)).toBeTruthy();
});

test("what arrived leads to its transactions, where a payslip can be opened", async () => {
  server.deductions = income({ sources: [inYear("EUR", march, kinds)] });
  open("/deductions?year=2025", server);
  await screen.findByRole("region", { name: "Salary, EUR" });
  const links = [...table("Salary, EUR").querySelectorAll("tfoot a")];
  const days = (from: string, to: string) =>
    `/transactions?category=3&currency=EUR&from=2025-${from}&to=2025-${to}`;
  expect(links.map((link) => link.getAttribute("href"))).toEqual([
    days("01-01", "12-31"),
    days("01-01", "01-31"),
    days("03-01", "03-31"),
  ]);
});

test("pay details that do not count are listed with the reason", async () => {
  const waiting = { ...salary, state: "waiting" as const, transactions: [] };
  const other = { ...salary, id: 8, state: "notMatching" as const };
  server.deductions = income({
    open: [
      waiting,
      { ...other, difference: "20.00" },
      { ...other, id: 9, difference: "-20.00" },
      { ...other, id: 10, difference: "0.00" },
    ],
  });
  open("/deductions?year=2026", server);
  const part = within(await screen.findByRole("region", { name: "Not counted yet" }));
  const links = part.getAllByRole("link");
  expect(links[0]!.getAttribute("href")).toBe("/deductions/7");
  expect(links.map((link) => link.querySelector(".why")!.textContent)).toEqual([
    "Waiting for the money",
    "Does not match: €20.00 more arrived",
    "Does not match: €20.00 less arrived",
    "Does not match: the connected income was changed",
  ]);
});

// Entry by hand

test("a commission of one payout needs only its amount", async () => {
  server.entries = [
    {
      id: 60,
      kind: "transaction",
      accountId: 1,
      currency: "EUR",
      date: "2026-03-10",
      amount: "95.00",
      payee: "Studio",
      note: null,
      lines: [{ type: "income", amount: "95.00", categoryId: 3, tagIds: [], note: null }],
      transfer: null,
      createdBy: "Anna",
      version: 1,
    },
  ];
  server.arrived = [arrival(60, "2026-03-10", "95.00", "Studio"), arrival(61, "2026-03-12", "50.00")];
  server.answers["POST /pay-details"] = () => [201, { ...salary, payer: "Studio" }];
  const page = open("/deductions/new?transaction=60", server);
  expect((await screen.findByLabelText<HTMLInputElement>("Paid by")).value).toBe("Studio");
  await waitFor(() => expect(screen.getAllByRole<HTMLInputElement>("checkbox")).toHaveLength(2));
  expect(screen.getAllByRole<HTMLInputElement>("checkbox").map((box) => box.checked)).toEqual([true, false]);
  expect(save().disabled).toBe(true);

  await user.type(amountOf(2), "5");
  expect(amountOf(1).placeholder).toBe("100.00");
  expect(sums()).toEqual(["€100.00", "-€5.00", "€95.00"]);
  await waitFor(() => expect(save().disabled).toBe(false));
  await user.click(save());
  await waitFor(() => expect(page.address()).toBe("/deductions?year=2026"));
  expect(server.received[0]!.body).toEqual({
    payer: "Studio",
    period: "",
    date: "2026-03-10",
    currency: "EUR",
    lines: [line("Client payment", "pay", "100.00"), line("Service commission", "commission", "5.00")],
    transactionIds: [60],
  });
});

test("the rest of what a client paid is offered as the conversion commission", async () => {
  server.arrived = [arrival(60, "2026-03-10", "95.88", "Payment service")];
  server.answers["POST /pay-details"] = () => [201, salary];
  open("/deductions/new", server);
  await user.type(await screen.findByLabelText("Paid by"), "Payment service");
  await user.type(amountOf(1), "100");
  await user.click(await screen.findByRole("checkbox"));
  // Until the service commission is known, it gets everything that is missing.
  expect(amountOf(2).placeholder).toBe("4.12");
  await user.type(amountOf(2), "3");
  expect(amountOf(3).placeholder).toBe("1.12");
  expect(sums()).toEqual(["€100.00", "-€4.12", "€95.88"]);
  await waitFor(() => expect(save().disabled).toBe(false));
  await user.click(save());
  await waitFor(() => expect(server.received).toHaveLength(1));
  expect(server.received[0]!.body.lines).toEqual([
    line("Client payment", "pay", "100.00"),
    line("Service commission", "commission", "3.00"),
    line("Conversion commission", "commission", "1.12"),
  ]);
});

test("a known payer starts with the lines of the last time", async () => {
  server.payers = [
    {
      payer: "Studio",
      currency: "EUR",
      lines: [
        { description: "Lessons", group: "pay" },
        { description: "Service fee", group: "commission" },
      ],
    },
  ];
  open("/deductions/new", server);
  await user.type(await screen.findByLabelText("Paid by"), "studio");
  const second = screen.getByLabelText<HTMLInputElement>("Description of line 2");
  expect(second.value).toBe("Service fee");
  expect(groupOf(2).value).toBe("commission");
  expect(amountOf(2).value).toBe("");
});

test("an amount that does not fit cannot be saved", async () => {
  server.arrived = [arrival(50, "2026-03-25", "3800.00"), arrival(51, "2026-04-02", "80.00")];
  open("/deductions/new", server);
  await user.type(await screen.findByLabelText("Paid by"), "Example Works");
  await user.type(amountOf(1), "5500");
  await user.type(amountOf(2), "1620");
  // An empty line would get the difference.
  await user.click(screen.getByRole("button", { name: "Remove line 3" }));
  await waitFor(() => expect(save().disabled).toBe(false));
  const boxes = await screen.findAllByRole<HTMLInputElement>("checkbox");
  expect(boxes.map((box) => box.checked)).toEqual([false, false]);
  await user.click(boxes[0]!);
  expect(screen.getByRole("status").textContent).toContain("€80.00 more than the chosen income");
  expect(save().disabled).toBe(true);
  // Together they fit, but they are of two months.
  await user.click(boxes[1]!);
  expect(screen.getByRole("status").textContent).toBe("Choose only income of one month.");
  expect(save().disabled).toBe(true);
});

test("a single income that fits is chosen, but not one of two", async () => {
  server.arrived = [arrival(50, "2026-03-25", "3880.00")];
  server.payDetails = [{ ...salary, state: "waiting", transactions: [] }];
  open("/deductions/7", server);
  await waitFor(() => expect(screen.getByRole<HTMLInputElement>("checkbox").checked).toBe(true));
  cleanup();
  server.arrived = [arrival(50, "2026-03-25", "3880.00"), arrival(51, "2026-03-26", "3880.00")];
  open("/deductions/7", server);
  await waitFor(() => expect(screen.getAllByRole("checkbox")).toHaveLength(2));
  expect(screen.getAllByRole<HTMLInputElement>("checkbox").some((box) => box.checked)).toBe(false);
  expect(screen.getByText(/Several fit/)).toBeTruthy();
});

test("an outdated copy is rejected and can be loaded again", async () => {
  server.arrived = [arrival(50, "2026-03-25", "3880.00")];
  server.payDetails = [salary];
  open("/deductions/7", server);
  const period = await screen.findByLabelText<HTMLInputElement>("Period");
  await user.clear(period);
  await user.type(period, "Spring");
  await waitFor(() => expect(save().disabled).toBe(false));
  server.refusals = [{ status: 409, code: "version_conflict", message: "Someone changed this." }];
  server.payDetails = [{ ...salary, period: "Changed by Boris", version: 3 }];
  await user.click(save());
  expect(server.received[0]).toMatchObject({ method: "PUT", path: "/pay-details/7?version=2" });
  await user.click(await screen.findByRole("button", { name: /reload|load/i }));
  await waitFor(() =>
    expect(screen.getByLabelText<HTMLInputElement>("Period").value).toBe("Changed by Boris"),
  );
});

test("pay details are deleted after confirming", async () => {
  server.arrived = [arrival(50, "2026-03-25", "3880.00")];
  server.payDetails = [salary];
  server.answers["DELETE /pay-details/7"] = () => [204, null];
  const page = open("/deductions/7", server);
  await user.click(await screen.findByRole("button", { name: "Delete" }));
  expect(server.received).toEqual([]);
  const question = screen.getByText(/The income stays/).parentElement!;
  await user.click(within(question).getByRole("button", { name: /delete/i }));
  await waitFor(() => expect(page.address()).toBe("/deductions?year=2026"));
  expect(server.received[0]).toMatchObject({ method: "DELETE", path: "/pay-details/7?version=2" });
});

// Payslips

const read = (period: string, given: Partial<PayslipRead> = {}): PayslipRead => ({
  payer: "Example Works",
  period,
  date: "2026-03-24",
  currency: "EUR",
  reference: period.padEnd(64, "0"),
  lines: [
    { description: "Salary", amount: "4080.00", deduction: false, group: "pay" },
    { description: "Sports club", amount: "200.00", deduction: true, group: null },
  ],
  ...given,
});
const pdf = (name: string) => new File([name], name, { type: "application/pdf" });

/** The content of each file is its name, which chooses the answer. */
function answerFiles(files: Record<string, PayslipRead | string>) {
  server.answers["POST /payslips/read"] = ({ content }) => {
    const found = files[atob(content)]!;
    return typeof found === "string"
      ? [422, { code: "invalid", field: "content", message: found }]
      : [200, found];
  };
}
const slip = (name: string) => within(screen.getByRole("region", { name }));

test("each chosen payslip is saved by itself, and one that cannot be read does not stop the others", async () => {
  answerFiles({
    "march.pdf": read("March 2026"),
    "scan.pdf": "This PDF has no text to read. It is probably a scan.",
    "april.pdf": read("April 2026"),
  });
  server.answers["POST /pay-details"] = (body) => [201, { ...salary, ...body, id: 7 }];
  open("/deductions?year=2026", server);
  await user.upload(await screen.findByLabelText("Add payslips (PDF)"), [
    pdf("march.pdf"),
    pdf("scan.pdf"),
    pdf("april.pdf"),
  ]);
  await waitFor(() => slip("april.pdf").getByLabelText("Period"));
  expect(slip("scan.pdf").getByRole("alert").textContent).toContain("no text to read");
  expect(slip("scan.pdf").getByRole("link", { name: "Enter it by hand" })).toBeTruthy();
  expect(server.received.some(({ path }) => path === "/pay-details")).toBe(false);

  // The unknown deduction is open. It can only become a deduction.
  const march = slip("march.pdf");
  const group = march.getByLabelText<HTMLSelectElement>("Group of line 2");
  expect(group.value).toBe("");
  expect([...group.options].map((option) => option.textContent)).toEqual([
    "Choose…",
    "Taxes",
    "Pension",
    "Commission",
    "Other deduction",
  ]);
  const button = march.getByRole<HTMLButtonElement>("button", { name: "Save" });
  expect(button.disabled).toBe(true);
  expect(march.getByText("Choose a group for each line.")).toBeTruthy();
  await user.selectOptions(group, "Other deduction");
  await waitFor(() => expect(button.disabled).toBe(false));
  await user.click(button);
  await waitFor(() => slip("march.pdf").getByText(/Saved\./));
  expect(server.received.at(-1)!.body).toMatchObject({
    reference: read("March 2026").reference,
    lines: [line("Salary", "pay", "4080.00"), line("Sports club", "other", "200.00")],
    transactionIds: [],
  });
  // The choice is taken along to the next payslip, which is not saved yet.
  const next = slip("april.pdf").getByLabelText<HTMLSelectElement>("Group of line 2");
  expect(next.value).toBe("other");
});

test("a saved payslip is loaded into the Trends page again", async () => {
  answerFiles({ "march.pdf": read("March 2026", { lines: [read("").lines[0]!] }) });
  let taxed = "1000.00";
  server.answers["POST /pay-details"] = (body) => {
    taxed = "2400.00";
    return [201, { ...salary, ...body, id: 7 }];
  };
  const nothing = Object.fromEntries(
    ["start", "growth", "incomeLessCosts", "gains", "debtInterest", "fees", "market"]
      .concat(["exchanged", "onItsWay", "opened", "end"])
      .map((name) => [name, "0.00"]),
  );
  const amounts = { funds: "0.00", assets: "0.00", debts: "0.00", wealth: "0.00" };
  server.trends = () =>
    ({
      firstYear: 2026,
      lastYear: 2026,
      totals: [
        {
          currency: "EUR",
          earned: "9000.00",
          taxed,
          otherDeducted: "0.00",
          spent: "0.00",
          left: "0.00",
          incomplete: false,
          withoutRates: [],
        },
      ],
      wealth: [
        {
          currency: "EUR",
          months: [{ month: "2026-01", ...amounts }],
          years: [{ year: 2026, ...nothing }],
        },
      ],
      pay: [],
      income: [],
      costs: [],
      repayments: [],
    }) as unknown as Trends;
  const loads = () => server.read.filter((path) => path.startsWith("/trends")).length;
  open("/trends", server);
  expect(await screen.findByText("€1,000.00")).toBeTruthy();
  await user.click(screen.getByRole("navigation").querySelector('[href="/deductions"]')!);
  await user.upload(await screen.findByLabelText("Add payslips (PDF)"), pdf("march.pdf"));
  await waitFor(() => slip("march.pdf").getByLabelText("Period"));
  await user.click(slip("march.pdf").getByRole("button", { name: "Save" }));
  await waitFor(() => slip("march.pdf").getByText(/Saved\./));
  const before = loads();
  await user.click(screen.getByRole("navigation").querySelector('[href="/trends"]')!);
  expect(await screen.findByText("€2,400.00")).toBeTruthy();
  expect(loads()).toBe(before + 1);
});

test("a payslip that is already saved leads to the saved one", async () => {
  answerFiles({ "march.pdf": read("March 2026", { savedId: 7 }) });
  open("/deductions?year=2026", server);
  await user.upload(await screen.findByLabelText("Add payslips (PDF)"), pdf("march.pdf"));
  const link = await screen.findByRole("link", { name: "Open March 2026" });
  expect(link.getAttribute("href")).toBe("/deductions/7");
  expect(slip("march.pdf").getByRole("status").textContent).toContain("already saved");
  expect(slip("march.pdf").queryByRole("button", { name: "Save" })).toBeNull();
});

test("payslips that are not saved are not lost without a question", async () => {
  answerFiles({ "march.pdf": read("March 2026") });
  const page = open("/deductions?year=2026", server);
  await user.upload(await screen.findByLabelText("Add payslips (PDF)"), pdf("march.pdf"));
  await waitFor(() => slip("march.pdf").getByLabelText("Period"));
  await user.click(screen.getByRole("link", { name: "Add commissions by hand" }));
  expect(await screen.findByText("Some payslips are not saved yet.")).toBeTruthy();
  expect(page.address()).toBe("/deductions?year=2026");
});

// Links to the page

test("the list of income of the year leads to its gross pay", async () => {
  server.dashboard = (year) => ({
    year,
    firstYear: year,
    lastYear: year,
    now: [],
    currencies: [
      currencyYear("EUR", {
        year,
        months: { 3: { income: "3880.00" } },
        income: [source(3, { 3: "3880.00" })],
      }),
    ],
    wealth: [wealthYear("EUR", { year })],
  });
  const page = open("/?year=2025", server);
  await user.click(await screen.findByRole("link", { name: "Before taxes and deductions" }));
  await screen.findByRole("heading", { name: "Deductions 2025" });
  expect(page.address()).toBe("/deductions?year=2025");
  // The page has its own place in the menu.
  const menu = within(screen.getByRole("navigation"));
  expect(menu.getByRole("link", { name: "Deductions" }).getAttribute("aria-current")).toBe("page");
  expect(menu.getByRole("link", { name: "Dashboard" }).getAttribute("aria-current")).toBeNull();
});

test("an income transaction leads to its pay details, and an expense does not", async () => {
  const entry = {
    id: 5,
    kind: "transaction" as const,
    accountId: 1,
    currency: "EUR" as const,
    date: "2026-03-25",
    amount: "3880.00",
    payee: "Example Works",
    note: null,
    lines: [{ type: "income" as const, amount: "3880.00", categoryId: 3, tagIds: [], note: null }],
    transfer: null,
    createdBy: "Anna",
    version: 1,
  };
  server.entries = [entry];
  await openForm("/transactions/5", server);
  const add = await screen.findByRole("link", { name: "Add gross pay and deductions" });
  expect(add.getAttribute("href")).toBe("/deductions/new?transaction=5");
  cleanup();
  server.entries = [{ ...entry, payDetailsId: 7 }];
  await openForm("/transactions/5", server);
  const see = await screen.findByRole("link", { name: "Gross pay and deductions" });
  expect(see.getAttribute("href")).toBe("/deductions/7");
  cleanup();
  const lines = [{ type: "expense" as const, amount: "5.00", categoryId: 1, tagIds: [], note: null }];
  server.entries = [{ ...entry, amount: "-5.00", lines }];
  await openForm("/transactions/5", server);
  expect(screen.queryByRole("link", { name: /ross pay/ })).toBeNull();
});
