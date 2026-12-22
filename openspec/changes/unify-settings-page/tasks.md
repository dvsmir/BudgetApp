# Tasks

## 1. The Settings page

- [x] 1.1 Make sections of the three screens, with their heading levels, archived accounts folded behind "Archived (n)", names on the Delete buttons of rows, and the text for no accounts, and show them with the configuration file, the user's name and Log out on `SettingsScreen` at `/settings`; verify with component tests for "Configure without changing the page", "Load a configuration file", "An archived account", "Settings without an account" and "Log out", and that the existing tests of the lists, keywords and configuration pass on the new page
- [x] 1.2 Add the links to the sections, scroll to the section of the address after the lists have loaded and give its heading the focus, and lead `/accounts`, `/categories` and `/tags` to their sections; verify with component tests for the old addresses, for the focus, and that the address is replaced in the history
- [x] 1.3 Turn Settings in the menu into a link that is also marked on the page of an account, remove the popover and its styles, and change the links and returns inside the app from the old addresses; verify with component tests for "Open the settings" and "Change an account", and that no link in `web/src` names an old address
- [x] 1.4 Style the page for 360 to 1440 pixels, and describe its arrangement in `docs/style.md`; verify that `npm run check` and the contrast test pass

## 2. Documentation

- [x] 2.1 Name the Settings page and its sections in `docs/configuration.md` and `docs/import.md`, and mention the page in `README.md`; verify that no document names the Categories page, and that the API tests of the examples in the docs pass

## 3. Integration check

- [x] 3.1 Change the browser tests that use the settings menu and the three pages, and add one that opens each section from the links and from an old address on a phone and checks that it is in view, loads a configuration file and sees the new accounts and categories on the same page, goes to an account and back, and logs out; verify that all browser tests pass against the built container
- [x] 3.2 Take pictures of the Settings page empty, filled, and with the question of a configuration file at 360, 1024 and 1440 pixels, and look at them

## Workflow follow-up

- Archive `add-configuration-file` before this change, because this change modifies its spec `configuration-file`.
- Archive this change after the user has reviewed it.
