import { execFileSync } from "node:child_process";
import { request as https } from "node:https";
import type { Page } from "@playwright/test";

// Not "budgetapp", which is the image of the real app on this computer.
const IMAGE = "budgetapp:test";
const NAME = "budgetapp-e2e";
const VOLUME = "budgetapp-e2e-data";
const PORT = 18443;
export const URL = `https://localhost:${PORT}`;
export const PASSWORD = "only for this test";

export function docker(args: string[], input?: string): string {
  const stdio: ["pipe", "pipe", "pipe"] = ["pipe", "pipe", "pipe"];
  return execFileSync("docker", args, { encoding: "utf8", input, stdio });
}

/** Starts the service with the data folder that is there, or a new one. */
export async function start() {
  docker(["run", "-d", "--name", NAME, "-p", `${PORT}:8443`, "-v", `${VOLUME}:/data`, IMAGE]);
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

/** Fingerprint of the certificate that the service uses. */
export function certificate(): Promise<string> {
  return new Promise((resolve, reject) => {
    const request = https(URL, { rejectUnauthorized: false, agent: false }, (response) => {
      const socket = response.socket as import("node:tls").TLSSocket;
      resolve(socket.getPeerCertificate().fingerprint256);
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
  await page.getByRole("heading", { name: /^Budget/ }).waitFor();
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
