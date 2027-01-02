# The page

The page is where a stranger meets nor. It has one job: within ten seconds, somebody who has never heard of the tool removes a line, and the page already knew what would happen.

There is no landing page above it. The first screen is a record, already marked, under this headline:

> **Remove any line. I have already written down whether I will notice.**

It is built from [`web/`](../web/): `cargo build --release`, then `node web/build.mjs`, and the page is `web/dist/index.html`. `web/build.mjs` also needs the engine: its first lines say how to build that. Three tests open the page in a browser: `node web/check.mjs` the sample, `node web/file.mjs` a visitor's own file, and `node web/leak.mjs` the locks of section 8.

## 1. The setting

**Corrow House** is a listening house on a hill road. People come at night, take a disc from the shelf, hear it on the plate and leave. An instrument by the door writes everything down. The page is that instrument speaking. It has no name and calls itself "I".

Corrow, who had the instrument made, came last. She took down disc 001, heard it, and never put it back. Her own instrument recorded that.

**Voice**

- First person, short plain sentences, at most 14 words each.
- It says only what the engine really found.
- No jokes, threats, old-fashioned spelling or exclamation marks.
- Small grey text is the tool's own voice: facts and counts.
- The story voice speaks only about the sample. On a visitor's own file, the page uses plain tool language. Somebody with a broken log needs answers, not atmosphere. Keep the two sets of text in separate files.

Everything is original. No names, places, art or text from any game. The nod to Norgannon is the idea itself: a keeper of records, a set of discs, and one that is not where it should be.

## 2. The sample record

One winter night, 16:30 to 08:00, in 353 lines: 32 visitors, and then Corrow. [`web/record.mjs`](../web/record.mjs) writes it.

```
16:30 clock: bell 4112
16:32 glass: the last of the light
16:36 door: opened by Ashby with key 2
16:37 lamp: lit for Ashby
16:38 shelf: disc 214 taken down by Ashby
16:44 plate: disc 214 heard by Ashby, 5 minutes
16:45 shelf: disc 214 put back
16:46 lamp: put out after Ashby
16:47 door: closed after Ashby with key 2
16:49 door: opened by Imber with key 3
```

| What nor finds in it (`node web/build.mjs`) | |
|---|---|
| Lines written back, noticed, lost | 74%, 14%, 12% |
| Marks that came true when every line was really removed | 353 of 353, and 353 of 353 in the numbered copy |
| Missing from the untouched record | One line, `shelf: disc 001 put back` |
| Whole visits noticed when taken out | 0 of 32 |
| The same, with a visit number on each opening of the door | 31 of 32. Nothing comes before the first |

- `glass:` remarks happen once and nothing depends on them. They are the lines a visitor can get away with: 10% to 15% of all lines, at least three of them on the first laptop screen. No five may differ in one word only, or the engine takes that word for a slot.
- Disc numbers have three digits, because the engine ignores shorter numbers as identities. Visit numbers start above them, so the two never meet.
- Bells and a few remarks follow Corrow's visit until morning. Otherwise her missing line would sit at the edge of the file and not be counted.
- A bell may ring while a disc is heard or between two visitors, never between two short steps of a visit. There the engine promises less than it does, and sixteen lines marked lost would have been noticed.
- The line that says a disc was heard also names who heard it. Otherwise only one line would name disc 001 once Corrow's hearing is removed, and nor promises nothing for that line.
- The first and the last line of any file can always go unnoticed. The page says so: "It stands at the edge of the record. I need something on both sides."
- The first opening of the door can go unnoticed too, but nor mentions it under *not counted*. So the page does not say that it knows nothing: "Remove this and I will not count it as missing." and "It is gone. One may be missing there, but I do not count it. You get away with it."
- **Work out everything at build time with the real engine:** the marks, the reasons, the percentages, and what appears after each removal. Write it into the page. The sample then needs no engine in the browser. Never type a figure by hand.
- **The build fails if a single mark is wrong.** It really removes every line, one at a time, and compares. It also counts every reason anew from the record. A line marked lost must raise no report at all, but for one that is *not counted*. If a mark breaks, change the record, never the result.

## 3. Layout

![The page on a laptop](pictures/page.png)

<img src="pictures/page-phone.png" alt="The page on a phone, in dark colours, after the visits were numbered" width="300">

**1000 px and wider.** Two columns, 5 to 7, each scrolling on its own. Left: the headline, the disc picture, two lines of explanation, the key to the marks, and the panel where the instrument speaks. Right: the record, in rows 27 px high.

**Under 760 px.** One column: a header with `nor`, **Open a file**, Install and Source, which stays at the top, the headline with a 104 px disc, the explanation, the key, the record in rows 44 px high. What the instrument says, and every button, live in a sheet fixed to the bottom. Buttons above the record push it down on the first removal. The sheet comes after the record, for the Tab key as for the eye.

**In between.** The phone layout with a 160 px disc.

Under 560 px of height the phone layout is used at any width. In two columns every button stays in the window, and so do the words that were just said. In the sheet, at phone heights from 560 px on, too; in a lower window the sheet may have to be scrolled. If the window changes from one layout to the other, as when a tablet is turned, the missing line stays in sight. The page around the frame has no script, so it cannot do the same for somebody who reads below the record.

The file button and everything below the header belong to the frame of section 8, which is as high as the window. The links Install and Source belong to the page around it, and lie over the header of the frame.

Below the frame, in ordinary page flow: Install. What it can and cannot do. Your file stays with you. How it works. Source.

The key to the marks has a fourth row, in the colour of missing lines: `+ Missing before you came. one line`. It jumps to disc 001, which is missing after line 340, where few visitors would scroll.

## 4. What happens, step by step

### Arrival

- "This is one night in the record of a listening house. The mark beside each line is my prediction, made before you arrived."
- Key: full mark "I will write it back. N%". Half mark "I will know something is gone. N%". Empty mark "You will get away with it. N%".
- Panel: "Choose a line." Small: "Point at one to see what holds it. Click to remove it. Arrow keys and Enter work too."

### Pointing at a line

| Mark | The instrument says |
|---|---|
| Full | "Remove this and I will write it back, word for word." |
| Half | "Remove this and I will know what is gone, but not every word of it." |
| Empty | "Remove this and I will not know. Nothing else in the record tells me to expect it." |

Small, at most two reasons, taken from the engine: `For the same disc, "shelf: disc ... put back" comes last, after "plate: disc ... heard by ..., ... minutes". 49 of 50 times.` The plainest rules come first, and the same habit is told once. The counts are those of the file as it stands. If there are more: "And N more." Mark the lines those reasons rest on, and light this line's tick on the disc. A pointer that rests while rows move under it must not trigger this. Wherever a finger taps, on a phone or a wide screen, the first tap does this, and two buttons appear: **Remove it** and **Leave it**.

### Removing it

The row closes in 160 ms. Nothing happens for 350 ms. Then the missing line writes itself back in from the left over 450 ms, at its predicted place, scrolled into view.

- The row looks like this: `+  about 16:45  shelf: disc 214 put back          missing`. An unknown word is `?`.
- Place it at the usual distance from its steadiest neighbour, not at the far end of its range. The JSON has the lines on both sides, the earliest and the latest minute, and the place that is most `likely`. `web/about.mjs` chooses the minute, and then the place that agrees with it. The build insists that each single line that comes back stands where it stood, within a minute. Of a whole visit, only the two visitors around it are known. If two lines are missing side by side, they stand in the order in which they happened: a disc is not put back before it is heard. Spread lines that are missing from a clock or from running numbers evenly over the gap.
- A line that was due on a clock has an exact minute. Its row says `due 17:00` instead of `about`, and the small text "It was due at 17:00. Prediction kept."
- Written back: "You removed "shelf: disc 214 put back". I have written it back." Small: "I can place it between two lines, not to the minute. Prediction kept."
- Noticed: "Something is gone. I know what kind of line it was and where it stood." Small: "A question mark is a word I could not recover. Prediction kept."
- Lost: "It is gone, and I have nothing to say. I told you that you would get away with it." Small: "Prediction kept."
- Button: **Put everything back**. Small link, **How could you know?**: "I did not guess. I read the record once and marked what each line rests on." Small: "Then the marks were tested. Each of the 353 lines was really removed, one at a time, and the rest learned again from nothing. Every mark was right."

### One at a time

Choosing a second line puts the first one back, and the panel says so: "Remove another and this one goes back first."

Do not redraw the marks after a removal. In this record one removal changes 5.9% of the other marks on average, and up to 48 at once: a rule that has just lost a line has no room left to promise another. To a visitor that looks random. With 64 visitors the prototype measured 0.1%, so a longer night could allow several removals later.

### The whole visit

After the first removal, offer **Take out Quill's whole visit**.

- "Seven lines, and I have nothing to say. Everyone who could have contradicted you left with them." Small: "My marks are for one line at a time. I made no promise about a whole visit."
- Button: **Number the visits**. Each opening line gains `, visit 310`. The same visit is removed again, and one line appears: `door: opened by ? with key ?, visit 310`.
- "Someone came in between Imber and Tarn. I do not know who. I know they were numbered."
- Small: "One added number per visit. That is all it took." And: "Tried on 32 visits, one at a time: I noticed 0 without numbers and 31 with them."
- The numbered night is a second full record with its own marks, so its lines can be removed too. **Put everything back** keeps the numbers, and **Take the numbers away** returns to the first night.

This is the honest half of the page. It shows the tool's real limit and the cheapest repair. Always use a visit from the middle of the night: a number cannot show a loss at the end of a file.

### The line nobody removed

The untouched record already has one missing line: disc 001 was never put back. When it is chosen: "You did not remove this. It was missing before you came." Small: "I cannot tell a line taken out from a line never written."

- **Who is Corrow?** "The house was hers. She had me made, to write down everyone who came in. She did not ask to be left out."
- **What was on disc 001?** "I record that it was heard, for 11 minutes. I do not record what it says."
- **Where is it now?** "That is not in the file, and nothing in the file points to it."
- If the visitor has taken something out as well, **Put everything back** stays within reach.
- Then: "Now show me something of yours." with **Open your own file**.

### If something cannot start

The sample works without WebAssembly. Only opening your own file needs it: "This needs WebAssembly, which this browser has not started. The command-line tool does the same job." Then the install command. With scripts switched off, the record and its marks still show as plain text.

## 5. Your own file

**Open a log or CSV.** "Drop a file here, choose one, or paste text." "It stays in this tab. This page sends nothing, and your browser blocks every usual way to try. Disconnect first if you would rather check than trust." A file can be dropped anywhere on the frame, at any time.

The plan said "Your browser stops this page from sending anything". Session 8 found a way that no browser lets a page close, so the sentence was changed: section 8.

Here the missing lines come first and the audit second, because what is missing is the practical question. The words are in [`web/plain.js`](../web/plain.js).

| State | Text |
|---|---|
| Reading | "Reading 18,204 lines." and how far it is |
| Missing lines found | Heading "7 lines look missing." Then "A report is a clue, not proof. Look around the place first: the line may be there in another form, or was never due." Each row: place, line, label, "Why". One row for each report, as on the screen of the command |
| Only unusual ones | "Nothing looks missing, but one thing is unusual." Then the same sentence about a clue |
| None found | "Nothing looks missing. That covers the 45% of lines I can defend. I cannot speak for the rest." |
| Audit | "If any one line were deleted: I would put it back. 34%. I would notice. 43%. I would never know. 23%", beside the three marks. Then the whole-group sentences from the command |
| Nothing learned | "I found no habit strong enough to use. I cannot defend any line of this file, so my silence means nothing here." |
| Under 50 lines | "This is short. Most habits need twenty examples or more." The results are shown anyway |
| CSV | "Read as CSV with 6 columns. The first row is a header." with **Read as plain lines instead** |
| Empty | "This file is empty." |
| Not text | "This does not look like text. Compressed files need unpacking first." |
| Too large | "This page stops at 50 MB. The command goes further." with the install command and `nor yourfile.log`. 50 MB are 50,000,000 bytes |
| Crashed | "The engine stopped. Your file is untouched and went nowhere. The command may manage it." |
| The same with more than 200,000 lines | "The engine stopped. So many lines may need more memory than a page can have. ..." |
| Unreadable, such as a folder | "Your browser could not read this." |

Buttons: **Copy the report** (the same text as the command, byte for byte), **Show the picture**, **Open another**, **Back to the sample**. Every line is audited, or nothing is shown: the engine has 4 GB at most, as every WebAssembly has. A log of 50 MB with 1.2 million lines takes 0.3 GB (`node web/speed.mjs`). If one ever needs more than there is, the page says so.

**Removing a line** works as in the sample, with plain wording. The mark is the promise of the real engine. Then the engine reads a copy without that line from nothing, and the page compares: it says that the mark was right, that it noticed more than it had promised, or that nor broke its word and should be reported. What counts as new is decided as the scoreboard does it: [scoreboard.md](scoreboard.md) section 2. In a CSV the whole row goes, also if it stands on several lines. The header stays.

**A long file.** With more than 2,000 rows, only the lines around each gap are drawn, and **Go to line** shows any others. The page says so. One line shows at most 2,000 characters and says how many more there are.

**Where a missing line is drawn.** After the line that the JSON calls `likely`. What belongs to no one place, such as a day that nobody has, stands in the list only. On the disc, what nor does not count is left out.

**There is no way to save or copy the edited file.** nor never helps a removal look natural.

**The picture to share.** 1200 by 630 pixels: the disc, the audit's three numbers, and `nor: grep for what isn't there`. No file name and no text from the file. Show it as an ordinary image, to be copied or saved with the browser's own menu.

## 6. How it looks

Quiet, like a printed instrument sheet. No parchment, runes, glow or gradients.

| Role | Light | Dark |
|---|---|---|
| Page | `#e6eaea` | `#101616` |
| Record sheet | `#f4f6f5` | `#172020` |
| Ink | `#17201f` | `#dfe6e3` |
| Quiet text | `#4f5c5a` | `#98a6a3` |
| Rules | `#c3cbc9` | `#33403e` |
| Missing line, text | `#0b4fa8` | `#9cc6ff` |
| Missing line, band | `#dbe6f6` | `#1a2c44` |

- **Colour means one thing:** this line is not in the file. Predictions are carried by three levels of fill, so they survive greyscale and colour blindness.
- Voice and headline: `"Iowan Old Style","Palatino Linotype",Palatino,"URW Palladio L",Georgia,serif`. Headline 27 to 40 px.
- Record and commands: `ui-monospace,"Cascadia Mono",Menlo,Consolas,"DejaVu Sans Mono",monospace`. 14 px, or 13 px on phones.
- Marks: an outlined box, 11 by 16 px. Filled, half filled from the bottom, or dotted and empty.
- Missing rows: `+` in the mark column, a dashed line above and below, and the word `missing`.
- **The disc:** one tick per line, clockwise from the top. Long for rebuilt, short for noticed, a dot for lost. Missing lines run inward in colour. Above 360 lines, one tick covers several and shows the weakest.
- The only motion is the row closing, the pause, and the line writing itself in. With reduced motion, show the final state at once.
- System fonts only: nothing to download, and no request to anyone.

## 7. Keyboard and screen readers

- The record is an ordered list and each row is a button. One tab stop; Up, Down, Home and End move.
- Enter or Delete removes. Z puts the last line back. G goes to the next missing line. Escape closes a panel.
- A row reads: "16:45, shelf: disc 214 put back. If removed: written back." A missing line reads: "Missing, about 16:45: shelf: disc 214 put back."
- What the panel says is announced politely, by a hidden status line, but not for mere pointing; the row already says it.
- After a removal, focus moves to the missing line, or to the next row if there is none. While the line writes itself in, no key scrolls or moves the focus. A key that is held down removes one line only.
- Never draw more than 2,000 rows. For larger files, show each missing line with five lines around it and a box to jump to a line.

## 8. Privacy, enforced by the browser

No code on the page sends anything. The browser must also stop it from trying, so that nobody has to take our word for it. That takes three locks:

1. **A policy** in the page:

   ```
   default-src 'none'; script-src 'sha256-...' 'wasm-unsafe-eval'; worker-src blob:;
   style-src 'sha256-...'; img-src data: blob:; connect-src 'none'; form-action 'none'; base-uri 'none'
   ```

2. **A frame** around everything that has a script: `<iframe sandbox="allow-scripts" srcdoc="...">`. It takes on the policy of the page around it. Give it a title for screen readers, and the full height of the window.
3. **No WebRTC.** The first thing that the script in the frame does: `delete window.RTCPeerConnection; delete window.webkitRTCPeerConnection;`

The policy alone is not enough. [`web/leak.mjs`](../web/leak.mjs) opens a log in the finished page and then tries ten ways to send a line of it to another computer, in Chromium, Firefox and WebKit. To show that each attempt works, it tries the same on copies with one lock open, and with all three open. This is what got out, and it was the same in Chromium 159, Firefox 155 and WebKit 26.6:

| Way out | All three locks | No policy | No frame | WebRTC kept | No lock |
|---|---|---|---|---|---|
| `fetch`, beacon, image, a worker's `fetch`, `location.href` | nothing | the line | nothing | nothing | the line |
| A form | nothing | nothing | nothing | nothing | the line |
| `top.location`, `window.open`, a link | nothing | nothing | the line | nothing | the line |
| WebRTC | nothing | nothing | nothing | the line | the line |

32 further ways are tried as well, from a font to a WebRTC connection borrowed from another frame. None gets out with all three locks, and 31 of them do with none.

**The gap that is left.** No lock known to us closes it. Measured in the full Chromium 159. In WebKit 26.6, `preconnect` and a link to a new tab also make a connection. In Firefox 155 none of this was seen, but there the hints did nothing without locks either.

| What a page does | What the other computer sees |
|---|---|
| Goes to another address: `location.href`, a link, a refresh, a nested frame, a download | A connection, before the policy refuses |
| `<link rel="preconnect">` | A connection, in an ordinary window |
| `<link rel="dns-prefetch">` | Nothing, but its name is looked up |
| `<link rel="prerender">` | A request with the whole address, so with a whole line of the file. In a private window as well |

The name of a computer is enough to carry a piece of a file. The small Chromium that tests start by themselves ignores the hints, which is why the planning session did not see this.

So the page does not promise what it cannot keep. Section 5 says "your browser blocks every usual way to try", the text below the record names the gap, and `web/leak.mjs` fails if those words disappear. What stands against it is that the page does none of this: the policy allows only the one script whose sum it knows, and `web/check.mjs` looks through that script for anything of the kind. Whoever wants more can disconnect first.

- The page is one HTML file, with the engine inside it, packed with LZMA and written as base64 text. It also works saved to disk and opened offline.
- **The page around the frame has no script.** It holds the plain record for browsers without scripts, and everything with a link in it: Install and Source. A link inside the frame does not open.
- The engine runs in a worker **created from a blob**. A worker loaded from an ordinary address ignored the policy in Chromium and could reach the network, so the promise would have been false while looking correct. If the blob worker fails, run on the main thread. Never fall back to a worker with an address.
- Copy text with `document.execCommand('copy')`. In the frame, `navigator.clipboard` was refused. Opening and dropping a file, and WebAssembly, work there. Do not add `allow-downloads`, `allow-popups` or `allow-same-origin` to the frame: each may open a way out again.
- File text enters the page only through `textContent`. Control and direction-changing characters show as visible codes. The engine writes them, as it does for the terminal.
- Nothing from a file goes into the address, local storage, the page title or a link. No analytics.

## 9. Done means

- An automated test removes every line of the sample once. Every outcome equals its mark.
- The untouched record has exactly one missing line, and it survives the removal of any other line.
- The missing line starts to appear within 700 ms of the click, deliberate pause included.
- The page at most 60 KB compressed without the engine, and the engine at most 200 KB compressed. 1 KB are 1,024 bytes.
- A visitor's 2,000-line file: missing lines within 1 second, full audit within 5.
- In Chromium, Firefox and WebKit, all ten ways out of section 8 fail, and each test of them can fail. If one browser cannot be locked, change the sentence in section 5 for it.
- Text contrast of at least 4.5 to 1 in both themes. No sideways scrolling at 390 px.
- Before launch, five people who have not heard of nor try it. At least four remove a line within 20 seconds and can say what the half-filled mark means.

## 10. After version 0.1

**The second copy.** Once `--like` exists, the page can offer **There is another copy of this night**. "It is in better handwriting." In that copy disc 001 has been put back. But one bell never strikes, and one caller leaves without arriving. "She corrected one line. Each correction needed another." The engine must really find these. Write the words after seeing what it finds.

**The duel.** The visitor tries to hide the secret by striking lines and changing words, without leaving a trace. It was tested and postponed: in all 48 levels a solver could prove, one of two memorised tricks reached the best possible score. That is one good realisation, not a game. Build it only if, on at least 60% of 200 generated levels, no plan that fits in one sentence reaches the best score, and at least 3 of 5 players ask for a fourth level. It must never accept a visitor's own file.

## 11. Left out

Sound, web fonts, a theme switch, accounts, saved history, analytics, links that carry a file, a spinning disc, more than one sample, and any export of an edited file.
