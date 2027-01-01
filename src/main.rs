//! The nor command: arguments, reading the file, exit codes.
#![forbid(unsafe_code)]

use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::io::{self, ErrorKind, IsTerminal, Read, Write};
use std::path::Path;
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, Instant};

use lexopt::{Arg, Parser};
use norgannon::{Look, Options, Problem, examine, printable};

const HELP: &str = "\
nor: grep for what isn't there

Usage: nor FILE                     what is missing, and what could be
       nor FILE --like GOOD...      what good runs have and this one lacks
       command | nor                read a pipe

FILE is a log or a CSV. Use - to read a pipe together with --like.

  --like GOOD...   learn from these files instead of from FILE
  --why CODE       show all the evidence behind one report
  --ignore CODE    leave out a report you know is false (repeatable)
  --audit          print every line marked rebuild, notice or vanish
  --lines          read a CSV as plain lines, not as a table
  --json           print everything as one JSON object
  --color WHEN     auto, always or never
  -h, --help       -V, --version

Exit code: 0 nothing missing, 1 something missing, 2 nor could not do the job.
nor never changes a file and never uses the network.
";

const VERSION: &str = concat!("norgannon ", env!("CARGO_PKG_VERSION"), "\n");

/// The largest file nor reads, in bytes.
const MOST: u64 = 4 << 30;

/// The start of a file, enough to refuse a compressed or a binary one without reading the rest.
const HEAD: u64 = 8 * 1024;

/// Whoever waits longer than this is told how far nor is.
const PATIENCE: Duration = Duration::from_secs(1);

const STDIN: &str = "standard input";

enum Ask {
    Print(&'static str),
    Check(Args),
}

#[derive(Default)]
struct Args {
    /// `None` if not given; `-` is standard input.
    file: Option<OsString>,
    like: Vec<OsString>,
    why: Option<String>,
    ignore: Vec<String>,
    audit: bool,
    lines: bool,
    json: bool,
    color: Color,
}

#[derive(Default)]
enum Color {
    #[default]
    Auto,
    Always,
    Never,
}

fn main() -> ExitCode {
    run().unwrap_or_else(|message| {
        complain(&format!("nor: {message}\n"));
        ExitCode::from(2)
    })
}

/// An error is a message for the person, and means exit code 2.
fn run() -> Result<ExitCode, String> {
    let args = match arguments(Parser::from_env())? {
        Ask::Print(text) => return print(text).map(|()| ExitCode::SUCCESS),
        Ask::Check(args) => args,
    };
    if !args.like.is_empty() && args.file.is_none() {
        return Err("no file to check. Put it first: nor bad.log --like good.log".into());
    }
    if args.like.iter().any(|good| good == "-") {
        return Err("only the file to check can be a pipe: command | nor - --like good.log".into());
    }
    let path = args.file.as_deref().filter(|file| *file != "-");
    if args.file.is_none() && io::stdin().is_terminal() {
        complain(HELP);
        return Ok(ExitCode::from(2));
    }

    let (bytes, typed, short) = match path {
        Some(path) => {
            let typed = shown(path);
            let short = Path::new(path).file_name().map_or_else(|| typed.clone(), shown);
            let bytes = open(path, &typed).map_err(|message| match args.like.is_empty() {
                // The comparison must not get lost on the way.
                false if message == compressed(&typed) => format!("{message} - --like GOOD..."),
                _ => message,
            });
            (bytes?, typed, short)
        }
        None => (read(io::stdin().lock(), STDIN, 0, MOST)?, STDIN.into(), STDIN.into()),
    };
    let text = from_utf16(&bytes).map(String::into_bytes);
    let good = args.like.iter().map(Good::read).collect::<Result<Vec<Good>, _>>()?;
    let like: Vec<norgannon::Good> = good.iter().map(Good::as_seen).collect();
    let ignore: Vec<&str> = args.ignore.iter().map(String::as_str).collect();
    let started = Instant::now();
    let progress = |percent| {
        if started.elapsed() >= PATIENCE {
            complain(&format!("\rreading... {percent}%"));
        }
    };
    let options = Options {
        ignore: &ignore,
        lines: args.lines,
        like: &like,
        progress: if io::stderr().is_terminal() { Some(&progress) } else { None },
    };
    let findings = examine(text.as_deref().unwrap_or(&bytes), &options);
    if options.progress.is_some() && started.elapsed() >= PATIENCE {
        complain("\r                \r");
    }
    let findings = findings.map_err(|problem| {
        let (problem, bytes, name) = match problem {
            Problem::Good { at, problem } => (*problem, &good[at].bytes, &good[at].name),
            problem => (problem, &bytes, &typed),
        };
        // The place in the file that the person has, not in the converted text.
        match (problem, zero_in_utf16(bytes).filter(|_| is_utf16(bytes))) {
            (Problem::Binary { .. }, Some(at)) => Problem::Binary { at }.message(name),
            (problem, _) => problem.message(name),
        }
    })?;

    for code in ignore.iter().filter(|code| !findings.ignored(code)) {
        let code = printable(code.as_bytes());
        complain(&format!(
            "nor: --ignore {code} did nothing: no line of this file has that code\n"
        ));
    }
    let again = again(path, &good, args.lines);
    let look = Look { name: &short, again: &again, width: width(), colour: colour(&args.color) };
    if let Some(code) = &args.why {
        let Some(evidence) = findings.why(code, &look) else {
            let code = printable(code.as_bytes());
            return Err(format!("no report has the code {code} in this file"));
        };
        print(&evidence)?;
        return Ok(ExitCode::SUCCESS);
    }
    if args.json {
        print(&(findings.json(&short, args.audit) + "\n"))?;
    } else if args.audit {
        print(&findings.marks(&look))?;
    } else {
        print(&findings.screen(&look))?;
    }
    Ok(ExitCode::from(u8::from(!args.audit && findings.missing() > 0)))
}

fn arguments(mut parser: Parser) -> Result<Ask, String> {
    let mut args = Args::default();
    while let Some(arg) = parser.next().map_err(misused)? {
        match arg {
            Arg::Short('h') | Arg::Long("help") => return Ok(Ask::Print(HELP)),
            Arg::Short('V') | Arg::Long("version") => return Ok(Ask::Print(VERSION)),
            Arg::Long("like") => args.like.extend(parser.values().map_err(misused)?),
            Arg::Long("why") => args.why = Some(value(&mut parser)?),
            Arg::Long("ignore") => args.ignore.push(value(&mut parser)?),
            Arg::Long("audit") => args.audit = true,
            Arg::Long("lines") => args.lines = true,
            Arg::Long("json") => args.json = true,
            Arg::Long("color") => {
                args.color = match value(&mut parser)?.as_str() {
                    "auto" => Color::Auto,
                    "always" => Color::Always,
                    "never" => Color::Never,
                    other => {
                        let other = printable(other.as_bytes());
                        return Err(format!("--color takes auto, always or never, not {other}"));
                    }
                }
            }
            Arg::Value(file) if args.file.is_none() => args.file = Some(file),
            Arg::Value(_) => {
                let hint = "For rotated logs: cat app.log.1 app.log | nor";
                return Err(format!("one file at a time. {hint}"));
            }
            Arg::Long(name) => return Err(unknown(&format!("--{name}"))),
            Arg::Short(letter) => return Err(unknown(&format!("-{letter}"))),
        }
    }
    Ok(Ask::Check(args))
}

fn value(parser: &mut Parser) -> Result<String, String> {
    parser.value().map(|value| shown(&value)).map_err(misused)
}

fn unknown(option: &str) -> String {
    format!("unknown option {}. See nor --help", printable(option.as_bytes()))
}

fn misused(error: lexopt::Error) -> String {
    let problem = match error {
        lexopt::Error::MissingValue { option: Some(option) } => format!("{option} needs a value"),
        lexopt::Error::UnexpectedValue { option, .. } => format!("{option} takes no value"),
        other => other.to_string(),
    };
    format!("{}. See nor --help", printable(problem.as_bytes()))
}

/// Text from the command line. Only text that is not UTF-8 is escaped here, because it cannot be
/// kept as it is. Everything else is escaped when it is printed.
fn shown(text: &OsStr) -> String {
    text.to_str().map_or_else(|| printable(text.as_encoded_bytes()), String::from)
}

fn colour(asked: &Color) -> bool {
    match asked {
        Color::Always => true,
        Color::Never => false,
        Color::Auto => {
            let refused = std::env::var_os("NO_COLOR").is_some_and(|value| !value.is_empty());
            !refused && io::stdout().is_terminal()
        }
    }
}

/// The start of a command that looks at the same file again.
fn again(path: Option<&OsStr>, good: &[Good], lines: bool) -> String {
    let mut command = match path {
        Some(path) if is_plain(path) => format!("nor {}", shell_word(&shown(path))),
        Some(_) => "nor FILE".into(),
        None if good.is_empty() => "... | nor".into(),
        None => "... | nor -".into(),
    };
    if !good.is_empty() {
        command += " --like";
        match good.iter().all(|run| run.is_plain) {
            true => good.iter().for_each(|run| command += &format!(" {}", shell_word(&run.name))),
            false => command += " GOOD...",
        }
    }
    if lines { command + " --lines" } else { command }
}

/// Typed in again, an escaped character would be another name.
fn is_plain(path: &OsStr) -> bool {
    path.to_str().is_some_and(|name| printable(name.as_bytes()) == name)
}

/// A good run, as it was read.
struct Good {
    name: String,
    bytes: Vec<u8>,
    /// Only if it was UTF-16.
    text: Option<Vec<u8>>,
    /// It can be typed in again as it is shown.
    is_plain: bool,
}

impl Good {
    fn read(path: &OsString) -> Result<Good, String> {
        let name = shown(path);
        let bytes = open(path, &name).map_err(|message| {
            if message != compressed(&name) {
                return message;
            }
            // Only the file to check can be a pipe.
            let name = printable(name.as_bytes());
            format!("{name} is compressed. Unpack it first: gunzip -k {}", shell_word(&name))
        })?;
        let text = from_utf16(&bytes).map(String::into_bytes);
        Ok(Good { name, bytes, text, is_plain: is_plain(path) })
    }

    fn as_seen(&self) -> norgannon::Good<'_> {
        norgannon::Good { name: &self.name, bytes: self.text.as_deref().unwrap_or(&self.bytes) }
    }
}

/// How many characters fit into one line of the terminal. `None` if the output is no terminal, or if
/// nobody can say. Rust's own library cannot ask the terminal, so this asks `stty`, which every
/// Linux and macOS has.
fn width() -> Option<usize> {
    if !io::stdout().is_terminal() {
        return None;
    }
    let number = |text: &str| text.trim().parse().ok().filter(|&width| width > 0);
    if let Some(width) = std::env::var("COLUMNS").ok().and_then(|text| number(&text)) {
        return Some(width);
    }
    let terminal = File::open("/dev/tty").ok()?;
    let mut stty = Command::new("/bin/stty");
    let size = stty.arg("size").stdin(terminal).stderr(Stdio::null()).output().ok()?;
    // Rows, then columns.
    number(std::str::from_utf8(&size.stdout).ok()?.split_whitespace().nth(1)?)
}

fn open(path: &OsStr, name: &str) -> Result<Vec<u8>, String> {
    // Asked before opening, because Windows cannot open a folder and gives a misleading reason.
    let about = fs::metadata(path).map_err(|error| unreadable(name, error.kind()))?;
    if about.is_dir() {
        return Err(unreadable(name, ErrorKind::IsADirectory));
    }
    if about.len() > MOST {
        return Err(too_large(name, Some(about.len())));
    }
    let file = File::open(path).map_err(|error| unreadable(name, error.kind()))?;
    read(file, name, about.len(), MOST)
}

/// Reads everything, but never much more than `most` bytes: a pipe does not say how long it is.
/// `size` is only a guess, which saves memory when it is right.
fn read(from: impl Read, name: &str, size: u64, most: u64) -> Result<Vec<u8>, String> {
    let failed = |error: io::Error| unreadable(name, error.kind());
    let mut from = from.take(most.saturating_add(1));
    let mut bytes = Vec::new();
    from.by_ref().take(HEAD).read_to_end(&mut bytes).map_err(failed)?;
    if bytes.starts_with(&[0x1f, 0x8b]) {
        return Err(compressed(name));
    }
    if bytes.contains(&0) && !is_utf16(&bytes) {
        // The library refuses this as binary, so the rest is not worth reading.
        return Ok(bytes);
    }
    let rest = usize::try_from(size).unwrap_or(usize::MAX).saturating_sub(bytes.len());
    bytes.try_reserve_exact(rest).map_err(|_| unreadable(name, ErrorKind::OutOfMemory))?;
    from.read_to_end(&mut bytes).map_err(failed)?;
    if bytes.len() as u64 > most { Err(too_large(name, None)) } else { Ok(bytes) }
}

/// Our own words, because the system's differ from one system to the next.
fn unreadable(name: &str, kind: ErrorKind) -> String {
    let name = printable(name.as_bytes());
    match kind {
        ErrorKind::NotFound | ErrorKind::NotADirectory | ErrorKind::InvalidFilename => {
            format!("{name}: no such file")
        }
        ErrorKind::IsADirectory => format!("{name} is a folder. nor checks one file at a time."),
        ErrorKind::PermissionDenied => format!("{name}: permission denied"),
        ErrorKind::OutOfMemory => format!("{name} does not fit in memory"),
        _ => format!("{name} could not be read"),
    }
}

fn too_large(name: &str, size: Option<u64>) -> String {
    let name = printable(name.as_bytes());
    let size = size.map_or("over 4 GiB".into(), |size| {
        // Rounded up, so that a file just over the limit is not called 4.0 GiB.
        let tenths = (u128::from(size) * 10).div_ceil(1 << 30);
        format!("{}.{} GiB", tenths / 10, tenths % 10)
    });
    format!("{name} is {size}. nor reads up to 4 GiB. Split it by time and check each part.")
}

fn compressed(name: &str) -> String {
    if name == STDIN {
        return format!("{name} is compressed. Unpack it first: zcat app.log.gz | nor");
    }
    let (name, word) = (printable(name.as_bytes()), shell_word(&printable(name.as_bytes())));
    format!("{name} is compressed. Try: zcat {word} | nor")
}

/// A file name that is safe to paste into a shell: `a; reboot.gz` must not run anything.
fn shell_word(name: &str) -> String {
    let dash = if name.starts_with('-') { "./" } else { "" };
    if name.chars().all(|c| c.is_alphanumeric() || "/._-+:,=@%".contains(c)) {
        format!("{dash}{name}")
    } else {
        format!("'{dash}{}'", name.replace('\'', r"'\''"))
    }
}

fn is_utf16(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xff, 0xfe]) || bytes.starts_with(&[0xfe, 0xff])
}

/// The text of a UTF-16 file that starts with a byte-order mark, or `None` for any other file.
/// What is not a character, such as half of one at the end, becomes U+FFFD.
fn from_utf16(bytes: &[u8]) -> Option<String> {
    if !is_utf16(bytes) {
        return None;
    }
    let unit = if bytes[0] == 0xff { u16::from_le_bytes } else { u16::from_be_bytes };
    let (pairs, half) = bytes[2..].as_chunks();
    let units = pairs.iter().map(|&pair| unit(pair));
    let mut text: String =
        char::decode_utf16(units).map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER)).collect();
    if !half.is_empty() {
        text.push(char::REPLACEMENT_CHARACTER);
    }
    Some(text)
}

/// Where the first zero character of a UTF-16 file begins, in bytes.
fn zero_in_utf16(bytes: &[u8]) -> Option<u64> {
    bytes.as_chunks().0.iter().position(|pair| *pair == [0, 0]).map(|unit| 2 * unit as u64)
}

fn print(text: &str) -> Result<(), String> {
    let mut out = io::stdout().lock();
    match out.write_all(text.as_bytes()).and_then(|()| out.flush()) {
        // The reader has seen enough, as in `nor x | head`.
        Err(error) if error.kind() == ErrorKind::BrokenPipe => Ok(()),
        Err(_) => Err("the output could not be written".into()),
        Ok(()) => Ok(()),
    }
}

fn complain(text: &str) {
    // If standard error is closed there is nobody left to tell.
    let _ = io::stderr().write_all(text.as_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pipe_is_cut_off_at_the_limit() {
        assert_eq!(read(&b"12345"[..], "x", 0, 5), Ok(b"12345".to_vec()));
        let refused =
            "x is over 4 GiB. nor reads up to 4 GiB. Split it by time and check each part.";
        assert_eq!(read(&b"123456"[..], "x", 0, 5), Err(refused.into()));
        assert_eq!(read(io::repeat(b'a'), "x", 0, 3 * HEAD), Err(refused.into()));
    }

    #[test]
    fn a_binary_file_is_not_read_to_its_end() {
        assert_eq!(read(io::repeat(0), "x", 0, MOST).map(|bytes| bytes.len()), Ok(HEAD as usize));
    }

    #[test]
    fn sizes_are_rounded_up() {
        let start = |size| too_large("x", Some(size)).split(". ").next().map(String::from);
        assert_eq!(start(MOST + 1).as_deref(), Some("x is 4.1 GiB"));
        assert_eq!(start(5 << 30).as_deref(), Some("x is 5.0 GiB"));
        assert_eq!(start(u64::MAX).as_deref(), Some("x is 17179869184.0 GiB"));
    }

    #[test]
    fn a_suggested_command_is_safe_to_paste() {
        assert_eq!(shell_word("logs/app-1.log.gz"), "logs/app-1.log.gz");
        assert_eq!(shell_word("a; reboot.gz"), "'a; reboot.gz'");
        assert_eq!(shell_word("it's.gz"), r"'it'\''s.gz'");
        assert_eq!(shell_word("-f.gz"), "./-f.gz");
    }

    #[test]
    fn utf16() {
        assert_eq!(from_utf16(b"\xff\xfea\0\n\0").as_deref(), Some("a\n"));
        assert_eq!(from_utf16(b"\xfe\xff\0a\xd8\x3d\xde\0").as_deref(), Some("a\u{1f600}"));
        assert_eq!(from_utf16(b"\xff\xfea\0\x3d\xd8b").as_deref(), Some("a\u{fffd}\u{fffd}"));
        assert_eq!(from_utf16(b"a\0"), None);
    }
}
