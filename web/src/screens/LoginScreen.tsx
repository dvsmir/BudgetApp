import { useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { call, client } from "../api";
import { useChange } from "../data";
import { ErrorNote, Field } from "../ui";

export function LoginScreen() {
  const queries = useQueryClient();
  const [name, setName] = useState("");
  const [password, setPassword] = useState("");
  const login = useChange(
    () => call(client.POST("/api/v1/login", { body: { name, password } })),
    (user) => queries.setQueryData(["me"], user),
  );
  return (
    <main className="login">
      <h1>Household budget</h1>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          login.mutate(undefined);
        }}
      >
        <Field label="Name">
          {(control) => (
            <input
              {...control}
              autoComplete="username"
              autoCapitalize="none"
              autoFocus
              required
              value={name}
              onChange={(event) => setName(event.target.value)}
            />
          )}
        </Field>
        <Field label="Password">
          {(control) => (
            <input
              {...control}
              type="password"
              autoComplete="current-password"
              required
              value={password}
              onChange={(event) => setPassword(event.target.value)}
            />
          )}
        </Field>
        <ErrorNote error={login.error} />
        <button type="submit" className="primary" disabled={login.isPending}>
          Log in
        </button>
      </form>
    </main>
  );
}
