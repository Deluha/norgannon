//! What nor prints, to the byte, on every system.
//!
//! - Every screen in README.md and docs/command.md, in the folder examples/.
//! - Each log in score/files: `tests/cases/NAME/screen.txt` is the screen, and `json.txt` holds the
//!   length and a hash of what `nor NAME.log --audit --json` prints.
//!
//! To write them anew after a change that is meant: `NOR_BLESS=1 cargo test --test screens`. Then
//! read the difference.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn here(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(path)
}

fn is_blessed() -> bool {
    std::env::var_os("NOR_BLESS").is_some()
}

fn nor(folder: &Path, args: &[&str]) -> Vec<u8> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_nor"));
    let output = command.current_dir(folder).args(args).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&output.stderr), "", "{args:?}");
    output.stdout
}

/// FNV-1a. Not nor's own hash, which could be wrong in the same way.
fn hash(bytes: &[u8]) -> u64 {
    let step = |sum: u64, byte: &u8| (sum ^ u64::from(*byte)).wrapping_mul(0x100_0000_01b3);
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, step)
}

#[test]
fn every_case() {
    let (cases, logs) = (here("tests/cases"), here("score/files"));
    let mut folders: Vec<PathBuf> =
        fs::read_dir(cases).unwrap().map(|entry| entry.unwrap().path()).collect();
    folders.sort();
    assert_eq!(folders.len(), 9);
    for folder in folders {
        let name = folder.file_name().unwrap().to_str().unwrap();
        let log = &format!("{name}.log")[..];
        let screen = nor(&logs, &[log]);
        assert!(screen == nor(&logs, &[log]), "{name}: two runs differ");
        let json = nor(&logs, &[log, "--audit", "--json"]);
        let sum = format!("{} bytes, {:016x}\n", json.len(), hash(&json));
        for (file, found) in [("screen.txt", screen), ("json.txt", sum.into_bytes())] {
            let path = folder.join(file);
            if is_blessed() {
                fs::write(&path, &found).unwrap();
            }
            let expected = fs::read(&path).unwrap();
            let shown = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
            assert_eq!(shown(&found), shown(&expected), "{name}/{file}");
        }
    }
}

/// What a block in a document should say. Where it begins or ends with `...`, lines are left out.
fn quoted(block: &str, found: &str) -> String {
    let lines: Vec<&str> = found.lines().collect();
    let wanted = block.lines().count();
    let (from, to) = match (block.starts_with("...\n"), block.ends_with("\n...\n")) {
        (true, _) => (lines.len().saturating_sub(wanted - 1), lines.len()),
        (_, true) => (0, lines.len().min(wanted - 1)),
        _ => (0, lines.len()),
    };
    let text = lines[from..to].iter().map(|line| format!("{line}\n")).collect::<String>();
    match (from > 0, to < lines.len()) {
        (true, _) => format!("...\n{text}"),
        (_, true) => format!("{text}...\n"),
        _ => text,
    }
}

/// Every block that begins with `$ nor` is run as it stands. Tables and good runs are not built yet.
#[test]
fn every_screen_in_the_documents() {
    let notes = Path::new(env!("CARGO_TARGET_TMPDIR")).join("notes");
    fs::create_dir_all(&notes).unwrap();
    fs::write(notes.join("notes.txt"), "Buy milk.\nCall the plumber.\nWater the plants.\n")
        .unwrap();
    let mut tried = 0;
    for document in ["README.md", "docs/command.md"] {
        let text = fs::read_to_string(here(document)).unwrap();
        let mut out = String::new();
        for (at, block) in text.split("```").enumerate() {
            out += if at > 0 { "```" } else { "" };
            let command = block.strip_prefix("\n$ nor ").filter(|_| at % 2 == 1);
            let command = command.and_then(|block| block.split_once('\n'));
            let Some((line, expected)) = command else {
                out += block;
                continue;
            };
            if line.contains("--like") || line.contains(".csv") {
                out += block;
                continue;
            }
            let args: Vec<&str> = line.split(' ').collect();
            let folder = if args[0] == "notes.txt" { notes.clone() } else { here("examples") };
            let found = String::from_utf8(nor(&folder, &args)).unwrap();
            let found = quoted(expected, &found);
            if !is_blessed() {
                assert_eq!(found, expected, "{document}: nor {line}");
            }
            out += &format!("\n$ nor {line}\n{found}");
            tried += 1;
        }
        if is_blessed() {
            fs::write(here(document), out).unwrap();
        }
    }
    assert_eq!(tried, 9);
}
