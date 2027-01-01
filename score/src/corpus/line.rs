//! What the logs we make ourselves are built from.

use super::{Sample, Time};

pub const DAY: i64 = 86_400_000;
/// 2026-01-01 00:00, in milliseconds since 1970.
pub const NEW_YEAR_2026: i64 = 1_767_225_600_000;
/// 2026-12-19 14:00, in milliseconds since 1970.
pub const START: i64 = 1_797_688_800_000;
pub const STAMP: &str = "^[0-9]{4}-[0-9]{2}-[0-9]{2} [0-9]{2}:[0-9]{2}:[0-9]{2}[.][0-9]{3}";

pub struct Line {
    pub time: i64,
    pub kind: &'static str,
    pub text: String,
}

pub fn line(time: i64, kind: &'static str, text: String) -> Line {
    Line { time, kind, text }
}

/// Lines of the same moment keep the order in which they were made.
pub fn sort(lines: &mut [Line]) {
    lines.sort_by_key(|line| line.time);
}

/// Lines already in order, written as a log.
pub fn sample(name: &str, lines: &[Line], protectable: Option<Vec<bool>>) -> Sample {
    let text: String = lines.iter().map(|l| format!("{} {}\n", stamp(l.time), l.text)).collect();
    Sample {
        name: name.to_string(),
        bytes: text.into_bytes(),
        time: Time::like(STAMP),
        labels: Some(lines.iter().map(|line| line.kind.to_string()).collect()),
        protectable,
    }
}

/// Milliseconds since 1970 as `2026-12-19 14:00:00.123`. For the years 2000 to 2099, in which
/// every fourth year has a 29 February.
pub fn stamp(time: i64) -> String {
    let (days, rest) = (time / 86_400_000 - 10_957, time % 86_400_000);
    let mut day = days % 1461;
    let mut year = 2000 + days / 1461 * 4;
    for length in [366, 365, 365] {
        if day < length {
            break;
        }
        day -= length;
        year += 1;
    }
    let february = if year % 4 == 0 { 29 } else { 28 };
    let mut month = 1;
    for length in [31, february, 31, 30, 31, 30, 31, 31, 30, 31, 30] {
        if day < length {
            break;
        }
        day -= length;
        month += 1;
    }
    let (day, hour, minute) = (day + 1, rest / 3_600_000, rest / 60_000 % 60);
    let (second, part) = (rest / 1000 % 60, rest % 1000);
    format!("{year}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}.{part:03}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_written_right() {
        assert_eq!(stamp(START + 123), "2026-12-19 14:00:00.123");
        assert_eq!(stamp(NEW_YEAR_2026), "2026-01-01 00:00:00.000");
        assert_eq!(stamp(START + 13 * 86_400_000), "2027-01-01 14:00:00.000");
        assert_eq!(stamp(951_782_400_000), "2000-02-29 00:00:00.000");
        assert_eq!(stamp(1_709_251_199_999), "2024-02-29 23:59:59.999");
        assert_eq!(stamp(1_709_251_200_000), "2024-03-01 00:00:00.000");
        assert_eq!(stamp(1_735_689_599_000), "2024-12-31 23:59:59.000");
    }
}
