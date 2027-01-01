//! Reading a CSV: where its records and cells begin and end, and what each column holds.
//! docs/tables.md section 1, and docs/command.md section 12 for when a file is a table at all.

use alloc::borrow::Cow;
use alloc::vec;
use alloc::vec::Vec;

use memchr::{memchr, memchr_iter, memchr3};

use crate::hash::{Map, Seed};
use crate::sort::Sort;
use crate::time;

const SEPARATORS: [u8; 3] = *b",;\t";
/// Lines in which the separators are counted, and records that must agree with the first.
const COUNTED: usize = 20;
const LOOKED_AT: usize = 100;
/// A longer cell is a sentence, and no key.
const LONGEST_KEY: usize = 60;
pub const DAY: i64 = 86_400;

/// One cell, as it stands in the file and as it is meant.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Cell<'a> {
    pub raw: &'a [u8],
    pub text: Cow<'a, [u8]>,
}

/// The lines of the file that a record stands on, and the bytes it begins and ends with. Lines are
/// counted from 1, records need not end where a line does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Span {
    pub first: u32,
    pub last: u32,
    pub from: usize,
    pub to: usize,
}

/// Goes from record to record, as the `csv` crate does: `tests/laws.rs` compares the two.
pub struct Reader<'a> {
    text: &'a [u8],
    separator: u8,
    at: usize,
    /// The line on which `counted` stands.
    line: u32,
    counted: usize,
}

impl<'a> Reader<'a> {
    /// Begins in the middle of a text whose first line has the number `line`.
    pub fn new(text: &'a [u8], separator: u8) -> Self {
        Reader { text, separator, at: 0, line: 1, counted: 0 }
    }

    fn line_of(&mut self, at: usize) -> u32 {
        self.line += memchr_iter(b'\n', &self.text[self.counted..at]).count() as u32;
        self.counted = at;
        self.line
    }

    /// Puts the cells of the next record into `cells`. Blank lines are no records.
    pub fn next(&mut self, cells: &mut Vec<Cell<'a>>) -> Option<Span> {
        cells.clear();
        let text = self.text;
        while matches!(text.get(self.at), Some(b'\n' | b'\r')) {
            self.at += 1;
        }
        let from = self.at;
        if from == text.len() {
            return None;
        }
        loop {
            let end = self.cell(cells);
            self.at = end;
            match text.get(end) {
                Some(&byte) if byte == self.separator => self.at += 1,
                other => {
                    self.at += usize::from(other.is_some());
                    if other == Some(&b'\r') && text.get(self.at) == Some(&b'\n') {
                        self.at += 1;
                    }
                    let (first, last) = (self.line_of(from), self.line_of(end));
                    return Some(Span { first, last, from, to: end });
                }
            }
        }
    }

    /// Reads one cell and says where it ends. Quotes mean something only if the cell begins with
    /// one.
    fn cell(&self, cells: &mut Vec<Cell<'a>>) -> usize {
        let (text, from) = (self.text, self.at);
        let plain = |from: usize| {
            let rest = &text[from..];
            memchr3(self.separator, b'\n', b'\r', rest).map_or(text.len(), |at| from + at)
        };
        if text.get(from) != Some(&b'"') {
            let end = plain(from);
            cells.push(Cell { raw: &text[from..end], text: Cow::Borrowed(&text[from..end]) });
            return end;
        }
        let mut pieces: Vec<&[u8]> = Vec::new();
        let mut at = from + 1;
        loop {
            let Some(quote) = memchr(b'"', &text[at..]).map(|quote| at + quote) else {
                pieces.push(&text[at..]);
                at = text.len();
                break;
            };
            if text.get(quote + 1) == Some(&b'"') {
                pieces.push(&text[at..=quote]);
                at = quote + 2;
                continue;
            }
            // What stands between the last quote and the next separator belongs to the cell too.
            let end = plain(quote + 1);
            pieces.extend([&text[at..quote], &text[quote + 1..end]]);
            at = end;
            break;
        }
        pieces.retain(|piece| !piece.is_empty());
        let meant = match pieces.as_slice() {
            [] => Cow::Borrowed(&[][..]),
            [only] => Cow::Borrowed(*only),
            several => Cow::Owned(several.concat()),
        };
        cells.push(Cell { raw: &text[from..at], text: meant });
        at
    }
}

/// Where the lines at the top that begin with `#` end, and how many there are.
pub fn after_notes(text: &[u8]) -> (usize, u32) {
    let (mut at, mut lines) = (0, 0);
    while text.get(at) == Some(&b'#') {
        lines += 1;
        at = memchr(b'\n', &text[at..]).map_or(text.len(), |end| at + end + 1);
    }
    (at, lines)
}

/// The separator, if the text is a table. The one that is most common in the first lines is tried
/// first. In `1,5;2,5` that is the wrong one, so the others get their turn.
pub fn separator(text: &[u8]) -> Option<u8> {
    let end = memchr_iter(b'\n', text).nth(COUNTED - 1).unwrap_or(text.len());
    let count = |separator: u8| memchr_iter(separator, &text[..end]).count();
    let mut order: Vec<(usize, u8)> =
        SEPARATORS.iter().map(|&separator| (count(separator), separator)).collect();
    order.order_stably_by_key(|(count, _)| usize::MAX - count);
    let mut possible = order.into_iter().filter(|(count, _)| *count > 0);
    possible.find(|&(_, separator)| is_table(text, separator)).map(|(_, separator)| separator)
}

fn is_table(text: &[u8], separator: u8) -> bool {
    let mut reader = Reader::new(text, separator);
    let mut cells = Vec::new();
    if reader.next(&mut cells).is_none() || !are_names(&cells) {
        return false;
    }
    let width = cells.len();
    let (mut records, mut odd, mut broken_times) = (1, 0, 0);
    let names: Vec<Vec<u8>> = cells.iter().map(|cell| without_numbers(&cell.text)).collect();
    let mut alike = vec![0; width];
    while records < LOOKED_AT && reader.next(&mut cells).is_some() {
        records += 1;
        odd += usize::from(cells.len() != width);
        let same = |(name, cell): (&Vec<u8>, &Cell)| {
            !name.is_empty() && *name == without_numbers(&cell.text)
        };
        for (count, pair) in alike.iter_mut().zip(names.iter().zip(&cells)) {
            *count += usize::from(same(pair));
        }
        let mut pairs = cells.windows(2);
        broken_times += usize::from(pairs.any(|x| is_broken_time([x[0].raw, x[1].raw])));
    }
    // In a shorter file one odd record is more than one in a hundred, but it may stand in a table
    // all the same.
    width >= 2
        && records >= 2
        && odd <= usize::from(records >= COUNTED)
        && 2 * alike.iter().max().map_or(0, |most| *most) < records
        && 2 * broken_times < records
}

/// Is a time such as `14:19:16,601 INFO` cut in two here? Then the comma belongs to a log.
fn is_broken_time([before, after]: [&[u8]; 2]) -> bool {
    let has_digits = |text: &[u8]| text.iter().all(u8::is_ascii_digit);
    let has_seconds = before.last_chunk::<3>().is_some_and(|x| x[0] == b':' && has_digits(&x[1..]));
    let has_parts = after.get(..3).is_some_and(has_digits);
    has_seconds && has_parts && after.get(3).is_some_and(|byte| !byte.is_ascii_digit())
}

/// The same with a zero for each number. In a log the first line looks like the others.
fn without_numbers(text: &[u8]) -> Vec<u8> {
    let runs = text.chunk_by(|a, b| a.is_ascii_digit() && b.is_ascii_digit());
    runs.map(|run| if run[0].is_ascii_digit() { b'0' } else { run[0] }).collect()
}

/// Does the first record look like names? No number and no date, and only the first may be empty.
fn are_names(cells: &[Cell]) -> bool {
    let is_name = |(at, cell): (usize, &Cell)| {
        let text = cell.text.trim_ascii();
        (at == 0 && text.is_empty()) || text.iter().any(|byte| !is_of_numbers(*byte))
    };
    let dates =
        |cell: &Cell| moment(cell.text.trim_ascii()).is_some() || looks_like_date(&cell.text);
    // `{"log": ...`, `[14:19:16] ...`, `level=info`: so begins a line of a log.
    let is_line = |cell: &Cell| {
        let text = cell.text.trim_ascii();
        let is_clock =
            |x: &[u8]| x[2] == b':' && [0, 1, 3, 4].iter().all(|&at| x[at].is_ascii_digit());
        // `[14:19:16] text`, but `[open]` is a name that some programs write so.
        let is_bracketed =
            text.starts_with(b"[") && text.iter().position(|&x| x == b']') != Some(text.len() - 1);
        // `level=info`, but `open (1=yes)` is a name as well.
        let word =
            text.iter().take_while(|x| x.is_ascii_alphanumeric() || b"_.-".contains(x)).count();
        let has_value = word > 0 && text.get(word) == Some(&b'=') && word + 1 < text.len();
        text.starts_with(b"{") || is_bracketed || has_value || text.windows(5).any(is_clock)
    };
    cells.iter().enumerate().all(is_name) && !cells.iter().any(|cell| dates(cell) || is_line(cell))
}

/// What numbers, dates and times are made of.
fn is_of_numbers(byte: u8) -> bool {
    byte.is_ascii_digit() || b" +-.,:/%$".contains(&byte)
}

/// Does it look like a date in a form that nor does not read, such as `12/19/2026`, `19.12.26` or
/// `19 Dec 2026`?
pub fn looks_like_date(text: &[u8]) -> bool {
    const MONTHS: [&[u8]; 12] = [
        b"jan", b"feb", b"mar", b"apr", b"may", b"jun", b"jul", b"aug", b"sep", b"oct", b"nov",
        b"dec",
    ];
    let text = text.trim_ascii();
    let day = text.split(|byte| *byte == b'T').next().unwrap_or_default();
    // A time of day may follow.
    let has_clock = |word: &&[u8]| word.contains(&b':');
    let mut parts: Vec<&[u8]> = Vec::new();
    for word in day.split(|byte| *byte == b' ').take_while(|word| !has_clock(word)) {
        parts.extend(word.split(|byte| b"/.-,".contains(byte)).filter(|part| !part.is_empty()));
    }
    let [a, b, c] = parts[..] else { return false };
    let is_number = |part: &[u8]| part.iter().all(u8::is_ascii_digit);
    let is_short = |part: &[u8]| is_number(part) && part.len() <= 2;
    let is_year = |part: &[u8]| is_number(part) && matches!(part.len(), 2 | 4);
    let is_month = |part: &[u8]| {
        part.len() >= 3
            && part.iter().all(u8::is_ascii_alphabetic)
            && MONTHS.contains(&&part[..3].to_ascii_lowercase()[..])
    };
    let mixed = [a, b, c].into_iter().filter(|part| is_month(part)).count();
    match mixed {
        // `1.2.3` is a version: a year in two digits needs slashes.
        0 => {
            let is_long = |part: &[u8]| is_number(part) && part.len() == 4;
            (is_short(a) && is_short(b) && (is_long(c) || (is_year(c) && text.contains(&b'/'))))
                || (is_long(a) && is_short(b) && is_short(c))
        }
        1 => {
            let rest = [a, b, c].into_iter().filter(|part| !is_month(part));
            rest.clone().all(is_number) && rest.clone().any(is_short) && rest.clone().any(is_year)
        }
        _ => false,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Unit {
    /// Seconds since 1970, of a date or a date with a time.
    Date,
    /// Months since the year 0.
    Month,
    Whole,
}

/// A date, a date with a time, or a month. A zone is read as if it were not there.
pub fn moment(text: &[u8]) -> Option<(Unit, i64)> {
    let number = |from: usize, digits: usize| -> Option<i64> {
        let digits = text.get(from..from + digits)?;
        let add =
            |sum: i64, byte: &u8| byte.is_ascii_digit().then(|| 10 * sum + i64::from(byte - b'0'));
        digits.iter().try_fold(0, add)
    };
    let is = |at: usize, byte: u8| text.get(at) == Some(&byte);
    let (year, month) = (number(0, 4)?, number(5, 2).filter(|_| is(4, b'-'))?);
    if !(1..=12).contains(&month) || year == 0 {
        return None;
    }
    if text.len() == 7 {
        return Some((Unit::Month, 12 * year + month - 1));
    }
    let day = number(8, 2).filter(|_| is(7, b'-'))?;
    let days = time::days(year, month, day);
    if time::date(days) != (year, month, day) {
        return None;
    }
    if text.len() == 10 {
        return Some((Unit::Date, DAY * days));
    }
    let (hour, minute) = (number(11, 2)?, number(14, 2).filter(|_| is(13, b':'))?);
    if !(is(10, b'T') || is(10, b' ')) || hour > 23 || minute > 59 {
        return None;
    }
    let (mut second, mut at) = (0, 16);
    if is(at, b':') {
        second = number(17, 2).filter(|&second| second <= 59)?;
        at = 19;
        if is(at, b'.') {
            let digits = text[at + 1..].iter().take_while(|byte| byte.is_ascii_digit()).count();
            at += 1 + digits;
            if digits == 0 {
                return None;
            }
        }
    }
    let zone = &text[at..];
    let is_zone = match zone {
        [] | [b'Z'] => true,
        [b'+' | b'-', rest @ ..] => {
            let digits = rest.iter().filter(|byte| byte.is_ascii_digit()).count();
            digits == 4 && (rest.len() == 4 || (rest.len() == 5 && rest[2] == b':'))
        }
        _ => false,
    };
    is_zone.then_some((Unit::Date, DAY * days + 3600 * hour + 60 * minute + second))
}

/// A date or a month written as `like`, which has the same form.
pub fn written(unit: Unit, value: i64, like: &[u8]) -> Vec<u8> {
    use alloc::format;
    match unit {
        Unit::Month => format!("{:04}-{:02}", value.div_euclid(12), value.rem_euclid(12) + 1),
        Unit::Whole => return crate::tell::written(value, like),
        Unit::Date => {
            let (year, month, day) = time::date(value.div_euclid(DAY));
            let second = value.rem_euclid(DAY);
            let mut out = format!("{year:04}-{month:02}-{day:02}");
            if like.len() > 10 {
                let mark = char::from(like[10]);
                out += &format!("{mark}{:02}:{:02}", second / 3600, second / 60 % 60);
                let rest = match like.get(16) {
                    Some(b':') => {
                        out += &format!(":{:02}", second % 60);
                        &like[19..]
                    }
                    _ => &like[16..],
                };
                // Parts of a second are not known: they are zero in most files that have them.
                let rest = rest.iter().map(|&byte| match byte {
                    b'1'..=b'9' if like.get(19) == Some(&b'.') => b'0',
                    byte => byte,
                });
                let zone = like[16..].iter().rposition(|byte| b"+-Z".contains(byte));
                let kept = zone.map_or(&[][..], |at| &like[16 + at..]);
                let rest: Vec<u8> = rest.collect();
                let parts = &rest[..rest.len() - kept.len()];
                return [out.as_bytes(), parts, kept].concat();
            }
            out
        }
    }
    .into_bytes()
}

/// A number with up to 30 digits, without rounding: `mantissa` divided by ten `scale` times.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Decimal {
    pub mantissa: i128,
    pub scale: u32,
}

impl Decimal {
    pub fn read(text: &[u8]) -> Option<Decimal> {
        let text = text.trim_ascii();
        let digits = text.strip_prefix(b"-").unwrap_or(text);
        let (whole, part) = match memchr(b'.', digits) {
            Some(at) => (&digits[..at], &digits[at + 1..]),
            None => (digits, &b"0"[..]),
        };
        let is_number = |text: &[u8]| !text.is_empty() && text.iter().all(u8::is_ascii_digit);
        if !is_number(whole) || !is_number(part) || digits.len() > 31 {
            return None;
        }
        let scale = if whole.len() == digits.len() { 0 } else { part.len() as u32 };
        let of = |sum: i128, text: &[u8]| {
            text.iter().fold(sum, |sum, byte| 10 * sum + i128::from(byte - b'0'))
        };
        let mantissa = if scale == 0 { of(0, whole) } else { of(of(0, whole), part) };
        let sign = if digits.len() < text.len() { -1 } else { 1 };
        Some(Decimal { mantissa: sign * mantissa, scale })
    }

    /// The difference has as many places as the one that has more.
    pub fn minus(self, other: Decimal) -> Option<Decimal> {
        let scale = self.scale.max(other.scale);
        let widened = |x: Decimal| x.mantissa.checked_mul(10i128.checked_pow(scale - x.scale)?);
        Some(Decimal { mantissa: widened(self)?.checked_sub(widened(other)?)?, scale })
    }

    pub fn negative(self) -> Decimal {
        Decimal { mantissa: -self.mantissa, ..self }
    }

    pub fn is_zero(self) -> bool {
        self.mantissa == 0
    }

    pub fn written(self) -> Vec<u8> {
        use alloc::format;
        let sign = if self.mantissa < 0 { "-" } else { "" };
        let digits = format!("{:0>1$}", self.mantissa.unsigned_abs(), self.scale as usize + 1);
        let (whole, part) = digits.split_at(digits.len() - self.scale as usize);
        let point = if part.is_empty() { "" } else { "." };
        format!("{sign}{whole}{point}{part}").into_bytes()
    }
}

/// What is known of one value of a column.
pub mod flag {
    pub const FILLED: usize = 0;
    pub const DATE: usize = 1;
    pub const MONTH: usize = 2;
    pub const WHOLE: usize = 3;
    pub const NUMERIC: usize = 4;
    /// Too long for a key.
    pub const LONG: usize = 5;
    /// A whole number that is no year.
    pub const NO_YEAR: usize = 6;
    /// It says `total`, or something like it.
    pub const TOTAL: usize = 7;
    pub const ALL: usize = 8;
}

const TOTALS: [&[u8]; 6] = [b"total", b"totals", b"grand total", b"subtotal", b"sum", b"all"];

pub fn whole(text: &[u8]) -> Option<i64> {
    let digits = text.strip_prefix(b"-").unwrap_or(text);
    let is_whole = (1..=15).contains(&digits.len()) && digits.iter().all(u8::is_ascii_digit);
    if !is_whole {
        return None;
    }
    let number = digits.iter().fold(0, |sum, byte| 10 * sum + i64::from(byte - b'0'));
    Some(if digits.len() < text.len() { -number } else { number })
}

fn flags(text: &[u8]) -> u8 {
    let moment = moment(text.trim_ascii());
    let number = whole(text);
    let is = [
        !text.is_empty() && text != b"NA",
        matches!(moment, Some((Unit::Date, _))),
        matches!(moment, Some((Unit::Month, _))),
        number.is_some(),
        Decimal::read(text).is_some(),
        text.len() > LONGEST_KEY,
        number.is_some_and(|number| !(1700..=2100).contains(&number)),
        TOTALS.contains(&&text.trim_ascii().to_ascii_lowercase()[..]),
    ];
    is.iter().enumerate().fold(0, |sum, (at, &is)| sum | u8::from(is) << at)
}

/// One column: each different value once, and which of them stands in each row.
pub struct Column<'a> {
    pub name: Cell<'a>,
    pub values: Vec<Cell<'a>>,
    pub flags: Vec<u8>,
    pub ids: Vec<u32>,
}

impl Column<'_> {
    /// The value as a step of this unit.
    pub fn step(&self, id: u32, unit: Unit) -> Option<i64> {
        let text = &self.values[id as usize].text;
        match unit {
            Unit::Whole => whole(text),
            unit => moment(text.trim_ascii()).filter(|found| found.0 == unit).map(|found| found.1),
        }
    }
}

pub struct Table<'a> {
    pub separator: u8,
    /// The records and the notes at the top begin here.
    pub text: &'a [u8],
    pub columns: Vec<Column<'a>>,
    /// The records that could be read, without the header.
    pub rows: Vec<Span>,
    /// Of each row: it stands on one line, and nothing else does.
    pub is_alone: Vec<bool>,
    /// Records with another number of cells than the header.
    pub unread: Vec<Span>,
    /// The last line of the header.
    pub header: u32,
    /// So many of the first records, the header included, decide whether this is a table.
    head: Vec<Span>,
}

impl<'a> Table<'a> {
    pub fn read(file: &'a [u8], seed: Seed) -> Option<Table<'a>> {
        let (start, notes) = after_notes(file);
        let text = &file[start..];
        let separator = separator(text)?;
        let mut reader = Reader::new(text, separator);
        reader.line += notes;
        let mut cells = Vec::new();
        let header = reader.next(&mut cells)?;
        let column = |name: &Cell<'a>| Column {
            name: name.clone(),
            values: Vec::new(),
            flags: Vec::new(),
            ids: Vec::new(),
        };
        let mut columns: Vec<Column> = cells.iter().map(column).collect();
        let mut known: Vec<Map<Cow<[u8]>, u32>> = columns.iter().map(|_| seed.map()).collect();
        let (mut rows, mut unread, mut head) = (Vec::new(), Vec::new(), vec![header]);
        let mut is_alone: Vec<bool> = Vec::new();
        // The last line of the record before, and whether that was a row.
        let mut before = (header.last, false);
        while let Some(span) = reader.next(&mut cells) {
            if head.len() <= LOOKED_AT {
                head.push(span);
            }
            let is_row = cells.len() == columns.len();
            let shares = span.first == before.0;
            if let Some(last) = is_alone.last_mut().filter(|_| shares && before.1) {
                *last = false;
            }
            before = (span.last, is_row);
            if !is_row {
                unread.push(span);
                continue;
            }
            is_alone.push(!shares && span.first == span.last);
            rows.push(span);
            for ((column, known), cell) in columns.iter_mut().zip(&mut known).zip(&cells) {
                let id = *known.entry(cell.text.clone()).or_insert_with(|| {
                    column.flags.push(flags(&cell.text));
                    column.values.push(cell.clone());
                    column.values.len() as u32 - 1
                });
                column.ids.push(id);
            }
        }
        Some(Table { separator, text, columns, rows, is_alone, unread, header: header.last, head })
    }

    /// The first and the last line of the header.
    pub fn header_lines(&self) -> (u32, u32) {
        (self.head[0].first, self.head[0].last)
    }

    /// The cells of a record once more.
    pub fn cells_of(&self, span: Span) -> Vec<Cell<'a>> {
        let mut cells = Vec::new();
        Reader::new(&self.text[span.from..span.to], self.separator).next(&mut cells);
        cells
    }

    /// Would the file still be read in the same way without these records, which must rise? Only the
    /// first records decide that.
    pub fn stays_without(&self, gone: &[Span]) -> bool {
        const MOST: usize = 1 << 20;
        // One more record than needed, and the lines in which separators are counted.
        let last = self.head[..self.head.len().min(LOOKED_AT + 1)].last().map_or(0, |span| span.to);
        if gone.first().is_none_or(|span| span.from > last) {
            return true;
        }
        let gone_here = gone.iter().take_while(|span| span.from <= last).count();
        // What comes up from below when so many records go.
        let needed = LOOKED_AT + COUNTED + gone_here;
        let end = memchr_iter(b'\n', &self.text[last..]).nth(needed);
        let end = end.map_or(self.text.len(), |end| last + end + 1);
        if end > MOST {
            return false;
        }
        let mut kept = Vec::new();
        let mut at = 0;
        for span in gone.iter().filter(|span| span.from < end) {
            kept.extend(&self.text[at..span.from]);
            at = span.to;
            at += usize::from(self.text.get(at) == Some(&b'\r'));
            at += usize::from(self.text.get(at) == Some(&b'\n'));
        }
        kept.extend(&self.text[at.min(end)..end]);
        separator(&kept) == Some(self.separator)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::format;
    use alloc::string::String;

    fn records(text: &str) -> Vec<Vec<String>> {
        let mut reader = Reader::new(text.as_bytes(), b',');
        let (mut cells, mut out) = (Vec::new(), Vec::new());
        while reader.next(&mut cells).is_some() {
            let text = |cell: &Cell| String::from_utf8(cell.text.to_vec()).unwrap();
            out.push(cells.iter().map(text).collect());
        }
        out
    }

    #[test]
    fn cells() {
        assert_eq!(records("a,b\n\n\r\n1,\r\n"), [["a", "b"], ["1", ""]]);
        assert_eq!(records("\"a,\"\"b\"\"\nc\",d\n"), [["a,\"b\"\nc", "d"]]);
        assert_eq!(records("a\"b\",\"c\"d,\"\""), [["a\"b\"", "cd", ""]]);
        assert_eq!(records(",\"never closed,1\n2"), [["", "never closed,1\n2"]]);
        assert_eq!(records("a\rb"), [["a"], ["b"]]);
    }

    #[test]
    fn lines_of_records() {
        let mut reader = Reader::new(b"a,b\n\n\"1\n2\",3\r\n4,5", b',');
        let mut cells = Vec::new();
        let lines = core::iter::from_fn(|| reader.next(&mut cells).map(|x| (x.first, x.last)));
        assert_eq!(lines.collect::<Vec<_>>(), [(1, 1), (3, 4), (5, 5)]);
    }

    #[test]
    fn what_is_a_table() {
        let found = |text: &str| separator(text.as_bytes()).map(char::from);
        assert_eq!(found("date,store\n2026-01-01,7\n"), Some(','));
        assert_eq!(found("a;b\n1,5;2,5\n2,5;3,5\n"), Some(';'));
        assert_eq!(found("a\tb\n1\t2\n"), Some('\t'));
        assert_eq!(found(",name\n1,x\n"), Some(','));
        // The first record must look like names, and there must be a second one.
        for text in [
            "a,b\n",
            "a,1\n2,3\n",
            "a,-2.5\n2,3\n",
            "a,2026-01-01\n2,3\n",
            "a,01/02/2026\n2,3\n",
            "a,\n1,2\n",
            "a b\nc d\n",
            "a,b\n1,2\n3\n",
            "2026-12-19 14:19:16,601 INFO x\n2026-12-19 14:19:16,604 INFO y\n",
        ] {
            assert_eq!(found(text), None, "{text}");
        }
        // Lines of a log stay lines of a log, although each has a comma.
        for line in [
            "[2026-12-19 14:00:08,737] INFO job N started",
            "INFO [main] 2026-12-19 14:00:08,737 job N started",
            "Dec 19 14:00:08 host app: job N started, all well",
            "{\"log\":\"job N started\",\"stream\":\"stdout\"}",
            "level=info, job=N",
            "job N started, all well",
            "INFO\tjob N started",
        ] {
            let lines = |n: u32| format!("{}\n", line.replace('N', &format!("{n}")));
            let log: String = (1000..1040).map(lines).collect();
            assert_eq!(found(&log), None, "{line}");
        }
        let log: String =
            (10..50).map(|n| format!("2026-12-19 14:00:{n},601 INFO job {n}\n")).collect();
        assert_eq!(found(&format!("Starting the worker, version two\n{log}")), None);
        // A column of times, and one of numbers beside it.
        let times: String = (10..50).map(|n| format!("14:00:{n},601\n")).collect();
        assert_eq!(found(&format!("time,units\n{times}")), Some(','));
        // One odd record in a hundred is allowed, and two are not.
        let rows = |odd: usize| {
            let row = |at: usize| if at < odd { "1,2,3\n" } else { "1,2\n" };
            String::from("a,b\n") + &(0..99).map(row).collect::<String>()
        };
        assert_eq!([rows(1), rows(2)].map(|text| found(&text)), [Some(','), None]);
    }

    #[test]
    fn moments() {
        let day = |text: &str| moment(text.as_bytes());
        assert_eq!(day("1970-01-02"), Some((Unit::Date, DAY)));
        assert_eq!(day("1970-01-01T01:00:01.5+01:00"), Some((Unit::Date, 3601)));
        assert_eq!(day("1970-01-01 01:00Z"), Some((Unit::Date, 3600)));
        assert_eq!(day("2026-11"), Some((Unit::Month, 2026 * 12 + 10)));
        for text in
            ["2026-02-29", "2026-13", "2026-1-1", "2026-01-01 24:00", "2026-01-01T", "x", "2026"]
        {
            assert_eq!(day(text), None, "{text}");
        }
        for text in [
            "1970-01-02",
            "2026-11",
            "2026-12-19T14:19:16Z",
            "2026-12-19 14:19",
            "2026-12-19 14:19:16.000+01:00",
            "0999-01-01",
        ] {
            let (unit, value) = day(text).unwrap();
            assert_eq!(written(unit, value, text.as_bytes()), text.as_bytes());
        }
        let like = written(Unit::Date, 0, b"2026-12-19 14:19:16.123-05:30");
        assert_eq!(like, b"1970-01-01 00:00:00.000-05:30");
    }

    #[test]
    fn other_dates() {
        for text in
            ["12/19/2026", "19.12.2026", "1/2/26", "19 Dec 2026", "Dec 19, 2026", "2026/1/2"]
        {
            assert!(looks_like_date(text.as_bytes()), "{text}");
        }
        for text in ["1.2.3", "10.4.3.44", "may be", "12", "a-b-c", "1/2"] {
            assert!(!looks_like_date(text.as_bytes()), "{text}");
        }
    }

    #[test]
    fn decimals() {
        let read = |text: &str| Decimal::read(text.as_bytes());
        let minus = |a: &str, b: &str| {
            let out = read(a).unwrap().minus(read(b).unwrap()).unwrap().written();
            String::from_utf8(out).unwrap()
        };
        assert_eq!(minus("10.1", "0.15"), "9.95");
        assert_eq!(minus("-1", "0.05"), "-1.05");
        assert_eq!(minus("3", "3"), "0");
        assert_eq!(minus("0.30", "0.1"), "0.20");
        for text in ["", "-", "1.", ".5", "1e5", "1,2", "+1", "--1", "1.2.3"] {
            assert_eq!(read(text), None, "{text}");
        }
    }
}
