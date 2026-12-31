//! The input table of docs/code.md section 5: what changes the exit code or the number of lines.

mod common;

use std::fs::{self, File};

use common::{Folder, good, refused};

#[test]
fn a_path() {
    let dir = Folder::new("a_path");
    dir.put("app.log", "one\ntwo\n");
    assert_eq!(dir.nor(&["app.log"]), good("app.log  2 lines\n"));
    // Reading changes nothing.
    assert_eq!(fs::read(dir.0.join("app.log")).unwrap(), b"one\ntwo\n");
}

#[test]
fn a_pipe() {
    let dir = Folder::new("a_pipe");
    let expected = good("standard input  3 lines\n");
    assert_eq!(dir.pipe(b"a\nb\nc\n", &["-"]), expected);
    assert_eq!(dir.pipe(b"a\nb\nc\n", &[] as &[&str]), expected);
    let long = "a line\n".repeat(100_000);
    assert_eq!(dir.pipe(long.as_bytes(), &["-"]), good("standard input  100,000 lines\n"));
}

#[test]
fn windows_line_endings() {
    let dir = Folder::new("windows_line_endings");
    dir.put("app.log", "one\r\ntwo\r\n");
    assert_eq!(dir.nor(&["app.log"]), good("app.log  2 lines\n"));
    let marked = "vanish       1  one\nvanish       2  two\n";
    assert_eq!(dir.nor(&["app.log", "--audit"]), good(marked));
}

#[test]
fn a_utf8_mark() {
    let dir = Folder::new("a_utf8_mark");
    dir.put("app.log", b"\xef\xbb\xbfone\ntwo\n");
    assert_eq!(dir.nor(&["app.log"]), good("app.log  2 lines\n"));
    let marked = "vanish       1  one\nvanish       2  two\n";
    assert_eq!(dir.nor(&["app.log", "--audit"]), good(marked));
    dir.put("mark.log", b"\xef\xbb\xbf");
    assert_eq!(dir.nor(&["mark.log"]), refused("mark.log is empty"));
}

#[test]
fn utf16() {
    let dir = Folder::new("utf16");
    // The second letter has the byte of a newline in it, which must not end the line.
    let units: Vec<u16> = "\u{feff}a \u{10a}\r\nb\r\n".encode_utf16().collect();
    let little: Vec<u8> = units.iter().flat_map(|unit| unit.to_le_bytes()).collect();
    let big: Vec<u8> = units.iter().flat_map(|unit| unit.to_be_bytes()).collect();
    for bytes in [little, big] {
        dir.put("app.log", &bytes);
        assert_eq!(dir.nor(&["app.log"]), good("app.log  2 lines\n"));
        let marked = "vanish       1  a \u{10a}\nvanish       2  b\n";
        assert_eq!(dir.nor(&["app.log", "--audit"]), good(marked));
        assert_eq!(dir.pipe(&bytes, &["-"]), good("standard input  2 lines\n"));
    }
}

#[test]
fn bytes_that_are_not_utf8() {
    let dir = Folder::new("bytes_that_are_not_utf8");
    dir.put("app.log", b"caf\xe9\n\xff\n");
    assert_eq!(dir.nor(&["app.log"]), good("app.log  2 lines\n"));
    let marked = "vanish       1  caf\\xe9\nvanish       2  \\xff\n";
    assert_eq!(dir.nor(&["app.log", "--audit"]), good(marked));
}

#[test]
fn a_zero_byte() {
    let dir = Folder::new("a_zero_byte");
    let mut bytes = vec![b'a'; 10_000];
    bytes[8191] = 0;
    dir.put("dump.bin", &bytes);
    let message = "dump.bin looks binary (zero byte at position 8191). Nothing was read.";
    assert_eq!(dir.nor(&["dump.bin"]), refused(message));
    bytes[8191] = b'a';
    bytes[8192] = 0;
    dir.put("dump.bin", &bytes);
    assert_eq!(dir.nor(&["dump.bin"]), good("dump.bin  1 line\n"));
}

#[test]
fn gzip() {
    let dir = Folder::new("gzip");
    let bytes = b"\x1f\x8b\x08\x00\x00\x00\x00\x00";
    dir.put("app.log.gz", bytes);
    let message = "app.log.gz is compressed. Try: zcat app.log.gz | nor";
    assert_eq!(dir.nor(&["app.log.gz"]), refused(message));
    let message = "standard input is compressed. Unpack it first: zcat app.log.gz | nor";
    assert_eq!(dir.pipe(bytes, &["-"]), refused(message));
}

#[test]
fn no_newline_at_the_end() {
    let dir = Folder::new("no_newline_at_the_end");
    dir.put("app.log", "one\ntwo");
    assert_eq!(dir.nor(&["app.log"]), good("app.log  2 lines\n"));
}

#[test]
fn over_4_gib() {
    let dir = Folder::new("over_4_gib");
    let path = dir.0.join("big.log");
    // Only the size is set, so almost nothing is written.
    File::create(&path).unwrap().set_len((4 << 30) + 1).unwrap();
    let ran = dir.nor(&["big.log"]);
    fs::remove_file(&path).unwrap();
    let message =
        "big.log is 4.1 GiB. nor reads up to 4 GiB. Split it by time and check each part.";
    assert_eq!(ran, refused(message));
}

#[test]
fn a_zero_in_utf16_is_shown_where_it_is_in_the_file() {
    let dir = Folder::new("a_zero_in_utf16");
    dir.put("app.log", b"\xff\xfea\0b\0\0\0c\0");
    let message = "app.log looks binary (zero byte at position 6). Nothing was read.";
    assert_eq!(dir.nor(&["app.log"]), refused(message));
}
