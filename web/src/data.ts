import {
  keepPreviousData,
  MutationCache,
  QueryCache,
  QueryClient,
  useMutation,
  useQuery,
  useQueryClient,
  type UseQueryResult,
} from "@tanstack/react-query";
import { useState } from "react";
import {
  type Account,
  ApiError,
  call,
  type Category,
  type CategoryGroup,
  client,
  type Tag,
  type User,
} from "./api";
import { currentMonth } from "./dates";

export function createQueryClient(): QueryClient {
  // When the session has ended, the app shows the login screen in place.
  const onError = (error: Error) => {
    if (error instanceof ApiError && error.code === "unauthenticated") {
      queries.setQueryData(["me"], null);
    }
  };
  const queries: QueryClient = new QueryClient({
    queryCache: new QueryCache({ onError }),
    mutationCache: new MutationCache({ onError }),
    defaultOptions: {
      queries: {
        retry: (count, error) =>
          count < 2 && !(error instanceof ApiError && error.code !== "offline"),
      },
    },
  });
  return queries;
}

/** The logged-in user, or null. */
export function useMe() {
  return useQuery({
    queryKey: ["me"],
    queryFn: async (): Promise<User | null> => {
      try {
        return await call(client.GET("/api/v1/me"));
      } catch (error) {
        if (error instanceof ApiError && error.code === "unauthenticated") {
          return null;
        }
        throw error;
      }
    },
  });
}

/** Sends a change. All shown data is loaded again afterwards, so nothing is calculated here. */
export function useChange<Input, Output>(
  send: (input: Input) => Promise<Output>,
  onDone?: (output: Output, input: Input) => void,
) {
  const queries = useQueryClient();
  return useMutation({
    mutationFn: send,
    onSuccess: async (output, input) => {
      const reload = queries.invalidateQueries({ predicate: (q) => q.queryKey[0] !== "me" });
      onDone?.(output, input);
      await reload;
    },
  });
}

/**
 * A number for the `key` of a form, and a function that loads the newest data and then changes
 * the number, so that the form starts again. Data that arrives in the background does not do
 * that, because it would drop what the user is typing.
 */
export function useFreshCopy(): [number, () => Promise<void>] {
  const queries = useQueryClient();
  const [copy, setCopy] = useState(0);
  const reload = async () => {
    await queries.invalidateQueries({ predicate: (q) => q.queryKey[0] !== "me" });
    setCopy((copy) => copy + 1);
  };
  return [copy, reload];
}

/**
 * The data of an entry for its form, once it was loaded after the form opened. A form that opens
 * again right after saving would otherwise start with the copy from before the change, and keep it.
 */
export function loadedForForm<T>(entry: UseQueryResult<T>): T | undefined {
  return entry.isFetchedAfterMount ? entry.data : undefined;
}

/** Accounts, categories, groups and tags, which almost every screen needs. */
export interface Lists {
  accounts: Account[];
  /** Expense categories are in the order of their groups and then in their own order. */
  categories: Category[];
  groups: CategoryGroup[];
  tags: Tag[];
}

export function useLists(): { lists?: Lists; error: Error | null } {
  const accounts = useQuery({
    queryKey: ["accounts"],
    queryFn: () => call(client.GET("/api/v1/accounts")),
  });
  const categories = useQuery({
    queryKey: ["categories"],
    queryFn: () => call(client.GET("/api/v1/categories")),
  });
  const groups = useQuery({
    queryKey: ["category-groups"],
    queryFn: () => call(client.GET("/api/v1/category-groups")),
  });
  const tags = useQuery({
    queryKey: ["tags"],
    queryFn: () => call(client.GET("/api/v1/tags")),
  });
  const error = accounts.error ?? categories.error ?? groups.error ?? tags.error;
  if (!accounts.data || !categories.data || !groups.data || !tags.data) {
    return { error };
  }
  return {
    lists: {
      accounts: accounts.data,
      categories: categories.data,
      groups: groups.data,
      tags: tags.data,
    },
    error: null,
  };
}

/** Expense categories in their groups. The last part has those without a group. */
export function byGroup(lists: Lists): { group: CategoryGroup | null; members: Category[] }[] {
  return [...lists.groups, null].map((group) => ({
    group,
    members: lists.categories.filter(
      ({ type, groupId }) => type === "expense" && (groupId ?? null) === (group?.id ?? null),
    ),
  }));
}

/** The budget of a month in all currencies, seen in the current month of this device. */
export function useBudget(month: string | undefined) {
  const now = currentMonth();
  return useQuery({
    queryKey: ["budget", month, now],
    queryFn: () =>
      call(
        client.GET("/api/v1/budget", {
          params: { query: { month: month!, currentMonth: now } },
        }),
      ),
    enabled: month !== undefined,
  });
}

/** What can be chosen: everything that is not archived, and what the record already uses. */
export function choices<T extends { id: number; archived: boolean }>(
  all: T[],
  used: (number | null | undefined)[] = [],
): T[] {
  return all.filter((item) => !item.archived || used.includes(item.id));
}

export function nameOf(all: { id: number; name: string }[], id: number | null | undefined) {
  return all.find((item) => item.id === id)?.name ?? "Unknown";
}

/** The dashboard of a year, seen in the current month of this device. */
export function useDashboard(year: number, month: string) {
  return useQuery({
    queryKey: ["dashboard", year, month],
    queryFn: () => call(client.GET("/api/v1/dashboard", { params: { query: { year, month } } })),
    placeholderData: keepPreviousData,
  });
}

/** Wealth, growth and pay over all years, seen in the current month of this device. */
export function useTrends(month: string) {
  return useQuery({
    queryKey: ["trends", month],
    queryFn: () => call(client.GET("/api/v1/trends", { params: { query: { month } } })),
  });
}

/** Everyone with pay details, with the lines of the latest ones. */
export function usePayers() {
  return useQuery({
    queryKey: ["payers"],
    queryFn: () => call(client.GET("/api/v1/pay-details/payers")),
  });
}
