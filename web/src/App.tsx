import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useEffect, useLayoutEffect, useRef } from "react";
import {
  Link,
  Navigate,
  Route,
  Routes,
  useLocation,
  useNavigate,
  useNavigationType,
  useSearchParams,
} from "react-router";
import { call, client, type User } from "./api";
import { useMe } from "./data";
import { AccountScreen } from "./screens/AccountScreen";
import { AccountsScreen } from "./screens/AccountsScreen";
import { BudgetScreen } from "./screens/BudgetScreen";
import { CategoriesScreen } from "./screens/CategoriesScreen";
import { DashboardScreen } from "./screens/DashboardScreen";
import { ImportScreen } from "./screens/ImportScreen";
import { LoginScreen } from "./screens/LoginScreen";
import { TagsScreen } from "./screens/TagsScreen";
import { NewTransactionScreen, TransactionScreen } from "./screens/TransactionScreen";
import { TransactionsScreen } from "./screens/TransactionsScreen";
import { NewTransferScreen, TransferScreen } from "./screens/TransferScreen";
import { ErrorNote, Loading } from "./ui";

const PLACES = [
  ["/", "Dashboard"],
  ["/budget", "Budget"],
  ["/transactions", "Transactions"],
] as const;

const SETTINGS = [
  ["/accounts", "Accounts"],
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
  return (
    <>
      <Menu user={user} />
      <main>
        <Routes>
          <Route path="/" element={<Home />} />
          <Route path="/entries" element={<MovedTo path="/transactions" />} />
          <Route path="/budget" element={<BudgetScreen />} />
          {/* The list stays the same while the forms beside it change. */}
          <Route element={<TransactionsScreen />}>
            <Route path="/transactions" element={null} />
            <Route path="/transactions/new" element={<NewTransactionScreen />} />
            <Route path="/transactions/:id" element={<TransactionScreen />} />
            <Route path="/transfers/new" element={<NewTransferScreen />} />
            <Route path="/transfers/:id" element={<TransferScreen />} />
          </Route>
          <Route path="/import" element={<ImportScreen />} />
          <Route path="/accounts" element={<AccountsScreen />} />
          <Route path="/accounts/new" element={<AccountScreen />} />
          <Route path="/accounts/:id" element={<AccountScreen />} />
          <Route path="/categories" element={<CategoriesScreen />} />
          <Route path="/tags" element={<TagsScreen />} />
          <Route path="/logout" element={<LogoutScreen />} />
          <Route path="*" element={<Navigate to="/" replace />} />
        </Routes>
      </main>
    </>
  );
}

/** The dashboard. Saved addresses of the budget from before were `/` with a month. */
function Home() {
  const [search] = useSearchParams();
  return search.has("month") ? <MovedTo path="/budget" /> : <DashboardScreen />;
}

/** Leads from an old address to the new one with the same month or filter. */
function MovedTo({ path }: { path: string }) {
  return <Navigate to={{ pathname: path, search: useLocation().search }} replace />;
}

/** The first part of an address. Transfers and the import belong to the transactions. */
const sectionOf = (path: string) =>
  `/${path.split("/")[1]}`.replace(/^\/(transfers|import)$/, "/transactions");

function Menu({ user }: { user: User }) {
  const section = sectionOf(useLocation().pathname);
  const navigation = useNavigationType();
  useLayoutEffect(() => {
    // Going back is left to the browser, which remembers the place.
    if (navigation !== "POP") {
      window.scrollTo(0, 0);
    }
  }, [section]);

  const menu = useRef<HTMLDivElement>(null);
  const close = () => menu.current?.hidePopover();
  return (
    <nav aria-label="Main">
      <Link to="/" className="brand">
        household<span>/</span>
      </Link>
      {PLACES.map(([to, name]) => (
        <Link key={to} to={to} className="place" aria-current={section === to ? "page" : undefined}>
          {name}
        </Link>
      ))}
      {/* The browser closes it on Escape and on a click elsewhere, and returns the keyboard. */}
      <button
        type="button"
        className="place"
        popoverTarget="settings"
        aria-current={SETTINGS.some(([to]) => to === section) ? "true" : undefined}
      >
        Settings
      </button>
      <div id="settings" ref={menu} className="menu" popover="auto">
        {SETTINGS.map(([to, name]) => (
          <Link key={to} to={to} aria-current={section === to ? "page" : undefined} onClick={close}>
            {name}
          </Link>
        ))}
        <span className="user">{user.name}</span>
        <Link to="/logout" onClick={close}>
          Log out
        </Link>
      </div>
    </nav>
  );
}

/** A page of its own, so that leaving a form for it asks like any other page. */
function LogoutScreen() {
  const queries = useQueryClient();
  const navigate = useNavigate();
  const logout = useMutation({
    mutationFn: () => call(client.POST("/api/v1/logout")),
    onSuccess: async () => {
      // The next login must not lead here again.
      await navigate("/", { replace: true });
      queries.setQueryData(["me"], null);
      queries.removeQueries({ predicate: (query) => query.queryKey[0] !== "me" });
    },
  });
  const { mutate } = logout;
  useEffect(() => mutate(), [mutate]);
  return logout.error ? (
    <ErrorNote error={logout.error} />
  ) : (
    <p className="loading">Logging out…</p>
  );
}
