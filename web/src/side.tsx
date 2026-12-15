import type { ReactNode } from "react";
import { Link, useLocation, useNavigate, useOutletContext } from "react-router";

/** What the list offers to the form beside it. */
export interface ListContext {
  /** Shows a short message, which stays when the form closes. */
  tell: (message: string) => void;
}

/** The address of the list with its filter, and how a form leads back to it. */
export function useList() {
  const { tell } = useOutletContext<ListContext>();
  const navigate = useNavigate();
  const { search } = useLocation();
  const list = { pathname: "/transactions", search };
  return {
    tell,
    list,
    search,
    // The form is replaced, because going back to something that was saved is confusing.
    close: () => void navigate(list, { replace: true }),
  };
}

/** A form beside the list, or in place of it on a narrow screen. */
export function Side(props: { title: string; addedBy?: string; children: ReactNode }) {
  const { list } = useList();
  return (
    <section className="side" aria-label={props.title}>
      <div className="title">
        <h2>{props.title}</h2>
        <Link to={list}>Close</Link>
      </div>
      {props.addedBy && <p className="hint added">Added by {props.addedBy}</p>}
      {props.children}
    </section>
  );
}
