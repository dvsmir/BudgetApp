import { useState } from "react";
import { call, client, type ConfigurationLoad } from "./api";
import { useChange } from "./data";
import { download, ErrorNote, Field } from "./ui";

/** Reads a file as UTF-8, as spreadsheets save "CSV UTF-8". */
function readText(file: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onerror = () => reject(new Error("The file cannot be read. Choose it again."));
    reader.onload = () => {
      try {
        const bytes = reader.result as ArrayBuffer;
        resolve(new TextDecoder("utf-8", { fatal: true }).decode(bytes));
      } catch {
        reject(new Error("This file is not UTF-8 text. Save it as “CSV UTF-8” and load it again."));
      }
    };
    reader.readAsArrayBuffer(file);
  });
}

const count = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;

/** Such as "2 groups, 19 categories and 1 account", or nothing for none of them. */
function created({ groups, categories, accounts }: ConfigurationLoad["created"]): string {
  const parts = [
    groups > 0 && count(groups, "group", "groups"),
    categories > 0 && count(categories, "category", "categories"),
    accounts > 0 && count(accounts, "account", "accounts"),
  ].filter((part) => part !== false);
  const last = parts.pop() ?? "";
  return parts.length > 0 ? `${parts.join(", ")} and ${last}` : last;
}

/** What loading a file does, such as "creates 1 group, and changes 2 categories or accounts". */
function effect(load: ConfigurationLoad): string {
  const creates = created(load.created);
  return [
    creates && `creates ${creates}`,
    load.changed > 0 &&
      `changes ${count(load.changed, "category or account", "categories or accounts")}`,
  ]
    .filter(Boolean)
    .join(", and ");
}

/**
 * Saves the categories, groups, accounts and keywords as a CSV file, and loads such a file after
 * a question.
 */
export function Configuration() {
  const [loaded, setLoaded] = useState<{
    name: string;
    content: string;
    load: ConfigurationLoad;
  }>();
  const [errors, setErrors] = useState<ConfigurationLoad["errors"]>([]);
  const [done, setDone] = useState(false);
  const [problem, setProblem] = useState<Error | null>(null);
  const [input, setInput] = useState(0);
  const start = () => {
    setLoaded(undefined);
    setErrors([]);
    setDone(false);
    setProblem(null);
  };
  const save = async () => {
    start();
    try {
      const file = await call(client.GET("/api/v1/configuration/csv"));
      download("configuration.csv", file.content);
    } catch (error) {
      setProblem(error as Error);
    }
  };
  const check = async (file: File) => {
    start();
    try {
      const content = await readText(file);
      const load = await call(
        client.POST("/api/v1/configuration/csv", { body: { content, apply: false } }),
      );
      if (load.errors.length > 0) setErrors(load.errors);
      else setLoaded({ name: file.name, content, load });
    } catch (error) {
      setProblem(error as Error);
    }
    // The same file can be chosen again after it was corrected.
    setInput((n) => n + 1);
  };
  const apply = useChange(
    (content: string) =>
      call(client.POST("/api/v1/configuration/csv", { body: { content, apply: true } })),
    (load) => {
      setLoaded(undefined);
      if (load.errors.length > 0) setErrors(load.errors);
      else setDone(true);
    },
  );
  const effects = loaded && effect(loaded.load);
  return (
    <section aria-label="Configuration" className="configuration">
      <h2>Configuration</h2>
      <p className="hint">
        Categories with their groups, accounts with their numbers and opening balances, and the
        keywords of both, as one CSV file. Save it to keep a copy or to set up another app. Loading
        a file creates what the app does not have, and sets the keywords, groups and numbers of what
        it has. What the file does not name stays as it is.
      </p>
      <div className="actions">
        <button type="button" onClick={() => void save()}>
          Save configuration
        </button>
      </div>
      <Field label="Load configuration">
        {(control) => (
          <input
            {...control}
            key={input}
            type="file"
            accept=".csv,text/csv,text/plain"
            onChange={(event) => {
              const file = event.target.files?.[0];
              if (file) void check(file);
            }}
          />
        )}
      </Field>
      {loaded && (
        <div role="group" aria-label="Load the configuration" className="question">
          <p>
            {effects ? `Loading ${loaded.name} ${effects}.` : `${loaded.name} changes nothing.`}
          </p>
          <div className="actions">
            {effects && (
              <button
                type="button"
                className="primary"
                disabled={apply.isPending}
                onClick={() => apply.mutate(loaded.content)}
              >
                Load
              </button>
            )}
            <button type="button" className="quiet" onClick={start}>
              {effects ? "Cancel" : "Close"}
            </button>
          </div>
        </div>
      )}
      {errors.length > 0 && (
        <div className="error" role="alert">
          <p>Nothing was loaded. Correct the file and load it again.</p>
          <ul>
            {errors.map((error) => (
              <li key={`${error.line} ${error.column} ${error.message}`}>
                Line {error.line}
                {error.column && `, ${error.column}`}: {error.message}
              </li>
            ))}
          </ul>
        </div>
      )}
      {done && <p role="status">The configuration is loaded.</p>}
      <ErrorNote error={problem ?? apply.error} />
    </section>
  );
}
