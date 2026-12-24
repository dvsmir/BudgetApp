import { execFileSync } from "node:child_process";
import { request as https } from "node:https";
import type { Page } from "@playwright/test";

// Not "budgetapp", which is the image of the real app on this computer.
const IMAGE = "budgetapp:test";
// Each worker has its own container, so that files can run at the same time: --workers=4.
const WORKER = Number(process.env.TEST_PARALLEL_INDEX ?? 0);
const NAME = WORKER ? `budgetapp-e2e-${WORKER}` : "budgetapp-e2e";
const VOLUME = `${NAME}-data`;
const PORT = 18443 + WORKER;
export const URL = `https://localhost:${PORT}`;
export const PASSWORD = "only for this test";

export function docker(args: string[], input?: string): string {
  const stdio: ["pipe", "pipe", "pipe"] = ["pipe", "pipe", "pipe"];
  return execFileSync("docker", args, { encoding: "utf8", input, stdio });
}

/** Starts the service with the data folder that is there, or a new one. */
export async function start(...options: string[]) {
  const usual = ["--name", NAME, "-p", `${PORT}:8443`, "-v", `${VOLUME}:/data`];
  docker(["run", "-d", ...usual, ...options, IMAGE]);
  for (let i = 0; i < 50; i++) {
    if (await certificate().catch(() => null)) {
      return;
    }
    await new Promise((done) => setTimeout(done, 200));
  }
  throw new Error(`The service does not answer:\n${docker(["logs", NAME])}`);
}

/** Starts with no data and two users. */
export async function startEmpty() {
  clean();
  await start();
  for (const name of ["anna", "boris"]) {
    user("add", name, PASSWORD);
  }
}

export function user(command: "add" | "set-password", name: string, password: string) {
  docker(["exec", "-i", NAME, "budget", "user", command, name], `${password}\n`);
}

export function removeContainer() {
  docker(["rm", "-f", NAME]);
}

export function clean() {
  docker(["rm", "-f", NAME]);
  docker(["volume", "rm", "-f", VOLUME]);
}

export const log = () => docker(["logs", NAME]);

/** Fingerprint of the certificate that the service uses. */
export const certificate = async () => (await peer()).fingerprint256;

/** The names that the certificate covers. */
export const certificateNames = async () =>
  (await peer()).subjectaltname!.split(", ").map((name) => name.replace(/^DNS:/, "")).sort();

function peer(): Promise<import("node:tls").PeerCertificate> {
  return new Promise((resolve, reject) => {
    const request = https(URL, { rejectUnauthorized: false, agent: false }, (response) => {
      const socket = response.socket as import("node:tls").TLSSocket;
      resolve(socket.getPeerCertificate());
      response.resume();
    });
    request.on("error", reject);
    request.end();
  });
}

export async function login(page: Page, name = "anna", password = PASSWORD) {
  await page.goto(URL);
  await page.getByLabel("Name").fill(name);
  await page.getByLabel("Password").fill(password);
  await page.getByRole("button", { name: "Log in" }).click();
  await page.getByRole("heading", { name: /^Dashboard/ }).waitFor();
}

/** Sends a change with the session of the page, to prepare data that a test does not enter. */
export async function send(page: Page, method: string, path: string, data: unknown): Promise<any> {
  const response = await page.request.fetch(`${URL}/api/v1${path}`, { method, data });
  if (!response.ok()) {
    throw new Error(`${path}: ${response.status()} ${await response.text()}`);
  }
  return response.status() === 204 ? undefined : response.json();
}

export const post = (page: Page, path: string, data: unknown) => send(page, "POST", path, data);

export async function addAccount(
  page: Page,
  account: { name: string; type?: string; currency?: string; opening: string },
) {
  await page.goto(`${URL}/accounts/new`);
  await page.getByLabel("Name").fill(account.name);
  await page.getByLabel("Type").selectOption(account.type ?? "onBudget");
  await page.getByLabel("Currency").selectOption(account.currency ?? "EUR");
  await page.getByLabel("Opening balance").fill(account.opening);
  await page.getByRole("button", { name: "Add account" }).click();
  await page.getByRole("link", { name: account.name }).waitFor();
}

/** The form beside the list, or the category beside the budget. */
export const side = (page: Page) => page.locator(".side");

/** Goes to the list if needed and opens the form for a new transaction. */
export async function openAdd(page: Page) {
  await page.getByRole("link", { name: "Transactions", exact: true }).click();
  await page.getByRole("link", { name: "Add", exact: true }).click();
  await side(page).getByLabel("Amount").waitFor();
}

/** Saves a new transaction or a changed one, and waits until the form is closed. */
export async function save(page: Page) {
  await side(page).getByRole("button", { name: /^Save( and close)?$/ }).click();
  await side(page).waitFor({ state: "detached" });
}

/** Opens the Settings page from the menu and chooses a link on it. */
export async function settings(page: Page, name: string) {
  await page.getByRole("navigation").getByRole("link", { name: "Settings" }).click();
  await page.getByRole("main").getByRole("link", { name, exact: true }).click();
}
