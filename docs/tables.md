# Missing rows in a CSV

A table often promises more than it says. If 48 stores each have a row for nearly every day, then a store without a row on 14 November is a hole, and no cell in the file will tell you so. Existing tools find such gaps when somebody names the key and date columns. nor finds the columns itself.

A working script is in [`research/tables/`](../research/tables/). Read it for behaviour.

## 1. Reading

- [command.md](command.md) section 12 says when a file counts as a CSV: lines at the top that begin with `#` are left out, and the first record must look like names. The separator is whichever of comma, semicolon and tab is most common in the first 20 lines. The script also reads files without a header. nor does not: it takes them for logs.
- **Never drop a row silently.** A row with the wrong number of cells is named: `16 rows not read: wrong number of cells, line 5475, ...`. If such a row contains the key and the step of a hole, it fills that hole. Never report it as missing. The first version did.

| Column type | Recognised by |
|---|---|
| Date | ISO dates and date-times. Version 0.1 reads no other form. If a column looks like dates and cannot be read, say so |
| Month | `2026-11` |
| Whole number | Digits only |
| Decimal, text | Everything else |

At least 99% of a column's cells must fit its type. A decimal column is never a key. A column that is more than 1% blank or `NA` can be neither a key nor a step.

## 2. Finding the grid

**Candidates**

- **Key:** one or two text or whole-number columns, together with at least 3 different values and at most one third as many as there are rows.
- **Step:** a date, month or whole-number column with at least 5 different values.
- Two-column keys need a step that is a date, a month, or a year between 1700 and 2100. Skip a pair when one column decides the other.
- Skip files with fewer than 20 rows.

**Tests**, all of which must pass:

1. **One row per cell.** At least 99.5% of rows have their own key and step. If not, see "several rows" below.
2. **Expected steps.** A step is expected if at least half of the keys active at that moment have it. This handles weekends and holidays without a calendar.
3. **A steady rhythm** knows more. If at least 95% of the distances between expected dates are equal (90% for months and numbers), a step on that rhythm which only a few keys have is expected too. It is a bad day, not a day off. Allow one such step, or 5% of all, and only for dates, months and years. Without this rule the worst days are the ones that go unreported: in the bike hire file, the day with 23 of 24 hours missing.
4. **Active span.** Judge each key only between its own first and last row. A store that opened in June is never missing in May.
5. **Closed days.** With daily data over at least 56 days, a weekday on which a key has under 10% of its rows is a day off for that key.
6. **Regular keys.** A key is regular if it has at least 90% of its expected cells. Judge only regular keys. Name the others.
7. **Enough of a grid.** At least 3 keys and half of all keys are regular, and at least 80% of the expected steps are shared by two or more keys.
8. **Whole-number steps** must be even: at least 90% of the distances equal the usual one.

**Several rows per cell** (sales per store per day) needs more: a date or month step, at least 5 regular keys, at least 80% of keys regular, and even steps. Label those holes unusual. A pizza that did not sell that day is not a missing row.

**Choosing between grids that pass:** one row per cell first, then a date over a number, then fewer key columns, then the **fewest holes**, then the most rows covered.

**One row per day, and no key at all.** If no grid is found, look for a date or month column that is at least 99.5% unique, with at least 95% of its distances equal and at most 5% of its steps absent. Report the absent days.

**No grid.** Say it plainly: `No grid found: no column has a row for nearly every step of another.` Never fall back to the log rules, because the order of rows in a table often means nothing.

## 3. What to report

| Finding | Label |
|---|---|
| An expected cell absent for a regular key | Missing. Join consecutive ones into a range |
| The same, where several rows can share a cell | Unusual |
| A step on a steady rhythm that nobody has | Missing for everyone, if there is one or at most 5% of all steps. If there are more: unusual for dates, months and years, and nothing for other numbers |
| A total that does not match the rows above it | Missing |
| A gap in a column of running numbers | Unusual |
| A key that stops before the last step | Not counted. Say when it stopped |
| An irregular key | Not judged. Say so by name |

Show the first hole in full, between its neighbours. List the others by key or by step, whichever takes fewer lines: `Also: 2011-01-18, hr 0 to 11   (12 rows)`. If a quarter of the keys, and at least three, are missing on one day, say so in a line of its own: `Most at once: 2012-10-29, 23 of 24 judged.`

**Totals rows.** A row with a cell that says `total`, `totals`, `grand total`, `subtotal`, `sum` or `all` is taken out before looking for a grid. Judge each column by itself, with exact decimal arithmetic: its totals are real if at least five, and at least 80%, equal the sum of the block above them. Then every mismatch is evidence. With one hole in the block, the difference *is* the missing row, and nor prints its numbers. With several, it prints the combined amount. A grand total directly below a total has no block of its own.

**Numbering gaps.** For a whole-number column that is at least 99.5% unique with at least 95% of its range present, print one unusual line: `id skips 5 numbers: 10, 41, 58, 66, 71`.

## 4. The audit for a table

Each row gets the same promise as a line in a log. Apply the rules above to the counts as they would be without that row, the 90% limit included.

- **notice:** the row has its cell to itself; its key is regular and would still be; the row lies strictly between the key's first and last; and its step would still be expected. A total that would stop adding up is also enough. A running number is not, and neither is a grid with several rows per cell: nor would only call the loss unusual, and a promise to notice means the word *missing*. The script once promised those too, and 298 of 298 such promises broke.
- **rebuild:** the place of the row is known, its total matches now, and every column is the key, the step or a summed column.
- **vanish:** everything else. That always includes a key's first and last row, and every row of an irregular key.

Then the two group numbers: every row of one step deleted, and every row of one key deleted. The second is normally 0%. The script does not print these yet.

**The limits are cliffs.** Each single promise is kept, but after 182 of 3,650 days were deleted at once from a file with one row per day, the 5% limit was passed, the rule fell silent, and none was reported. Say this in the documentation.

## 5. What was measured

Every row the script reports was checked against a calendar, and then rows were really deleted.

| File | Rows | Grid | Holes in truth | Reported | More rows deleted at once, and reported | Promises kept |
|---|---|---|---|---|---|---|
| Weather stations, Vermont | 109,017 | station by day | 2,004 | 2,004, all true | 300 of 300 | 20 of 20 |
| Weather stations, Australia | 39,310 | station by day | 765 | 765, all true | 299 of 300 | 20 of 20 |
| Bike hire by the hour | 17,379 | hour by day | 165 | 165, all true | 298 of 300 | 20 of 20 |
| US elections by state | 1,097 | state by year | 2 | 2, all true | 30 of 53 | 20 of 20 |
| Melbourne temperatures | 3,650 | one row per day | 2 | 2, all true | 0 of 182 | 20 of 20 |

Nothing false was reported in any of these runs. The election file loses so many because deleting 5% of its rows pushes states under the 90% limit.

- **Invented tables,** 100 of them in five layouts, among them shops that open late, close on Sundays or all miss one day: 1,750 holes, 1,750 reported, none false.
- **Totals,** 200 invented tables with one row deleted: silent when complete in all 200, the difference found in all 200, the row rebuilt exactly in 187. Those are the 187 the audit had promised.
- **Ordinary tables,** 5,629 public CSV files up to 1.5 MB, from the collections named below: a grid in 571, holes in 32. The totals rule fired in none, so its evidence is invented data only. Whether those 32 are right was not checked against anything.

To repeat it: `python3 check_tables.py` for the invented tables, and `./fetch_ghcn.sh` for the weather stations, both in `research/tables/`.

Before the limits above were set, 45 ordinary tables produced reports, and about 14 of those were wrong. The limits were tuned on [Rdatasets](https://github.com/vincentarelbundock/Rdatasets), 3,239 tables. Then they were checked, by reading, on 1,843 tables from five other collections on GitHub: `plotly/datasets`, `mwaskom/seaborn-data`, `jbrownlee/Datasets`, `vega/vega-datasets` and `curran/data`, without the copy of Rdatasets in the last one. Every table counted has at least 20 rows.

## 6. Targets for session 6

- Weather stations and bike hire: every reported hole is a hole in the calendar, and none is missed for a regular key. The calendar is exact, so anything less is a bug.
- No promise broken.
- Ordinary tables: at most 1 file in 500 with a wrong hole. Download the six collections of section 5 into a folder that git ignores, look at every report, and write down which ones are wrong. Their licences differ and are often not stated, so commit none of these tables.
- Totals: every row the audit promises to rebuild is rebuilt exactly. It is plain arithmetic.

## 7. Traps

- Trying one-column keys before better two-column ones. The first version chose department by date and missed the real grid of store, department and date in all ten test files.
- Accepting any whole number as a step. Income, population and patient numbers all formed false grids until steps had to be even. Reporting every number that nobody has gave 16,580 "absent" values in one file.
- Reporting a file with one row every five minutes that closes at night. That is why more than 5% of absent steps means no answer.
- A date split over a year, a month and a day column is not read, and such a file gets no grid. Say so.
- One famous-looking example needs care. In a widely used table of US presidential elections by state, the only holes are Alabama in 1948 and 1964, the two years when the Democratic candidate was not on its ballot. The story is true, but the table's licence does not suit this repository. Rebuild it from a public-domain source before using it as a demo.
