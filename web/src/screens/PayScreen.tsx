import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { Link, useNavigate, useParams, useSearchParams } from "react-router";
import { call, client, type Entry, type PayDetails } from "../api";
import { loadedForForm, useFreshCopy, useLists, usePayers } from "../data";
import { today } from "../dates";
import { useKeep } from "../keep";
import { draftOfSaved, emptyPay, deductionsAddress, yearOf } from "../pay";
import { ErrorNote, Loading } from "../ui";
import { PayForm } from "./PayForm";

/** Pay details by hand, for a transaction or without one. */
export function NewPayScreen() {
  const [search] = useSearchParams();
  const transaction = Number(search.get("transaction")) || undefined;
  const { lists, error } = useLists();
  const payers = usePayers();
  const entry = useQuery({
    queryKey: ["transaction", String(transaction)],
    queryFn: () =>
      call(client.GET("/api/v1/transactions/{id}", { params: { path: { id: transaction! } } })),
    enabled: transaction !== undefined,
  });
  const { question, setTyped, close } = useLeaving();
  if (!lists || !payers.data || (transaction !== undefined && !entry.data)) {
    return <Loading error={error ?? payers.error ?? entry.error} />;
  }
  const draft = emptyPay(startOf(entry.data), payers.data);
  return (
    <>
      <Head title="Add deductions" />
      {question}
      <PayForm
        lists={lists}
        payers={payers.data}
        draft={draft}
        transaction={transaction}
        onTyped={setTyped}
        onSaved={(saved) => close(yearOf(saved))}
      />
    </>
  );
}

const startOf = (entry: Entry | undefined) =>
  entry
    ? {
        payer: entry.payee ?? "",
        date: entry.date,
        currency: entry.currency,
        transaction: entry.id,
      }
    : { payer: "", date: today(), currency: "EUR" as const };

export function PayScreen() {
  const id = Number(useParams().id);
  const { lists, error } = useLists();
  const payers = usePayers();
  const [copy, reload] = useFreshCopy();
  const { question, setTyped, close } = useLeaving();
  const details = useQuery({
    queryKey: ["pay-details", id],
    queryFn: () => call(client.GET("/api/v1/pay-details/{id}", { params: { path: { id } } })),
    gcTime: 0,
  });
  const saved: PayDetails | undefined = loadedForForm(details);
  if (!lists || !payers.data || !saved) {
    return details.error ? (
      <>
        <Head title="Pay details" />
        <ErrorNote error={details.error} />
      </>
    ) : (
      <Loading error={error ?? payers.error} />
    );
  }
  return (
    <>
      <Head title={saved.fromPayslip ? "Payslip" : "Pay details"} addedBy={saved.createdBy} />
      {question}
      <PayForm
        key={`${id}.${copy}`}
        lists={lists}
        payers={payers.data}
        draft={draftOfSaved(saved)}
        saved={saved}
        onTyped={setTyped}
        onSaved={(saved) => close(yearOf(saved))}
        onDeleted={() => close(yearOf(saved))}
        onReload={reload}
      />
    </>
  );
}

/** Asks before typed text is dropped, and leads back to the Deductions page. */
function useLeaving() {
  const navigate = useNavigate();
  const [typed, setTyped] = useState(false);
  const { question, release } = useKeep(typed);
  const close = (year: number) => {
    release();
    void navigate(deductionsAddress(year), { replace: true });
  };
  return { question, setTyped, close };
}

function Head(props: { title: string; addedBy?: string }) {
  return (
    <div>
      <div className="title">
        <h1>{props.title}</h1>
        <Link to="/deductions">Deductions</Link>
      </div>
      {props.addedBy && <p className="hint">Added by {props.addedBy}</p>}
    </div>
  );
}
