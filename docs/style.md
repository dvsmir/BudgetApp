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
| `#338ced`, `#e76624` | Income and costs in charts. Not for text |

`web/src/style.test.ts` checks that every text has a contrast of at least 4.5 to 1 with each
background it is used on. Add a line there when a text gets a new background.

## Widths

| Width | Arrangement |
| --- | --- |
| Below 768px | One column. Amounts of a category are below its name |
| From 768px | The budget is a table |
| From 768px | The Settings page has on-budget beside tracking accounts, and expenses beside income. Its sections are always under each other, with links to them at the top |
| From 1024px | A form is beside its list, and assigned amounts are typed in the table. `useWide()` in `web/src/ui.tsx` uses the same width |
