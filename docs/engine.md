# The engine

How nor learns the habits of a log, finds the lines that are missing, and knows in advance which ones it would miss. Tables use a different and simpler method: see [tables.md](tables.md).

The engine is in [`src/`](../src/). Where this page says *the prototype*, it means an experiment from the planning session, which the engine replaced in session 3: [EVIDENCE.md](EVIDENCE.md) section 1 says how to see it.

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
- `rdd_2_1` is cut into `rdd`, `2` and `1`. Cut a word at `_` and `-`, never at a dot, if every part is either all digits or has no digit at all. In `req-<uuid>`, the prefix is fixed.

A minus sign directly after `_` belongs to the number: `blk_-1234` is `blk` and `-1234`, just as `blk_1234` is `blk` and `1234`. The prototype left the first one whole. With this rule the HDFS sample has 17 kinds instead of 31. In the other fourteen logs the kinds are the prototype's.

## 3. Times

The prototype was given each line's time by a script. nor reads the raw file. In each of the 17 logs of the scoreboard it cuts out exactly what the scorer's own pattern does, in every line, and the milliseconds are those that Python reads.

| Form | Example |
|---|---|
| ISO, with `T` or a space, `.` or `,` before the fraction, and an optional zone | `2026-12-19 14:19:16.601`, `2026-12-19T14:19:16Z`, `2026-12-19 14:19:16,601` |
| Slashes | `2026/12/19 14:19:16`, `26/12/19 14:19:16` |
| Apache error logs, with or without the year | `Sat Dec 19 14:19:16 2026` |
| Syslog, no year | `Dec 19 14:19:16` |
| Apache access logs | `19/Dec/2026:14:19:16 +0100` |
| Redis | `19 Dec 2026 14:19:16.601` |
| Android | `12-19 14:19:16.601` |
| klog | `I1219 14:19:16.601234` |
| HDFS | `261219 141916` |
| Seconds or milliseconds since 1970 | `1797689956`, `1797689956.601`, `1797689956601` |
| Time of day only | `14:19:16`, `14:19:16.601`, `14:19` |

Rules:

- Try the forms in this order. Take the first one that is found at the same position in at least 80% of the first 1,000 lines that are not empty. "Position" means the number of words before it, or the number of tabs: `gh run view --log` writes job, tab, step, tab, time.
- Cut out more than the time: a `[` or `]` that touches it, the zone (`Z`, ` UTC`, `+01:00`) and one space after it. The scorer does the same.
- No digit may touch a time. A form without the name of a month or a year of four digits may not touch a letter either, nor be joined to another digit by `.`, `:`, `-`, `/` or `_`. This keeps out network addresses and dates in file names.
- The weakest forms count only at the start of a line: HDFS, seconds and milliseconds since 1970, and `14:19`. Elsewhere such numbers are mostly something else, as in `file.c:14:19`.
- Look at the first 512 bytes of a line only.
- Some lines carry two times. OpenStack's begin with a file name that contains a date. Take the first one that matches a form.
- A line without a time, such as a line of a stack trace, takes the time of the line above it. It is still a line of its own.
- Count in whole milliseconds. Cut extra digits off, do not round.
- Read a zone only if every line has one. Never guess one. Only order and distance matter.
- Without a year, start at 2000, which is a leap year. Add a year when the time falls back by more than 300 days. Without a date, add a day when it falls back by more than 12 hours. A jump forward of more than 350 days, or 23 hours, takes it back: it is a late line from before midnight.
- Times may run backwards. The order of the lines is the order of the file, always. Only the clock rule looks at times.
- With no times at all, everything works except the clock rule.
- Not read yet: `[19-Dec-2026 14:19:16 UTC]` of PHP's error log, `12/19/2026`, and times with AM or PM. If more than a fifth of the lines have no time, as in a log full of stack traces, the file counts as one without times.
- Test with the page's sample record too. Its lines begin with `16:30`. If that is not read as a time, every minute becomes a value, and hundreds of promises change.

## 4. Kinds of line

Work on the **set of different lines**, never in reading order. Then deleting one line almost never changes the kinds.

1. Replace every slot with a mark. Lines that now look the same share a **skeleton**. The sample logs have between 6 and 184 skeletons in 2,000 lines, so the rest is cheap.
2. **Open single words.** Cover up one word of a skeleton. If five or more different words appear under the cover in otherwise equal skeletons, that position is a slot. A number seen there counts as three words. Repeat until nothing changes.
3. What is left is a **kind**. Its name is its text, with `{?}` for each slot. If a slot has the same value in every line of its kind, show that value instead, as in `api POST /orders 201 {?}`. It is still a slot, and it stays out of the kind's code. A kind needs four lines for that, so that the value is as sure as section 11 asks.

This splits too finely and never merges two true kinds, in any of the eight samples. That is the right way round: a kind split in two weakens a rule, while two kinds merged into one hide it. With a limit of three different words instead of five, kinds began to merge.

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

These do most of the work. Alone, they notice 52% of lines on average. All rules together notice 59%.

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

"As counted" holds only for the line's own kind. Every other candidate still gets 1 added to each count, because it is not at this place either way. The same goes for the rule with one more line of history and for the rules that look at one side.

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

- its **guards**: the lines it would speak up for if they went missing. A line counts only if it lies inside the place the rule would name (section 5);
- its **ghosts**: the gaps it complains about now, after merging (section 9).

| Guards for each ghost | It says |
|---|---|
| 20 or more | **missing** |
| 5 to 20, and at least 20 guards in all | **unusual** |
| anything else | nothing |

This is the only dial in the engine, and users never see it. At 50 instead of 20, noticed lines fall from 59% to 46%. At 10 they rise to 61%, for half as many reports again.

The second row is there for real accidents. Take away a tenth of the lines of one kind, and the rule that should notice has about nine good cases for each bad one. At 20 it goes silent. In 38 such trials the first row alone noticed 4. With the second row, 24. Going below 5 found no more. On the six logs untouched, it adds 8 blocks of output to 10.

From one file nobody can tell a habit that broke from a choice made one time in ten, so the word is *unusual*. A good run settles it: see [compare.md](compare.md). The promise and the exit code count *missing* only.

**Held and failed, on the screen.** `845 of 846` counts what its sentence says, not guards. *Held* is how often `T` really stood there, and the second number adds the times something else did. For "`a` is followed by `T`", that is `c(a,T)`, and every time `a` was followed by anything. For "`a` and `b`, with `T` between them", it is the times `a`, `T`, `b` stood in a row, and those plus `c(a,b)`. If a report names several kinds, or a word is left open, all lines that fit it count as `T`. With one more line of history, nor compares only two outcomes, so the sentence says no more than that: `this one came 66 times within 1 second, and nothing more came once`. For a clock or a counter, it is the regular steps, and all of them. The guards are fewer, 838 in this example, because 7 of those 845 lines could vanish unnoticed. The limit of 20 looks at guards and ghosts only.

Both rows also need odds of 8. So when more than about a ninth of a kind is lost, nor says nothing at all. In the example log with 845 closing lines, losing 30 is missing, losing 80 is unusual, and losing 100 is silence.

**The promise.** A line is promised if a rule guards it that would still say *missing* after the loss. Usually the loss takes one guard away and adds one ghost:

```
guards − 1  ≥  20 × ( ghosts + 1 )
```

Leaving this out is the easiest mistake to make here, and it looks wonderful. In the first prototype, 57% of lines were promised and only a third of those promises came true.

"Usually" is not enough. On 240 small random logs that rule broke 334 of 24,018 promises, although it broke none on fifteen real or larger files. Small logs stand at the limits. So work out what this loss really changes:

- **Two ghosts instead of one.** In `a a T a a T`, losing the first `T` leaves four `a` in a row, and the rule with one more line of history then expects `T` twice. If `a` and `b` are the same kind, ask that rule about the next gap too, and count what it finds.
- **Fewer guards.** Lines beside the lost one may be guarded by the same rule, and not any more. Take away those within two lines in the group. On a clock or a counter, take away both neighbours.
- **Weaker evidence.** All counts of `T` fall by one for the other lines as well. Count only guards that would still reach odds of 8 then.
- **Another place.** At the open end of a group, the place can become one line shorter. Promise nothing for a line that stands at its very edge.
- **Other kinds.** A line can be the only one with the fifth different word of a slot. Without it the slot closes and one kind becomes four. Promise nothing for it.
- **Another winner.** When a report names several kinds (section 9), their votes are nearly equal, and the loss can change which one leads. So count the ghosts of all the rules for those kinds together.
- **A rival.** When several ghosts compete for one gap (section 9), let the ghosts that are reported already compete too.

With these and the two points on clocks in section 7, the same 240 logs break none, for 0.6% fewer promises. On 520 new random logs of thirteen shapes, 38 of 41,719 broke, all in 7 of the logs.

Session 2 found more, by deleting every promised line of some 2,000 small logs and 17 others:

- **A report that says too little.** `open {?}` for `open door` tells nobody which line went. Promise nothing unless at least half of the line's letters would stand in the report. Words that never vary count as known. Filling in more words (section 11) wins such lines back.
- **The neighbours meet.** Without the line, `a` and `b` stand side by side. That adds one to `c(a,b)`, and `a` or `b` may themselves be candidates for the gap. So count for a promise as it will be after the loss, not only for the line's own kind.
- **The excuse is for counting only.** The ghosts that a rule has now are put back when its guards are counted. After a real loss they still speak against it. So a promise must also hold without the excuse.
- **A line that explains a gap beside it.** Section 8 may excuse a gap because of a single line. Without that line the gap speaks too, and its report may take the place of the right one. So note for each excused gap whether one line alone excuses it, and which.
- **An old report in the way.** A wide report that is there already may take in the new ghost as the same line (section 9). Then nothing new is said. Or an old report with the same words goes with the line, and the new one merely replaces it.
- **Another rule speaks for this one.** Of the ghosts for one line only one is reported (section 9). It must have the right place and enough words too, even if its own rule guards nothing here.
- **Another reach.** The steps of the lost line go with it, and the reach of the grouping can shrink or grow. Where a group is open, work with the least reach that may be left. With the most, an old report near the end of the file may fall silent.
- **The whole grouping goes.** Five groups of two lines or more are needed, and a group may hold half the file at most. A line can stand at either limit.
- **The first line of its kind.** If equal votes went to the kind that appears first, a loss could change which that is. So they go by the text of the kind.

On the 1,313 small logs that showed most of these (`small:100-160` and `small:200-239`), 22 of 61,228 promises still break, 20 of them in one log. On 520 logs with seeds nobody had looked at (`small:300-339`) it was 61 of 24,574, or 2.5 in 1,000, 50 of them in one log.

Session 3 found four more, on 1,300 small logs that nobody had looked at:

- **The gap after the next one.** Without the line, the next gap follows another pair of lines, and the rule with one more line of history may expect something there. Its ghost can be of the same kind, close by, and speak in place of the right one. So note for each line what the loss would let that rule say about the next gap.
- **An old report that falls silent.** The ghost that the loss adds may be the one too many for another rule, one that has a report now. If the two reports read the same and their places overlap, nothing new is said: one goes and one comes. The same if an old report rests on several ghosts with different places, and another of them then speaks. Promise nothing in these cases.
- **The edge of the file.** A group near the end of the file is not judged, because more lines may follow it. When the reach shrinks by a line, it is. Count what the rules would say about such groups as ghosts already. And a guard that needs to know where its group starts or ends holds only if that is still known with the greatest reach.
- **A clock whose usual step moves.** Then other lines lose their regular steps too. A line is a firm guard only if both its own steps still fit at both ends of the range of section 7.

Then the engine was tried on logs that already lack lines: real ones cut into pieces, with 1, 2, 5 or 10% of the lines taken out, or numbered first. There many rules have ghosts and stand near their limits, and up to 1 promise in 6 broke. What helped:

- **Count again without the line.** For a rule that would have 8 guards or fewer to spare, take the line out of the counts, ask the rule about all its gaps and all its guards again, and put the line back. It says exactly whether the rule still speaks. A rule with more than 500 guards promises nothing when it stands at its limit: counting again would take too long.
- **A gap that changes hands.** Where the votes are close, the loss of one line can change the winner at other gaps too. And a habit gets clearer when one of its exceptions goes, so odds that were just too low can become good enough. Or the loss sets two lines side by side and so gives a kind one more vote: in a log where one job left out the same step twice running, that broke 52 of 120 promises. Such gaps count as ghosts beforehand.
- **A name that drops out.** Of three names in a report, the last may be missing after the loss. A guard is firm only if its line would still be named.
- **What decides between two rules** is the odds that the report will have. Those leave out no ghosts. The excuse serves only to count guards.
- **Two reports become one through a third.** If a rule joins two others that do not overlap, the first of the three speaks for all, and its place must be right.
- **A number that another report takes.** One more absent number changes which report gets which. Promise nothing if an old report could take the new number.
- **One reason leans on another.** Section 8 may find two lines that excuse a gap, and the second is a reason only because of the first. So note such a gap for each of them.

**The excuse.** A second, quieter version of the same mistake. Suppose a rule already has one true ghost. That gap is in `c(a,b)`, so every other line the rule watches looks a little less certain, and those close to the limit lose their guard. So, when counting what a rule guards, put its own current ghosts back first: subtract from `c(a,b)` the ghosts it now has between `a` and `b`. In the first prototype this cut broken promises from 20 to 4 in 5,757.

## 7. The other rules

**One side only.** The rules above need both neighbours. When several lines in a row are gone, the two ends of the gap never stood side by side before, so there is nothing to compare. But one end may still say something: `T` nearly always comes directly after `a`.

```
odds  =  c(a,T)  /  ( times a was followed by anything else + ½ )
```

with the suspect put back as before: add 1 above and subtract 1 below when looking at a gap. The same works backwards, for what comes directly before `b`. Three limits:

- Do not ask when `T`, or a sister of `T`, already stands on the other side of the gap.
- START and END are not lines. Where one of them is the usual neighbour, nothing is missing.
- In the whole file, expect nothing after the last line of a kind, and nothing before the first. What has ended owes nothing. When a line is tested, leave it out before looking for the last one.
- Where a group begins or ends, expect only what some other group has begun or ended with. A user who logs in and out many times has a `logout` before each `login`, but not before the first.

One side is weaker evidence, so these rules pay more: 20 guards for the first ghost, and 60 for every further one. *Unusual* costs a quarter of that, and always at least 20 guards in all. Ask both ends at every gap, each on its own.

**Several lines in one gap.** Once `T` is placed after `a`, ask again between `T` and `b`. For these second and later lines, try the left end first, then the right end, then both. Stop after 5 lines. A line found this way is reported, and counted as a ghost, only if every rule that led to it may speak. It is never *unusual*. If its own rule has named it in this gap already, it is the same line: counting it twice silenced the rule.

One side and several lines together add 2 points for single lines. They matter when three neighbours go at once: nor then names 41% of the lines instead of 28%. Of ten at once, 28% instead of 18.5%.

**What returns on a clock.** In each grouping, look at the times of all lines of one kind. The usual step is the middle one. A step is regular if it is within a tenth of the usual step, or within one second. The rule needs 5 regular steps and a usual step of at least 2 seconds.

```
odds  =  ( regular steps + ½ )  /  ( other steps + ½ )        leaving out this very gap
```

Two neighbours that lie `k` steps apart, with `k` from 2 to 50, miss `k − 1` lines. Give each missing line its own place, also when there is only one: half a step either side of the moment it was due. Before that, 71 promised lines had a place wider than 50 lines, because two beats of a slow clock stand far apart. Now 6 do.

A silence of more than 50 steps, or one of 5 steps and more that is not a whole number of them, looks more like a program that stopped than like lost lines. Report it once, as *unusual*, and leave it out of the count of ghosts. If the same rule finds three or more of these, the program has a habit of stopping: report none. On a made-up service, one stop of three hours gives one report, and a machine switched off every night gives none.

Now and then a program comes back in step by chance. So once a clock has stopped three times out of step, its silences of 5 steps and more count as stops as well, whole or not. The same goes for a clock so fast that a tolerance of one second lets nearly every silence look whole: a usual step under 6 seconds.

A clock that is not heard any more for more than 50 steps before the file ends has stopped too. Only in the whole file, because a job may end.

**What counts upwards.** The same for every whole-number slot, with the number in place of the time. The usual step is the commonest one that is not zero, and regular means exactly that.

Numbers do not move while a program is down, so here a long gap does mean lost lines. Above 50 steps, make one report for the whole gap, with the first number, the last and the count. It counts as one ghost and is *missing*. If more lines would be missing than the file has, the counter was probably set anew: make it *unusual*. The same if all long gaps of one rule together would hold more lines than the file has.

A number that is due may be standing somewhere else. It is not missing if it is found:

- on one of the eight lines of the same rhythm before or after the gap, because lines written at the same moment may swap places; or
- on any line inside the gap, at any position, because several kinds may share the numbers. A line tied by that very key does not count. If the number is a session's, its other lines only show that the session was there.

**A number on every line.** Some logs number all their lines, whatever the kind. So also read the first three numbers of all lines as one sequence, if at least 90% of the lines have it. For a promise, that must still be so after the loss. This is one rule with one price.

- It knows the number of a missing line and never guesses the kind. A report that gives only the number still counts as noticing, because no other line has it.
- It is no key. Another counter that passes the same numbers would seem to belong to the same groups.
- It is no such number if the same ones come again and again: at least 90% must differ, or the count falls back at most once in 100 lines.
- No single kind may then use that number as a sequence of its own. A kind that comes in bursts would miss every number that other kinds used in between.
- Every other rule may ask it. If exactly one number is absent where a line is missing, that is its number. This holds too if the rule that misses the line counts something else, such as packets.
- Each absent number is one line. A report that names a line takes one of them, and those left over are printed alone.
- If the numbers run on without a gap where a line is missing, print `{?}` for its number, and add to `Why`: `The line numbers have no gap here, so it was probably never written.` Nothing else in nor can tell a lost line from one that never was.

**The excuse and the promise, here too.** When counting guards, take the rule's own current gaps out of the other steps, as in section 6. For a promise, also take away the two regular steps the line belongs to. Without this, a clock with 142 guards promised all of them and kept none.

The usual step of a clock is a middle value, and it moves a little when a line goes. Work out how far it can move: from one place below the middle of the sorted steps to two above. Promise only if the line's double step still fits at both ends of that range, and if no other irregular step would then start to look like a missing line. If one would, count it as a further ghost.

**For both.** A gap is one ghost when counting, however long it is. Counting each missing line silenced the very rule that had found them: on a made-up gauge with 44 readings missing it then showed none, and otherwise all 44. A line is promised only if the line before it, the line itself and the line after it each stand one step apart.

## 8. Is it really missing?

Logs written by several threads change places all the time, and several jobs write at once. So before a neighbour rule reports or promises `T` in a gap, look for a simpler reason why `T` is not there.

1. **It has moved.** Look at the 40 places on either side in the same group for a `T` that stands where it does not belong: not after an `a`, not before a `b`, and following its own neighbour less than half as often as it follows `a`. If there is one, `T` was moved. A rule that looks at one side is judged on that side.
2. **Another job wrote in between.** Only in the whole file, where the lines of all jobs mix. `T` is not missing if it is the very next line in a job of the line before the gap, or the one just before in a job of the line after it.
3. **A variant stands there.** Only inside groups. A line in the gap carries the same key and is a sister of `T`. Look at every line in the gap, not only at those of the group: a kind seen once or twice shares too few keys to be linked to any group.

**Ask the same question when promising.** The line being tested is then still in the file, so leave it out everywhere: it is not one of the 40 places, not the next line of its job, and not a variant of itself. The prototype forgot the first of these. After the gap it looked at 39 other lines when promising, and at 40 when the line was really gone. That broke 2 of 634 promises in the first Redis log it met, and none in the logs it had been built on.

What the checks are worth, with nothing deleted. This was measured one version earlier, before several kinds could share a report:

| | Five LogHub files, 10,000 lines: missing, unusual | Four of our recordings, 5,601 lines: missing, unusual | Lines of those recordings promised |
|---|---|---|---|
| All checks | 15, 39 | 3, 0 | 4,401 |
| Without the first | 46, 79 | 13, 25 | 4,830 |
| Without the second | 19, 46 | 5, 2 | |
| Without the third | 15, 39 | 4, 0 | |
| Without the limit on what has ended (section 7) | 16, 39 | 6, 0 | 4,402 |

On the recordings every report is false, because nothing was deleted from them. So the first check costs promises there and is worth it.

**Known false reports**, found by the review of session 3 on made-up logs that lack nothing. In a job with an optional step, `sent` may be called *unusual* before that step. An identifier of hexadecimal digits that happens to have only letters, such as `dbdefb`, is taken for a word: its line becomes a kind of its own and is missed where it stands. In both cases the cure would touch a settled rule.

**What still slips through.** The three false reports on the recordings have two causes. One PostgreSQL session of 284 closed without sending a statement, which looks exactly like a statement that got lost. And twice two Redis clients overlapped: open, open, close, close. Their lines share no key, so nor sees an "open" without its "close".

## 9. One missing line, one report

- Several rules often point at the same line. Merge ghosts of the same kind whose places overlap. Keep one of them whole, with its place: one that is sure of every fixed word, then the one with the best odds. Narrowing the place to the overlap broke 7 of 468 promises.
- A ghost joins others only if it can be the same line as **every one** of them. Otherwise a wide ghost, such as one for a whole day at one address, takes in the lines that two sessions of that day lack, and two missing lines give one report. In OpenSSH this broke 14 of 1,805 promises.
- **One gap of one group lacks one line.** The rules with and without the extra line of history may name different kinds for the same gap, and only one can be right. Keep the clearer vote. After that, a group knows more than the whole file, and two lines of history know more than one. After that, the better odds. Do the same when two groupings see sisters in overlapping places, or when one of them names the other's kind among several. Otherwise one lost line was reported twice, each time under another first name. Decide only between rules that have passed the limit, and leave the rules of section 7 out of it.
- In a group, `T` may be expected directly after `a`, and also after the line that follows `a`. That is one missing line in two gaps side by side. The rule that looks at one side gives way.
- Never merge two different keys of the same grouping. Two jobs that both lack their last line are two missing lines.
- Never merge ghosts that one rule placed side by side in one gap.
- In the whole file, the rule about the line before a gap and the rule about the line after it can name two places, because other jobs write in between. If a rule that knows the job rests on the same line as one of them, that one says the same.
- A report that offers several kinds gives way to a rule of section 7 that is sure of one of them. If the jobs that send mail are numbered 4000, 4021, 4042, the counter knows that it is mail which job 4210 lacks.
- A long gap in the numbers keeps its own report. A line that another rule names inside that gap is one of its lines, so do not count it twice. Nor does a long gap in the numbers of one kind count beside a long gap in the numbers of all lines.
- Order reports by guards for each ghost, then odds, then line number.
- A ghost at an uncertain start or end is not a report. It goes under "not counted": what a rule that says *missing* would expect there if the group were known to be whole. It counts against no rule.

**Several quite different kinds may fit one gap.** In PHP's log, a request for any of three files can stand between `Accepted` and `Closing`. The most votes win, but the name is then often wrong although something really is missing. So when the winner has less than 0.9 of all votes, name the next kinds as well, until they have 0.9 together, three at most:

```
? GET /index.php?n={?}
  or GET /a.css
  or GET /b.css
```

Any of them counts, in the guards and in the promise, as with sisters. Promise notice, never rebuild. Only the rules that look at both neighbours need this. In PHP's log it raised noticed lines from 86% to 99%, and the 56 of 400 deletions that had been answered only with a wrong name fell to none. It costs a few rebuilds where one kind was the best guess: OpenSSH went from 67% to 66%.

Print one block for each kind, not for each ghost. On the untouched samples this gives between 0 and 5 blocks of missing lines.

**Check it by reading what else is reported.** One version of the prototype named the right line in 309 of 400 deletions in the example login log, and in 118 of those it named a wrong line beside it. Every score looked fine. With votes, this step and the wider place of section 5, the right line now stands alone in 1,194 of 1,211 noticed deletions on six LogHub files.

## 10. The promise for a whole group

The screen also says what happens when every line of one job or address is deleted. That needs its own calculation, because lines that vouch for each other vanish together.

Try only groups of two lines or more that hold neither the first nor the last line of the file.

1. Take the group's lines out of the counts: subtract the pairs they were part of, and add the pairs that now touch.
2. Look for ghosts only in the gaps this leaves, in every other grouping and in the file as a whole.
3. For each rule that raises one, subtract the guards that went with the group and add its new ghosts. It must still pass the limit of 20. A new ghost counts only if it names one of the group's lines, in its place.
4. Put everything back.

Count only firm guards, as for a single line. Kinds and keys stay as they were. The prototype was tested against really deleting the group and learning everything again: the same verdict for 675 of 677 groups on six LogHub files, for all 295 in the two example logs, and for 109 of 110 in our recordings. Of the other three, two were noticed without having been promised. One, in PostgreSQL, was promised and not noticed.

Three more things can go wrong, all found on logs that lack lines already:

- **The evidence goes with the group.** If a line for every attempt goes and the lines between them do not, those stand side by side many times over, and the odds can sink below 8 in the whole file. So count what the rule still guards with the group gone, until there are enough. The steps of section 6 for a rule at its limit do this for one line.
- **A silence that is a stop.** Judge the silences that the loss leaves in a clock as section 7 does: for a clock with a habit of stopping, four missing beats in a row are a stop.
- **A number with the wrong name.** An absent number goes to the line that another rule names in the same place. If that could be another kind of line than the lost one, promise nothing for the number.

Only the neighbourhood of each removed line is touched, so the cost follows the size of the group, not of the file. On screen, try every group of a grouping up to 200, otherwise 200 spread evenly by position, and say how many were tried.

## 11. Filling in the words

For each slot of a missing line, try every source below on the **other** lines of that kind, where the answer is known. A source that was right `r` times out of `n` has the confidence `(r + ½) / (n + 1)`. The most trusted source wins. One exception: when a counting rule covers the slot, its answer is final, also when its answer is "unknown".

1. The commonest value in this position.
2. A value from the line before or after the gap, from any of its positions, unchanged or a constant step away. Zeros in front are kept: after `007` comes `008`.
3. The same position in the previous or next line of this kind, unchanged or a constant step away. In a long silence, unchanged only. If the two lines differ there, only the other times that two such lines differed count.
4. If the lines of this kind before and after the gap agree on a value: that value.
5. Any value in the nearest lines of the same group, one of each kind.
6. The number that a counting rule expects.

**Counted once.** Each source is counted with all examples when it is first asked for, not anew for each line. For a line under test, the examples it takes part in are taken out, and those that its loss would make are added, so the answer is exactly the one after a real loss. Only what holds in more than half of the examples is kept. A source that is sure enough held that often before the few were taken out as well. Up to 24 examples are kept as they are and counted each time.

Source 5 is asked only for slots that no other source knows, because it takes the longest. It looks at 256 groups at most, and in each at the first and the last line of the kind. They are chosen by the hash of the key, so that a lost line does not change the choice. Of two sources that are equally sure, the first in the list wins, and within one source the word whose text comes first.

The first prototype also had a lookup, where one known slot decides another, as an address decides its host name. The final one works without it and rebuilds more. Add it only if a measurement asks for it.

At 0.9 or more, print the value. Below that, print `{?}`. A line counts as **rebuild** only if every slot reaches 0.9.

Take the gap from one rule: a neighbour rule inside a group if there is one, whether it looks at one side or both, else the one with the best odds. A line is promised as rebuild only if its place is at most 50 lines wide. It must name a single kind. The line is still there, so compare: if any word would be wrong, promise notice. Without that check, 38 *rebuild* promises were wrong on four logs.

On six logs the final prototype claimed every word of 4,639 deleted lines, and 99.2% of those were right in every word. In the first prototype, values between 0.5 and 0.9 were right anywhere from never to always, depending on the file.

Never learn from the line under test while judging whether it could be rebuilt. The time is never rebuilt, only bounded by its neighbours. Ports, durations and sizes cannot be recovered at all, and they are most of what is missing.

## 12. Whole numbers only

The same sum in floating point gave different bits in the browser and on the command line, which breaks rule 4 of [CLAUDE.md](../CLAUDE.md). It is not needed anywhere. The prototype still uses it.

- Odds are fractions. Compare `p/q` with `r/s` by comparing `p × s` with `r × q` in `u128`. At 50 million lines the largest product needs 105 bits.
- The half becomes doubling: `c(a,b) + ½` is `(2c + 1) / 2`.
- Votes have to be added up, and fractions with many different bottoms do not fit. So give every vote a whole weight, `c(a,T) × c(T,b) × 2³² / c(T)` rounded down, in `u128`. Use that one weight for the order of the votes and for the shares of 0.9, both at gaps and in promises. Of equal weights the commoner kind comes first, and only then the order of the texts: other words must not change the answer.
- Odds of 8, 20 guards for each ghost and 90% are all comparisons of whole numbers.
- Never print odds. The screen says "845 of 846".

## 13. Size and speed

The prototype, on a made-up log of one million lines and 92 MB, on one thread: 21 seconds and 1.5 GB. The target is 10 seconds and 500 MB. After session 2, with the neighbour rules only, a made-up log of one million lines and 76 MB takes 4.6 seconds and 536 MB. With all rules, the promise and the words, another one of 94 MB took 18 seconds and 1.3 GB. Session 9 brought such a log to 6 seconds and 353 MB: [code.md](code.md) section 6. What got it there, and what keeps a strange file from taking forever:

- Store values as places in the file, not as strings. Store slots in one flat list, not one list per line.
- **Keep the heaviest votes for each pair `(a, b)`**, and the sum of them all. `c(a,b)` divides every candidate alike, so the winner is the same for every gap between that pair. A promise weighs a few kinds again: the line's own, its neighbours, and the sisters of the winner. All others weigh what they did. This is done where more than 32 kinds fit, and 16 votes are kept.
- To find candidates for `(a, b)`, go through the shorter of two lists: what follows `a`, and what comes before `b`. Otherwise a file with one very common kind and thousands of rare ones takes a time that grows with the square of its length.
- **No shape of file may take forever.** These did, and the time grew with the square of the file or faster. Now it grows with the file. Only a file made to do harm has most of these shapes, but a busy log that lacks lines has the fourth:

| Shape | Size | Before | Now | What helped |
|---|---|---|---|---|
| Two common kinds with thousands of rare ones between them | 545 KB | 8.3 s | 0.3 s | The heaviest votes are kept, as above |
| Each opened position opens the next | 1 MB | 4.1 s | 0.1 s | Section 4 looks again only at the kinds that have just changed |
| 40 columns of numbers that run on together | 19 KB | 7.6 s | under 0.1 s | Limits on what one line may have to say in its groups |
| 1,600 jobs at once, 2% of the lines lost | 1.2 MB | 10 s | 0.4 s | Of all reports that do the same to a line, one stands for the others |
| 60,000 missing heartbeats and one session that never closed | 1.5 MB | 19 s | 0.3 s | What overlaps a place is found by where it lies |

- The limits are the rows of section 16 that say so. Where one is reached, nor looks at less, or promises nothing. A limit on what nor *listens to* must rest on something that no loss can change, such as the number of slots of a kind. One that rested on the groups was tried, and broke 144 of 200 promises: the loss of one line joined two columns, the limit was reached, and the rule that should have missed the line fell silent. They are far from any log we have: the largest number of rules that see one line is 21 there, and the limit is 64. The slowest shapes that we could still find take 3 to 4 seconds for each megabyte.
- What is left: a file whose every line is guarded by dozens of rules needs about 600 bytes of memory for each byte of its own. And a report looks back for the last line with a time, one line at a time, which is slow if a long part of the file has none.
- Merge ghosts in one sweep over their sorted places. Comparing each with every other is the same trap.
- Sort before breaking ties, and never let the order of a hash map decide anything. The prototype broke this twice before anybody noticed, and scores moved by up to 24 points between two equal runs.

## 14. What to expect

Measured with the final prototype on 2,000 lines of each LogHub sample. Every line was really deleted, one at a time, and everything learned again.

| Log | Noticed | Rebuilt | Promises broken | Nothing deleted: missing, unusual | Three neighbours deleted: named | Ten: named |
|---|---|---|---|---|---|---|
| OpenSSH | 94.4% | 65.9% | 0 | 11, 36 | 47% | 18% |
| Hadoop | 79.7% | 66.9% | 0 | 2, 2 | 61% | 45% |
| Spark | 51.0% | 36.0% | 0 | 1, 0 | 50% | 44% |
| OpenStack | 42.9% | 31.1% | 0 | 1, 1 | 31% | 23% |
| Linux | 27.9% | 25.4% | 0 | 0, 0 | 15% | 11% |
| **Average of these five** | **59.2%** | **45.1%** | **0** | **3, 8** | **41%** | **28%** |
| Apache | 6.9% | 5.2% | 0 | 2, 4 | 4% | 1% |
| HDFS, Zookeeper | 0% | 0% | 0 | 0, 0 | | |
| The five files, lines shuffled | 0% | 0% | 0 | 0, 0 | | |

*Named* lets each report stand for one deleted line. If one report counts for every deleted line of its kind, the last two columns average 43% and 36%, which flatters.

The rules and limits were chosen while looking at the first six files. Expect less on logs nobody has tuned for: [scoreboard.md](scoreboard.md) section 7. What happened on logs the prototype had never seen is in [EVIDENCE.md](EVIDENCE.md) section 1.

**What each rule adds**, five-file average, worked out from the promises (command `adds` in `research/engine`):

| Rules | Noticed | Rebuilt | Reports per file |
|---|---|---|---|
| Both neighbours, whole file only | 35.0% | 28.0% | 0.4 |
| Both neighbours, inside groups only | 36.2% | 25.8% | 1.4 |
| The two together | 51.3% | 39.4% | 1.8 |
| and one more line of history | 52.4% | 40.8% | 2.0 |
| and one side only | 54.4% | 42.9% | 2.6 |
| and the clock | 58.9% | 44.9% | 2.6 |
| and counting numbers | 59.0% | 45.0% | 3.0 |

The checks of section 8 were on in every row.

Counting numbers adds little here because these logs carry no running number. With one, it changes everything:

| The same logs, each line starting with a running number | Plain copy | Numbered copy |
|---|---|---|
| Lines that could vanish | 116 in OpenSSH, 1,442 in Linux, 1,863 in Apache | 2 in each of eight logs, the first and the last |
| Whole groups noticed, OpenSSH sessions | 32 of 200 | 200 of 200 |
| Ten neighbours deleted: anything noticed | In 73% of the gaps, on average | Always |
| A piece of 100 lines deleted: noticed | 90% on average | Always |
| Reports on the untouched file | 0 to 11 | The same ones |

**What is lost when one rule is taken away:** the clock 3.9 points, one side only 1.8, the line of history 1.0, numbers 0.1, and the plain rule with both neighbours 0.4. Build that one first anyway. It is the easiest to get right, and half of all lines are already noticed with it.

**Tried and dropped:** rules that expect equal numbers of two kinds in each group (0.8 points for 57% more reports), rules about how long a run of equal lines usually is (nothing), unusually long silences (a gap of 20 lines stood out in at most 3% of tries), and one score limit for all rules (weaker, and it cannot make a promise).

## 15. Traps

- **Scoring only whether the right line was named.** Count the wrong ones beside it too.
- **Testing the promise with the rules held fixed.** That checks a sum against itself. Learn everything again from the damaged file.
- **Allowing a rule no ghosts at all.** The rule that has just found something is then the one that goes silent. On OpenStack, 47% was promised and 7% came true.
- **Judging a feature that prevents false reports on the file it learned from.** Its value only shows on lines it has not seen.
- **Linking columns by shared values alone.** It works at 2,000 lines and fails at a million.
- **Lowering the five different words of section 4 to get tidier kinds.** Merged kinds hide habits.
- **Counting the line under test as one of the places to search.** It broke promises on the first unseen log and nowhere else. See section 8.
- **Trusting the files a rule was made on.** On LogHub the prototype kept every promise and gave 2 reports in 1,000 lines. On the first two logs it had never seen, it broke 2 promises and gave 9 false reports in 2,648 lines. Two checks of section 8 and two limits of section 7 came from those nine.
- **Letting a kind claim a number that all kinds share.** On a numbered copy of the Linux log, the prototype once reported 612 missing lines in a file that lacked none. Every promise had been kept, so only the count of reports showed it. Test numbered logs with nothing deleted, too.
- **Quoting the one-line promise as protection against larger losses.** Removing three neighbours at once is already much harder: 47% of them are named in the SSH log, where 94% of single lines are.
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
| 32 | Columns with which each column that shows a key is compared. Only a hostile file has more |
| 128 | Slots at the beginning of a line that may hold a key. Only a hostile file has more that do |
| 5 | Groups of two lines or more that make a grouping |
| 95% | Steps that define a grouping's reach, which is at least 3 lines |
| 8 to 1 | Least odds at which a rule speaks |
| 20 | Guards for each ghost: missing |
| 5, and 20 in all | Guards for each ghost: unusual |
| 60 | Guards for each further ghost of a rule that looks at one side. Anything from 41 to 200 gave the same promises and the same missing lines |
| 5 | Lines placed into one gap |
| 5 | Regular steps before a rhythm counts |
| 2 seconds | Fastest clock listened to |
| 1/10, or 1 second | How far a clock step may be off |
| 50 | Longest silence, in steps, in which each missing line has its own report |
| 5 | Steps after which a clock that comes back out of step has stopped |
| 2 | Stops of one clock that are still worth reporting |
| 3 | Different kinds that one report may name |
| 3, and 90% | Leading numbers tried as one sequence through all kinds, and the lines that must have it |
| 8 | Lines of a rhythm, either side of a gap, where a number may stand out of order |
| 6 | How many times longer than its tolerance the step of a clock must be before long silences count as lost lines |
| 64 | Lines with the number that is due that are looked at, before it is taken for present |
| 8 | Guards to spare below which a rule is counted again without the line |
| 500 | Guards above which that takes too long |
| 2 million | Gaps and guards that are asked about again in one file, for single lines and once more for whole groups. Rules that are left over promise nothing. Our logs need 100,000 |
| 64 | Rules that see one line. If there are more, nor promises nothing for it. Our logs reach 21 |
| 3,000 | Reports that lie over one line, before nor promises nothing for it. Our logs reach 7 |
| 128 | Reports over one line that each do something else to what the rules say about it. With more, nor promises nothing for it |
| 24 | Slots at the beginning of a line whose numbers are heard in each group. Those of the others are heard in the whole file only |
| 128 | Slots of a line, times the groups in which it stands. With more, nor promises nothing for it. Our logs reach no more than 33 |
| 32 | Groups in which the lines of a group stand on average, for that group to be tried. Our logs reach 4 |
| 40 | Places searched on either side for a line that moved, not counting the line under test |
| 0.9 | Least confidence for claiming a word, and least share of the votes |
| 256 | Groups examined for what the lines of one group know about each other |
| 24 | Examples that are kept and counted anew. Of more, only what most have in common is kept |
| 32 | Slots of a line that are compared with those of another. Only a hostile file has more |
| 50 lines | Widest place of a line that is promised as rebuild |

They are in `src/settings.rs`, with these explanations. Change one only with a before and after table from `cargo score --every`.

## 17. Whose ideas these are

Counting which event follows which comes from process mining, and from Perracotta and Synoptic. Finding kinds of line is an old subject: Drain, IPLoM, Logram. Judging a rule with one item left out, without learning again, is the PRESS statistic from 1974. The half added to small counts is Krichevsky and Trofimov's. Slots that decide other slots are functional dependencies. What seems to be new is the combination: using the leave-one-out sum to tell the reader, line by line, what a deletion would leave behind. [EVIDENCE.md](EVIDENCE.md) section 7 has the references.
