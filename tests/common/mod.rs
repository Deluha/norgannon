//! Running the real command on files made for one test.

use std::ffi::OsStr;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// An empty folder. Every test names its own, because tests run side by side.
pub struct Folder(pub PathBuf);

/// The exit code, standard output and standard error.
pub type Ran = (i32, String, String);

impl Folder {
    pub fn new(test: &str) -> Folder {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(test);
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Folder(path)
    }

    pub fn put(&self, name: impl AsRef<OsStr>, bytes: impl AsRef<[u8]>) {
        fs::write(self.0.join(name.as_ref()), bytes).unwrap();
    }

    /// The command, in this folder, so that names are short and the same on every system.
    pub fn command<S: AsRef<OsStr>>(&self, args: &[S]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_nor"));
        command.current_dir(&self.0).args(args);
        command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        command
    }

    pub fn nor<S: AsRef<OsStr>>(&self, args: &[S]) -> Ran {
        self.pipe(b"", args)
    }

    pub fn pipe<S: AsRef<OsStr>>(&self, input: &[u8], args: &[S]) -> Ran {
        let mut child = self.command(args).stdin(Stdio::piped()).spawn().unwrap();
        // nor may refuse the input before it has read all of it.
        let _ = child.stdin.take().unwrap().write_all(input);
        let output = child.wait_with_output().unwrap();
        let text = |bytes| String::from_utf8(bytes).unwrap();
        (output.status.code().unwrap(), text(output.stdout), text(output.stderr))
    }
}

#[allow(dead_code, reason = "not every test file uses it")]
pub fn good(out: &str) -> Ran {
    (0, out.into(), String::new())
}

#[allow(dead_code, reason = "not every test file uses it")]
pub fn refused(message: &str) -> Ran {
    (2, String::new(), format!("nor: {message}\n"))
}

/// A log of so many jobs, one after the other, each with its own number and four lines. The lines
/// whose numbers, counted from 1, are in `gone` are left out.
#[allow(dead_code, reason = "not every test file uses it")]
pub fn jobs(count: usize, gone: &[usize]) -> Vec<String> {
    let steps = ["started", "read 7 rows", "wrote the caf\u{e9} report", "finished"];
    let lines = (0..count).flat_map(|job| {
        steps.iter().enumerate().map(move |(step, text)| {
            let second = 4 * job + step;
            let time = format!("{:02}:{:02}:{:02}", second / 3600, second / 60 % 60, second % 60);
            format!("2026-12-19 {time} job {} {text}", 4000 + 7 * job)
        })
    });
    (1..).zip(lines).filter(|(number, _)| !gone.contains(number)).map(|(_, line)| line).collect()
}

/// The screen for a file without times that is too short to learn from, or has no habits. It starts
/// with the name and the number of lines.
#[allow(dead_code, reason = "not every test file uses it")]
pub fn few(start: &str) -> String {
    let (_, count) = start.rsplit_once("  ").unwrap();
    let (count, _) = count.split_once(' ').unwrap();
    let why = match count {
        "1" => "1 line is too few to learn from; it could vanish.".into(),
        _ if count.len() < 3 && count.parse::<u32>().unwrap() < 23 => {
            format!("{count} lines are too few to learn from; any of them could vanish.")
        }
        _ => "nor found no habits in this file, so any line could vanish.".into(),
    };
    format!("{start}, no times\n\nNothing to report. {why}\n")
}
