//! Cuts a line into words, values and punctuation.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    /// No digit in it.
    Word,
    /// Digits, with at most one dot and a leading minus.
    Number,
    /// Anything else with a digit in it: addresses, identifiers, versions.
    Code,
}

/// One piece of a line. `shape` is `None` for punctuation and spaces.
#[derive(Clone, Copy, Debug)]
pub struct Token<'a> {
    pub text: &'a str,
    pub shape: Option<Shape>,
}

fn all_digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit())
}

pub fn shape_of(s: &str) -> Shape {
    let mut parts = s.strip_prefix('-').unwrap_or(s).split('.');
    if !s.bytes().any(|c| c.is_ascii_digit()) {
        Shape::Word
    } else if parts.clone().count() <= 2 && parts.all(all_digits) {
        Shape::Number
    } else {
        Shape::Code
    }
}

fn is_uuid(s: &str) -> bool {
    let known = |c: u8| c.is_ascii_hexdigit() || c == b'-';
    s.len() == 36 && s.split('-').count() == 5 && s.bytes().all(known)
}

fn in_word(c: u8) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b'-') || c >= 128
}

pub fn tokens(line: &str) -> Vec<Token<'_>> {
    let bytes = line.as_bytes();
    let mut out = vec![];
    let mut at = 0;
    while at < bytes.len() {
        let start = at;
        let word = in_word(bytes[at]);
        while at < bytes.len() && in_word(bytes[at]) == word {
            at += 1;
        }
        if !word {
            out.push(punctuation(&line[start..at]));
            continue;
        }
        // Dots at the end of a word are punctuation.
        let mut end = at;
        while end > start + 1 && bytes[end - 1] == b'.' {
            end -= 1;
        }
        split_word(&line[start..end], &mut out);
        if end < at {
            out.push(punctuation(&line[end..at]));
        }
    }
    out
}

fn punctuation(text: &str) -> Token<'_> {
    Token { text, shape: None }
}

fn value(text: &str) -> Token<'_> {
    let shape = Some(shape_of(text));
    Token { text, shape }
}

/// `visit-<uuid>` becomes a prefix and a uuid; `oven_201_shelf_07` becomes its parts.
fn split_word<'a>(word: &'a str, out: &mut Vec<Token<'a>>) {
    if word.len() > 37 && word.is_char_boundary(word.len() - 36) {
        let (prefix, tail) = word.split_at(word.len() - 36);
        if is_uuid(tail) {
            out.push(punctuation(prefix));
            out.push(value(tail));
            return;
        }
    }
    let parts: Vec<&str> = word.split(['_', '-']).collect();
    let pure =
        |p: &&str| all_digits(p) || (!p.is_empty() && !p.bytes().any(|c| c.is_ascii_digit()));
    if shape_of(word) != Shape::Code || is_uuid(word) || parts.len() < 2 || !parts.iter().all(pure)
    {
        out.push(value(word));
        return;
    }
    let mut at = 0;
    for part in parts {
        if at > 0 {
            out.push(punctuation(&word[at - 1..at]));
        }
        out.push(value(part));
        at += part.len() + 1;
    }
}
