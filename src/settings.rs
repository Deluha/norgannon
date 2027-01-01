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
/// Only so many slots at the beginning of a line may hold a key.
pub const KEY_SLOTS: usize = 128;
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
/// Rules that look at one side only need so many guards for each ghost after the first.
pub const PRICE_AGAIN: u32 = 60;
/// Lines placed into one gap, at most.
pub const PLACED: usize = 5;
/// A group is not tried if its lines stand in more groups than this, on average.
pub const MOST_GROUPS: usize = 32;
/// Places searched on either side of a gap for a line that only moved.
pub const MOVED: usize = 40;
/// A rule that would have fewer guards to spare after a loss has them counted again without the line,
/// ...
pub const SPARE_GUARDS: u32 = 8;
/// ... but not if it has more than this many. Then it promises nothing.
pub const MOST_COUNTED_ANEW: u32 = 500;
/// Gaps and guards that are asked about again in one file, for single lines and once more for whole
/// groups. Rules that are left over promise nothing.
pub const MOST_ASKED_AGAIN: usize = 2_000_000;
/// Lines in a group, on either side of a lost one, that may lose their guard with it.
pub const KIN: usize = 2;
/// If more rules than this would miss one line, nobody compares them all, and nothing is promised.
pub const MOST_GUARDS: usize = 64;
/// The same if so many lines are reported missing already where the line stands, ...
pub const MOST_REPORTS: usize = 3000;
/// ... or if so many of them would each do something else to what the rules say.
pub const MOST_RIVALS: usize = 128;
/// So many different kinds may be named in one report.
pub const NAMES: usize = 3;
/// The least confidence for claiming a word, and the least share of the votes, in tenths.
pub const SURE_TENTHS: u64 = 9;

/// So many regular steps make a rhythm.
pub const REGULAR_STEPS: u32 = 5;
/// The usual step of the fastest clock listened to, in milliseconds.
pub const FASTEST_CLOCK: i64 = 2000;
/// A step of a clock may be off by a tenth, or by so many milliseconds.
pub const CLOCK_SLACK: i64 = 1000;
/// The longest silence, in steps, in which each missing line has its own report.
pub const LONGEST_SILENCE: i64 = 50;
/// A clock that comes back out of step after so many steps has stood still.
pub const STOPPED: i64 = 5;
/// A usual step is so many times as long as it may be off, or else a stop is taken for lost lines too
/// often. Then every silence of `STOPPED` steps is a stop.
pub const CLEAR_STEPS: i64 = 6;
/// A clock that stood still more often than this has a habit of it.
pub const STOPS: usize = 2;
/// Nobody can listen to very many numbers in each group of a line. So only so many slots at the
/// beginning of a line are heard in groups, and the others in the whole file only. This must not
/// depend on anything that the loss of a line can change, or else a promise made before the loss is
/// broken after it.
pub const HEARD_SLOTS: usize = 24;
/// A line with so many slots, times the groups in which it stands, has more numbers than anybody can
/// ask about in time. nor promises nothing for it.
pub const MOST_NUMBERS: usize = 128;
/// So many leading numbers are tried as one sequence through all kinds of line, ...
pub const SHARED_NUMBERS: usize = 3;
/// ... and so many of 100 lines must have it.
pub const SHARED_BY_PERCENT: u64 = 90;
/// Lines of a rhythm, on either side of a gap, where a number may stand out of order.
pub const NEAR_BY: usize = 8;

/// So many groups at most are examined for what the lines of a group know about each other.
pub const SAMPLED_GROUPS: u32 = 256;
/// Up to so many examples are kept and counted anew each time. Of more, only what most of them have
/// in common is kept.
pub const FEW_EXAMPLES: usize = 24;
/// So many slots of a line are compared with those of another line.
pub const TRIED_SLOTS: usize = 32;
/// The widest place, in lines, for a line that nor promises to rebuild.
pub const WIDEST: u32 = 50;

/// Good runs repeat each other if any two of them share so much of their lines. Then lines are
/// compared, and otherwise habits. docs/compare.md section 2.
pub const REPEATS_PERCENT: u64 = 80;
/// If the checked log shares less with every good run, it is a log of something else.
pub const SAME_JOB_PERCENT: u64 = 20;
/// A file that so many missing lines speak of, and no other line, joins the places where they are.
pub const MENTIONS: usize = 3;
