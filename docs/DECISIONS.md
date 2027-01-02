# Decisions

Settled during the planning session of 23 and 24 December 2026, with one amendment of 31 December, under "Warnings". Each has a reason, so that a later session can tell whether the reason still holds.

## The choice

The brief was open: anything original, loosely inspired by Norgannon, the titan keeper of magic and lore in World of Warcraft. Eighteen ideas were written down. Six were prototyped and argued against. The owner chose `nor`.

| Idea | In one line | Why not |
|---|---|---|
| **nor** | grep for what isn't there | Chosen |
| Ten Thousand Years | Draw a warning, watch 400 generations copy it until it means something else | A close second. Meaning drifted into noise unless history was steered, and an earlier small game shares the premise |
| Unwitnessed | A heist game where you are everywhere the guards cannot prove you are not | 74% of levels rewarded thought, but a level stopped the player about 33 times to ask a question |
| Palimpsest | A printed photo that regrows from a torn scrap | A small scrap holds about 400 bytes, which is a faceless smudge |
| Unkillable | A web page that survives being cut in half | It works, at four times the size, for a problem few people have |
| Hearsay | A secret locked with a fairy tale | Opened about 8% of the time after two retellings |

**How nor fits the brief.** In the lore, the Discs of Norgannon are the record of a world. They are most interesting where they were tampered with. A tool that reads a record and says what is not in it is the keeper's own job. `nor` is also the first three letters of the name, and the logic gate that is true only when nothing is there.

## The product

| Decision | Why | Instead of |
|---|---|---|
| The audit comes before the findings | It says how much silence is worth. "Nothing missing" means little if half the file could vanish unnoticed | Findings first, audit behind a flag |
| Always print two numbers: any one line deleted, and every line of one group deleted | Lines that share a session vouch for each other. Remove them all and no witness is left: in an SSH log, 32 of 200 whole sessions were noticed, against 94% of single lines | One flattering percentage |
| The promise is about this file as it stands | Promises made from the first half of a file missed what happened in the second by about 19 points on average | Claiming to protect future lines. Still true of every promise. Warnings follow a rule of their own: see "Warnings" |
| One command, no subcommands | The first word is a file name | `nor audit`, `nor why` |
| No settings for sensitivity | People would turn it until the reports they dislike disappear | A threshold flag |
| Exit codes 0, 1 and 2, with 1 only for "missing" | A CI step must pass when all is well | grep's order |
| `--like` compares text and hides only what always varies | Comparing kinds of line hid which test never ran | Reusing the engine |
| `--like` compares line by line only if the good runs repeat each other | Asking whether the broken run looks familiar fails when it prints a long stack trace, which is when it is needed | Measuring the checked log |
| `--ignore` with `--like` leaves out one line, not the whole block that it gives its name | A neighbour that goes missing later would be hidden with it, although nor had promised to notice it | Leaving out the block |
| With one good run, reports are "unusual" and exit 0; with two, "missing" and exit 1 | One run cannot tell always from once | Demanding three runs |
| `--like` stays, although logfold can name absent lines too | On 40 defects logfold named 25 as it comes, and all of them with five options and a file of masks that we chose for it. It gives no place, no block and no exit code for an absent line: [compare.md](compare.md) section 6 | Dropping the feature |
| If the good runs do not repeat each other, their habits are counted without the checked log | A log that lost half the lines of one kind would otherwise count as proof that the habit does not hold | Learning from all files together |
| Tables have their own method | In a table every row is the same kind, so neighbours say nothing | Treating rows as log lines |
| `--lines` reads a CSV as plain lines | Deciding what a file is can go wrong, and the user must be able to correct it | Guessing without a way out |
| One line of advice instead of a `harden` command | The answer is always the same: start each line with a running number | A command that simulates changes |
| Never say that numbering stops tampering | Whoever can edit the file can renumber it | "A record nobody can quietly edit" |
| The page offers no way to save an edited file | nor never helps a removal look natural | An export button |
| The page's sample is worked out when the page is built | The first thing a stranger sees then needs no WebAssembly, and every mark is tested before it ships | Running the engine in the browser first |
| The page says that one gap is left, and does not say that the browser stops it from sending anything | Chromium connects to another address before it refuses to go there, and hints such as `prerender` pass every lock we know of: [page.md](page.md) section 8 | The sentence that was planned |
| The page's engine is packed with LZMA, and has no `--like` | With gzip alone it was far over the 200 KB that the page allows: [code.md](code.md) section 8 | A higher limit |
| The page runs inside a sandboxed frame, without WebRTC | A policy against network requests alone let several of ten ways out stay open: [page.md](page.md) section 8 | Promising privacy because of the policy |
| On the page, one removal at a time | One removal changes 6% of the other marks on average, and to a visitor that looks random | Redrawing every mark after each click |

## The engine

The words in this table (rule, guard, ghost, promise) are explained in [CLAUDE.md](../CLAUDE.md).

| Decision | Why | Instead of |
|---|---|---|
| Judge every rule with the suspect put back | Deleting a line must not weaken the very rule that would catch it | A fixed 95% or 99% cut-off, which found nothing at all in one log |
| A rule says "missing" only while it guards at least 20 lines for each ghost it raises. In plain words: the habit must have held 20 times for each time it seems to fail | One number controls both honesty and noise. At 20, 59% of lines are noticed; at 50, 46%. At 10 it is 61%, for half as many reports again | A score threshold |
| Between 5 and 20 it says "unusual", which counts for nothing in the audit or the exit code | When a tenth of one kind of line was lost at once, the strict rule noticed 4 of 38 such accidents. With this one, 24 | Silence, or a looser "missing" |
| When promising, charge one more ghost in advance. In plain words: count the loss itself as one more failure | The deletion will raise that ghost. Without this, the first prototype promised 57% of lines, and only a third of those promises came true | Promising from the rules as they stand |
| Work out everything a loss changes, not just one guard and one ghost ([engine.md](engine.md) section 6) | The short sum kept every promise on fifteen real or larger files, and broke 334 of 24,018 on small random logs. The full one costs 0.6% of the promises | A flat margin: it hides most of the breaks and takes away most of OpenStack's promises |
| When several quite different kinds fit one gap, name up to three | With one name, 56 of 400 deletions in PHP's log were answered only with a wrong name | Always naming the likeliest |
| When counting what a rule guards, put its own current ghosts back first | Rules near the limit went silent because of their own finding. In the first prototype this cut broken promises from 20 to 4 in 5,757 | Ignoring it |
| When a promise is made, leave out everything the line itself contributed, even the distance to its neighbour | Seven promises broke because of that distance. Two more broke because the line under test was counted among the places to search. Now none of 14,155 breaks on real or larger files | Trusting that one line cannot matter |
| Before calling a line missing, ask whether there is a simpler reason: it moved, another job wrote in between, or a line that differs in one word stands there | Each of these produced false reports in complete logs that the prototype had never seen: [engine.md](engine.md) section 8 | Reporting every gap where a habit fails |
| After the last line of a kind, and before the first, expect nothing in the file as a whole | What has ended owes nothing | Reporting the end of every phase |
| A number that runs through every line is one rule with one price, and it never guesses what the line said | With a price for each kind, 353 of 2,229 lines in the example log could still vanish although every line had a number. When it guessed the kind, it was sometimes wrong | Guessing the kind from the neighbours |
| A long jump in the numbers is one *missing* report with a count. A clock that stops is one *unusual* report, or none if it stops often | At first, gaps of more than 50 steps were ignored. A numbered log could then lose 60 lines in a row, and a heartbeat could stop for a day, without a word. Reporting them added 2 unusual reports on 31 test files | Ignoring long gaps, or calling a stopped program missing lines |
| Every kind that fits a gap votes, and one gap gets one report | On one log, over a third of the prototype's correct reports came with a wrong one beside them, and no score showed it | Reporting whatever each rule says |
| Find kinds of line from the set of different lines, not in reading order | One deletion then almost never changes the kinds | The usual streaming method |
| Whole numbers only | Floating point gave different bits natively and in WebAssembly | Decimal scores |
| Say `{?}` for any word that is not at least 90% certain | A confident wrong word is worse than a gap | Best guesses |

## Warnings

Added on 31 December 2026, with the owner's agreement, for sessions 11 to 13. Until then nor was to speak only about the file as it stands. That still holds for the audit, the promise, *missing* and *unusual*. [predict.md](predict.md) has the details.

| Decision | Why | Instead of |
|---|---|---|
| nor may say what followed the same point in earlier runs, as a count | It helps before a run has failed, and it can be checked | A promise, or a percentage of risk |
| A warning never changes the exit code or the audit | A CI step must not fail on a guess, and a broken warning must not cost the promise its credit | A fourth label beside *missing* |
| The test and its marks come before the feature, and what fails is taken out | In the first trial, one mistake in the test hid six of seven wrong warnings | Judging the feature by its examples |
| Learn from runs that are known to have failed | The only method of three that found most failures: 6,560 of 6,668, with 1,614 wrong warnings. That is not yet good enough to ship | Guessing from one log, where no rule that held half the time spoke again within an hour of an alert |
| Overdue jobs and slower steps are stated as facts, on trial | As a sign of failure, silence was wrong twice as often as right | Calling them warnings |
| After 0.1.0 | The engine is frozen and judged in session 9, and this must not delay it | Adding it to 0.1 |
| Take ideas from the owner's other projects, and change nothing there | None of them holds a predictor | A shared library |

## The code

| Decision | Why | Instead of |
|---|---|---|
| Rust: one package with a library and a command, and a page built from the same library | The page and the command cannot disagree | Two engines |
| The library cannot touch files, network, clock or threads | "Nothing leaves your machine" becomes something the compiler checks | A written rule |
| The scoreboard before the engine | An engine that defines its own success always succeeds | Testing at the end |
| Record complete logs ourselves, beside the public ones | Nobody knows what is missing from a public log. In our own recordings nothing is, so every report there is known to be false | Counting reports on public logs and hoping |
| The scorer sees only text and JSON | Same reason | Scoring by the engine's own kinds |
| Read the whole file into memory, up to 4 GiB | Logs get cut short while open, and a mapped file would crash the program | Memory mapping |
| Hand-written JSON and argument handling, three run-time dependencies | A small tool that reads private logs should be easy to audit | Larger frameworks |
| Package `norgannon`, command `nor` | The crate name `nor` is taken | Renaming the command |
| The first upload is version 0.0.1 | It reserves the name after session 4, and 0.1.0 stays free for the real release | Using up 0.1.0 early |

## What changed since the idea was pitched

The pitch was "I can defend 77% of this file and rebuild 34% of it". Those figures came from 120 random deletions in one SSH log, with a throwaway engine that was handed the kinds of line.

- Deleting every line instead of 120, that engine scored 68% and 24%.
- The prototype behind this plan finds the kinds itself and scores 94% and 66% on the same log.
- That SSH log is an easy one. Across five public logs the average is 59% noticed and 45% rebuilt. In some logs, such as Apache's error log, almost any line could vanish.
- On the first two logs it had never seen, the prototype broke 2 promises and gave 9 false reports. Both causes are fixed, and four more logs recorded afterwards gave neither: [EVIDENCE.md](EVIDENCE.md) section 1.

That spread is why the audit is the product, and not a footnote.

## Not in 0.1

The duel, a second forged copy on the page, gzip, a GitHub Action, source code, following live files, several files at once, dates in tables that are not ISO, records over several lines, saved baselines, a configuration file, warnings about failures, and any comparison with a language model. [ROADMAP.md](ROADMAP.md) lists what may come later.

## Open, for the owner

1. **Does Corrow House feel right as the page's only story?** Session 7 built it, and it can still be changed. The page shows one invented night in a listening house, where a disc was taken down and never put back. [page.md](page.md) section 1 tells it, and <https://deluha.github.io/norgannon/> shows it. The plan assumes yes.
2. **Can the duel wait?** That is the idea of a small game on the page, in which the visitor tries to hide the secret without leaving a trace. It was tested and was not yet fun: [page.md](page.md) section 10. The plan assumes it waits until after 0.1.
3. **After session 4: put the package on crates.io?** It reserves the name, and needs the owner's account. Recommended.
4. **Should the faults that session 9 found be repaired before 0.1.0?** Of 18 reports on real logs, 2 were right, while every promise on new logs was kept. [EVIDENCE.md](EVIDENCE.md) section 10 lists the faults. The README and the page say so plainly, so 0.1.0 could be released as it is. If the engine is changed first, the unseen test and the judged round no longer describe it, and new logs are needed to test it again.
