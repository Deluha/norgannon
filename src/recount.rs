//! The guards of a rule that has hardly any to spare, counted again without one line.
//! docs/engine.md section 6, "The promise".
//!
//! For most rules it is enough to say how much one loss can change at most. A rule that stands right
//! at its limit would then promise nothing, or promise what it cannot keep. So take the line out of
//! the counts, ask the rule about all its gaps and all its guards again, and put the line back.

use alloc::vec::Vec;

use crate::hash::{Map, Seed};
use crate::rules::neighbours::{Guard, Neighbours};
use crate::rules::{Account, Accounts, Ghost, Gone, Label, Model, Rule, is_gone, price};
use crate::settings::{MOST_COUNTED_ANEW, SPARE_GUARDS};

/// Whether a rule would say that a line is missing, for each rule at its limit and each of its lines.
pub type Recount = Map<(Rule, u32), bool>;

/// `ghosts` are those that the rules have now, and those that they only just do not have. The counts in `model` are changed on the way, and
/// are in the end what they were.
pub fn count_anew(
    model: &mut Model,
    ghosts: [&[Ghost]; 2],
    guards: &[Guard],
    accounts: &Accounts,
    seed: Seed,
) -> Recount {
    let is_at_limit = |rule: &Rule, account: &Account| {
        !rule.family.is_rhythm()
            && account.guards <= MOST_COUNTED_ANEW
            && account.might_afford(rule.family)
            && !account.affords(rule.family, 1, SPARE_GUARDS)
    };
    let mut gaps: Map<Rule, Vec<Ghost>> = seed.map();
    let mut lines: Map<Rule, Vec<u32>> = seed.map();
    for (rule, _) in accounts.iter().filter(|(rule, account)| is_at_limit(rule, account)) {
        gaps.insert(place(rule), Vec::new());
        lines.insert(*rule, Vec::new());
    }
    for ghost in ghosts.into_iter().flatten() {
        if let Some(gaps) = gaps.get_mut(&place(&ghost.rule)) {
            gaps.push(*ghost);
        }
    }
    let mut todo: Vec<(u32, Rule)> = Vec::new();
    for guard in guards.iter().filter(|guard| guard.holds) {
        let rule = guard.ghost.rule;
        let is_named = guard.ghost.names(model.kinds.of(guard.line), &model.kinds);
        if let Some(lines) = lines.get_mut(&rule).filter(|_| is_named) {
            lines.push(guard.line);
            todo.push((guard.line, rule));
        }
    }
    lines.values_mut().for_each(|lines| lines.dedup());
    todo.sort_unstable_by_key(|(line, rule)| (*line, rule.grouping, *rule));
    todo.dedup();

    let mut out: Recount = seed.map();
    for same in todo.chunk_by(|x, y| (x.0, x.1.grouping) == (y.0, y.1.grouping)) {
        let (line, grouping) = (same[0].0, same[0].1.grouping);
        let groups: Vec<u32> = match grouping {
            0 => Vec::from([0]),
            _ => {
                let places = model.groups.places(line).iter().filter(|x| x.grouping == grouping);
                places.map(|place| place.group).collect()
            }
        };
        let gone = [line];
        let mut undo = Vec::new();
        for &group in &groups {
            let table = &mut model.groups.all[grouping as usize];
            table.take_out(group, &model.kinds, &gone, &mut undo);
        }
        for (_, rule) in same {
            let verdict =
                would_speak(model, *rule, line, &groups, &gaps[&place(rule)], &lines[rule], seed);
            let (raises, guards, ghosts) = verdict;
            let nearly = accounts[rule].nearly;
            let account = Account { guards, ghosts: ghosts + nearly, ..Account::default() };
            let speaks = raises && account.label(rule.family) == Some(Label::Missing);
            out.insert((*rule, line), speaks);
        }
        model.groups.all[grouping as usize].put_back(undo);
    }
    out
}

/// Where the votes are close, a loss may give a gap of one rule to its neighbour. So the gaps of all
/// rules that look at the same kind are asked about.
fn place(rule: &Rule) -> Rule {
    Rule { expects: 0, ..*rule }
}

/// What the loss of a whole group needs, to count the rules that would see it anew.
pub struct Evidence {
    gaps: Map<Rule, Vec<Ghost>>,
    /// Lines that each rule guards. Of very many, some spread evenly.
    lines: Map<Rule, Vec<u32>>,
}

impl Evidence {
    /// `ghosts` as for `count_anew`.
    pub fn new(
        model: &Model,
        ghosts: [&[Ghost]; 2],
        guards: &[Guard],
        accounts: &Accounts,
        seed: Seed,
    ) -> Evidence {
        let speaks = |rule: &Rule| {
            let account = accounts.get(rule).filter(|_| !rule.family.is_rhythm());
            account.filter(|account| account.label(rule.family) == Some(Label::Missing))
        };
        let mut gaps: Map<Rule, Vec<Ghost>> = seed.map();
        for ghost in ghosts.into_iter().flatten().filter(|ghost| !ghost.rule.family.is_rhythm()) {
            gaps.entry(place(&ghost.rule)).or_default().push(*ghost);
        }
        // For each rule also how many of its lines have been seen.
        let mut lines: Map<Rule, (u32, Vec<u32>)> = seed.map();
        for guard in guards.iter().filter(|guard| guard.holds) {
            let rule = guard.ghost.rule;
            let Some(account) = speaks(&rule) else { continue };
            let (seen, kept) = lines.entry(rule).or_default();
            let is_named = guard.ghost.names(model.kinds.of(guard.line), &model.kinds);
            if !is_named || kept.last() == Some(&guard.line) {
                continue;
            }
            // Twice what the rule needs, and the rest only to have some to choose from.
            let most = 2 * price(rule.family, account.ghosts + 1) + u64::from(MOST_COUNTED_ANEW);
            let one_of = u64::from(account.guards).div_ceil(most);
            if u64::from(*seen) % one_of == 0 {
                kept.push(guard.line);
            }
            *seen += 1;
        }
        let lines = lines.into_iter().map(|(rule, (_, lines))| (rule, lines));
        let mut by_rule: Map<Rule, Vec<u32>> = seed.map();
        by_rule.extend(lines);
        Evidence { gaps, lines: by_rule }
    }

    /// Would a rule still say that lines are missing, without the lines that are `gone`? They must be
    /// taken out of the counts already. `holes` are the gaps that they leave: a group, and the line
    /// after the gap. `account` says what the rule complains about then, as far as is known.
    pub fn still_speaks(
        &self,
        model: &Model,
        rule: Rule,
        account: &Account,
        gone: Gone,
        holes: impl Iterator<Item = (u32, Option<u32>)>,
        seed: Seed,
    ) -> bool {
        let Some(lines) = self.lines.get(&rule) else { return false };
        let table = &model.groups.all[rule.grouping as usize];
        let known = self.gaps.get(&place(&rule)).into_iter().flatten();
        let known = known.map(|ghost| (ghost.gap.group, ghost.gap.right));
        let mut gaps: Vec<(u32, Option<u32>)> =
            known.filter(|(_, right)| right.is_none_or(|right| !is_gone(gone, right))).collect();
        for (group, right) in holes {
            gaps.push((group, right));
            gaps.extend(right.map(|right| (group, table.after(group, right, gone))));
        }
        gaps.sort_unstable();
        gaps.dedup();
        let needs = |ghosts: u32| {
            let ghosts = ghosts.max(account.ghosts) + account.nearly;
            u32::try_from(price(rule.family, ghosts)).unwrap_or(u32::MAX).max(1)
        };
        let (ghosts, guards) =
            Neighbours::new(model, gone, seed).count_anew(rule, &gaps, lines, needs);
        guards >= needs(ghosts.len() as u32)
    }
}

/// Without the line: does the rule see that it is missing, and how many guards and ghosts has it?
fn would_speak(
    model: &Model,
    rule: Rule,
    line: u32,
    groups: &[u32],
    known: &[Ghost],
    lines: &[u32],
    seed: Seed,
) -> (bool, u32, u32) {
    let table = &model.groups.all[rule.grouping as usize];
    let gone = [line];
    // A gap is known by the line after it. The loss leaves a gap, and the next one follows another
    // pair of lines.
    let mut gaps: Vec<(u32, Option<u32>)> = Vec::new();
    let others = known.iter().map(|ghost| (ghost.gap.group, ghost.gap.right));
    gaps.extend(others.filter(|(_, right)| *right != Some(line)));
    let mut left_by_it = Vec::new();
    for &group in groups {
        let next = table.after(group, line, &gone);
        left_by_it.push((group, next));
        gaps.push((group, next));
        gaps.extend(next.map(|next| (group, table.after(group, next, &gone))));
    }
    gaps.sort_unstable();
    gaps.dedup();
    let mut rules = Neighbours::new(model, &gone, seed);
    let (ghosts, guards) = rules.count_anew(rule, &gaps, lines, |_| u32::MAX);
    let kind = model.kinds.of(line);
    let raises = ghosts.iter().any(|ghost| {
        left_by_it.contains(&(ghost.gap.group, ghost.gap.right)) && ghost.names(kind, &model.kinds)
    });
    (raises, guards, ghosts.len() as u32)
}
