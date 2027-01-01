//! The input table of docs/code.md section 5: what changes the exit code or the number of lines.

mod common;

use std::fs::{self, File};

use common::{Folder, few, good, jobs, refused};

#[test]
fn a_path() {
    let dir = Folder::new("a_path");
    dir.put("app.log", "one\ntwo\n");
    assert_eq!(dir.nor(&["app.log"]), good(&few("app.log  2 lines")));
    // Reading changes nothing.
    assert_eq!(fs::read(dir.0.join("app.log")).unwrap(), b"one\ntwo\n");
}

#[test]
fn a_pipe() {
    let dir = Folder::new("a_pipe");
    let expected = good(&few("standard input  3 lines"));
    assert_eq!(dir.pipe(b"a\nb\nc\n", &["-"]), expected);
    assert_eq!(dir.pipe(b"a\nb\nc\n", &[] as &[&str]), expected);
    let long = "a line\n".repeat(100_000);
    assert_eq!(dir.pipe(long.as_bytes(), &["-"]), good(&few("standard input  100,000 lines")));
}

#[test]
fn windows_line_endings() {
    let dir = Folder::new("windows_line_endings");
    dir.put("app.log", "one\r\ntwo\r\n");
    assert_eq!(dir.nor(&["app.log"]), good(&few("app.log  2 lines")));
    let marked = "vanish       1  one\nvanish       2  two\n";
    assert_eq!(dir.nor(&["app.log", "--audit"]), good(marked));
}

/// The same answer for the same lines, however they are written down.
#[test]
fn the_form_of_a_file_changes_nothing_that_is_learned() {
    let dir = Folder::new("the_form_of_a_file");
    let text = jobs(60, &[122]).join("\n") + "\n";
    dir.put("app.log", &text);
    let expected = dir.nor(&["app.log", "--json", "--audit"]);
    assert!(expected.1.contains(r#""missing":1,"reports":[{"label":"missing""#), "{}", expected.1);
    assert!(expected.1.contains("rrrr"), "{}", expected.1);

    let windows = text.replace('\n', "\r\n");
    let marked = format!("\u{feff}{text}");
    let coloured = text.replace("job", "\u{1b}[1;32mjob\u{1b}[0m");
    let units: Vec<u8> = marked.encode_utf16().flat_map(u16::to_le_bytes).collect();
    for bytes in [windows.as_bytes(), marked.as_bytes(), coloured.as_bytes(), &units] {
        dir.put("app.log", bytes);
        assert_eq!(dir.nor(&["app.log", "--json", "--audit"]), expected);
    }
    // Bytes that are not UTF-8 are part of a word like any other.
    let latin: Vec<u8> = text.chars().map(|c| c as u8).collect();
    dir.put("app.log", latin);
    let (_, out, _) = dir.nor(&["app.log", "--json", "--audit"]);
    let marks = |json: &str| {
        let marks = json.split_once(r#""marks":""#).unwrap().1;
        marks.split_once('"').unwrap().0.to_string()
    };
    assert_eq!(marks(&out), marks(&expected.1));
}

#[test]
fn a_utf8_mark() {
    let dir = Folder::new("a_utf8_mark");
    dir.put("app.log", b"\xef\xbb\xbfone\ntwo\n");
    assert_eq!(dir.nor(&["app.log"]), good(&few("app.log  2 lines")));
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
        assert_eq!(dir.nor(&["app.log"]), good(&few("app.log  2 lines")));
        let marked = "vanish       1  a \u{10a}\nvanish       2  b\n";
        assert_eq!(dir.nor(&["app.log", "--audit"]), good(marked));
        assert_eq!(dir.pipe(&bytes, &["-"]), good(&few("standard input  2 lines")));
    }
}

#[test]
fn bytes_that_are_not_utf8() {
    let dir = Folder::new("bytes_that_are_not_utf8");
    dir.put("app.log", b"caf\xe9\n\xff\n");
    assert_eq!(dir.nor(&["app.log"]), good(&few("app.log  2 lines")));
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
    assert_eq!(dir.nor(&["dump.bin"]), good(&few("dump.bin  1 line")));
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
    assert_eq!(dir.nor(&["app.log"]), good(&few("app.log  2 lines")));

    // Job 4413 lacks its third line. If its last one may be half written, nobody can say so.
    let mut lines = jobs(60, &[239]);
    dir.put("app.log", lines.join("\n") + "\n");
    assert_eq!(dir.nor(&["app.log"]).0, 1);
    dir.put("app.log", lines.join("\n"));
    let only_at_the_edge = |(code, out, _): (i32, String, String)| {
        assert_eq!(code, 0);
        assert!(out.contains("\n\nNothing missing that nor can prove.\n"), "{out}");
        let edge = "\n\nNot counted: 1 line that may just fall after the end of the file.\n";
        assert!(out.contains(edge), "{out}");
    };
    only_at_the_edge(dir.nor(&["app.log"]));
    // The same with a last line that is cut short.
    lines.last_mut().unwrap().truncate(26);
    dir.put("app.log", lines.join("\n"));
    only_at_the_edge(dir.nor(&["app.log"]));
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
