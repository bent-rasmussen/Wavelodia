# Rebuilt synths

A tracker song plays recordings. A sample that is played lower gets slower and duller, as a tape does, and every note is the same
recording again. No instrument is like that. With *Rebuilt synths* a synthesizer takes the place of the sample and plays each note for
its own pitch and strength. It changes the sound that the composer had, so it is off until you turn it on in the list of Enhancements
(`--rebuilt-synths` on the command line). Original and Clean never use it.

## How many sounds?

There is no list of synthesizers that a sound must be on. There are three ways:

| | How | Which sounds |
|---|---|---|
| **Additive synth** | Built from the sample's own overtones | Any with a clear tone. In a collection of 9769 songs those were 28 979 different sounds, in 8988 of the songs |
| **FM synth** | The settings of the instrument that was recorded were found | Two basses from the first sample disk of 1987: *DigDug* and *MonoBass*, said to be from a Yamaha DX27 and DX21 |
| **Analogue synth** | The two oscillators, their overtones and the chorus were measured | Three from the same disk: *Aligator*, *AnalogString* and *KorgString*, which came from a Korg Poly-800 |

The numbers are from one private collection, heard for at most 150 seconds a song. What they rest on is told in
[research-recreating-sounds.md](research-recreating-sounds.md#all-our-songs).

These stay samples: drums, noise, speech, sounds that slide in pitch, sounds of less than ten turns, and those of which more than 4 % is
something else than overtones.

## How a sound is taken apart

1. **The tone.** First the length of one turn is measured, to a small part of a point.
2. **The overtones.** Then the strength and the place in its turn of every overtone, twice for each turn of the tone, through a soft
   window two turns wide. This is Fourier analysis at exactly the frequencies of the tone. A plain FFT has a fixed raster that the
   overtones would fall between, and wavelets are not used.
3. **What is left,** such as breath and attack, is kept as it is.

## How a note is put together

- **Time** follows the pitch only a quarter of the way, where a sample goes all of it. If a drum was recorded along with the tone, the note
  keeps the time of the sample, so the drum comes when it should.
- **Colour:** low notes keep more of their bite, and strong ones are a little brighter than the others. Soft and high ones are as bright as the sample. Pitch and loudness stay as the composer
  wrote them.
- **The instrument, not the sample.** The sample tells how strong the overtones were, as far up as it goes. Above that, an old computer
  adds mirror images of the bass. Here the overtones go on instead, and fall as fast as they did below.
- **Two in a row** differ a little.
- **Long notes** go on where the sample would jump back to the beginning of its loop. A loop that changes a lot in loudness stays as it
  was, for that may be a rhythm.
- **The end:** without a loop a note dies away softly instead of stopping.

## Fuller synths

Many synths in tracker songs were sampled with one oscillator, and sound thin next to a real one that plays several at once. *Fuller
synths* is a switch of its own, off at first, and does nothing unless Rebuilt synths is on (`--fuller-synths` on the command line).

- **Four copies** of the same note, two on each side, up to 10 cents higher and lower. Each drifts slowly by itself. They come in just after the note has
  begun, so that its beginning stays sharp. The note itself stays in the middle and in tune.
- **More overtones.** A pure tone gets five soft ones, and others get their upper ones lifted by up to 5 dB, as when a filter opens a little.
- **As loud as before,** whatever is added.
- **Only thin sounds.** It listens to how the overtones swell and fade. If each does so at a pace of its own, there are several voices in
  the sample already, and the sound is left alone. So are drums, chords and the Poly-800, which has its own chorus.
- **A bass keeps its bottom.** Neither the copies nor the new overtones reach below about 200 Hz, and deep notes get less of all this.
- **Where the composer had two voices play the same,** the copies are softer.

## Separate voices

Many samples are of synths that play a note with two or more voices, slightly out of tune. In the sample they are mixed together,
nearly always in mono, and beat the same way at every note. *Separate voices* plays each of them by itself, spread between left and
right, as the synth did. It is a switch of its own, off at first, and does nothing unless Rebuilt synths is on (`--separate-voices` on the
command line).

- **How it finds them.** Two voices that are slightly out of tune beat, and their higher overtones beat faster than the lower ones. That
  tells that there are several, and how far apart they are.
- **Two or seven voices,** with the tone colour of the sample. No two notes begin alike.
- **What isn't a voice stays in the middle:** the beginning of the note, breath, hiss and the bottom of a bass.
- **Everything else is left alone:** synths with one voice, chords and drums. It misses about a third of the sounds that have several
  voices, and now and then it takes one voice for several.

## Sounds from a known synth

The two basses were found by trying the settings of a Yamaha until the calculated sound was the same as the recording, point by point. So
they have neither the noise of 8 bits nor its dull top. No recording comes with Wavelodia, only the numbers.

Three sounds came from a Korg Poly-800. That synth is built as its service manual shows it: each of two oscillators adds four square
waves an octave apart, all go through one filter with four poles, and a chorus with a slowly moving delay is added for the left output
and taken away for the right one. From the samples come only the settings: how loud and how open it was at three moments. With these the
synth is as strong as the recording within 1.3 to 2 dB on average, in ten bands and three parts of the sound. The recordings had one of
the two outputs and stopped at 4 kHz.

We tried more, and take a sound only when it is alike by 0.99 or more. 43 other sounds of that disk did not get there as FM or said too
little to tell. All attempts are in [research-recreating-sounds.md](research-recreating-sounds.md).

## What it cannot do

It does not know which instrument was recorded, only how the recording sounds. How it plays other pitches and strengths follows rules that
we chose, not measurements of instruments. Tell us if a song sounds worse with it. The numbers and tests are in [techniques.md](techniques.md).
