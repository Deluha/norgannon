//! Fake engines that read a table. They test the rules for rows, as the others test those for lines.

use super::gone;
use crate::engine::{Engine, Label, Table};
use crate::rows::{Rows, written};
use crate::trial::split;
use serde_json::{Value, json};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RowAct {
    /// Secretly knows the original. It names a row by all its cells. If the same row stands there
    /// twice, no key tells them apart, so it gives the amounts and the place, as for a total.
    Oracle,
    /// Names the key and the step only, as it promised: 100% noticed, 100% rebuilt.
    KeyOnly,
    /// The same, but it promised to rebuild: 100% noticed, 0% rebuilt.
    Overpromise,
    /// Names the step and says that it does not know the key: 0% noticed.
    MuteKey,
    /// Names the key and the step of another row, with the right amounts: 0% noticed.
    NextDoor,
    /// The Oracle, but the last cell is wrong: 100% noticed, 0% rebuilt, 100% wrong value.
    Slip,
    /// Names the key and the step, and puts the row at the wrong end of the file: 100% close.
    Elsewhere,
    /// Names every cell, but as a total does, without saying which columns tell the row: 100%
    /// noticed, 0% rebuilt.
    Total,
    /// The same at the wrong end of the file: 0% noticed.
    LostTotal,
    /// A total with one right amount and a wrong one: 0% noticed.
    WrongTotal,
    /// A total that knows no amount: 0% noticed.
    BlankTotal,
    /// First the amounts as a total, then the key and the step: 100% rebuilt.
    Bookkeeper,
    /// Calls a stretch of steps unusual that begins or ends with that of the row: 0% noticed, 100%
    /// mentioned.
    Drought,
    /// Calls a stretch unusual that has nothing to do with the row: 0% mentioned.
    Desert,
    /// Knows from the start of a row that is not there. Afterwards it puts that one elsewhere, and
    /// gives the Oracle's row as well: nothing extra.
    Drifter,
}

impl RowAct {
    #[cfg(test)]
    pub const ALL: &[RowAct] = &[
        RowAct::Oracle,
        RowAct::KeyOnly,
        RowAct::Overpromise,
        RowAct::MuteKey,
        RowAct::NextDoor,
        RowAct::Slip,
        RowAct::Elsewhere,
        RowAct::Total,
        RowAct::LostTotal,
        RowAct::WrongTotal,
        RowAct::BlankTotal,
        RowAct::Bookkeeper,
        RowAct::Drought,
        RowAct::Desert,
        RowAct::Drifter,
    ];
}

/// Of a table with the step in its first column and the key in its second. The Oracle can do with
/// any table.
pub struct RowFake {
    act: RowAct,
    raw: Vec<Vec<u8>>,
    rows: Rows,
    columns: Vec<String>,
    separator: u8,
    header: bool,
}

/// One report with one absent row.
pub struct SayRow {
    pub label: Label,
    /// Columns from 0.
    pub by: Vec<usize>,
    pub cells: Vec<Option<String>>,
    pub place: (usize, usize),
    /// How many steps, and the last one.
    pub stretch: Option<(u64, String)>,
}

impl Engine for RowFake {
    fn json(&self, file: &[u8], marks: bool) -> Result<String, String> {
        let lines = split(file);
        if lines.is_empty() {
            return Err("the file is empty".into());
        }
        let gone = gone(&self.raw, &lines);
        let ghost =
            |place| self.say(vec![0, 1], vec![Some("never".into()), Some("x".into())], place);
        let mut says = vec![];
        if self.act == RowAct::Drifter {
            says.push(ghost(if gone.is_empty() { (0, 1) } else { (lines.len(), lines.len() + 1) }));
        }
        for &(i, before) in &gone {
            if let Some(cells) = self.rows.on(i, self.columns.len()) {
                says.extend(self.after(i, cells, (before, before + 1), lines.len()));
            }
        }
        let rows = Rows::read(file, self.separator, self.header);
        let marked: Vec<u8> = (0..lines.len())
            .map(|i| rows.on(i, self.columns.len()).map_or(b'v', |_| self.promise()))
            .collect();
        Ok(answer(&self.columns, self.separator, &rows, &says, marks.then_some(&marked[..])))
    }
}

impl RowFake {
    /// Reads the untouched file as an engine has read it that is called `table` here.
    pub fn like(act: RowAct, file: &[u8], table: &Table) -> RowFake {
        RowFake {
            act,
            raw: split(file).into_iter().map(<[u8]>::to_vec).collect(),
            rows: Rows::read(file, table.separator, table.header),
            columns: table.columns.clone(),
            separator: table.separator,
            header: table.header,
        }
    }

    #[cfg(test)]
    pub fn new(act: RowAct, file: &[u8], separator: u8) -> RowFake {
        let rows = Rows::read(file, separator, true);
        let raw = split(file).into_iter().map(<[u8]>::to_vec).collect();
        RowFake { act, raw, columns: rows.header.clone(), rows, separator, header: true }
    }

    fn promise(&self) -> u8 {
        match self.act {
            RowAct::Oracle | RowAct::Overpromise => b'r',
            RowAct::KeyOnly => b'n',
            _ => b'v',
        }
    }

    /// The other cells are not known.
    fn say(&self, by: Vec<usize>, mut cells: Vec<Option<String>>, place: (usize, usize)) -> SayRow {
        cells.resize(self.columns.len(), None);
        SayRow { label: Label::Missing, by, cells, place, stretch: None }
    }

    /// What it says when the row on line `i` is gone and `kept` lines are left.
    fn after(&self, i: usize, cells: &[String], place: (usize, usize), kept: usize) -> Vec<SayRow> {
        let all: Vec<Option<String>> = cells.iter().cloned().map(Some).collect();
        let every: Vec<usize> = (0..cells.len()).collect();
        let key = || self.say(vec![0, 1], all[..2].to_vec(), place);
        let total = || {
            let amounts = all.iter().enumerate().map(|(c, x)| x.clone().filter(|_| c >= 2));
            self.say(vec![], amounts.collect(), place)
        };
        let oracle = || match self.rows.rows.iter().filter(|row| *row == cells).count() {
            1 => self.say(every.clone(), all.clone(), place),
            _ => self.say(vec![], all.clone(), place),
        };
        let wrong_end = if 2 * i < self.raw.len() { (kept, kept + 1) } else { (0, 1) };
        let stretch = |cells: Vec<Option<String>>, until: &str| SayRow {
            label: Label::Unusual,
            stretch: Some((2, until.into())),
            ..self.say(vec![1, 0], cells, place)
        };
        let wrong = |mut say: SayRow| {
            *say.cells.last_mut().expect("a table has columns") = Some("wrong".into());
            say
        };
        match self.act {
            RowAct::Oracle | RowAct::Drifter => vec![oracle()],
            RowAct::KeyOnly | RowAct::Overpromise => vec![key()],
            RowAct::MuteKey => vec![self.say(vec![1, 0], all[..1].to_vec(), place)],
            RowAct::NextDoor => {
                let other = self.rows.rows.iter().find(|row| row[1] != cells[1]);
                let mut say = SayRow { by: vec![0, 1], ..oracle() };
                say.cells[1] = other.map(|row| row[1].clone());
                vec![say]
            }
            RowAct::Slip => vec![wrong(SayRow { by: vec![0, 1], ..oracle() })],
            RowAct::Elsewhere => vec![SayRow { place: wrong_end, ..key() }],
            RowAct::Total => vec![self.say(vec![], all.clone(), place)],
            RowAct::LostTotal => vec![SayRow { place: wrong_end, ..total() }],
            RowAct::WrongTotal => vec![wrong(total())],
            RowAct::BlankTotal => vec![self.say(vec![], vec![], place)],
            RowAct::Bookkeeper => vec![total(), key()],
            RowAct::Drought if i.is_multiple_of(2) => vec![stretch(all[..1].to_vec(), "later")],
            RowAct::Drought => vec![stretch(vec![Some("earlier".into())], &cells[0])],
            RowAct::Desert => vec![stretch(vec![Some("earlier".into())], "later")],
        }
    }
}

/// The JSON that nor would print for a table, as text. Each row has its mark in `marked`.
pub fn answer(
    columns: &[String],
    separator: u8,
    rows: &Rows,
    says: &[SayRow],
    marked: Option<&[u8]>,
) -> String {
    let marks = marked.unwrap_or_default();
    let count = |mark: u8| marks.iter().filter(|&&is| is == mark).count();
    let (rebuild, notice, all) = (count(b'r'), count(b'n'), rows.rows.len());
    let reports: Vec<Value> = says.iter().map(|say| say.json(separator as char)).collect();
    let missing = says.iter().filter(|say| say.label == Label::Missing).count();
    let mut answer = json!({
        "schema": 1, "file": "t.csv", "format": "csv", "lines": rows.count_lines(), "from": null,
        "to": null,
        "audit": {
            "one_line": {"rebuild": rebuild, "notice": notice, "vanish": all - rebuild - notice},
            "vanish_kinds": [],
            "groups": [],
        },
        "missing": missing,
        "reports": reports,
        "ignored": [],
        "table": {
            "columns": columns, "header": !rows.header.is_empty(), "separator": (separator as char).to_string(),
            "rows": all, "not_read": [], "vanish": [], "grid": null,
        },
    });
    if marked.is_some() {
        answer["marks"] = json!(String::from_utf8_lossy(marks));
    }
    answer.to_string()
}

impl SayRow {
    fn json(&self, separator: char) -> Value {
        let mut parts = vec![];
        for (c, cell) in self.cells.iter().enumerate() {
            if c > 0 {
                parts.push(json!({"fixed": separator.to_string()}));
            }
            let Some(cell) = cell else {
                parts.push(json!({"unknown": true}));
                continue;
            };
            let (text, quotes) = written(cell, separator);
            let quote = quotes.then(|| json!({"fixed": "\""}));
            parts.extend(quote.clone());
            parts.push(json!({"value": text}));
            parts.extend(quote);
        }
        let piece = |part: &Value| {
            let known = part.get("fixed").or(part.get("value")).and_then(Value::as_str);
            known.unwrap_or("{?}").to_string()
        };
        let text: String = parts.iter().map(piece).collect();
        let mut entry = json!({
            "text": text, "parts": parts, "cells": self.cells, "time": null,
            "place": [self.place.0, self.place.1], "likely": self.place.0,
        });
        if let Some((steps, until)) = &self.stretch {
            entry["steps"] = json!(steps);
            entry["until"] = json!(until);
        }
        let by: Vec<usize> = self.by.iter().map(|column| column + 1).collect();
        json!({
            "label": if self.label == Label::Missing { "missing" } else { "unusual" },
            "code": "2222", "count": self.stretch.as_ref().map_or(1, |x| x.0), "by": by, "why": "",
            "because": [], "held": 0, "of": 0, "absent": [entry],
        })
    }
}
