# Proposal

## Why

A household that starts with the app, or starts again with an empty database, now types every category, group and account by hand before the file of keywords can be loaded, because that file only names what already exists. One file that defines the whole setup lets the household keep it outside the app and load it in one step, and keeps everything that the app uses in the database.

## What Changes

- **BREAKING** The file of keywords becomes a configuration file. **Save keywords** and **Load keywords** become **Save configuration** and **Load configuration**, and `GET`/`POST /keywords/csv` become `GET`/`POST /configuration/csv`. A file of keywords from before still loads, because its columns are a part of the new ones.
- The file has one row for each category and each account, with the columns `Type`, `Name`, `Group`, `Keywords`, `Currency`, `Opening balance`, `Opening date` and `Number`. A category row leaves the columns of accounts empty, and an account row leaves `Group` empty.
- Loading creates the groups, categories and accounts that the file names and the app does not have. For those that exist, it sets the keywords and the group of a category, and the keywords and the number of an account. The currency, type, opening balance and opening date of an existing account stay as they are.
- **BREAKING** Categories and accounts that the file does not name stay as they are, with their keywords. Loading a file of keywords no longer removes the keywords of the others.
- As before, the whole file is checked first, nothing changes while any row has an error, and the page asks before loading, now saying what is created and what is changed.
- Saving writes every category and account that is not archived, with their groups, keywords and numbers, so that the saved file sets up another app the same way.

## Capabilities

### New Capabilities
- `configuration-file`: saving and loading the categories, groups, accounts and keywords of a household as one CSV file.

### Modified Capabilities
- `import-keywords`: the requirement "A file of keywords" is removed, as the configuration file takes its place.

## Impact

- Server: `server/src/keywords.rs` loses the file of keywords, and a new module reads, checks and writes the configuration file, creating groups, categories and accounts with the existing rules for names, numbers and amounts. One transaction for the whole load.
- API: `/keywords/csv` is replaced by `/configuration/csv`, with a new answer that counts what is created and changed. `api/openapi.json` and the web app's types are generated again.
- Web app: the section at the bottom of the Categories page, its question and its tests.
- Docs: the section on keywords in `docs/import.md` points to a new description of the configuration file, with a made-up example that a test loads.
- No change to the database schema.
