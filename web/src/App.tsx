import { useMutation, useQueryClient } from "@tanstack/react-query";
import { Link, Navigate, NavLink, Route, Routes, useLocation } from "react-router";
import { call, client, type User } from "./api";
import { useMe } from "./data";
import { AccountScreen } from "./screens/AccountScreen";
import { AccountsScreen } from "./screens/AccountsScreen";
import { BudgetScreen } from "./screens/BudgetScreen";
import { CategoriesScreen } from "./screens/CategoriesScreen";
import { EntriesScreen } from "./screens/EntriesScreen";
import { LoginScreen } from "./screens/LoginScreen";
import { TagsScreen } from "./screens/TagsScreen";
import { TransactionScreen } from "./screens/TransactionScreen";
import { TransferScreen } from "./screens/TransferScreen";
import { ErrorNote, Loading } from "./ui";

const MORE = [
  ["/categories", "Categories"],
  ["/tags", "Tags"],
] as const;

export function App() {
  const me = useMe();
  if (me.data === undefined) {
    return (
      <main>
        <Loading error={me.error} />
      </main>
    );
  }
  return me.data === null ? <LoginScreen /> : <Pages user={me.data} />;
}

function Pages({ user }: { user: User }) {
  const queries = useQueryClient();
  const path = useLocation().pathname;
  const logout = useMutation({
    mutationFn: () => call(client.POST("/api/v1/logout")),
    onSuccess: () => {
      queries.setQueryData(["me"], null);
      queries.removeQueries({ predicate: (query) => query.queryKey[0] !== "me" });
    },
  });
  return (
    <>
      <header>
        <span className="brand">Household budget</span>
        <span className="user">{user.name}</span>
        <button type="button" className="quiet" onClick={() => logout.mutate()}>
          Log out
        </button>
      </header>
      <nav aria-label="Main">
        <NavLink to="/" end>
          Budget
        </NavLink>
        <NavLink to="/entries">Entries</NavLink>
        <Link to="/transactions/new" className="add">
          Add
        </Link>
        <NavLink to="/accounts">Accounts</NavLink>
        {/* A phone has room for "More" in place of the last two. */}
        {MORE.map(([to, name]) => (
          <NavLink key={to} to={to} className={({ isActive }) => (isActive ? "wide active" : "wide")}>
            {name}
          </NavLink>
        ))}
        <Link
          to="/more"
          className={["/more", ...MORE.map(([to]) => to)].includes(path) ? "narrow active" : "narrow"}
        >
          More
        </Link>
      </nav>
      <main>
        <ErrorNote error={logout.error} />
        <Routes>
          <Route path="/" element={<BudgetScreen />} />
          <Route path="/entries" element={<EntriesScreen />} />
          <Route path="/transactions/new" element={<TransactionScreen />} />
          <Route path="/transactions/:id" element={<TransactionScreen />} />
          <Route path="/transfers/new" element={<TransferScreen />} />
          <Route path="/transfers/:id" element={<TransferScreen />} />
          <Route path="/accounts" element={<AccountsScreen />} />
          <Route path="/accounts/new" element={<AccountScreen />} />
          <Route path="/accounts/:id" element={<AccountScreen />} />
          <Route path="/categories" element={<CategoriesScreen />} />
          <Route path="/tags" element={<TagsScreen />} />
          <Route path="/more" element={<MoreScreen />} />
          <Route path="*" element={<Navigate to="/" replace />} />
        </Routes>
      </main>
    </>
  );
}

function MoreScreen() {
  return (
    <>
      <h1>More</h1>
      <ul className="rows">
        {MORE.map(([to, name]) => (
          <li key={to}>
            <Link to={to} className="row">
              <span className="name">{name}</span>
            </Link>
          </li>
        ))}
      </ul>
    </>
  );
}
