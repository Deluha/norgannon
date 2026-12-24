//! Every number that was chosen rather than derived.

/// Different words needed at a position before it counts as a value.
pub const MIN_FILLERS: usize = 5;

/// Shortest number or word that may serve as a key.
pub const MIN_KEY_LEN: usize = 3;
/// Two columns hold the same key when they share at least this many values ...
pub const MIN_SHARED_KEYS: usize = 3;
/// ... and this percentage of the smaller column, ...
pub const SHARED_KEYS_PERCENT: usize = 30;
/// ... counting only values first seen in both columns within n / 50 lines, or this many.
pub const MIN_KEY_REACH: usize = 200;
/// A grouping needs this many groups of two lines or more.
pub const MIN_GROUPS: usize = 5;

/// A rule speaks about a line only above this score, in bits.
pub const MIN_BITS: f64 = 3.0;
/// A rule must guard this many lines for every ghost it raises.
pub const PRICE: usize = 20;
/// Rules that look at one side of the gap pay this for each ghost after their first.
pub const PRICE_AGAIN: usize = 60;
/// A rule with this part of the guards it needs may still call its ghosts unusual, ...
pub const SOFTER: usize = 4;
/// ... if it guards at least this many lines.
pub const MIN_GUARDS: usize = 20;
/// Added to the count of exceptions, so that a rule without any stays finite.
pub const HALF: f64 = 0.5;
/// A line that merely moved is looked for this many places either side of the gap.
pub const MOVED_REACH: usize = 40;
/// Most lines placed into one gap by asking again.
pub const MAX_CHAIN: usize = 5;

/// A rhythm needs this many regular steps.
pub const MIN_REGULAR_STEPS: usize = 5;
/// Clock rhythms faster than this are ignored (milliseconds).
pub const MIN_PERIOD_MS: i64 = 2000;
/// A clock step may be off by a tenth of the period, or by this much (milliseconds).
pub const MIN_CLOCK_SLACK_MS: i64 = 1000;
/// Longest silence, in steps, in which every missing line is reported by itself.
pub const MAX_STEPS: i64 = 50;
/// A clock that is out of step after a silence of this many steps has probably stood still.
pub const MIN_STOP: i64 = 5;
/// A clock that stood still more often than this has a habit of it.
pub const MAX_STOPS: usize = 2;
/// Leading value columns tried as a number running through every kind of line.
pub const SHARED_COUNTERS: usize = 3;
/// Percentage of all lines that must carry such a number.
pub const SHARED_BY_PERCENT: usize = 90;
/// Lines either side of a gap where a number that is due may stand out of order.
pub const NEAR_BY: usize = 8;

/// Kinds that one report may name when several fit and none has most of the votes.
pub const MAX_KINDS: usize = 3;

/// A value is claimed only at this confidence.
pub const SURE: f64 = 0.9;
/// Examples examined for each source of a value.
pub const MAX_EXAMPLES: usize = 300;

/// A ghost is "close" when its window spans at most this many lines.
pub const CLOSE: usize = 50;
/// Gaps cut for each length of run by the scorer.
pub const RUN_TRIALS: usize = 200;
/// Threads used by the scorer.
pub const WORKERS: usize = 4;
