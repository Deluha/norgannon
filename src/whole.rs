//! What would be noticed if every line of one group went. docs/engine.md section 10.
//!
//! The lines of a group vouch for each other, so this needs its own sum: take them out of the
//! counts, look only at the gaps they leave, ask the rules again, and put everything back.

use alloc::vec;
use alloc::vec::Vec;

use crate::audit::{Heard, Reader, is_like};
use crate::groups::ANY;
use crate::groups::{Change, Hole};
use crate::hash::{Map, Seed};
use crate::recount::Evidence;
use crate::rules::neighbours::Neighbours;
use crate::rules::{Account, Ghost, Label, Model, Placed, Rule, Shelf, is_same_line, settle};
use crate::settings::MOST_GROUPS;
use crate::sort::Sort;

/// Groups tried in each grouping.
pub const TRIED: usize = 200;

/// One group whose loss was tried.
pub struct Tried {
    /// Counted from 0, sorted.
    pub lines: Vec<u32>,
    /// Would nor notice?
    pub noticed: bool,
}

/// Tries the groups of every grouping but the whole file. The counts in `model` are changed on the
/// way, and are in the end what they were.
pub fn try_groups(
    model: &mut Model,
    heard: &Heard,
    evidence: &Evidence,
    is_ignored: impl Fn(&Ghost) -> bool,
    seed: Seed,
) -> Vec<Vec<Tried>> {
    let missing = heard.missing.iter().flat_map(|line| &line.ghosts);
    let missing = Shelf::new(missing.map(|ghost| (*ghost, 0)));
    // The groupings in which some rule that looks at neighbours says now that lines are missing if they
    // are. In this sum a loss makes no rule stronger, so the others need not be asked. But a rule that
    // knows only a number listens to what all others say, however weak they are.
    let mut may_speak = vec![false; model.groups.all.len()];
    for (rule, account) in heard.accounts {
        if account.label(rule.family) == Some(Label::Missing) {
            if rule.expects == ANY {
                may_speak.fill(true);
            }
            may_speak[rule.grouping as usize] |= !rule.family.is_rhythm();
        }
    }
    (1..model.groups.all.len())
        .map(|grouping| {
            let to_try = to_try(model, grouping).into_iter();
            to_try
                .map(|lines| {
                    let noticed = is_noticed(
                        model,
                        heard,
                        evidence,
                        &missing,
                        &may_speak,
                        &lines,
                        &is_ignored,
                        seed,
                    );
                    Tried { lines, noticed }
                })
                .collect()
        })
        .collect()
}

/// The groups of two lines or more that hold neither the first nor the last line of the file. If
/// they are too many, so many of them, spread evenly.
fn to_try(model: &Model, grouping: usize) -> Vec<Vec<u32>> {
    let table = &model.groups.all[grouping];
    let last = model.kinds.lines() - 1;
    let all = table.groups.iter().map(|group| table.lines(group));
    let mut all: Vec<&[u32]> =
        all.filter(|x| x.len() >= 2 && x[0] != 0 && x[x.len() - 1] != last).collect();
    all.order();
    let tries = all.len().min(TRIED);
    (0..tries).map(|at| all[at * all.len() / tries].to_vec()).collect()
}

#[allow(clippy::too_many_arguments, reason = "all that was learned, and the group")]
fn is_noticed(
    model: &mut Model,
    heard: &Heard,
    evidence: &Evidence,
    old: &Shelf,
    may_speak: &[bool],
    gone: &[u32],
    is_ignored: &impl Fn(&Ghost) -> bool,
    seed: Seed,
) -> bool {
    // The lines are taken out of every group in which they stand.
    let places: usize = gone.iter().map(|&line| model.groups.places(line).len()).sum();
    if places > MOST_GROUPS * gone.len()
        || gone.iter().any(|&line| model.groups.is_crowded(&model.kinds, line))
        || !model.kinds.stay_without(gone)
    {
        return false;
    }
    // The groups that lose lines.
    let mut touched: Vec<(u32, u32)> = Vec::from([(0, 0)]);
    for &line in gone {
        touched.extend(model.groups.places(line).iter().map(|x| (x.grouping, x.group)));
    }
    touched.order();
    touched.dedup();

    let (holes, undo) = take_out(model, &touched, may_speak, gone);
    let mut rules = Neighbours::new(model, gone, seed);
    let mut ghosts: Vec<Ghost> = Vec::new();
    for (grouping, group, hole) in &holes {
        ghosts.extend(rules.missing_in(*grouping, *group, hole));
    }
    let placed = rules.placed();
    drop(rules);
    ghosts.extend(heard.rhythms.without(model, gone));
    ghosts.retain(|ghost| !ghost.is_stop);

    // So many lines may change what the rules expect elsewhere. Count anew what they still guard.
    let model_without = &*model;
    let mut known: Map<Rule, bool> = seed.map();
    let mut still_speaks = |rule: &Rule, accounts: &Map<Rule, Account>| {
        *known.entry(*rule).or_insert_with(|| {
            let of_rule = holes.iter().filter(|hole| hole.0 == rule.grouping);
            let holes = of_rule.map(|(_, group, hole)| (*group, hole.right));
            rule.family.is_rhythm()
                || evidence.still_speaks(model_without, *rule, &accounts[rule], gone, holes, seed)
        })
    };
    let is_sure = |ghost: &Ghost, accounts: &Map<Rule, Account>| {
        let is_it = |one: &&Placed| {
            one.ghost.rule == ghost.rule
                && one.ghost.nth == ghost.nth
                && one.ghost.is_same_gap(ghost)
        };
        let mut ways = placed.iter().filter(is_it).peekable();
        still_speaks(&ghost.rule, accounts)
            && (ghost.nth == 1
                || ways.peek().is_none()
                || ways.any(|one| one.via.iter().all(|rule| still_speaks(rule, accounts))))
    };
    let noticed = is_heard(
        model_without,
        heard,
        old,
        gone,
        &touched,
        ghosts,
        &placed,
        is_ignored,
        is_sure,
        seed,
    );
    put_back(model, undo);
    noticed
}

type Undo = Vec<(u32, Vec<Change>)>;

/// Takes the lines out of the counts of all these groups, if a rule of their grouping `may_speak`. The
/// gaps that they leave come with the grouping and the group.
fn take_out(
    model: &mut Model,
    touched: &[(u32, u32)],
    may_speak: &[bool],
    gone: &[u32],
) -> (Vec<(u32, u32, Hole)>, Undo) {
    let (mut holes, mut undo) = (Vec::new(), Vec::new());
    for &(grouping, group) in touched.iter().filter(|x| may_speak[x.0 as usize]) {
        let mut changes = Vec::new();
        let table = &mut model.groups.all[grouping as usize];
        let found = table.take_out(group, &model.kinds, gone, &mut changes);
        holes.extend(found.into_iter().map(|hole| (grouping, group, hole)));
        undo.push((grouping, changes));
    }
    (holes, undo)
}

fn put_back(model: &mut Model, undo: Undo) {
    for (grouping, changes) in undo.into_iter().rev() {
        model.groups.all[grouping as usize].put_back(changes);
    }
}

/// Do the rules that see these ghosts speak, and does what they say name one of the lost lines?
/// `is_sure` takes the longest, so it is asked last.
#[allow(clippy::too_many_arguments, reason = "the second half of one function")]
fn is_heard(
    model: &Model,
    heard: &Heard,
    old: &Shelf,
    gone: &[u32],
    touched: &[(u32, u32)],
    mut ghosts: Vec<Ghost>,
    placed: &[Placed],
    is_ignored: &impl Fn(&Ghost) -> bool,
    mut is_sure: impl FnMut(&Ghost, &Map<Rule, Account>) -> bool,
    seed: Seed,
) -> bool {
    // What each rule that complains now loses and gains.
    let mut accounts: Map<Rule, Account> = seed.map();
    let known = |rule: &Rule| heard.accounts.get(rule).copied().unwrap_or_default();
    for ghost in ghosts.iter().filter(|ghost| ghost.nth == 1) {
        accounts.entry(ghost.rule).or_insert_with(|| known(&ghost.rule)).ghosts += 1;
    }
    for one in placed {
        for rule in one.via.iter().chain([&one.ghost.rule]) {
            accounts.entry(*rule).or_insert_with(|| known(rule));
        }
    }
    let mut rules: Vec<Rule> = Vec::new();
    for &line in gone {
        let guards = heard.guards.of(line).iter().filter(|guard| guard.holds());
        rules.clear();
        rules.extend(guards.map(|guard| heard.guards.rule(guard)));
        rules.order();
        rules.dedup();
        for rule in &rules {
            if let Some(account) = accounts.get_mut(rule) {
                account.guards = account.guards.saturating_sub(1);
                account.firm = account.firm.saturating_sub(1);
            }
        }
    }
    let speaks = |accounts: &Map<Rule, Account>, rule: &Rule| {
        accounts[rule].label(rule.family) == Some(Label::Missing)
    };
    for one in placed {
        if one.via.iter().chain([&one.ghost.rule]).all(|rule| speaks(&accounts, rule)) {
            ghosts.push(one.ghost);
        }
    }
    for one in ghosts.iter().filter(|ghost| ghost.nth > 1 && !ghost.rule.family.is_rhythm()) {
        accounts.entry(one.rule).or_default().ghosts += 1;
    }
    // Of those that are too weak to speak, some may speak after the loss, if it takes a ghost of their
    // rule away as well.
    let all = ghosts.clone();
    ghosts.retain(|ghost| speaks(&accounts, &ghost.rule));

    // What is reported already near them competes, and takes in what is the same.
    let new = ghosts.len();
    let (lo, hi) = (
        ghosts.iter().map(|ghost| ghost.gap.lo).min().unwrap_or(0),
        ghosts.iter().map(|ghost| ghost.gap.hi).max().unwrap_or(0),
    );
    let whole = |ghost: &Ghost| {
        let ends = [ghost.gap.left, ghost.gap.right];
        ends.into_iter().flatten().all(|line| gone.binary_search(&line).is_err())
    };
    // An open end reaches further, because lines that it counts are gone.
    let more = gone.len() as u32;
    let widened = |mut ghost: Ghost| {
        if ghost.gap.left.is_none() {
            ghost.gap.lo = ghost.gap.lo.saturating_sub(more);
        }
        if ghost.gap.right.is_none() {
            ghost.gap.hi = ghost.gap.hi.saturating_add(more);
        }
        ghost
    };
    let near = |ghost: &Ghost| {
        ghosts[..new].iter().any(|x| x.gap.lo < ghost.gap.hi && ghost.gap.lo < x.gap.hi)
    };
    let nearby = old.overlapping(lo.saturating_sub(more), hi.saturating_add(more));
    let nearby: Vec<Ghost> = nearby.map(|x| widened(x.0)).filter(near).collect();
    ghosts.extend(nearby.iter().filter(|ghost| whole(ghost)));
    let keep = settle(&ghosts, &model.kinds, seed);
    // Asked once for each grouping, because it looks at every line that goes.
    let mut survives: Vec<Option<bool>> = vec![None; model.groups.all.len()];
    let mut survives = |grouping: u32| {
        *survives[grouping as usize].get_or_insert_with(|| {
            let groups = touched.iter().filter(|x| x.0 == grouping).map(|x| x.1);
            let groups: Vec<u32> = groups.collect();
            let table = &model.groups.all[grouping as usize];
            grouping == 0 || table.survives_without(&groups, gone, model.kinds.lines())
        })
    };
    ghosts[..new].iter().zip(keep).any(|(ghost, stays)| {
        let is_named = |&line: &u32| {
            ghost.gap.lo < line + 1
                && line + 1 < ghost.gap.hi
                && has_its_number(heard, model, ghost, line)
                && Reader::new(line, model, heard.rhythms, heard.letters).recognises(ghost, 0)
        };
        // As for a single line: count only guards that will surely be left.
        let account = &accounts[&ghost.rule];
        let kin = if ghost.rule.family.is_rhythm() { 2 * gone.len() } else { 0 };
        let is_taken = |other: &Ghost| {
            ghost.kind() == ANY && other.kind() != ANY && is_same_line(ghost, other)
        };
        // An absent number goes to the line that another rule names there, right or wrong.
        let is_told = |line: u32| {
            let wrong = |x: &Ghost| is_taken(x) && !x.names(model.kinds.of(line), &model.kinds);
            is_named(&line) && (ghost.kind() != ANY || !all.iter().any(wrong))
        };
        stays
            && account.affords(ghost.rule.family, 0, kin as u32)
            && !nearby.iter().any(is_taken)
            && !is_ignored(ghost)
            && survives(ghost.gap.grouping)
            && !nearby.iter().any(|other| is_like(other, ghost))
            && gone.iter().any(|&line| is_told(line))
            && is_sure(ghost, &accounts)
    })
}

/// A report that knows a number must have the right one.
fn has_its_number(heard: &Heard, model: &Model, ghost: &Ghost, line: u32) -> bool {
    ghost.numbers.is_none_or(|numbers| {
        let own = heard.rhythms.number_at(&model.kinds, line, numbers.slot as usize);
        let (first, last) = (numbers.first.min(numbers.last), numbers.first.max(numbers.last));
        own.is_some_and(|own| (first..=last).contains(&own))
    })
}
