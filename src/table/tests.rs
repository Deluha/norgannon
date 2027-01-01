//! A promise about a row is kept: each promised row is deleted from made-up tables that stand close
//! to every limit, and everything is worked out anew.

extern crate std;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use std::{eprintln, println};

use super::*;

/// The steps are those of SplitMix64.
struct Random(u64);

impl Random {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = crate::hash::mix(self.0);
        self.0 % n
    }

    fn one_in(&mut self, n: u64) -> bool {
        self.below(n) == 0
    }
}

/// A few keys and a few steps, with holes, copies, totals, odd rows and other columns that could be
/// keys or steps as well.
fn table(seed: u64) -> String {
    let mut random = Random(seed);
    let keys = 3 + random.below(8);
    let most = if random.one_in(3) { 60 } else { 15 };
    let steps = 5 + random.below(most);
    let form = random.below(6);
    let holes = [0, 30, 15, 9, 6][random.below(5) as usize];
    let pairs = random.one_in(4);
    let has_totals = random.one_in(3);
    let has_odd = random.one_in(4);
    let by_key = random.one_in(3) && !has_totals;
    let separator = [",", ";", "\t"][random.below(3) as usize];
    let is_bad_day = |day: u64| day == steps / 2;
    let bad_day = random.one_in(3);
    let closed = random.one_in(4);
    let step_text = |day: u64| match form {
        0 | 1 => {
            let (year, month, date) = crate::time::date(20_000 + day as i64);
            format!("{year}-{month:02}-{date:02}")
        }
        2 => format!("{}-{:02}", 2020 + day / 12, day % 12 + 1),
        3 => format!("{}", 1950 + day),
        4 => format!("{}", 100 + 10 * day),
        _ => format!("2026-01-{:02} {:02}:00", 1 + day / 24, day % 24),
    };
    let starts: Vec<u64> =
        (0..keys).map(|_| if random.one_in(5) { random.below(steps) } else { 0 }).collect();
    let mut cells: Vec<(u64, u64)> =
        (0..steps).flat_map(|day| (0..keys).map(move |key| (key, day))).collect();
    if by_key {
        cells.sort();
    }
    // The department is a second key column, or not there at all.
    let row = |cells: [&str; 5]| {
        let kept = cells.iter().enumerate().filter(|(at, _)| pairs || *at != 2);
        kept.map(|(_, cell)| *cell).collect::<Vec<&str>>().join(separator)
    };
    let price = |cents: u64| format!("{}.{:02}", cents / 100, cents % 100);
    let mut out = row(["when", "shop", "dept", "units", "price"]) + "\n";
    let mut block = Vec::new();
    let mut previous = cells[0];
    let mut number = 0;
    for &(key, day) in &cells {
        if has_totals && day != previous.1 && !block.is_empty() {
            let (units, cents) = block
                .drain(..)
                .fold((0, 0), |sum: (u64, u64), x: (u64, u64)| (sum.0 + x.0, sum.1 + x.1));
            let units = format!("{units}");
            out += &row([&step_text(previous.1), "Total", "", &units, &price(cents)]);
            out += "\n";
        }
        previous = (key, day);
        let sunday = closed && (day + 4) % 7 == 0;
        let is_gone = (holes > 0 && random.one_in(holes))
            || (bad_day && is_bad_day(day) && !random.one_in(3))
            || sunday;
        let sells = (random.below(50), random.below(9000));
        if is_gone && !(has_totals && random.one_in(3)) {
            if has_totals && random.one_in(2) {
                block.push(sells);
            }
            continue;
        }
        if day < starts[key as usize] || is_gone {
            continue;
        }
        let (shop, dept) = if pairs { (key / 2, key % 2) } else { (key, key) };
        number += 1;
        let quote = if number % 97 == 5 { "\"" } else { "" };
        block.push(sells);
        let shop = format!("{quote}shop {shop}{quote}");
        let (dept, units) = (format!("{}", 40 + dept), format!("{}", sells.0));
        let line = row([&step_text(day), &shop, &dept, &units, &price(sells.1)]);
        out += &line;
        out += if has_odd && number % 101 == 50 { ",;\t1\n" } else { "\n" };
        if random.one_in(150) {
            out += &(line + "\n");
            block.push(sells);
        }
    }
    out
}

fn look(file: &str) -> Option<Sheet> {
    let lines = file.lines().count() as u32;
    examine(file.as_bytes(), lines, &[], &|_| {}, Seed(0))
}

/// Is a row with these cells called missing? `is_whole` asks for every cell.
fn names(sheet: &Sheet, cells: &[String], is_whole: bool) -> bool {
    let is = |entry: &tell::Entry, at: usize| {
        entry.cells[at].as_ref().map(|cell| cell[1] == cells[at].as_bytes())
    };
    let missing = sheet.findings.iter().filter(|finding| finding.is_missing);
    missing.into_iter().any(|finding| {
        finding.entries.iter().any(|entry| {
            let claims: Vec<Option<bool>> = (0..cells.len()).map(|at| is(entry, at)).collect();
            if is_whole {
                return claims.iter().all(|claim| *claim == Some(true));
            }
            let is_right = |at: &usize| claims[*at] == Some(true);
            match finding.by.is_empty() {
                true => {
                    claims.iter().flatten().all(|is| *is) && claims.iter().flatten().count() > 0
                }
                false => finding.by.iter().all(is_right),
            }
        })
    })
}

/// Deletes each promised row, and each promised group. Says how many were tried, and which broke.
fn try_all(file: &str) -> ([u64; 3], Vec<String>) {
    let Some(sheet) = look(file) else { return ([0; 3], Vec::new()) };
    let lines: Vec<&str> = file.lines().collect();
    let separator = sheet.shape.separator;
    let without = |gone: &[u32]| {
        let kept = lines.iter().zip(0u32..).filter(|(_, at)| !gone.contains(at));
        look(&kept.map(|(line, _)| format!("{line}\n")).collect::<String>())
    };
    let cells = |line: &str| -> Vec<String> {
        let mut cells = Vec::new();
        read::Reader::new(line.as_bytes(), separator).next(&mut cells);
        cells.iter().map(|cell| String::from_utf8_lossy(&cell.text).into_owned()).collect()
    };
    let (mut tried, mut broken) = ([0; 3], Vec::new());
    for (at, promise) in sheet.promises.iter().enumerate() {
        if *promise == Promise::Vanish {
            continue;
        }
        tried[usize::from(*promise == Promise::Rebuild)] += 1;
        let after = without(&[at as u32]);
        let is_whole = *promise == Promise::Rebuild;
        if !after.is_some_and(|after| names(&after, &cells(lines[at]), is_whole)) {
            broken.push(format!("line {}: {promise:?} {}", at + 1, lines[at]));
        }
    }
    for group in sheet.groupings.iter().flat_map(|group| &group.tried).filter(|x| x.noticed) {
        tried[2] += 1;
        let after = without(&group.lines);
        let is_named = |after: Sheet| {
            group.lines.iter().any(|&line| names(&after, &cells(lines[line as usize]), false))
        };
        if !after.is_some_and(is_named) {
            broken.push(format!("group {:?}", group.lines));
        }
    }
    (tried, broken)
}

#[test]
fn a_promise_about_a_row_is_kept() {
    let number = |name: &str| std::env::var(name).ok().and_then(|text| text.parse().ok());
    let (from, count) = (number("FROM").unwrap_or(0), number("TABLES").unwrap_or(150u64));
    let (mut all, mut rows, mut grids, mut bad) = ([0; 3], 0, 0, 0);
    // Four threads, each with every fourth table.
    let work = |nth: u64| {
        let seeds = (from..from + count).filter(move |seed| seed % 4 == nth);
        seeds
            .map(|seed| (seed, table(seed)))
            .map(|(seed, file)| {
                let (tried, broken) = try_all(&file);
                (seed, file, tried, broken)
            })
            .collect::<Vec<_>>()
    };
    let done: Vec<_> = std::thread::scope(|scope| {
        let work = &work;
        let threads: Vec<_> = (0..4).map(|nth| scope.spawn(move || work(nth))).collect();
        threads.into_iter().flat_map(|thread| thread.join().unwrap()).collect()
    });
    for (seed, file, tried, broken) in done {
        (0..3).for_each(|at| all[at] += tried[at]);
        rows += file.lines().count();
        grids += u64::from(look(&file).is_some_and(|sheet| sheet.shape.grid.is_some()));
        if !broken.is_empty() {
            bad += broken.len();
            if count == 1 {
                println!("{file}");
            }
            eprintln!("table {seed}: {} broken, such as {}", broken.len(), broken[0]);
        }
    }
    println!(
        "{count} tables, {grids} with a grid, {rows} lines; {all:?} notice, rebuild, groups; {bad} broken"
    );
    assert!(all.iter().all(|&tried| tried > 0) && bad == 0);
}

/// Tables in which a promise was once broken. Each was found by somebody who tried to break one.
#[test]
fn promises_that_were_broken_once() {
    let day = |day: u64| format!("2026-06-{:02}", 1 + day);
    let mut all: Vec<(&str, String)> = Vec::new();

    // A total for every four days. The rows above it share neither the day nor the shop.
    let mut weekly = String::from("date,shop,n\n");
    let mut sum = 0;
    for at in 0..28 {
        for (nth, shop) in ["a", "b", "c"].iter().enumerate() {
            let n = 10 + (at * 7 + nth as u64 * 5) % 23;
            sum += n;
            weekly += &format!("{},{shop},{n}\n", day(at));
        }
        if at % 4 == 3 {
            weekly += &format!("{},Total,{}\n", day(at), core::mem::take(&mut sum));
        }
    }
    all.push(("weekly", weekly));

    // Shop c has two holes in twelve days. Without its first row it has one in ten, so it is judged.
    let mut edge = String::from("shop,date,n\n");
    for shop in ["a", "b", "c", "d", "e", "f", "g"] {
        let days = (0..12).filter(|at| shop != "c" || ![1, 6].contains(at));
        let rows: Vec<(u64, u64)> = days.map(|at| (at, 30 + at * 13 % 29)).collect();
        rows.iter().for_each(|(at, n)| edge += &format!("{shop},{},{n}\n", day(*at)));
        edge += &format!("{shop},Total,{}\n", rows.iter().map(|row| row.1).sum::<u64>());
    }
    all.push(("edge", edge));

    // A year may be demanded by the rhythm, and a number may not.
    let mut years = String::from("shop,year,wave\n");
    for year in 0..12 {
        for shop in ["a", "b", "c", "d"] {
            if year != 5 || ["c", "d"].contains(&shop) {
                years += &format!("{shop},{},{}\n", 2000 + year, 1 + year);
            }
        }
    }
    all.push(("years", years));

    // A sale, and its refund below it.
    let mut refund = String::from("item,amount\n");
    for block in 0..8 {
        let amounts = [20 + block, -20 - block, 31 + 2 * block];
        for (nth, amount) in amounts.iter().enumerate() {
            refund += &format!("thing {block}{nth},{amount}\n");
        }
        refund += &format!("Total,{}\n", amounts.iter().sum::<i64>());
    }
    all.push(("refund", refund));

    // Two dates that are nearly always the same distance apart. Shops d and e are just not judged.
    let mut ships = String::from("shop,ordered,shipped\n");
    for shop in ["a", "b", "c", "d", "e"] {
        for at in 0..28u64 {
            let is_gone = ["d", "e"].contains(&shop) && [5, 11, 17].contains(&at);
            let late = if shop == "a" && at >= 26 { 53 - at } else { at };
            if !is_gone {
                ships += &format!("{shop},{},{}\n", day(at), day(late + 2));
            }
        }
    }
    all.push(("ships", ships));

    // The same, but too long to be made here.
    macro_rules! files {
        ($($name:literal)*) => {
            $(all.push(($name, include_str!(concat!("../../tests/tables/", $name)).into()));)*
        };
    }
    files!("quarters.csv" "wrong-quarter.csv" "no-total.csv" "half-the-shops.csv");
    files!("odd-rows.csv" "opens-late.csv" "code-and-name.csv");

    for (name, file) in all {
        let (tried, broken) = try_all(&file);
        assert!(broken.is_empty(), "{name}: {broken:?}");
        // Where another grid is as good, nothing at all can be promised.
        let has_rival = ["ships", "half-the-shops.csv", "odd-rows.csv"].contains(&name);
        assert!(has_rival || tried.iter().sum::<u64>() > 0, "{name}: nothing is promised");
    }
}
