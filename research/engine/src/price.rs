//! Which rules may speak, and how their ghosts are reported.

use crate::model::{Kind, Model, ANY, NONE};
use crate::rules::{Family, Ghost, Loss, Rule};
use crate::settings::*;
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Label {
    Missing,
    Unusual,
}

/// What a rule guards and what it costs.
#[derive(Clone, Copy, Default)]
pub struct Account {
    /// Lines whose absence the rule would notice, and how many of them it would still notice after
    /// the loss of another.
    pub guards: usize,
    pub firm: usize,
    /// Gaps the rule complains about now.
    pub ghosts: usize,
}

impl Account {
    /// The price test: may a rule speak that guards this many lines and raises this many ghosts?
    pub fn may_speak(&self, rule: &Rule) -> bool {
        self.label(rule) == Some(Label::Missing)
    }

    /// How firmly it may speak. A rule with a quarter of the price may still say "unusual".
    pub fn label(&self, rule: &Rule) -> Option<Label> {
        let price = price(rule, self.ghosts);
        if self.guards > 0 && self.guards >= price {
            Some(Label::Missing)
        } else if self.guards >= MIN_GUARDS && SOFTER * self.guards >= price {
            Some(Label::Unusual)
        } else {
            None
        }
    }

    /// The same test after the loss of one line that it guards. When unsure, no.
    /// `rivals` are the ghosts of the rules for the other kinds it names. When their votes are
    /// nearly equal, a loss can change the winner, and it then answers for those gaps too.
    pub fn would_still_speak(&self, ghost: &Ghost, rivals: usize) -> bool {
        let loss = ghost.loss;
        loss.firm && self.firm > price(&ghost.rule, self.ghosts + rivals + loss.gaps) + loss.kin
    }

    /// When unsure, yes: may another rule say something else about the same gap?
    fn might_still_speak(&self, rule: &Rule) -> bool {
        self.guards > price(rule, self.ghosts + 1)
    }
}

/// The lines a rule must guard to raise so many ghosts.
fn price(rule: &Rule, ghosts: usize) -> usize {
    match rule.family {
        Family::After | Family::Before if ghosts > 0 => PRICE + PRICE_AGAIN * (ghosts - 1),
        _ => PRICE * ghosts,
    }
}

/// A record as the engine sees it on opening.
pub struct Opened {
    pub model: Model,
    /// Ghosts of the rules that say "missing", and of those that only say "unusual".
    pub ghosts: Vec<Ghost>,
    pub unusual: Vec<Ghost>,
    pub accounts: Accounts,
    /// For each line, what would speak up if it went and could be relied on to do so.
    pub promises: Vec<Vec<Ghost>>,
    /// Every ghost, and for each line every rule that guards it: what `without_group` starts from.
    pub raw: Vec<Ghost>,
    pub guards: Vec<Vec<Rule>>,
}

pub type Accounts = BTreeMap<Rule, Account>;

impl Opened {
    pub fn new(model: Model) -> Opened {
        Opened::with(model, &|_| true)
    }

    /// Listens to some of the rules only, to measure what each of them adds.
    pub fn with(model: Model, wanted: &dyn Fn(&Rule) -> bool) -> Opened {
        let (mut raw, suspects) = model.missing_now();
        raw.retain(|g| wanted(&g.rule) && g.via.iter().all(wanted));
        let mut promises = model.guards(&suspects);
        promises.iter_mut().for_each(|line| line.retain(|g| wanted(&g.rule)));
        let mut guards: Vec<Vec<Rule>> = vec![];
        for (i, line) in promises.iter().enumerate() {
            let mut rules: Vec<Rule> =
                line.iter().filter(|g| model.fits(g, i)).map(|g| g.rule).collect();
            rules.sort_unstable();
            rules.dedup();
            guards.push(rules);
        }
        let mut accounts = Accounts::new();
        for (i, rules) in guards.iter().enumerate() {
            for rule in rules {
                let account = accounts.entry(*rule).or_default();
                account.guards += 1;
                let firm = |g: &Ghost| g.rule == *rule && g.loss.firm && model.fits(g, i);
                account.firm += usize::from(promises[i].iter().any(firm));
            }
        }
        let ghosts = settle(&model, hear(&raw, &mut accounts));
        let softer = |r: &Rule| accounts[r].label(r) == Some(Label::Unusual);
        let mut unusual: Vec<Ghost> = raw
            .iter()
            .filter(|g| !g.soft && g.via.is_empty() && softer(&g.rule))
            .cloned()
            .collect();
        unusual.retain(|g| !ghosts.iter().any(|x| same_line(x, g)));
        let mut unusual = settle(&model, unusual);
        unusual.extend(stops(&raw, &accounts));
        for (i, line) in promises.iter_mut().enumerate() {
            line.retain(|g| accounts.get(&g.rule).is_some_and(|a| a.might_still_speak(&g.rule)));
            if !line.is_empty() {
                // What is reported here already may win over it. Such ghosts are marked by gaps: 0.
                let near = |x: &&Ghost| line.iter().any(|g| x.lo < g.hi && g.lo < x.hi);
                let old: Vec<Ghost> = ghosts.iter().filter(near).cloned().collect();
                line.extend(
                    old.into_iter().map(|x| Ghost { loss: Loss { gaps: 0, ..x.loss }, ..x }),
                );
                *line = settle(&model, std::mem::take(line));
                line.retain(|g| {
                    let rule = |&kind: &Kind| Rule { kind, ..g.rule };
                    let rules = g.others.iter().map(rule);
                    let rivals = rules.filter_map(|r| accounts.get(&r)).map(|a| a.ghosts).sum();
                    g.loss.gaps > 0
                        && model.fits(g, i)
                        && accounts[&g.rule].would_still_speak(g, rivals)
                });
            }
            // Without the only line that shows a needed word, the kinds would be others.
            if model.needed[i] {
                line.clear();
            }
        }
        Opened { model, ghosts, unusual, accounts, promises, raw, guards }
    }
}

/// The long silences of clocks that stood still once or twice, and the jumps of numbers that were
/// set anew. More often than that it is a habit.
fn stops(raw: &[Ghost], accounts: &Accounts) -> Vec<Ghost> {
    let mut by_rule: BTreeMap<Rule, Vec<Ghost>> = BTreeMap::new();
    for ghost in raw.iter().filter(|g| g.soft) {
        by_rule.entry(ghost.rule).or_default().push(ghost.clone());
    }
    let rare = |x: &(Rule, Vec<Ghost>)| {
        let account = accounts.get(&x.0).filter(|a| a.guards >= MIN_GUARDS);
        x.1.len() <= MAX_STOPS && account.is_some_and(|a| a.label(&x.0).is_some())
    };
    by_rule.into_iter().filter(rare).flat_map(|x| x.1).collect()
}

/// Counts the ghosts of every rule and returns those of the rules that may speak.
///
/// Rules are first priced on the ghosts they raise by themselves. Lines placed further into a gap
/// then count only where every rule that led there may speak. A silence in a rhythm is one gap,
/// however many lines are missing from it.
pub fn hear(raw: &[Ghost], accounts: &mut Accounts) -> Vec<Ghost> {
    let mut ghosts: Vec<Ghost> = vec![];
    for first in [true, false] {
        let allowed = |g: &&Ghost| {
            let speaks = |r: &Rule| accounts.get(r).is_some_and(|a| a.may_speak(r));
            if g.soft {
                false
            } else if first {
                g.via.is_empty()
            } else {
                speaks(&g.rule) && g.via.iter().all(speaks)
            }
        };
        ghosts = raw.iter().filter(allowed).cloned().collect();
        let mut by_rule: BTreeMap<Rule, Vec<Ghost>> = BTreeMap::new();
        for ghost in ghosts.iter().filter(|g| !g.repeats()) {
            by_rule.entry(ghost.rule).or_default().push(ghost.clone());
        }
        for (rule, ghosts) in by_rule {
            accounts.entry(rule).or_default().ghosts = merge(ghosts).len();
        }
    }
    let speaks = |r: &Rule| accounts[r].may_speak(r);
    ghosts.retain(|g| speaks(&g.rule) && g.via.iter().all(speaks));
    ghosts
}

/// The rules for "one line is missing between a and b" may disagree about which. At one gap of one
/// group only one can be right, and so it is when two groupings see kinds that differ in one word
/// at the same place. The clearest vote stays, then the rule that knows more, then the score.
pub fn settle(model: &Model, ghosts: Vec<Ghost>) -> Vec<Ghost> {
    let one = |g: &Ghost| {
        matches!(g.rule.family, Family::Between | Family::BetweenAfterTwo) && g.via.is_empty()
    };
    if ghosts.iter().filter(|g| one(g)).count() < 2 {
        return ghosts;
    }
    let knows = |g: &Ghost| (g.rule.grouping > 0, g.rule.family == Family::BetweenAfterTwo);
    let place = |g: &Ghost| (g.lo, g.hi, g.kind(), g.rule.grouping, g.key);
    let mut order: Vec<usize> = (0..ghosts.len()).filter(|&x| one(&ghosts[x])).collect();
    order.sort_by(|&x, &y| {
        let (x, y) = (&ghosts[x], &ghosts[y]);
        let votes = y.share.total_cmp(&x.share).then(knows(y).cmp(&knows(x)));
        votes.then(y.score.total_cmp(&x.score)).then_with(|| place(x).cmp(&place(y)))
    });
    let mut kept: Vec<usize> = vec![];
    let mut keep = vec![true; ghosts.len()];
    for at in order {
        let x = &ghosts[at];
        let beaten = kept.iter().any(|&k| {
            let y = &ghosts[k];
            let same_grouping = x.rule.grouping == y.rule.grouping;
            let same_gap =
                same_grouping && x.key == y.key && (x.left, x.right) == (y.left, y.right);
            let same_place = x.lo < y.hi && y.lo < x.hi && (!same_grouping || x.key == y.key);
            let sisters = model.sisters[x.kind() as usize].contains(&y.kind());
            x.kind() != y.kind() && (same_gap || sisters && same_place)
        });
        keep[at] = !beaten;
        if !beaten {
            kept.push(at);
        }
    }
    let mut keep = keep.into_iter();
    ghosts.into_iter().filter(|_| keep.next().unwrap()).collect()
}

/// Do two ghosts stand for the same missing line? They must name the same kind in overlapping
/// windows, and not be told apart by their keys or by their order within one gap.
fn same_line(x: &Ghost, y: &Ghost) -> bool {
    let kinds = x.kind() == y.kind() || x.kind() == ANY || y.kind() == ANY;
    let apart = x.rule.grouping == y.rule.grouping && x.key != y.key
        || x.rule == y.rule
            && x.rule.beside == NONE
            && (x.left, x.right) == (y.left, y.right)
            && x.nth != y.nth;
    kinds && x.lo < y.hi && y.lo < x.hi && !apart
}

/// One ghost for each missing line: the best supported one that can name it.
pub fn merge(mut ghosts: Vec<Ghost>) -> Vec<Ghost> {
    ghosts.sort_by(|a, b| {
        let place =
            |g: &Ghost| (g.lo, g.hi, g.kind(), g.rule.grouping, g.key, g.nth, g.rule.family);
        // A report that stands for many lines of one kind takes in all others of that kind.
        let many = |g: &Ghost| g.lines > 1 && g.kind() != ANY;
        let unnamed = many(b).cmp(&many(a)).then((a.kind() == ANY).cmp(&(b.kind() == ANY)));
        unnamed.then(b.score.total_cmp(&a.score)).then_with(|| place(a).cmp(&place(b)))
    });
    let mut out: Vec<(Ghost, Option<i64>)> = vec![];
    for ghost in ghosts {
        // Every missing number is a line of its own: a report that names a line takes one of them.
        let number = ghost.number.map(|x| x.1).filter(|_| ghost.kind() == ANY);
        let free = |taken: &Option<i64>| number.is_none() || taken.is_none() || *taken == number;
        let own = ghost.kind() == ANY && ghost.lines > 1;
        let same = |x: &Ghost| !own && same_line(x, &ghost);
        match out.iter_mut().find(|(x, taken)| same(x) && free(taken)) {
            Some((_, taken)) => *taken = taken.or(number),
            None => out.push((ghost, number)),
        }
    }
    out.into_iter().map(|x| x.0).collect()
}
