//! The laws of docs/code.md section 7, on made-up input. Laws 1 and 5 need the scorer's judge and
//! its logs, so they are in score/src/laws.rs.

use std::collections::BTreeSet;
use std::fs;
use std::iter::once;
use std::path::PathBuf;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use norgannon::{Findings, Good, Look, Options, examine, examine_with_seed, printable, records};
use proptest::prelude::*;

const LOOK: Look = Look { name: "log", again: "nor log", width: None, colour: false };

/// All that nor says about a file. The seed changes the order in which equal things are stored.
fn said(file: &[u8], seed: u64) -> String {
    let found = examine_with_seed(file, &Options::default(), seed).unwrap();
    found.screen(&LOOK) + &found.json("log", true)
}

/// One step of a job that is written into a log: which job, which step, which user.
fn steps() -> impl Strategy<Value = Vec<(u8, u8, u8)>> {
    prop::collection::vec((0..40u8, 0..12u8, 0..7u8), 1..300)
}

fn log(steps: &[(u8, u8, u8)], rounds: usize) -> String {
    const USERS: [&str; 7] = ["ann", "ben", "cid", "dan", "eve", "fay", "gus"];
    let mut out = String::new();
    // Few habits hold in random steps, so most lines belong to jobs that do the same each time.
    for round in 0..rounds {
        for step in ["started", "loaded", "stored", "finished"] {
            let (job, step, user) = match steps[(7 * round + step.len()) % steps.len()] {
                (job, 11, user) => (usize::from(job), "failed", user),
                (_, _, user) => (100 + round, step, user),
            };
            let user = USERS[usize::from(user)];
            out += &format!("job-{} {step} for {user}\n", 500 + job);
        }
    }
    for (job, step, user) in steps {
        out += &format!(
            "job-{} step {step} by {}\n",
            500 + u32::from(*job),
            USERS[usize::from(*user)]
        );
    }
    out
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 60, failure_persistence: None, ..<_>::default() })]

    /// Law 3: the order in which equal things are stored never changes the output.
    #[test]
    fn stored_in_any_order(steps in steps(), rounds in 0..90usize, seed in any::<u64>()) {
        let file = log(&steps, rounds);
        prop_assert_eq!(said(file.as_bytes(), 0), said(file.as_bytes(), seed));
    }

    #[test]
    fn tables_stored_in_any_order(table in tables(), seed in any::<u64>()) {
        let file = table.written();
        prop_assert_eq!(said(&file, 0), said(&file, seed));
    }
}

/// A table with holes, whose names and cells are hostile.
#[derive(Clone, Debug)]
struct Sheet {
    separator: u8,
    /// How the steps are written, and how many there are.
    form: u8,
    steps: usize,
    keys: usize,
    /// Pieces in the names of the columns and of the keys, and in the cells of the last column.
    names: [usize; 5],
    key: [usize; 4],
    cells: [usize; 4],
    /// Two key columns instead of one, rows of totals, and running numbers.
    has: [bool; 3],
    /// Cells of the grid that are lost, and rows with an odd piece in a column, or after the last.
    holes: Vec<(usize, usize)>,
    odd: Vec<(usize, usize, usize)>,
}

fn tables() -> impl Strategy<Value = Sheet> {
    let size = (prop::sample::select(vec![b',', b';', b'\t']), 0..6u8, 5..30usize, 2..9usize);
    let names = (
        prop::array::uniform5(pieces()),
        prop::array::uniform4(pieces()),
        prop::array::uniform4(pieces()),
        prop::array::uniform3(any::<bool>()),
    );
    let holes = prop::collection::vec((0..30usize, 0..9usize), 0..12);
    let odd = prop::collection::vec((100..300usize, 0..7usize, pieces()), 0..3);
    (size, names, holes, odd).prop_map(|(size, names, holes, odd)| {
        let (separator, form, steps, keys) = size;
        let (names, key, cells, has) = names;
        Sheet { separator, form, steps, keys, names, key, cells, has, holes, odd }
    })
}

/// A cell in quotes, whatever it holds.
fn in_quotes(cell: &[u8]) -> Vec<u8> {
    let inner = cell.iter().flat_map(|&byte| [byte].repeat(if byte == b'"' { 2 } else { 1 }));
    once(b'"').chain(inner).chain(once(b'"')).collect()
}

impl Sheet {
    fn step(&self, at: usize) -> String {
        match self.form {
            0 | 1 => format!("2026-01-{:02}", 1 + at),
            2 => format!("{:04}-{:02}", 9997 + at / 12, 1 + at % 12),
            3 => format!("{}", 1990 + at),
            4 => format!("{}", 999_999_999_999_000 - 500 + 25 * at),
            _ => format!("0001-01-{:02}T{:02}:00:00.5+14:59", 1 + at / 24, at % 24),
        }
    }

    /// The header and the rows. Rows are sorted by step, or by key if there are many keys.
    fn written(&self) -> Vec<u8> {
        let [has_pairs, has_totals, has_numbers] = self.has;
        // A name with a letter in front is never a number or a date.
        let name = |at: usize| in_quotes(&[b"n ", &piece(self.names[at])[..]].concat());
        // A cell of more than 60 bytes is no key.
        let key = |key: usize| {
            let piece = piece(self.key[key % 4]);
            let end = piece.len().min(40);
            in_quotes(&[&piece[..end], format!(" {key}").as_bytes()].concat())
        };
        let mut rows = vec![(0..5).map(name).collect::<Vec<_>>()];
        let mut sum = 0;
        for at in 0..self.steps {
            for id in 0..self.keys {
                let units = scrambled(100 * at + id) % 50;
                let (one, two) = if has_pairs { (id / 2, id % 2) } else { (id, id) };
                sum += units;
                if self.holes.contains(&(at, id)) {
                    continue;
                }
                let number = if has_numbers { rows.len() } else { units };
                rows.push(vec![
                    self.step(at).into_bytes(),
                    key(one),
                    format!("{two}").into_bytes(),
                    format!("{units}").into_bytes(),
                    match id % 5 {
                        4 => format!("{number}").into_bytes(),
                        _ if has_numbers => format!("{number}").into_bytes(),
                        nth => in_quotes(&piece(self.cells[nth])),
                    },
                ]);
            }
            if has_totals {
                let total = format!("{}", core::mem::take(&mut sum)).into_bytes();
                rows.push(vec![
                    self.step(at).into_bytes(),
                    b"Total".to_vec(),
                    Vec::new(),
                    total,
                    Vec::new(),
                ]);
            }
        }
        for &(row, column, with) in &self.odd {
            let count = rows.len();
            // Without quotes: what follows may not be read at all.
            match rows[1 + row % (count - 1)].get_mut(column) {
                Some(cell) => *cell = piece(with),
                None => rows[1 + row % (count - 1)].push(piece(with)),
            }
        }
        let mut file: Vec<u8> = Vec::new();
        for row in rows {
            file.extend(row.join(&self.separator));
            file.push(b'\n');
        }
        // A file with a zero byte near the start is refused.
        file.retain(|&byte| byte != 0);
        file
    }
}

/// The same on real logs, which have reports of every sort.
#[test]
fn real_logs_stored_in_any_order() {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("score/files");
    let mut tried = 0;
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|end| end == "log") {
            let file = fs::read(&path).unwrap();
            let expected = said(&file, 0);
            for seed in 1..6 {
                assert!(said(&file, seed) == expected, "{} with seed {seed}", path.display());
            }
            tried += 1;
        }
    }
    assert_eq!(tried, 16);
    let sales = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/sales.csv");
    let sales = fs::read(sales).unwrap();
    assert_eq!(said(&sales, 0), said(&sales, 1));
}

// Law 4: our CSV reader agrees with the csv crate.

/// Text made of little but what matters to a reader.
fn csv_text() -> impl Strategy<Value = Vec<u8>> {
    let pieces: [&[u8]; 14] = [
        b"\"", b"\"", b"\"\"", b",", b",", b";", b"\t", b"\r", b"\n", b"\n", b"\r\n", b"a", b" ",
        b"\xff1",
    ];
    let piece = prop::sample::select(pieces.to_vec());
    prop::collection::vec(piece, 0..60).prop_map(|pieces| pieces.concat())
}

fn agrees_with_the_csv_crate(text: &[u8], separator: u8) {
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(separator)
        .has_headers(false)
        .flexible(true)
        .from_reader(text);
    let mut record = csv::ByteRecord::new();
    let mut ours = records(text, separator).into_iter();
    let is_end = |byte: &u8| matches!(byte, b'\r' | b'\n');
    while reader.read_byte_record(&mut record).unwrap() {
        let (start, end, cells) = ours.next().expect("we have fewer records");
        // For the crate a record begins where the one before it ended, so blank lines may stand
        // before its first cell, and so may the \n of a \r\n. No cell begins with either.
        let from = record.position().unwrap().byte() as usize;
        let blank = text[from..].iter().take_while(|byte| is_end(byte)).count();
        assert_eq!(start, from + blank, "where a record starts");
        // It ends behind the line end, or between \r and \n. We end before the line end.
        let to = reader.position().byte() as usize;
        let line_end = &text[end..to];
        let is_right = match line_end {
            [] => end == text.len(),
            line_end => matches!(line_end, b"\r" | b"\n" | b"\r\n"),
        };
        assert!(is_right, "a record ends at {end}, and for the crate at {to}");
        assert_eq!(cells, record.iter().map(<[u8]>::to_vec).collect::<Vec<_>>());
    }
    assert!(ours.next().is_none(), "we have more records");
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 4000, failure_persistence: None, ..<_>::default() })]

    #[test]
    fn the_csv_crate_reads_the_same(
        text in csv_text(),
        separator in prop::sample::select(vec![b',', b';', b'\t']),
    ) {
        agrees_with_the_csv_crate(&text, separator);
    }
}

/// Every text of up to seven of these bytes.
#[test]
fn the_csv_crate_reads_every_short_text_the_same() {
    let bytes = *b"\",\r\na";
    for length in 0..8 {
        for number in 0..bytes.len().pow(length) {
            let byte = |at: u32| bytes[number / bytes.len().pow(at) % bytes.len()];
            agrees_with_the_csv_crate(&(0..length).map(byte).collect::<Vec<u8>>(), b',');
        }
    }
}

// Law 2: no input makes nor crash, hang or print a raw control character.

/// The name of the file is as hostile as its text.
const NAME: &str = "a\u{1b}[2J\u{202e}\n\"b\\.log";

const HOSTILE: Look = Look { name: NAME, again: NAME, width: None, colour: false };

/// What may never reach a terminal. The list of src/text.rs once more, on purpose: if one of the
/// two loses an entry, this test fails.
fn is_hostile(c: char) -> bool {
    const RANGES: [(u32, u32); 19] = [
        (0x00, 0x1f),
        (0x7f, 0x9f),
        (0xad, 0xad),
        (0x34f, 0x34f),
        (0x61c, 0x61c),
        (0x115f, 0x1160),
        (0x17b4, 0x17b5),
        (0x180b, 0x180f),
        (0x200b, 0x200f),
        (0x2028, 0x202e),
        (0x2060, 0x206f),
        (0x3164, 0x3164),
        (0xfe00, 0xfe0d),
        (0xfeff, 0xfeff),
        (0xffa0, 0xffa0),
        (0xfff0, 0xfffb),
        (0x1bca0, 0x1bca3),
        (0x1d173, 0x1d17a),
        (0xe0000, 0xe0fff),
    ];
    RANGES.iter().any(|&(first, last)| (first..=last).contains(&u32::from(c)))
}

fn assert_clean(what: &str, text: &str) {
    let bad = text.char_indices().find(|&(_, c)| is_hostile(c) && c != '\n' && c != '\t');
    assert!(bad.is_none(), "{what} prints {bad:?}");
}

/// The screen and the evidence. Nothing else here knows how they are called.
fn screen(found: &Findings, width: Option<usize>) -> String {
    found.screen(&Look { width, ..HOSTILE })
}

fn why(found: &Findings, code: &str) -> Option<String> {
    found.why(code, &HOSTILE)
}

/// The text after `"code":` each time. Inside a text of the file the quotes would be escaped.
fn codes(json: &str) -> BTreeSet<&str> {
    let after = json.split(r#""code":""#).skip(1);
    after.filter_map(|rest| rest.split('"').next()).collect()
}

/// Has nor say all it can about a file, and checks every character of it. Gives the screen.
fn say_everything(file: &[u8]) -> String {
    assert_clean("printable", &printable(file));
    // A name must never begin a line of its own: it could pass for something that nor says.
    assert!(!printable(NAME.as_bytes()).contains('\n'), "the name breaks the line");
    let found = match examine(file, &Options::default()) {
        Ok(found) => found,
        Err(problem) => {
            let message = problem.message(NAME);
            assert_clean("the message", &message);
            assert!(!message.trim_end().contains('\n'), "the message has several lines: {message}");
            return message;
        }
    };
    let (shown, marked) = say_all_but_why(&found);
    let codes = codes(&marked);
    for code in &codes {
        if let Some(why) = why(&found, code) {
            assert_clean("why", &why);
        }
    }

    // Once more without some of the reports.
    let ignore: Vec<&str> = codes.iter().copied().step_by(2).chain([NAME]).collect();
    let options = Options { ignore: &ignore, ..Options::default() };
    let found = examine(file, &options).unwrap();
    say_all_but_why(&found);
    for code in ignore {
        assert!(why(&found, code).is_none(), "{code} was to be left out");
        found.ignored(code);
    }

    compare_everything(file);
    shown
}

/// Compares a file with itself, and with its halves, which share little.
fn compare_everything(file: &[u8]) {
    let half = file.len() / 2;
    let half = file[half..].iter().position(|&byte| byte == b'\n').map_or(0, |end| half + end + 1);
    let (first, second) = file.split_at(half);
    for (bad, good) in [(first, [file, file]), (file, [first, second]), (second, [first, file])] {
        let good = good.map(|bytes| Good { name: NAME, bytes });
        match examine(bad, &Options { like: &good, ..Options::default() }) {
            Ok(found) => {
                let (_, json) = say_all_but_why(&found);
                let codes = codes(&json);
                let all: Vec<String> = codes.iter().filter_map(|code| why(&found, code)).collect();
                all.iter().for_each(|why| assert_clean("why", why));
            }
            Err(problem) => assert_clean("the message", &problem.message(NAME)),
        }
    }
}

/// The screen, and the JSON with marks.
fn say_all_but_why(found: &Findings) -> (String, String) {
    assert_clean("the narrow screen", &screen(found, Some(40)));
    let shown = screen(found, None);
    assert_clean("the screen", &shown);
    let first = shown.lines().next().unwrap_or_default();
    assert!(first.contains("b\\.log"), "the name breaks the first line: {first}");
    assert_clean("the marks", &found.marks(&HOSTILE));
    for marks in [false, true] {
        let json = found.json(NAME, marks);
        // Newlines and tabs are escaped here too.
        let bad = json.char_indices().find(|&(_, c)| is_hostile(c));
        assert!(bad.is_none(), "the JSON prints {bad:?}");
        let end = after_json(json.as_bytes(), 0);
        assert!(end == Ok(json.len()), "the JSON is broken at byte {end:?}");
    }
    found.missing();
    (shown, found.json(NAME, true))
}

/// The place after the JSON value that begins here, or the place where it is broken.
fn after_json(json: &[u8], at: usize) -> Result<usize, usize> {
    let expect = |at: usize, byte: u8| (json.get(at) == Some(&byte)).then_some(at + 1).ok_or(at);
    let digits = |from: usize| {
        let count = json[from..].iter().take_while(|byte| byte.is_ascii_digit()).count();
        if count > 0 { Ok(from + count) } else { Err(from) }
    };
    match json.get(at).ok_or(at)? {
        b'{' | b'[' => {
            // `{` and `}` are as far apart as `[` and `]`.
            let (is_object, close) = (json[at] == b'{', json[at] + 2);
            let mut at = at + 1;
            if json.get(at) == Some(&close) {
                return Ok(at + 1);
            }
            loop {
                if is_object {
                    expect(at, b'"')?;
                    at = expect(after_json(json, at)?, b':')?;
                }
                at = after_json(json, at)?;
                if json.get(at) == Some(&close) {
                    return Ok(at + 1);
                }
                at = expect(at, b',')?;
            }
        }
        b'"' => {
            let mut at = at + 1;
            loop {
                match json.get(at).ok_or(at)? {
                    b'"' => return Ok(at + 1),
                    b'\\' if json.get(at + 1) == Some(&b'u') => {
                        let four = json.get(at + 2..at + 6).ok_or(at)?;
                        if !four.iter().all(u8::is_ascii_hexdigit) {
                            return Err(at);
                        }
                        at += 6;
                    }
                    b'\\' => {
                        let known = json.get(at + 1).is_some_and(|c| b"\"\\/bfnrt".contains(c));
                        at = if known { at + 2 } else { return Err(at) };
                    }
                    0..=0x1f => return Err(at),
                    _ => at += 1,
                }
            }
        }
        b'-' | b'0'..=b'9' => {
            let first = at + usize::from(json[at] == b'-');
            let end = digits(first)?;
            // nor prints whole numbers only, and JSON wants no zeros before them.
            if json[first] == b'0' && end > first + 1 { Err(at) } else { Ok(end) }
        }
        _ => {
            let words = [&b"true"[..], b"false", b"null"];
            let word = words.iter().find(|word| json[at..].starts_with(word));
            word.map(|word| at + word.len()).ok_or(at)
        }
    }
}

#[test]
fn the_json_checker_knows_json() {
    let is_json = |text: &str| after_json(text.as_bytes(), 0) == Ok(text.len());
    for good in ["{}", "[]", r#"{"a":[1,-20,{"b":null}],"c":"\u00e9\"é"}"#, "0", "true"] {
        assert!(is_json(good), "{good}");
    }
    for bad in [
        "",
        "{",
        "[1",
        "[1,]",
        "{1:2}",
        r#"{"a"}"#,
        r#"{"a":1,}"#,
        "01",
        "-",
        "nul",
        r#"""#,
        r#""\x""#,
        r#""\u12g4""#,
        "\"\n\"",
        "[1 2]",
        "{}}",
        "{]",
    ] {
        assert!(!is_json(bad), "{bad}");
    }
}

/// Every character there is, one after the other.
#[test]
fn all_of_unicode() {
    let all: String = ('\0'..=char::MAX).collect();
    assert_clean("printable", &printable(all.as_bytes()));
    let json = examine(b"a", &Options::default()).unwrap().json(&all, false);
    assert_eq!(json.chars().find(|&c| is_hostile(c)), None);
    assert_eq!(after_json(json.as_bytes(), 0), Ok(json.len()));
}

/// Everything that means something to this program or to a terminal.
const PIECES: &[&[u8]] = &[
    // Codes and characters that steer a terminal.
    b"\x1b[31m",
    b"\x1b[2J",
    b"\x1b]0;owned\x07",
    b"\x1b",
    b"\x1b[",
    b"\x9b1m",
    b"\x08\x08",
    b"\r",
    b"\r\r",
    b"\t",
    b"\t\t",
    b"\0",
    b"\x7f",
    b"\x0b\x0c",
    "\u{9b}2J".as_bytes(),
    "\u{85}".as_bytes(),
    // Bytes that are not UTF-8, cut short, or too long for what they mean.
    b"\xff\xfe",
    b"caf\xe9",
    b"\xe2\x82",
    b"\xc0\x8a",
    b"\xed\xa0\x80",
    b"\xf4\x90\x80\x80",
    // Characters that turn the text around or cannot be seen.
    "\u{202e}txt".as_bytes(),
    "\u{2066}a\u{2069}".as_bytes(),
    "\u{200b}".as_bytes(),
    "\u{feff}".as_bytes(),
    "\u{2028}".as_bytes(),
    "\u{ad}".as_bytes(),
    "\u{3164}".as_bytes(),
    "\u{e0041}".as_bytes(),
    "\u{1d173}".as_bytes(),
    "a\u{34f}b".as_bytes(),
    "\u{fffd}".as_bytes(),
    "\u{1f600}".as_bytes(),
    "\u{2714}\u{fe0f}".as_bytes(),
    // Times of many forms, at the ends of their ranges, and broken ones.
    b"2026-12-19 14:19:16.601",
    b"2026-12-19T14:19:16,601+14:00",
    b"2024-02-29 23:59:60",
    b"2026-02-29 00:00:00",
    b"2026-02-31T12:00:00Z",
    b"0000-01-01 00:00:00",
    b"0000-00-00 00:00:00",
    b"0000-02-29 00:00:00 +14:59",
    b"9999-12-31 23:59:59.999",
    b"9999-12-31 23:59:59 -14:59",
    b"2026-13-01 25:61:61",
    b"31/Dec/9999:23:59:59 +0000",
    b"[19/Dec/2026:14:19:16",
    b"Feb 29 23:59:60",
    b"Feb  9 01:02:03",
    b"Jan  1 00:00:00",
    b"Sat Dec 19 14:19:16 2026",
    b"99/12/31 23:59:59",
    b"I1231 23:59:59.999999",
    b"[1797689956.601]",
    b"4102444799.999",
    b"4102444799999",
    b"978307200",
    b"00:00",
    b"23:59",
    b"24:00:00",
    b"23:59:60.99999999999999999999999",
    // Numbers at and beyond what fits.
    b"0",
    b"-0",
    b"-1",
    b"007",
    b"-007",
    b"4294967295",
    b"4294967296",
    b"9223372036854775807",
    b"9223372036854775808",
    b"-9223372036854775808",
    b"-9223372036854775809",
    b"123456789012345678901234567890",
    b"0.5",
    b"-1.5",
    b"1e999",
    b"#1",
    b"#9223372036854775806",
    // What the screen itself prints, and quotes.
    b"{?}",
    b"{14:19:16..14:19:25}",
    b"?",
    b"[q7d2]",
    b"\"code\":\"",
    b"\\",
    b"\\x1b",
    b"{\"a\":[",
    b"100%",
    b"%s%n",
    // What is cut in special ways.
    b"blk_-12",
    b"rdd_2_1",
    b"0123abcd-0123-0123-0123-0123456789ab",
    b"10.4.3.44:80",
];

/// One of the pieces, or one of two long ones.
fn piece(at: usize) -> Vec<u8> {
    match at.checked_sub(PIECES.len()) {
        None => PIECES[at].to_vec(),
        Some(0) => b"long".repeat(1000),
        Some(_) => b"7 \x1bx,".repeat(500),
    }
}

fn pieces() -> std::ops::Range<usize> {
    0..PIECES.len() + 2
}

/// Lines of random pieces. A few of the lines come again and again.
fn random_lines() -> impl Strategy<Value = Vec<u8>> {
    let line = prop::collection::vec((pieces(), any::<bool>()), 0..7);
    let lines = prop::collection::vec(line, 1..12);
    let order = prop::collection::vec((0..12usize, 0..4u8), 1..120);
    let zeros_are_late = any::<bool>();
    (lines, order, zeros_are_late, any::<bool>()).prop_map(|(lines, order, late, ends)| {
        // A zero byte is only allowed further back than this.
        let mut file = if late { [&[b'x'; 9000][..], b"\n"].concat() } else { Vec::new() };
        for (at, end) in order {
            for &(at, space) in &lines[at % lines.len()] {
                file.extend(piece(at));
                file.extend(if space { &b" "[..] } else { b"" });
            }
            file.extend(if end == 0 { &b"\r\n"[..] } else { b"\n" });
        }
        if !ends {
            file.pop();
        }
        if !late {
            file.retain(|&byte| byte != 0);
        }
        file
    })
}

/// A log with strong habits, so that nor has much to say, made of hostile words.
#[derive(Clone, Debug)]
struct Habits {
    rounds: usize,
    /// How each line begins.
    time: u8,
    year: &'static str,
    /// The first running number. `None`: the lines have none.
    count: Option<i128>,
    /// Pieces beside the key, in the four steps, for the users and in the heartbeat.
    words: [usize; 10],
    /// The line, what happens to it, and a piece to do it with.
    odd: Vec<(usize, u8, usize)>,
}

fn habits() -> impl Strategy<Value = Habits> {
    let odd = prop::collection::vec((0..500usize, 0..10u8, pieces()), 0..14);
    let words = prop::array::uniform10(pieces());
    let year = prop::sample::select(vec!["0000", "2024", "9999"]);
    let starts = [0, 995, -60, u32::MAX as i128 - 60, i64::MAX as i128 - 60, i64::MIN as i128 - 60];
    let count = prop::option::of(prop::sample::select(starts.to_vec()));
    (20..110usize, 0..7u8, year, count, words, odd).prop_map(
        |(rounds, time, year, count, words, odd)| Habits { rounds, time, year, count, words, odd },
    )
}

/// The time in one of several forms. It begins ten minutes before the new year.
fn time(form: u8, year: &str, seconds: usize) -> String {
    let of_day = (85_800 + seconds) % 86_400;
    let (month, name, day) = if seconds < 600 { (12, "Dec", 31) } else { (1, "Jan", 1) };
    let clock = format!("{:02}:{:02}:{:02}", of_day / 3600, of_day / 60 % 60, of_day % 60);
    match form {
        0 => String::new(),
        1 => format!("{year}-{month:02}-{day:02} {clock}.007 "),
        2 => format!("{name} {day:2} {clock} "),
        3 => format!("{clock} "),
        4 => format!("{}.5 ", 4_102_444_000 + seconds),
        5 => format!("[{}] ", 978_307_200_000 + 1000 * seconds),
        _ => format!("{year}-{month:02}-{day:02}T{clock}+14:59\t"),
    }
}

fn hostile_log(habits: &Habits) -> Vec<u8> {
    let Habits { rounds, time: form, year, count, words, odd } = habits;
    let [key, steps @ .., ann, ben, cid, dan, beat] = words.map(piece);
    let mut out = Vec::new();
    let (mut seconds, mut count) = (0, *count);
    for at in 0..5 * rounds {
        let round = at / 5;
        let job = (500 + round).to_string().into_bytes();
        let user = [&ann, &ben, &cid, &dan][round * round % 7 % 4].clone();
        // Time, key, step, user, and what comes at the end.
        let mut parts = [
            time(*form, year, seconds).into_bytes(),
            [&key[..], &job].concat(),
            steps.get(at % 5).unwrap_or(&beat).clone(),
            user,
            Vec::new(),
        ];
        if at % 5 == 4 {
            // Between the jobs comes a line on a clock.
            (parts[1], parts[3]) = (Vec::new(), b"beat".to_vec());
        }
        seconds += 2;
        count = count.map(|count| count + 1);
        let mut copies = 1;
        for (_, what, with) in odd.iter().filter(|odd| odd.0 % (5 * rounds) == at) {
            match what {
                0..=4 => parts[usize::from(*what)] = piece(*with),
                // The line is lost. Most reports come from this.
                5 | 6 => copies = 0,
                7 => copies = 2,
                // The clock and the numbers jump.
                8 => seconds += 40 * with,
                _ => count = count.map(|count| count + (1 << (with % 70))),
            }
        }
        for _ in 0..copies {
            if let Some(count) = count {
                out.extend(format!("#{count} ").into_bytes());
            }
            let [time, key, step, user, end] = &parts;
            out.extend([time, &b"job "[..], key, b" ", step, b" for ", user, end, b"\n"].concat());
        }
    }
    // A file with a zero byte near the start is refused, and that is tried elsewhere.
    out.retain(|&byte| byte != 0);
    out
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 100, failure_persistence: None, ..<_>::default() })]

    #[test]
    fn random_bytes_do_no_harm(
        mut file in prop::collection::vec(any::<u8>(), 0..3000),
        zeros in any::<bool>(),
    ) {
        if !zeros {
            file.retain(|&byte| byte != 0);
        }
        say_everything(&file);
    }

    #[test]
    fn random_lines_do_no_harm(file in random_lines()) {
        say_everything(&file);
    }

    #[test]
    fn hostile_habits_do_no_harm(habits in habits()) {
        say_everything(&hostile_log(&habits));
    }

    #[test]
    fn hostile_tables_do_no_harm(table in tables()) {
        say_everything(&table.written());
    }

    /// The first record of a table decides much, so here each one is random.
    #[test]
    fn random_cells_do_no_harm(text in csv_text(), separator in 0..3usize, rows in 1..60usize) {
        let mark = [",", ";", "\t"][separator];
        let head = format!("day{mark}shop{mark}x\n");
        say_everything(&[head.as_bytes(), &[&text[..], b"\n"].concat().repeat(rows)].concat());
    }
}

/// The tests above would be worth little if nor had nothing to say about such files.
#[test]
fn reports_quote_hostile_text() {
    let words = [5, 3, 23, 16, 0, 22, 17, 19, 29, 2];
    let odd = vec![(103, 5, 0), (201, 5, 0), (204, 5, 0), (302, 5, 0)];
    let habits = Habits { rounds: 90, time: 1, year: "2024", count: None, words, odd };
    let shown = say_everything(&hostile_log(&habits));
    // In the key, which is a slot, and in the fixed words.
    for quoted in [r"\x9b1m520", r"\u{2066}a\u{2069}", r"\x1b]0;owned\x07", r"\xff\xfe"] {
        let is_missing = |line: &str| line.trim_start().starts_with('?') && line.contains(quoted);
        assert!(shown.lines().any(is_missing), "{quoted} is not in a missing line:\n{shown}");
    }
}

/// The same for a table: in the names of its columns, in its keys, and where a total says what a
/// cell must have been.
#[test]
fn reports_about_tables_quote_hostile_text() {
    let table = Sheet {
        separator: b';',
        form: 0,
        steps: 30,
        keys: 8,
        names: [0, 16, 2, 22, 23],
        key: [1, 22, 17, 24],
        cells: [3, 5, 8, 13],
        has: [false; 3],
        holes: vec![(10, 1), (12, 2), (12, 3), (14, 0), (20, 4)],
        odd: vec![(150, 6, 1)],
    };
    let shown = say_everything(&table.written());
    for quoted in [
        r"One row per n \xff\xfe per day: 8 n \xff\xfes, 30 days, ",
        r#"?  2026-01-11;"\u{202e}txt 1";{?}"#,
        r"Also: 2026-01-15, n \xff\xfe \x1b[2J 0",
        "1 row not read: wrong number of cells",
    ] {
        assert!(shown.contains(quoted), "{quoted} is not in the screen:\n{shown}");
    }
    // Enough of the made-up tables have a grid and holes to make the tests above worth it.
    let found = |table: &Sheet| said(&table.written(), 0).contains("\nMissing: ");
    assert!(found(&table));
    for (form, pairs, totals) in (0..6).flat_map(|form| [(form, false, true), (form, true, false)])
    {
        let table = Sheet { form, has: [pairs, totals, false], odd: Vec::new(), ..table.clone() };
        assert_eq!(found(&table), form != 4 || !pairs, "form {form}, {pairs}, {totals}");
    }
}

/// A beat is lost where the times of the other lines run backwards: the late one comes first. This
/// once made the place for the beat end before it began, and nor crashed.
#[test]
fn a_silence_where_times_run_backwards() {
    let mut file = String::new();
    let mut count = 0;
    let mut say = |second: usize, text: &str| {
        count += 1;
        let (minute, second) = (second / 60, second % 60);
        file += &format!("2026-12-19 14:{minute:02}:{second:02} #{count} {text}\n");
    };
    for beat in 1..60 {
        if beat == 30 {
            say(10 * beat + 9, "door opened");
            say(10 * beat - 9, "door closed");
        } else {
            say(10 * beat, "heartbeat ok");
        }
    }
    say_everything(file.as_bytes());
    assert_eq!(examine(file.as_bytes(), &Options::default()).unwrap().missing(), 1);
}

/// Fails if nor takes longer than this for one of the files below. A slow machine needs about a
/// second for most of them, in a debug build.
const LIMIT: Duration = Duration::from_secs(20);

fn says_all_in_time(file: Vec<u8>) {
    assert!((20_000..52_000).contains(&file.len()), "{} bytes", file.len());
    let (send, receive) = mpsc::channel();
    // A thread of its own, so that the test ends even if nor does not.
    thread::spawn(move || send.send(say_everything(&file)));
    match receive.recv_timeout(LIMIT) {
        Ok(_) => {}
        Err(mpsc::RecvTimeoutError::Timeout) => panic!("not done after {LIMIT:?}"),
        Err(mpsc::RecvTimeoutError::Disconnected) => panic!("nor crashed"),
    }
}

/// Numbers that look random and are the same on every run.
fn scrambled(number: usize) -> usize {
    (number as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29) as usize % 1_000_003
}

/// Values picked so that the table in which nor looks them up wants all of them in the same small part.
/// If it then looked for room in one cell after the other, twice the lines would take four times as
/// long. This knows how the table works: see `Texts` in src/kinds.rs.
#[test]
fn values_that_crowd_one_place() {
    let mix = |number: u64| {
        let mut x = number.wrapping_add(0x9e37_79b9_7f4a_7c15);
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        x ^ (x >> 31)
    };
    let crowds = |number: &u32| {
        let mut short = [0; 16];
        short[..8].copy_from_slice(number.to_string().as_bytes());
        short[15] = 8;
        let all = u128::from_le_bytes(short);
        (mix(mix(all as u64) ^ (all >> 64) as u64) >> 32) % (1 << 18) < 1 << 11
    };
    let time = |values: &mut dyn Iterator<Item = u32>| {
        let file: String = values.take(100_000).map(|number| format!("a {number}\n")).collect();
        let started = std::time::Instant::now();
        assert_eq!(examine(file.as_bytes(), &Options::default()).ok().unwrap().missing(), 0);
        started.elapsed()
    };
    // The step is a prime number, so these are as scattered as the others.
    let plain = time(&mut (10_000_000..).step_by(127));
    let crowded = time(&mut (10_000_000..).filter(crowds));
    assert!(crowded < 5 * plain, "{crowded:?} in place of {plain:?}");
}

/// Forty columns of numbers, each of which counts on from line to line.
/// Each number is in many of them, so every one seems to tie lines together.
#[test]
fn many_running_columns() {
    let line = |row: usize| {
        let columns = (0..40).map(|column| (1000 + column + row).to_string());
        columns.collect::<Vec<_>>().join(" ") + "\n"
    };
    says_all_in_time((0..120).map(line).collect::<String>().into_bytes());
}

/// As many columns as are tried, each of which could be a key or a step.
#[test]
fn many_columns_that_could_be_keys() {
    let names = (0..42).map(|at| format!("c{at}")).collect::<Vec<_>>().join(",");
    let line = |row: usize| {
        let cells = (0..42).map(|column| {
            let at = column / 3;
            let of = |most: usize| (row / (1 + at)) % (most + at);
            match column % 3 {
                0 => format!("k{}", of(3)),
                1 => format!("{}", 1900 + of(5)),
                _ => format!("2026-01-{:02}", 1 + of(5)),
            }
        });
        cells.collect::<Vec<_>>().join(",") + "\n"
    };
    says_all_in_time((names + "\n" + &(0..180).map(line).collect::<String>()).into_bytes());
}

/// A quote that is never closed makes the rest of the file one cell.
#[test]
fn quotes_that_never_close() {
    let rows = |row: usize| format!("2026-01-{:02},\"{row}\"\",\"\n", 1 + row % 28);
    let table = "day,shop,x\n".to_owned() + &(0..1500).map(rows).collect::<String>();
    says_all_in_time(table.into_bytes());
}

/// Hundreds of kinds of line in every order.
#[test]
fn many_kinds_that_follow_each_other() {
    // Kinds that differ only in a word would become one. These differ in their punctuation.
    let line = |at: usize| {
        let kind = scrambled(at) % 400;
        let marks = [1, 8, 64].map(|part| b"!$%&*+/="[kind / part % 8]);
        [&marks[..], b"\n"].concat()
    };
    says_all_in_time((0..12_000).flat_map(line).collect());
}

/// Each position that becomes a slot makes the next one a slot.
#[test]
fn each_slot_opens_the_next() {
    const DEPTH: usize = 55;
    let mut file = "ww ".repeat(DEPTH) + "\n";
    // Four words are one too few. The line above is the fifth, once all before it are slots.
    for open in 0..DEPTH {
        for word in ["aa", "bb", "cc", "dd"] {
            file += &format!("{}{word} {}\n", "7 ".repeat(open), "ww ".repeat(DEPTH - open - 1));
        }
    }
    says_all_in_time(file.into_bytes());
}

#[test]
fn one_huge_line() {
    let word = |at: usize| format!("{} a{at} \u{1b}[1m", scrambled(at));
    let mut line = (0..2200).map(word).collect::<String>().into_bytes();
    says_all_in_time(line.clone());
    line.retain(|&byte| byte != b' ');
    says_all_in_time(line);
    says_all_in_time(b"word ".repeat(9000));
}

#[test]
fn all_lines_equal() {
    says_all_in_time(b"2026-12-19 14:19:16 job 9128 started\n".repeat(1300));
    says_all_in_time(b"\n".repeat(50_000));
}

#[test]
fn all_lines_different() {
    let letters = |number: usize| -> String {
        let digits = scrambled(number).to_string();
        digits.bytes().map(|digit| char::from(digit - b'0' + b'a')).collect()
    };
    // Different in one word, in a number, and in everything.
    let word = |at: usize| format!("user {}\n", letters(at));
    says_all_in_time((0..4000).map(word).collect::<String>().into_bytes());
    let number = |at: usize| format!("{} {}\n", scrambled(at), scrambled(at + 9999));
    says_all_in_time((0..3500).map(number).collect::<String>().into_bytes());
    let all = |at: usize| {
        let words = (0..1 + at % 7).map(|word| letters(7 * at + word));
        words.collect::<Vec<_>>().join(["-", " ", "/", ": ", "="][at % 5]) + "\n"
    };
    says_all_in_time((0..1700).map(all).collect::<String>().into_bytes());
}

/// A log of 12 jobs at once that number their blocks. The seven keys of a block come back in one line,
/// and its last one, `ref`, in another: in just under 30 of 100 blocks, so nor does not know yet that
/// it is a key. With one block fewer it does.
fn blocks_on_the_edge() -> Vec<String> {
    let mut state = 7u64;
    let mut random = move |below: u64| {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (state >> 33) % below
    };
    let (mut out, mut later) = (Vec::new(), Vec::new());
    let mut next = [0; 12].map(|_| 10 * random(9000) + 1000);
    for block in 0..401 {
        let job = random(12) as usize;
        next[job] += 1;
        let keys: Vec<String> =
            (0..7).map(|_| (10_000_000 + random(90_000_000)).to_string()).collect();
        let (keys, last) = (keys.join(" "), 10_000_000 + random(90_000_000));
        let (number, block_number) = (5000 + 37 * job, next[job]);
        out.push(format!("job {number} block {block_number} {keys} ref {last} 0 0 0 0 0"));
        later.push(format!("with {keys} end"));
        // 120 of 401 are too few, 120 of 400 are enough.
        if block * 120 / 401 != (block + 1) * 120 / 401 {
            later.push(format!("seen {last} again"));
        }
        for _ in 0..2 {
            out.push(format!("seen {} again", 10_000_000 + random(90_000_000)));
        }
        while !later.is_empty() && random(5) < 3 {
            out.push(later.swap_remove(random(later.len() as u64) as usize));
        }
    }
    out.append(&mut later);
    out
}

/// What nor listens to must not change with the loss of a line, or else the rule that was to miss the
/// line is gone with it.
#[test]
fn a_limit_reached_by_the_loss_breaks_no_promise() {
    let lines = blocks_on_the_edge();
    let missing = |lines: &[String]| {
        let file = lines.join("\n") + "\n";
        examine(file.as_bytes(), &Options::default()).unwrap().missing()
    };
    let file = lines.join("\n") + "\n";
    let marks = examine(file.as_bytes(), &Options::default()).unwrap().marks(&LOOK);
    let marks: Vec<char> = marks.lines().filter_map(|line| line.chars().next()).collect();
    assert_eq!(marks.len(), lines.len());
    let before = missing(&lines);
    let is_promised = |&at: &usize| marks[at] != 'v' && lines[at].starts_with("job");
    let promised: Vec<usize> = (0..lines.len()).filter(is_promised).collect();
    assert!(promised.len() > 100, "{} lines promised", promised.len());
    for at in promised.into_iter().step_by(40) {
        let mut without = lines.clone();
        without.remove(at);
        assert!(missing(&without) > before, "line {}: {}", at + 1, lines[at]);
    }
}
