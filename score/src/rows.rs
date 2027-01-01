//! Reads the rows of a table with the `csv` crate. nor has a reader of its own, and a mistake in it
//! must not hide itself here.

use crate::trial::split;

/// The first bytes of some files, which say that the text is UTF-8.
const MARK: &[u8] = b"\xef\xbb\xbf";

pub struct Rows {
    pub header: Vec<String>,
    /// Every record but the header, whatever its number of cells.
    pub rows: Vec<Vec<String>>,
    /// For each row its line, from 0, unless it spans several.
    pub lines: Vec<Option<usize>>,
    /// For each line of the file the row that stands on it alone.
    on_line: Vec<Option<usize>>,
}

impl Rows {
    /// `header` says whether the first record holds the names of the columns. Lines at the top that
    /// begin with `#` are no part of the table.
    pub fn read(file: &[u8], separator: u8, header: bool) -> Rows {
        let starts = line_starts(file);
        let mut at = top(file);
        let (first, body) = (at, &file[at..]);
        let mut reader = csv::ReaderBuilder::new();
        let reader = reader.delimiter(separator).has_headers(false).flexible(true);
        let mut reader = reader.from_reader(body);
        let mut record = csv::ByteRecord::new();
        let mut table = Rows {
            header: vec![],
            rows: vec![],
            lines: vec![],
            on_line: vec![None; split(file).len()],
        };
        let mut is_header = header;
        while let Ok(true) = reader.read_byte_record(&mut record) {
            let end = first + reader.position().byte() as usize;
            // The reader passes over blank lines without a word.
            let blank = file[at..end].iter().take_while(|byte| is_end(byte)).count();
            let line = starts.partition_point(|&start| start <= at + blank) - 1;
            let on_one_line = starts.get(line + 1).is_none_or(|&next| end <= next);
            at = end;
            let cells = record.iter().map(|cell| String::from_utf8_lossy(cell).into_owned());
            let cells: Vec<String> = cells.collect();
            if std::mem::take(&mut is_header) {
                table.header = cells;
                continue;
            }
            let line = on_one_line.then_some(line);
            if let Some(line) = line {
                table.on_line[line] = Some(table.rows.len());
            }
            table.rows.push(cells);
            table.lines.push(line);
        }
        table
    }

    /// The cells of the row on this line, from 0. `None` for the header, for a blank line, for a
    /// part of a longer row, and for a row that has not as many cells as there are columns.
    pub fn on(&self, line: usize, columns: usize) -> Option<&[String]> {
        let row = self.on_line.get(line).copied().flatten()?;
        Some(self.rows[row].as_slice()).filter(|cells| cells.len() == columns)
    }

    pub fn count_lines(&self) -> usize {
        self.on_line.len()
    }
}

fn is_end(byte: &u8) -> bool {
    matches!(byte, b'\r' | b'\n')
}

/// Where each line begins.
fn line_starts(file: &[u8]) -> Vec<usize> {
    let ends = file.iter().enumerate().filter(|(_, byte)| **byte == b'\n');
    std::iter::once(0).chain(ends.map(|(at, _)| at + 1)).collect()
}

/// Where the table begins.
fn top(file: &[u8]) -> usize {
    let mut at = if file.starts_with(MARK) { MARK.len() } else { 0 };
    while file.get(at).is_some_and(|byte| *byte == b'#' || is_end(byte)) {
        let end = file[at..].iter().position(|&byte| byte == b'\n');
        at = end.map_or(file.len(), |end| at + end + 1);
    }
    at
}

/// A cell as it is written in a table, and whether it needs quotes.
pub fn written(cell: &str, separator: char) -> (String, bool) {
    let quotes = cell.contains([separator, '"', '\n', '\r']);
    (if quotes { cell.replace('"', "\"\"") } else { cell.into() }, quotes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_row_knows_its_line() {
        let file = "\u{feff}# from a shop\n\na;b\n1;\"x;\ny\"\n\n2;z\r\n\r\n3\n4;\"q\"";
        let table = Rows::read(file.as_bytes(), b';', true);
        assert_eq!(table.header, ["a", "b"]);
        assert_eq!(table.rows, [vec!["1", "x;\ny"], vec!["2", "z"], vec!["3"], vec!["4", "q"]]);
        assert_eq!(table.lines, [None, Some(6), Some(8), Some(9)]);
        assert_eq!(table.on(6, 2).unwrap(), ["2", "z"]);
        for line in [0, 1, 2, 3, 4, 5, 7, 8, 10] {
            assert!(table.on(line, 2).is_none(), "{line}");
        }
    }

    #[test]
    fn odd_files_have_no_rows() {
        for file in ["", "\n\n", "# only this", "a,b\n"] {
            assert!(Rows::read(file.as_bytes(), b',', true).rows.is_empty(), "{file:?}");
        }
    }
}
