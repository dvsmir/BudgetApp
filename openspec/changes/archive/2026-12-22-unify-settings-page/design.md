# Design

## Context

`web/src/App.tsx` has a popover menu "Settings" with links to `/accounts`, `/categories` and `/tags`, the user's name and a link to `/logout`. Each of the three screens loads the same data with `useLists()`. `CategoriesScreen` ends with `<Configuration />`, whose load already reloads all shown data through `useChange`. The account page (`/accounts/new`, `/accounts/:id`) is a long form with value updates and returns to `/accounts` after saving.

The menu scrolls to the top when the first part of the address changes, except when going back. Nothing handles an address with a `#` yet.

## Goals / Non-Goals

**Goals:**
- One page made of the parts that exist, without changing how accounts, categories and tags are edited.

**Non-Goals:**
- Accounts are not edited in place, and their form does not open beside the list. Their page stays as it is.
- Users, backups and other operator settings stay in the container's commands.
- No change to the service or the configuration file.

## Decisions

### 1. One page with sections, not tabs

`/settings` shows all sections under each other, with a row of links at the top: Accounts, Categories, Tags, Configuration file. On a computer most of it fits next to each other in the existing `.columns`: on-budget beside tracking accounts, and expenses beside income.

*Alternative:* tabs, one section at a time. Rejected, because that is the present three pages with another menu, and loading a file would create things that the user does not see.

### 2. Sections have addresses

Sections are `#accounts`, `#categories`, `#tags` and `#configuration`. The old addresses are redirects to them, which replace the entry in the history so that going back works. `/accounts/new` and `/accounts/:id` stay.

The lists arrive after the page opens, so the browser cannot find the section by itself. `SettingsScreen` scrolls to the section once the lists are there, and when the `#` changes. It runs after the menu's scroll to the top, because the page is after the menu in the tree. Going back returns to where the page was left, which `SettingsScreen` remembers for each entry in the history: with a section in the address, the browser goes to the start of that section instead. The section's heading gets the focus, so that the keyboard continues there.

### 3. Settings is a link, and logging out is on the page

The popover has nothing left but the user's name and logging out, which are rarely used. They move to the end of the page, and the menu becomes four links. Logging out keeps its address `/logout`, so that a form that is not saved still asks first. It takes one click on Settings and one on Log out, as many as now.

*Alternative:* keep a small menu for the user. Rejected, because the menu on a phone has no room for a fifth item.

### 4. The screens become sections

`AccountsScreen`, `CategoriesScreen` and `TagsScreen` become `AccountsSection`, `CategoriesSection` and `TagsSection`, which get the lists from `SettingsScreen` instead of loading them. Headings go one level down: the page is the `h1`, its sections `h2`, and Expenses, Income, On-budget and Tracking `h3`. Names of groups are not headings, except "Without a group", which becomes `h4`. `NameList` loses its heading, which the section around it has, as Tags has no level between.

`Archived` in `names.tsx` folds archived accounts too. Its rows are links to their pages.

### 5. The hint of each section stays short

The hint of the configuration file already says what it holds. The Accounts section without accounts says: "Add your first bank account, wallet or asset to start, or load a configuration file", with a link to each.

## Risks / Trade-offs

- [The page is long on a phone with many categories] → The links at the top, and the folded archives. The Configuration file is one tap away.
- [Several fields named "New …" and buttons named "Delete" are on one page] → Each section is a named region, and "New expense category", "New tag" and "New group" are already distinct. "Delete" in a row gets the name of its item, like Edit and Archive, for screen readers.
- [Links to `/categories` in the app and in bookmarks] → The redirects keep them working. Links inside the app are changed to the new address.
- [`add-configuration-file` is not archived] → Its spec has to be in the main specs before this change is archived. Implementing does not depend on it.

## Migration Plan

Web app only. Deploy as any upgrade, and go back by starting the previous image.
