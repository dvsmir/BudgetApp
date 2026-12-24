import { useQueryClient } from "@tanstack/react-query";
import { useId, useRef, useState } from "react";
import { Link } from "react-router";
import { call, client, type PayDetails, type Payer, type PayslipRead } from "../api";
import type { Lists } from "../data";
import { useKeep } from "../keep";
import { draftOfPayslip, type Learned, learnedKey } from "../pay";
import { PayForm } from "./PayForm";

const MAX_FILE = 2 * 1024 * 1024;

/** A chosen file, from reading it until it is saved. */
interface Slip {
  key: number;
  name: string;
  read?: PayslipRead;
  problem?: string;
  /** The pay details that were saved from it, now or earlier. */
  saved?: { id: number; now: boolean };
}

/** Chooses payslips, and shows what was read from each until it is saved. */
export function Payslips(props: { lists: Lists; payers: Payer[] }) {
  const [slips, setSlips] = useState<Slip[]>([]);
  const [learned, setLearned] = useState<Learned>({});
  const [reading, setReading] = useState(false);
  const queries = useQueryClient();
  const next = useRef(0);
  const input = useId();
  const unsaved = slips.some((slip) => slip.read && !slip.saved);
  const { question } = useKeep(unsaved, "Some payslips are not saved yet.");

  const change = (key: number, change: Partial<Slip>) =>
    setSlips((slips) => slips.map((slip) => (slip.key === key ? { ...slip, ...change } : slip)));

  const choose = async (files: File[]) => {
    const chosen = files.map((file) => ({ file, key: next.current++ }));
    setSlips((slips) => [
      // What was saved or could not be read makes place for the new ones.
      ...slips.filter((slip) => slip.read && !slip.saved),
      ...chosen.map(({ file, key }) => ({ key, name: file.name })),
    ]);
    setReading(true);
    for (const { file, key } of chosen) {
      change(key, await readSlip(file));
    }
    setReading(false);
  };

  const onSaved = (slip: Slip, saved: PayDetails, lines: Parameters<typeof learnedKey>[0][]) => {
    setSlips((slips) =>
      slips.map((other) =>
        other.key === slip.key
          ? { ...other, saved: { id: saved.id, now: true } }
          : // The same file was chosen twice.
            other.read && other.read.reference === slip.read!.reference
            ? { ...other, saved: { id: saved.id, now: false } }
            : other,
      ),
    );
    const groups = lines.filter((line) => line.group !== null);
    setLearned((learned) => ({
      ...learned,
      ...Object.fromEntries(groups.map((line) => [learnedKey(line), line.group!])),
    }));
    void queries.invalidateQueries({ queryKey: ["deductions"] });
    void queries.invalidateQueries({ queryKey: ["trends"] });
  };

  return (
    <>
      {question}
      <div className="pay-actions">
        <div className="choose">
          <label htmlFor={input}>Add payslips (PDF)</label>
          <input
            id={input}
            type="file"
            accept="application/pdf,.pdf"
            multiple
            disabled={reading}
            onChange={(event) => {
              const files = [...(event.target.files ?? [])];
              // The same file can be chosen again.
              event.target.value = "";
              if (files.length > 0) void choose(files);
            }}
          />
        </div>
        <Link to="/deductions/new" className="button">
          Add commissions by hand
        </Link>
      </div>
      {slips.map((slip) => (
        <section key={slip.key} className="panel slip" aria-label={slip.name}>
          <h2 className="own">{slip.name}</h2>
          {slip.problem ? (
            <div className="error" role="alert">
              <p>
                {slip.problem} <Link to="/deductions/new">Enter it by hand</Link>
              </p>
            </div>
          ) : slip.saved ? (
            <p role="status">
              {slip.saved.now ? "Saved." : "This payslip is already saved."}{" "}
              <Link to={`/deductions/${slip.saved.id}`}>
                Open {slip.read?.period ?? "it"}
              </Link>
            </p>
          ) : slip.read ? (
            <PayForm
              lists={props.lists}
              payers={props.payers}
              draft={draftOfPayslip(slip.read)}
              reference={slip.read.reference}
              learned={learned}
              onSaved={(saved, lines) => onSaved(slip, saved, lines)}
            />
          ) : (
            <p className="loading">Reading…</p>
          )}
        </section>
      ))}
    </>
  );
}

/** The server at home reads the file. It is not kept. */
async function readSlip(file: File): Promise<Partial<Slip>> {
  if (file.size > MAX_FILE) {
    return { problem: "This file is larger than 2 MB." };
  }
  try {
    const content = await base64(file);
    const read = await call(client.POST("/api/v1/payslips/read", { body: { content } }));
    return { read, ...(read.savedId != null && { saved: { id: read.savedId, now: false } }) };
  } catch (error) {
    return { problem: error instanceof Error ? error.message : "This file cannot be read." };
  }
}

function base64(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => {
      const address = reader.result as string;
      resolve(address.slice(address.indexOf(",") + 1));
    };
    reader.onerror = () => reject(new Error("This file cannot be opened."));
    reader.readAsDataURL(file);
  });
}
