//! Names of files: how they are shown, and how they are typed in again. The command and the page
//! share this.

use alloc::format;
use alloc::string::String;

use crate::text::printable;

/// A name as it is kept. Only a name that is not UTF-8 is escaped here, because it cannot be kept
/// as it is. Everything else is escaped when it is printed.
pub fn shown(name: &[u8]) -> String {
    core::str::from_utf8(name).map_or_else(|_| printable(name), String::from)
}

/// Typed in again, an escaped character would be another name.
pub fn is_plain(name: &[u8]) -> bool {
    core::str::from_utf8(name).is_ok_and(|text| printable(name) == text)
}

/// The start of a command that looks at the file with this name again.
pub fn command(name: &[u8]) -> String {
    if is_plain(name) { format!("nor {}", shell_word(&shown(name))) } else { "nor FILE".into() }
}

/// What is said about a file that begins like one of gzip's.
pub fn compressed(name: &str) -> String {
    let name = printable(name.as_bytes());
    format!("{name} is compressed. Try: zcat {} | nor", shell_word(&name))
}

/// A file name that is safe to paste into a shell: `a; reboot.gz` must not run anything.
pub fn shell_word(name: &str) -> String {
    let dash = if name.starts_with('-') { "./" } else { "" };
    if name.chars().all(|c| c.is_alphanumeric() || "/._-+:,=@%".contains(c)) {
        format!("{dash}{name}")
    } else {
        format!("'{dash}{}'", name.replace('\'', r"'\''"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_suggested_command_is_safe_to_paste() {
        assert_eq!(shell_word("logs/app-1.log.gz"), "logs/app-1.log.gz");
        assert_eq!(shell_word("a; reboot.gz"), "'a; reboot.gz'");
        assert_eq!(shell_word("it's.gz"), r"'it'\''s.gz'");
        assert_eq!(shell_word("-f.gz"), "./-f.gz");
    }

    #[test]
    fn a_name_that_cannot_be_typed_is_left_out() {
        assert_eq!(command(b"app.log"), "nor app.log");
        assert_eq!(command(b"my app.log"), "nor 'my app.log'");
        assert_eq!(command(b"a\x1b.log"), "nor FILE");
        assert_eq!(command(b"a\xff.log"), "nor FILE");
        assert_eq!(shown(b"a\xff\x1b.log"), r"a\xff\x1b.log");
        assert_eq!(shown(b"a\x1b.log"), "a\x1b.log");
    }
}
