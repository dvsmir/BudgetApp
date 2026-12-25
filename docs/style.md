# Style

The app looks like the household's other sites, ai-map and dsmirnov.dev. The rules are in
`docs/style.md` of the ai-map project: a dark page, JetBrains Mono for labels and numbers, Inter for
text, thin lines instead of shadows, and one accent color. The values are copied, so a change there
has to be made here too.

| File | Content |
| --- | --- |
| `web/src/styles.css` | Colors, sizes and components |
| `web/src/fonts.css` | The fonts, named `Site Mono` and `Site Sans` as on the other sites |

## What is different here

- **Text in form fields is 16px on narrow screens.** An iPhone zooms in on smaller text.
- **The fonts also have Cyrillic and extended Latin letters.** Browsers load these files only when a
  page needs them. The ruble sign is in the extended Latin part.
- **Controls are 44px high below 1024px and 36px above.** The app is used with a finger there.
- **Names that the household typed keep their letters.** Only our own headings are in capitals.
- **Two more colors.** `--wash` is the background of a chosen or open row. `--field` is the border of
  a field and has a contrast of 3 to 1.

## Colors

| Color | Use |
| --- | --- |
| `#7dd3fc` | Links, focus, the current page, what is chosen, and the main button |
| `#eb6263` | Errors, overspending and deleting, always together with a word |
| `#338ced`, `#e76624`, `#9b6bd6` | Income, costs and repayments in charts. The first two also mark what raised and lowered wealth. Not for text |
| `#199e70`, `#c98500` | Further parts in the graphs of the Trends page. Not for text |

The graphs of the Trends page use them like this, in this order from zero:

| Variable | Wealth over time | Pay by year |
| --- | --- | --- |
| `--income` | Available | Net. With stripes: without payslip |
| `--costs` | | Taxes |
| `--green` | Assets | Pension |
| `--repayments` | Debts | Commissions |
| `--amber` | | Other deductions |

People who are color-blind can tell them apart in this order on the background of a panel. Even so, each part
is named beside its amount.

`web/src/style.test.ts` checks that every text has a contrast of at least 4.5 to 1 with each
background it is used on. Add a line there when a text gets a new background.

## Widths

| Width | Arrangement |
| --- | --- |
| Below 768px | One column. Amounts of a category are below its name |
| From 768px | The budget is a table. Income and savings accounts use its columns with other names |
| From 768px | The Settings page has on-budget beside tracking accounts, and expenses beside income. Its sections are always under each other, with links to them at the top |
| From 1024px | A form is beside its list, and assigned and planned amounts are typed in the table. The average is over the column before the field, so that nothing moves. `useWide()` in `web/src/ui.tsx` uses the same width |

Pages are at most 1240px wide. Four are wider: the check of an import has no limit, and the dashboard, the
Deductions page and the Trends page go up to 2400px:

| Width | Dashboard |
| --- | --- |
| Below 768px | One column |
| From 768px | What there is now in two columns |
| From 1024px | What there is now in four columns, the graphs in three, costs beside income and repayments, and wealth beside the cash flow of the month |
| From 1600px | Why wealth changed beside the table of months, and the lists in three columns. "By account" of the year is open at first |

| Width | Trends |
| --- | --- |
| Below 768px | One column. A table that does not fit starts at the latest year |
| From 768px | The totals in two columns |
| From 1024px | The totals in four columns, and growth beside the graphs of its reasons |
| From 1600px | The sources of pay in two columns |

The menu is smaller up to 528px, and up to 416px the settings are a symbol.
