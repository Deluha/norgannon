# How the code is built

The rules here protect two promises: the same file always gives the same answer, and nothing a person opens ever leaves their machine.

## 1. Layout

```
Cargo.toml              workspace: the norgannon package, score/ and web/
src/lib.rs              the library's public functions, nothing else
src/hash.rs             our own 64-bit hash
src/settings.rs         every number that was chosen
src/learn.rs            all steps in order, from the text to the reports
src/tell.rs             what a report says: the words, the time, and the sentence that says why
src/text.rs             lines, and making them safe to print
src/words.rs            words and slots
src/time.rs             finding and reading timestamps
src/kinds.rs            kinds of line
src/groups.rs           keys and groups
src/rules/mod.rs        what every rule shares: who may speak, "is it really missing?", one report per line
src/rules/guards.rs     what each rule would say about each line, packed
src/rules/neighbours.rs what belongs between two lines, or beside one
src/rules/rhythm.rs     clocks, and numbers that count
src/rules/places.rs     finding quickly what overlaps a place in the file
src/audit.rs            the promise for each line
src/audit/known.rs      what is reported already where a line stands
src/whole.rs            the promise for whole groups
src/rebuild.rs          filling in the words of a missing line
src/like.rs             comparing with good runs, line by line
src/like/names.rs       what a line is called when runs are compared: what varies is left out
src/name.rs             the name of a file on the screen, and in a command to type
src/sort.rs             sorting, so that the page can share one sort
src/table.rs            tables: all steps in order, and the promise for whole days and shops
src/table/read.rs       reading a CSV, and what a column holds
src/table/grid.rs       finding the grid, and its holes
src/table/totals.rs     rows that add up the rows above them
src/table/audit.rs      the promise for each row
src/table/tell.rs       what is said about a table, and where a missing row belongs
src/screen.rs           the screen, --why and --audit
src/screen/like.rs      the same after comparing with good runs
src/screen/table.rs     the same for a table
src/report.rs           the JSON
src/report/table.rs     the JSON for a table
src/main.rs             the nor command: arguments, reading input, exit codes
score/                  the scoreboard (never published)
score/large.py          makes the four large logs of section 6, and measures the command on them
web/record.mjs          the page's sample record, one night in two copies
web/build.mjs           asks nor about every line of it, and writes web/dist/index.html
web/about.mjs           where a missing line is drawn
web/story.js            what the page says about the sample
web/Cargo.toml, src/     the engine of the page: the library, with a way in for bytes and a way out for text
web/page.html           the page around the frame, with everything that works without a script
web/frame.html          what is in the frame
web/page.js, page.css   rows, disc, panel and keys, and what the page does with the sample
web/own.js              a visitor's own file: opening it, what is missing, removing its lines
web/plain.js            what the page says about a visitor's own file
web/engine.js           runs the engine in a worker
web/unpack.js           unpacks it
web/check.mjs           tests the sample in real browsers
web/file.mjs            tests a visitor's own file in them
web/leak.mjs            tries to send a file out of the page
web/browser.mjs         what those tests share
web/same.mjs            compares the engine in the page with the command
web/speed.mjs           how long the engine of the page needs for 50 MB, and how much memory
web/install.mjs         does what the page says under Install, from this repository
tests/                  expected screens, and laws that must always hold
examples/               original example files used by the README and the tests
research/               experiments from the planning session; removed as sessions replace them
```

One package, `norgannon`, is published. It holds the library and the `nor` command, so `cargo install norgannon` works. From GitHub the name is needed as well, because `score` is a program too: `cargo install --git https://github.com/deluha/norgannon norgannon`. `score/` is never published, nor is the crate in `web/`.

## 2. Cargo.toml

```toml
[workspace]
members = ["score", "web"]

[package]
name = "norgannon"
version = "0.0.1"                # 0.1.0 in session 10
edition = "2024"
rust-version = "1.88"
license = "MIT"
description = "grep for what isn't there: finds the lines missing from a log or CSV"
repository = "https://github.com/deluha/norgannon"
include = ["/src", "/README.md", "/LICENSE"]

[lib]
path = "src/lib.rs"

[[bin]]
name = "nor"
path = "src/main.rs"
required-features = ["cli"]

[features]
default = ["cli"]
cli = ["dep:lexopt", "like"]
like = []                        # comparing with good runs, which the page cannot do

[dependencies]
hashbrown = { version = "0.17", default-features = false }
memchr    = { version = "2.8",  default-features = false }
lexopt    = { version = "0.3", optional = true }

[dev-dependencies]
proptest = { version = "1.12", default-features = false, features = ["std"] }
csv = "1.4"

[profile.dev]
opt-level = 1

[profile.release]
lto = "fat"
codegen-units = 1
panic = "abort"
overflow-checks = true

[profile.page]                   # the engine inside the page: section 8
inherits = "release"
opt-level = "z"
strip = true
```

Also commit:

- `rust-toolchain.toml` with `channel = "stable"`, `components = ["clippy", "rustfmt"]` and `targets = ["wasm32-unknown-unknown"]`. Do not pin an exact version there: in the planning container a pin downloaded a second 717 MB toolchain. Pin the exact version in CI only.
- `.cargo/config.toml` with the alias `score = "run --release --quiet --package score --"`.
- `.gitattributes` with `* text=auto eol=lf` and `tests/cases/** -text`.
- `.gitignore` with `/target`, `/score/fetched` and `/web/dist`.

**The version number.** crates.io takes each number only once, and an upload can never be replaced. So the package starts as 0.0.1. That is the version to upload after session 4, and 0.1.0 is kept for session 10.

A new run-time dependency needs a reason written here and the owner's agreement. The `csv` crate is used only in tests, to check our own reader: nor needs the byte position of each record, which that crate does not hand back directly. `score/` and `web/` are never published, so they may use ordinary crates such as `serde_json`.

## 3. The library

`src/lib.rs` starts with `#![no_std]` and `#![forbid(unsafe_code)]`, and then `extern crate alloc;`. That makes reading a file, looking at the clock, starting a thread or using the network a compile error inside the library. Everything it knows arrives as bytes.

```rust
pub struct Good<'a> {
    pub name: &'a str,              // the screen says "first at good-1.log:6"
    pub bytes: &'a [u8],
}
pub struct Options<'a> {
    pub like: &'a [Good<'a>],       // good runs, already read. Only with the feature `like`
    pub ignore: &'a [&'a str],      // codes to leave out
    pub lines: bool,                // read a CSV as plain lines (--lines)
    pub progress: Option<&'a dyn Fn(u32)>,  // told after each step how much is behind, in percent
}
pub struct Look<'a> {
    pub name: &'a str,
    pub again: &'a str,             // "nor app.log", for the commands that the screen suggests
    pub width: Option<usize>,       // cut lines of the file here
    pub colour: bool,
}
pub enum Problem {
    Empty, Binary { at: u64 }, TooLong { limit: u32 },
    Unlike { percent: u32 },                        // it shares hardly a line with the good runs
    Good { at: usize, problem: Box<Problem> },      // the fault lies with this good run
}

pub fn examine(file: &[u8], options: &Options) -> Result<Findings, Problem>;

impl Findings {
    pub fn missing(&self) -> u64;                   // lines labelled missing: decides between exit 0 and 1
    pub fn ignored(&self, code: &str) -> bool;      // did this code, to be left out, name a kind of line here?
    pub fn screen(&self, look: &Look) -> String;
    pub fn why(&self, code: &str, look: &Look) -> Option<String>;
    pub fn marks(&self, look: &Look) -> String;     // one line per input line, for --audit
    pub fn json(&self, name: &str, marks: bool) -> String;
}

impl Problem {
    pub fn message(&self, name: &str) -> String;    // the sentence shown to a person
}
pub fn printable(text: &[u8]) -> String;            // safe for a terminal; also for file names
```

`Findings` borrows the file.

The command, the page and the scoreboard all call `examine`. None of them reaches inside. Only the command line and the JSON are promised to stay stable; say so in the crate documentation.

## 4. Same file, same answer

1. Output depends on the input bytes, the options and nor's version. It never depends on the time, the machine, the locale or the folder. The file's name is printed and changes nothing else.
2. No `f32` or `f64` in the library. `ln` and `powf` gave different bits natively and in WebAssembly when tested. Compare two scores by cross-multiplying whole numbers in `u128`: see [engine.md](engine.md).
3. Never let the order of a hash map reach the output or a decision. Collect and sort first, or use a `BTreeMap`. The prototype broke this rule twice, and one file's score swung by up to 24 points between identical runs.
4. Every sort ends in a unique tie-break, such as a line number.
5. Use only `src/hash.rs`: 64-bit arithmetic, little-endian reads. A popular hash crate gave different values on 64-bit and WebAssembly.
6. `usize` never goes into a hash, a file format or a comparison between machines.
7. Before printing a rebuilt value as fact, compare real bytes, never hashes. The hash is public, so somebody could build a collision.

Ban `std::collections::HashMap` in `clippy.toml` (`disallowed-types`) and add `#![deny(clippy::float_arithmetic)]` to `lib.rs`.

## 5. Reading input

The command reads the whole file into memory once. Logs get cut short while they are open, and a mapped file would then crash the program.

| Input | What happens |
|---|---|
| A path | Read once; later growth is ignored |
| `-`, or no path with a pipe | Read to the end |
| Windows line endings | The `\r` is ignored for learning; output uses `\n` |
| UTF-8 byte-order mark | Skipped |
| UTF-16 with a byte-order mark | Converted before `examine` sees it, by `from_utf16`, which the command and the page share |
| Bytes that are not UTF-8 | Kept; shown as `\xNN` |
| A zero byte in the first 8 KiB, of a UTF-16 file once it is converted | Exit 2, with its position in the file as it was given |
| Starts with the gzip bytes `1f 8b` | Exit 2, suggesting `zcat` |
| No newline at the end | The last line may be half written, so anything next to it counts as the edge of the file |
| Over 4 GiB, or over 4 billion lines | Exit 2 |

File contents are hostile. Before printing, replace control characters (including escape) and characters that reverse text direction or cannot be seen with visible codes. `\x1b` stands for a byte and `\u{202e}` for a longer character. Tabs stay, and so do U+FE0E and U+FE0F, which many emoji carry. If the reader closes the pipe (`nor x | head`), stop quietly.

## 6. Speed and memory

Targets, on four ordinary cores:

| Input | Command | Page |
|---|---|---|
| 2,000 lines | 0.2 s | missing lines in 1 s, everything in 5 s |
| 50 MB, where the page stops at first | 6 s | 30 s |
| 1,000,000 lines, about 92 MB | 10 s and 500 MB of memory | not accepted |

Measured in session 9, on 1 January 2027, on four cores. *Before* is the engine of session 8 on the same machine: `million` and `postgres` minutes apart, `jobs` and `short` earlier that day, when the machine was faster. All in all it was slower than that of session 8, where the same engine took 12.5 seconds for the PostgreSQL log.

| Input | Command before | Command now | Page before | Page now |
|---|---|---|---|---|
| 2,000 lines, 213 KB | | under 0.1 s | | |
| `million`: 1,000,000 lines, 95 MB, jobs and requests and a clock mixed | 21.6 s, 1,661 MB | 6.1 s, 353 MB | not accepted | not accepted |
| `jobs`: 50 MB, 1,149,000 short lines, six for each job | 12.2 s, 2,062 MB | 2.7 s, 295 MB | 44.1 s, 3,041 MB | 13.2 s, 318 MB |
| `short`: 50 MB, 1,216,000 lines, three for each job | 12.2 s, 1,918 MB | 2.2 s, 311 MB | | 12.1 s, 321 MB |
| `postgres`: 50 MB, 470,000 lines, the PostgreSQL log of the scoreboard over and over | 16.4 s, 1,305 MB | 3.9 s, 172 MB | 44.3 s, 1,607 MB | 13.8 s, 217 MB |

**Every target is met, on one thread.** Of several runs of the final engine the slowest is given. Such a machine is shared, and the same program can take a third longer a minute later. To repeat it:

```
cargo build --release
python3 score/large.py         makes the four logs in target/large, and runs the command on them
node web/speed.mjs             the same for the engine of the page, in Node
```

What made the difference, in this order: what a rule says about a line is worked out once for each set of neighbours, and not once for each line; a guard takes 12 bytes and not 200, because what thousands of them share is kept once; a line is cut once, and lines that look alike share the result; groups are gathered by counting and not by sorting; and nothing is kept longer than somebody asks for it. No thread was needed, so rule 3 of CLAUDE.md stands as it is.

**The answers did not change.** Both versions were linked into one program, and everything they say was compared byte for byte: JSON with marks, screen, `--why`, `--like`, `--ignore`. That was done for every file of the scoreboard, and for more than 200,000 made-up or changed files. One exception is known, and nobody meets it by chance. Whether two lines are equal but for one word is decided by a 64-bit sum. Somebody can search for words whose sums agree by accident, and then lines that have nothing in common count as alike. That was so before, but with other words.

**The gate.** Seconds differ from machine to machine, so CI counts questions to the rules instead: one for each rule that is asked about a gap or a line, for each kind that it weighs, and for each report that it is compared with. `tests/growth.rs` doubles the lines of six logs. The count may grow at most 2.2 times. Measured: 1.7 to 2.2. It sees only work that is counted, so a slow step that asks no rule needs a test of its own, such as `values_that_crowd_one_place` in `tests/laws.rs`.

## 7. Tests

| Test | What it protects | When it runs |
|---|---|---|
| Unit tests beside the code | Words, timestamps, CSV splitting | always |
| `tests/screens.rs` | Every screen in the README and in command.md, run in `examples/`, and the exact screen and JSON for each folder in `tests/cases/`, on all three systems | always |
| `tests/like.rs` | Comparing with good runs, the traps of [compare.md](compare.md), and laws 1 to 3 for it, on made-up builds | always |
| `tests/tables.rs` | The rules of [tables.md](tables.md), on invented tables | always |
| `src/table/tests.rs` | Law 1 for tables: 150 invented ones close to every limit, each promised row and step deleted. Also those in which a promise was once broken, some of them in `tests/tables/` | always |
| `tests/laws.rs` | The laws below, on generated input, but for 1 and 5 | always |
| `tests/growth.rs` | Twice the lines are at most 2.2 times the work: section 6 | always |
| `score/src/laws.rs` | Laws 1 and 5. They need the scorer's made-up logs, and its judge: a second one could be wrong unnoticed | always |
| `cargo score` | How much nor finds, and whether its promises hold: [scoreboard.md](scoreboard.md) | after every engine change |
| `web/same.mjs` | The engine in the finished page gives the same JSON, screen, marks and reasons as the command, byte for byte | CI, and before merging page work |
| `web/check.mjs` | The page's sample, in a real browser | CI, and before merging page work |
| `web/file.mjs` | A visitor's own file, in a real browser, against the command | CI, and before merging page work |
| `web/leak.mjs` | Nothing that is opened in the page gets out by the ten ways of [page.md](page.md) section 8 | CI, and before merging page work |

`NOR_BLESS=1 cargo test --test screens` rewrites the expected output. Read the difference and explain it in the commit. Never bless a file to make a failure go away.

**The laws**

1. **A promise is kept.** For any file and any line marked rebuild or notice, nor reports that line when it is deleted and everything is learned again. The other way round is allowed: a line marked vanish may still be noticed. Test it on the made-up `small` logs of [scoreboard.md](scoreboard.md) section 5, every line of 130 of them in CI. The prototype still breaks about one promise in 1,000 there. So the test keeps a list of the known logs in which promises break, and how many. It accepts exactly those: one more fails, and one that no longer breaks fails too, so that the list gets shorter. To write it anew, run `cargo test -p score laws` and copy what it prints.
2. No input makes nor crash, hang or print a raw control character.
3. The order in which equal things are stored never changes the output. `examine_with_seed` is there for this test only: the seed changes the order of every hash map.
4. Our CSV reader agrees with the `csv` crate on where records start and end.
5. A file and the same file with different fixed words (a consistent made-up vocabulary) get the same verdict on every line. An identifier with digits in it, such as a UUID, is a value and stays one. Tested on every log that needs no download, with a list of exceptions like that of law 1.

## 8. The page's engine

**The sample needs no engine in the browser.** `web/build.mjs` runs the ordinary `nor` command on the record, and on a copy for each line with that line deleted. It writes the answers into the page and fails if one of them breaks a promise. The page needs no npm package. The browser tests need one, Playwright, and CI installs its three browsers. `web/package-lock.json` fixes its version.

**A visitor's own file does.** For that, `web/` is also a small crate around the library, compiled for `wasm32-unknown-unknown`. It is the only crate allowed to use `unsafe`. No `wasm-bindgen`: the interface is bytes in, text out.

```rust
#[unsafe(no_mangle)] pub extern "C" fn input(name: usize, file: usize) -> *mut u8   // room for both, one after the other
#[unsafe(no_mangle)] pub extern "C" fn read(options: u32) -> u32                    // 1: a CSV as plain lines. Gives 0 if it worked
#[unsafe(no_mangle)] pub extern "C" fn ask(what: u32, line: u32) -> usize           // length of the answer
#[unsafe(no_mangle)] pub extern "C" fn output() -> *const u8
```

`ask` gives the JSON, the screen that **Copy the report** needs, the marks, what holds one line, one line safe to print, or the row of a table that a line belongs to. The plan had one call that gave the JSON with every mark and reason. For a file of 11 MB that is 106 MB of text, so the page asks for reasons only when somebody points at a line. One copy of the engine reads one file: for a copy without one line the page starts another. The engine calls one function of the page, `progress`.

**Its size.** [page.md](page.md) section 9 allows 200 KB, packed. Built like the command it was 530 KB with gzip. What made it small, in this order of effect: `opt-level = "z"` and no names; one sort for everything (`src/sort.rs`); no `--like`; and LZMA in place of gzip, a fifth smaller, which the page unpacks itself (`web/unpack.js`, about 0.1 s). `web/build.mjs` packs it with the command `xz`. It is now 198.9 KB with the compiler of CI, and a newer compiler differs by a few hundred bytes. **There is hardly any room left:** whoever adds to the engine has to take something away. What is only there for good runs is switched off in one place, `Files::CAN_BE_SEVERAL` in `src/groups.rs`, and the compiler then leaves it out. What was tried and left out: `wasm-opt` saves 4 KB more, but would put a foreign tool between our source and an engine that reads private logs; switching off the overflow checks saves 10 KB, but then the page could answer wrongly where the command stops.

`z` costs speed. See section 6.

Everything is packed into one HTML file. The page's rules are in [page.md](page.md).

## 9. Continuous integration

`.github/workflows/ci.yml`, on pull requests and on pushes to `main`, with `permissions: contents: read`:

- **test** on Linux, macOS and Windows: format (Linux only), `clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --locked`.
- **library** on Linux: the library alone, built for `wasm32-unknown-unknown`, where there is no operating system it could call.
- **score** on Linux: `cargo score --check`, which fails if the committed results no longer match, or if a limit does not hold in them.
- **deny**: licences, known vulnerabilities, and a ban on networking crates (`reqwest`, `hyper`, `ureq`, `curl`, `tokio`, `socket2`, `openssl-sys`). Building this tool took 4 min 35 s, so it runs only here.
- **page** on Linux: build, `install.mjs`, which runs the install command that the page shows, `same.mjs`, and then in Chromium, Firefox and WebKit `check.mjs`, `file.mjs` and `leak.mjs`.
- **publish**, only on `main`, and only when all the others have passed: the very files that **page** tested go to GitHub Pages, at <https://deluha.github.io/norgannon/>. It alone may write, and only to Pages. The owner has to choose Settings, Pages, Source: GitHub Actions once.

Pin every action to a commit. These were current on 24 December 2026, the last two on 1 January 2027:

```
actions/checkout             v7.0.1  3d3c42e5aac5ba805825da76410c181273ba90b1
actions/deploy-pages         v5.0.1  368f82528645a54fb793d4d04e342629a3f51346
rust-lang/crates-io-auth-action v1.0.6  3268eb413133e2960fa4ae0e963ca76380c54cd9
EmbarkStudios/cargo-deny-action v2.1.5  bb119f768ea239e765aeaef5769558d4f21213aa
actions/setup-node           v7.2.0  8fccf151e3ba8038c300f83b40c8fd1e94f9c5ce
actions/upload-pages-artifact v5.0.1 184611a949513b20f61dfa428290541c8711cfdf
```

One more is needed later: `actions/attest-build-provenance` in session 10. Look up its newest release and pin its commit in the same way.

## 10. Release

A tag `v*` runs `release.yml`. It first fails if the tag and `Cargo.toml` disagree, then builds:

| Target | Runner |
|---|---|
| `x86_64-unknown-linux-musl` | ubuntu-24.04 |
| `aarch64-unknown-linux-musl` | ubuntu-24.04-arm |
| `aarch64-apple-darwin`, `x86_64-apple-darwin` | macos-15 |
| `x86_64-pc-windows-msvc` | windows-2025 |

Each archive holds `nor`, the README, the licence, and `THIRD_PARTY.md` with the notices of the crates inside. Add `SHA256SUMS` and a build attestation.

The first upload to crates.io needs the owner's own token, because trusted publishing only works for a package that already exists. The owner signs in to crates.io with GitHub, confirms an e-mail address, makes a token, and runs `cargo publish` on their own computer. **A token never goes into a chat.** After that, use trusted publishing and store no secret.

**Names, checked on 24 December 2026.** On crates.io `norgannon` is free and `nor` is taken by an unrelated 2021 package. On npm, the unrelated and active `nor-cli` package installs a command that is also called `nor`. So the package is `norgannon`, the command is `nor`, `nor --version` prints the package name, and we publish nothing on npm that installs a command.

## 11. Traps already found

- On the static Linux build, copying a few bytes of variable length in the hash made reading three times slower. Measure that build, since it is the one that ships.
- Chromium cannot unpack a file made of two joined gzip parts, which is common for rotated logs. Node can, so a Node-only test would miss it. This matters when gzip support is added after 0.1.
- GitHub release downloads were refused in the planning container. Do not depend on a tool that needs one.
- Wall-clock limits in CI fail at random. The same job varied by up to twice.
