//! Missing rows in a CSV: every rule of docs/tables.md that a person can see, each on a small table
//! made for it. The laws are in tests/laws.rs, and the screens of the documents in tests/screens.rs.

mod common;

use common::Folder;

/// The day so many days after Thursday, 1 January 2026.
fn day(number: usize) -> String {
    let (mut year, mut left) = (2026, number);
    let is_leap = |year: usize| year.is_multiple_of(4);
    while left >= 365 + usize::from(is_leap(year)) {
        left -= 365 + usize::from(is_leap(year));
        year += 1;
    }
    let february = 28 + usize::from(is_leap(year));
    let mut month = 1;
    for length in [31, february, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31] {
        if left < length {
            break;
        }
        left -= length;
        month += 1;
    }
    format!("{year}-{month:02}-{:02}", left + 1)
}

/// The first Sunday is day 3.
fn is_sunday(day: usize) -> bool {
    day % 7 == 3
}

/// Numbers that look random and are the same on every run.
fn scrambled(number: usize, below: usize) -> usize {
    (number as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29) as usize % below
}

/// What a shop sold on a day: units and cents.
fn sold(shop: usize, day: usize) -> (usize, usize) {
    (1 + scrambled(1000 * day + shop, 90), 100 + scrambled(1000 * day + shop + 7, 99_000))
}

fn sale(shop: usize, at: usize) -> String {
    let (units, cents) = sold(shop, at);
    format!("{},{shop},{units},{}.{:02}\n", day(at), cents / 100, cents % 100)
}

/// A row for each shop, from 101 on, on each day, but for those that `has` leaves out.
fn sales(shops: usize, days: usize, has: impl Fn(usize, usize) -> bool) -> String {
    let all = (0..days).flat_map(|day| (101..101 + shops).map(move |shop| (shop, day)));
    let rows = all.filter(|&(shop, day)| has(shop, day)).map(|(shop, day)| sale(shop, day));
    "date,shop,units,revenue\n".to_owned() + &rows.collect::<String>()
}

/// What the command says. The exit code must be 1 if rows are missing, and otherwise 0.
fn nor(test: &str, table: &str, args: &[&str]) -> String {
    let dir = Folder::new(test);
    dir.put("table.csv", table);
    let args: Vec<&str> = ["table.csv"].iter().chain(args).copied().collect();
    let (code, out, err) = dir.nor(&args);
    assert_eq!(err, "");
    if args.len() == 1 {
        let is_missing = out.lines().any(|line| line.starts_with("Missing: "));
        assert_eq!(code, i32::from(is_missing), "{out}");
    }
    out
}

#[track_caller]
fn says(screen: &str, line: &str) {
    assert!(screen.lines().any(|x| x.trim() == line), "it does not say: {line}\n{screen}");
}

/// Nothing is missing, and nothing unusual.
#[track_caller]
fn is_silent(screen: &str) {
    says(screen, "Nothing missing that nor can prove.");
    assert!(!screen.contains("Unusual") && !screen.contains("Also:"), "{screen}");
}

/// The four letters in square brackets.
fn code(screen: &str) -> &str {
    let (_, rest) = screen.split_once(" [").unwrap();
    rest.split_once(']').unwrap().0
}

// Section 1: reading.

#[test]
fn a_row_with_the_wrong_number_of_cells_is_named_and_is_not_missing() {
    let whole = sales(10, 30, |_, _| true);
    // Shop 105 on day 12 stands in line 2 + 12 * 10 + 4.
    let odd = whole.replace(&sale(105, 12), &sale(105, 12).replace('\n', ",extra\n"));
    let screen = nor("odd_row", &odd, &[]);
    says(&screen, "table.csv  300 rows, 4 columns");
    says(&screen, "1 row not read: wrong number of cells, line 126");
    is_silent(&screen);
    // Without the shop in it, nobody knows which row it was.
    let odd = whole.replace(&sale(105, 12), "2026-01-13,sold out\n");
    let screen = nor("odd_row_without_key", &odd, &[]);
    says(&screen, "1 row not read: wrong number of cells, line 126");
    says(&screen, "?  2026-01-13,105,{?},{?}");
    says(&screen, "Missing: 1 row");
}

#[test]
fn only_the_first_of_many_odd_rows_are_named() {
    let mut table = sales(10, 30, |_, _| true);
    table += &"a note at the end\n".repeat(7);
    let screen = nor("many_odd_rows", &table, &[]);
    says(&screen, "7 rows not read: wrong number of cells, line 302, 303, 304, 305, 306, ...");
    is_silent(&screen);
}

#[test]
fn separators_and_quotes() {
    let hole = |shop, day| (shop, day) != (104, 20);
    let table = sales(6, 30, hole);
    // A comma in the numbers does not make this a table of commas.
    let semicolons = table.replace(',', ";").replace('.', ",");
    let screen = nor("semicolons", &semicolons, &[]);
    says(&screen, "table.csv  179 rows, 4 columns");
    says(&screen, "?  2026-01-21;104;{?};{?}");
    let screen = nor("tabs", &table.replace(',', "\t"), &[]);
    says(&screen, "table.csv  179 rows, 4 columns");
    says(&screen, "Missing: 1 row");

    // The name of a shop holds a separator and quotes, and is shown as the file writes it.
    let quoted = table.replace(",104,", ",\"The \"\"Old\"\" Shop, Hull\",");
    let screen = nor("quotes", &quoted, &[]);
    says(&screen, "table.csv  179 rows, 4 columns");
    says(&screen, "?  2026-01-21,\"The \"\"Old\"\" Shop, Hull\",{?},{?}");
}

/// Nothing is promised about a row on two lines, but it is there.
#[test]
fn a_row_on_two_lines() {
    let table = sales(6, 30, |_, _| true);
    let table = table.replace("revenue\n", "revenue,note\n").replace("\n2026", ",ok\n2026");
    let table = table.replacen("revenue,note,ok", "revenue,note", 1);
    let table = table.trim_end().to_owned() + ",ok\n";
    let first = sale(103, 9).replace('\n', ",");
    let table = table.replace(&format!("{first}ok"), &format!("{first}\"rain,\nno sun\""));
    let screen = nor("two_lines", &table, &[]);
    says(&screen, "table.csv  180 rows, 5 columns");
    is_silent(&screen);
    says(&screen, "1 row   a row on several lines");
    let marks = nor("two_lines_marks", &table, &["--audit"]);
    let letter = |line: usize| marks.lines().nth(line - 1).unwrap().split_whitespace().next();
    // Shop 103 on day 9 begins in line 58. The row after it is as safe as ever.
    assert_eq!([58, 59, 60].map(letter), [Some("vanish"), Some("vanish"), Some("notice")]);
}

/// The numbers are those of the lines in the file, notes and header included.
#[test]
fn notes_at_the_top() {
    let table = sales(6, 30, |shop, day| (shop, day) != (103, 10));
    let table = format!("# made by hand, for a test\n# not real\n{table}");
    let screen = nor("notes_at_the_top", &table, &[]);
    says(&screen, "table.csv  179 rows, 4 columns");
    // 3 lines, 10 days of 6 shops, and 2 shops.
    says(&screen, &format!("65  {}", sale(102, 10).trim_end()));
    says(&screen, "?  2026-01-11,103,{?},{?}");
    says(&screen, &format!("66  {}", sale(104, 10).trim_end()));
}

#[test]
fn lines_that_end_as_on_windows() {
    let table = sales(6, 30, |shop, day| (shop, day) != (103, 10));
    let plain = nor("lf", &table, &[]);
    assert_eq!(nor("crlf", &table.replace('\n', "\r\n"), &[]), plain);
    says(&plain, "Missing: 1 row");
}

#[test]
fn dates_that_are_not_read() {
    let rows =
        (0..60).map(|at| format!("{}/{}/2026,{}\n", 1 + at / 28, 1 + at % 28, sold(1, at).1));
    let table = "when,cents\n".to_owned() + &rows.collect::<String>();
    let screen = nor("other_dates", &table, &[]);
    says(&screen, "No grid found: no column has a row for nearly every step of another.");
    says(
        &screen,
        "when looks like dates, but nor reads only dates like 2026-12-31, and not 1/1/2026.",
    );
}

/// One row has lost its date, in the middle of a day, and others are missing further down.
#[test]
fn a_row_without_its_date_splits_a_day() {
    let gone = [(0, 0), (0, 1), (0, 2), (5, 0), (5, 3), (6, 0)];
    let mut table = String::from("date,shop,n\n");
    for (at, shop) in (0..27).flat_map(|at| (0..7).map(move |shop| (at, shop))) {
        if !gone.contains(&(at, shop)) {
            let date = if (at, shop) == (4, 1) { String::new() } else { day(at) };
            table += &format!("{date},shop-{shop},{}\n", sold(shop, at).0);
        }
    }
    let screen = nor("a_row_without_its_date_splits_a_day", &table, &[]);
    says(&screen, "?  2026-01-05,shop-1,{?}");
    says(&screen, "Also: shop-3, 2026-01-06");

    // Where a row belongs is seen on the days beside it, also if a date is absent on both.
    let mut table = String::from("date,shop,n\n");
    for (at, shop) in (0..80).flat_map(|at| (0..7).map(move |shop| (at, shop))) {
        if (at, shop) != (40, 5) {
            let is_blank = shop == 1 && [39, 41].contains(&at);
            let date = if is_blank { String::new() } else { day(at) };
            table += &format!("{date},shop-{shop},{}\n", sold(shop, at).0);
        }
    }
    let json = nor("a_row_without_its_date_splits_a_day", &table, &["--json"]);
    assert!(json.contains(r#""text":"2026-02-10,shop-5,{?}""#), "{json}");
    assert!(json.contains(r#""place":[286,287]"#), "{json}");
}

#[test]
fn a_date_over_three_columns() {
    let table = sales(6, 40, |shop, day| (shop, day) != (103, 10));
    let table = table.replace("date", "year,month,day").replace("2026-", "2026,");
    let table = table.replace(",01-", ",1,").replace(",02-", ",2,");
    let screen = nor("three_columns", &table, &[]);
    says(&screen, "No grid found: no column has a row for nearly every step of another.");
    says(
        &screen,
        "The date is spread over the columns year, month and day. nor does not read that.",
    );
    assert!(!screen.contains("Missing"), "{screen}");
}

// Section 2: the grid.

/// A shop is only judged between its first row and its last.
#[test]
fn a_shop_that_opens_late_or_stops() {
    let is_open = |shop, day| (shop != 103 || day >= 10) && (shop != 104 || day < 20);
    let screen = nor("late_or_stopped", &sales(8, 40, is_open), &[]);
    is_silent(&screen);
    says(&screen, "One row per shop per day: 8 shops, 40 days, 100.0% full.");
    says(&screen, "Not counted: 1 shop stopped before the end of the file: 104 (2026-01-20)");
    let screen =
        nor("late_and_a_hole", &sales(8, 40, |s, d| is_open(s, d) && (s, d) != (103, 15)), &[]);
    says(&screen, "Missing: 1 row");
    says(&screen, "?  2026-01-16,103,{?},{?}");
}

#[test]
fn closed_on_sundays() {
    // One of them, and then all.
    let screen = nor("one_closed", &sales(6, 84, |shop, day| shop != 102 || !is_sunday(day)), &[]);
    is_silent(&screen);
    let screen = nor("all_closed", &sales(6, 84, |_, day| !is_sunday(day)), &[]);
    is_silent(&screen);
    says(&screen, "One row per shop per day: 6 shops, 72 days, 100.0% full.");
    // A Saturday and the Monday after it are one stretch. Day 24 is a Sunday.
    let has = |shop, day| !is_sunday(day) && (shop != 104 || (day != 23 && day != 25));
    let screen = nor("closed_between", &sales(6, 84, |s, d| has(s, d) && (s, d) != (101, 5)), &[]);
    says(&screen, "Missing: 3 rows");
    says(&screen, "Also: shop 104, 2026-01-24 to 2026-01-26   (2 rows)");
}

#[test]
fn a_day_that_hardly_anybody_has() {
    // The rhythm says that it was no day off.
    let screen = nor("bad_day", &sales(10, 40, |shop, day| day != 20 || shop == 110), &[]);
    says(&screen, "Missing: 9 rows");
    says(&screen, "Most at once: 2026-01-21, 9 of 10 judged.");
    says(&screen, "Also: 2026-01-21, shop 102 to 109   (8 rows)");
}

#[test]
fn a_day_that_nobody_has() {
    let screen = nor("nobodys_day", &sales(10, 40, |_, day| day != 20), &[]);
    says(&screen, "Missing: 10 rows");
    says(&screen, "?  2026-01-21,101,{?},{?}");
    says(&screen, "Most at once: 2026-01-21, 10 of 10 judged.");
    says(&screen, "One row per shop per day: 10 shops, 40 days, 97.5% full.");
}

/// More than one day in twenty is too much for bad luck. A few are no rhythm for other numbers.
#[test]
fn many_days_that_nobody_has() {
    let is_gone = |at: usize| matches!(at, 10 | 30..=35);
    let table = sales(10, 80, |_, day| !is_gone(day));
    let screen = nor("nobodys_days", &table, &[]);
    let line = format!("Unusual: no shop has a row for 7 days, in 2 stretches [{}]", code(&screen));
    says(&screen, &line);
    says(&screen, "2026-01-11");
    says(&screen, "2026-01-31 to 2026-02-05   (6 days)");
    says(&screen, "Nothing missing that nor can prove.");

    let mut table = "depth,site,level\n".to_owned();
    for (at, site) in (0..80).filter(|&at| !is_gone(at)).flat_map(|at| (0..6).map(move |x| (at, x)))
    {
        table += &format!("{},site {site},{}\n", 50 * at, sold(site, at).1);
    }
    let screen = nor("nobodys_depths", &table, &[]);
    says(&screen, "One row per site per depth: 6 sites, 73 depths, 100.0% full.");
    is_silent(&screen);
}

#[test]
fn a_shop_with_too_many_holes_is_named_and_not_judged() {
    let screen = nor("irregular", &sales(8, 40, |shop, day| shop != 107 || day % 3 == 0), &[]);
    is_silent(&screen);
    says(&screen, "Not judged, because of too many holes or too few rows: 1 shop: 107");
}

/// Names are listed up to five, and then counted.
#[test]
fn many_shops_with_too_many_holes() {
    let screen = nor("irregulars", &sales(20, 40, |shop, day| shop > 108 || day % 3 == 0), &[]);
    let names = "101, 102, 103, 104, 105 and 3 more";
    says(
        &screen,
        &format!("Not judged, because of too many holes or too few rows: 8 shops: {names}"),
    );
}

#[test]
fn two_key_columns() {
    let mut table = "store,dept,week,sales\n".to_owned();
    for (week, store, dept) in (0..30)
        .flat_map(|week| (1..5).flat_map(move |store| (1..4).map(move |dept| (week, store, dept))))
    {
        if ![(7, 2, 3), (9, 4, 1)].contains(&(week, store, dept)) {
            let cents = sold(10 * store + dept, week).1;
            table += &format!("{store},{dept},{},{cents}\n", day(7 * week));
        }
    }
    let screen = nor("two_keys", &table, &[]);
    says(
        &screen,
        "One row per store and dept per week: 12 pairs of store and dept, 30 weeks, 99.4% full.",
    );
    says(&screen, "?  2,3,2026-02-19,{?}");
    says(&screen, "Also: store 4, dept 1, 2026-03-05");
}

#[test]
fn several_rows_for_a_shop_and_a_day() {
    let mut table = "date,shop,pizza,sold\n".to_owned();
    for (at, shop) in (0..40).flat_map(|at| (1..9).map(move |shop| (at, shop))) {
        for pizza in 0..1 + scrambled(100 * at + shop, 4) {
            if (at, shop) != (12, 5) {
                let name = ["plain", "ham", "fish", "hot"][(pizza + shop + at) % 4];
                table += &format!("{},{shop},{name},{}\n", day(at), sold(shop, at).0);
            }
        }
    }
    let screen = nor("several_rows", &table, &[]);
    // That a shop sold nothing on a day is not a missing row.
    says(&screen, "At least one row per shop per day: 8 shops, 40 days, 99.7% full.");
    says(&screen, "Nothing missing that nor can prove.");
    says(&screen, "Unusual: 1 row");
    says(&screen, "?  2026-01-13,5,{?},{?}");
}

/// The same table with other steps: their name, how the last is written, and a missing one.
#[test]
fn months_years_hours_and_even_numbers() {
    type Write = fn(usize) -> String;
    let steps: [(&str, &str, Write); 5] = [
        ("month", "months", |at| format!("{}-{:02}", 2020 + at / 12, at % 12 + 1)),
        ("year", "years", |at| format!("{}", 1980 + at)),
        ("depth", "depths", |at| format!("{}", 50 * at)),
        ("hour", "hours", |at| format!("{} {:02}:00", day(at / 24), at % 24)),
        ("minute", "minutes", |at| format!("{}T{:02}:{:02}:00Z", day(0), 8 + at / 60, at % 60)),
    ];
    for (name, names, write) in steps {
        let mut table = format!("{name},site,level\n");
        for (at, site) in (0..40).flat_map(|at| (0..6).map(move |site| (at, site))) {
            if (at, site) != (23, 3) {
                table += &format!("{},site {site},{}\n", write(at), sold(site, at).1);
            }
        }
        let screen = nor(name, &table, &[]);
        let grid = format!("One row per site per {name}: 6 sites, 40 {names}, 99.6% full.");
        says(&screen, &grid);
        says(&screen, "Missing: 1 row");
        says(&screen, &format!("?  {},site 3,{{?}}", write(23)));
    }
}

/// Numbers with uneven distances are no steps. Else every table of people would have holes.
#[test]
fn uneven_numbers_are_no_steps() {
    let mut table = "income,town,cars\n".to_owned();
    for (at, town) in (0..40).flat_map(|at| (0..6).map(move |town| (at, town))) {
        if (at, town) != (23, 3) {
            table += &format!("{},town {town},{}\n", at * at * 7 + at, sold(town, at).0);
        }
    }
    let screen = nor("uneven", &table, &[]);
    says(&screen, "No grid found: no column has a row for nearly every step of another.");
    assert!(!screen.contains("Missing"), "{screen}");
}

/// One row for each of so many days, but for those in `gone`.
fn weather(days: usize, gone: &[usize]) -> String {
    let rows = (0..days).filter(|at| !gone.contains(at));
    let rows = rows.map(|at| format!("{},{}\n", day(at), sold(1, at).1));
    "day,rain\n".to_owned() + &rows.collect::<String>()
}

#[test]
fn one_row_per_day_and_no_key() {
    let screen = nor("one_per_day", &weather(200, &[40, 90, 91]), &[]);
    says(&screen, "One row per day: 200 days, 98.5% full.");
    says(&screen, "Missing: 3 rows");
    says(&screen, "?  2026-02-10,{?}");
    says(&screen, "Also: 2026-04-01 to 2026-04-02   (2 rows)");
}

/// The cliff of section 4: each of these days would be noticed, but not so many of them at once.
#[test]
fn too_many_days_gone_at_once() {
    let gone: Vec<usize> = (1..).map(|nth| 9 * nth).take(20).collect();
    says(&nor("before_the_cliff", &weather(200, &gone[..9]), &[]), "Missing: 9 rows");
    let screen = nor("after_the_cliff", &weather(200, &gone), &[]);
    says(&screen, "Nothing to report, and any row could vanish.");
    says(&screen, "No grid found: no column has a row for nearly every step of another.");
}

#[test]
fn no_grid() {
    let row = |at: usize| format!("{},{},{}.5\n", scrambled(at, 7), scrambled(at + 99, 5), at * at);
    let table = "colour,size,weight\n".to_owned() + &(0..80).map(row).collect::<String>();
    let expected = "\
table.csv  80 rows, 3 columns
No grid found: no column has a row for nearly every step of another.

Nothing to report, and any row could vanish.
To read it line by line, as a log: nor table.csv --lines
";
    assert_eq!(nor("no_grid", &table, &[]), expected);
}

#[test]
fn fewer_than_twenty_rows() {
    let screen = nor("nineteen", &sales(3, 7, |shop, day| day != 3 || shop == 101), &[]);
    let expected = "\
table.csv  19 rows, 4 columns

Nothing to report. 19 rows are too few to learn from; any of them could vanish.
To read it line by line, as a log: nor table.csv --lines
";
    assert_eq!(screen, expected);
}

// Section 3: what is reported.

/// Ten places are listed after the first, and the others are counted.
#[test]
fn many_places() {
    // So many holes on a diagonal: each is a place of its own.
    let screen = |holes: usize| {
        let has = |shop: usize, day: usize| (shop - 101) * 3 + 2 != day || shop > 100 + holes;
        nor("many_places", &sales(20, 70, has), &[])
    };
    for (holes, listed, more) in
        [(11, 10, None), (12, 10, Some("1 more place")), (20, 10, Some("9 more places"))]
    {
        let screen = screen(holes);
        says(&screen, &format!("Missing: {holes} rows"));
        assert_eq!(screen.matches("Also: ").count(), listed, "{screen}");
        match more {
            Some(more) => {
                says(&screen, &format!("and {more}: nor table.csv --why {}", code(&screen)));
            }
            None => assert!(!screen.contains("more place"), "{screen}"),
        }
    }
}

/// A third of the gauges freeze each winter. Nobody should have to read that 84 times.
#[test]
fn rivers_that_freeze_each_winter() {
    let mut table = "site,date,flow\n".to_owned();
    // October to September, three times over.
    for (site, at) in (0..113).flat_map(|site| (273..273 + 1096).map(move |at| (site, at))) {
        let date = day(at);
        let is_winter = ["-12-", "-01-", "-02-"].iter().any(|month| date.contains(month));
        let is_frozen = site % 4 == 1 && is_winter && site < 112;
        if !is_frozen && (site, at) != (50, 700) {
            table += &format!("{},{date},{}\n", 4000 + site, sold(site, at).1);
        }
    }
    let frozen = (0..112).filter(|site| site % 4 == 1).count();
    assert_eq!(frozen, 28);
    let screen = nor("rivers", &table, &[]);
    assert!(screen.lines().count() <= 40, "{screen}");
    // The one real hole is all that is called missing.
    says(&screen, "Missing: 1 row");
    says(&screen, &format!("?  4050,{},{{?}}", day(700)));
    let names = "4001, 4005, 4009, 4013, 4017 and 23 more";
    says(
        &screen,
        &format!("Not judged, because of too many holes or too few rows: 28 sites: {names}"),
    );
}

/// Ten days of six shops, each day with a total. The cells of `gone` are left out, and the totals
/// still count them. On the days in `silent` the total itself is gone.
fn with_totals(gone: &[(usize, usize)], silent: &[usize]) -> String {
    let mut table = "date,shop,units,revenue\n".to_owned();
    for at in 0..10 {
        let all: Vec<(usize, usize)> = (101..107).map(|shop| sold(shop, at)).collect();
        for shop in (101..107).filter(|&shop| !gone.contains(&(shop, at))) {
            table += &sale(shop, at);
        }
        if !silent.contains(&at) {
            let units: usize = all.iter().map(|sold| sold.0).sum();
            let cents: usize = all.iter().map(|sold| sold.1).sum();
            table += &format!("{},Total,{units},{}.{:02}\n", day(at), cents / 100, cents % 100);
        }
    }
    table
}

fn money(cents: usize) -> String {
    format!("{}.{:02}", cents / 100, cents % 100)
}

#[test]
fn totals_that_add_up() {
    let screen = nor("totals", &with_totals(&[], &[]), &[]);
    is_silent(&screen);
    says(&screen, "table.csv  70 rows, 4 columns");
    says(&screen, "One row per shop per day: 6 shops, 10 days, 100.0% full.");
    // A grand total directly below a total has no rows of its own.
    let screen = nor("grand_total", &(with_totals(&[], &[]) + ",Grand total,1,1.00\n"), &[]);
    is_silent(&screen);
}

#[test]
fn a_total_gives_the_numbers_of_a_deleted_row() {
    let screen = nor("total_rebuilds", &with_totals(&[(103, 4)], &[]), &[]);
    says(&screen, "Missing: 1 row");
    says(&screen, &format!("?  {}", sale(103, 4).trim_end()));
    // The header, 4 days of 7 rows, and the fifth day without the lost row.
    says(&screen, "Its numbers are what the total in line 35 has more than the rows above it.");
}

#[test]
fn a_total_gives_the_sum_of_two_deleted_rows() {
    let screen = nor("total_of_two", &with_totals(&[(103, 4), (105, 4)], &[]), &[]);
    says(&screen, "Missing: 2 rows");
    says(&screen, "?  2026-01-05,103,{?},{?}");
    let (one, two) = (sold(103, 4), sold(105, 4));
    let amount = format!("units {}, revenue {}", one.0 + two.0, money(one.1 + two.1));
    says(&screen, &format!("The total in line 34: the 2 rows missing above it have {amount}."));
}

#[test]
fn a_deleted_total_is_named() {
    let screen = nor("total_gone", &with_totals(&[], &[4]), &[]);
    says(&screen, "Missing: 1 row");
    let all: Vec<(usize, usize)> = (101..107).map(|shop| sold(shop, 4)).collect();
    let units: usize = all.iter().map(|sold| sold.0).sum();
    let revenue = money(all.iter().map(|sold| sold.1).sum());
    says(&screen, &format!("?  {{?}},{{?}},{units},{revenue}"));
    assert!(screen.contains("the rows from line 30 to 35 have no total."), "{screen}");
    assert!(screen.contains(&format!("units {units}, revenue {revenue}")), "{screen}");
}

/// Nobody can say which row it was: no grid is left, but a total is wrong.
#[test]
fn a_total_that_does_not_add_up() {
    let mut table = "item,price\n".to_owned();
    for block in 0..8 {
        let prices: Vec<usize> = (0..4).map(|at| sold(block, at).1).collect();
        for (at, price) in prices.iter().enumerate() {
            if (block, at) != (5, 2) {
                table += &format!("thing {},{}\n", 10 * block + at, money(*price));
            }
        }
        table += &format!("Total,{}\n", money(prices.iter().sum()));
    }
    let screen = nor("total_wrong", &table, &[]);
    says(&screen, "Missing: 1 row");
    says(&screen, &format!("?  {{?}},{}", money(sold(5, 2).1)));
    assert!(
        screen.contains("the total in line 30 is not the sum of the 3 rows above it."),
        "{screen}"
    );
    assert!(screen.contains("7 of 8 totals are right."), "{screen}");
}

#[test]
fn running_numbers() {
    let gone = [10, 41, 58, 66, 71];
    let table = |gone: &[usize]| {
        let rows = (1..121).filter(|id| !gone.contains(id));
        let rows = rows.map(|id| format!("{id},{}\n", sold(id, 1).1));
        "id,amount\n".to_owned() + &rows.collect::<String>()
    };
    let screen = nor("running_numbers", &table(&gone), &[]);
    let code = code(&screen);
    says(&screen, &format!("Unusual: id skips 5 numbers: 10, 41, 58, 66, 71 [{code}]"));
    says(&screen, "Nothing missing that nor can prove.");
    assert!(!nor("all_numbers", &table(&[]), &[]).contains("Unusual"));
}

// The command.

#[test]
fn as_plain_lines() {
    let table = sales(6, 30, |shop, day| (shop, day) != (103, 10));
    let screen = nor("plain_lines", &table, &["--lines"]);
    let first = screen.lines().next().unwrap();
    assert!(first.starts_with("table.csv  180 lines"), "{first}");
    assert!(!screen.contains("One row per"), "{screen}");
}

/// Without names in the first line it is no table.
#[test]
fn without_a_header() {
    let table = sales(6, 30, |_, _| true);
    let (_, rows) = table.split_once('\n').unwrap();
    let screen = nor("no_header", rows, &[]);
    assert!(screen.starts_with("table.csv  180 lines"), "{screen}");
}

#[test]
fn a_report_can_be_explained_and_ignored() {
    let holes = [(103, 10), (105, 20), (105, 21)];
    let table = sales(6, 30, |shop, day| !holes.contains(&(shop, day)));
    let screen = nor("explained", &table, &[]);
    let code = code(&screen);

    let why = nor("explained_why", &table, &["--why", code]);
    let title = "One row per shop per day: 6 shops, 30 days, 98.3% full.";
    assert!(why.starts_with(&format!("{code}  {title}\n")), "{why}");
    says(&why, "Found by            shop, date");
    says(&why, "Held                177 of 180 times");
    says(&why, "Cannot be known     units, revenue");
    says(&why, "shop 103, 2026-01-11");
    says(&why, "shop 105, 2026-01-21 to 2026-01-22   (2 rows)");
    says(&why, &format!("If this is a false report: nor table.csv --ignore {code}"));

    let dir = Folder::new("explained_ignored");
    dir.put("table.csv", &table);
    let (exit, out, err) = dir.nor(&["table.csv", "--ignore", code]);
    assert_eq!((exit, &err[..]), (0, ""));
    assert!(!out.contains("Missing"), "{out}");
    says(&out, &format!("Ignored: {code} (3 rows)"));
    // The code is made of the names of the columns, so it holds while the table grows.
    let larger = sales(9, 60, |shop, day| (shop, day) != (107, 50));
    assert_eq!(self::code(&nor("explained_later", &larger, &[])), code);
}

#[test]
fn exit_codes() {
    let dir = Folder::new("table_exit_codes");
    dir.put("whole.csv", sales(6, 30, |_, _| true));
    dir.put("hole.csv", sales(6, 30, |shop, day| (shop, day) != (103, 10)));
    for args in [&["hole.csv"][..], &["hole.csv", "--json"]] {
        assert_eq!(dir.nor(args).0, 1, "{args:?}");
    }
    for args in [&["whole.csv"][..], &["whole.csv", "--json"], &["hole.csv", "--audit"]] {
        assert_eq!(dir.nor(args).0, 0, "{args:?}");
    }
}

/// The screen counts what the audit marks, and never gives a shop's first and last row away.
#[test]
fn the_audit_of_a_table() {
    let table = sales(6, 30, |_, _| true);
    let screen = nor("table_audit", &table, &[]);
    says(&screen, "notice    93%    168 rows  nor would know it was gone, not all it said");
    says(
        &screen,
        "vanish     7%     12 rows  nor would never know: the first and the last row of each shop",
    );
    says(&screen, "If every row of one day were deleted, nor would notice 93% (28 of 30 tried)");
    says(&screen, "If every row of one shop were deleted, nor would notice 0% (0 of 6 tried)");
    let marks = nor("table_audit_marks", &table, &["--audit"]);
    let count = |word: &str| marks.lines().filter(|line| line.starts_with(word)).count();
    // The header can vanish too.
    assert_eq!((count("notice"), count("vanish"), count("rebuild")), (168, 13, 0), "{marks}");
}
