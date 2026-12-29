# Rebuilt synths

A tracker song plays recordings. A sample that is played lower gets slower and duller, as a tape does, and every note is the same
recording again. No instrument is like that. With *Rebuilt synths* a synthesizer takes the place of the sample and plays each note for
its own pitch and strength. It changes the sound that the composer had, so it is off until you turn it on in the list of Enhancements
(`--rebuilt-synths` on the command line). Original and Clean never use it.

## How many sounds?

There is no list of synthesizers that a sound must be on. There are two ways:

| | How | Which sounds |
|---|---|---|
| **Additive synth** | Built from the sample's own overtones | Any with a clear tone. In a collection of 1754 songs those were 6962 different sounds, in 1560 of the songs |
| **FM synth** | The settings of the instrument that was recorded were found | Two basses from the first sample disk of 1987: *DigDug* and *MonoBass*, said to be from a Yamaha DX27 and DX21 |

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

- **Time** follows the pitch only a quarter of the way, where a sample goes all of it.
- **Colour:** low notes keep more of their bite, and soft ones are a little darker than strong ones. Pitch and loudness stay as the composer
  wrote them.
- **The usual note is the sample.** At the pitch and strength that an instrument has most often in the song the note sounds as its sample
  does, and the others go from there.
- **Two in a row** differ a little.
- **Long notes** go on where the sample would jump back to the beginning of its loop. A loop that changes a lot in loudness stays as it
  was, for that may be a rhythm.
- **The end:** without a loop a note dies away softly instead of stopping.

## Sounds from a known synth

The two basses were found by trying the settings of a Yamaha until the calculated sound was the same as the recording, point by point. So
they have neither the noise of 8 bits nor its dull top. No recording comes with Wavelodia, only the numbers.

We tried more, and take a sound only when it is alike by 0.99 or more. 43 other sounds of that disk did not get there as FM or said too
little to tell. Three from a Korg Poly-800 did, but hardly any song that Wavelodia opens has them, so they are not built in. All attempts
are in [research-recreating-sounds.md](research-recreating-sounds.md).

## What it cannot do

It does not know which instrument was recorded, only how the recording sounds. How it plays other pitches and strengths follows rules that
we chose, not measurements of instruments. Tell us if a song sounds worse with it. The numbers and tests are in [techniques.md](techniques.md).
