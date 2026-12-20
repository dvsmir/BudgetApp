import { useState } from "react";
import { call, client, type KeywordsLoad } from "./api";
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

/** The keywords of a text field, one per line. */
export const keywordsOf = (text: string): string[] =>
  text
    .split("\n")
    .map((line) => line.trim())
    .filter((line) => line !== "");

export const KEYWORDS_HINT =
  "One per line. A row of a bank statement gets this category when a keyword starts a word of its payee or note.";

/** A text field of keywords, one per line. */
export function KeywordsField(props: {
  label: string;
  value: string;
  onChange: (value: string) => void;
  hint?: string;
  invalid?: boolean;
}) {
  return (
    <Field label={props.label} hint={props.hint ?? KEYWORDS_HINT}>
      {(control) => (
        <textarea
          {...control}
          className="keywords-field"
          // A line more than the keywords, for one that wraps on a narrow screen.
          rows={Math.min(8, Math.max(2, keywordsOf(props.value).length + 2))}
          spellCheck={false}
          aria-invalid={props.invalid ? true : undefined}
          value={props.value}
          onChange={(event) => props.onChange(event.target.value)}
        />
      )}
    </Field>
  );
}

const many = (n: number) => (n === 1 ? "1 category or account" : `${n} categories and accounts`);

/** Saves all keywords as a CSV file, and replaces all of them with a file after a question. */
export function KeywordsFile() {
  const [loaded, setLoaded] = useState<{
    name: string;
    content: string;
    load: KeywordsLoad;
  }>();
  const [errors, setErrors] = useState<KeywordsLoad["errors"]>([]);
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
      const file = await call(client.GET("/api/v1/keywords/csv"));
      download("keywords.csv", file.content);
    } catch (error) {
      setProblem(error as Error);
    }
  };
  const check = async (file: File) => {
    start();
    try {
      const content = await readText(file);
      const load = await call(
        client.POST("/api/v1/keywords/csv", {
          body: { content, apply: false },
        }),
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
      call(client.POST("/api/v1/keywords/csv", { body: { content, apply: true } })),
    (load) => {
      setLoaded(undefined);
      if (load.errors.length > 0) setErrors(load.errors);
      else setDone(true);
    },
  );
  const changes = loaded?.load;
  return (
    <section aria-label="Keywords" className="keywords-file">
      <h2>Keywords</h2>
      <p className="hint">
        Keywords sort the rows of bank statements before what earlier imports teach. Those of an
        expense category sort money out, those of an income category money in, and those of an
        account make a transfer with it. When several match, the longest wins. Save them as a CSV
        file to keep a copy, or load a file to replace all of them.
      </p>
      <div className="actions">
        <button type="button" onClick={() => void save()}>
          Save keywords
        </button>
      </div>
      <Field label="Load keywords">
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
      {changes && (
        <div role="group" aria-label="Load the keywords" className="question">
          {changes.changed + changes.cleared === 0 ? (
            <p>{loaded.name} has the same keywords as the app.</p>
          ) : (
            <p>
              Loading {loaded.name} changes the keywords of {many(changes.changed)}
              {changes.cleared > 0 &&
                `, and removes them from ${many(changes.cleared)} that the file does not name`}
              .
            </p>
          )}
          <div className="actions">
            {changes.changed + changes.cleared > 0 && (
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
              Cancel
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
      {done && <p role="status">The keywords are loaded.</p>}
      <ErrorNote error={problem ?? apply.error} />
    </section>
  );
}
