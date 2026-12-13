import { useMutation, useQueryClient } from "@tanstack/react-query";
import { Link, Navigate, NavLink, Route, Routes } from "react-router";
import { call, client, type User } from "./api";
import { useMe } from "./data";
import { AccountScreen } from "./screens/AccountScreen";
import { AccountsScreen } from "./screens/AccountsScreen";
import { CategoriesScreen, TagsScreen } from "./screens/NamesScreens";
import { EntriesScreen } from "./screens/EntriesScreen";
import { LoginScreen } from "./screens/LoginScreen";
import { TransactionScreen } from "./screens/TransactionScreen";
import { TransferScreen } from "./screens/TransferScreen";
import { ErrorNote, Loading } from "./ui";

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
          Entries
        </NavLink>
        <NavLink to="/accounts">Accounts</NavLink>
        <Link to="/transactions/new" className="add">
          Add
        </Link>
        <NavLink to="/categories">Categories</NavLink>
        <NavLink to="/tags">Tags</NavLink>
      </nav>
      <main>
        <ErrorNote error={logout.error} />
        <Routes>
          <Route path="/" element={<EntriesScreen />} />
          <Route path="/transactions/new" element={<TransactionScreen />} />
          <Route path="/transactions/:id" element={<TransactionScreen />} />
          <Route path="/transfers/new" element={<TransferScreen />} />
          <Route path="/transfers/:id" element={<TransferScreen />} />
          <Route path="/accounts" element={<AccountsScreen />} />
          <Route path="/accounts/new" element={<AccountScreen />} />
          <Route path="/accounts/:id" element={<AccountScreen />} />
          <Route path="/categories" element={<CategoriesScreen />} />
          <Route path="/tags" element={<TagsScreen />} />
          <Route path="*" element={<Navigate to="/" replace />} />
        </Routes>
      </main>
    </>
  );
}
