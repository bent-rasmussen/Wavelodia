# Research: how sound is restored

What papers and commercial programs do to repair and improve sound, and what of it Wavelodia could use. One document for each technique. [What we have tried ourselves](techniques.md) is a document of its own; here are the ideas behind it, and those that have not been tried. Collected on 27 December 2026.

| Technique | What the literature says | What it could give Wavelodia | Suggested |
|---|---|---|---|
| [Noise](research-noise.md) | The classic methods are within 1-2 dB of each other; learned ones are far ahead on old records | A little more from samples: longer or several windows | Yes, small and cheap |
| [Clicks and gaps](research-clicks-and-gaps.md) | A method from 1986 is still best up to about 25 ms | Loops that click at the seam and cannot be mended today | Yes |
| [Clipping](research-clipping.md) | Methods that respect the clipped points do better than the one we tried | Loud recordings; perhaps samples | A trial, with a hard rule for when to give up |
| [Rounding to 8 bits](research-dequantization.md) | No method shown to beat ours at 8 bits | "The box": never worse, a little better | Yes, a few lines |
| [New treble](research-new-treble.md) | Copying is hard to beat by numbers, AI by ear | Holes in MP3 at low rates; a better way to measure | Yes, the holes |
| [Taking a mix apart](research-source-separation.md) | Good, and possible on an ordinary processor | Treat drums, bass and voice each in its own way | A trial outside the program |
| [Generative restoration](research-generative.md) | Impressive, but it makes things up | One principle: what is added stays a layer of its own | Not now |
| [Making sounds again](research-recreating-sounds.md) | Works when the kind of synth is known | Samples from the old disks in full quality | A trial with drums and FM sounds |
| [Which synths the musicians used](synths-of-musicians.md) | A register, not a method | Tells what is worth making again, and which songs have a known answer | Begun |

## What I would do, in order

*Later the same day these were weighed against the songs we have, and the order became another one: see [part 9 of techniques.md](techniques.md#in-which-order). The first point below gave under 0.1 dB in the middle one of 226 real tracker samples.*

1. **The box and a longer window** for 8-bit samples. Measured here on 37 sounds: 0.3 dB in the middle one, 0.15 dB lost in the worst. See [noise](research-noise.md#measured-here) and [rounding](research-dequantization.md#the-box).
2. **Loop seams with Janssen's method**, where `mend` gives up because the loop starts at the beginning of the sample.
3. **Holes in MP3 at low rates**, filled before the treble is copied upwards.
4. **A trial of making sounds again**: ten drums by their modes, and ten sounds of FM type by searching the parameters of a synth with four operators.
5. **Clipping once more**, on recordings, with a method that keeps to what the clipping tells.

Nothing here has been built. The numbers are from the papers unless it says "measured here" or "we". The two small measurements are in `tools/research/`: `rounding_box.mjs` and `seam_janssen.mjs`.

## How far to trust it

Each document says at its sources how much of them was read: **read**, **in part**, or **abstract** (only the abstract, or what a search showed of it). Much of the reading was done by AI, partly through summaries of web pages, so look a number up before anything important rests on it. Three things to keep in mind:

- Numbers from different papers can hardly ever be compared. The test sounds, the damage and the measures differ.
- Almost nobody tests what Wavelodia plays: 8-bit samples of 8-16 kHz, a second long or less.
- Signal-to-noise and what people hear often disagree, most of all when something is made up.

## Where it is published

| Where | What |
|---|---|
| **AES** (Audio Engineering Society) | Conventions, a journal and small conferences. Closest to the makers of audio programs; iZotope publishes here |
| **DAFx** (Digital Audio Effects) | Yearly, free papers. The nearest to what Wavelodia does. [DAFx26](https://dafx26.mit.edu/keynotes/) had a keynote by Alexey Lukin of iZotope |
| **ICASSP** (IEEE) | Yearly and very large. Most new networks are shown here first |
| **WASPAA** (IEEE) | Every other year, small, only audio |
| **ISMIR** | Yearly, music and computers, free papers. Separation, synths, finding samples |
| **SIGGRAPH** (ACM) | Yearly, computer graphics, with a line of work on sound from simulated objects; see [making sounds again](research-recreating-sounds.md) |

iZotope tells a good deal itself: [Lukin and Todd's papers](https://www.graphicon.ru/oldgr/en/publications/text/LukinTodd.pdf) describe adaptive windows for noise removal, and their [blog about the keynote](https://www.izotope.com/community/blog/dafx26-keynote) names networks behind RX.

## Left out on purpose

- **Wow and flutter** (uneven speed of tapes and records). The sources are Howarth and Wolfe, AES 117 (2004), paper 6213, and Czyzewski and others, *DSP Techniques for Determining "Wow" Distortion*, JAES 55(4), 2007. Trackers have none, and few recordings that people play today do.
- **Removing reverb.** Nakatani and others, 2010 (weighted prediction error). Made for speech; in music the reverb is meant to be there.
- **Speech.** Many of the newest papers at ICASSP and WASPAA are about telephone calls. They are mentioned only where the method carries over.
