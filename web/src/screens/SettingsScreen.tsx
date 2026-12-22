import { useEffect, useLayoutEffect } from "react";
import { Link, useLocation, useNavigationType } from "react-router";
import { Configuration } from "../configuration";
import { useLists, useMe } from "../data";
import { Loading } from "../ui";
import { AccountsSection } from "./AccountsSection";
import { CategoriesSection } from "./CategoriesSection";
import { TagsSection } from "./TagsSection";

const SECTIONS = [
  ["accounts", "Accounts"],
  ["categories", "Categories"],
  ["tags", "Tags"],
  ["configuration", "Configuration file"],
] as const;

/** Everything that the household configures, on one page. */
export function SettingsScreen() {
  const { lists, error } = useLists();
  const user = useMe().data;
  useSection(lists !== undefined);
  return (
    <>
      <h1>Settings</h1>
      {lists ? (
        <>
          <ul className="jump" aria-label="Sections">
            {SECTIONS.map(([id, name]) => (
              <li key={id}>
                <Link to={`/settings#${id}`}>{name}</Link>
              </li>
            ))}
          </ul>
          <div className="settings">
            <AccountsSection lists={lists} />
            <CategoriesSection lists={lists} />
            <TagsSection lists={lists} />
            <Configuration />
          </div>
        </>
      ) : (
        <Loading error={error} />
      )}
      <p className="user">
        <span>Logged in as {user?.name}</span>
        <Link to="/logout">Log out</Link>
      </p>
    </>
  );
}

/** Where the page was left, by the key of its entry in the history. Tests clear it. */
export const places = new Map<string, number>();

/**
 * Goes to the section that the address names, once it is there: the lists arrive after the page
 * opens. The keyboard continues at its heading. Going back returns to where the page was left.
 */
function useSection(ready: boolean) {
  const { hash, key } = useLocation();
  const navigation = useNavigationType();
  useLayoutEffect(() => () => void places.set(key, window.scrollY), [key]);
  useEffect(() => {
    if (!ready) {
      return;
    }
    const place = navigation === "POP" ? places.get(key) : undefined;
    if (place !== undefined) {
      // The browser goes to the section of the address first, so this waits for it.
      const frame = requestAnimationFrame(() => window.scrollTo(0, place));
      return () => cancelAnimationFrame(frame);
    }
    const section = hash && document.getElementById(hash.slice(1));
    if (section) {
      section.scrollIntoView();
      section.querySelector("h2")?.focus({ preventScroll: true });
    } else if (navigation !== "POP") {
      window.scrollTo(0, 0);
    }
  }, [ready, key]);
}
