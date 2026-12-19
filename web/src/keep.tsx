import { type ReactNode, useCallback, useRef } from "react";
import { useBeforeUnload, useBlocker } from "react-router";

/**
 * Asks before typed text is dropped because another page or form is opened. A changed filter is
 * not another page. Returns the question, which the form shows at its top, and a function that
 * allows to leave, for when the text is saved or taken along.
 */
export function useKeep(
  typed: boolean,
  text = "This is not saved yet.",
): { question: ReactNode; release: () => void } {
  const released = useRef(false);
  const blocker = useBlocker(
    ({ currentLocation, nextLocation }) =>
      typed && !released.current && currentLocation.pathname !== nextLocation.pathname,
  );
  // Closing the tab can only show the browser's own question.
  useBeforeUnload(
    useCallback(
      (event) => {
        if (typed) event.preventDefault();
      },
      [typed],
    ),
  );
  const release = () => {
    released.current = true;
  };
  const question = blocker.state === "blocked" && (
    <div className="question" role="group" aria-label="Unsaved text">
      <p>{text}</p>
      <button
        type="button"
        className="primary"
        autoFocus
        onClick={(event) => {
          const form = event.currentTarget.form;
          blocker.reset();
          form?.querySelector<HTMLInputElement>("input:not([type='radio'])")?.focus();
        }}
      >
        Keep
      </button>
      <button type="button" className="danger" onClick={() => blocker.proceed()}>
        Discard
      </button>
    </div>
  );
  return { question, release };
}
