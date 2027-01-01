//! Finding the time in each line.
//!
//! A file writes its time in one form at one position. Both are chosen from the first lines, then
//! every line is read that way. Only the milliseconds are kept: where the time stands in a line is
//! seldom asked again, and then read again.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use memchr::memchr_iter;

use crate::sort::Sort;

/// The form and the position are chosen from this many lines that are not empty.
const SAMPLE: usize = 1000;
/// A time begins within this many bytes of the start of its line.
const NEAR: usize = 512;
/// More digits than this behind the seconds are not a time.
const FRACTION: usize = 20;
/// How often the year or the day may turn. Only a file made to do harm comes near.
const TURNS: i64 = 1_000_000;

const MINUTE: i64 = 60_000;
const DAY: i64 = 24 * 60 * MINUTE;

/// Where the time stands in one line, in bytes from the start of the line.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Stamp {
    /// What is cut out of the text: with its brackets, its zone and one space after it.
    pub start: u32,
    pub end: u32,
    /// The time itself, as it is shown to a person: no brackets, with the zone if there is one.
    pub from: u32,
    pub to: u32,
}

pub struct Times {
    /// How the file writes its times, one of `FORMS`.
    form: &'static (&'static [u8], Beside),
    place: Place,
    /// For each line, whether it has a time of its own.
    pub stamped: Vec<bool>,
    /// Whole milliseconds, one for each line. A line without a time has that of the line above;
    /// lines before the first time have that of the first.
    pub ms: Vec<i64>,
}

/// What may stand beside a time. A digit never may.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Beside {
    /// Anything else. The form is so clear that it needs no more.
    Any,
    /// No letter, and nothing that makes it a part of a longer number, date or address.
    Gap,
    /// As `Gap`, and only a bracket may come before it in the line.
    Start,
    /// The letter of klog before it: info, warning, error or fatal.
    Level,
}

/// The forms, in the order they are tried. A longer form comes before one that is a part of it.
///
/// `Y` `y` year of four or two digits, `M` month, `N` its name, `W` weekday, `D` day, `d` day
/// that may begin with a space, `h` `m` `s` clock, `f` fraction or nothing, `p` the same with a
/// point only, `z` zone or nothing, `S` seconds and `L` milliseconds since 1970, `-` also a
/// slash, `t` a space or `T`. Everything else stands for itself.
const FORMS: [(&[u8], Beside); 14] = [
    (b"Y-M-Dth:m:sfz", Beside::Any),
    (b"y-M-Dth:m:sfz", Beside::Gap),
    (b"W N d h:m:sf Y", Beside::Any),
    (b"W N d h:m:sf", Beside::Any),
    (b"N d h:m:sf", Beside::Any),
    (b"D/N/Y:h:m:sfz", Beside::Any),
    (b"D N Y h:m:sfz", Beside::Any),
    (b"M-D h:m:sf", Beside::Gap),
    (b"MD h:m:sf", Beside::Level),
    (b"yMD hms", Beside::Start),
    (b"Sp", Beside::Start),
    (b"L", Beside::Start),
    (b"h:m:sf", Beside::Gap),
    (b"h:m", Beside::Start),
];
/// Of these, the ones that are so clear that one line alone is enough to know them.
const CLEAR: [usize; 8] = [0, 1, 2, 3, 4, 5, 6, 12];
const MONTHS: &[u8] = b"JanFebMarAprMayJunJulAugSepOctNovDec";
const WEEKDAYS: &[u8] = b"MonTueWedThuFriSatSun";

/// Where in the line the time begins.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Place {
    /// Inside the word that has this many words before it.
    Word(usize),
    /// Directly after this many tabs, however many words stand between them.
    Tab(usize),
}

/// What a form found in one line.
#[derive(Default)]
struct Found {
    from: usize,
    to: usize,
    year: Option<i64>,
    /// 0 if the form has no date.
    month: i64,
    day: i64,
    /// Since midnight, or since 1970 if the form counts from there.
    ms: i64,
    /// Minutes ahead of UTC.
    zone: Option<i64>,
}

/// Reads the times of a file line by line, in one pass with whatever else is done to its lines.
pub struct Reader {
    pub times: Times,
    clock: Clock,
    /// The zone of each stretch of lines, and where the stretch begins. None at all once a line has
    /// a time without a zone: then no zone counts.
    zones: Vec<(usize, i64)>,
    zoned: bool,
}

impl Reader {
    /// None if the file carries no times.
    pub fn new<'a>(lines: impl Iterator<Item = &'a [u8]>) -> Option<Reader> {
        let sample: Vec<&[u8]> = lines.filter(|line| !line.is_empty()).take(SAMPLE).collect();
        let (form, place) =
            FORMS.iter().find_map(|form| Some((form, usual_place(&sample, form)?)))?;
        let times = Times { form, place, stamped: Vec::new(), ms: Vec::new() };
        Some(Reader { times, clock: Clock::default(), zones: Vec::new(), zoned: true })
    }

    /// Reads the time of the next line. Gives what stands before it and behind it.
    pub fn cut<'a>(&mut self, line: &'a [u8]) -> [&'a [u8]; 2] {
        let found = self.times.find(line);
        let Times { stamped, ms, .. } = &mut self.times;
        stamped.push(found.is_some());
        let Some(found) = found else {
            ms.push(ms.last().copied().unwrap_or(0));
            return [line, &[]];
        };
        self.zoned &= found.zone.is_some();
        match found.zone.filter(|_| self.zoned) {
            None => self.zones = Vec::new(),
            Some(zone) if self.zones.last().is_some_and(|last| last.1 == zone) => {}
            Some(zone) => self.zones.push((ms.len(), zone)),
        }
        ms.push(self.clock.read(&found));
        let stamp = stamp(line, &found);
        [&line[..stamp.start as usize], &line[stamp.end as usize..]]
    }

    /// Once every line was cut.
    pub fn finish(self) -> Option<Times> {
        let Reader { mut times, zones, .. } = self;
        let first = times.stamped.iter().position(|&is| is)?;
        let mut end = times.ms.len();
        for &(from, zone) in zones.iter().rev() {
            times.ms[from..end].iter_mut().for_each(|ms| *ms -= zone * MINUTE);
            end = from;
        }
        let start = times.ms[first];
        times.ms[..first].fill(start);
        Some(times)
    }
}

/// One time as the file writes it, and which part of it is the clock. That part may differ while
/// the rest, such as the date, stays the same.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Moment {
    pub text: String,
    /// Hours, minutes and seconds, or the seconds since 1970. In bytes of `text`.
    clock: (usize, usize),
    /// Where the fraction behind the seconds ends.
    fraction_end: usize,
}

impl Moment {
    fn clock(&self) -> &str {
        &self.text[self.clock.0..self.clock.1]
    }

    /// What stands before the clock and behind its fraction.
    fn around(&self) -> [&str; 2] {
        [&self.text[..self.clock.0], &self.text[self.fraction_end..]]
    }

    /// From this moment to another, without fractions: `2026-12-19 {14:19:16..14:19:25}`.
    pub fn braced(&self, to: &Moment) -> String {
        let [before, after] = self.around();
        match (self.around() == to.around(), self.clock() == to.clock()) {
            (true, true) => format!("{before}{{{}}}{after}", self.clock()),
            (true, false) => format!("{before}{{{}..{}}}{after}", self.clock(), to.clock()),
            _ => format!("{{{}..{}}}", self.whole(), to.whole()),
        }
    }

    /// The same for the first line of the screen: `2026-12-19 14:00:00 to 14:31:29`.
    pub fn until(&self, to: &Moment) -> String {
        match (self.around() == to.around(), self.clock() == to.clock()) {
            (true, true) => self.whole(),
            (true, false) => format!("{} to {}", self.whole(), to.clock()),
            _ => format!("{} to {}", self.whole(), to.whole()),
        }
    }

    fn whole(&self) -> String {
        let [before, after] = self.around();
        format!("{before}{}{after}", self.clock())
    }
}

impl Times {
    fn find(&self, line: &[u8]) -> Option<Found> {
        // Bytes are counted in 32 bits, so a longer line has no time.
        u32::try_from(line.len()).ok()?;
        let (from, to) = word_at(line, self.place)?;
        search(line, from, to, self.form)
    }

    /// Where the time stands in a line of the file.
    pub fn stamp(&self, line: &[u8]) -> Option<Stamp> {
        self.find(line).map(|found| stamp(line, &found))
    }

    /// The first and the last time in the file.
    pub fn span(&self, lines: &[&[u8]]) -> Option<(Moment, Moment)> {
        let moment = |line: &&[u8]| Some(self.moment(line, self.stamp(line)?, 0));
        Some((lines.iter().find_map(moment)?, lines.iter().rev().find_map(moment)?))
    }

    /// The time of a line, moved by so many milliseconds and written in the same form.
    pub fn moment(&self, line: &[u8], stamp: Stamp, later: i64) -> Moment {
        let text = &line[stamp.from as usize..stamp.to as usize];
        let text = if later == 0 { None } else { self.moved(text, later) }
            .unwrap_or_else(|| text.to_vec());
        let (mut clock, mut fraction_end) = ((usize::MAX, 0), 0);
        let mut at = 0;
        for &part in self.form.0 {
            let from = at;
            at += length(part, &text[from..]);
            match part {
                b'h' | b'm' | b's' | b'S' | b'L' => {
                    clock = (clock.0.min(from), at);
                    fraction_end = at;
                }
                b'f' | b'p' => fraction_end = at,
                _ => {}
            }
        }
        // All of it is ASCII: no form has anything else.
        let text = String::from_utf8_lossy(&text).into_owned();
        Moment { text, clock, fraction_end }
    }

    /// Nothing smaller than this can be told apart.
    pub fn unit(&self) -> i64 {
        if self.form.0.iter().any(|part| b"sSL".contains(part)) { 1000 } else { MINUTE }
    }

    /// `None` where the calendar of the form ends.
    fn moved(&self, text: &[u8], later: i64) -> Option<Vec<u8>> {
        let found = matches(text, 0, self.form.0)?;
        let has_date = found.month > 0;
        let day =
            if has_date { days(found.year.unwrap_or(2000), found.month, found.day) } else { 0 };
        let now = (day * DAY + found.ms).checked_add(later)?;
        let (year, month, date) = date(now.div_euclid(DAY));
        let clock = now.rem_euclid(DAY);
        if !(0..=9999).contains(&year) || !self.form.0.contains(&b'h') && now < 0 {
            return None;
        }
        let mut out: Vec<u8> = Vec::with_capacity(text.len());
        let mut at = 0;
        for &part in self.form.0 {
            let old = &text[at..at + length(part, &text[at..])];
            at += old.len();
            let digits = |value: i64, width: usize| format!("{value:0width$}").into_bytes();
            out.extend(match part {
                b'Y' => digits(year, 4),
                b'y' => digits(year % 100, 2),
                b'M' => digits(month, 2),
                b'N' => MONTHS[3 * (month as usize - 1)..][..3].to_vec(),
                b'W' => {
                    WEEKDAYS[3 * (now.div_euclid(DAY) + 3).rem_euclid(7) as usize..][..3].to_vec()
                }
                b'd' if old[0] == b' ' || date < 10 && old[0] != b'0' => {
                    format!("{date:2}").into_bytes()
                }
                b'D' | b'd' => digits(date, 2),
                b'h' => digits(clock / (60 * MINUTE), 2),
                b'm' => digits(clock / MINUTE % 60, 2),
                b's' => digits(clock / 1000 % 60, 2),
                b'S' => digits(now / 1000, 10),
                b'L' => digits(now, 13),
                b'f' | b'p' if !old.is_empty() => {
                    let mut fraction = digits(now.rem_euclid(1000), 3);
                    fraction.resize(old.len() - 1, b'0');
                    [&old[..1], &fraction].concat()
                }
                _ => old.to_vec(),
            });
        }
        Some(out)
    }
}

/// How many bytes a part of a form takes, at the start of a text that is known to have it there.
fn length(part: u8, text: &[u8]) -> usize {
    match part {
        b'Y' => 4,
        b'N' | b'W' => 3,
        b'y' | b'M' | b'D' | b'd' | b'h' | b'm' | b's' => 2,
        b'S' => 10,
        b'L' => 13,
        b'f' => fraction(text, b".,").1,
        b'p' => fraction(text, b".").1,
        b'z' => zone(text).unwrap_or_default().1,
        _ => 1,
    }
}

/// The place where this form stands in at least 80% of the lines. If a word and a tab both do,
/// the one with more lines, and at a tie the word.
fn usual_place(lines: &[&[u8]], form: &(&[u8], Beside)) -> Option<Place> {
    let mut places: Vec<Place> = Vec::new();
    let mut without = 0;
    for line in lines {
        let Some(found) = search(line, 0, line.len(), form) else {
            without += 1;
            if without * 5 > lines.len() {
                return None;
            }
            continue;
        };
        let before = &line[..found.from];
        // The time may begin inside a word, which then does not count as one before it.
        let begun = before.split(u8::is_ascii_whitespace).rev().skip(1);
        let words = begun.filter(|word| !word.is_empty()).count();
        places.push(Place::Word(words));
        if before.strip_suffix(b"[").unwrap_or(before).last() == Some(&b'\t') {
            let tabs = before.iter().filter(|&&byte| byte == b'\t').count();
            places.push(Place::Tab(tabs));
        }
    }
    places.order();
    let mut most: &[Place] = &[];
    for same in places.chunk_by(|a, b| a == b) {
        if same.len() > most.len() {
            most = same;
        }
    }
    most.first().filter(|_| most.len() * 5 >= lines.len() * 4).copied()
}

/// Where a time at this place may begin: from the first byte up to the second.
fn word_at(line: &[u8], place: Place) -> Option<(usize, usize)> {
    let line = &line[..line.len().min(NEAR)];
    match place {
        Place::Word(mut before) => {
            let mut at = 0;
            for word in line.split(u8::is_ascii_whitespace) {
                if !word.is_empty() {
                    if before == 0 {
                        return Some((at, at + word.len()));
                    }
                    before -= 1;
                }
                at += word.len() + 1;
            }
            None
        }
        Place::Tab(tabs) => {
            let mut found = line.iter().enumerate().filter(|&(_, &byte)| byte == b'\t');
            let at = found.nth(tabs.checked_sub(1)?)?.0 + 1;
            let at = at + usize::from(line.get(at) == Some(&b'['));
            Some((at, at + 1))
        }
    }
}

/// What to cut out of a line that begins with a time, asked of this line alone. Up to two words, each
/// with a tab behind it, may stand before it: GitHub writes the job and the step there.
pub fn leading(line: &[u8]) -> Option<(usize, usize)> {
    let tabs = memchr_iter(b'\t', line).map(|tab| tab + 1).take(2);
    core::iter::once(0).chain(tabs).find_map(|at| {
        let from = at + usize::from(line.get(at) == Some(&b'['));
        let found = clear(line, from)?;
        let stamp = stamp(line, &found);
        Some((stamp.start as usize, stamp.end as usize))
    })
}

/// The end of the time that begins at exactly this byte, asked of this line alone.
pub fn end_of_time(line: &[u8], from: usize) -> Option<usize> {
    clear(line, from).map(|found| found.to)
}

fn clear(line: &[u8], from: usize) -> Option<Found> {
    let first = line.get(from).filter(|byte| byte.is_ascii_digit() || byte.is_ascii_uppercase())?;
    let is_name = first.is_ascii_uppercase();
    if u32::try_from(line.len()).is_err() {
        return None;
    }
    CLEAR.iter().map(|&form| &FORMS[form]).find_map(|(form, beside)| {
        if matches!(form[0], b'W' | b'N') != is_name || !is_free_before(&line[..from], *beside) {
            return None;
        }
        matches(line, from, form).filter(|found| is_free_after(&line[found.to..], *beside))
    })
}

/// The first time that begins at `from` or later, and before `to`.
fn search(line: &[u8], from: usize, to: usize, form: &(&[u8], Beside)) -> Option<Found> {
    let to = to.min(line.len()).min(NEAR);
    let to = if form.1 == Beside::Start { to.min(2) } else { to };
    (from..to).find_map(|at| {
        let found = is_free_before(&line[..at], form.1).then(|| matches(line, at, form.0))??;
        is_free_after(&line[found.to..], form.1).then_some(found)
    })
}

fn is_free_before(before: &[u8], beside: Beside) -> bool {
    let Some((&last, rest)) = before.split_last() else {
        return beside != Beside::Level;
    };
    let joined = joins(last) && rest.last().is_some_and(u8::is_ascii_digit);
    match beside {
        Beside::Any => !last.is_ascii_digit(),
        Beside::Gap => !last.is_ascii_alphanumeric() && !joined,
        Beside::Start => before == b"[",
        Beside::Level => {
            b"IWEF".contains(&last) && !rest.last().is_some_and(u8::is_ascii_alphanumeric)
        }
    }
}

fn is_free_after(after: &[u8], beside: Beside) -> bool {
    let Some((&next, rest)) = after.split_first() else {
        return true;
    };
    let joined = joins(next) && rest.first().is_some_and(u8::is_ascii_digit);
    match beside {
        Beside::Any | Beside::Level => !next.is_ascii_digit(),
        Beside::Gap | Beside::Start => !next.is_ascii_alphanumeric() && !joined,
    }
}

/// Between two digits, these make one longer number, date, address or version.
fn joins(byte: u8) -> bool {
    b".:-/_".contains(&byte)
}

/// Reads the form at exactly this byte.
fn matches(line: &[u8], from: usize, form: &[u8]) -> Option<Found> {
    let mut found = Found { from, to: from, ..Found::default() };
    for &part in form {
        let rest = &line[found.to..];
        let two = |least, most| Some((number(rest, 2, least, most)?, 2));
        let (value, length) = match part {
            b'Y' => (number(rest, 4, 0, 9999)?, 4),
            b'y' => two(0, 99)?,
            b'M' => two(1, 12)?,
            b'N' => (name(rest, MONTHS)?, 3),
            b'W' => (name(rest, WEEKDAYS)?, 3),
            b'd' if rest.first() == Some(&b' ') => (number(&rest[1..], 1, 1, 9)?, 2),
            b'D' | b'd' => two(1, 31)?,
            b'h' => two(0, 23)?,
            b'm' => two(0, 59)?,
            b's' => two(0, 60)?,
            // From 2001 to 2100.
            b'S' => (number(rest, 10, 978_307_200, 4_102_444_799)?, 10),
            b'L' => (number(rest, 13, 978_307_200_000, 4_102_444_799_999)?, 13),
            b'f' => fraction(rest, b".,"),
            b'p' => fraction(rest, b"."),
            b'z' => zone(rest).unwrap_or_default(),
            _ => {
                let &byte = rest.first()?;
                let other =
                    (part == b'-' && byte == b'/') || (part == b't' && b" T".contains(&byte));
                (byte == part || other).then_some((0, 1))?
            }
        };
        match part {
            b'Y' => found.year = Some(value),
            b'y' => found.year = Some(value + if value < 70 { 2000 } else { 1900 }),
            b'M' | b'N' => found.month = value,
            b'D' | b'd' => found.day = value,
            b'h' => found.ms += value * 60 * MINUTE,
            b'm' => found.ms += value * MINUTE,
            b's' | b'S' => found.ms += value * 1000,
            b'L' | b'f' | b'p' => found.ms += value,
            b'z' => found.zone = (length > 0).then_some(value),
            _ => {}
        }
        found.to += length;
    }
    Some(found)
}

/// A number of so many digits, if it lies between the two.
fn number(text: &[u8], digits: usize, least: i64, most: i64) -> Option<i64> {
    let digit =
        |value: i64, &byte: &u8| byte.is_ascii_digit().then(|| value * 10 + i64::from(byte - b'0'));
    let value = text.get(..digits)?.iter().try_fold(0, digit)?;
    (least..=most).contains(&value).then_some(value)
}

/// The place of the first three letters in a list of names, counted from 1.
fn name(text: &[u8], names: &[u8]) -> Option<i64> {
    let text = text.get(..3)?;
    (1..).zip(names.chunks(3)).find_map(|(place, name)| (name == text).then_some(place))
}

/// Milliseconds, and how many bytes they take with their mark. Further digits are cut off.
fn fraction(text: &[u8], marks: &[u8]) -> (i64, usize) {
    let marked = text.first().is_some_and(|mark| marks.contains(mark));
    let digits = text.iter().skip(1).take(FRACTION).take_while(|byte| byte.is_ascii_digit());
    let digits = if marked { digits.count() } else { 0 };
    if digits == 0 {
        return (0, 0);
    }
    let digit = |at| if at <= digits { i64::from(text[at] - b'0') } else { 0 };
    (digit(1) * 100 + digit(2) * 10 + digit(3), digits + 1)
}

/// Minutes ahead of UTC, and how many bytes the zone takes: `Z`, ` UTC`, `+0100`, ` +01:00`.
fn zone(text: &[u8]) -> Option<(i64, usize)> {
    for utc in [&b"Z"[..], b" UTC"] {
        if text.strip_prefix(utc).is_some_and(|rest| is_free_after(rest, Beside::Gap)) {
            return Some((0, utc.len()));
        }
    }
    let space = usize::from(text.first() == Some(&b' '));
    let sign = match text.get(space)? {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let hours = number(&text[space + 1..], 2, 0, 14)?;
    let at = space + 3;
    let at = at + usize::from(text.get(at) == Some(&b':'));
    let minutes = number(&text[at..], 2, 0, 59)?;
    let free = is_free_after(&text[at + 2..], Beside::Any);
    free.then_some((sign * (hours * 60 + minutes), at + 2))
}

/// Adds the brackets and the space.
fn stamp(line: &[u8], found: &Found) -> Stamp {
    let start = found.from - usize::from(line[..found.from].last() == Some(&b'['));
    let end = found.to + usize::from(line.get(found.to) == Some(&b']'));
    let end = end + usize::from(line.get(end) == Some(&b' '));
    Stamp { start: start as u32, end: end as u32, from: found.from as u32, to: found.to as u32 }
}

/// Fills in the year or the day where the form has none.
#[derive(Default)]
struct Clock {
    last: Option<i64>,
    /// New years, or midnights, since the first line.
    turns: i64,
}

impl Clock {
    /// Milliseconds since 1970, or since the first midnight if there is no date.
    fn read(&mut self, found: &Found) -> i64 {
        if let Some(year) = found.year {
            return days(year, found.month, found.day) * DAY + found.ms;
        }
        // Seconds since 1970 are complete, and larger than any time of day.
        if found.month == 0 && found.ms > 2 * DAY {
            return found.ms;
        }
        let at = |turns: i64| match found.month {
            0 => turns * DAY + found.ms,
            month => days(2000 + turns, month, found.day) * DAY + found.ms,
        };
        let dated = found.month > 0;
        let (fall, rise) = if dated { (300 * DAY, 350 * DAY) } else { (DAY / 2, DAY / 24 * 23) };
        let now = at(self.turns);
        let last = self.last.unwrap_or(now);
        if last - now > fall {
            self.turns = (self.turns + 1).min(TURNS);
        } else if now - last > rise {
            // Two programs write at midnight, and a line of the old day comes late.
            self.turns = (self.turns - 1).max(-TURNS);
        }
        let now = at(self.turns);
        self.last = Some(now);
        now
    }
}

/// The year, month and day so many days after 1 January 1970.
pub fn date(day: i64) -> (i64, i64, i64) {
    // Counted from 1 March of the year 0, in spans of 400 years that are all equally long.
    let day = day + 719_468;
    let (span, rest) = (day.div_euclid(146_097), day.rem_euclid(146_097));
    let year = (rest - rest / 1460 + rest / 36_524 - rest / 146_096) / 365;
    let rest = rest - (365 * year + year / 4 - year / 100);
    let since_march = (5 * rest + 2) / 153;
    let month = (since_march + 2) % 12 + 1;
    let date = rest - (153 * since_march + 2) / 5 + 1;
    (400 * span + year + i64::from(month <= 2), month, date)
}

/// Days from 1 January 1970 to this date. The year is counted from March, so that a leap day is
/// its last day.
pub fn days(year: i64, month: i64, day: i64) -> i64 {
    let year = if month > 2 { year } else { year - 1 };
    let leap_days = year.div_euclid(4) - year.div_euclid(100) + year.div_euclid(400);
    let since_march = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    365 * year + leap_days + since_march - 719_468
}

#[cfg(test)]
mod tests {
    use alloc::string::String;
    use alloc::vec;
    use alloc::vec::Vec;

    use super::*;

    fn read(lines: &[&[u8]]) -> Option<Times> {
        let mut reader = Reader::new(lines.iter().copied())?;
        for line in lines {
            reader.cut(line);
        }
        reader.finish()
    }

    fn read_all(lines: &[&str]) -> Option<Times> {
        read(&lines.iter().map(|line| line.as_bytes()).collect::<Vec<_>>())
    }

    fn stamps(lines: &[&str]) -> Vec<Option<Stamp>> {
        let times = read_all(lines).unwrap();
        lines.iter().map(|line| times.stamp(line.as_bytes())).collect()
    }

    /// The text that is left, and the time that is shown, for each line.
    fn cut(lines: &[&str]) -> Vec<(String, String)> {
        let times = read_all(lines).expect("times");
        let one = |line: &&str| match times.stamp(line.as_bytes()) {
            None => (String::from(*line), String::new()),
            Some(s) => (
                String::from(&line[..s.start as usize]) + &line[s.end as usize..],
                String::from(&line[s.from as usize..s.to as usize]),
            ),
        };
        lines.iter().map(one).collect()
    }

    fn ms(lines: &[&str]) -> Vec<i64> {
        read_all(lines).expect("times").ms
    }

    /// 2026-12-19 14:19:16 UTC.
    const NOON: i64 = 1_797_689_956_000;
    const CLOCK: i64 = (14 * 60 + 19) * MINUTE + 16_000;

    #[test]
    fn every_form() {
        let in_2000 = days(2000, 12, 19) * DAY + CLOCK;
        for (time, expected) in [
            ("2026-12-19 14:19:16.601", NOON + 601),
            ("2026-12-19 14:19:16,601", NOON + 601),
            ("2026-12-19T14:19:16Z", NOON),
            ("2026-12-19T14:19:16.6019999Z", NOON + 601),
            ("2026-12-19T14:19:16.6+01:00", NOON + 600 - 60 * MINUTE),
            ("2026-12-19 14:19:16 -0530", NOON + 330 * MINUTE),
            ("2026-12-19 14:19:16.601 UTC", NOON + 601),
            ("2026/12/19 14:19:16", NOON),
            ("26/12/19 14:19:16", NOON),
            ("Dec 19 14:19:16", in_2000),
            ("Dec  9 14:19:16", in_2000 - 10 * DAY),
            ("19/Dec/2026:14:19:16 +0100", NOON - 60 * MINUTE),
            ("Sat Dec 19 14:19:16 2026", NOON),
            ("Sat Dec 19 14:19:16.601234 2026", NOON + 601),
            ("Sat Dec 19 14:19:16", in_2000),
            ("19 Dec 2026 14:19:16.601", NOON + 601),
            ("12-19 14:19:16.601", in_2000 + 601),
            ("261219 141916", NOON),
            ("1797689956", NOON),
            ("1797689956.601", NOON + 601),
            ("1797689956601", NOON + 601),
            ("14:19:16", CLOCK),
            ("14:19:16.601", CLOCK + 601),
            ("14:19", CLOCK - 16_000),
        ] {
            let plain = String::from(time) + " job 7 started";
            let bracket = String::from("[") + time + "] job 7 started";
            for line in [&plain[..], &bracket, time] {
                let left = if line == time { "" } else { "job 7 started" };
                assert_eq!(cut(&[line]), [(left.into(), time.into())], "{line}");
                assert_eq!(ms(&[line]), [expected], "{line}");
            }
        }
        let klog = "I1219 14:19:16.601234    7 main.go:12] ready";
        assert_eq!(
            cut(&[klog]),
            [("I   7 main.go:12] ready".into(), "1219 14:19:16.601234".into())]
        );
        assert_eq!(ms(&[klog]), [in_2000 + 601]);
    }

    #[test]
    fn not_a_time() {
        for line in [
            "job 7 started",
            "",
            "2026-13-19T14:19:16 x",
            "2026-12-32T14:19:16 x",
            "2026-00-19T14:19:16.5 x",
            "2026-12-19 24:19:16 x",
            "2026-12-19 14:60:16 x",
            "2026-12-19 14:19:61 x",
            "Dex 19 14:19:61 x",
            "Dec  0 25:19:16 x",
            "1234567890123456 x",
            "12345678901 x",
            "17976899561234 x",
            "0797689956 x",
            "9797689956 x",
            "1797689956.1.2 x",
            "1797689956abc x",
            "id 1797689956 x",
            "14:19:16:22:33:44 x",
            "10.14:19:16 x",
            "14:190 x",
            "14:19:1 x",
            "114:19 x",
            "main.c:14:19 x",
            "1219 14x",
            "261319 141916 x",
            "2026-12-19 14:19:1",
            "2026-12-1",
            "2026-12-19T14:19:16.123456789012345678901234567890",
        ] {
            assert!(read_all(&[line]).is_none(), "{line}");
        }
        assert!(read(&[]).is_none());
        assert!(read(&[b"", b""]).is_none());
    }

    #[test]
    fn the_position_in_words() {
        let line =
            "api.log.2.2026-12-18_13:53:08 2026-12-19 14:19:16.601 77 INFO at 2026-12-18 09:00:00";
        let text = "api.log.2.2026-12-18_13:53:08 77 INFO at 2026-12-18 09:00:00";
        assert_eq!(cut(&[line]), [(text.into(), "2026-12-19 14:19:16.601".into())]);
        let line = "10.0.0.7 - - [19/Dec/2026:14:19:16 +0100] \"GET / HTTP/1.1\" 200";
        assert_eq!(cut(&[line])[0].0, "10.0.0.7 - - \"GET / HTTP/1.1\" 200");
        let line = "{\"time\":\"2026-12-19T14:19:16Z\",\"msg\":\"up\"}";
        assert_eq!(cut(&[line])[0].0, "{\"time\":\"\",\"msg\":\"up\"}");

        // A time somewhere else in the line is a part of the text.
        let mut lines = vec!["2026-12-19 14:19:16 a"; 9];
        lines.push("  resumed after 2026-12-18 09:00:00");
        assert_eq!(cut(&lines)[9], (lines[9].into(), String::new()));
        // Five different positions are no position.
        let lines =
            ["14:19:16 a", "a 14:19:16", "a b 14:19:16", "a b c 14:19:16", "a b c d 14:19:16"];
        assert!(read_all(&lines).is_none());
    }

    #[test]
    fn the_position_in_tabs() {
        let lines = [
            "build\tSet up job\t2026-12-19T14:19:16.6011234Z a",
            "build\tRun\t2026-12-19T14:19:17.6011234Z b",
            "test on arm\tRun the tests\t2026-12-19T14:19:18.6011234Z c",
            "test on arm\tPost\t[2026-12-19T14:19:19.6011234Z] d 2026-12-19T14:19:18Z",
        ];
        let left: Vec<String> = cut(&lines).into_iter().map(|(text, _)| text).collect();
        assert_eq!(left[0], "build\tSet up job\ta");
        assert_eq!(left[2], "test on arm\tRun the tests\tc");
        assert_eq!(left[3], "test on arm\tPost\td 2026-12-19T14:19:18Z");
        assert_eq!(ms(&lines), [601, 1601, 2601, 3601].map(|ms| NOON + ms));
    }

    #[test]
    fn lines_without_a_time() {
        let mut lines = vec!["starting", "", "Dec 19 14:19:16 a", "Dec 19 14:19:17 error"];
        lines.extend(["  at Shop.pay", ""]);
        lines.extend(["Dec 19 14:19:18 b"; 8]);
        let found = ms(&lines);
        let first = found[2];
        assert_eq!(found[..7], [0, 0, 0, 1000, 1000, 1000, 2000].map(|ms| first + ms));
        // One of five may lack it, two may not.
        assert!(read_all(&["14:19:16 a", "14:19:16 a", "14:19:16 a", "14:19:16 a", "b"]).is_some());
        assert!(read_all(&["14:19:16 a", "14:19:16 a", "14:19:16 a", "a", "b"]).is_none());
    }

    #[test]
    fn a_zone_counts_only_if_every_line_has_one() {
        let (utc, one) = ("2026-12-19T14:19:16Z a", "2026-12-19T14:19:16+01:00 a");
        assert_eq!(ms(&[utc, one, "", utc]), [NOON, NOON - 60 * MINUTE, NOON - 60 * MINUTE, NOON]);
        let without = "2026-12-19T14:19:16 a";
        assert_eq!(ms(&[utc, one, without]), [NOON; 3]);
        // It is cut out all the same.
        assert_eq!(cut(&[utc, one, without]).iter().filter(|(text, _)| text == "a").count(), 3);
        // A number is not a zone, nor is a name that only begins like one.
        assert_eq!(cut(&["2026-12-19 14:19:16 -01001 a"])[0].0, "-01001 a");
        assert_eq!(cut(&["2026-12-19 14:19:16 UTCX a"])[0].0, "UTCX a");
    }

    #[test]
    fn midnight_and_new_year() {
        let found = ms(&[
            "23:59:59", "00:00:01", "23:59:58", "00:00:02", "11:00:00", "23:00:00", "01:00:00",
        ]);
        let hour = 60 * MINUTE;
        let seconds = [-1000, 1000, -2000, 2000, 11 * hour, 23 * hour, 25 * hour];
        assert_eq!(found, seconds.map(|ms| DAY + ms));

        let found = ms(&[
            "Dec 31 23:59:59 a",
            "Jan  1 00:00:01 a",
            "Dec 31 23:59:58 a",
            "Jan  1 00:00:02 a",
        ]);
        let first = days(2001, 1, 1) * DAY;
        assert_eq!(found, [-1000, 1000, -2000, 2000].map(|ms| first + ms));
        // Two minutes back is only disorder.
        assert_eq!(ms(&["14:19", "14:17"]), [CLOCK - 16_000, CLOCK - 136_000]);
    }

    /// Deleting one line must not change how the others are read.
    #[test]
    fn one_line_less() {
        let mut lines = vec!["12-19 14:19:16.601 a"; 9];
        lines.extend(["Traceback:", "  12-18 14:19:16.601 b", "", "x 12-19 14:19:16.601 c"]);
        let whole = stamps(&lines);
        for at in 0..lines.len() {
            let (mut fewer, mut expected) = (lines.clone(), whole.clone());
            fewer.remove(at);
            expected.remove(at);
            assert_eq!(stamps(&fewer), expected);
        }
    }

    #[test]
    fn dates() {
        for (date, expected) in [
            ((1970, 1, 1), 0),
            ((1969, 12, 31), -1),
            ((2000, 2, 29), 11_016),
            ((2000, 3, 1), 11_017),
            ((2026, 12, 19), 20_806),
            ((0, 1, 1), -719_528),
        ] {
            assert_eq!(days(date.0, date.1, date.2), expected);
        }
    }

    #[test]
    fn garbage() {
        let bad: &[u8] = b"\xff\xfe[\x002026-12-19 14:19:16\xe2\x82";
        let stamp = Stamp { start: 4, end: 23, from: 4, to: 23 };
        assert_eq!(read(&[bad]).unwrap().stamp(bad), Some(stamp));
        // Every beginning of a line is read without a panic.
        let line = b"[Sat Dec 19 14:19:16.601 2026] 2026-12-19T14:19:16.601 +01:00] 14:19:16";
        for from in 0..line.len() {
            for to in from..=line.len() {
                let _ = read(&[&line[from..to]]);
            }
        }
        // Far into a long line nobody looks.
        let far = vec![b' '; NEAR].into_iter().chain(*b"14:19:16").collect::<Vec<u8>>();
        assert!(read(&[&far]).is_none());
        assert!(read(&[&far[1..]]).is_some());
    }

    #[test]
    fn a_time_is_moved_in_its_own_form() {
        let cases = [
            ("2026-12-31 23:59:58.601 x", 9000, "2027-01-01 00:00:07.601"),
            ("2024-02-28T23:59:59,5Z x", 1600, "2024-02-29T00:00:01,1Z"),
            ("2026-12-19 14:19:16.601234+01:00 x", -17_000, "2026-12-19 14:18:59.601000+01:00"),
            ("26/12/19 14:19:16 x", 86_400_000, "26/12/20 14:19:16"),
            ("Sat Dec 19 14:19:16 2026 x", 13 * 86_400_000, "Fri Jan  1 14:19:16 2027"),
            ("Dec  9 14:19:16 x", 86_400_000, "Dec 10 14:19:16"),
            ("Dec 31 14:19:16 x", 86_400_000, "Jan  1 14:19:16"),
            ("[19/Dec/2026:14:19:16 +0100] x", 1000, "19/Dec/2026:14:19:17 +0100"),
            ("19 Dec 2026 14:19:16.601 x", 400, "19 Dec 2026 14:19:17.001"),
            ("12-19 14:19:16.601 x", 1, "12-19 14:19:16.602"),
            ("I1219 14:19:16.601234 x", 1, "1219 14:19:16.602000"),
            ("261219 141916 x", 1000, "261219 141917"),
            ("1797689956.601 x", 1000, "1797689957.601"),
            ("1797689956601 x", 1000, "1797689957601"),
            ("23:59:59.9 x", 200, "00:00:00.1"),
            ("23:59 x", 60_000, "00:00"),
            // There is no year 10000, so the time stays as it is.
            ("9999-12-31 23:59:59 x", 1000, "9999-12-31 23:59:59"),
        ];
        for (line, later, expected) in cases {
            let times = read_all(&[line]).unwrap();
            let stamp = times.stamp(line.as_bytes()).unwrap();
            let at = |later| times.moment(line.as_bytes(), stamp, later).text;
            assert_eq!(at(later), expected);
            assert_eq!(at(0), &line[stamp.from as usize..stamp.to as usize]);
        }
    }

    #[test]
    fn two_moments_are_shown_as_one_stretch() {
        let shown = |line: &str, later: i64| {
            let times = read_all(&[line]).unwrap();
            let at =
                |later| times.moment(line.as_bytes(), times.stamp(line.as_bytes()).unwrap(), later);
            (at(0).braced(&at(later)), at(0).until(&at(later)))
        };
        let pair = |x: &str, y: &str| (String::from(x), String::from(y));
        assert_eq!(
            shown("2026-12-19 14:19:16.601 x", 9000),
            pair("2026-12-19 {14:19:16..14:19:25}", "2026-12-19 14:19:16 to 14:19:25")
        );
        assert_eq!(
            shown("2026-12-19 14:19:16.601 x", 50),
            pair("2026-12-19 {14:19:16}", "2026-12-19 14:19:16")
        );
        assert_eq!(
            shown("Thu Dec 31 23:59:59 2026 x", 1000),
            pair(
                "{Thu Dec 31 23:59:59 2026..Fri Jan  1 00:00:00 2027}",
                "Thu Dec 31 23:59:59 2026 to Fri Jan  1 00:00:00 2027"
            )
        );
        assert_eq!(
            shown("19/Dec/2026:14:19:16 +0100 x", 1000),
            pair(
                "19/Dec/2026:{14:19:16..14:19:17} +0100",
                "19/Dec/2026:14:19:16 +0100 to 14:19:17"
            )
        );
        assert_eq!(shown("1797689956.601 x", 1000).0, "{1797689956..1797689957}");
        assert_eq!(shown("23:59 x", 60_000).0, "{23:59..00:00}");
    }

    #[test]
    fn every_day_has_a_date() {
        for day in -800_000..3_000_000 {
            let (year, month, date) = date(day);
            assert_eq!(days(year, month, date), day);
            assert!((1..=12).contains(&month) && (1..=31).contains(&date));
        }
    }
}
