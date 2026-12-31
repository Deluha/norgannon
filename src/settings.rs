//! Every number that was chosen, in one place. docs/engine.md section 16 says where each comes
//! from. Change one only with a table from `cargo score --every`, before and after.

/// So many different words in one position make it a slot.
pub const FILLERS: usize = 5;
/// A number in that position counts as so many words.
pub const NUMBER_COUNTS_AS: usize = 3;

/// The shortest value that may be a key.
pub const KEY_LENGTH: usize = 3;
/// Two columns are linked if they share so many keys, ...
pub const SHARED_KEYS: usize = 3;
/// ... and so many of 100 keys of the smaller column.
pub const SHARED_PERCENT: usize = 30;
/// A shared key counts only if both columns first show it within so many lines of each other, ...
pub const NEAR_LINES: usize = 200;
/// ... or within this part of the file, if that is more.
pub const NEAR_PART: usize = 50;
/// One key may be in very many columns. Each is compared with so many of the columns that show it
/// next, so that a hostile file cannot take forever.
pub const NEXT_COLUMNS: usize = 32;
/// So many groups of two lines or more make a grouping.
pub const GROUPS: usize = 5;
/// So many of 100 steps stay within the reach of a grouping, ...
pub const REACH_PERCENT: usize = 95;
/// ... which is never less than this many lines.
pub const LEAST_REACH: u32 = 3;

/// The least odds at which a rule speaks.
pub const ODDS: u64 = 8;
/// So many guards for each ghost: missing.
pub const PRICE: u32 = 20;
/// So many guards for each ghost, ...
pub const LOW_PRICE: u32 = 5;
/// ... and so many in all: unusual.
pub const LEAST_GUARDS: u32 = 20;
/// Places searched on either side of a gap for a line that only moved.
pub const MOVED: usize = 40;
/// Lines in a group, on either side of a lost one, that may lose their guard with it.
pub const KIN: usize = 2;
/// So many different kinds may be named in one report.
pub const NAMES: usize = 3;
/// The least confidence for claiming a word, and the least share of the votes, in tenths.
pub const SURE_TENTHS: u64 = 9;
