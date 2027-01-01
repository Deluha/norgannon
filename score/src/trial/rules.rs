//! The rules by which a report is judged, from docs/scoreboard.md section 1. Each can be switched
//! off, only to see that a fake engine then gets a score it does not deserve.

macro_rules! rules {
    ($($rule:ident: $words:literal,)*) => {
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
        pub enum Rule { $($rule,)* }

        impl Rule {
            #[cfg(test)]
            pub const ALL: &[Rule] = &[$(Rule::$rule,)*];

            pub fn words(self) -> &'static str {
                match self { $(Rule::$rule => $words,)* }
            }
        }
    };
}

rules! {
    TimeCut: "the time is cut out of a line before it is compared",
    FixedWords: "fixed words must match",
    WholeLine: "the parts must match the whole line",
    HalfTheLetters: "the right words must cover half of the line's letters",
    NoLetters: "a line without letters is fitted only by a report that knows every word",
    WrongWord: "a value that is a different word is wrong",
    AnyName: "a report with several names fits if one of them does",
    BareNumber: "a running number alone may fit a line",
    NumberAtEdge: "the line must begin or end with that number",
    NumberUnique: "no other line may have that number in the same place",
    LongGap: "a long gap in the numbers stands for all lines in it",
    Place: "the place must hold the deleted line",
    EqualLines: "equal lines in a row share their places",
    CloseWidth: "a close place is at most 50 lines wide",
    Standing: "its width counts only the lines still there",
    Old: "a report that the untouched file has as well does not count",
    OldLabel: "an old report must have the same label",
    OldText: "an old report must have the same text",
    OldPlace: "an old report must overlap in its place",
    OldNumbers: "an old long gap excuses no numbers that it did not hold",
    OldOnce: "an old report excuses only one new one",
    Missing: "only the label missing counts as noticed",
    Mentioned: "unusual reports count as mentioned",
    Edge: "a report about the edge of the file counts for nothing",
    Best: "the best fitting report speaks for the line",
    FewestWrong: "the report with the fewest wrong words fits best",
    FewestUnknown: "then the one with the fewest unknown parts",
    FewestNames: "then the one that offers the fewest names",
    EveryWord: "a rebuilt line has no unknown word",
    OneName: "a report with several names never counts as rebuilt",
    First: "first means the very first on the screen, old reports included",
    Extra: "a new report that does not name the deleted line is extra",
    OnlyWrong: "a wrong report is the only answer if nothing names the line",
    Placebo: "new reports are held against other lines too",
    PlaceboRun: "a line equal to the deleted one beside it is no placebo",
    Promise: "a line marked rebuild or notice must be noticed",
    Modest: "a line marked vanish may be noticed",
    OneLineEach: "each report stands for one deleted line",
    KeyClaimed: "a row of a table is named by its whole key and its step",
    KeyRight: "every cell of the key and the step must be that of the row",
    KeyAlone: "no other row may have the same key and step",
    KeyPlace: "a row named by its key and step is close wherever it is put",
    KeyEnough: "a row is rebuilt if its key and its step are right and nothing is wrong",
    KeyWhole: "a row marked rebuild is rebuilt only if every cell is right",
    TotalClaims: "a total must claim at least one cell",
    TotalRight: "every cell that a total claims must be that of the row",
    TotalVague: "a total names no row for certain, so it never counts as rebuilt",
    TotalLast: "a report with a key and step fits better than a total",
    Stretch: "a stretch of steps that nobody has names the rows of its first and last step",
    OldRow: "an old report about a table may have moved",
}

/// Every rule, but for those switched off.
#[derive(Clone, Default)]
pub struct Rules {
    off: Vec<Rule>,
}

impl Rules {
    #[cfg(test)]
    pub fn without(rule: Rule) -> Rules {
        Rules { off: vec![rule] }
    }

    pub fn on(&self, rule: Rule) -> bool {
        !self.off.contains(&rule)
    }
}
