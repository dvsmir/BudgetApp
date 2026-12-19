import { Link } from "react-router";
import type { Account } from "../api";
import { useLists } from "../data";
import { Loading, Money } from "../ui";

export function AccountsScreen() {
  const { lists, error } = useLists();
  if (!lists) {
    return <Loading error={error} />;
  }
  const active = lists.accounts.filter((account) => !account.archived);
  const archived = lists.accounts.filter((account) => account.archived);
  return (
    <>
      <div className="title">
        <h1>Accounts</h1>
        <Link to="/accounts/new" className="button">
          Add account
        </Link>
      </div>
      {lists.accounts.length === 0 && (
        <p className="empty">Add your first bank account, wallet or asset to start.</p>
      )}
      <Group
        title="On-budget"
        about="Everyday money"
        accounts={active.filter((account) => account.type === "onBudget")}
      />
      <Group
        title="Tracking"
        about="Assets and loans"
        accounts={active.filter((account) => account.type === "tracking")}
      />
      <Group title="Archived" accounts={archived} />
    </>
  );
}

function Group(props: { title: string; about?: string; accounts: Account[] }) {
  if (props.accounts.length === 0) {
    return null;
  }
  return (
    <section aria-label={props.title}>
      <h2>
        {props.title} {props.about && <small>{props.about}</small>}
      </h2>
      <ul className="rows">
        {props.accounts.map((account) => (
          <li key={account.id}>
            <Link to={`/accounts/${account.id}`} className="row">
              <span className="name">
                {account.name}
                {account.bankNumber && <small className="number">{account.bankNumber}</small>}
              </span>
              <Money amount={account.balance} currency={account.currency} />
            </Link>
          </li>
        ))}
      </ul>
    </section>
  );
}
