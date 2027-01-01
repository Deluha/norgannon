//! What is reported already, where a line stands that might be lost. Some places are as wide as the
//! file, and a busy log that lacks many lines has thousands of them over every line. So what has
//! nothing to do with a line must be passed over quickly.

use alloc::vec;
use alloc::vec::Vec;
use core::cell::Cell;

use crate::groups::ANY;
use crate::hash::{Map, Seed};
use crate::kinds::{Kind, Kinds};
use crate::rules::places::Ends;
use crate::rules::{Gap, Ghost, Line, Model, Rule, turn};
use crate::settings::{MOST_REPORTS, MOST_RIVALS};
use crate::sort::Sort;

pub struct Known<'m> {
    missing: &'m [Line],
    /// What is reported, each ghost with the number of its line.
    ghosts: Vec<(&'m Ghost, u32)>,
    /// Their rules, each once, sorted.
    rules: Vec<Rule>,
    all: Marks,
    /// By each kind that they name.
    of_kind: Map<Kind, Marks>,
    /// For each class, where `rivals` has put the first report that overlaps all its ghosts, and in
    /// which search.
    places: Vec<(u32, u32)>,
    search: u32,
    /// How many reports were looked at, for all lines together.
    pub asked: Cell<usize>,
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
#[derive(Default)]
struct Marks {
    sorted: Vec<Mark>,
    ends: Ends,
}

impl Marks {
    /// All of them are there.
    fn finish(&mut self) {
        self.ends = Ends::new(self.sorted.iter().map(|mark| mark.hi).collect());
    }

    fn overlapping(&self, lo: u32, hi: u32) -> impl Iterator<Item = &Mark> {
        let end = self.sorted.partition_point(|mark| mark.lo < hi);
        self.ends.after(lo, end).map(|at| &self.sorted[at])
    }
}

/// Each of these things once, sorted. Its place there is its number.
fn once<T: Ord>(things: impl Iterator<Item = T>) -> Vec<T> {
    let mut all: Vec<T> = things.collect();
    all.order();
    all.dedup();
    all
}

impl<'m> Known<'m> {
    pub fn new(missing: &'m [Line], model: &Model, seed: Seed) -> Known<'m> {
        let all = (0..).zip(missing);
        let all = all.flat_map(|(at, line)| line.ghosts.iter().map(move |ghost| (ghost, at)));
        let mut ghosts: Vec<(&Ghost, u32)> = all.collect();
        ghosts.order_stably_by_key(|(ghost, _)| ghost.place());

        let mut order: Vec<u32> = (0..ghosts.len() as u32).collect();
        order.order_stably_by(|&x, &y| turn(ghosts[x as usize].0, ghosts[y as usize].0));
        let mut turns = vec![0; ghosts.len()];
        for (turn, &at) in (0..).zip(&order) {
            turns[at as usize] = turn;
        }

        let class = |ghost: &Ghost| {
            let (takes_turns, is_sure) = (ghost.takes_turns(), ghost.nth == 1 && ghost.is_clear());
            (ghost.kind(), ghost.others, ghost.gap.grouping, takes_turns, is_sure)
        };
        let classes = once(ghosts.iter().map(|x| class(x.0)));
        let rules = once(ghosts.iter().map(|x| x.0.rule));
        let mut all = Marks::default();
        let mut of_kind: Map<Kind, Marks> = seed.map();
        for (at, &(ghost, line)) in (0..).zip(&ghosts) {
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
                class: classes.partition_point(|x| *x < class(ghost)) as u32,
                rule: rules.partition_point(|x| *x < ghost.rule) as u32,
                turn: turns[at as usize],
                is_loose: moves || may_fall_silent(ghost, model),
                at,
            };
            all.sorted.push(mark);
            for kind in core::iter::once(ghost.kind()).chain(ghost.others()) {
                of_kind.entry(kind).or_default().sorted.push(mark);
            }
        }
        all.finish();
        of_kind.values_mut().for_each(Marks::finish);
        let places = vec![(0, 0); classes.len()];
        Known { missing, ghosts, rules, all, of_kind, places, search: 0, asked: Cell::new(0) }
    }

    /// Is nothing reported that overlaps any of these ghosts?
    pub fn is_empty_around<'g>(&self, ghosts: impl Iterator<Item = &'g Ghost>) -> bool {
        let ends = ghosts.map(|ghost| (ghost.gap.lo, ghost.gap.hi));
        let (lo, hi) = ends.fold((u32::MAX, 0), |(lo, hi), x| (lo.min(x.0), hi.max(x.1)));
        self.all.overlapping(lo, hi).next().is_none()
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
        groups.order();
        groups.dedup();
        // Only these kinds can drive out another.
        let mut rivals: Vec<Kind> = Vec::new();
        for ghost in ghosts.iter().filter(|ghost| ghost.kind() != ANY) {
            rivals.extend(kinds.sisters(ghost.kind()));
            rivals.extend(ghost.others().flat_map(|other| [other, ghost.kind()]));
        }
        rivals.order();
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
        asked.order();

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
                self.asked.set(self.asked.get() + 1);
                if looked_at > MOST_REPORTS || alike.len() > MOST_RIVALS {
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

    /// Would this ghost be told, for all that is reported where it lies? A line that is missing already
    /// must not swallow the one that is lost, nor may the new report merely take the place of one that
    /// goes or moves with the loss of `line`. If there are too many reports, no.
    ///
    /// `may_go_silent` is asked once for each rule that reports something. `silent` keeps the answers
    /// for the other ghosts of the line.
    pub fn leave_alone(
        &self,
        ghost: &Ghost,
        line: u32,
        silent: &mut Vec<(u32, bool)>,
        may_go_silent: impl Fn(&Rule) -> bool,
    ) -> bool {
        let shelves = match ghost.kind() {
            ANY => [Some(&self.all), None],
            kind => [self.of_kind.get(&kind), self.of_kind.get(&ANY)],
        };
        let Gap { lo, hi, grouping, group, .. } = ghost.gap;
        let all = shelves.into_iter().flatten().flat_map(|shelf| shelf.overlapping(lo, hi));
        all.zip(0..).all(|(mark, looked_at)| {
            self.asked.set(self.asked.get() + 1);
            let mut goes = || {
                let known = silent.iter().find(|x| x.0 == mark.rule).map(|x| x.1);
                mark.is_loose
                    || [mark.left, mark.right].contains(&(line + 1))
                    || known.unwrap_or_else(|| {
                        let new = may_go_silent(&self.rules[mark.rule as usize]);
                        silent.push((mark.rule, new));
                        new
                    })
            };
            // A report about another job never swallows it.
            let is_other_job = grouping > 0 && mark.grouping == grouping && mark.group != group;
            let (other, at) = self.ghosts[mark.at as usize];
            looked_at < MOST_REPORTS
                && (is_other_job || !self.missing[at as usize].may_accept(ghost))
                && !(other.kind() == ghost.kind() && goes())
        })
    }
}

/// If the reach of a grouping grows by the loss, nor is no longer sure that a group near the end
/// of the file is complete, and says nothing about it.
fn may_fall_silent(ghost: &Ghost, model: &Model) -> bool {
    let reach = model.groups.all[ghost.gap.grouping as usize].most_reach;
    let is_near = |lines: u32| lines <= reach + 1;
    match (ghost.gap.left, ghost.gap.right) {
        (None, Some(right)) => is_near(right),
        (Some(left), None) => is_near(model.kinds.lines() - left),
        _ => false,
    }
}
