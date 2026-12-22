# Proposal

## Why

Accounts, categories and tags each have a page of their own behind a menu, and the configuration file is at the bottom of the Categories page, although it holds accounts, groups and keywords too. Setting up the household means going back and forth between pages, and the configuration file is hard to find where it is. One Settings page puts everything that is configured in one place.

## What Changes

- A new page **Settings** holds, from top to bottom, the sections **Accounts**, **Categories** (expenses and income), **Tags** and **Configuration file**. Links at the top of the page lead to each section.
- The configuration file is a section of its own, next to the others, because it concerns all of them. What loading creates appears in the sections above it at once.
- **BREAKING** The pages Accounts, Categories and Tags are gone. Their old addresses lead to their section on the Settings page.
- **Settings** in the main menu becomes a plain link to the page instead of a menu that opens. The name of the logged-in user and **Log out** move to the end of the Settings page.
- An account still has a page of its own for its details, keywords and value updates. Saving or deleting it leads back to the accounts on the Settings page.
- Archived accounts are folded behind "Archived (2)", as archived categories and tags already are, so that they do not make the page longer.
- With no accounts yet, the Accounts section offers both ways to start: adding an account, or loading a configuration file.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `web-app`: the settings menu is replaced by the Settings page, the main menu links to it, and the addresses of the old pages lead to its sections.
- `import-keywords`: keywords of categories are edited on the Settings page, whose order of categories decides between keywords of equal length.
- `configuration-file`: the file is saved and loaded on the Settings page instead of the Categories page.

The specs of `accounts`, `categories` and `tags` do not say on which page their rules apply, so they do not change.

## Impact

- Web app only: the menu and routes in `web/src/App.tsx`, the three screens, `web/src/configuration.tsx`, `web/src/names.tsx`, styles, links to the old addresses, and their component and browser tests.
- Docs: `docs/configuration.md` and `docs/import.md` name the Categories page.
- No change to the service, the API or the database.
- `configuration-file` comes from the change `add-configuration-file`, which is done but not archived. It has to be archived before this change is.
