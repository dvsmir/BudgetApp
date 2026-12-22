import { Link } from "react-router";
import type { Account } from "../api";
import type { Lists } from "../data";
import { Archived } from "../names";
import { Money, Section } from "../ui";

export function AccountsSection({ lists }: { lists: Lists }) {
  const active = lists.accounts.filter((account) => !account.archived);
  return (
    <Section
      id="accounts"
      title="Accounts"
      action={
        <Link to="/accounts/new" className="button">
          Add account
        </Link>
      }
    >
      {lists.accounts.length === 0 && (
        <p className="empty">
          <Link to="/accounts/new">Add your first bank account, wallet or asset</Link> to start,
          or <Link to="/settings#configuration">load a configuration file</Link>.
        </p>
      )}
      {active.length > 0 && (
        <div className="columns">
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
        </div>
      )}
      <Archived items={lists.accounts}>{row}</Archived>
    </Section>
  );
}

const row = (account: Account) => (
  <li key={account.id}>
    <Link to={`/accounts/${account.id}`} className="row">
      <span className="name">
        {account.name}
        {account.bankNumber && <small className="number">{account.bankNumber}</small>}
      </span>
      <Money amount={account.balance} currency={account.currency} />
    </Link>
  </li>
);

function Group(props: { title: string; about: string; accounts: Account[] }) {
  if (props.accounts.length === 0) {
    return null;
  }
  return (
    <section aria-label={props.title}>
      <h3>
        {props.title} <small>{props.about}</small>
      </h3>
      <ul className="rows">{props.accounts.map(row)}</ul>
    </section>
  );
}
