//! Cutting a line into words, slots and punctuation.

use alloc::vec::Vec;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    /// Spaces, punctuation, and what stands before a UUID. Always fixed.
    Mark,
    /// No digit in it. Fixed, until many different words are seen in its place.
    Word,
    /// It has a digit: a number, an address, an identifier. A slot.
    Value,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Piece<'a> {
    pub text: &'a [u8],
    pub shape: Shape,
}

const UUID: usize = 36;

/// What each byte is: a digit, another part of a word, or neither.
const DIGIT: u8 = 1;
const LETTER: u8 = 2;
const CLASS: [u8; 256] = {
    let mut all = [0; 256];
    let mut at = 0;
    while at < all.len() {
        let byte = at as u8;
        if byte.is_ascii_digit() {
            all[at] = DIGIT;
        } else if byte.is_ascii_alphabetic() || matches!(byte, b'_' | b'.' | b'-' | 128..) {
            all[at] = LETTER;
        }
        at += 1;
    }
    all
};

fn has_digit(text: &[u8]) -> bool {
    text.iter().any(u8::is_ascii_digit)
}

fn all_digits(text: &[u8]) -> bool {
    !text.is_empty() && text.iter().all(u8::is_ascii_digit)
}

/// The digits before and after the dot of `12.5`, or all digits and `None` for `-12`.
fn number(text: &[u8]) -> Option<(&[u8], Option<&[u8]>)> {
    let text = text.strip_prefix(b"-").unwrap_or(text);
    let mut parts = text.splitn(2, |&byte| byte == b'.');
    let (whole, fraction) = (parts.next()?, parts.next());
    (all_digits(whole) && fraction.is_none_or(all_digits)).then_some((whole, fraction))
}

pub fn is_fraction(text: &[u8]) -> bool {
    number(text).is_some_and(|(_, fraction)| fraction.is_some())
}

fn is_uuid(text: &[u8]) -> bool {
    text.len() == UUID
        && text.iter().enumerate().all(|(at, byte)| match at {
            8 | 13 | 18 | 23 => *byte == b'-',
            _ => byte.is_ascii_hexdigit(),
        })
}

/// Adds the pieces of `text` to `out`. Joined, they are the text again.
pub fn cut<'a>(text: &'a [u8], out: &mut Vec<Piece<'a>>) {
    let mut rest = text;
    while let Some(&first) = rest.first() {
        let is_mark = CLASS[usize::from(first)] == 0;
        let mut seen = 0;
        let is_over = |&byte: &u8| {
            let class = CLASS[usize::from(byte)];
            seen |= class;
            (class == 0) != is_mark
        };
        let end = rest.iter().position(is_over).unwrap_or(rest.len());
        let (run, next) = rest.split_at(end);
        rest = next;
        if is_mark {
            out.push(Piece { text: run, shape: Shape::Mark });
            continue;
        }
        // Dots at the end of a word are punctuation.
        let end = run.iter().rposition(|&byte| byte != b'.').map_or(1, |last| last + 1);
        match seen {
            DIGIT => out.push(Piece { text: run, shape: Shape::Value }),
            LETTER => out.push(Piece { text: &run[..end], shape: Shape::Word }),
            _ => cut_word(&run[..end], out),
        }
        if end < run.len() {
            out.push(Piece { text: &run[end..], shape: Shape::Mark });
        }
    }
}

/// `req-<uuid>` becomes a prefix and a UUID, `rdd_2_1` becomes its three parts, and `blk_-12` the
/// word `blk` and the number `-12`. The word has a digit in it.
fn cut_word<'a>(word: &'a [u8], out: &mut Vec<Piece<'a>>) {
    let value = |text| Piece { text, shape: Shape::Value };
    if number(word).is_some() {
        out.push(value(word));
        return;
    }
    if let Some((prefix, last)) = word.split_at_checked(word.len().saturating_sub(UUID))
        && is_uuid(last)
    {
        if !prefix.is_empty() {
            out.push(Piece { text: prefix, shape: Shape::Mark });
        }
        out.push(value(last));
        return;
    }
    let known = out.len();
    let mut rest = word;
    loop {
        // A minus sign after `_` belongs to the number.
        let sign = usize::from(
            rest.len() < word.len() && rest[0] == b'-' && {
                word[word.len() - rest.len() - 1] == b'_'
            },
        );
        let separator = |byte: &u8| matches!(byte, b'_' | b'-');
        let end = rest[sign..].iter().position(separator).map_or(rest.len(), |at| at + sign);
        let part = &rest[..end];
        let digits = all_digits(&part[sign..]);
        if !digits && (sign > 0 || part.is_empty() || has_digit(part)) {
            break;
        }
        out.push(Piece { text: part, shape: if digits { Shape::Value } else { Shape::Word } });
        if end == rest.len() {
            return;
        }
        out.push(Piece { text: &rest[end..=end], shape: Shape::Mark });
        rest = &rest[end + 1..];
        if rest.is_empty() {
            break;
        }
    }
    // Some part is a mixture, such as `r2d2`, so the word stays whole.
    out.truncate(known);
    out.push(value(word));
}

#[cfg(test)]
mod tests {
    use alloc::string::String;

    use super::*;

    /// The pieces, with `{}` around slots and `'` around words.
    fn shown(text: &str) -> String {
        let mut pieces = Vec::new();
        cut(text.as_bytes(), &mut pieces);
        let joined: Vec<u8> = pieces.iter().flat_map(|piece| piece.text).copied().collect();
        assert_eq!(joined, text.as_bytes());
        let mut out = String::new();
        for Piece { text, shape } in pieces {
            let (open, close) = match shape {
                Shape::Mark => ("", ""),
                Shape::Word => ("'", "'"),
                Shape::Value => ("{", "}"),
            };
            out.extend([open, core::str::from_utf8(text).unwrap(), close]);
        }
        out
    }

    #[test]
    fn cutting() {
        let cases = [
            ("", ""),
            ("job 9128 started", "'job' {9128} 'started'"),
            ("took 1.5s.", "'took' {1.5s}."),
            ("from 10.4.3.44:80", "'from' {10.4.3.44}:{80}"),
            ("rdd_2_1", "'rdd'_{2}_{1}"),
            ("rdd_2_x1", "{rdd_2_x1}"),
            ("r2d2 -5 -5.25 1.2.3", "{r2d2} {-5} {-5.25} {1.2.3}"),
            ("2026-12-19", "{2026}-{12}-{19}"),
            ("blk_-1234 blk_1234 a--1", "'blk'_{-1234} 'blk'_{1234} {a--1}"),
            ("blk_-x1 a_ _1 1_", "{blk_-x1} 'a_' {_1} {1_}"),
            ("- -- ... a.b", "'-' '--' '.'.. 'a.b'"),
            ("caf\u{e9}=\u{e9}1", "'caf\u{e9}'={\u{e9}1}"),
            (
                "req-0123abcd-0123-0123-0123-0123456789ab",
                "req-{0123abcd-0123-0123-0123-0123456789ab}",
            ),
            ("0123abcd-0123-0123-0123-0123456789ab", "{0123abcd-0123-0123-0123-0123456789ab}"),
        ];
        for (text, expected) in cases {
            assert_eq!(shown(text), expected);
        }
    }

    #[test]
    fn fractions() {
        let found = ["1.5", "-1.5", "15", "1.5.2", "1.", "a.5"].map(|x| is_fraction(x.as_bytes()));
        assert_eq!(found, [true, true, false, false, false, false]);
    }
}
