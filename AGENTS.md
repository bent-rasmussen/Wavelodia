# For agents, and others who begin afresh

Read this before you change anything. It holds what one trips over; how the code is laid out is in [CONTRIBUTING.md](CONTRIBUTING.md), and what has been tried, with numbers, in [docs/techniques.md](docs/techniques.md). When something here turns out to be wrong or missing, mend it in the same change.

## What must stay so

- **Original is the old player, exactly.** Improvements go into Clean and Enhanced. The tests hold a digest of what Original sends to the sound chip. If a digest changes and you did not mean it, the change is wrong, not the digest.
- **Clean and Enhanced follow what the composer meant.** What sounds odd may be in the song: read what the old player did before you mend anything.
- **Every improvement in Enhanced has a switch of its own**: in the list in `src/gui/better.rs`, on the command line in `src/main.rs`, in `Options`, in `SWITCHES` in the tests of `src/engine/mod.rs`, and in `work.rs`, which tells whether it finds anything to do. What takes something away, or is not proven, is off at first.
- **No enhancement may make what another one does worse,** and each of them has to know when a synthesizer plays instead of the sample. They are measured one at a time, two at a time and all at once.
- **Everything that a check shows is told** to whoever you work for, also what they have not heard themselves, what is small, what is not mended, and what may be a fault of the measure. Say which of these it is. Never pass over it because you were looking for something else.
- **No song stops the program**, however damaged. A new loader gets a test with thousands of damaged files, as the others have in their `fuzz.rs`.
- **Exported files have the best quality there is.** The simpler quality for a busy computer is for live playing alone, and the extreme one for files alone.
- **The program and its papers are in English,** and all words of the window are in `src/gui/text.rs`. They promise nothing that has not been shown. Write them as you would say it to a friend who knows trackers: short sentences, plain words, the usual technical terms, no aphorisms. The [README](README.md) stays short; the manual is in `docs/manual.md`, `docs/songs.md`, `docs/command-line.md` and `docs/sound.md`.
- **No music of others in the repository,** no recordings of synthesizers, and no code under the GPL.

## A change to the sound

All tests can pass while strings lose their treble. That happened: Rebuilt synths is off at first, and the tests had only what is on. So, each time:

1. **Measure before you change**, with the song where it was heard and the voice alone. `cargo test --release --lib what_each_switch_does -- --ignored --nocapture` with `SONGS` set to a file of paths tells what each switch does to five bands. `3,4|path` is for voices 3 and 4 alone. `ONLY="rebuilt synths,all"` asks those two only, for all of them take minutes for each song. `what_each_pair` does the same for two at a time.
   Then say in numbers what it has to be before it is mended: each band within so many dB, nothing new between the tones, the strokes as sharp as before.
2. **Mend the cause.** Turn off one thing at a time until the fault is gone. The first guess is often wrong, and there is often more than one cause.
3. **Measure it again, and at least twenty other songs** of several formats. A fix must make nothing else worse. A loss of more than about 1.5 dB in a band has to have a reason that can be told.
   **Always also compare the build before with the build after:** `python tools/compare/compare_builds.py OLD NEW SONGS`. Keep a copy of the program from before you begin. It looks for no fault in particular, but tells everything an ear would notice in any band at any moment: what came, what went, clicks, ticks, pitch, time, place. Original and Clean must be the same bit for bit if you did not mean to change them. Every finding in the rest needs a reason that can be told, or it is a fault, also when the fault you were after is gone. What it marks with `!!` nobody ever wants, whatever the change was for. `--against clean NEW SONGS` tells what Enhanced has and Clean has not, and `--alone` plays each voice by itself: what the others hide in this song is heard in the next. `--ways rebuilt-synths+steady-hiss` turns on those two: some faults come only when two are on.
   **And every voice by itself, as somebody hears it:** `python tools/compare/each_voice.py NEW SONGS` holds each voice in Enhanced, with every switch on and the knobs up, against Clean. `--against OLD` holds it against the build before, and `--why` turns off one thing at a time and tells what took it. It is done for the song where it was heard and for the same twenty others. No voice may come out with less than before, and one that has less than Clean needs a reason that can be told. A soft pad is where faults like to hide: no measure of a whole song sees it, for the drums get more treble at the same time.
   **Go through every column** before you say that it is mended, and not only the one with the fault you were after. What is left is told.
   **Then the gate, and nobody hears a build that has not passed it:** `python tools/compare/gate.py NEW --old OLD --music FOLDER` runs all of this on the
   same 21 songs in all formats, and looks at the first seconds by themselves. The faults that listeners found were not missed for want of a tool. The tool was there,
   and nobody had run it on such a song, or at its beginning, or with everything on. What it finds needs a line in `gate-reasons.tsv` that says why it is so and how much it may
   be. When a listener finds a fault, put the song into `gate-songs.tsv` and see that the gate finds it in the build that has it, before you mend it.
4. **Write a test that fails without the fix,** with a small sound or song of our own that has the same problem, and see it fail. Ask what kind of mistake it was, and let the test cover the kind: every switch alone, and all at once.
5. **Let somebody listen** where numbers cannot tell what is better, and always make the page for it with `tools/compare/listening_page.py`. It has a field for notes at each pair, and the notes are copied together with the verdicts: what somebody writes there tells more than better or worse. Before that, see for yourself that the new sound has nothing below the top of the old one that the old one lacks, such as a tone of its own at the beginning.
6. **Write it down:** a row in [docs/problem-songs.md](docs/problem-songs.md), what was tried and what it gave in `docs/techniques.md`, and a line under `## Next` in `CHANGELOG.md`.

### How measuring goes wrong

- **What the program itself decides by is a measure too.** Anything that asks "is this hiss?" or "has it one edge?" is tried in a small script first, on
  the sounds that it has to tell apart and on some whose answer is known. Write down the numbers of both kinds and how far they are apart, and only then
  put it into the program. For new overtones the answer is in the sample: foretell its highest octave from the one below it, and compare. One way to find the
  edge of a bass went in without that. It was worse than doing nothing, in all four sounds, and a minute with a script told it.
- **A measure made for one fault is blind to the next.** The clicks in "sonarbreaks" were mended, the measure for clicks said none, and every bass note began with a soft hiss that was not there before. A listener found it in a minute. That is why the comparison of two builds is not left out, however small the change. When a listener finds something that it did not tell, mend the comparison first, and put that kind of fault into its `--prove`.
- **A measure that has not been proven is worth nothing.** Before you believe a new one, let it look at sounds of which you know what is different, and at some that differ only in what does not matter: pitch by a few cents, strength as a whole, time. A measure of single tones once told that the treble was 10 dB too weak. True tuning had moved the tones out of the narrow window it looked through, and nothing was missing. So use the tools in `tools/compare` and mend them where they fall short, instead of writing a small one for the moment. For a voice at the place where somebody heard it that is `one_voice.py`; run its `--prove` after each change to it.
- **A fault in the sample itself is in Clean too,** and holding Enhanced against Clean tells nothing of it. Look at each sample by itself as well: whether its tops are cut off flat, at the highest point of the sample and not only at the top of the format, for many were made softer after they were recorded.
- **Too much is a fault as well as too little.** A sound like glass, with gaps between its overtones, had them filled, 18 dB too strong, and the measure only asked what was lost. It also left out bands that are empty in Clean, and there it was.
- **What lies on both sides is not always there in the middle.** In Impulse Tracker's surround one side is turned round. Anything that puts the two together
  gets silence, and so the bass of "DuClare Chateau" was gone in Enhanced from the day it was made. Each voice by itself against Clean tells it at once. Nobody had
  done that with such a song.
- **A limit in the program needs the numbers of both kinds.** Where something is dropped when it is above a limit, a small change elsewhere can push a good sound
  over it, and all of it is gone. So write beside the limit how far the good ones come and where the bad ones begin.
- **The same strength is not the same sound.** A bass that comes in strokes, once in each turn, turns soft and far away when its overtones no longer meet, and no band gets weaker by that.
- **The fault that you were after is gone, and the voice is still wrong.** It happened in "dazzling visions": the false treble was mended, and the same table said that a tone was 3 dB too weak. Nobody had read that far.
- **A sound that is measured dry, or a switch that is measured alone, is not what anybody listens to.** The pads of "contrast" had lost 3 to 7 dB of their treble in Enhanced. Each switch had been measured by itself, whole songs had been measured with all of them, and single voices had been measured without room and depth. Nobody had measured a single voice with everything on. A new switch is measured that way before it is shown to anybody.
- **Files that the program writes are made equally loud, as far as their peaks allow.** Two of them can differ by 3 dB in all bands though the sound does not. Compare in a test, as `each_switch` does, or take that gain out first.
- **Comparing "equally loud" hides what is lost everywhere.** Look at the plain strength too.
- **Overall loudness says nothing about treble.** Look at bands, at one voice alone, and at notes that are soft, high and low, not only the usual one.
- **Pitch and volume may match while the waveform does not.**
- **A measure that stops at the top of the sample sees nothing above it.** Notes played an octave or two down have that top in the middle of the treble.
- **What is wrong in time shows in no average.** Clicks, jumps at a loop and late drums need to be looked for by themselves. For a change to Rebuilt synths, `where_a_synthesizer_clicks` with `SONGS` set plays every sound in those songs higher, lower, softer and stronger, and tells where it leaps and the sample does not. With `FRESH` set as well it does so for those that get new hiss, with `TAILS=1` for those that get a tail, and with `TAILS=0` for the same ones without it.
- **Playing live fails when the computer is busy,** and tests run on a quiet one. After a change to `src/live.rs`, or to anything that takes longer, let several `a_song_goes_on_while_somebody_compares` run at once, with `SONG` set, and look for STUCK. `how_songs_turn_into_each_other` with `SONGS` set lets each song of a file come in over the one before it and marks with `!!` what went wrong. With `ALONE` set they play without that: some songs are too much for the computer by themselves.
- **A program from GitHub is built with another compiler,** and Clean and Enhanced differ from one built here in the last digits. To see that a change leaves other songs alone, build the version before it here as well and compare every bit. Each run needs files of its own: a run that was stopped may go on in the background.
- **Numbers for speed count only if nothing else was running.**
- **Say what a count rests on**: which songs, how many, and what was missing.

## Tests

- **Run the tests that the change calls for, and no others.** `python tools/what_to_test.py --github` tells how far a change reaches since the tests last passed, here or on GitHub, and which ones to run; `--run` runs them as well. Words call for none. The window calls for its own, and for a picture. A change to the sound calls for its own, those of the parts that use it and `exact.rs`, and for the comparisons above, which the tests do not replace.
- **GitHub runs all of them,** on Linux, Mac and Windows, at each push to `main`. Here that takes ten minutes or more, so do it only when the script asks for all tests. Look at the outcome on GitHub, and mend what failed: a push is no release.
- What has passed on the same code needs no second run. After a run of the whole suite by hand, `python tools/what_to_test.py --passed` remembers it.
- **After a change to a public function, `cargo check --workspace --all-targets`.** The measuring programs in `tools/` use them too, and the tests of the player alone do not build those.
- **See that tests ran.** Read the line with the count. A filter that fits no test passes too.
- Run no builds or measurements beside the whole suite. Some tests have time limits.
- `SECONDS` is a variable of bash itself: write `env SECONDS=20 cargo test ...`.

## The window

- **Never start `wavelodia-gui` without `--shot` for a test.** It opens a window in front of whoever sits there, also with `--help`, `--version` or an unknown option. `--shot FILE.ppm`, right after the song, makes it silent and unseen. `--click X,Y` and `--press KEY` do as a user would, in points and not pixels. `--wait` counts only together with those; without them the picture comes after nine seconds. `--inside` opens the window about the song: clicks, keys and `--size` after it are for that window, and `--measured` waits until it has measured all it shows. The comment at the arguments in `src/gui/main.rs` tells the rest.
- Without `--shot` it also writes to the settings of the player that is in use: last song, history and switches.
- **With `--shot` the windows are opened otherwise than for a user:** not active, and outside the screen. The window about the song was hidden again right after it came, and no picture told. What has to do with opening, showing and focus needs a real window: start the program on a desktop of its own (`CreateDesktop`, and its name in `STARTUPINFO`), with `--no-play` and `APPDATA` set to an empty folder, and ask Windows which windows are visible.
- **Look at the picture itself, enlarged.** Letters stand in the middle by what is seen of them (`widgets::level` for a line of words, `widgets::centred` for one letter), not by the box of the font. Numbers that count stand still (`widgets::count`). Things in one line share one number (`scope::head_line`), not one each.
- Where a thing does nothing, the window says why.
- **Words fit every theme.** A hint or a label names no colour and no glow, for what is orange in one theme is red in the next. Say what it means, or "highlighted" and
  "dimmed". Only what one theme alone has, such as the two lamps of A500, may be told as it looks there. `no_words_belong_to_one_theme` looks after it.
- **The window about the song must not ask for its own next picture.** Windows draws the one in front first, and the main window behind it stands still. The main window asks for both; see `SongWindow::show`.
- **In a pause the window is only drawn when something happens.** egui does it for the mouse and the keys, and a thread that has news calls `request_repaint`. Anything new that changes by itself, such as a message that goes away or a meter that falls, has to be told in `next_picture` in `src/gui/main.rs`, or nobody sees it until the mouse moves.
- An unseen window (`--shot`) gets about 20 pictures a second and one that is seen gets 60. What it costs the processor has to be counted for each picture.
- **To see it on a Mac without having one,** push to the branch `mac`. The workflow Mac packs the app, renders a song and takes pictures of the window, on an Apple and on an Intel processor; all of it lies with the run. It has no loudspeaker and nobody listens, so whether it sounds right live is not told.

## Building on Windows

- Without Visual Studio: `rustup override set stable-x86_64-pc-windows-gnu`. Use `--locked`, for some libraries are held back on purpose; see CONTRIBUTING.md.
- A program that runs cannot be built anew: "Permission denied" from the linker means that. Copy it elsewhere before you start it.
- After the folder was moved, `touch build.rs`.
- Two checkouts must not share a `target` folder: cargo may take what was built from the other. If they have to, `touch` all sources before each build.
- Files have LF or CRLF as they are. Keep that.
