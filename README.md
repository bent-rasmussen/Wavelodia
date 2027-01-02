![Wavelodia, tracker music player. Retro music, reconstructed, remade, reimagined.](docs/logo.webp)

# Wavelodia

Wavelodia plays tracker music from the Amiga and the PC: MOD, XM, IT, S3M, AHX, TFMX and more. You can hear a song the
way it sounded back then, or without the limits of those old machines.

**[Download for Windows and Linux](../../releases/latest)** · [Try 1.0, also on macOS](../../releases) · [Manual](docs/manual.md) · [Supported formats](#supported-formats)

![The Wavelodia window while a song plays](docs/window.png)

## Three ways to hear a song

<img src="docs/enhanced.png" width="320" align="right" alt="Enhanced is chosen, and below it some of its enhancements with their switches">

Press 1, 2 or 3 while a song plays. All three are equally loud, so it is easy to hear what each of them does.

**Original** is the song as it was. It follows the old player tick by tick and imitates the hardware too, and for Amiga songs you can
choose between an A1200 and an A500. ([How close is it?](#how-accurate-is-original))

**Clean** is the same song without the limits of its time. The notes, the slides and the volumes stay as they were written,
but they are calculated finely, so the 8-bit steps, the aliasing and the rough mixing are gone. Nothing is added.

**Enhanced** goes on from there. It gives the instruments room and depth, and lets cut-off drums ring out. If you
like, it also deepens the bass and sends it all through tube or tape. The switches are yours; here are some of them.

<br clear="right">

## Features

### Watch every voice

<img src="docs/voices.png" width="820" alt="Twelve voices, each with its waveform and its level">

Each voice shows its waveform and its level while it plays. Press **S** to hear it alone or **M** to leave it out, for as many
voices as you like. That's how you find out who plays that bass line. If you export the song, the file has just the voices you hear.

### 19 enhancements, each with its own switch

Samples on the Amiga were short, 8-bit and often cut off to save memory. Enhanced works on that, one problem at a time.
A few examples:

- **Ringing drums** lets cymbals and drums ring out instead of being cut off by the next note.
- **Click-free loops** removes the clicks where samples loop, and **Flowing loops** stops short strings and choirs from stuttering.
- **Distant echoes** finds the echoes that composers wrote by hand, and moves them back in the room.
- **Fixed places** gives each instrument its own place, even when a drum and a melody share a voice.
- **Varied hits** makes repeated notes and drums differ a little, like when someone plays them.
- **True tuning** corrects the Amiga's notes, which are up to 6 cents off.

<img src="docs/enhancements.png" width="820" alt="The list of enhancements, with switches and what each one does in this song">

The list shows which ones make a difference in the song you're playing, and in how many of its samples. You can turn them on and off
while you listen. Nine of them, like Flowing loops and True tuning, are off until you do. [All 19 enhancements](docs/sound.md#the-enhancements)

### Synths instead of samples

<img src="docs/rebuilt.png" width="820" alt="The list of samples that a synthesizer plays, and what each became">

**Rebuilt synths** plays samples that have a clear tone on a synthesizer. Every note is made for its own pitch and volume, so low
notes keep their bite and long ones don't jump at the loop. It recognises a few sounds from Yamaha and Korg synths, and plays those
on a model of the real one. **Fuller synths** gives the thin ones several voices, slightly out of tune. **Stereo synths** is for
those that were sampled with several voices mixed to mono, and plays each voice by itself in stereo. All three are off until you turn them
on. [How it works](docs/rebuilt-synths.md)

### Compare by ear

<img src="docs/ab.png" width="820" alt="The display and the A and B buttons, with B chosen">

All three modes play at the same loudness, so you compare the sound and not the volume. With **A/B** you can compare any two
settings, down to a single knob, and switch between them without a break.

### Export files that say what they are

Save what you hear as FLAC or WAV, up to 24 bits and 96 kHz. The title and artist show up in other players. The file also says
which song it was made from, when, and with which mode, preset, knobs and enhancements.
[Everything a file tells](docs/sound.md#what-a-file-tells)

### See what's inside a song

<img src="docs/song-info.png" width="820" alt="The Song info window: each sample with its waveform, how fast it is played, and what Enhanced does to it">

The **Song info** window lists every sample with its waveform, shows what the enhancements do to each one, and lets you read the
message if the composer left one. It also measures Original, Clean and Enhanced, so you can compare their spectrum, loudness
and stereo width, and it shows the notes of four-channel MODs as the tracker did. [More about it](docs/manual.md#song-info)

### A small player

<img src="docs/small.png" width="380" alt="The small player: the display with a spectrum, the timeline, the play buttons, the volume and the three modes">

Press **M**, and Wavelodia shrinks to a small player that can stay in front of your other windows. Press it again to get the large
window back. [More about it](docs/manual.md#the-small-player)

### Themes

<img src="docs/theme-lamplight.webp" width="820" alt="The window in the Lamplight theme, dark and lit from the place in the song">

<img src="docs/theme-a500.webp" width="410" alt="The window in the A500 theme, in light plastic with dark glass"> <img src="docs/theme-glenz.webp" width="410" alt="The window in the Glenz theme, made of see-through triangles">

<img src="docs/theme-sand.webp" width="410" alt="The window in the Drifting sand theme, a desert at night"> <img src="docs/theme-sandstone.webp" width="410" alt="The window in the Sandstone theme, cut into light stone">

It starts in **Sandstone**, which is cut into one light stone. Five more are in the settings. In **Lamplight**, at the top, the place in the song
is the lamp, and the shadows of the knobs move with it. **A500** looks like the machine, and **Glenz** is made of see-through triangles, as in the
demos around 1991. In **Drifting sand** the sound is drawn in grains, and **Wavelodia** is the dark one in the other pictures here. [More about them](docs/manual.md#themes)

### Keep track of a big collection

<img src="docs/collection.png" width="290" align="right" alt="The song list with folders, stars and the filter">

Drop in whole folders and find songs by format, stars, what you've heard, or whether they use samples or synths. Sort
and group them the way you like, for example by artist. Wavelodia recognises a song by what's in the file, so its stars and
history follow it when you move or rename it. Playlists are ordinary M3U8 files. Right-click a song to queue it, play the list in
random order, or let songs fade into each other. [Your songs](docs/songs.md)

## Good to know

- Several of the effects in Enhanced are experimental and may sound different in later versions. You can turn each one
  down or off. Original and Clean don't use them.
- Everything happens on your own computer, and nothing about you or your music is sent anywhere. Once a day, Wavelodia asks GitHub
  whether there is a [newer version](docs/manual.md#new-versions). You can turn that off.
- Wavelodia is vibe-coded with [Claude](https://claude.com/claude-code): a human decides what it should be, and Claude writes the code.

<br clear="right">

## Download

Get the archive for your system from [Releases](../../releases) and unpack it.

- **Windows:** run `wavelodia-gui.exe`. It isn't signed, so Windows may ask if you trust it.
- **Linux:** run `./wavelodia-gui`, or `./install.sh` to add it to your applications. You need glibc 2.34 or newer, which
  means Debian 12, Ubuntu 22.04, Fedora 35 or later.
- **macOS:** open `Wavelodia.app`. So far it only comes with the release candidate for 1.0. It isn't signed, so the Mac refuses the first
  time. Then go to System Settings, *Privacy & Security*, and click *Open Anyway*. You need macOS 11 or later.

You can also [build it yourself](docs/building.md) in a few minutes.

## Getting started

Drop a song or a whole folder on the window, or press **Open**. Then press 1, 2 or 3 to switch between Original, Clean and
Enhanced. If you need some music, try [Modland](https://ftp.modland.com) or [The Mod Archive](https://modarchive.org).

The manual:

- [Playing music](docs/manual.md): modes, presets, knobs, comparing two sounds, exporting and keyboard shortcuts
- [Your songs](docs/songs.md): folders, playlists, filters, stars and history
- [Command line](docs/command-line.md)
- [The sound in detail](docs/sound.md): what every knob and enhancement does

## Supported formats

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

Wavelodia looks inside a file to see what it is, instead of trusting its name.

## How accurate is Original?

We compared it with the original Amiga players running in [UADE](https://zakalwe.fi/uade/), and with Olav Sørensen's ports
of the PC trackers.

| Format | Result |
|---|---|
| AHX, MusicLine, Future Composer | Every pitch and volume matches |
| TFMX for the Atari ST, StarTrekker with synthetic sounds | Every pitch and volume matches. We haven't checked the Atari's sound chip itself |
| TFMX, ProTracker | At least 99.5 % matches in every song we measured, and 100 % in most |
| Art of Noise | Every pitch matches, and 98 to 100 % of the volumes |
| Impulse Tracker, FastTracker 2 | Identical, sample for sample, in all the real songs we tried |
| Scream Tracker 3 | The same, after changing the port in [six places](docs/s3m-history.md) where we think the real tracker did something else |

UADE is an emulator. We haven't measured a real Amiga or a real sound card. You can find all the results, and what still
differs, in [docs/accuracy.md](docs/accuracy.md).

## Known limitations

- Many other Amiga formats don't work yet. [Some of them may come later](docs/formats.md).
- Stereo samples in Scream Tracker 3 songs play in mono.
- The settings for Clean and Enhanced are based on measurements.
- You can't drop files on the window on Linux with Wayland.
- The macOS version is tested automatically, but nobody has listened to it on a real Mac yet. [Tell us](../../issues) how it goes.

## Contributing

[CONTRIBUTING.md](CONTRIBUTING.md) explains how the code is laid out, how to test it, and why some libraries are kept at
older versions. [Building Wavelodia](docs/building.md) has the build instructions.

## Licence and thanks

Wavelodia is under the [MIT licence](LICENSE).

- The players for AHX, ProTracker, FastTracker 2, Impulse Tracker and Scream Tracker 3 are translated from the work of
  [Olav Sørensen](https://github.com/8bitbubsy) (BSD-3-Clause).
- The players for Art of Noise and MusicLine started from
  [NostalgicPlayer](https://github.com/neumatho/NostalgicPlayer) by Thomas Neumann and its C port by Peter Fors (MIT).
- [UADE](https://zakalwe.fi/uade/) made it possible to check them.
- [Symphonia](https://github.com/pdeljanov/Symphonia) reads the recordings (MPL-2.0).

Everyone else is listed in [licenses/](licenses/README.md).
