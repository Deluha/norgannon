//! What one line is called when runs are compared: its text without whatever differs from run to
//! run. docs/compare.md section 1.

use alloc::vec::Vec;

use crate::tell::Piece;
use crate::time;

/// A part of a line.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Part<'a> {
    Text(&'a [u8]),
    /// It differs in every run. The name has this word in its place.
    Hidden(&'static [u8]),
    /// It is not even there in every run, so the name does not mention it. With the text around it.
    Optional(&'a [u8]),
}

/// The line without the time at its start, in two pieces.
pub fn without_time(line: &[u8]) -> [&[u8]; 2] {
    let text = match time::leading(line) {
        Some((from, to)) => [&line[..from], &line[to..]],
        None => [&[], line],
    };
    text[1]
        .iter()
        .rposition(|byte| !is_space(*byte))
        .map_or([text[0].trim_ascii_end(), b""], |last| [text[0], &text[1][..=last]])
}

/// Of the same mark, no more than so many behind one another count.
const FILLED: usize = 3;

/// Two lines with the same name say the same.
pub fn name(text: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::with_capacity(text.len());
    let parts = parts(text);
    let is_variable = parts.iter().any(|part| matches!(part, Part::Hidden(_)));
    for part in parts {
        match part {
            Part::Text(text) => {
                for &byte in text {
                    // `==== 3 passed in 9s ====` is filled up to the width of a terminal.
                    let is_filled = is_variable
                        && byte.is_ascii_punctuation()
                        && out.ends_with(&[byte; FILLED]);
                    match is_space(byte) {
                        true if out.last() == Some(&b' ') => {}
                        true => out.push(b' '),
                        false if is_filled => {}
                        false => out.push(byte),
                    }
                }
            }
            Part::Hidden(word) => out.extend(word),
            Part::Optional(_) => {}
        }
    }
    out.truncate(out.trim_ascii_end().len());
    out
}

/// The name with every run of digits hidden.
pub fn shape(name: &[u8]) -> Vec<u8> {
    hide_numbers(name, |text| text.iter().take_while(|byte| byte.is_ascii_digit()).count())
}

/// The same, but a version such as 1.2.3 is one number.
pub fn loose(name: &[u8]) -> Vec<u8> {
    hide_numbers(name, version)
}

fn hide_numbers(name: &[u8], length: impl Fn(&[u8]) -> usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(name.len());
    let mut at = 0;
    while let Some(&byte) = name.get(at) {
        if name[at..].starts_with(HEX) {
            // `wrote 999999 bytes` and `wrote 1000000 bytes` differ only in a number.
            out.push(b'0');
            at += HEX.len();
        } else if byte.is_ascii_digit() {
            out.push(b'0');
            at += length(&name[at..]);
        } else {
            out.push(byte);
            at += 1;
        }
    }
    out
}

/// How long the number is that begins here: digits, and more digits behind each point.
fn version(text: &[u8]) -> usize {
    let digits = |from: usize| text[from..].iter().take_while(|byte| byte.is_ascii_digit()).count();
    let mut end = digits(0);
    while end > 0 && text.get(end) == Some(&b'.') {
        match digits(end + 1) {
            0 => break,
            more => end += 1 + more,
        }
    }
    end
}

/// A line that is missing, as it may be shown: what differs from run to run is not known. With
/// `is_shape` no number is either, because the good runs do not agree on them.
pub fn pieces(text: &[u8], is_shape: bool) -> Vec<Piece> {
    let mut out: Vec<Piece> = Vec::new();
    for part in parts(text) {
        match part {
            Part::Text(text) if is_shape => {
                for token in tokens_of(text) {
                    match token {
                        Token::Text(text) => push_fixed(&mut out, text),
                        _ => push_unknown(&mut out),
                    }
                }
            }
            Part::Text(text) => push_fixed(&mut out, text),
            Part::Hidden(_) => push_unknown(&mut out),
            Part::Optional(_) => {
                push_fixed(&mut out, b" (");
                push_unknown(&mut out);
                push_fixed(&mut out, b")");
            }
        }
    }
    out
}

fn push_fixed(out: &mut Vec<Piece>, text: &[u8]) {
    match out.last_mut() {
        Some(Piece::Fixed(last)) => last.extend(text),
        _ => out.push(Piece::Fixed(text.to_vec())),
    }
}

fn push_unknown(out: &mut Vec<Piece>) {
    if out.last() != Some(&Piece::Unknown) {
        out.push(Piece::Unknown);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Token<'a> {
    Text(&'a [u8]),
    Number(&'a [u8]),
    /// A number so long that it may be a hash.
    Long,
    Hidden,
}

/// Cuts a text into numbers and what stands between them.
fn tokens_of(text: &[u8]) -> Vec<Token<'_>> {
    let mut out = Vec::new();
    let (mut from, mut at) = (0, 0);
    while at < text.len() {
        let length = version(&text[at..]);
        if length == 0 {
            at += 1;
            continue;
        }
        if from < at {
            out.push(Token::Text(&text[from..at]));
        }
        out.push(Token::Number(&text[at..at + length]));
        at += length;
        from = at;
    }
    if from < text.len() {
        out.push(Token::Text(&text[from..]));
    }
    out
}

/// What became of a line that differs only in its numbers: `added 812 -> 815 packages in {?}`. The
/// numbers that changed come in pairs.
pub fn change(old: &[u8], new: &[u8]) -> Vec<Piece> {
    let tokens = |text| -> Vec<Token> {
        let of = |part| match part {
            Part::Text(text) => tokens_of(text),
            Part::Hidden(HEX) => Vec::from([Token::Long]),
            Part::Hidden(_) => Vec::from([Token::Hidden]),
            Part::Optional(_) => Vec::new(),
        };
        parts(text).into_iter().flat_map(of).collect()
    };
    let is_number = |token: &Token| matches!(token, Token::Number(_) | Token::Long);
    let mut numbers = tokens(old).into_iter().filter(is_number);
    let mut out = Vec::new();
    for token in tokens(new) {
        match token {
            Token::Text(text) => push_fixed(&mut out, text),
            Token::Hidden => push_unknown(&mut out),
            Token::Long => {
                numbers.next();
                push_unknown(&mut out);
            }
            Token::Number(new) => {
                if let Some(Token::Number(old)) = numbers.next().filter(|old| *old != token) {
                    push_fixed(&mut out, old);
                    push_fixed(&mut out, b" -> ");
                }
                push_fixed(&mut out, new);
            }
        }
    }
    out
}

fn is_space(byte: u8) -> bool {
    byte.is_ascii_whitespace() || byte == 0x0b
}

/// A letter, a digit, an underscore, or any part of a longer character.
fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte > 127
}

/// Cuts a line where something begins that differs from run to run. No part depends on any other
/// line.
fn parts(text: &[u8]) -> Vec<Part<'_>> {
    let mut out = Vec::new();
    if let Some(region) = region(text) {
        return Vec::from([Part::Text(&text[..text.len() - region]), Part::Hidden(b"<region>")]);
    }
    // Up to here the text is cut already.
    let (mut done, mut at) = (0, 0);
    while let Some(&byte) = text.get(at) {
        if is_space(byte) || byte == b'(' {
            let spaces = text[at..].iter().take_while(|byte| is_space(**byte)).count();
            let begin = at + spaces;
            let optional = bracketed_duration(&text[begin..]);
            if let Some(length) = optional {
                out.extend((done < at).then(|| Part::Text(&text[done..at])));
                out.push(Part::Optional(&text[at..begin + length]));
                (at, done) = (begin + length, begin + length);
                continue;
            }
            if let Some(length) = percentage(&text[begin..]).filter(|_| spaces > 0) {
                // Without its spaces `[ 99%]` is the same as `[100%]`.
                let is_padding = at == 0 || matches!(text[at - 1], b'[' | b'(');
                let end = if is_padding { at } else { at + 1 };
                out.extend((done < end).then(|| Part::Text(&text[done..end])));
                out.push(Part::Hidden(PERCENT));
                (at, done) = (begin + length, begin + length);
                continue;
            }
            at += spaces.max(1);
            continue;
        }
        if let Some(length) = bar(&text[at..]) {
            out.extend((done < at).then(|| Part::Text(&text[done..at])));
            out.push(Part::Hidden(b"<bar>"));
            (at, done) = (at + length, at + length);
            continue;
        }
        let is_start = at == 0 || byte == b'[' || !is_word(text[at - 1]);
        if !is_start {
            at += 1;
            continue;
        }
        match hidden(text, at) {
            Some((length, word)) => {
                out.extend((done < at).then(|| Part::Text(&text[done..at])));
                out.push(Part::Hidden(word));
                (at, done) = (at + length, at + length);
            }
            None => at += 1,
        }
    }
    out.extend((done < text.len()).then(|| Part::Text(&text[done..])));
    out
}

const PERCENT: &[u8] = b"<percent>";
const HEX: &[u8] = b"<hex>";

/// `Region: westus2`: GitHub starts its log with the place where the machine stands, and that is a
/// matter of luck. How long the last word is.
fn region(text: &[u8]) -> Option<usize> {
    let at = text.windows(8).position(|word| word == b"Region: ")?;
    let is_start = at == 0 || text[at - 1] == b'\t';
    let place = &text[at + 8..];
    (is_start && !place.is_empty() && place.iter().all(u8::is_ascii_alphanumeric))
        .then_some(place.len())
}

/// What begins here and differs from run to run: its length, and the word for it.
fn hidden(text: &[u8], at: usize) -> Option<(usize, &'static [u8])> {
    let rest = &text[at..];
    if !is_word(rest[0]) {
        return worker(rest).map(|length| (length, &b"<worker>"[..]));
    }
    if let Some(end) = time::end_of_time(text, at) {
        return Some((end - at, b"<time>"));
    }
    if rest[0].is_ascii_digit() {
        // Before an identifier: a duration may have seven digits too.
        if let Some(length) = duration(rest) {
            return Some((length, b"<duration>"));
        }
        if let Some(length) = percentage(rest) {
            return Some((length, PERCENT));
        }
    }
    identifier(rest).map(|length| (length, HEX))
}

/// A UUID, a hash, an address in memory.
fn identifier(text: &[u8]) -> Option<usize> {
    let word = |from: usize| {
        let word = &text[from..];
        &word[..word.iter().take_while(|byte| is_word(**byte)).count()]
    };
    let first = word(0);
    if let Some(digits) = first.strip_prefix(b"0x") {
        return (!digits.is_empty() && digits.iter().all(u8::is_ascii_hexdigit))
            .then_some(first.len());
    }
    if !is_hex(first) {
        return None;
    }
    if first.len() == 8 {
        let mut end = 8;
        let is_uuid = [4, 4, 4, 12].into_iter().all(|length| {
            // GitHub writes some paths with every mark escaped.
            end += usize::from(text[end..].starts_with(b"\\-"));
            let is_next = text.get(end) == Some(&b'-') && {
                let word = word(end + 1);
                word.len() == length && is_hex(word)
            };
            end += 1 + length;
            is_next
        });
        if is_uuid {
            return Some(end);
        }
    }
    // A short commit hash has seven characters, and one in 27 of them has digits only.
    (first.len() >= 7 && first.iter().any(u8::is_ascii_digit)).then_some(first.len())
}

/// Hexadecimal digits, with small or with capital letters.
fn is_hex(word: &[u8]) -> bool {
    !word.is_empty()
        && word.iter().all(u8::is_ascii_hexdigit)
        && !(word.iter().any(u8::is_ascii_lowercase) && word.iter().any(u8::is_ascii_uppercase))
}

/// A bar that grows, drawn with the blocks from U+2580 to U+259F.
fn bar(text: &[u8]) -> Option<usize> {
    let (blocks, _) = text.as_chunks();
    let count = blocks.iter().take_while(|x| matches!(x, [0xe2, 0x96, 0x80..=0x9f])).count();
    (count > 0).then_some(3 * count)
}

/// `[gw3]`, a label of one of several test workers.
fn worker(text: &[u8]) -> Option<usize> {
    let digits = text.strip_prefix(b"[gw")?;
    let count = digits.iter().take_while(|byte| byte.is_ascii_digit()).count();
    (count > 0 && digits.get(count) == Some(&b']')).then_some(3 + count + 1)
}

/// `(12ms)` or `(in 3s)`.
fn bracketed_duration(text: &[u8]) -> Option<usize> {
    let inside = text.strip_prefix(b"(")?;
    let inside = inside.strip_prefix(b"in ").unwrap_or(inside);
    let end = duration(inside)?;
    (inside.get(end) == Some(&b')')).then_some(text.len() - inside.len() + end + 1)
}

/// The names of the units, a longer one before one that is the start of it.
const UNITS: [&[u8]; 20] = [
    b"ns",
    b"us",
    "\u{b5}s".as_bytes(),
    "\u{3bc}s".as_bytes(),
    b"ms",
    b"seconds",
    b"second",
    b"secs",
    b"sec",
    b"minutes",
    b"minute",
    b"mins",
    b"min",
    b"hours",
    b"hour",
    b"hrs",
    b"hr",
    b"s",
    b"m",
    b"h",
];

/// `12 ms`, or several of them behind one another: `1m 3s`.
fn duration(text: &[u8]) -> Option<usize> {
    let is_free = |end: usize| text.get(end).is_none_or(|&byte| !is_word(byte));
    let mut end = 0;
    let mut whole = None;
    loop {
        // `1m3s` and `1m 3s`
        let from = end + usize::from(whole.is_some() && text.get(end) == Some(&b' '));
        let Some(next) = number(&text[from..]).and_then(|length| {
            let at = from + length;
            let at = at + usize::from(text.get(at) == Some(&b' '));
            let is_unit = |unit: &&&[u8]| {
                let end = at + unit.len();
                text[at..].starts_with(unit)
                    && text.get(end).is_none_or(|&byte| !is_word(byte) || byte.is_ascii_digit())
            };
            UNITS.iter().find(is_unit).map(|unit| at + unit.len())
        }) else {
            return whole.flatten();
        };
        end = next;
        whole = Some(if is_free(end) { Some(end) } else { whole.flatten() });
    }
}

/// `42%`, `42.5 %`
fn percentage(text: &[u8]) -> Option<usize> {
    let length = number(text)?;
    let length = length + usize::from(text.get(length) == Some(&b' '));
    (text.get(length) == Some(&b'%')).then_some(length + 1)
}

/// More groups of three digits than this are no number.
const GROUPS: usize = 6;

/// Digits, perhaps in threes with commas, perhaps with a fraction.
fn number(text: &[u8]) -> Option<usize> {
    let digits = |from: usize| text[from..].iter().take_while(|byte| byte.is_ascii_digit()).count();
    let mut end = digits(0);
    if end == 0 {
        return None;
    }
    // A long list of such numbers must not be read to its end again from each of them.
    for _ in 0..GROUPS {
        if text.get(end) != Some(&b',') || digits(end + 1) != 3 {
            break;
        }
        end += 4;
    }
    if text.get(end) == Some(&b'.') && digits(end + 1) > 0 {
        end += 1 + digits(end + 1);
    }
    Some(end)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::string::String;

    fn named(line: &str) -> String {
        let [before, after] = without_time(line.as_bytes());
        String::from_utf8(name(&[before, after].concat())).unwrap()
    }

    fn shown(pieces: &[Piece]) -> String {
        let text = |piece: &Piece| match piece {
            Piece::Unknown => "{?}".into(),
            Piece::Fixed(text) | Piece::Value(text) => String::from_utf8(text.clone()).unwrap(),
        };
        pieces.iter().map(text).collect()
    }

    #[test]
    fn names() {
        let cases = [
            ("test\tMigrate\t2026-12-01T09:00:09.8350580Z applied 42", "test Migrate applied 42"),
            ("2026-12-01T09:00:09.83Z   indented", " indented"),
            ("[2026-12-01 09:00:09] x", "x"),
            ("09:00:09 x", "x"),
            ("at 2026-12-01T09:00:09Z, x", "at <time>, x"),
            ("took 09:00:09", "took <time>"),
            ("run 7d444840-9dc0-11d1-b245-5ffdce74fad2 ok", "run <hex> ok"),
            (r"a\-7d444840\-9dc0\-11d1\-b245\-5ffdce74fad2\.x", r"a\-<hex>\.x"),
            ("sha256:c67444a44326", "sha256:<hex>"),
            ("HEAD is now at f22e53a", "HEAD is now at <hex>"),
            ("HEAD is now at 1234567", "HEAD is now at <hex>"),
            ("123456 rows", "123456 rows"),
            ("the facade defaced", "the facade defaced"),
            ("at 0x7ffe12 in x", "at <hex> in x"),
            ("Compiled in 1m 3s", "Compiled in <duration>"),
            ("Compiled in 58.21s", "Compiled in <duration>"),
            ("1h2m3s", "<duration>"),
            ("took 1,234 ms.", "took <duration>."),
            ("took 12 \u{b5}s", "took <duration>"),
            ("12 mails", "12 mails"),
            ("3 shards", "3 shards"),
            ("3s_x", "3s_x"),
            ("set up\tRegion: westus2", "set up Region: <region>"),
            ("no Region: westus2", "no Region: westus2"),
            ("[gw3] [ 42%] PASSED a", "<worker> [<percent>] PASSED a"),
            ("a\t  b   c", "a b c"),
            ("==== 3 passed in 9s ====", "=== 3 passed in <duration> ==="),
            ("==== 3 passed ====", "==== 3 passed ===="),
            ("== 3 passed in 10s ===", "== 3 passed in <duration> ==="),
            (" 7/90 [\u{2593}\u{2593}\u{2591}\u{2591}]   7%", " 7/90 [<bar>] <percent>"),
            ("v1.2.3 (a)", "v1.2.3 (a)"),
        ];
        for (line, expected) in cases {
            assert_eq!(named(line), expected, "{line}");
        }
    }

    /// The first trap of docs/compare.md section 1.
    #[test]
    fn padded_percentages_are_equal() {
        assert_eq!(named("[ 99%] Linking"), named("[100%] Linking"));
        assert_eq!(named("[  5%] Linking"), named("[100%] Linking"));
        assert_eq!(named("done: 5%"), named("done: 100%"));
    }

    /// The second one.
    #[test]
    fn a_line_may_have_a_duration_or_not() {
        assert_eq!(named("PASS adds item"), named("PASS adds item (12ms)"));
        assert_eq!(named("PASS adds item"), named("PASS adds item (12 ms)"));
        assert_eq!(named("PASS adds item"), named("PASS adds item (in 1m 3s)"));
        assert_ne!(named("PASS adds item"), named("PASS adds item (12 items)"));
    }

    #[test]
    fn numbers() {
        assert_eq!(shape(b"a 1.22.3 b4"), b"a 0.0.0 b0");
        assert_eq!(loose(b"a 1.22.3 b4. 5"), b"a 0 b0. 0");
        assert_eq!(shape(&name(b"wrote 1000000 bytes")), shape(&name(b"wrote 999999 bytes")));
        assert_eq!(named("took 1234567 ns"), named("took 987654 ns"));
    }

    #[test]
    fn what_varies_is_not_claimed() {
        let missing = |text: &str, is_shape| shown(&pieces(text.as_bytes(), is_shape));
        assert_eq!(missing("applied 0042_ledger (11 ms)", false), "applied 0042_ledger ({?})");
        assert_eq!(missing("[ 99%] in 3s, 4 left", false), "[{?}] in {?}, 4 left");
        assert_eq!(missing("at  99%", false), "at {?}");
        assert_eq!(missing("v1.2.3 has 4 (3s)", true), "v{?} has {?} ({?})");
    }

    #[test]
    fn changes() {
        let changed = |old: &str, new: &str| shown(&change(old.as_bytes(), new.as_bytes()));
        assert_eq!(
            changed("added 812 packages in 12s", "added 815 packages in 9 ms"),
            "added 812 -> 815 packages in {?}"
        );
        assert_eq!(changed("a 1 b 1234567 c 2", "a 1 b 5 c 3"), "a 1 b 5 c 2 -> 3");
        assert_eq!(changed("a 1 b 5 c 2", "a 1 b 1234567 c 3"), "a 1 b {?} c 2 -> 3");
        assert_eq!(changed("a 1.2.3 b 4 (2s)", "a 1.3 b 4"), "a 1.2.3 -> 1.3 b 4");
    }
}
