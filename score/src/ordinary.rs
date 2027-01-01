//! `cargo score --ordinary LIST`: many tables of other people, and what nor says about them. Nobody
//! knows the truth here, so a person has to read it. None of these tables may be committed.

use crate::engine::{Answer, Engine, Label};
use crate::measure::in_parallel;
use crate::trial::safe;

/// Missing rows shown of each table, and how many letters of each.
const SHOWN: usize = 6;
const WIDTH: usize = 160;

#[derive(Default)]
struct Tally {
    files: usize,
    tables: usize,
    grids: usize,
    missing: usize,
    unusual: usize,
    /// Files that cannot be read, or that nor refuses, such as an empty one.
    refused: usize,
    /// Files for which nor's JSON contradicts itself.
    wrong: usize,
}

/// `list` is a text file with a path on each line. Returns whether nor's JSON was always in order.
pub fn run(engine: &dyn Engine, list: &str) -> Result<bool, String> {
    let text = std::fs::read_to_string(list).map_err(|error| format!("{list}: {error}"))?;
    let paths: Vec<&str> = text.lines().map(str::trim).filter(|path| !path.is_empty()).collect();
    let (text, passes) = look(engine, &paths);
    print!("{text}");
    Ok(passes)
}

fn look(engine: &dyn Engine, paths: &[&str]) -> (String, bool) {
    let found = in_parallel(paths.len(), |at| {
        let file = std::fs::read(paths[at]).map_err(|error| error.to_string())?;
        Ok::<_, String>(Answer::read(&engine.json(&file, false)?, false))
    });
    let mut out = String::new();
    let mut tally = Tally { files: paths.len(), ..Tally::default() };
    for (path, answer) in paths.iter().zip(found) {
        let path = safe(path);
        match answer {
            Err(error) => {
                tally.refused += 1;
                out += &format!("{path}\n  not read: {}\n\n", safe(&error));
            }
            Ok(Err(error)) => {
                tally.wrong += 1;
                out += &format!("{path}\n  WRONG: {}\n\n", safe(&error));
            }
            Ok(Ok(answer)) => {
                if let Some(text) = tally.add(&answer) {
                    out += &format!("{path}\n{text}\n");
                }
            }
        }
    }
    out += &format!(
        "{} files: {} read as a table, {} with a grid, {} with missing rows, {} with something unusual.\n",
        tally.files, tally.tables, tally.grids, tally.missing, tally.unusual
    );
    out += &format!("{} not read, {} with wrong JSON.\n", tally.refused, tally.wrong);
    (out, tally.wrong == 0)
}

impl Tally {
    /// Counts one file, and describes it if it is a table with something to read. Totals can be
    /// reported without a grid, and somebody should read those as well.
    fn add(&mut self, answer: &Answer) -> Option<String> {
        let table = answer.table.as_ref()?;
        self.tables += 1;
        self.grids += table.grid.is_some() as usize;
        let of = |label: Label| answer.reports.iter().filter(move |report| report.label == label);
        let count = |label: Label| of(label).fold(0u64, |sum, x| sum.saturating_add(x.count));
        let (missing, unusual) = (count(Label::Missing), count(Label::Unusual));
        self.missing += (missing > 0) as usize;
        self.unusual += (unusual > 0) as usize;
        if missing + unusual == 0 {
            return None;
        }
        let grid = table.grid.as_ref().map_or("no grid".into(), |grid| safe(&grid.words()));
        let mut out = format!("  {grid}\n  missing {missing}, unusual {unusual}\n");
        for row in of(Label::Missing).flat_map(|report| &report.absent).take(SHOWN) {
            let text: String = safe(&row.name.text).chars().take(WIDTH).collect();
            out += &format!("    ?  {text}\n");
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::tests::{Clerk, TestFile, shops};

    /// The Clerk, but of one file it says something that cannot be.
    struct Liar;

    impl Engine for Liar {
        fn json(&self, file: &[u8], marks: bool) -> Result<String, String> {
            let json = Clerk::Honest.json(file, marks)?;
            Ok(if file.ends_with(b"!\n") {
                json.replace("\"schema\":1", "\"schema\":2")
            } else {
                json
            })
        }
    }

    #[test]
    fn a_refused_file_does_not_end_the_work() {
        let good = TestFile::new("ordinary.csv", &shops());
        let full = TestFile::new("full.csv", "date,shop,n\n2024-01-01,ada,1\n2024-01-02,ada,2\n");
        let odd = TestFile::new("odd.csv", "nothing for the clerk\n");
        let path = |file: &TestFile| file.0.to_str().unwrap().to_string();
        let paths = [path(&odd), "/nowhere.csv".into(), path(&good), path(&full)];
        let (text, passes) = look(&Liar, &paths.each_ref().map(|path| path.as_str()));
        assert!(passes);
        let block = format!(
            "{}\n  shop by date, every day: 4 keys, 40 steps\n  missing 21, unusual 0\n    ?  2024-02-29,ada,{{?}}\n",
            paths[2]
        );
        assert!(text.contains(&block), "{text}");
        assert_eq!(text.matches("    ?  ").count(), SHOWN);
        assert!(
            text.contains("not read: not for me")
                && !text.contains(&format!("{}\n  shop", paths[3]))
        );
        let end = "4 files: 2 read as a table, 2 with a grid, 1 with missing rows, 0 with something \
                   unusual.\n2 not read, 0 with wrong JSON.\n";
        assert!(text.ends_with(end), "{text}");

        let wrong = TestFile::new("wrong.csv", "date,shop,n\n2024-01-01,ada,!\n");
        let (text, passes) = look(&Liar, &[&path(&wrong)]);
        assert!(!passes && text.contains("WRONG: the engine's JSON is refused"), "{text}");
    }
}
