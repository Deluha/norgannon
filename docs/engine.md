# The engine

How nor learns the habits of a log, finds the lines that are missing, and knows in advance which ones it would miss. Tables use a different and simpler method: see [tables.md](tables.md).

A working prototype is in [`research/engine/`](../research/engine/). Where this page and the prototype disagree about a detail, the prototype is what produced the numbers. Read it for behaviour, then write your own.

## 1. The whole thing on one page

```
bytes ─ lines ─ times and words ─ kinds of line ─ keys and groups ─ rules
                                                                      │
                          what is missing now  ─ which rules may speak ─  what each rule guards
                                  │                                               │
                          the missing words                            a promise for every line
```

1. Cut the file into lines. Find the time on each line and take it out of the text.
2. Cut the text into words. Words that vary are slots.
3. Lines with the same fixed words are one kind.
4. Slots that hold the same values, such as a job number, are a key. Lines sharing one key are a group.
5. Learn rules: inside each group, and in the file as a whole, which kind usually stands between which others, what repeats on a clock, and what counts upwards.
6. For every gap, ask whether a line belongs there. That gives the ghosts.
7. For every line, ask what the rules would say if it were gone. That gives the promises.
8. Let a rule speak only if it has been right often enough for each time it complains.

**The idea that makes it work: put the suspect back before judging.** When a line is deleted, the rule that would catch it now has one exception, and looks weaker because of it. So nor judges each gap as if the missing line were still there. Two good things follow. A deletion never weakens its own witness. And the sum for "this line is missing" is the same as the sum for "this line is here, what if it went?", so a promise for every line costs one pass, with nothing deleted and nothing learned again.

## 2. Words and slots

- A **word** is a run of letters, digits, `_`, `.`, `-` and any byte above 127. Everything else is punctuation, and punctuation is always fixed. Dots at the end of a word are punctuation.
- A word with a digit in it is a **slot**: a number, an IPv4 address, a UUID, a run of 8 or more hexadecimal digits, or a mixture such as `r2d2`.
- A word without a digit starts out as fixed. Section 4 may turn it into a slot.
- `rdd_2_1` is cut into `rdd`, `2` and `1`, because every part is all letters or all digits. In `req-<uuid>`, the prefix is fixed.

Worth trying in session 2: the block numbers in HDFS logs can be negative (`blk_-7128`), and the prototype cuts those differently from positive ones, so one kind becomes many.

## 3. Times

**This part is new work.** The prototype was given each line's time by a script, with the text of the timestamp already removed and the rest of the line left alone. Do the same, but read the raw file.

| Form | Example |
|---|---|
| ISO, with `T` or a space, `.` or `,` before the fraction, and an optional zone | `2026-12-19 14:19:16.601`, `2026-12-19T14:19:16Z`, `2015-10-18 18:01:47,978` |
| Slashes | `2015/01/02 03:04:05`, `17/06/09 20:10:40` |
| Syslog, no year | `Dec 10 06:55:46` |
| Apache access and error logs | `10/Oct/2000:13:55:36 -0700`, `Sun Dec 04 04:47:44 2005` |
| Android | `03-17 16:13:38.811` |
| klog | `I0312 14:05:09.123456` |
| HDFS | `081109 203615` |
| Seconds or milliseconds since 1970 | `1512345678`, `1512345678.123`, `1512345678123` |
| Time of day only | `14:19:16`, `14:19:16.601` |

Rules, none of them tested yet:

- Try the forms in this order. Take the first one that is found at the same position in at least 80% of the first 1,000 lines that are not empty. "Position" means the number of words before it, or the number of tabs: `gh run view --log` writes job, tab, step, tab, time.
- Some lines carry two times. OpenStack's begin with a file name that contains a date. Take the first one that matches a form.
- A line without a time, such as a line of a stack trace, takes the time of the line above it. It is still a line of its own.
- Count in whole milliseconds. Cut extra digits off, do not round.
- Read a zone only if every line has one. Never guess one. Only order and distance matter.
- Without a year, start at 2000, which is a leap year. Add a year when the time falls back by more than 300 days.
- Times may run backwards. The order of the lines is the order of the file, always. Only the clock rule looks at times.
- With no times at all, everything works except the clock rule.

## 4. Kinds of line

Work on the **set of different lines**, never in reading order. Then deleting one line almost never changes the kinds.

1. Replace every slot with a mark. Lines that now look the same share a **skeleton**. The sample logs have between 6 and 184 skeletons in 2,000 lines, so the rest is cheap.
2. **Open single words.** Cover up one word of a skeleton. If five or more different words appear under the cover in otherwise equal skeletons, that position is a slot. A number seen there counts as three words. Repeat until nothing changes.
3. What is left is a **kind**. Its name is its text, with `{?}` for each slot.

This splits too finely and never merges two true kinds, in any of the eight samples. That is the right way round: a kind split in two weakens a rule, while two kinds merged into one hide it. With a limit of three or four different words instead of five, kinds began to merge.

The first prototype also opened pairs of words that only vary together, such as a user and a host. That changed nothing on the five files, so the final one leaves it out. A log where both are plain words may want it back.

## 5. Keys and groups

1. A **column** is one slot of one kind.
2. A value can be a key if it is an address, a UUID or a hexadecimal number, or has at least three characters and is not a decimal fraction.
3. Link two columns when they share enough keys: at least 3, and at least 30% of the different values in the smaller column. Count a shared key only if both columns first show it within 200 lines of each other, or within a fiftieth of the file if that is more. Without this nearness test, random numbers collide in long files, and noticed lines fell from 67% to 53%.
4. Columns linked together, directly or through others, form one **grouping**. Every key in it has a **group**: the lines that hold it in any of those columns, in file order.
5. Leave out a group that holds more than half the file. Leave out a grouping with fewer than five groups of two lines or more.
6. The whole file is always a grouping too, with a single group.

**Where a group starts and ends.** Measure the steps between lines that follow each other in a group, in lines. The length that 95 of 100 steps stay within, and at least 3, is the grouping's **reach**. A group really starts at its first line only if that line is more than one reach from the start of the file. Otherwise earlier lines may lie outside the file, and nor draws no conclusion there. The end works the same way. START and END then count as kinds, so a session that never closes is an ordinary gap.

**How far to look for a missing last line.** When a group lacks its last line, nothing in the group stands after the gap. Look as far as the longest step seen after *another* line of the same kind in this grouping, and at least one reach. A missing first line works the same way. Two mistakes were made here:

- Looking one reach only. The place was then too narrow for about one noticed line in thirty, and the right line was reported in the wrong place.
- Counting the step that belongs to the line itself. That step disappears together with the line. It broke 7 of about 5,900 promises. Without it, none broke.

## 6. The neighbour rules

These do most of the work. Alone, they notice 52% of lines on average. All rules together notice 58%.

**Counting.** In each grouping, count how often kind `b` comes directly after kind `a`: `c(a,b)`. Also `c(T)`, how often `T` occurs.

**Scoring.** Does `T` belong in the gap between `a` and `b`? Compare "`a`, `T`, `b`" with "`a`, `b`":

```
                 c(a,T) × c(T,b)
odds  =  ───────────────────────────        speak only at 8 or more
          c(T) × ( c(a,b) + ½ )
```

with the suspect put back, which means:

| | c(a,T), c(T,b), c(T) | c(a,b) |
|---|---|---|
| Looking at a gap | add 1 to each | subtract 1, for this very gap |
| Looking at a line that is present | as counted | as counted |

Both rows give the same number for the same line. That equality is the promise. If `a`, `T` and `b` are all the same kind, subtract 2 from `c(a,b)` in the second row, because two of those pairs contain the line itself.

`T` must have been seen at least twice on each side, itself included.

**Every kind that fits has a vote.** Its weight is `c(a,T) × c(T,b) / c(T)`. The heaviest wins, and its odds count. For a promise, the winner must be the line's own kind.

Some candidates differ in one fixed word only, such as `session closed for user jonas` and `session closed for user maria`. Call them **sisters**. When the winner has less than 0.9 of the votes that it and its sisters received, nor knows what is missing but not for whom. Then

- print `?` for that word: `session closed for user ?`;
- let any sister count as right, in the guards and in the promise;
- promise notice, never rebuild.

**With one more line of history.** The same sum, given one particular kind `z` before `a`:

```
odds  =  c(z,a,T) × c(a,T,b)  /  ( c(a,T) × ( c(z,a,b) + ½ ) )
```

It separates habits that depend on what happened two lines ago. Votes and sisters work the same way.

**Which rules may speak.** A rule is: this family, in this grouping, expecting `T` beside `a`. For each rule count

- its **guards**: the lines it would speak up for if they went missing;
- its **ghosts**: the gaps it complains about now, after merging (section 9).

| Guards for each ghost | It says |
|---|---|
| 20 or more | **missing** |
| 5 to 20, and at least 20 guards in all | **unusual** |
| anything else | nothing |

This is the only dial in the engine, and users never see it. At 50 instead of 20, noticed lines fall from 58% to 46%. At 10 they rise to 60%, for two thirds more reports.

The second row is there for real accidents. Take away a tenth of the lines of one kind, and the rule that should notice has about nine good cases for each bad one. At 20 it goes silent. In 38 such trials the first row alone noticed 4. With the second row, 24. Going below 5 found no more. On the six logs untouched, it adds 9 blocks of output to 13.

From one file nobody can tell a habit that broke from a choice made one time in ten, so the word is *unusual*. A good run settles it: see [compare.md](compare.md). The promise and the exit code count *missing* only.

Both rows also need odds of 8. So when more than about a ninth of a kind is lost, nor says nothing at all. In the example log with 845 closing lines, losing 30 is missing, losing 80 is unusual, and losing 100 is silence.

**The promise.** A line is promised if a rule guards it that would still say *missing* after the loss. The loss takes one guard away and adds one ghost:

```
guards − 1  ≥  20 × ( ghosts + 1 )
```

Leaving this out is the easiest mistake to make here, and it looks wonderful: 57% promised, of which 33% came true.

**The excuse.** A second, quieter version of the same mistake. Suppose a rule already has one true ghost. That gap is in `c(a,b)`, so every other line the rule watches looks a little less certain, and those close to the limit lose their guard. So, when counting what a rule guards, put its own current ghosts back first: subtract from `c(a,b)` the ghosts it now has between `a` and `b`. In the first prototype this cut broken promises from 20 to 4 in 5,757.

## 7. The other rules

**One side only.** The rules above need both neighbours. When several lines in a row are gone, the two ends of the gap never stood side by side before, so there is nothing to compare. But one end may still say something: `T` nearly always comes directly after `a`.

```
odds  =  c(a,T)  /  ( times a was followed by anything else + ½ )
```

with the suspect put back as before: add 1 above and subtract 1 below when looking at a gap. The same works backwards, for what comes directly before `b`. Two limits:

- Do not ask when `T` already stands on the other side of the gap.
- START and END are not lines. Where one of them is the usual neighbour, nothing is missing.

One side is weaker evidence, so these rules pay more: 20 guards for the first ghost, and 60 for every further one.

**Several lines in one gap.** Once `T` is placed after `a`, ask again between `T` and `b`. Try the left end first, then the right end, then both. Stop after 5 lines. Report a line found this way only if every rule that led to it may speak.

One side and several lines together add 2 points for single lines. They matter when three neighbours go at once: nor then names 43% of the lines instead of 31%. Of ten at once, 36% instead of 25%.

**What returns on a clock.** In each grouping, look at the times of all lines of one kind. The usual step is the middle one. A step is regular if it is within a tenth of the usual step, or within one second. The rule needs 5 regular steps and a usual step of at least 2 seconds.

```
odds  =  ( regular steps + ½ )  /  ( other steps + ½ )        leaving out this very gap
```

Two neighbours that lie `k` steps apart, with `k` from 2 to 50, miss `k − 1` lines. When several are missing, give each its own place: half a step either side of the moment it was due.

A silence of more than 50 steps, or one of 5 steps and more that is not a whole number of them, looks more like a program that stopped than like lost lines. Report it once, as *unusual*, and leave it out of the count of ghosts. If the same rule finds three or more of these, the program has a habit of stopping: report none. On a made-up service, one stop of three hours gives one report, and a machine switched off every night gives none.

**What counts upwards.** The same for every whole-number slot, with the number in place of the time. The usual step is the commonest one that is not zero, and regular means exactly that.

Numbers do not move while a program is down, so here a long gap does mean lost lines. Above 50 steps, make one report for the whole gap, with the first number, the last and the count. It counts as one ghost and is *missing*. If more lines would be missing than the file has, the counter was probably set anew: make it *unusual*.

A number that is due may be standing somewhere else. It is not missing if it is found:

- on one of the eight lines of the same rhythm before or after the gap, because lines written at the same moment may swap places; or
- on any line inside the gap, at any position, because several kinds may share the numbers. A line tied by that very key does not count. If the number is a session's, its other lines only show that the session was there.

**A number on every line.** Some logs number all their lines, whatever the kind. So also read the first three numbers of all lines as one sequence, if at least 90% of the lines have it. For a promise, that must still be so after the loss. This is one rule with one price.

- It knows the number of a missing line and never guesses the kind. A report that gives only the number still counts as noticing, because no other line has it.
- No single kind may then use that number as a sequence of its own. A kind that comes in bursts would miss every number that other kinds used in between.
- Every other rule may ask it. If exactly one number is absent where a line is missing, that is its number.
- Each absent number is one line. A report that names a line takes one of them, and those left over are printed alone.
- If the numbers run on without a gap where a line is missing, print `{?}` for its number, and add to `Why`: `The line numbers have no gap here, so it was probably never written.` Nothing else in nor can tell a lost line from one that never was.

**For both.** A gap is one ghost when counting, however long it is. Counting each missing line silenced the very rule that had found them: on a made-up gauge with 44 readings missing it then showed none, and otherwise all 44. A line is promised only if the line before it, the line itself and the line after it each stand one step apart.

## 8. Moved, not lost

Logs written by several threads change places all the time. Before reporting `T` between `a` and `b`, look 40 places either way in the same group for a `T` that stands where it does not belong: not after an `a`, not before a `b`, and following its own neighbour less than half as often as it follows `a`. If there is one, `T` was moved, and nor says nothing. A rule that looks at one side is judged on that side.

Without this check, reports on the untouched files go from 20 to 67 in 10,000 lines, and no more lines are noticed. In the first prototype it looked useless on the files the rules came from. On the unseen half of each file it cut false reports from 15.4 to 6.2 per 1,000 lines.

## 9. One missing line, one report

- Several rules often point at the same line. Merge ghosts of the same kind whose places overlap, and keep the best odds.
- **One gap of one group lacks one line.** The rules with and without the extra line of history may name different kinds for the same gap, and only one can be right. Keep the clearer vote. After that, a group knows more than the whole file, and two lines of history know more than one. After that, the better odds. Do the same when two groupings see sisters in overlapping places. Decide only between rules that have passed the limit, and leave the rules of section 7 out of it.
- Never merge two different keys of the same grouping. Two jobs that both lack their last line are two missing lines.
- Never merge ghosts that one rule placed side by side in one gap.
- A long gap in the numbers keeps its own report. A line that another rule names inside that gap is one of its lines, so do not count it twice.
- Order reports by guards for each ghost, then odds, then line number.
- A ghost at an uncertain start or end is not a report. It goes under "not counted".

Print one block for each kind, not for each ghost. On the untouched samples this gives between 0 and 5 blocks of missing lines.

**Check it by reading what else is reported.** One version of the prototype named the right line in 309 of 400 deletions in the example login log, and in 118 of those it named a wrong line beside it. Every score looked fine. With votes, this step and the wider place of section 5, the right line now stands alone in 1,172 of 1,193 noticed deletions on six LogHub files.

## 10. The promise for a whole group

The screen also says what happens when every line of one job or address is deleted. That needs its own calculation, because lines that vouch for each other vanish together.

1. Take the group's lines out of the counts: subtract the pairs they were part of, and add the pairs that now touch.
2. Look for ghosts only in the gaps this leaves, in every other grouping and in the file as a whole.
3. For each rule that raises one, subtract the guards that went with the group and add its new ghosts. It must still pass the limit of 20.
4. Put everything back.

Kinds and keys stay as they were. Tested against really deleting the group and learning everything again: the same verdict for 674 of 677 groups on six LogHub files, and for all 295 in the two example logs. Of the other three, two were noticed without having been promised, and one was promised and not noticed.

The prototype copies whole lists and needs 10 to 100 ms for each group. Touch only the neighbourhood of each removed line, and the cost follows the size of the group. On screen, try every group of a grouping up to 200, otherwise 200 spread evenly by position, and say how many were tried.

## 11. Filling in the words

For each slot of a missing line, try every source below on the **other** lines of that kind, where the answer is known. A source that was right `r` times out of `n` has the confidence `(r + ½) / (n + 1)`. The most trusted source wins.

1. The commonest value in this position.
2. A value from the line before or after the gap, from any of its positions, unchanged or a constant step away. Zeros in front are kept: after `007` comes `008`.
3. The same position in the previous or next line of this kind, unchanged or a constant step away. In a long silence, unchanged only.
4. If the lines of this kind before and after the gap agree on a value: that value.
5. Any value in the nearest lines of the same group, one of each kind.
6. The number that a counting rule expects.

The first prototype also had a lookup, where one known slot decides another, as an address decides its host name. The final one works without it and rebuilds more. Add it only if a measurement asks for it.

At 0.9 or more, print the value. Below that, print `{?}`. A line counts as **rebuild** only if every slot reaches 0.9. On six logs the final prototype claimed every word of about 4,670 deleted lines, and 99.2% of those were right in every word. In the first prototype, values between 0.5 and 0.9 were right anywhere from never to always, depending on the file.

Never learn from the line under test while judging whether it could be rebuilt. The time is never rebuilt, only bounded by its neighbours. Ports, durations and sizes cannot be recovered at all, and they are most of what is missing.

## 12. Whole numbers only

The same sum in floating point gave different bits in the browser and on the command line, which breaks rule 4 of [CLAUDE.md](../CLAUDE.md). It is not needed anywhere:

- Odds are fractions. Compare `p/q` with `r/s` by comparing `p × s` with `r × q` in `u128`. At 50 million lines the largest product needs 105 bits.
- The half becomes doubling: `c(a,b) + ½` is `(2c + 1) / 2`.
- Odds of 8, 20 guards for each ghost and 90% are all comparisons of whole numbers.
- Never print odds. The screen says "845 of 846".

## 13. Size and speed

Measured on a made-up log of one million lines and 92 MB, on one thread: 21 seconds and 1.5 GB. The target is 10 seconds and 500 MB. What will get it there:

- Store values as places in the file, not as strings. Store slots in one flat list, not one list per line.
- **Keep the best two candidates for each pair `(a, b)`.** `c(a,b)` divides every candidate alike, so the winner is the same for every gap between that pair. The second best is needed when a promise asks for "the best other than `T`".
- To find candidates for `(a, b)`, go through the shorter of two lists: what follows `a`, and what comes before `b`. Otherwise a file with one very common kind and thousands of rare ones takes a time that grows with the square of its length.
- Merge ghosts in one sweep over their sorted places. Comparing each with every other is the same trap.
- Sort before breaking ties, and never let the order of a hash map decide anything. The prototype broke this twice before anybody noticed, and scores moved by up to 24 points between two equal runs.

## 14. What to expect

Measured with the final prototype on 2,000 lines of each LogHub sample. Every line was really deleted, one at a time, and everything learned again.

| Log | Noticed | Rebuilt | Promises broken | Reports, nothing deleted | Three neighbours deleted: named | Ten: named |
|---|---|---|---|---|---|---|
| OpenSSH | 91.8% | 67.1% | 0 | 11 | 45% | 38% |
| Hadoop | 79.8% | 67.0% | 0 | 3 | 66% | 58% |
| Spark | 51.0% | 36.0% | 0 | 5 | 51% | 44% |
| OpenStack | 41.9% | 31.2% | 0 | 1 | 31% | 26% |
| Linux | 26.8% | 25.4% | 0 | 0 | 19% | 14% |
| **Average of these five** | **58.3%** | **45.3%** | **0** | **4** | **43%** | **36%** |
| Apache | 6.9% | 5.2% | 0 | 2 | 7% | 6% |
| HDFS, Zookeeper | 0% | 0% | 0 | 0 | | |
| The five files, lines shuffled | 0% | 0% | 0 | 0 | | |

The rules and limits were chosen while looking at the first six files. Expect less on logs nobody has tuned for: [scoreboard.md](scoreboard.md) section 7.

**What each rule adds**, five-file average, worked out from the promises (command `adds` in `research/engine`):

| Rules | Noticed | Rebuilt | Reports per file |
|---|---|---|---|
| Both neighbours, whole file only | 33.9% | 27.4% | 1.0 |
| Both neighbours, inside groups only | 36.0% | 26.3% | 1.4 |
| The two together | 50.4% | 39.8% | 2.4 |
| and one more line of history | 51.7% | 41.1% | 2.8 |
| and one side only | 53.6% | 43.1% | 3.6 |
| and the clock | 58.1% | 45.2% | 3.6 |
| and counting numbers | 58.2% | 45.3% | 4.0 |

Counting numbers adds little here because these logs carry no running number. With one, it changes everything:

| The same logs, each line starting with a running number | Plain copy | Numbered copy |
|---|---|---|
| Lines that could vanish | 166 in OpenSSH, 1,464 in Linux, 1,863 in Apache | 2 in each of eight logs, the first and the last |
| Whole groups noticed, OpenSSH sessions | 32 of 200 | 200 of 200 |
| Ten neighbours deleted: named | 36% on average | All |
| A piece of 100 lines deleted: noticed | 91% on average | Always |
| Reports on the untouched file | 0 to 11 | The same ones |

**What is lost when one rule is taken away:** the clock 4 points, one side only 1.7, the line of history 1.3, numbers 0.1, and the plain rule with both neighbours nothing at all. Build that one first anyway. It is the easiest to get right, and half of all lines are already noticed with it.

**Tried and dropped:** rules that expect equal numbers of two kinds in each group (0.8 points for 57% more reports), rules about how long a run of equal lines usually is (nothing), unusually long silences (a gap of 20 lines stood out in at most 3% of tries), and one score limit for all rules (weaker, and it cannot make a promise).

## 15. Traps

- **Scoring only whether the right line was named.** Count the wrong ones beside it too.
- **Testing the promise with the rules held fixed.** That checks a sum against itself. Learn everything again from the damaged file.
- **Allowing a rule no ghosts at all.** The rule that has just found something is then the one that goes silent. On OpenStack, 47% was promised and 7% came true.
- **Judging a feature that prevents false reports on the file it learned from.** Its value only shows on lines it has not seen.
- **Linking columns by shared values alone.** It works at 2,000 lines and fails at a million.
- **Lowering the five different words of section 4 to get tidier kinds.** Merged kinds hide habits.
- **Letting a kind claim a number that all kinds share.** On a numbered copy of the Linux log, the prototype once reported 612 missing lines in a file that lacked none. Every promise had been kept, so only the count of reports showed it. Test numbered logs with nothing deleted, too.
- **Quoting the one-line promise as protection against larger losses.** Removing three neighbours at once is already much harder: 45% of them are named in the SSH log, where 92% of single lines are.
- **Treating 0% on HDFS and Zookeeper as a bug to tune away.** Those samples were thinned out before publication, so neighbours carry no information. Report them.
- **Sampling.** 120 random deletions vary by about four points either way.

## 16. Every number that was chosen

| Number | Meaning |
|---|---|
| 5 | Different words that make a position a slot |
| 8 | Hexadecimal digits that make an identifier |
| 3 | Shortest key |
| 3 and 30% | Shared keys that link two columns |
| 200 lines or 1/50 | How near a shared key must first appear |
| 5 | Groups of two lines or more that make a grouping |
| 95% | Steps that define a grouping's reach, which is at least 3 lines |
| 8 to 1 | Least odds at which a rule speaks |
| 20 | Guards for each ghost: missing |
| 5, and 20 in all | Guards for each ghost: unusual |
| 60 | Guards for each further ghost of a rule that looks at one side. Anything from 41 to 200 gave the same result |
| 5 | Lines placed into one gap |
| 5 | Regular steps before a rhythm counts |
| 2 seconds | Fastest clock listened to |
| 1/10, or 1 second | How far a clock step may be off |
| 50 | Longest silence, in steps, in which each missing line has its own report |
| 5 | Steps after which a clock that comes back out of step has stopped |
| 2 | Stops of one clock that are still worth reporting |
| 3, and 90% | Leading numbers tried as one sequence through all kinds, and the lines that must have it |
| 8 | Lines of a rhythm, either side of a gap, where a number may stand out of order |
| 40 | Places searched for a line that moved |
| 0.9 | Least confidence for claiming a word, and least share of the votes |
| 300 | Examples examined for each source of a word |

Keep them in one file, with these explanations. Change one only with a before and after table from `cargo score --every`.

## 17. Whose ideas these are

Counting which event follows which comes from process mining, and from Perracotta and Synoptic. Finding kinds of line is an old subject: Drain, IPLoM, Logram. Judging a rule with one item left out, without learning again, is the PRESS statistic from 1974. The half added to small counts is Krichevsky and Trofimov's. Slots that decide other slots are functional dependencies. What seems to be new is the combination: using the leave-one-out sum to tell the reader, line by line, what a deletion would leave behind. [EVIDENCE.md](EVIDENCE.md) section 7 has the references.
