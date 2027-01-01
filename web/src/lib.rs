//! nor for a file that a visitor opens on the page. docs/code.md section 8.
//!
//! The page writes a name and a file into the memory of this program, lets it read them, and asks
//! questions. Every answer is text, and lies at `output()`. One copy of the program reads one file.
//!
//! This is the only crate that may use `unsafe`, and it needs little of it: names for the functions
//! that the page calls, and one function of the page that is called from here. Nothing here follows
//! a raw pointer. `input` and `output` only tell the page where a buffer begins.
//!
//! The names are given only where there is no operating system. Elsewhere, which means in tests, a
//! function called `read` would take the place of the system's own.

use std::cell::RefCell;

use norgannon::name::{command, compressed, shown};
use norgannon::{Findings, Look, Options, Part, Problem, examine, from_utf16};

/// What text from the clipboard is called. It has no file, so no name can be typed in again.
const PASTED: &str = "pasted text";

/// What `read` says.
const READ: u32 = 0;
const EMPTY: u32 = 1;
const NOT_TEXT: u32 = 2;
const COMPRESSED: u32 = 3;
const TOO_LONG: u32 = 4;

#[derive(Default)]
struct Engine {
    /// The name and then the file, as the page writes them, until they are read.
    input: Vec<u8>,
    /// So many bytes of the input are the name.
    name: usize,
    found: Option<Found>,
    /// Why the file cannot be examined.
    problem: String,
    output: String,
}

struct Found {
    /// It borrows the file, which is never given back: this program ends with its file.
    findings: Findings<'static>,
    name: String,
    /// The start of a command that looks at the same file again.
    again: String,
}

thread_local! {
    static ENGINE: RefCell<Engine> = RefCell::default();
}

#[cfg(target_arch = "wasm32")]
mod page {
    #[link(wasm_import_module = "env")]
    unsafe extern "C" {
        // SAFETY: the page gets a number and gives nothing back. It has to leave this program alone
        // until `read` is done, and it does: one thread runs both.
        pub safe fn progress(percent: u32);
    }
}

fn progress(percent: u32) {
    #[cfg(target_arch = "wasm32")]
    page::progress(percent);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = percent;
}

// SAFETY, for the names of the four functions: a name must not be used twice. In WebAssembly there
// is no system library with a `read` of its own, and no other crate here gives names.

/// Room for a name and a file, one after the other. The page fills it before it calls `read`, and
/// does not touch it afterwards.
#[cfg_attr(target_arch = "wasm32", unsafe(no_mangle))]
pub extern "C" fn input(name: usize, file: usize) -> *mut u8 {
    ENGINE.with_borrow_mut(|engine| {
        // What was read before is forgotten.
        *engine = Engine { input: vec![0; name + file], name, ..Engine::default() };
        engine.input.as_mut_ptr()
    })
}

/// Examines the input and keeps what was found. Option 1 reads a CSV as plain lines. Gives 0 if it
/// worked, 1 if the file is empty, 2 if it is not text, 3 if it is compressed, and 4 if it has too
/// many lines.
#[cfg_attr(target_arch = "wasm32", unsafe(no_mangle))]
pub extern "C" fn read(options: u32) -> u32 {
    ENGINE.with_borrow_mut(|engine| engine.read(options & 1 == 1))
}

/// Puts an answer at `output()` and gives its length. Lines are counted from 1.
///
/// | `what` | |
/// |---|---|
/// | 0 | The JSON of `nor FILE --json`. If the file could not be read, the sentence that says why |
/// | 1 | The screen of `nor FILE` |
/// | 2 | One letter for each line: r, n or v |
/// | 3 | What holds this line, as in `held_by` of the JSON, or `null` in a CSV |
/// | 4 | This line, safe to print |
/// | 5 | The record of this line: `[first,last,"row"]`, or `"header"`, or `"none"` |
///
/// Any other question gets no answer.
#[cfg_attr(target_arch = "wasm32", unsafe(no_mangle))]
pub extern "C" fn ask(what: u32, line: u32) -> usize {
    ENGINE.with_borrow_mut(|engine| {
        // The old answer goes first: two large ones may not fit.
        engine.output = String::new();
        engine.output = engine.answer(what, line);
        engine.output.len()
    })
}

/// Where the last answer begins. It stays there until the next question.
#[cfg_attr(target_arch = "wasm32", unsafe(no_mangle))]
pub extern "C" fn output() -> *const u8 {
    ENGINE.with_borrow(|engine| engine.output.as_ptr())
}

impl Engine {
    fn read(&mut self, lines: bool) -> u32 {
        // Never given back, so that the findings may borrow from it for as long as they like.
        let input: &'static [u8] = std::mem::take(&mut self.input).leak();
        let (name, file) = input.split_at(self.name.min(input.len()));
        let (name, mut again) = match name {
            [] => (PASTED.into(), "nor FILE".into()),
            name => (shown(name), command(name)),
        };
        // The same order as in the command.
        if file.starts_with(&[0x1f, 0x8b]) {
            self.problem = compressed(&name);
            return COMPRESSED;
        }
        let text = match from_utf16(file) {
            Some(text) => text.into_bytes().leak(),
            None => file,
        };
        let options = Options { lines, progress: Some(&progress), ..Options::default() };
        match examine(text, &options) {
            Ok(findings) => {
                if lines {
                    again += " --lines";
                }
                self.found = Some(Found { findings, name, again });
                READ
            }
            Err(problem) => {
                let kind = match &problem {
                    Problem::Empty => EMPTY,
                    Problem::Binary { .. } => NOT_TEXT,
                    // The others need good runs to compare with.
                    _ => TOO_LONG,
                };
                self.problem = problem.placed_in(file).message(&name);
                kind
            }
        }
    }

    fn answer(&self, what: u32, line: u32) -> String {
        let Some(Found { findings, name, again }) = &self.found else {
            return if what == 0 { self.problem.clone() } else { String::new() };
        };
        match what {
            0 => findings.json(name, false),
            1 => findings.screen(&Look { name, again, width: None, colour: false }),
            2 => findings.letters(),
            3 => findings.held_by(line).unwrap_or_else(|| "null".into()),
            4 => findings.line(line).unwrap_or_default(),
            5 => {
                let (first, last, part) = findings.record(line);
                let part = match part {
                    Part::Header => "header",
                    Part::Row => "row",
                    Part::Nothing => "none",
                };
                format!("[{first},{last},\"{part}\"]")
            }
            _ => String::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Opens a file as the page does, but for the page's own way into the memory.
    fn open(name: &str, file: &[u8], options: u32) -> u32 {
        assert!(!input(name.len(), file.len()).is_null());
        ENGINE.with_borrow_mut(|engine| {
            engine.input.copy_from_slice(&[name.as_bytes(), file].concat());
        });
        read(options)
    }

    fn answer(what: u32, line: u32) -> String {
        let length = ask(what, line);
        ENGINE.with_borrow(|engine| {
            assert_eq!((engine.output.as_ptr(), engine.output.len()), (output(), length));
            engine.output.clone()
        })
    }

    #[test]
    fn what_cannot_be_read() {
        for (file, kind, problem) in [
            (&b""[..], EMPTY, "x.log is empty"),
            (b"a\0", NOT_TEXT, "x.log looks binary (zero byte at position 1). Nothing was read."),
            (
                b"\xff\xfea\0\0\0",
                NOT_TEXT,
                "x.log looks binary (zero byte at position 4). Nothing was read.",
            ),
            (b"\x1f\x8b\x08", COMPRESSED, "x.log is compressed. Try: zcat x.log | nor"),
        ] {
            assert_eq!(open("x.log", file, 0), kind);
            assert_eq!(answer(0, 0), problem);
            assert_eq!((1..6).map(|what| answer(what, 1)).collect::<String>(), "");
        }
        // Nothing was given at all.
        assert_eq!(read(0), EMPTY);
    }

    #[test]
    fn pasted_text_has_no_name_to_type() {
        let table: String = (10..30).map(|day| format!("2026-01-{day},{day}\n")).collect();
        let table = format!("date,units\n{table}");
        assert_eq!(open("", table.as_bytes(), 0), READ);
        assert!(answer(0, 0).starts_with(r#"{"schema":1,"file":"pasted text","format":"csv""#));
        assert_eq!(open("", table.as_bytes(), 1), READ);
        assert!(answer(0, 0).starts_with(r#"{"schema":1,"file":"pasted text","format":"log""#));
        let again = |name: &str, options| {
            open(name, b"a\n", options);
            ENGINE.with_borrow(|engine| engine.found.as_ref().unwrap().again.clone())
        };
        assert_eq!(again("", 0), "nor FILE");
        assert_eq!(again("", 1), "nor FILE --lines");
        assert_eq!(again("my sales.csv", 1), "nor 'my sales.csv' --lines");
    }

    #[test]
    fn lines_and_their_records() {
        // Odd records are allowed only after the first hundred.
        let rows: String = (0..110).map(|row| format!("row {row},x\n")).collect();
        let file =
            format!("# a note\ndate,\"na\nme\"\n\n{rows}1,\"two\n\nlines\"\n1,2,3\n\r\n\"open\n");
        assert_eq!(open("x.csv", file.as_bytes(), 0), READ);
        let records: Vec<String> =
            [1, 2, 3, 4, 5, 114, 115, 116, 117, 118, 119, 120, 121, 0, u32::MAX]
                .map(|line| answer(5, line))
                .into();
        let expected = [
            "[1,1,\"none\"]",
            "[2,3,\"header\"]",
            "[2,3,\"header\"]",
            "[4,4,\"none\"]",
            "[5,5,\"row\"]",
            "[114,114,\"row\"]",
            "[115,117,\"row\"]",
            "[115,117,\"row\"]",
            "[115,117,\"row\"]",
            "[118,118,\"row\"]",
            "[119,119,\"none\"]",
            // A quote that is never closed takes the last newline with it, but there is no line 121.
            "[120,120,\"row\"]",
            "[121,121,\"none\"]",
            "[0,0,\"none\"]",
            "[4294967295,4294967295,\"none\"]",
        ];
        assert_eq!(records, expected);
        assert_eq!(answer(3, 5), "null");
        assert_eq!(answer(4, 117), "lines\"");

        // In a log a blank line is a line like any other.
        assert_eq!(open("x.log", b"a\x1b\r\n\nb", 0), READ);
        assert_eq!([1, 2, 3, 4, 0].map(|line| answer(4, line)), [r"a\x1b", "", "b", "", ""]);
        assert_eq!(answer(5, 2), "[2,2,\"row\"]");
        assert_eq!(answer(2, 0), "vvv");
        assert_eq!(answer(3, 1), r#"{"reasons":[],"more":0}"#);
        assert_eq!([0, 4].map(|line| answer(3, line)), ["null"; 2]);
        assert_eq!(answer(6, 1), "");
    }
}
