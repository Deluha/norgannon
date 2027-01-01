//! Several lines deleted from one copy of a file, and what the engine then says about that copy. The
//! cards of docs/scoreboard.md section 6 are made from it.

use super::{Entry, Intact, readable};
use crate::engine::Label;

/// A copy of the file from which lines were deleted.
pub struct Damaged {
    /// What is left, without line ends and colours.
    pub lines: Vec<String>,
    pub seen: Vec<Seen>,
}

/// One absent line that the engine names in the copy.
pub struct Seen {
    pub label: Label,
    pub code: String,
    /// Which report of the answer it belongs to.
    pub report: usize,
    /// The line, and the others that it may be instead. `{?}` stands for what is not known.
    pub names: Vec<String>,
    /// In line numbers of the copy.
    pub place: (usize, usize),
    /// The untouched file has this report too.
    pub old: bool,
    /// The deleted lines that its words fit, wherever they stood. Counted from 0.
    pub fits: Vec<usize>,
    /// It is a new report labelled missing, and it names this deleted line and no other, with no
    /// wrong word. Of several, only the best.
    pub gone: Option<usize>,
}

impl Seen {
    /// Lines between the two ends.
    pub fn width(&self) -> usize {
        self.place.1 - self.place.0 - 1
    }
}

impl Intact<'_> {
    /// Deletes these lines together. They must rise.
    pub fn damage(&self, gone: &[usize]) -> Result<Damaged, String> {
        let shown = self.without(gone)?;
        let fresh = self.fresh(&shown);
        let mut best = vec![None; shown.len()];
        for &i in gone {
            let named = |at: &usize| {
                let entry = &shown[*at];
                if !fresh[*at] || entry.label != Label::Missing {
                    return None;
                }
                self.names(entry, i).map(|fit| (fit, *at))
            };
            let hits = (0..shown.len()).filter_map(|at| named(&at));
            let Some((fit, at)) = hits.min_by_key(|(fit, at)| (fit.order(&self.rules), *at)) else {
                continue;
            };
            let only =
                |entry: &Entry| gone.iter().all(|&j| i == j || self.names(entry, j).is_none());
            if fit.wrong == 0 && only(&shown[at]) {
                best[at] = Some(i);
            }
        }
        let seen = shown.into_iter().zip(fresh).zip(best).map(|((entry, fresh), best)| {
            let fits = gone.iter().copied().filter(|&i| self.fit(&entry, i).is_ok()).collect();
            let names = [entry.absent.name].into_iter().chain(entry.absent.or);
            Seen {
                label: entry.label,
                code: entry.code,
                report: entry.report,
                names: names.map(|name| name.text).collect(),
                place: entry.absent.place,
                old: !fresh,
                fits,
                gone: best,
            }
        });
        let kept = (0..self.len()).filter(|i| gone.binary_search(i).is_err());
        Ok(Damaged { seen: seen.collect(), lines: kept.map(|i| readable(self.raw[i])).collect() })
    }
}
