//! Lines, and making them safe to print.

use alloc::borrow::Cow;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use memchr::{memchr, memchr_iter};

use crate::Problem;

/// A zero byte in this many bytes at the start means that the file is not text.
const HEAD: usize = 8 * 1024;

/// The file without its byte-order mark, if it is text that can be learned from.
pub fn open(file: &[u8]) -> Result<&[u8], Problem> {
    let text = file.strip_prefix(b"\xef\xbb\xbf").unwrap_or(file);
    if text.is_empty() {
        return Err(Problem::Empty);
    }
    match memchr(0, &file[..file.len().min(HEAD)]) {
        Some(at) => Err(Problem::Binary { at: at as u64 }),
        None => Ok(text),
    }
}

pub fn is_utf16(file: &[u8]) -> bool {
    file.starts_with(&[0xff, 0xfe]) || file.starts_with(&[0xfe, 0xff])
}

/// The text of a UTF-16 file that starts with a byte-order mark, or `None` for any other file.
/// What is not a character, such as half of one at the end, becomes U+FFFD.
pub fn from_utf16(file: &[u8]) -> Option<String> {
    if !is_utf16(file) {
        return None;
    }
    let unit = if file[0] == 0xff { u16::from_le_bytes } else { u16::from_be_bytes };
    let (pairs, half) = file[2..].as_chunks();
    let units = pairs.iter().map(|&pair| unit(pair));
    let mut text: String =
        char::decode_utf16(units).map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER)).collect();
    if !half.is_empty() {
        text.push(char::REPLACEMENT_CHARACTER);
    }
    Some(text)
}

/// Where the first zero character of a UTF-16 file begins, in bytes. `None` for any other file.
pub fn zero_in_utf16(file: &[u8]) -> Option<u64> {
    let mut pairs = file.as_chunks().0.iter().filter(|_| is_utf16(file));
    pairs.position(|pair| *pair == [0, 0]).map(|unit| 2 * unit as u64)
}

/// How many lines there are. A last line without a newline counts too.
pub fn count(text: &[u8], limit: u32) -> Result<u32, Problem> {
    let half = usize::from(text.last().is_some_and(|&last| last != b'\n'));
    let lines = u32::try_from(memchr_iter(b'\n', text).count() + half).ok();
    lines.filter(|&lines| lines <= limit).ok_or(Problem::TooLong { limit })
}

/// Every so many lines, the place where one begins is kept.
const STEP: usize = 64;

/// Finds a line by its number without going through the whole file.
pub struct Index(Vec<usize>);

impl Index {
    pub fn new(text: &[u8]) -> Index {
        let ends = memchr_iter(b'\n', text).map(|end| end + 1);
        Index(core::iter::once(0).chain(ends).step_by(STEP).collect())
    }

    /// The line with this number, counted from 1, without its ending.
    pub fn line<'a>(&self, text: &'a [u8], number: u32) -> Option<&'a [u8]> {
        let at = (number as usize).checked_sub(1)?;
        lines(&text[*self.0.get(at / STEP)?..]).nth(at % STEP)
    }
}

/// The lines without their endings, `\n` or `\r\n`.
pub fn lines(text: &[u8]) -> impl Iterator<Item = &[u8]> {
    let mut rest = text;
    core::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let Some(end) = memchr(b'\n', rest) else {
            return Some(core::mem::take(&mut rest));
        };
        let line = &rest[..end];
        rest = &rest[end + 1..];
        Some(line.strip_suffix(b"\r").unwrap_or(line))
    })
}

/// The text without the codes with which programs colour their lines. Each begins with an escape
/// character and a bracket, and ends with a letter.
pub fn without_colour(text: &[u8]) -> Cow<'_, [u8]> {
    let mut out = Vec::new();
    // Up to here the text is copied, or left out.
    let mut done = 0;
    for start in memchr_iter(0x1b, text) {
        let Some(code) = text[start..].strip_prefix(b"\x1b[") else { continue };
        let Some(last) = code.iter().position(|byte| !matches!(byte, b' '..=b'?')) else {
            break;
        };
        if matches!(code[last], b'@'..=b'~') {
            out.extend(&text[done..start]);
            done = start + 2 + last + 1;
        }
    }
    if done == 0 {
        return Cow::Borrowed(text);
    }
    out.extend(&text[done..]);
    Cow::Owned(out)
}

/// Text from a file, or the name of one, made safe to print in a terminal.
///
/// `\x9b` stands for a byte: a control character, or a byte that is not UTF-8. `\u{202e}` stands
/// for a longer character that is invisible or turns the text around. Everything else stays,
/// tabs too.
pub fn printable(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    push_printable(&mut out, bytes);
    out
}

pub fn push_printable(out: &mut String, bytes: &[u8]) {
    for chunk in bytes.utf8_chunks() {
        for c in chunk.valid().chars() {
            match c {
                '\t' => out.push(c),
                _ if !is_hostile(c) => out.push(c),
                _ if c.is_ascii() => out.push_str(&format!("\\x{:02x}", u32::from(c))),
                _ => out.push_str(&format!("\\u{{{:x}}}", u32::from(c))),
            }
        }
        for byte in chunk.invalid() {
            out.push_str(&format!("\\x{byte:02x}"));
        }
    }
}

/// Characters that steer a terminal, change the direction of the text, or cannot be seen. The two
/// that choose between a plain and a coloured emoji are let through: ordinary text has them.
pub fn is_hostile(c: char) -> bool {
    c.is_control()
        || matches!(c,
            '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}'
            | '\u{180b}'..='\u{180f}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}' | '\u{3164}' | '\u{fe00}'..='\u{fe0d}' | '\u{feff}'
            | '\u{ffa0}' | '\u{fff0}'..='\u{fffb}' | '\u{1bca0}'..='\u{1bca3}'
            | '\u{1d173}'..='\u{1d17a}' | '\u{e0000}'..='\u{e0fff}')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours() {
        let cases: [(&[u8], &[u8]); 6] = [
            (b"plain", b"plain"),
            (b"\x1b[32m12:00\x1b[0m ok\n\x1b[1;31mx", b"12:00 ok\nx"),
            (b"\x1b[\x1b[32mx", b"\x1b[x"),
            (b"\x1b[3\n2m", b"\x1b[3\n2m"),
            (b"\x1b]0;x\x07 \x1b[3", b"\x1b]0;x\x07 \x1b[3"),
            (b"\x1b[K", b""),
        ];
        for (text, expected) in cases {
            assert_eq!(&*without_colour(text), expected);
        }
    }

    #[test]
    fn opening() {
        assert_eq!(open(b"a"), Ok(&b"a"[..]));
        assert_eq!(open(b"\xef\xbb\xbfa"), Ok(&b"a"[..]));
        assert_eq!(open(b""), Err(Problem::Empty));
        assert_eq!(open(b"\xef\xbb\xbf"), Err(Problem::Empty));
        assert_eq!(open(b"\0"), Err(Problem::Binary { at: 0 }));
        assert_eq!(open(b"\xef\xbb\xbfa\0"), Err(Problem::Binary { at: 4 }));
    }

    #[test]
    fn counting() {
        let cases: [(&[u8], u32); 6] =
            [(b"", 0), (b"a", 1), (b"a\n", 1), (b"\n", 1), (b"a\r\n\r\nb", 3), (b"\n\n", 2)];
        for (text, expected) in cases {
            assert_eq!(count(text, 3), Ok(expected));
            assert_eq!(lines(text).count(), expected as usize);
        }
        assert_eq!(count(b"a\nb\nc\nd", 3), Err(Problem::TooLong { limit: 3 }));
    }

    #[test]
    fn a_line_is_found_by_its_number() {
        for (count, end) in [(1, ""), (63, "\n"), (64, "\n"), (65, ""), (200, "\r\n")] {
            let text: Vec<String> = (1..=count).map(|n| format!("line {n}")).collect();
            let text = text.join("\r\n") + end;
            let index = Index::new(text.as_bytes());
            for n in 1..=count {
                let expected = format!("line {n}");
                assert_eq!(index.line(text.as_bytes(), n), Some(expected.as_bytes()));
            }
            assert_eq!(index.line(text.as_bytes(), 0), None);
            assert_eq!(index.line(text.as_bytes(), count + 1), None);
            assert_eq!(index.line(text.as_bytes(), u32::MAX), None);
        }
    }

    #[test]
    fn utf16() {
        assert_eq!(from_utf16(b"\xff\xfea\0\n\0").as_deref(), Some("a\n"));
        assert_eq!(from_utf16(b"\xfe\xff\0a\xd8\x3d\xde\0").as_deref(), Some("a\u{1f600}"));
        assert_eq!(from_utf16(b"\xff\xfea\0\x3d\xd8b").as_deref(), Some("a\u{fffd}\u{fffd}"));
        assert_eq!(from_utf16(b"a\0"), None);
        assert_eq!(zero_in_utf16(b"\xff\xfea\0\0\0"), Some(4));
        assert_eq!(zero_in_utf16(b"a\0\0\0"), None);
    }

    #[test]
    fn line_endings_are_cut() {
        let found: Vec<&[u8]> = lines(b"a\r\nb\n\rc\r\r\nd\r").collect();
        assert_eq!(found, [&b"a"[..], b"b", b"\rc\r", b"d\r"]);
    }

    #[test]
    fn printing() {
        let cases: [(&[u8], &str); 9] = [
            ("plain\tcaf\u{e9} \u{1f600}".as_bytes(), "plain\tcaf\u{e9} \u{1f600}"),
            (b"\x1b[31m\x07\r\n\0\x7f", r"\x1b[31m\x07\x0d\x0a\x00\x7f"),
            (b"caf\xe9 \xff\xfe", r"caf\xe9 \xff\xfe"),
            (b"cut \xe2\x82", r"cut \xe2\x82"),
            ("\u{9b}31m\u{85}".as_bytes(), r"\u{9b}31m\u{85}"),
            ("a\u{202e}b\u{2066}c\u{200f}".as_bytes(), r"a\u{202e}b\u{2066}c\u{200f}"),
            ("\u{2714}\u{fe0f}".as_bytes(), "\u{2714}\u{fe0f}"),
            ("\u{3164}\u{34f}\u{e0101}".as_bytes(), r"\u{3164}\u{34f}\u{e0101}"),
            ("\u{200b}\u{2028}\u{feff}\u{e0041}".as_bytes(), r"\u{200b}\u{2028}\u{feff}\u{e0041}"),
        ];
        for (bytes, expected) in cases {
            assert_eq!(printable(bytes), expected);
            assert_eq!(printable(expected.as_bytes()), expected);
        }
    }
}
