import { Field } from "./ui";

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
