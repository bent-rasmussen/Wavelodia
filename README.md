![Wavelodia, tracker music player](docs/logo.png)

# Wavelodia

A player for Amiga and PC tracker music. It plays a song as the original program did, or draws its sounds again
without the limits of the machine, or takes them further.

![The window of Wavelodia](docs/window.png)

- **Original:** what the old player and its hardware did, [compared](#how-exact-is-original) with the Amiga players in an
  emulator and with ports of the PC trackers.
- **Clean:** the same notes, without 8-bit steps, aliasing and coarse mixing.
- **Enhanced:** Clean, with room, depth, deeper bass, tube or tape stages, and drums that are not the same every time. All of
  it can be adjusted or turned off while you listen.

> [!NOTE]
> Several of the effects in Enhanced are experimental. They are tuned by measurement, and they may sound different
> in later versions. You can turn them down or off one by one, and Original and Clean leave them all out.

Runs on Windows and Linux. Everything is calculated on your own machine; nothing is sent anywhere.

*This program was vibe-coded with [Claude](https://claude.com/claude-code): a human decides what it should be,
and Claude writes the code.*

## Get it

Take the archive for your system from [Releases](../../releases) and unpack it. You can also
[build it yourself](#build-it) in a few minutes.

- **Windows:** start `wavelodia-gui.exe`. The programs are not signed, so Windows may ask whether you trust them.
- **Linux:** start `./wavelodia-gui`, or run `./install.sh` to put it among your programs. It needs glibc 2.34 or newer:
  Debian 12, Ubuntu 22.04, Fedora 35 and later.

## What it plays

| Format | Files |
|---|---|
| AHX | `.ahx` `.thx` |
| Art of Noise, 4 and 8 voices | `.aon` |
| MusicLine, 4 and 8 voices | `.ml` |
| Future Composer 1.3 and 1.4 | `.fc` `.smod` |
| TFMX, TFMX Pro and 7 voices | `mdat.*` with `smpl.*`, `.mdat` with `.smpl`, `.tfx` with `.sam` |
| TFMX for the Atari ST | `mdat.*`, some with `smpl.*` |
| ProTracker and the trackers before it, 4 voices, 15 or 31 samples | `.mod` |
| StarTrekker with synthetic sounds | `.mod` with `.mod.nt` or `.mod.as` beside it |
| FastTracker 2, and MODs with up to 32 voices | `.xm` `.mod` |
| Impulse Tracker | `.it` |
| Scream Tracker 3, with samples and AdLib | `.s3m` |
| Recordings | `.wav` `.flac` `.mp3` `.ogg` |

It looks inside the files and does not rely on their names. Songs are best found at [Modland](https://ftp.modland.com) and
[The Mod Archive](https://modarchive.org).

## A short manual

**Open something.** Start `wavelodia-gui` and drop a song or a whole folder on the window, or press **Open**. A folder is played
with everything below it, and the list shows its folders as a tree. The folder you are in stays at the top while you scroll.

**Several folders.** Drop one more, or several at once, and they lie beside each other in the list. The plus sign above the list does
the same. Point at a folder and click the cross beside it to take it off the list. That works for the folders below it too, and
`1 left out` above the list brings them back. Its files stay where they are, and a song that plays goes on to
its end. **Open** and *A folder* put a new one in the place of all that is open.

**Playlists.** The arrow above the list saves the songs that are shown there, and only those, as a playlist: choose what you want
with the filter or with **Find**, and save it. Drop a playlist on the window or press **Open** to play it, also beside folders. It is an ordinary M3U8 file,
so most other players can read it, and Wavelodia reads theirs. Which folders the songs come from and which tune of a song is meant is
written in lines that other players pass over. Songs below the folder of the playlist are found again when you move all of it.

**Find** above a long list searches it, and the star shows only those you have given stars (hold it to choose how many), the
dot only those you have not heard, and **Filter** opens a panel to choose more closely: by stars, formats, or what they are
made of. Closed, it shows only the filters that are on; click one to take it off. Of a song with several tunes each is looked
at by itself, and only those that fit are shown below it and played. The button with three lines sorts the list by name, age,
format or size, and groups it by folder, by artist or not at all. The list's right edge can be dragged. Files that come or go
while the program is open come and go in the list too; F5 or the round arrow looks again at once. The arrow beside the name
of the folder, or Alt and the up arrow, goes one folder up. The ring with a dot in it goes to the song that plays; if the
filter leaves that one out, it is shown with a dashed line around it. Next time the program opens the same folders and song
again, with the same filters, and waits until you press Play. In the settings, behind the wheel beside the logo, you can let
it go on by itself from where you left it.

**Who made it** stands beside the title when it can be found: in the file itself, in a file name such as `Artist - Title`, or where
the composer wrote "composed by" among the names of the samples. If it is not clear, nothing is shown.

**What it is made of** stands in the last line of the display: samples and how high their treble goes, synths, or both. Point at it
to read how fast the samples are read and what becomes of them. The filter panel finds songs by the same: by synths and samples,
and by where the treble ends. *Chip* tells chiptunes from the rest by how they sound, whether they are made of synths or of the
shortest samples; if you want them gone, choose *none*. *Size* finds the very small and the very large files, and *For Rebuilt synths*
the songs where a synthesizer can play at least half of what you hear. The first time it has to go through the songs, which it does in the background, and then it remembers them.

**Copy details.** Click a song in the list, or the display, with the right button, and what the program knows about it is copied as text:
file, folder, title, artist, format, length and size.

**Stars.** Click the star beside a song, or press F, and it is a favourite. The keys + and - give it more stars or fewer, up to
five; with none left it is a favourite no longer. They are for the song that you have gone to with the arrow keys, or else for the
one that plays. The filter panel can show only songs with so many stars or more. The program knows a song by what is in the file,
so it keeps its stars when you move it, rename it or find it in another folder. They are kept in `favourites.txt`, beside your
presets. A song with several tunes shows them below it while it plays. Each can have stars of its own, and the song then begins
with the one that has the most.

**Back to what you heard before.** The small arrow left of the play buttons goes back to the last song you listened to, wherever it is,
and from there to the one before it. The button beside it goes to the beginning of the song, and in the first three seconds to the song above in the list. Hold the small arrow or right-click it
to choose among the last ones.

**What was played** is behind the clock beside the logo: which songs you heard, day by day, and a click plays one again. A song counts
after 30 seconds or a quarter of it, whichever comes first, and you can choose other numbers in the settings. A small dot in the list stands
before each song that you have not heard yet. Point at a song in the list to read how often you have
played it, and use the filter to find those you played today, lately or never. Under the time line a faint glow shows the parts you
go back to. It is all in `history.txt`, beside your presets, and stays on your computer. You can turn it off in the settings.

**Buffering.** If the computer needs time to get the sound ready, a bar in the display shows how far it is: amber is
ready, violet is still to come.

**Look.** At the top is the spectrogram, with treble above and bass below, then the spectrum of this moment and the stereo image.
The dot under that one is to the right when left and right agree, and turns red when they work against each other. Below, each
voice has its waveform and its level; voices that a song never uses are left out. The marks under the time line show where other instruments
come in or go out, and a click close to one starts there. The meter at the end of that line is for the whole sound, left and right.

**Choose a mode**, in the middle of the song if you like. All three are equally loud, so it is easy to compare them.

| | |
|---|---|
| Original | As it was then. Most knobs are dimmed; for Amiga songs you choose between an A1200 and an A500 |
| Clean | The same notes in full quality, and nothing added |
| Enhanced | All the knobs, and the enhancements below |

<img src="docs/original.png" width="800" alt="Original: the hard stereo and the steps of the Amiga, and most knobs dimmed">

**Pick a preset, and turn the knobs.** Drag a knob up or down, or use the wheel. **Save** keeps them as they are under a name of your own.

<img src="docs/presets.png" width="400" alt="The nine presets">

| Knob | |
|---|---|
| Width, Depth, Room | How wide, how near and far, and how much reverb |
| Bass, Body | Deeper bass, and the resonance of an instrument's body |
| Strings | Strings that nobody plays, tuned to the song, ring along |
| Punch | Sharper beginnings of notes |
| Tape and Warmth | What the sound passes through: tape, tubes, a transformer or nothing, and how hard it is driven |

**Enhancements** opens a list of what Enhanced does besides the knobs. Turn off what you do not care for: *Fixed places*, for one,
moves the instruments a little from where the composer had them.

The small steps beside each name tell how much it usually changes the sound, as measured in 41 songs. To the right stands whether it has
anything to do in the song that plays, and in how many of its samples. The button counts them.

<img src="docs/enhancements.png" width="820" alt="The list of enhancements, each with a switch and with steps for how much it changes">

**Rebuilt synths** is one of them, and off until you turn it on. A synthesizer then plays the samples that have a clear tone, each
note for its own pitch and strength, instead of the same recording faster or slower. In our own collection nine songs of ten have such
samples. How it works, and what it cannot do, is in [docs/rebuilt-synths.md](docs/rebuilt-synths.md).

**A/B**, beside the modes, compares two sounds. Press it, and what you hear now is A. What you change from then on is B, whether that is a knob, an
enhancement, the preset or the mode. Then go back and forth with the two buttons or the B key. Both sounds are made at the same
time, so there is no break between them. The cross ends it, and the sound you hear stays.

**S and M** beside the name of a voice let you hear it alone, or leave it out. Choose as many as you like; with Ctrl it is only that
one. A file you export has just the voices you hear.

**The other switches.** *Headphones* places the voices around your head. On Windows it turns itself on when the sound comes out of
headphones, and off again when it does not; if you choose otherwise, your choice is kept for each of the two. *Best live* calculates
more finely while you listen, and asks more of the computer. *Normalize* brings all songs to the same loudness, measured from beginning to
end as EBU R 128 says, and presses nothing together. *Fuller bass* adds the bass that the ear misses when the volume in the window is low.
Both are off until you turn them on. The two arrows beside the play buttons repeat the song: one that goes
round then goes on for ever; otherwise it fades out.

**Enhanced asks more of the processor.** Original and Clean ask for very little. Enhanced takes several times as much, and more the
more voices a song has. *Best live* takes several times as much again; with many voices that can be more than one core of the processor.
*A/B* makes two sounds at once and takes about twice as much. *Rebuilt synths* works most before a song begins and right after a change,
so there can be a short wait. If the computer cannot keep up, the program goes over to a simpler quality by itself and says so in the
display. On a slow computer, leave *Best live* off, or listen in Clean. Export is not in a hurry, and always has the quality you chose.

**Export** saves what you hear as FLAC or WAV, for speakers or for headphones. *Best* is right for nearly everything. *Maximum* takes about
twice as long. 16 bits at 44.1 or 48 kHz are enough for listening. 24 bits and 96 kHz sound the same, and are meant for further work in a
studio. The file tells which song it is and how it was made; [what it says](docs/sound.md#what-a-file-tells) never has a folder in it.

<img src="docs/export.png" width="240" alt="The Export menu, with quality and kind of file">

| Key | |
|---|---|
| Space | Play or pause |
| Left, right | 5 seconds back or forward |
| Up, down, Page Up, Page Down, Home, End | Move in the song list. Down also leads there from the search |
| Enter | Play the song you moved to, or open and close the folder. Left and right do that too on a folder |
| Backspace | Back to the song you heard before |
| 1, 2, 3 | Original, Clean, Enhanced |
| B | Begin to compare two sounds, and then go from one to the other |
| F | Favourite, or no longer one |
| + and - | One star more or fewer for the song you selected in the list, or else for the one that plays |
| Click a song in the list | Select it |
| Double-click a song in the list | Play it, or go back to its beginning if it plays already. A setting lets one click do |
| Double-click a knob | Back to the value of the preset |
| Shift while turning | Finer steps |

Everything in detail, and what happens to recordings, is in [docs/sound.md](docs/sound.md).

### On the command line

```
wavelodia play    song.it
wavelodia play    song.ahx --preset warm-tape
wavelodia render  song.aon --out song.flac --rate 96000
wavelodia render  song.ml  --mode original --amiga a500 --out song.wav
wavelodia compare song.xm  --out folder        all three modes, equally loud
```

`wavelodia` alone lists every option.

The window can be told what to begin with too. Without a folder or a playlist it is the ones that were open last.

```
wavelodia-gui  D:\music  best.m3u8           both, side by side
wavelodia-gui  best.m3u8  --song 12          the twelfth in the list
wavelodia-gui  D:\music  --song "space deb"  by its name, or a part of it
wavelodia-gui  song.ahx  --tune 2            the second tune of a song
wavelodia-gui  best.m3u8  --no-play          opens it and waits
wavelodia-gui  --play                        goes on where it was left
```

## How exact is Original?

It is compared with the original Amiga players running in [UADE](https://zakalwe.fi/uade/), and with
Olav Sørensen's ports of the PC trackers.

- **AHX, MusicLine, Future Composer:** every pitch and volume is the same.
- **TFMX for the Atari ST, StarTrekker with synthetic sounds:** every pitch and volume. The Atari's sound chip itself is not checked.
- **TFMX and ProTracker:** at least 99.5 % in every song measured, 100 % in most.
- **Art of Noise:** every pitch, and 98 to 100 % of the volumes.
- **Impulse Tracker, FastTracker 2:** every sample of the sound is the same in all real songs tried.
- **Scream Tracker 3:** the same, once the port is changed in [six places](docs/s3m-history.md) where we think the real one
  did something else.

UADE is an emulator. Nothing has been measured on a real Amiga or a real sound card. All figures, how they were taken
and what is left are in [docs/accuracy.md](docs/accuracy.md).

## What it does not do yet

- The many other Amiga formats ([some that might come](docs/formats.md)).
- Samples in stereo in Scream Tracker 3 songs are heard in mono, with both sides at once.
- The settings for Clean and Enhanced are tuned by measurement.
- On Linux with Wayland, files cannot be dropped on the window. macOS has not been tried.

## Build it

You need [Rust](https://rustup.rs) 1.95 or newer. Both ways end with `wavelodia-gui` and `wavelodia` in `target/release`.

**Linux**

```
sudo apt install gcc pkg-config libasound2-dev      # Debian, Ubuntu
sh scripts/build.sh
```

The script names the packages for Fedora and Arch if something is missing. The window works on Wayland and X11; on X11 it needs
`libxkbcommon-x11`. Sound goes through ALSA, which PipeWire and PulseAudio take over with `pipewire-alsa` or
`libasound2-plugins`. **Open** and **Export** use the dialogs of the desktop, by xdg-desktop-portal or zenity.
`sh scripts/package.sh` makes the archive with an installer for your own user.

**Windows**

```
rustup toolchain install stable-x86_64-pc-windows-gnu --profile minimal
powershell -ExecutionPolicy Bypass -File scripts\build.ps1
```

That needs nothing but Rust. If you have Visual Studio's C++ build tools, plain `cargo build --release` should work as well.
If you do not, run `rustup override set stable-x86_64-pc-windows-gnu` once in this folder before you use `cargo` yourself.

**Without the window**, or without a sound card:

```
cargo build --release --no-default-features --features play
cargo build --release --no-default-features
```

How the code is laid out, how to test it, and why some libraries are held back is in [CONTRIBUTING.md](CONTRIBUTING.md).

## Licence and thanks

[MIT](LICENSE). The players for AHX, ProTracker, FastTracker 2, Impulse Tracker and Scream Tracker 3 are translated from the
work of [Olav Sørensen](https://github.com/8bitbubsy) (BSD-3-Clause), those for Art of Noise and MusicLine started from
[NostalgicPlayer](https://github.com/neumatho/NostalgicPlayer) by Thomas Neumann and its C port by Peter Fors (MIT), and
[UADE](https://zakalwe.fi/uade/) made it possible to check them. Recordings are read by
[Symphonia](https://github.com/pdeljanov/Symphonia) (MPL-2.0). Everybody else is named in [licenses/](licenses/README.md).
