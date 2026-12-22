# Design

## Context

Each amount of an on-budget account goes into exactly one column of the dashboard, so that funds = funds before + income − costs + exchange + opened. Until now, the side of a transfer went into income or costs when the other account was a tracking account, and into exchange otherwise.

## Goals / Non-Goals

**Goals:** income and costs that mean earned and spent, and a table that still adds up.

**Non-Goals:** showing which debts and assets the transfers went to. The section Investments and interest has In/out per tracking account.

## Decisions

### One column for all transfers

Every transfer line goes into the column `transfers`, without looking at the other account. Transfers in one currency between on-budget accounts cancel out in it, as they did in Exchange.

*Alternative:* a second column for debts and assets beside Exchange. It would make the table wider for a difference that In/out already shows per account.

### Lists only have categories

With transfers gone, each source of the lists is a category, so `accountId` is removed from the API and `categoryId` is always set.

## Risks / Trade-offs

- [The balance of a month no longer equals the change of the funds when money goes to a mortgage] → The column Transfers shows the difference, and the graph shows the change.
- [Past years show other income and costs than before] → Intended, because nothing is stored per month.
