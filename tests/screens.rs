//! What nor prints about each log in score/files, to the byte, on every system.
//!
//! `tests/cases/NAME/screen.txt` is the screen, and `json.txt` holds the length and a hash of what
//! `nor NAME.log --audit --json` prints. To write them anew after a change that is meant:
//! `NOR_BLESS=1 cargo test --test screens`. Then read the difference.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn nor(name: &str, flags: &[&str]) -> Vec<u8> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("score/files");
    let mut command = Command::new(env!("CARGO_BIN_EXE_nor"));
    let output = command.current_dir(folder).arg(format!("{name}.log")).args(flags).output();
    let output = output.unwrap();
    assert_eq!(String::from_utf8_lossy(&output.stderr), "");
    output.stdout
}

/// FNV-1a. Not nor's own hash, which could be wrong in the same way.
fn hash(bytes: &[u8]) -> u64 {
    let step = |sum: u64, byte: &u8| (sum ^ u64::from(*byte)).wrapping_mul(0x100_0000_01b3);
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, step)
}

#[test]
fn every_case() {
    let cases = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cases");
    let mut folders: Vec<PathBuf> =
        fs::read_dir(cases).unwrap().map(|entry| entry.unwrap().path()).collect();
    folders.sort();
    assert_eq!(folders.len(), 9);
    for folder in folders {
        let name = folder.file_name().unwrap().to_str().unwrap();
        let screen = nor(name, &[]);
        assert!(screen == nor(name, &[]), "{name}: two runs differ");
        let json = nor(name, &["--audit", "--json"]);
        let sum = format!("{} bytes, {:016x}\n", json.len(), hash(&json));
        for (file, found) in [("screen.txt", screen), ("json.txt", sum.into_bytes())] {
            let path = folder.join(file);
            if std::env::var_os("NOR_BLESS").is_some() {
                fs::write(&path, &found).unwrap();
            }
            let expected = fs::read(&path).unwrap();
            let shown = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
            assert_eq!(shown(&found), shown(&expected), "{name}/{file}");
        }
    }
}
