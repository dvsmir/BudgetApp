import {
  MutationCache,
  QueryCache,
  QueryClient,
  useMutation,
  useQuery,
  useQueryClient,
} from "@tanstack/react-query";
import { useState } from "react";
import { type Account, ApiError, call, type Category, client, type Tag, type User } from "./api";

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
  onDone?: (output: Output) => void,
) {
  const queries = useQueryClient();
  return useMutation({
    mutationFn: send,
    onSuccess: async (output) => {
      const reload = queries.invalidateQueries({ predicate: (q) => q.queryKey[0] !== "me" });
      onDone?.(output);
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

/** Accounts, categories and tags, which almost every screen needs. */
export interface Lists {
  accounts: Account[];
  categories: Category[];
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
  const tags = useQuery({
    queryKey: ["tags"],
    queryFn: () => call(client.GET("/api/v1/tags")),
  });
  const error = accounts.error ?? categories.error ?? tags.error;
  if (!accounts.data || !categories.data || !tags.data) {
    return { error };
  }
  return {
    lists: { accounts: accounts.data, categories: categories.data, tags: tags.data },
    error: null,
  };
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
