# Changes

What GitHub shows for a release is the part below its number here. Keep each point on one line, for GitHub keeps the line breaks.

## Next

### The window

- **Sandstone is the theme it starts with.** If you have used 0.9.0 or 1.0.0-rc.1, yours stays as it is. All six are in the settings.
- **Wavelodia tells when a newer version is out.** Once a day it asks GitHub for the number of the newest release, also when it has been open for days. If that is newer than yours, a sign appears beside the version at the top of the window, and a click opens the page where you can read about it and download it. *About* tells whether you have the newest. Nothing is downloaded, and nothing about you or your music is sent; GitHub sees your IP address, as when you open a web page. You can turn it off in Settings. Trial versions such as 1.0.0-rc.1 are not told of.
- **Giza by day.** The theme has a light side too, with a blue sky and a sun. Choose *Dark*, *Light*, *System* or *Day/Night* in the settings. Day/Night follows the sun over the pyramids, also through the year. The moon now goes over the spectrum in an arc.
- **The settings are in groups,** and a bar beside them shows when there are more than fit.
- **Hints no longer name colours** that only one theme has.
- **Save is dimmed until you turn a knob.** Saving a preset you had not changed gave you the same one under another name.
- **Three themes have new names.** The one called Wavelodia is *Horizon*, Lamplight is *Nexus*, after the demo *Nexus 7* by Andromeda, and Drifting sand is *Giza*. They look as before, and if you had chosen one of them, you still have it.
- **Switches and knobs that do nothing for a song** fade into the ground in all themes. In Sandstone they turned white.
- **Six enhancements have new names** that tell more of what they do. Clean loops is *Click-free loops*, Fresh hiss is *Steady hiss*, Placed echoes is *Early reflections*, Written echoes is *Distant echoes*, Separate voices is *Stereo synths* and Both sides is *Stereo samples*. What you turned on or off stays so, and the command line takes the old names too.
- **Shift and a click on S** plays that voice alone and turns S off on the others, so that you can go from one voice to the next. Ctrl did that before and still does.
- **Your own presets can get another name.** Click the pencil beside one in the list of presets.

### The sound

More than 1,200 songs were held against the original players, and 251 that OpenMPT made to test players with. Nearly all were the
same. What was not:

- **Atari ST:** soft voices were 4 to 6 dB too loud. They are now as on a real one that somebody measured.
- **Impulse Tracker:** instruments with random panning stand where they did in Impulse Tracker, also in songs that send notes to a
  synthesizer outside. Samples with an odd kind of vibrato are no longer played without it.
- **Impulse Tracker, in Clean and Enhanced:** a song can go on at another place in a sample without a new note. That was not heard.
- **S3M, in Clean and Enhanced:** in songs for an Ultrasound with 24 or 32 voices, sounds without a loop were cut off after two
  thirds or half of them. `metroplex` by Necros is one.
- **S3M files from OpenMPT, in Clean and Enhanced:** some slides were missing.
- **MODs from a PC** begin again where the song says.

The numbers are in [accuracy.md](docs/accuracy.md).

Enhanced keeps more of the treble:

- **Rebuilt synths** lost treble in more than half of the sounds it plays, mostly above 5 kHz, and often 3 dB or more. They have as much as
  the samples now.
- **Depth** made all voices duller, those in front as well. Now the near ones are a little brighter than the middle and the far ones a
  little duller, and the whole song keeps its treble.
- **Tape, Triode and Push-pull** took 1 to 2 dB at the very top that has nothing to do with how they sound. That is mended.
- **Less hiss** took synths with many voices for hiss, and soft pads sounded as under a blanket. Now it only takes the hiss of the recording,
  and the tones get as much stronger as the hiss gets softer, so that nothing becomes duller.
- **Rebuilt synths** played pads that fade in as if somebody had hardly touched the key, and much too dark. Soft notes are as bright as the
  sample now.
- **Rebuilt synths** keeps the edge of a bass. Above the top of the sample its overtones did not meet where the others do, and that was
  closer to hiss than to a bass. What lies between the overtones is no longer filled in sounds like glass, which have only a few.
- **Steady hiss and Rebuilt synths** together no longer give a sound its treble twice.
- **The bass of a voice in surround** is there in Enhanced too. Impulse Tracker has surround, where one side is turned round, and
  Enhanced plays all bass from the middle, where the two sides were silence. That was heard in "DuClare Chateau" from Deus Ex, where
  the bass was 15 dB too weak. About 110 of 246 Impulse Tracker songs use surround somewhere.
- **Notes that slide up more than an octave** are as clean as the others, in Clean and Enhanced. What was too high to be heard came back as
  false tones in the treble. It is a short moment in most songs, and plainest in `globetrotter blues` by Radix.
- **Full peaks** is new. It rebuilds peaks that were cut off flat when a sample was recorded too loud, which crackles. Off at first.

On the command line, `wavelodia voices SONG` writes every voice of a song to a file of its own.

## 1.0.0-rc.1

The first release candidate for 1.0. It is the first version for macOS. Songs can wait in a queue, come in random order and fade into each other, and the five themes have more to look at. If it holds up, it becomes 1.0. Found something wrong? [Tell us](https://github.com/bent-rasmussen/Wavelodia/issues).

### Download

- **Windows:** take the `.zip` with `windows` in its name, unpack it and start `wavelodia-gui.exe`. The programs are not signed, so Windows may ask whether you trust them.
- **macOS:** take the `.zip` with `macos` in its name, unpack it and open `Wavelodia.app`. It is not signed either, so the Mac refuses the first time. Then go to System Settings, *Privacy & Security*, and click *Open Anyway*. It needs macOS 11 or later.
- **Linux:** take the `.tar.gz`, unpack it and start `./wavelodia-gui`, or run `./install.sh` to put it among your programs. It needs Debian 12, Ubuntu 22.04, Fedora 35 or later.

### macOS

- **Wavelodia for the Mac.** One app for both Apple and Intel processors. It is built and tested automatically, but nobody has listened to it on a real Mac yet, so tell us how it goes.

### Themes

- **More of the machine in the A500 theme.** Below the timeline are the slits of the case and its two lamps. POWER is bright while the treble filter of the Amiga is on and dimmer while it is off, as on the real one, and DISK is lit while a song is read and prepared. The keys below the list have softer corners, lines of copper run along the edges of the glass, and the spectrum has their colours.
- **Mountains in Glenz.** A ridge of triangles stands along the lower edge of the window, and the spectrum has fewer different colours beside each other.
- **A desert in Drifting sand.** Dunes lie along the lower edge with pyramids beside the buttons, and the wind blows sand over them, most of it when another song begins. Over the spectrum is a night with stars, where the moon goes from one side to the other while the song plays.
- **Raked sand in Sandstone.** Furrows as in a Japanese garden go around the buttons. When another song begins, the rake goes over the sand once.
- **Finer light in Lamplight.** What sounds in a voice lights the floor of its picture, the spectrum is mirrored a little below, and the list is brightest around the song that plays. The galaxy turns more slowly, and when another song begins, its heart lights up once.

### What plays next

- **A queue.** Right-click a song and choose *Play next* or *Add to queue*. The button to the far right of Play shows how many songs wait and opens the queue, where you can move them, take them out or play one at once. After that, the list goes on where it was.
- **Random order.** The button with the crossing arrows plays every song in the list once before any comes again, and the button for the song before goes back to what you heard. It is off until you turn it on.
- **Crossfade.** The end of a song fades into the beginning of the next, over 1 to 12 seconds. You choose how long in the settings. It is off until you turn it on.

### The window

- **The part with the buttons can be made higher.** Drag the short line above them. The height is kept, and a double click makes it low again.
- **The timeline begins where the panels above it do.** Where the song is now stands in the display only, and no longer beside the line as well.
- **The bar for what is ready has the colours of the theme.**
- **The version stands beside the name** at the top of the window, so that you need not open *About* to see it.
- **Words stand in the middle of their buttons in the A500 theme.** The chosen one of Original, Clean and Enhanced, the letters S and M and the arrows beside the presets were one or two points too low. In all themes, the arrows and the formats in the list of songs are now in the middle as well.

## 0.9.0

A new window shows the samples of a song, its notes and measurements of it. Two new switches give thin synths several voices, and spread those that were sampled in mono out in stereo. There is a small player, and there are five new themes. Songs begin sooner, and Enhanced takes half the work.

### Download

- **Windows:** take the `.zip`, unpack it and start `wavelodia-gui.exe`. The programs are not signed, so Windows may ask whether you trust them.
- **Linux:** take the `.tar.gz`, unpack it and start `./wavelodia-gui`, or run `./install.sh` to put it among your programs. It needs Debian 12, Ubuntu 22.04, Fedora 35 or later.

### Song info

- **A window about the song.** Click the i next to the title. *Overview* shows which enhancements change this song, and how Original and Enhanced differ from bass to treble.
- **Every sample in a song, in a list.** *Samples* shows its waveform, length, loop, how fast it's played, and what Enhanced fixes in it. If the composer left a message in the song, you can read it there.
- **Measurements of a whole song.** *Sound* compares spectrum, loudness, peaks and stereo width in Original, Clean and Enhanced. While a song is analyzed, dots dance to what is heard, and settle into the curve when it is done. The settings can turn that off. A song is only analyzed once: the program remembers it, also after it has been closed.
- **The notes, as the tracker showed them.** *Patterns* rolls along with the music. Point at a command, and it tells what it does. So far for MOD songs with four channels.

### The sound

- **Fuller synths,** a new enhancement for thin synths. With Rebuilt synths on, they get several voices, slightly out of tune, and a few more overtones. Pitch and loudness stay as they are. Drums and sounds that are full already are left alone. It is off at first.
- **Separate voices,** a new enhancement for synths that were sampled with several voices at once. With Rebuilt synths on, each voice is played by itself and spread between left and right, as on the synth, where the sample had them mixed to mono. The beginning of a note and the bottom of a bass stay in the middle. It is off at first.
- **Filters of ModPlug Tracker in Clean and Enhanced.** Songs from there can ask for filters that reach up to 10.7 kHz instead of 5.1, and that ring half as much. Six by Skaven do, `beyond the network` and `bookworm` among them. Filtered sounds in them rang too much, up to 1.8 dB in the middle of the range. Original still plays them as Impulse Tracker did.
- **Rebuilt synths no longer click at the beginning of some notes.** In `sonarbreaks` by Skope one could hear it. Notes that were played higher than usual leapt after their first turn, and deep basses ticked softly.
- **Rebuilt synths no longer ticks in some basses.** In `the dark half` by Mosez some turns of a note were much sharper than the others. And a drum stroke inside a sample, as in `west history` by Scorpik, is a clean stroke again and comes at the right time. It had become a short hiss, and came up to 33 ms too early.
- **Fresh hiss and Rebuilt synths work together.** With both on, a string or choir that got new hiss wasn't played by the synth, though the list said it was. Now the synth plays it, with the new hiss over its notes. `antimatter` by Basehead has two voices like that.
- **Full tails and Rebuilt synths work together.** With both on, a plucked or struck note that had been cut short wasn't played by the synth, though the list said it was. Now the synth plays it and lets it fade out. `the dark half` by Mosez has a bass like that.
- **Enhanced no longer clicks between the notes of some instruments.** One could hear it in the Moog of `first encounters` by Quazar and Phandral. Fast lines that leap and arpeggios on samples clicked most, in songs with many voices above all.
- **MOD songs from a PC play the right notes.** Some songs with four channels were made on a PC, with notes that ProTracker did not have. High ones came out as a deep rumble and low ones too high, in all modes. `spanish blues` by Josss and `sounds in one box` by Netpoet are two of 103 in a collection of 4,836 MODs.

### The window

- **The spectrogram, the spectrum and the stereo image can be shown and hidden one by one,** and the channels get the space. At first only the spectrum is there. Right-click a channel, or open the settings, to show the others. Point at one and click the cross to hide it.
- **The window needs less of the processor.** While music plays it takes about half as much as before, and next to nothing in a pause. It looks and moves as it did.
- **Original, Clean and Enhanced are easier to tell apart.** Each button has its own colour and the same wave: in steps, smooth, and in the colours of the logo.
- **A small player,** for when you do something else. Press M, or click the small window next to the gear. It has the display with a spectrum, the timeline, the transport, the volume and the three modes. The pin keeps it in front of other windows, and M brings the large window back.
- **Five themes, chosen in the settings.** *A500* looks like the machine: light plastic with keys and red lamps, and dark glass for the display and the waves. *Glenz* is made of see-through triangles, as in the demos around 1991. *Drifting sand* is a desert at night, with the sound drawn in grains. *Sandstone* is one stone in daylight, with everything cut into it. *Lamplight* is a dark room where the place in the song is the lamp. All windows change, the small player too.

### When the computer is busy

- **Songs begin sooner, and Enhanced takes half the work.** On a laptop with 4 cores a song you pick is ready in about 1.1 seconds, where it took 2.1, and with Rebuilt synths on in 1.6 instead of 3.3. While a song plays, the processor has about half as much to do as before, in every quality. The sound is the same to the last bit. Only with Rebuilt synths the very last digits of a file can differ, 132 dB below full scale.
- **The visuals pause before the sound drops out.** When the computer is so busy that the sound might fall behind, the bars fall, the waveforms lie down, and the window says why. They go on by themselves once there is time again. A switch in the settings turns this off.
- **The display tells when the sound drops out,** how often it did so in this song, why, and what helps. Point at the line to read it. It says nothing of the short wait after a jump or another song.
- **Lower the quality when the computer is busy** is a switch in the settings now. It is on, as it was. When you turn it off, the quality stays, and the sound may drop out.

### Exported files

- **A FLAC or WAV file tells what it is.** Title and artist show in other players. The file also says which song it comes from, how long that is, when it was made, and with which mode, preset, knobs and enhancements. [All that it tells](https://github.com/bent-rasmussen/Wavelodia/blob/main/docs/sound.md#what-a-file-tells). It has the name of the song's file, but never the folder.
- **Titles and artists of WAV files are shown.** Only those of FLAC, MP3 and OGG were.

### The song list

- **The list can be sorted and grouped.** The button with three lines beside the filter sorts it by name, by the age of the files, by format or by size, each both ways round. It groups the songs by folder as before, by artist, or not at all. The artist is taken from file names such as `Artist - Title`, and songs without one come last. The program remembers it.
- **Songs stand in the order that one reads.** The type of a file counted too, so `desert dream tune 4` came before `desert dream`, and `mod.zebra` stood under m. And 2 comes before 10 now.
- **Nothing pushes the songs down any more.** While folders were looked through a bar came above the list and went away again, also when a file changed there that was no music. Now the round arrow turns if you asked for it, and tells how far it is when you point at it. If no song changed, the list stays as it is.
- **Any folder can be left out of the list.** Point at it and click the cross at its right end. `1 left out` above the list then brings it back. Nothing on the disk is touched, and the program remembers it.
- **A double click plays a song, and one click selects it.** The settings can change that back, so that one click plays. Then a click on the song that plays leaves it alone, where it used to begin again.
- **The arrow keys, + and - follow what you see.** After a jump to the song that plays they went on from where they had been before, and a star could go to a song out of sight. Now + and - are for the song you selected, if you can see it, or else for the one that plays.
- **Folders can be folded up while a filter is on,** or while you search. They were always open then, and a click on them did nothing that one could see.

## 0.8.0

Rebuilt synths sound cleaner and about as bright as the song, and recognise three sounds of a Korg Poly-800. New switches let strings go on without a stutter, tune the Amiga, and make all songs equally loud. The first MODs of all are played, and the list shows what you have not heard yet.

### Download

- **Windows:** take the `.zip`, unpack it and start `wavelodia-gui.exe`. The programs are not signed, so Windows may ask whether you trust them.
- **Linux:** take the `.tar.gz`, unpack it and start `./wavelodia-gui`, or run `./install.sh` to put it among your programs. It needs Debian 12, Ubuntu 22.04, Fedora 35 or later.

### The sound

- **Rebuilt synths play the instrument, not the sample.** A sample on an old computer has mirror images of its bass where the treble should be. The synthesizer has overtones there instead, which fall as fast as they did below. That sounds cleaner, and it is about as bright as the song was.
- **Three sounds of a Korg Poly-800 are recognised by Rebuilt synths.** Aligator, AnalogString and KorgString from the first sample disk are played by a synthesizer built like that one: two oscillators, a filter, and a chorus with two outputs. So they are in stereo and have their own treble, which the disk had no room for.
- **Rebuilt synths go round without a jolt.** Few loops were cut after whole turns of the tone, so a long note jumped several times a second, and one heard that it was a sample. The synthesizer now just plays on through that place. Rhythms and strokes that come again in a loop stay as they were.
- **Rebuilt synths keep the treble of strings.** Soft and high notes had become much darker than in the song.
- **Rebuilt synths end without a click** where a sample was cut off in the middle of its sound.
- **Flowing loops, a new enhancement with its own switch.** Many strings and choirs are less than a second long and go round for as long as the note lasts. In some of them all tones jump where the loop begins again, which sounds like a stutter. Enhanced can now go on from one place in the loop to another that sounds alike, so that the join is never heard and nothing repeats in step. Rhythms, sounds that change on their way round and short waveforms are left alone. It is off until you turn it on.
- **Fresh hiss, a new enhancement with its own switch.** Hiss in the loop of a string or a choir stays as strong as it is, but does not come round again with the loop. It is off until you turn it on.
- **True tuning, a new enhancement with its own switch.** The notes of the Amiga are up to 6 cents too high or too low, because its sound chip knows only whole numbers. Enhanced can now play them as they were meant. It is off until you turn it on.
- **Samples in stereo are heard in stereo.** Some songs for Impulse Tracker and FastTracker 2 have them, `beyond the network` and `winterstar` among them. We played only the left side of the first, and the second in mono. Clean always has both sides now, and in Enhanced there is a switch, Both sides. Original still plays them as the old tracker did.
- **The first MODs are played.** Those of 1987 and 1988 have 15 samples, and the programs of that time did not mean the same by the same command. In 32 songs, pitch and volume of all voices are the same as with the players on the Amiga.
- **Clean loops finds more.** Loops that begin where the sample begins, and clicked each time round, are mended too. Loops that begin with the stroke of a drum stay as they are.
- **Strong bass keeps its strength in Enhanced.** Balance took up to 3 dB off the bass of songs that have more than usual. Now it only lifts bass that is weak, as it already did with the treble.
- **Punch adds no false tones.** With high tones the volume trembled a little, which gave false tones beside them, 55 to 79 dB below. They are now more than 100 dB below.
- **Songs that begin softly are no longer too loud.** How loud a song is, and what Balance does, was judged from its first 90 seconds. Now pieces from all of it are heard. In 25 songs the worst one was 5 dB off, and is now less than 1.
- **Peaks are measured where they are.** A stroke that jumps up from a low point has its highest place between two points, and it was not looked for there. So the loudest peaks could go a little over full scale.

### Listen and compare

- **All songs equally loud, if you want.** The switch Normalize beside the knobs, off at first, brings each song to -18 LUFS, measured from beginning to end as EBU R 128 says, and presses nothing together. A song is measured the first time it plays. Files are made equally loud too, in the window and with `--equal-loudness on`.
- **Fuller bass when the volume is low.** The ear hears less bass in quiet music. A switch beside the knobs, off at first, adds as much as is missing for the volume in the window. Saved files are not touched.
- **See which synths are rebuilt.** The small *i* at Rebuilt synths opens a list for the song that plays: the number and name of each sound, what synth it became ("Additive synth: like a sawtooth, 32 overtones, gets darker"), and which voices play it. While Rebuilt synths is on, voices with such sounds have a key with a small keyboard on it beside their name, which is lit while the synthesizer plays there. Press it to see the synths of that voice, with a picture of their overtones.
- **No more silence after A/B.** Whoever turned to the other sound before the song had begun, for example right after a jump, heard nothing until something else was chosen.

### Files

- **Export in 16 bits, and at 44.1 kHz.** Files of 16 bits are about half as large. A little hiss (dither), far too soft to be heard at usual loudness, keeps soft notes clean. 24 bits are still the first choice. The menu is easier to read. `--bits 16` does the same on the command line.

### The song list

- **What have I not heard yet?** A small dot in the list stands before each song that you have not heard, wherever the file lies. A song is heard after 30 seconds or a quarter of it, whichever comes first, and the settings let you choose. The history and the filter count in the same way.
- **Filter on voices.** The filter can show only songs with 1–4, 5–8, 9–16, 17–32 or more voices. Voices that never play anything are not counted.
- **Where is the song that plays?** A sign above the list, a ring with a dot in it, goes there and opens its folder. If the filter leaves the song out, it is shown all the same, with a dashed line around it.
- **One folder up.** Click the arrow beside the name of the folder, or press Alt and the up arrow. The folder you came from is open in the new list, and the music plays on.
- **See that folders are being read.** With many songs that takes a while when the program starts, and there was nothing to see. The list is there at once now, and tells how far it is and how many songs were found.
- **Back goes to the beginning of the song first,** as in other players. In the first three seconds it goes to the song before.
- **The scroll bar lies on the folders that stay at the top of the list.** They hid its upper part, and a little of the names below showed between them.
- **The filters are still there the next time** you start the program. The text in the search is not. While a filter is on, *Filter* and the number of songs are lit.
- **Only songs with stars, or only new ones, with one click.** The star beside *Filter* shows the first; hold it to choose how many stars. The dot beside it shows the songs that you have not heard yet. Another click shows all songs again.
- **Copy what the program knows about a song.** Click a song in the list or the display with the right button: file, folder, title, artist, format, length and size are copied as text.

### The window

- **Voices are never too small to see.** Each has at least the size that shows its name, its waveform and its level, and if there is no room for all of them, they roll. A song can have 64.
- **More room for the song list.** The logo and the name of the folder above it take less room, and the list begins where the pictures beside it do. What was played is beside the settings now, behind the clock.
- **Signs can be felt.** Those above the list and the small buttons of the filter go down when you press them, as the other buttons do.
- **Knobs keep their distance.** If the window is too narrow for all of them, Stage goes behind a button beside *Enhancements*.
- **Long names are not cut through.** A long title is written a little smaller, and ends in three dots only if that is not enough. Point at it to read all of it. The same goes for the song list and the history.

## 0.7.0

The window has a new look, with solo, mute and A/B. New enhancements can play samples on a synthesizer, and take the hiss out of strings. The song list has filters, stars, playlists and several folders.

### Download

- **Windows:** take the `.zip`, unpack it and start `wavelodia-gui.exe`. The programs are not signed, so Windows may ask whether you trust them.
- **Linux:** take the `.tar.gz`, unpack it and start `./wavelodia-gui`, or run `./install.sh` to put it among your programs. It needs Debian 12, Ubuntu 22.04, Fedora 35 or later.

### The sound

- **Rebuilt synths, a new enhancement with its own switch.** Every sample with a clear tone can be played by a synthesizer instead: basses, leads, bells, strings and more. It is taken apart into its overtones, and each note is put together anew. A low note is no longer slow and dull, a soft one is darker than a strong one, no two in a row are quite the same, and those without a loop die away instead of stopping. Drums, noise and speech stay samples. Two FM basses from the first sample disk, *DigDug* and *MonoBass*, are made from the numbers of a synthesizer and have no noise at all. It changes many songs clearly, so it is off until you turn it on.
- **Less hiss, a new enhancement with its own switch.** Many strings and choirs were sampled with hiss in them, and a loop repeats it for as long as the note lasts. Enhanced can now turn down the hiss between the tones. It is off until you turn it on. Drums, cymbals and wind are left alone, and so is treble that is mostly hiss.
- **Full tails, a new enhancement with its own switch.** Many drums were cut off to save memory. Enhanced can let them go on dying away. The difference is small in most songs, and it is off until you turn it on.
- **The synthesizer formats have their treble back.** In AHX, Art of Noise, MusicLine and Future Composer, soft waveforms had 10-20 dB less above 8 kHz in Clean and Enhanced than in Original. What the Amiga added there is overtones of the note itself, so it is back, and in tune.
- **Every voice was held against the old player once more,** and what was off is mended, in Clean and Enhanced: samples in MODs and TFMX have 3-5 dB more between about 8 and 14 kHz, where too little was given back, short synthesizer waves have their full top, and MusicLine's filters sound as strong as they did.
- **Voices that play the same note no longer weaken each other** in Enhanced. The bass could lose up to 5 dB when several voices of a synthesizer song played together.
- **Hits are cleaner in the new treble of samples,** in Clean and Enhanced. Its hits were a little smeared in time, mostly in drum loops and long recordings. They now come and go as they did in the old players. A small change that most songs hardly show.
- **TFMX songs with seven voices are in time.** Four of the voices came 32-53 ms too early in Clean and Enhanced, and short drums were cut off.
- **Three TFMX songs have what was missing:** tracks that were silent in *Software Manager* (title 2) and *BiFi Adventure 2*, and the vibrato in the loader of *X-Out*.
- **MODs from TakeTracker, Octalyser and Digital Tracker** can be played.

### Hear and compare

- **A/B: compare two sounds without a break.** Press A/B, change what you like, and go back and forth between A and B, with the mouse or with the B key. Each side has its own mode, preset, knobs and enhancements. Both are calculated at the same time, so the song goes on without a wait. It takes about twice the computing power, and only while it is on.
- **Solo and mute.** S and M beside the name of each voice let you hear it alone, or leave it out. Several can be chosen, and with Ctrl it is only that one. A file you export has just what you hear, and says so in its name. On the command line it is `--voices 1,3`.
- **Keep playing while the sound changes,** a new setting. When you turn a knob or a switch, the old sound plays on until enough of the new one is ready. Without it, there can be a second or two of silence when a change takes much to calculate. The change is heard a little later, so it is off until you turn it on.
- **The enhancements say whether they do something in this song.** The list tells for each one that it works here, in how many of the samples, or that it has nothing to do, and the button counts them: "8 on, 7 at work". A song without long notes has nothing for Movement, for instance.
- **The list of enhancements has two columns,** and three small steps beside each name tell how much it usually changes the sound. A switch at the top turns all of them off or on, which makes it easy to hear one alone. While a recording plays, it says why most of them can not be turned on.

### The window

- **A new look.** Each picture and each voice has a frame of its own, and all knobs lie on one panel. Space, Tone, Stage and Enhancements can each be switched off and on, and the knobs stay where they were. The dot beside a knob shows where the preset has it.
- **The pictures tell more.** The frequencies stand beside the spectrogram, M, S, L and R at the stereo image, and a soft line over the spectrum shows what was just heard. A meter beside *Export* shows how loud the sound is left and right.
- **Where the parts of a song begin.** Small marks under the time line show where other instruments come in or go out. Click close to one to start there. A recording has none.
- **Where you go back to.** Under the time line a faint glow shows the parts of a song that you jump to or hear again. Hearing a song from the beginning leaves none.
- **Only voices that play something are shown.** Many songs have more voices than they use. The others keep their numbers.
- **The display tells what a song is made of,** on a line of its own: "samples · treble to 11 kHz", "synths at 48 kHz", or "synths + samples · treble to 8 kHz". That is how high the samples themselves sound, as they are played in this song. Point at it to read how fast they are read and what becomes of them. For a recording it is the rate of the file.
- **Repeat stands beside the play buttons,** and the play button has a ring that shines while there is music.
- **Settings,** behind the wheel beside the logo. The first one is *Resume playing on start:* the program then goes on with the song where you left it. It is off until you turn it on.
- **The knobs stay as you left them.** The program remembers the mode, the preset and the knobs, the volume, Best live, Repeat, the quality of files and the width of the song list, as it already did with the enhancements.
- **The dialog about the program links to its page on GitHub.** `--help` opens it.

### The song list

- **A panel for filters.** Filter opens it above the song list: songs with stars, formats, how large the files are, songs with only synths, only samples or both, how much of a chiptune they are, songs where Rebuilt synths has much to do, and songs whose treble ends between two heights. Of a song with several tunes it looks at each one, and shows and plays only those that fit. When it is closed, only the filters that are on are shown, and a click takes one off again. They stay when you open another folder. The first time you ask what songs are made of, it goes through them in the background, and after that it remembers.
- **Several folders at once.** A folder that you drop on the window now lies beside those that are open, instead of taking their place, and you can drop several at once. The cross beside a folder takes it off the list. Its files are not touched.
- **Playlists.** The arrow above the list saves just the songs that are shown, for instance those a filter lets through. It is an M3U8 file that most other players can read, and Wavelodia opens theirs. One can also lie in the list beside folders.
- **One to five stars.** The keys + and - give a song more or fewer, and the filter panel shows only songs with so many or more. What was a favourite has one star. An older version of the program keeps the stars it does not know, but does not show songs with two or more as favourites.
- **A single tune can have stars.** Click the star beside a tune of a song that has several, and the song begins with that one from then on. The star of the song itself still stands for all of it.
- **Back to the song you heard before.** The small arrow left of the play buttons, or Backspace, goes back song by song through what you really heard, also in other folders and from days before. Hold it or right-click for a list of the last ones.
- **What was played, and when.** The clock above the list shows the songs you heard, day by day, and the filter finds those from today, the last week or month, or those you never played. A song counts when half of it was heard, or four minutes, also if you jump about in it. Point at a song to see how often. It is all in a file on your computer, and can be turned off in the settings.
- **Easier to read, and wider:** an edge at the song that plays, lighter folders, and formats as small badges.
- **Arrow keys in the song list.** Up and down move a frame from line to line, and Enter plays the song or opens the folder. Page Up, Page Down, Home and End work too.
- **Start with what you want.** `wavelodia-gui` takes folders, playlists and songs, and `--song`, `--tune`, `--no-play` and `--play`.

## 0.6.0

Clean and Enhanced are closer to the balance of the old players, and several causes of clicks are gone. The song list has folders and favourites.

### Download

- **Windows:** take the `.zip`, unpack it and start `wavelodia-gui.exe`. The programs are not signed, so Windows may ask whether you trust them.
- **Linux:** take the `.tar.gz`, unpack it and start `./wavelodia-gui`, or run `./install.sh` to put it among your programs. It needs Debian 12, Ubuntu 22.04, Fedora 35 or later.

### The sound

- **Clean sounds as open as Original.** It lost nearly everything above the top of the samples, which in most MODs is all treble above 4-8 kHz. Each sample now gets a top that is as strong as what the old player put there, but in tune.
- **Enhanced keeps the treble too.** Balance no longer takes any away, which it did in every other song, and hi-hats and other hissing sounds in Amiga songs are no longer thinner than in Original.
- **Enhanced no longer makes hits sharp** in FastTracker 2, Impulse Tracker and Scream Tracker songs. How strong the new treble of a sample should be was a guess, and often far too much. Now it is as strong as these trackers had it, as it already was in Amiga songs. Some songs also become a little louder.
- **Written echoes, a new enhancement with its own switch.** Composers often wrote echoes as softer notes a few rows later. Enhanced now finds them and places them further back in the room, as real echoes are.
- **Ringing drums, a new enhancement with its own switch.** A drum or a cymbal dies away by itself when another sound takes its voice, and is no longer cut off. Only in songs with up to 8 voices.
- **Varied hits no longer makes clicks noisy.** Short, bright sounds stay as short and bright as they are, and drums with a single tone no longer get louder.
- **Soft beginnings as the trackers had them.** FastTracker 2, Impulse Tracker and the Ultrasound turn a new sound up over a few milliseconds. Clean and Enhanced began at once, which gave clear clicks in songs whose samples do not begin in silence.
- **Deep chip sounds no longer click** in FastTracker 2, Impulse Tracker and Ultrasound songs. Clean and Enhanced drew their edges sharper than these trackers did. They now have the same softness, still without false tones.
- **Filters in Impulse Tracker songs no longer click** in Clean and Enhanced. Their ringing was heard twice at the beginning of every tick.
- **Going to Original and back keeps the place** in Scream Tracker songs for the Sound Blaster. They are 1.2 % slower in Original, so it jumped by up to a few seconds.

### The window

- **The song list shows folders as a tree,** is wider, and keeps the folder you are in at the top while you scroll. Buttons show only some formats.
- **Favourites.** Mark a song with the star or the key F. The program knows it by what is in the file, whatever it is called and wherever it lies.
- **The song list follows the folder.** Files that come or go while the program is open come and go in the list. F5 looks again at once.
- **The artist stands beside the title** when the file, its name or the names of its samples tell who it was.
- **Headphones turns itself on** when the sound comes out of headphones, by cable or Bluetooth, and off again when it does not. Your own choice is kept for each. On Windows only, for now.
- **A bar in the display shows when the sound is being made ready,** and how far it is. If the computer cannot keep up, there is one pause instead of many short ones.
- **The program begins with the preset Neutral** and no longer with Standard, in the window and on the command line. Standard is the next one in the list.

## 0.5.0

The first version of Wavelodia, a player for Amiga and PC tracker music. It plays a song as it was, clean, or taken further.

### Download

- **Windows:** take the `.zip`, unpack it and start `wavelodia-gui.exe`. The programs are not signed, so Windows may ask whether you trust them.
- **Linux:** take the `.tar.gz`, unpack it and start `./wavelodia-gui`, or run `./install.sh` to put it among your programs. It needs Debian 12, Ubuntu 22.04, Fedora 35 or later.

### What is in it

- **Songs:** AHX, Art of Noise, MusicLine, Future Composer, TFMX (Amiga and Atari ST), ProTracker, StarTrekker, FastTracker 2, Impulse Tracker and Scream Tracker 3 with samples and AdLib.
- **Recordings:** WAV, FLAC, MP3 and OGG Vorbis.
- **Three modes**, switched in the middle of a song. *Original* is what the old player and its hardware did. *Clean* is the same notes without 8-bit steps, aliasing and coarse mixing. *Enhanced* adds room, depth, deeper bass and tube or tape stages.
- **Enhancements, each with a switch:** repeated notes that differ a little, a place in the room for each instrument with its own echoes, long notes that move, loops without clicks, and bass and treble that suit the song.
- **A window** with knobs, nine presets and your own, a spectrogram, and a waveform for each voice. It plays a folder with everything below it, and opens where you left it.
- **Export** to FLAC and WAV with 24 bits at 48 or 96 kHz, in three qualities, for speakers or for headphones.
- **A command line program** that plays, exports and compares.
- Nothing is sent anywhere.

### Good to know

- Original has been compared with the Amiga players running in the emulator UADE and with ports of the PC trackers, not with a real Amiga or sound card. `docs/accuracy.md` has all the figures.
- Several of the effects in Enhanced are experimental, and may sound different in later versions. They have been measured a great deal, but there has been no blind test. Turn off what you do not care for.
- If a song sounds wrong, open an issue with the song, or where to find it.
- Vibe-coded with Claude: a human decides what it should be, and Claude writes the code.
