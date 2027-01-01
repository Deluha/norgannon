# Missing rows in a CSV

A table often promises more than it says. If 48 stores each have a row for nearly every day, then a store without a row on 14 November is a hole, and no cell in the file will tell you so. Existing tools find such gaps when somebody names the key and date columns. nor finds the columns itself.

The code is in [`src/table.rs`](../src/table.rs) and the folder beside it. The prototype was a script, which session 6 has replaced: `git checkout c11c872 -- research/tables` brings it back.

## 1. Reading

- [command.md](command.md) section 12 says when a file counts as a CSV: lines at the top that begin with `#` are left out, and the first record must look like names. The separator is whichever of comma, semicolon and tab is most common in the first 20 lines and makes a table of the file. nor takes a file without a header for a log.
- Quotes work as in the `csv` crate, and a test compares the two. A cell may hold line breaks. Such a row is read like any other, but nothing is promised about it, because what somebody deletes is a line.
- **Never drop a row silently.** A row with the wrong number of cells is named: `16 rows not read: wrong number of cells, line 5475, ...`. If such a row contains the key and the step of a hole, it fills that hole. Never report it as missing. The first version did.

| Column type | Recognised by |
|---|---|
| Date | ISO dates and date-times. Version 0.1 reads no other form. If a column looks like dates and cannot be read, and there is no grid, nor says so |
| Month | `2026-11` |
| Whole number | Digits only, at most 15, with or without a minus |
| Decimal, text | Everything else. Decimals have a point: `12,5` and `1,234.50` are text, and a table written so has no totals |

At least 99% of a column's cells must fit its type. A decimal column is never a key. A column that is more than 1% blank or `NA` can be neither a key nor a step.

## 2. Finding the grid

**Candidates**

- **Key:** one or two text or whole-number columns, together with at least 3 different values and at most one third as many as there are rows.
- **Step:** a date, month or whole-number column with at least 5 different values.
- Two-column keys need a step that is a date, a month, or a year between 1700 and 2100. Skip a pair when one column decides the other.
- Skip files with fewer than 20 rows.
- No more than 14 key columns are tried, and no more than 14 columns of dates and 14 of numbers. A cell of more than 60 characters is a sentence, and its column no key.
- A date that is spread over a year, a month and a day column is not read, and those three columns are used for nothing.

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

**One row per day, and no key at all.** If no grid is found, look for a date or month column that is at least 99.5% unique, with at least 95% of its distances equal, and with at most one absent step for every 20 that are there. Report the absent days.

**Nobody has the step.** If such steps are few enough to be called missing, each judged key that was active then lacks a row, and every one of these rows is counted.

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

**Totals rows.** A row with a cell that says `total`, `totals`, `grand total`, `subtotal`, `sum` or `all` is taken out before looking for a grid. Judge each column by itself, with exact decimal arithmetic: its totals are real if at least five, and at least 80%, equal the sum of the block above them. Then every mismatch is evidence. With one hole in the block, the difference *is* the missing row, and nor prints its numbers. With several, it prints the combined amount. A missing row belongs to a block if it lies between the block's first and last step, and has whatever all its rows have in common: the shop, in a total for a shop. If it could belong to two blocks, it belongs to neither, and a total that lacks nothing but has too much is never explained by a missing row. A grand total directly below a total has no block of its own. If a total is missing, the next one seems to have too many rows above it. The last of them add up to it, so nor can tell where the other belongs, and what it said.

**Numbering gaps.** For a whole-number column, of which the first 14 are looked at, if it is at least 99.5% unique with at least 95% of its range present, print one unusual line: `id skips 5 numbers: 10, 41, 58, 66, 71`.

## 4. The audit for a table

Each row gets the same promise as a line in a log. Apply the rules above to the counts as they would be without that row, the 90% limit included.

- **notice:** the row has its cell to itself; its key is regular and would still be; the row lies strictly between the key's first and last; and its step would still be expected. A total that would stop adding up is also enough. A running number is not, and neither is a grid with several rows per cell: nor would only call the loss unusual, and a promise to notice means the word *missing*. The script once promised those too, and 298 of 298 such promises broke.
- **rebuild:** the place of the row is known, its total matches now, and every column is the key, the step or a summed column.
- **vanish:** everything else. That always includes a key's first and last row, and every row of an irregular key, unless a total would give it away.

**One row less can change which grid is found,** not only what is missing from it. Another choice of columns may pass a limit, or have fewer holes. So every other choice is tried once more with all limits loosened by two. If one could then win, nothing is promised about the whole table. The same holds where the first records decide whether the file is a table at all, where a column would change its type, and where a total would be believed no longer. Two columns that divide the rows in the same way, such as a shop's number and its name, are no rivals.

**A total that seems to speak of another row.** nor gives the amount that is lacking to the only hole in the block. If the block could hold such a hole already, or could get one because a key with many holes is judged once it has a row less, a lost row would be told under a wrong name. So a total alone promises nothing there, and nothing for amounts below zero either. In a file as it stands nobody can know this: the numbers shown for a missing row are right only if it is the only one that is gone from its block.

The screen gives the reasons why rows could vanish, commonest first.

Then the two group numbers: every row of one step deleted, and every row of one key deleted. For the first, everything is worked out anew for each step that is tried, up to 200. In a large table fewer are tried, so that it stays quick, and the screen says how many. The second is always 0%: without a single row a key has no first and no last, so nothing says that it is missing.

**The limits are cliffs.** Each single promise is kept, but after 182 of 3,650 days were deleted at once from a file with one row per day, the 5% limit was passed, the rule fell silent, and none was reported. The README says so too.

## 5. What was measured

With the real engine, in session 6, and the rows about gauges and the quarter of a year of bike hire in session 9. Every missing row it reports was checked against a calendar that knows nothing of nor, and then rows were really deleted. The command is `cargo score --calendar FILE:KEY:STEP:EVERY`, such as `vermont.csv:station:date:1`.

| File | Rows | Grid | Holes in truth | Reported | More rows deleted at once, and reported | Promises kept |
|---|---|---|---|---|---|---|
| Weather stations, Vermont | 109,017 | station by day | 2,004 | 2,004, all true | 300 of 300 | 200 of 200 |
| Weather stations, Australia | 39,310 | station by day | 765 | 765, all true | 300 of 300 | 200 of 200 |
| Bike hire by the hour | 17,379 | hour by day | 165 | 165, all true | 299 of 300 | 200 of 200 |
| Bike hire, October to December 2012 (`bikes.csv`) | 2,168 | hour by day | 40 | 40, all true | 89 of 104 | 200 of 200 |
| River gauges, Alaska | 108,716 | gauge by day | 212 | 212, all true | 300 of 300 | 200 of 200 |
| Six of them (`gauges.csv`) | 5,094 | gauge by day | 96 | 96, all true | 164 of 164 | 200 of 200 |
| US elections by state | 1,097 | state by year | 2 | 2, all true | 28 of 53 | 200 of 200 |
| Melbourne temperatures | 3,650 | one row per day | 2 | 2, all true | 0 of 182 | 200 of 200 |

Nothing false was reported in any of these runs. A hole counts if its key is at least 90% full. Seventeen gauges in Alaska are silent for 60 days or more at a time, most of them every winter. Their 6,047 days without a value are in no count here, and nor does not list them. The election file loses so many because deleting 5% of its rows pushes states under that limit.

`score/files/fetch_tables.sh` downloads the weather stations, the bike hire file and the gauges. The bike hire file of session 6 was a copy on GitHub. In session 9 UCI could be reached, and its file is the same to the byte. The last two are in the collections named below.

- **Invented tables,** 20 of them in five layouts, among them shops that open late, close on Sundays or all miss one day: 377 holes, 377 reported, none false (`cargo score --every shops`).
- **Promises on tables that stand close to every limit.** In 5,500 small invented tables, 74,516 rows were promised to be noticed and 22,437 to be rebuilt, and 13,088 whole steps to be noticed. Each was deleted, and every promise was kept. An earlier version broke 11: it had forgotten how many steps only the rhythm demands once they were over their limit. To repeat it: `FROM=7000000 TABLES=5500 cargo test --release --lib a_promise_about -- --nocapture`.
- **Totals,** four invented tables (`cargo score --every shop-totals`): see [`score/results.txt`](../score/results.txt). Every row that the audit promises to rebuild is rebuilt in every cell.
- **Ordinary tables,** 4,999 public CSV files up to 1.5 MB: 4,408 are read as tables, 505 have a grid, and in 36 nor says that rows are missing (`cargo score --ordinary LIST`). Each of the 36 was then judged by a second agent that had not read how nor works, with the table and its description at hand. In 26 the rows are really absent, and a reader would want to know. In 9 they are absent, but perhaps were never promised. One is wrong. Counting all ten, that is 1 file in 500. The totals rule fired in none, so its evidence is invented data only.

| File | Verdict | Why |
|---|---|---|
| `usdatasets/voter_count_spec_tbl_df` | wrong | The total for 1982 is there, under the name `United States (Excl. Louisiana)` |
| `CardioDataSets/cardiac_gwas_df` | arguable | Studies by gene variant. No study ever had all of them |
| `NeuroDataSets/migraine_treatment_df`, `carData/KosteckiDillon` | arguable | The same diary twice. Patients were asked to write every day, and many did not |
| `agridat/beckett.maize.uniformity` | arguable | A field with an uneven edge. The plot probably never existed |
| `agridat/nass.sorghum`, `agridat/nass.wheat` | arguable | Years in which a state grew next to nothing |
| `gt/nuclides` | arguable | Atoms that are not known to exist |
| `robustbase/radarImage` | arguable | Points of a picture whose edge is slanted |
| `stevedata/china_peace` | arguable | Years without a project seem to be left out on purpose |

  All ten are from Rdatasets. The other 26 are five from seaborn, plotly and vega, three from `curran/data` and `jbrownlee/Datasets`, and 18 from Rdatasets.

Before the limits above were set, the prototype found holes in 45 ordinary tables, and about 14 of those were wrong. The limits were tuned on [Rdatasets](https://github.com/vincentarelbundock/Rdatasets). Then they were checked, by reading, on tables from five other collections on GitHub: `plotly/datasets`, `mwaskom/seaborn-data`, `jbrownlee/Datasets`, `vega/vega-datasets` and `curran/data`, without the copy of Rdatasets in the last one. The 4,999 files are those of more than 20 lines, downloaded on 1 January 2027: 3,183 from Rdatasets and 1,816 from the others.

## 6. Targets for session 6

- Weather stations and bike hire: every reported hole is a hole in the calendar, and none is missed for a regular key. The calendar is exact, so anything less is a bug.
- No promise broken.
- Ordinary tables: at most 1 file in 500 with a wrong hole. Download the six collections of section 5 into a folder that git ignores, look at every report, and write down which ones are wrong. Their licences differ and are often not stated, so commit none of these tables.
- Totals: every row the audit promises to rebuild is rebuilt exactly. It is plain arithmetic.

## 7. Traps

- **A date beside a number.** A date is chosen over a number even if the number fits better. In an invented table of shops by week number, complete, three deliveries came a day late. nor takes the delivery date for the step and calls three rows missing. The rule of section 2 is kept as it was decided: whether the fewest holes should count first is a question for the owner.
- Taking a total's amount for the numbers of any hole in its block. See section 4.
- Counting holes of another grid that only the loosened limits had put there. That made a rival look worse than it was, and promises broke.

- Trying one-column keys before better two-column ones. The first version chose department by date and missed the real grid of store, department and date in all ten test files.
- Accepting any whole number as a step. Income, population and patient numbers all formed false grids until steps had to be even. Reporting every number that nobody has gave 16,580 "absent" values in one file.
- Reporting a file with one row every five minutes that closes at night. That is why more than 5% of absent steps means no answer.
- A date split over a year, a month and a day column is not read, and such a file gets no grid. Say so.
- One famous-looking example needs care. In a widely used table of US presidential elections by state, the only holes are Alabama in 1948 and 1964, the two years when the Democratic candidate was not on its ballot. The story is true, but the table's licence does not suit this repository. Rebuild it from a public-domain source before using it as a demo.
