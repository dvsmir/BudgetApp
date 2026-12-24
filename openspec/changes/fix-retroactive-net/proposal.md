# Proposal

## Why

A payslip that corrects earlier months can be refused although it is right. It has each correction in the column of retroactive differences, and their net once more among the payments of this period, as "Net res retroactive". Both are read, so the lines add up to more than was paid.

This serves none of the questions about wealth, costs and cash flow. It explains the income they start from, and changes none of their amounts.

## What Changes

- The net of all retroactive amounts among the payments of this period is no longer a line, because the amounts themselves are lines already.
- This applies only when the net is exactly right. Otherwise the payslip is refused with both amounts, as before.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `payslip-reading`: the net of retroactive amounts is not counted a second time

## Impact

- Service: the layout that reads payslips. The API and the database stay as they are.
- Payslips that are already saved do not change. None can have the net as a line, because such a file was refused.
