# Proposal

## Why

On a computer, the list of transactions shows who added each entry in every row, which is rarely needed and takes room from what is. When a transaction is opened, the form takes its room from the list, so every column of the list changes width and the rows jump. The note and the tags have no columns of their own, and all columns share the width alike, although the note needs the most.

## What Changes

- The list of transactions on a computer gets the columns Date, Shop or person, Category, Note, Tags, Account and Amount. The columns have different widths, and the note has the widest.
- Who added an entry is no longer in its row. It is shown at the top of the opened transaction or transfer.
- The list has a fixed largest width. An opened transaction or transfer appears to the right of the list, in room the page keeps for it, so that the list keeps its width and place when there is room for both.
- A refund is marked beside its category instead of among the notes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `transactions`: the requirement "Transactions page" changes its columns and moves who added an entry to the opened entry.
- `web-app`: the requirement "Computer and phone" says that the list keeps its width when a form opens beside it.

## Impact

Web app only: the Transactions page, the side panel and the styles. No change to the service or its API.
