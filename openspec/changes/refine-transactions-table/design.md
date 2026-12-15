## Context

On a computer, the Transactions page puts the list and an opened form in a grid of two columns, `minmax(0, 1fr)` and about 22rem, inside the page's largest width of 77.5rem. Opening a form takes those 22rem from the list, so every column of the list narrows. Each row is a grid of five columns, with who added it and the note on a second line.

## Goals / Non-Goals

**Goals:** a list whose width does not change when a form opens on a wide screen, a column for the note and one for the tags, and who added an entry in the opened entry.

**Non-Goals:** sorting or choosing columns, and changes to the phone layout beyond showing tags.

## Decisions

### 1. Room for the form is kept to the right

The list is at most 60rem wide. On the Transactions page, the page is as wide as the list, the gap and the form together, about 86rem, and the list stays on its left. The form appears in the room to the right. From about 1380 pixels wide, nothing in the list moves when a form opens or closes. On narrower computer screens there is no room for both, so the list narrows while the form is open, as before.

*Alternative:* Centring the list and widening the page when the form opens. The list would keep its width, but move sideways by half the form's width.

### 2. Columns by what they hold

Date 5.5rem; shop or person, category, tags and account share the rest in the proportions 1.1, 1.1, 0.8 and 0.8; the note gets 1.6; the amount keeps the width of its longest value. Each row is one line of the grid. Notes of the lines of a split stay beside their categories.

### 3. Who added it

The side panel's title gets a line "Added by Anna" for a transaction and a transfer. Opening balances and value updates open their account's page, as before.

## Risks / Trade-offs

- [The page is wider on the Transactions page than on the other pages] → Only on screens wider than the other pages' 77.5rem, and only so that the form has its own room.
