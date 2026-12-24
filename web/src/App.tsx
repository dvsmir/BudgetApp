import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useEffect, useLayoutEffect } from "react";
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
import { call, client } from "./api";
import { useMe } from "./data";
import { AccountScreen } from "./screens/AccountScreen";
import { BudgetScreen } from "./screens/BudgetScreen";
import { DashboardScreen } from "./screens/DashboardScreen";
import { ImportScreen } from "./screens/ImportScreen";
import { DeductionsScreen } from "./screens/DeductionsScreen";
import { LoginScreen } from "./screens/LoginScreen";
import { NewPayScreen, PayScreen } from "./screens/PayScreen";
import { SettingsScreen } from "./screens/SettingsScreen";
import { NewTransactionScreen, TransactionScreen } from "./screens/TransactionScreen";
import { TransactionsScreen } from "./screens/TransactionsScreen";
import { TrendsScreen } from "./screens/TrendsScreen";
import { NewTransferScreen, TransferScreen } from "./screens/TransferScreen";
import { ErrorNote, Loading } from "./ui";

const PLACES = [
  ["/", "Dashboard"],
  ["/budget", "Budget"],
  ["/transactions", "Transactions"],
  ["/deductions", "Deductions"],
  ["/trends", "Trends"],
  ["/settings", "Settings"],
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
  return me.data === null ? <LoginScreen /> : <Pages />;
}

function Pages() {
  return (
    <>
      <Menu />
      <main>
        <Routes>
          <Route path="/" element={<Home />} />
          <Route path="/entries" element={<MovedTo path="/transactions" />} />
          <Route path="/deductions" element={<DeductionsScreen />} />
          <Route path="/deductions/new" element={<NewPayScreen />} />
          <Route path="/deductions/:id" element={<PayScreen />} />
          <Route path="/trends" element={<TrendsScreen />} />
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
          <Route path="/settings" element={<SettingsScreen />} />
          {/* Pages of their own before the settings were one page. */}
          {["accounts", "categories", "tags"].map((id) => (
            <Route key={id} path={id} element={<Navigate to={`/settings#${id}`} replace />} />
          ))}
          <Route path="/accounts/new" element={<AccountScreen />} />
          <Route path="/accounts/:id" element={<AccountScreen />} />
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

/**
 * The first part of an address. Transfers and the import belong to the transactions, and the page
 * of an account to the settings.
 */
const sectionOf = (path: string) =>
  `/${path.split("/")[1]}`
    .replace(/^\/(transfers|import)$/, "/transactions")
    .replace(/^\/accounts$/, "/settings");

function Menu() {
  const section = sectionOf(useLocation().pathname);
  const navigation = useNavigationType();
  useLayoutEffect(() => {
    // Going back is left to the browser, which remembers the place.
    if (navigation !== "POP") {
      window.scrollTo(0, 0);
    }
  }, [section]);

  return (
    <nav aria-label="Main">
      <Link to="/" className="brand">
        household<span>/</span>
      </Link>
      {PLACES.map(([to, name]) => (
        <Link key={to} to={to} className="place" aria-current={section === to ? "page" : undefined}>
          {to === "/settings" ? (
            <>
              <span>{name}</span>
              <Gear />
            </>
          ) : (
            name
          )}
        </Link>
      ))}
    </nav>
  );
}

/** Takes the place of the word "Settings" on a narrow phone. */
function Gear() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden="true">
      <circle cx="12" cy="12" r="3.2" />
      <circle cx="12" cy="12" r="7" />
      <path d="M12 1.5V5M12 19v3.5M1.5 12H5M19 12h3.5M4.6 4.6 7 7M17 17l2.4 2.4M4.6 19.4 7 17M17 7l2.4-2.4" />
    </svg>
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
