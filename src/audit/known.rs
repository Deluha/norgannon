//! What is reported already, where a line stands that might be lost. Some places are as wide as the
//! file, and a busy log that lacks many lines has thousands of them over every line. So what has
//! nothing to do with a line must be passed over quickly.

use alloc::vec;
use alloc::vec::Vec;

use crate::groups::ANY;
use crate::hash::{Map, Seed};
use crate::kinds::{Kind, Kinds};
use crate::rules::{Gap, Ghost, Line, Model, Rule, turn};
use crate::settings::{MOST_GUARDS, MOST_REPORTS, NAMES};

use super::may_fall_silent;

pub struct Known<'m> {
    /// What is reported, each ghost with the number of its line.
    ghosts: Vec<(&'m Ghost, u32)>,
    /// Their rules, each once.
    rules: Vec<Rule>,
    all: Marks,
    /// By each kind that they name.
    of_kind: Map<Kind, Marks>,
    /// For each class, where `rivals` has put the first report that overlaps all its ghosts, and in
    /// which search.
    places: Vec<(u32, u32)>,
    search: u32,
}

/// What matters most about a report, close together in memory.
#[derive(Clone, Copy)]
struct Mark {
    lo: u32,
    hi: u32,
    /// The lines beside the gap, counted from 1. 0 for none.
    left: u32,
    right: u32,
    grouping: u32,
    group: u32,
    /// The same number for all that name the same kinds in the same grouping and are heard alike.
    class: u32,
    rule: u32,
    /// Its place in the order in which they have their turn.
    turn: u32,
    /// It may end or move with the loss of any line.
    is_loose: bool,
    /// Its place in `Known::ghosts`.
    at: u32,
}

/// Reports that are the same in this do the same to the ghosts that they meet: the class, the ghosts
/// that they overlap, one bit for each, and for a report in the same group as a ghost the report itself.
type Alike = (u32, u128, Option<u32>);

/// Sorted by their place.
struct Marks {
    sorted: Vec<Mark>,
    /// For each `BLOCK` of them, the furthest end in it, and in it and all before it.
    ends: Vec<(u32, u32)>,
}

const BLOCK: usize = 64;

impl Marks {
    fn new(sorted: Vec<Mark>) -> Marks {
        let mut furthest = 0;
        let ends = sorted.chunks(BLOCK).map(|block| {
            let end = block.iter().map(|mark| mark.hi).max().unwrap_or(0);
            furthest = end.max(furthest);
            (end, furthest)
        });
        Marks { ends: ends.collect(), sorted }
    }

    fn overlapping(&self, lo: u32, hi: u32) -> impl Iterator<Item = &Mark> {
        let end = self.sorted.partition_point(|mark| mark.lo < hi);
        let first = self.ends.partition_point(|&(_, furthest)| furthest <= lo);
        let blocks = self.sorted[..end].chunks(BLOCK).zip(&self.ends).skip(first);
        let near = blocks.filter(move |(_, (end, _))| *end > lo).flat_map(|(block, _)| block);
        near.filter(move |mark| mark.hi > lo)
    }
}

/// Gives each different thing a number.
fn number_of<T: Eq + core::hash::Hash>(ids: &mut Map<T, u32>, thing: T) -> u32 {
    let new = ids.len() as u32;
    *ids.entry(thing).or_insert(new)
}

impl<'m> Known<'m> {
    pub fn new(missing: &'m [Line], model: &Model, seed: Seed) -> Known<'m> {
        let all = (0..).zip(missing);
        let all = all.flat_map(|(at, line)| line.ghosts.iter().map(move |ghost| (ghost, at)));
        let mut ghosts: Vec<(&Ghost, u32)> = all.collect();
        ghosts.sort_by_key(|(ghost, _)| ghost.place());

        let mut order: Vec<u32> = (0..ghosts.len() as u32).collect();
        order.sort_by(|&x, &y| turn(ghosts[x as usize].0, ghosts[y as usize].0));
        let mut turns = vec![0; ghosts.len()];
        for (turn, &at) in (0..).zip(&order) {
            turns[at as usize] = turn;
        }

        type Class = (Kind, [Kind; NAMES - 1], u32, bool, bool);
        let mut classes: Map<Class, u32> = seed.map();
        let mut rule_ids: Map<Rule, u32> = seed.map();
        let mut rules = Vec::new();
        let mut marks = Vec::with_capacity(ghosts.len());
        let mut of_kind: Map<Kind, Vec<Mark>> = seed.map();
        for (at, &(ghost, line)) in (0..).zip(&ghosts) {
            let (takes_turns, is_sure) = (ghost.takes_turns(), ghost.nth == 1 && ghost.is_clear());
            let class = (ghost.kind(), ghost.others, ghost.gap.grouping, takes_turns, is_sure);
            let rule = number_of(&mut rule_ids, ghost.rule);
            if rule as usize == rules.len() {
                rules.push(ghost.rule);
            }
            let place = (ghost.gap.lo, ghost.gap.hi);
            let same = &missing[line as usize].ghosts;
            let moves = same.iter().any(|other| (other.gap.lo, other.gap.hi) != place);
            let number = |line: Option<u32>| line.map_or(0, |line| line + 1);
            let mark = Mark {
                lo: place.0,
                hi: place.1,
                left: number(ghost.gap.left),
                right: number(ghost.gap.right),
                grouping: ghost.gap.grouping,
                group: ghost.gap.group,
                class: number_of(&mut classes, class),
                rule,
                turn: turns[at as usize],
                is_loose: moves || may_fall_silent(ghost, model),
                at,
            };
            marks.push(mark);
            for kind in core::iter::once(ghost.kind()).chain(ghost.others()) {
                of_kind.entry(kind).or_default().push(mark);
            }
        }
        let mut shelves = seed.map();
        shelves.extend(of_kind.into_iter().map(|(kind, marks)| (kind, Marks::new(marks))));
        let places = vec![(0, 0); classes.len()];
        Known { ghosts, rules, all: Marks::new(marks), of_kind: shelves, places, search: 0 }
    }

    /// The reports beside the first few of these ghosts that decide which of them all are kept. `None`
    /// if so many lines are missing here that looking at them would take too long.
    ///
    /// The reports do not compete among themselves: that was settled before they were made. So of those
    /// that say the same about other jobs, in places that overlap the same ghosts, the first to have
    /// its turn stands for all.
    pub fn rivals(
        &mut self,
        ghosts: &[Ghost],
        few: usize,
        kinds: &Kinds,
    ) -> Option<Vec<&'m Ghost>> {
        let mut groups: Vec<(u32, u32)> =
            ghosts.iter().map(|ghost| (ghost.gap.grouping, ghost.gap.group)).collect();
        groups.sort_unstable();
        groups.dedup();
        // Only these kinds can drive out another.
        let mut rivals: Vec<Kind> = Vec::new();
        for ghost in ghosts.iter().filter(|ghost| ghost.kind() != ANY) {
            rivals.extend(kinds.sisters(ghost.kind()));
            rivals.extend(ghost.others().flat_map(|other| [other, ghost.kind()]));
        }
        rivals.sort_unstable();
        rivals.dedup();

        // Which ghosts ask for which kind, one bit for each. One that names any kind asks for all: None.
        let mut asked: Vec<(Option<Kind>, u128)> = Vec::new();
        for (at, ghost) in ghosts[..few].iter().enumerate() {
            if ghost.kind() == ANY {
                asked.push((None, 1 << at));
                continue;
            }
            let same = [ghost.kind(), ANY].into_iter().chain(ghost.others());
            let same = same.chain(kinds.sisters(ghost.kind()).iter().copied());
            asked.extend(same.map(|kind| (Some(kind), 1 << at)));
        }
        asked.sort_unstable();

        // A place that goes from the last beginning to the first end overlaps them all.
        let ends = ghosts.iter().map(|ghost| (ghost.gap.lo, ghost.gap.hi));
        let ends = ends.fold((0, u32::MAX), |ends, x| (ends.0.max(x.0), ends.1.min(x.1)));
        let everybody = (0..ghosts.len()).fold(0u128, |all, at| all | 1 << at);

        self.search += 1;
        let mut looked_at = 0;
        let mut alike: Vec<(Alike, &Mark)> = Vec::new();
        for same in asked.chunk_by(|x, y| x.0 == y.0) {
            let who = same.iter().fold(0, |who, x| who | x.1);
            let shelf = match same[0].0 {
                Some(kind) => self.of_kind.get(&kind),
                None => Some(&self.all),
            };
            let Some(shelf) = shelf else { continue };
            let askers = ghosts.iter().enumerate().filter(|(at, _)| who & 1 << at != 0);
            let askers = askers.map(|(_, ghost)| (ghost.gap.lo, ghost.gap.hi));
            let (lo, hi) = askers.fold((u32::MAX, 0), |(lo, hi), x| (lo.min(x.0), hi.max(x.1)));
            let mut last = None;
            for mark in shelf.overlapping(lo, hi) {
                looked_at += 1;
                if looked_at > MOST_REPORTS || alike.len() > MOST_GUARDS {
                    return None;
                }
                let is_beside = groups.binary_search(&(mark.grouping, mark.group)).is_ok();
                let may_matter = match last {
                    Some((class, may_matter)) if class == mark.class => may_matter,
                    _ => {
                        let ghost = self.ghosts[mark.at as usize].0;
                        ghost.others().next().is_some()
                            || rivals.binary_search(&ghost.kind()).is_ok()
                    }
                };
                last = Some((mark.class, may_matter));
                if !is_beside && !may_matter {
                    continue;
                }
                let overlaps = if mark.lo < ends.1 && ends.0 < mark.hi {
                    everybody
                } else {
                    let all = ghosts.iter().enumerate();
                    let all = all.filter(|(_, x)| x.gap.lo < mark.hi && mark.lo < x.gap.hi);
                    all.fold(0, |all, (at, _)| all | 1 << at)
                };
                if overlaps & who == 0 {
                    continue;
                }
                let new = (mark.class, overlaps, is_beside.then_some(mark.at));
                // Nearly all are like this, so they are found without a search.
                let is_plain = !is_beside && overlaps == everybody;
                let place = &mut self.places[mark.class as usize];
                let known = match is_plain {
                    true => (place.1 == self.search).then_some(place.0 as usize),
                    false => alike.iter().position(|(known, _)| *known == new),
                };
                match known {
                    Some(known) if mark.turn < alike[known].1.turn => alike[known].1 = mark,
                    Some(_) => {}
                    None => {
                        if is_plain {
                            *place = (alike.len() as u32, self.search);
                        }
                        alike.push((new, mark));
                    }
                }
            }
        }
        Some(alike.into_iter().map(|(_, mark)| self.ghosts[mark.at as usize].0).collect())
    }

    /// Do all reports that lie over this ghost leave it alone? `leaves_alone` says so for one report and
    /// the number of its line. It is not asked about another job if nothing can happen to that report
    /// with the loss of `line`: `may_go_silent` is asked once for each rule. If there are too many
    /// reports, no.
    pub fn all_leave_alone(
        &self,
        ghost: &Ghost,
        line: u32,
        silent: &mut Vec<(u32, bool)>,
        may_go_silent: impl Fn(&Rule) -> bool,
        leaves_alone: impl Fn(&Ghost, u32) -> bool,
    ) -> bool {
        let shelves = match ghost.kind() {
            ANY => [Some(&self.all), None],
            kind => [self.of_kind.get(&kind), self.of_kind.get(&ANY)],
        };
        let Gap { lo, hi, grouping, group, .. } = ghost.gap;
        let all = shelves.into_iter().flatten().flat_map(|shelf| shelf.overlapping(lo, hi));
        let mut looked_at = 0;
        for mark in all {
            looked_at += 1;
            if looked_at > MOST_REPORTS {
                return false;
            }
            let is_other_job = grouping > 0 && mark.grouping == grouping && mark.group != group;
            if is_other_job && !mark.is_loose && ![mark.left, mark.right].contains(&(line + 1)) {
                let known = silent.iter().find(|x| x.0 == mark.rule).map(|x| x.1);
                let is_silent = known.unwrap_or_else(|| {
                    let new = may_go_silent(&self.rules[mark.rule as usize]);
                    silent.push((mark.rule, new));
                    new
                });
                if !is_silent {
                    continue;
                }
            }
            let (other, at) = self.ghosts[mark.at as usize];
            if !leaves_alone(other, at) {
                return false;
            }
        }
        true
    }
}
