# Techniques we have tried

Begun on 23 December 2026. This says what has been tried, what was measured, and whether it was kept.

**How to read the numbers:** an error in dB is the distance from the right answer, so smaller is better. For errors below the tone (−45 dB, −79 dB), a lower number is better. Everything has been measured, but no human has listened through it yet. Where it says "needs listening", measurements cannot settle it.

## In short

| Technique | Result | Status |
|---|---|---|
| Waveforms without aliasing | −89 to −111 dB, against −11 to −27 dB in a simple player | Kept |
| The likeliest curve behind 8-bit waveforms | 6 dB closer to the right answer, 25 dB less false treble | Kept |
| The treble that held points gave a waveform | From 10-20 dB too little above 8 kHz to within about 3 dB of Original, and in tune | Kept |
| Voices that play the same begin in step | +5.4 dB when a second one joins in, against anything from −17 to +5 by chance | Kept |
| Samples with a clear tone played by a synthesizer | At the usual pitch the sample itself, to −110 dB or better; elsewhere freer | Kept as a switch, off, needs listening |
| Several voices for thin synths, out of tune by up to 10 cents | Liked best by a listener in all six comparisons, from three songs | Kept as a switch, off |
| Removing noise from samples | 1.5 dB better signal-to-noise on average | Kept |
| New treble for samples | Error of 6-7 dB from moment to moment, against 12-28 dB without | Kept |
| The same strength for the new treble in Enhanced, in place of a guess | Sharp bursts that Original does not have from 36 to 6 in five PC songs | Kept |
| A top for samples in Clean, as strong as the old players' false tones | From up to 60 dB less treble than Original to 5 dB less at most, in ten songs | Kept |
| Tone and hiss apart in that treble | Pitch and noise 0.5-1.5 dB closer to real sounds, level about 1 dB closer in three of four bands | Kept, needs listening |
| Strings tuned to the song that ring along | 1-3 % of their sound rubs against the song in most, against 2-8 % with strings for all twelve notes | Kept, off in every preset but one, needs listening |
| Movement in long notes | Harmonics wander by 1.5 dB, loudness by 0.2 dB at most, pitch not at all | Kept as a switch, on, needs listening |
| Repeated notes that differ a little | Exact repetitions from 41-96 % of the notes to 9-37 % in six songs, loudness within 0.1 dB | Kept as a switch, on, needs listening |
| Clicks that stay clicks when they vary | The tail after a click from 11.5 dB more to 0.0, treble in 25 songs within 0.3 dB | Kept |
| Drums that die away when their voice is taken | At both places in `enlighten vector` where a listener missed it, loudness within 0.1 dB | Kept as a switch, on, needs listening |
| First echoes for the place of each voice | Two places have 12 % of their echoes in common, against all of them before | Kept as a switch, on, needs listening |
| A fixed place for each instrument | An instrument that takes over a voice has a place of its own in 70-99 % of the cases, against none before, loudness within 0.5 dB | Kept as a switch, on, needs a blind test |
| Echoes that the composer wrote stand further back | 7-38 % of the notes in seven songs, none in six others, loudness within 0.04 dB | Kept as a switch, on, needs listening |
| Hiss that goes round in loops, turned down | 2-4 dB less between the tones, and the sound stays as bright | Kept as a switch, off |
| Clicks out of loops | The sharpest bend at a bad seam from 1.66 to 0.03 | Kept as a switch, on |
| Notes that ring on where the Amiga had no voice left | The best rule is right in 73-81 % of the cuts it chooses, but that is 4 notes in a minute | Built for drums alone |
| Guessing the tops of clipped samples | 1.4-3.7 dB closer in the middle sample, up to 20 dB further off in the worst 5 % | Not built |
| The same, where each sample has to prove it on its own tops first | 5-11 dB closer, and worse in 1 of about 1000 tops | Kept as a switch, off, needs listening |
| Voices that make room for each other | 0.3-0.8 % more is heard, on paper | Dropped |
| The Atari ST's sound chip | Every pitch and volume as the original player in 13 songs | Kept |
| AudioSR (AI) | Error of 11-13 dB, against our 6-7 dB | Dropped |
| UniverSR (AI, 2025) | Error of 20 dB on five sounds, against our 9 dB, and 35 s for each second of sound | Tried a little, for another time |
| Noise removal from the research (L1) | 35 dB, against our 38 dB | Dropped |
| Wavelets, also in the same model as the FFT | Worse than the FFT with jumps and corners | Dropped |
| Tape, valves and transformer | Overtones as expected, aliasing 18-27 dB lower | Kept, needs listening |
| Reverb with 16 delays | Almost as even as ideal noise | Kept |
| Denser first echoes | Density after 25 ms from 0.01 to 0.77 | Kept |
| Width, depth and headphones | Bass in the middle, at most 2.6 dB lost in mono | Kept, needs listening |
| Sharper drum hits in the spreader | 0.2-0.4 dB sharper, but narrower treble | Dropped |
| The AdLib card's synthesizer without steps and aliasing | False tones at −92 dB, against −61 to 0 dB on the chip | Kept |
| The Amiga's chip, filters and mixers imitated exactly | Typically −56 to −60 dB from the original players | Kept, in Original |
| WAV, FLAC, MP3 and OGG unchanged in Original | The same as libsndfile, exact seeking | Kept |
| New treble for MP3 and other recordings that are cut off | Error typically 4-14 dB, against 35-45 dB without | Kept, needs listening |
| 96 kHz out | The same sound in the audible range | Optional |
| Our own FLAC encoder | 71 % of the WAV in 24 files, against 96 % and at worst 152 % before | Kept |
| Less work for the same sound | Songs are ready in 55 % of the time, Enhanced takes half the work, and all is the same to the last bit but Rebuilt synths | Kept |

## 1. Short waveforms

**Band-limited tables.** Each waveform is made into tables that hold only the overtones there is room for at the note being played. That removes the grating, false ring of high notes. *Kept.*

**AHX drawn from the formula.** The sawtooth, triangle and square of AHX are known exactly, so they are drawn without 8-bit steps. *Kept.*

**The curve behind the 8-bit numbers** (`src/engine/curve.rs`). Art of Noise stores only short rows of 8-bit numbers. We know how far rounding can have moved each point. The program assumes that the curve is a sum of overtones that fall off evenly, plus any jumps and corners. The points themselves decide how fast the overtones fall, and where there are jumps.

Measured on 10 known shapes with 32, 64 and 128 points:

| Method | Error in the overtones the points can hold | False treble above them |
|---|---|---|
| The old one: a smooth curve through the points | −43 dB | −54 dB |
| New model | −49 dB | −79 dB |

In another test with 9 of the shapes (without the narrow pulse):

| Method | Error | False treble |
|---|---|---|
| The old one | −45 dB | −57 dB |
| Smoothest curve within the rounding | −48 dB | −72 dB |
| Wavelets, Haar | −45 dB | −57 dB |
| Wavelets, Daubechies 8 | −48 dB | −67 dB |

**A fair test of wavelets.** They were also tried as building blocks in exactly the same probability model as the FFT, both alone and on top of the FFT. 10 shapes, error and false treble:

| Building blocks | 32 points | 64 points |
|---|---|---|
| FFT with jumps and corners (chosen) | −49 / −72 dB | −51 / −81 dB |
| FFT alone | −41 / −56 dB | −43 / −64 dB |
| Haar wavelets alone | −40 / −26 dB | −41 / −31 dB |
| Daubechies 8 alone | −30 / −31 dB | −35 / −40 dB |
| FFT with Haar | −45 / −62 dB | −46 / −68 dB |
| FFT with Haar and Daubechies 8 | −42 / −61 dB | −44 / −68 dB |

Haar is good at pure squares, but makes stairs of everything smooth. A jump or a corner is one building block in our model, while wavelets need many small ones to draw the same thing.

What we learned:

- The smoothest curve is excellent for a sawtooth (−79 dB), but makes rich sounds worse, because it smooths real overtones away.
- The model had to be made sceptical of corners. Otherwise it found corners that were not there.
- Narrow pulses do not get better. The exact place of the edge between two points is lost.
- One shape, a sawtooth through a resonant filter with 64 points, became slightly worse: −36 against −38 dB.
- The calculation takes about 4 ms per waveform.

**As soft as the tracker's lines.** A waveform of 42 points played at 40 Hz has only 1,660 points per second. FastTracker 2, Impulse Tracker and the Ultrasound draw lines between them, so the edge of a square takes 0.6 ms. Ours were as sharp as they could be, and clicked at every turn. Each overtone now gets the strength that lines would leave of it: sin(x)/x up to three quarters of the points' own rate, and the middle of what follows above it. It is within 1.5 dB of real lines in every band, but without their false tones. Where the old player holds each point until the next, as the Amiga does, a sharp edge is right and stays. In `a tribute to kootie` the bursts above 5 kHz that Original does not have went from 32 to 2 in 30 s, in `inspiration` from more than 60 to 2, and 8-16 kHz came 1-2 dB closer to Original. *Kept.*

**The treble that held points gave.** (`build` in `src/engine/cycle.rs`). *Heard by a listener* in MusicLine's `beat it up!`: much treble was gone after leaving Original. The Amiga holds each point of a waveform until the next, and that puts a mirror image of the waveform above its top. For a waveform of 32 points those images are overtones number 31, 33, 63, 65 and so on, so they are in tune with the note, whatever it is. A soft waveform has hardly any other treble. Ours were drawn as smooth curves and lacked it: 10-20 dB between 8 and 20 kHz. Now each overtone above the points' own top gets the image where that is stronger than what the curve has itself. After that the song is within about 3 dB of Original in every band up to 20 kHz. *Kept, in Clean and Enhanced, for AHX, Art of Noise, MusicLine, Future Composer and TFMX.* Trackers for the PC draw lines between the points and are left as they are.

**Smooth changes.** When a waveform changes in the middle of a note, the old one glides into the new one. *Kept.*

## 2. Samples

**Sinc interpolation.** Samples are read along the smooth curve through the points. Measured as in Secret Rabbit Code (libsamplerate):

| | Signal-to-noise | Bandwidth |
|---|---|---|
| Live | 91 dB | 91 % |
| Best | 111 dB | 98 % |
| Maximum, for files only | 135 dB | 99 % |
| libsamplerate's best, according to their page | 145 dB | 96 % |

An 8-bit sample itself has a signal-to-noise of about 50 dB, so the difference between these cannot be expected to be heard. *Kept.*

**Maximum** (`Care` in `src/engine/dsp.rs`). A third quality for files, for those who want as little as possible left of the errors. False tones below 20 kHz, the worst of six test tones:

| | Live | Best | Maximum |
|---|---|---|---|
| Original | −100 dB | −118 dB | −148 dB |
| Clean | −119 dB | −118 dB | −146 dB |
| Enhanced | −63 dB | −103 dB | −115 dB |

- **What it takes.** A window that stops 140 dB instead of 90, filters kept for four times as many places, 512 points instead of 128, 16 times the rate inside instead of 8, and waveforms read through six points instead of four. The last one matters most for deep notes: a sawtooth at 41 Hz has almost 500 overtones, and the highest get only 16 points for each turn.
- **The bass was the bottleneck in Enhanced,** not the sinc. Its measure of loudness has corners, and their overtones folded back. Now it looks 8 times per frame and gives the mean.
- **Samples in two steps.** First four points for each one, with the long filter, once per point. Then only 16 points for each place between them. The old way weighed all 128 for every inner sample. It gives the same sound (−127 dB from before) and takes a fifth off the time for Best. Maximum takes about twice as long as Best.
- **Longer is not better for ever.** Before a sharp beginning in a sample of 8 kHz, a filter of 512 points rings at −55 dB 10 ms ahead, and one of 256 at −77 dB. That is still below the hiss of 8 bits, but it is why there is no longer one.
- **All three ring before a stroke, the longer ones sooner.** Noise that begins at once in a sample of 8,287 Hz, against the stroke itself:

  | Before the stroke | Live, 32 points | Best, 128 | Maximum, 512 |
  |---|---|---|---|
  | 1-2 ms | −49 dB | −28 dB | −24 dB |
  | 2-5 ms | none | −39 dB | −30 dB |
  | 5-10 ms | none | −68 dB | −39 dB |

  In music it does not seem to matter: `checknobankh`, `raunio`, `sonarbreaks` and `enlighten vector` in Clean, 14 seconds of each, had nothing that `compare_builds.py` thinks an ear would notice, between any two of the three. That is a measurement and four songs, and nobody has listened for it. If drums in a file are ever softer than while listening, look here first: a shorter filter could be chosen beforehand for samples that begin sharply.
- **Splines and Hermite curves** through four points were not built. They are for saving time, and leave more of the mirror images of the bass, which nearly every old sample has below 48 kHz.
- **A shorter sinc saves next to nothing while playing.** Measured on 1 January 2027, when a choice of interpolation in the settings was considered. In percent of one core at 3 GHz, by the processor's own count, 1.5 seconds of each song, the least of three:

  | 18 songs, mean | Original | Clean | Enhanced | Enhanced, best live |
  |---|---|---|---|---|
  | As it is, 64 points for steps and 32 for curves | 0.9 | 2.9 | 21.6 | 80.8 |
  | 16 and 8 points | | 2.4 | 21.2 | |
  | As it is, without oversampling | | | 13.5 | |

  What costs is the oversampling in Enhanced, and the player already goes without it when the computer cannot keep up. So there is no such choice. The computer was busy with other things, and 18 of the 36 songs on the list were not reached in time.
- **Notes that slide far up.** A sample that is read faster than it is heard needs a filter, and the longer the faster it is read. Each note got
  room for one octave above where it began, and beyond that it kept the filter it had. All that was too high by then came back as lower
  tones, as strong as it had been. Found by reading the code on 2 January 2027, not by a listener.

  | A tone that is too high to be heard, up by two octaves and more | Live | Best | Maximum |
  |---|---|---|---|
  | The note slides there, before | 0 dB | 0 dB | 0 dB |
  | It is struck there | −104 dB | −116 dB | −137 dB |

  Of all 2,449 modules in one collection, 680 have such a slide somewhere in Clean and 146 have more than 10 seconds of them, added up over all voices.
  That is 0.18 % of the time that notes sound. In the twelve songs with the most of it, the false tones came to −15 dB of the music in the
  same band in `globetrotter blues` by Radix, −16 dB in `the home visit` by Jeroen Tel, and −24 dB or less in the others. All of that is
  from 7 to 15 kHz. In Enhanced it was 10 and 22 dB less in the first two, for it has twice the rate inside. Nobody has said that they heard it.

  Now a note keeps as many points as the longest filter reads, and reads further ahead when it needs a longer one. What is heard
  stays in its place. When the note comes down again, it first uses up what it has read too far ahead. Without that it was taken for over
  a little before its end, and a drum that rings on would have been cut off there. What the two builds differ by is what had been
  measured as false before, to a tenth of a dB. `compare_builds.py` finds nothing that an ear would notice in the twelve songs, neither
  better nor worse: the false tones are short, and there is louder music below them. Clean is the same to the last bit in 17 songs without such
  slides, in MOD, XM, IT and S3M.

  Only the filters that a song needs are made, the first time each is used. That takes 6 to 13 ms for one in Live and about 26 in
  Best, and the player is at least 1.2 seconds ahead. *Kept.*
- **An idea, not tried: a shorter filter around sharp beginnings.** In Best and Maximum, about 2 ms to each side of a stroke inside a sample, which is 32 points at 8 kHz and 176 at 44.1, and the long one everywhere else. That would take away the ringing in the table above and keep the sharp edge at the top of the sample. Nobody has heard the ringing so far, so it waits until somebody does.
- **In real music** (`aryx`) the difference from Best is −53 dB in Clean and −58 dB in Enhanced without effects. It sits right at the top of what each sample can hold, where the longer filter is sharper.

*Kept, but Best is still what the menu begins with, since the difference cannot be expected to be heard.*

**Removing noise** (`src/engine/restore.rs`). The strength of the rounding noise is known in advance. The program follows each frequency over time and removes what is no stronger than the noise (Ephraim and Malah). Signal-to-noise went from 36.9 to 38.4 dB on 12 recordings. *Kept.*

**New treble.** The band just below the top of the sample is copied upwards by whole overtones and turned down, so that it falls as steeply as the sample itself.

**Tone and hiss apart** (`src/engine/restore.rs`). Copying treble upwards also copies its character, and real sounds become noisier towards the top. So the sample is split into what is tone and what is breath, and each grows its own treble. It was tuned on 24 real sounds and judged on 24 others, in four new bands from low to high:

| | Before | After |
|---|---|---|
| Error in level, dB | 9.4, 10.2, 12.3, 16.9 | 8.5, 9.8, 11.1, 16.2 |
| Error in how much is tone, dB | 5.3, 5.9, 5.0, 6.5 | 4.5, 4.5, 3.5, 5.5 |
| Too much tone on average, dB | 4.8, 5.2, 4.1, 2.2 | 3.7, 3.8, 2.4, 0.6 |

A modest gain. *Kept.*

- The first version amplified rounding noise, by up to 30 dB too much. Error in the four new bands: 12.2 / 11.6 / 10.1 / 9.1 dB.
- New noise model, which judges whole areas at a time: 6.4 / 4.8 / 4.6 / 4.5 dB. *Kept.*

The real treble is not in the sample, so it is always an educated guess.

**A top for Clean as well** (`Top` in `src/engine/restore.rs`). Up to and with version 0.5.0, Clean only read samples along their curve. That is correct, and it sounded shut in: most samples of a MOD hold nothing above 4-8 kHz, and what is heard above that on an Amiga are mirror images of the sample, since the chip holds each point until the next. They are false, but they are also the treble that the composer heard. A listener noticed it in `testlast`. Level against Original in dB, the middle one of five MODs, and the worst:

| | 5.7 kHz | 8 kHz | 11 kHz | 16 kHz | 19 kHz |
|---|---|---|---|---|---|
| Clean before | 1.0 | −1.5 | −11.6 | −47.0 | −49.0 |
| the worst | 0.3 | −3.5 | −52.1 | −61.0 | −60.4 |
| Clean now | 1.6 | 2.3 | 1.8 | 0.6 | 2.5 |
| the worst | 0.7 | 0.2 | −4.0 | −3.6 | −4.9 |

- **How strong.** An image is weaker than what it mirrors by the ratio of their frequencies, or by its square where the tracker draws lines between the points (Impulse Tracker, FastTracker 2, the Ultrasound). The new top gets that strength, a third of an octave at a time, but is made as in Enhanced, by whole overtones of the sample. It never gets stronger than the treble it is made from, or the image of a bass would be filled with hiss.
- **What is not touched.** Below its own top the sample is the same to −102 dB, with its hiss. Enhanced takes the hiss out.
- **A little brighter than Original** at 5-8 kHz, by 1-2 dB, for the chip also loses some of the treble below the top, and Clean does not.
- XM and IT songs were not shut in before, since their samples reach higher.

*Kept, without a switch: Clean was meant to be as open as Original all along.*

**The same strength in Enhanced.** Enhanced went on guessing how strong the new treble should be, from how the sample falls towards its top. A listener heard a bright drum in `enlighten vector` become thin, and it was: hiss does not fall towards the top, so it got far too much. Now the strength in songs for the Amiga is the one that was heard there. The share of each band in that drum, in dB, over 69 hits before and 25 now:

| | 0.3-2.5 kHz | 2.5-4.1 kHz | 4.1-8 kHz | 8-14 kHz | 14-20 kHz |
|---|---|---|---|---|---|
| Original | −17.6 | −1.8 | −6.2 | −11.4 | −20.4 |
| Enhanced before | −15.7 | −3.7 | −4.0 | −8.3 | −18.5 |
| Enhanced now | −18.0 | −2.4 | −4.8 | −12.4 | −20.8 |

- **All nine presets** are now within 1.6 dB of Original in every band.
- **It is not nearer the truth.** Against real sounds the guess is better: 4-6 dB off, against 3-12 dB, in five samples from PC songs. But whoever wrote a song on an Amiga heard the Amiga, and chose the samples by that.
- **A limit for the guess,** so that it could never be stronger than what an Amiga adds, came 0-4 dB further from the real sounds. *Dropped.*

**And in songs for a PC.** The guess stayed for XM, IT and S3M, where the lines between the points add little. When all formats were compared with Original in search of clicks, the hits in Enhanced had sharp edges in many of these songs, and this was most of it. Now they get the strength that lines give. Five songs with everything switched on, 8 seconds of each:

| | Bursts above 5 kHz that Original does not have | 8-16 kHz against Original |
|---|---|---|
| Clean | 0 | +3.0 dB |
| Enhanced before | 36 | +9.6 dB |
| Enhanced now | 6 | +4.8 dB |

- **It took loudness too.** In `data jack` the peaks of the new treble needed so much room that the whole song was 2.2 dB softer.
- **What is left** comes from a lift above 9 kHz that Enhanced gives all songs, by 3 dB at most then and half of that now (`AIR` in `src/engine/modern.rs`). Without it Enhanced had 9 bursts in five other songs, against 6 in Clean. *Kept, for it is what makes Enhanced a little more open.*
- **Further from real recordings,** as on the Amiga: 6-12 dB off on average in the four new bands of 22 sounds, and mostly too weak. That is the price of the balance that was heard.
- The guess is no longer in the program. The tilts it was made of still decide how much of the new treble is tone and how much is hiss.

**In time as well** (`follow` in `src/engine/restore.rs`). The new treble is made in pieces of 512 points, 30-60 ms at the usual rates. What happens within a piece is spread over all of it, so a hit in the middle of a sample was heard a little before it came, and was softer when it did. The treble of the old players came and went with the sample. So the program now works out what they had there, and lets the new treble follow it within about a millisecond. The strength over a whole piece stays. In Clean and Enhanced, for every format with samples.

| | Before | Now |
|---|---|---|
| Around a hit of hiss in a test | 22 dB below the hit | 35-41 dB below |
| Samples from 24 songs: treble just before a hit, against the old player's, in the worst tenth of the hits | 7-9 dB too much | 5-7 dB too much |
| The same samples: how much is hiss and how much tone, off from the real sound | 3.7 dB | 3.5 dB |
| Treble in 48 songs | | The same strength, within 0.7 dB in all |

- **Hardly heard in most songs.** The change lies 22 dB below the treble itself in the middle song, for most samples begin with their hit. Loops of drums and long recordings gain most. *Kept, for it is closer to both the tracker and the real sound, and nothing got worse.*
- **What went wrong first.** A sharp edge at the top of the sample rings before and after a hit by itself, and the shape was taken from the sample after its noise was removed, which had smeared it already. The edge is now soft, from 1.1 to 1.5 times the top, and the shape comes from the sample as it is.
- **Tried and dropped:** three bands instead of one, a finer and a coarser shape, leaving steady sounds alone, and leaving out the images of the bass. All were as good or worse.

**Tone against hiss: little left to win.** Measured as an ear hears it, so that hiss far below a tone does not count, the new treble was 1 dB too much like tones on average, and 3-4 dB off from moment to moment. Even the best guess that can be made from the sample itself only gets from 3.7 to 3.1 dB, on 280 sounds it had not seen. Steeper tilts gave 0.06 dB. *Not changed.* What is left between the new treble and real recordings is mostly its strength, and that is the tracker's.

**Hiss that goes round** (`src/engine/hiss.rs`). A listener heard noise in the strings of `overture` (Jogeir Liljedahl). It is not from the 8 bits, which would be 44 dB below the tones. It is in the recording itself, 12-22 dB below, and a loop of 1.7 seconds says it again and again. "Removing noise" above only knows the strength of the rounding. But a loop has no end, so it can be looked at for long: the middle value of each frequency over time, and then of its neighbours, is the hiss, and what stands out is tone. The hiss is turned down by up to 12 dB and never taken away.

- **With a known answer:** 15 clean loops of 16 bits got hiss put on. With hiss 18 or 24 dB below the sound, signal-to-noise got 4-6 dB better. The clean ones are not touched.
- **In `overture`:** 4-5 dB less between the tones of the whole song, and the tones below 1.5 kHz stay within 0.2 dB.
- **What is left alone:** hiss nearly as strong as the tones (less than 12 dB below), for it belongs to the sound; hiss that comes and goes, as in a loop of drums; and loops shorter than about a fifth of a second. Between touched and not touched there is a slope and no edge.
- **Treble comes first.** Where there is hardly anything but hiss, it is the treble of the sound. No octave was to lose more than about 4 dB. (That was still too much, and it is 1 dB now: see "The pads at the back" in part 5.) In 1738 loops from 507 songs the most any band lost is 5.7 dB, and the middle one 0.3 dB at 1.5-3 kHz and 1.7 dB above. In 24 whole songs, 18 changed, by 0.1 dB in the middle one and up to 3 dB in the treble of the worst.
- **On the way:** a click where the loop is joined made two strings look like drums. The places around the joint no longer count when it is judged how steady the hiss is.
- *Risk:* the breath of a flute and the air of a choir are hiss too, and get softer. That is why it has to be asked for.

*Kept as a switch, off from the beginning. Only for loops.*

**New hiss** (`src/engine/hiss.rs`, Steady hiss). Less hiss takes the breath of a flute with it. Here the hiss stays as strong as it is, and only stops coming round again: tones and hiss are taken apart as above, but by 24 dB, the loop is repeated until it is 5 seconds long, and new hiss is laid over all of it, as strong at each frequency as what was taken. The first time around is the old one, which turns into the new.

- **As strong as before.** In 64 loops of 25 songs of six formats no band of six changes by more than 0.5 dB, and most by 0.1 to 0.3. In 12 whole songs it is 0.1 dB at most, and 0.4 dB in the treble of one (`the final mod`).
- **It does not come round.** In a test with a known hiss, two times around have less than a quarter in common once the tones are gone; before, they were the same.
- **Where it works:** loops with hiss that is always there and less than 34 dB below the tones, also those that are nearly all hiss. Drums and what comes and goes stay as they are, and so do samples in stereo.
- **On the way:** what goes beside a tone is not all hiss, and at first bass got 3 dB too much of it. And one loop seemed 1.8 dB too strong, but it has a click at the join, and the measure had counted that more often in one than in the other.
- **Together with Rebuilt synths.** A synthesizer goes by the turns of the loop, and with new hiss that is many times as long. So it did not play these sounds, though the list in the window said so: strings in `antimatter`, `12th warrior` and `desert dream` were the same bit for bit with Rebuilt synths and without. Now it goes by the sample as it is without Steady hiss. The hiss is taken out of the loop, the tones go round as they did, and new hiss lies over them for 4 to 5 seconds before it comes round. It comes in where the old one fades out, just before the loop.
  - **What was tried first:** making the hiss from the points of the sample, and those finer afterwards. But hiss without its tones was taken for rounding noise and went away with that, and `one fine day` lost 10 dB in one band. So now tones and hiss are taken apart in the finished sample, which is 2 to 8 times finer.
  - **As strong as in the sample:** 40 songs have 40 such loops in 20 of them, and all are played now. Played as they were sampled, none of seven bands is more than 0.5 dB further from the sample than without Steady hiss, and 26 of 280 are closer. Against the synthesizer without it no band has lost more than 1.7 dB, also in soft, high and low notes. The most that came is 4.5 dB, above the top of the sample, where the synthesizer has less than that.
  - **Nothing else comes with it:** in 23 songs, 20 to 30 seconds of each, the comparison with Rebuilt synths alone found no click and nothing out of tune. It called one song late in two places, by 9 ms, but there it had taken one turn of the bass for the next: the waves lie within 0.2 ms. One song has a stroke of 1 ms more. 41 such sounds, each played five ways, have one click, and that is there without new hiss too, just below the limit.
  - **What it costs:** getting 17 of these sounds ready took 1.3 s each, where Rebuilt synths alone takes 0.7 and Steady hiss alone 0.35. In a test with two players at once `antimatter` began a second later than without Steady hiss, and then played without a gap.
- *Heard by nobody yet.* It may be hard to hear in most songs, for the hiss lies below other voices.

*Kept as a switch, off from the beginning.*

**AudioSR (AI).** Tried in two rounds on sounds where the right answer is known. Error from moment to moment in the four new bands:

| | Band 1 | Band 2 | Band 3 | Band 4 |
|---|---|---|---|---|
| Without restoring (8 sounds) | 27.7 | 23.8 | 19.0 | 12.3 |
| Ours | 7.0 | 6.2 | 7.0 | 7.3 |
| AudioSR | 10.7 | 11.5 | 13.4 | 12.1 |

The AI was clearly best on one bright bell (`notify`), but far from the right answer on speech and `ding`, among others. It took 3-8 minutes per sound on an ordinary PC. *Dropped.*

**The simplest sound within the rounding** (Záviška, Rajmic and Mokrý, 2021). Looks for the sound with the fewest frequencies that still agrees with the 8-bit numbers. 35 dB against our 38 dB, and often worse than doing nothing at all. *Dropped.* A newer version from 2025, which also uses the phase, has not been tried. The authors themselves write that it does not give better signal-to-noise, but that it does better in a calculated listening score.

**Tops that were cut off** (`src/engine/peaks.rs`, Full peaks). A listener heard two voices of `contrast` (Clawz) crackle where they are loud, in Clean as well. The tops of these samples stand flat at their highest point, which is not that of the format: they were made softer after they were recorded. To guess such tops had been tried before and was given up, for too many guesses were worse than the flat top, and the guess itself does not tell which. What is new is that a sample has to prove it first. Tops of its own that are whole are cut as much, guessed and held against what they were, in three kinds of width, and each kind is mended only if its guesses are at least 3 dB nearer in the middle, smoother, and not further off in one of twenty.

- **How it guesses.** 32 numbers that foretell a point from those before it, learnt from the points around the top, and done over four times with the guess in it. The top may not rise faster than the slopes beside it, and never bends more often than the flat one did.
- **With a known answer:** seven kinds of sounds were cut by 1 to 6 dB. In pads, FM sounds and chords the shape came 5 to 11 dB nearer, and the false treble fell by up to 8 dB. In strings, and in a pad with hiss, nothing was proven, and they stayed as they were. About 1 top of 1000 got worse.
- **In `contrast`:** the sample of voice 10 crackles 8 to 10 dB less. The one of voice 9 stays as it is. Up to 24 points in a row are missing there, and its guesses were not good enough.
- **On the way:** two other ways to guess were tried. One took the shape from other turns of the same tone. It was nearer on paper, and on real treble it made strings crackle more than before, for it was judged by sounds that it had learnt from. It is gone. That is why bends count in the proof now, and not only how near the shape is.
- *Test:* `tops_that_were_cut_come_back`, `what_is_meant_to_be_flat_stays_flat`, `nothing_is_too_odd`.

## 3. Output stages

| Stage | Model | Measured at Warmth 0.5 |
|---|---|---|
| Tape | Magnetisation curve (Langevin) | 3rd harmonic −30 dB |
| Triode | 12AX7 by Koren's formulas | 2nd harmonic −30 dB, 3rd −55 dB |
| Push-pull | Two EL34 with negative feedback and transformer | 3rd harmonic −30 dB, 5th −37 dB |
| Transformer | Only the iron core | Below −150 dB, colours only the bass |

**New treble and tape.** Whatever is bent mixes with what else is there. A tone of 6.7 kHz at full scale, in a sample that ends at 8.3 kHz, gets a new one at 10 kHz, and Tape makes 3.3 kHz of the two, 20 dB below. If the tone is 12 dB softer, that is gone. The new treble was sent past the tape through a filter of 24 dB an octave: the false tone fell by only 2 dB. In six songs what changed was 17 to 34 dB below the music between 1.5 and 3 kHz, and no band changed by 1 dB below 8 kHz. *Not built.* A steeper filter would do more, and cost more in every voice.

- **Antiderivative anti-aliasing (ADAA)** lowered the aliasing of the stages live from −44…−58 to −62…−85 dB. *Kept.*
- Push-pull is still the weakest live, −62 dB. In Best it is −88 dB or better.
- **High tones fold more live than those figures say.** They are for tones of 41 to 1,386 Hz. *Measured on 2 January 2027* at 48 kHz, with a recording of one tone at 13.3 kHz (−1 dB) and of two at 18.5 and 19.5 kHz (−6 dB each), and nothing else turned on. This is the strongest tone that had folded back, in dB against full scale:

  | Stage and Warmth | One tone, live | One tone, Best | Two tones, live | Two tones, Best |
  |---|---|---|---|---|
  | Tape, 0.5 | −72 | −123 | −58 | below −125 |
  | Tape, 1 | −60 | −120 | −49 | below −125 |
  | Triode, 1 | −85 | −121 | −84 | below −125 |
  | Push-pull, 1 | −55 | −101 | −50 | −96 |

  With the two tones at −12 dB each the folding is the same, for a recording is brought to the same level before the stage, by 12 dB at the most. Softer than that it falls quickly: through Tape at 1 to −60 dB with the tones at −18 dB, and to −78 dB at −24 dB.
- **In music nothing of it was found.** 16 songs (MOD, S3M, XM and IT), 24 seconds of each, were played without a stage, and that recording then went through Tape at 0.5 and 1 and Push-pull at 1, live and in Best. `compare_builds.py` found nothing that an ear would notice between the two. All that differs, folded or not, lies 45 to 66 dB below the music under 1 kHz, 32 to 50 dB below it from 1 to 5 kHz, and 16 to 32 dB below it above 12 kHz. Nobody has listened, and other rates than 48 kHz were not tried. *So nothing was changed.*
- The tones came from `dsp_harness.py` in [audio-dsp-skills](https://github.com/cwalo/audio-dsp-skills) (MIT), which tells what has folded from what two tones make together. Our own `aliasing` has no high tones and never two at once. Cut what Enhanced writes to the length of the test tone first: Enhanced adds 2.5 seconds for the room to die away, and measured across the end of the tone everything seems to have small false tones 89 dB down.
- The first version of push-pull was too slow to calculate and too clean. It has been worked out again and is driven harder.
- Newer research (DAFx 2025) is mostly about neural models of amplifiers. That does not suit our formulas. *Not tried.*

## 4. Room and stereo

**Reverb.** 16 delays that change their length a little all the time. The tail varies by 5.9 dB, and ideal noise gives 5.4 dB, so it is almost without metallic colour. *Kept.*

**The bass of surround** (`Together` in `src/engine/modern.rs`). Impulse Tracker can turn one side of a voice round, which seems to come from all around. Enhanced has all bass below 140 Hz in the middle: it takes it from the sides. Of such a voice there is nothing in the middle, so nothing was left. In `duclare chateau - paris` from Deus Ex the bass was 15 dB too weak below 80 Hz and 6 dB from 80 to 160. It had been like that since Enhanced came to be. Now such a voice gets in the middle what it loses at the sides, by a filter that is the other half of the one that takes it, so that both together are as strong at every frequency. In mono the bass is heard now too, which it was not in Impulse Tracker.

- **After it:** within about 1 dB of Clean, in all bands below 160 Hz.
- **How many songs:** 110 of the 246 IT songs in one collection use surround, for a channel or as an effect. In how many of them it is a bass was not counted.
- *Test:* `bass_is_as_strong_from_everywhere`.

**Notes in tune** (`src/engine/tuning.rs`, True tuning). The Amiga counts whole clocks for each point of a sample, and high notes have few of them. In the tables of ProTracker, Art of Noise, AHX, Future Composer and TFMX the notes lie up to 6 cents too high or too low, and a fifth may be 7 cents out. With this, each number from the table becomes the note that was meant.

- **How.** The note that a number stands for is known from its place in the table, and from how the sample is tuned. What lies between two of them, in a slide or a vibrato, is moved by something between, so nothing jumps, and two voices that were set a little apart to beat against each other stay as far apart.
- **How much.** Of 1,868,297 notes in the MODs of one computer, 42 % are more than 3 cents off, and 7 % more than 5. The song as a whole gets neither higher nor lower.
- **What is left out:** MusicLine, whose table has 32 steps for each semitone, and the PC trackers, which count finer.
- **Not everybody will like it.** The composer heard the notes as they were, and a chord that is a little out beats, which some call warm. *Heard by nobody yet.*

*Kept as a switch, off from the beginning.*

**Samples in stereo** (`Bank::sides`, `Sample::beside`). Impulse Tracker knew only samples with one side, and plays the left one of those that have two. We did the same in all modes, though the right side was read. Clean and Enhanced play both now. A voice carries the left side, and beside it half of what the right one lacks. Whatever is done to a voice, such as a filter, a varied hit or movement, is done to both by the same numbers. Stereo samples are restored in the same way, and nothing is done that would make one of them longer than the other. As in the program that made most of these songs, left and right are each as loud as one side was.

- **Nine songs, 30 seconds each,** all that have more than one such sample. How strong the difference between the sides is against what they share, in Clean: -2.8 to -8.2 dB, where Original has -6.6 to -17.8 and one song nothing at all. In Enhanced seven got wider, by 1.8 to 6.3 dB. `rama gardens` and `the goblin returns` got almost 2 dB narrower: until now Enhanced spread every sample a little by itself, and that is not done to one that has two sides of its own.
- **Tones:** the right side has 0 to 4.5 dB more in some bands, mostly the high ones, for now it has what the composer gave it. The left side is as it was.
- **Checked** with a song of our own whose samples have one tone on each side, held, let go, through a filter and as a drum; and with the same song with its sides changed about, which has to come out the other way round.

*Kept as a switch, on, and always in Clean.*

**Denser first echoes.** The measurement revealed a hole before the tail. The echoes are now spread as from a rough wall:

| Time after the hit | 25 ms | 50 ms | 75 ms | 100 ms |
|---|---|---|---|---|
| Before | 0.01 | 0.23 | 0.70 | 0.82 |
| Now | 0.77 | 0.62 | 0.79 | 0.86 |

1 is so dense that single echoes cannot be told apart. *Kept.*

**Width and depth.** Each voice gets its own place and distance. Bass below 140 Hz is kept in the middle. The width is 0.02-0.05 in the deep bass and 0.4-0.9 above 500 Hz. *Kept.*

**A fixed place for each instrument.** On the Amiga, side and depth belong to the voice. In the middle one of ten ProTracker songs a voice plays 6.5 instruments, and they all stand on the same spot. Now the notes of the whole song are looked through before it plays: who plays, in which voices, how high, how loud, how long, and with whom. Then each instrument gets a place, the loudest first, by these rules:

- **Side:** near the mean of where the composer had it, and never across the middle if it was clearly to one side. Low sounds are drawn towards the middle and high ones away from it, as is usual when music is mixed.
- **Depth:** drums and short notes near, soft and long ones further back.
- **Apart:** those that sound together, or take turns in a voice, are pushed away from each other. A loud one does not move for a soft one.
- **The room as before:** the mean depth is kept, and the width as far as it goes.

It is arithmetic and no AI, and a song always gets the same places. In songs for the PC the composer has chosen the side, so only the depth is ours. The Atari ST and the AdLib card are left as they were, for there we cannot tell the instruments apart.

| | Before | With fixed places |
|---|---|---|
| Another instrument takes over a voice and stands somewhere else, ten ProTracker songs | 0 % | 70-99 % |
| Two that are heard together stand in about the same spot, the same songs | 0-19 % | 0-2 % |
| The same in three songs for the PC | 80, 62 and 22 % | 13, 42 and 17 % |
| Loudness, 14 songs of all kinds | | −0.2 to +0.3 dB in 13, +0.4 dB in one |
| Width (sides against middle), 11 Amiga songs | | −0.7 to +0.6 dB in ten, −1.6 dB in one |

- **Something we had wrong.** 17 % of the notes are played in another voice than their instrument mostly uses, and we took that for jumping about. Nearly all of it is meant: chords that begin in several voices at once, and echoes. A note whose instrument already sounds in another voice therefore stays where its voice is. Only 0-6 % of the notes are left, and their sides change about as often as before.
- **AHX never says that a note begins**, for its sound goes on without a stop. A place was then chosen only when a voice changed its instrument, and one song leaned 2 dB to the right. The replayer knows when a note is struck and now tells.
- **The first try was worse.** Bass was drawn to the middle twice, and the songs got 1-3 dB narrower. And instruments that take turns in a voice were not pushed apart, so only 25-89 % of them got a place of their own.
- **What it costs.** Nothing that can be measured: opening three songs took 1.8, 2.0 and 1.8 s, against 1.8, 2.5 and 1.7 s before, and playing them takes the same time with and without, as far as a busy computer lets us tell.

*Kept as a switch. It was off at first, since it changes the composer's stereo. Then one person listened, found it better, and it was turned on from the beginning. No blind test has been made.*

**Headphones.** A model of a round head (Brown and Duda) gives a difference in time between the ears and a head shadow on the far one. Individual measurements of ears have not been tried. A study from 2024-2025 found no real gain from them when people judged rooms. *Kept, needs listening.*

**Drum hits sent around the spreader** (an idea from DAFx 2024). The hits became only 0.2-0.4 dB sharper, while the width of the treble fell by about 0.05-0.1. *Dropped.*

## 5. Tone

- **Bass.** Lifts weak bass the most and adds overtones, so that small speakers can hint at the low notes. *Kept, needs listening.*
- **Body.** 14 resonances as in the body of a guitar, only on tones, not on drums or speech. This is the physical modelling that is included. *Kept, needs listening.*
- **Punch.** Finds hits and lifts them briefly. *Kept, needs listening.*
  - *Measured with single tones,* Punch at 0.24 and 48 kHz: it looked at each point by itself, and the points of a tone near half the rate go up and down slowly, so the volume trembled with them. The worst false tone was 79 dB below 9 kHz, 15 kHz and 20 kHz, and 55 dB below 18 kHz. Now it looks at how strong the sound is, whatever part of its turn it is in: two chains of filters whose outcomes are a quarter turn apart (Niemitalo's numbers), each squared and added. False tones are now 107 dB or more below, and 101 dB at 50 Hz. A stroke is found within 40 points as before. *Measured again on 2 January 2027,* Punch at 1 with a full tone of 13.3 kHz: −131 dB, where 0.7.0 had −96 dB.
- **Balance.** Measures each song and corrects by at most 3 dB. *Kept, but it no longer lowers the treble.* It compared with other music, and tracker songs are brighter: in 49 of 99 songs it took more than 1 dB off above 3.5 kHz, and in 14 of them all of 3 dB. A listener heard that Enhanced was duller than Clean in `checknobankh`, and this was why. Now treble is only lifted, where it is weak. With the preset Neutral, no song of 17 has less than Clean in any band above 4 kHz, and the middle of 12 of them (MOD, S3M, XM, IT and AHX) has 1-2 dB more. *Nor does it lower the bass any more* (December 2026). A listener found the bass of `wavecoast` weaker in Enhanced than in Clean. It is stronger than usual there, and Balance took about 3 dB off it: equally loud, the song had 0.8 dB less than Clean below 240 Hz, and 2 dB more with Balance off. Now it has as much as Clean. Of 25 songs (MOD, S3M, XM, IT, TFMX and Future Composer, all but `wavecoast` drawn by chance from our test collection), 45 s each and equally loud, none has more than 0.5 dB less bass than Clean, and no other band of any song more than 1.7 dB less; a test looks after that in our own songs. The same reason as for the treble: who wrote a strong bass wanted one.
- **Equal loudness.** Enhanced was 3-4 dB quieter than the others and therefore sounded worse when switching. Now they are within about 1 dB. *Kept.*
- **Presets.** The effect of each knob on the loudness has been measured and taken off, so that presets can be compared on tone alone. Without that, Close Up was 1.4 dB louder than Original. *Kept, the values need listening.*
- **Compression in several bands.** Not tried. It risks making the music flat.

**Voices that make room for each other.** In a studio, somebody turns one instrument down a little in just the band where another needs to be heard. We have every voice by itself, and in four songs with 4 to 17 voices, 32-54 % of what they play, counted by loudness in each band of the ear, lies more than 7 dB below the others there. It was worked out on paper what up to 4 dB would give: what is heard goes from 63.5 to 63.9 %, 57.7 to 58.0, 45.7 to 46.5 and 66.2 to 66.6 %. What is hidden is hidden for good, mostly by others that need the same band. *Dropped before it was built.*

**Strings that ring along** (`src/engine/strings.rs`). Twelve strings that nobody plays, as on a sitar. The program looks through the song first and tunes them to the notes it uses most, and puts a finger on those that do not suit the moment. In most songs 1-3 % of what they add rubs against the song; strings for all twelve notes gave 2-8 %. One song, `candee.it`, went the wrong way: 7.7 against 5.6 %. At full they lie 4-10 dB below the song and take up to 20 % more time. A song without clear notes gets none. *Kept as a knob, and off except in the preset Open Strings.*

**Movement in long notes** (`src/engine/movement.rs`). A redrawn waveform repeats itself exactly, so a long note stands still, as no instrument does. Six faint echoes, 0.7 to 10 thousandths of a second late, lift some harmonics and lower others, and the strength of each wanders in 3 to 14 seconds. The echoes themselves stay where they are, so there is no whirl as in a flanger, and pitch is left alone.

- **Measured on tones of 55, 220 and 880 Hz:** each harmonic is off by 1.3-1.6 dB on average and about 6 dB at most, pitch by less than 0.01 cents, and loudness by 0.2 dB at most.
- **Which notes.** It begins when a note has stood still for a quarter of a second, and is there in full after one. Vibrato, slides and changes of waveform or filter stop it, and so do loops that take longer than a quarter of a second, which have movement of their own. A note that only dies away counts as standing still.
- **In real songs there is little left to do.** Of 12 songs picked because they have long notes, two of them our own, it was heard for 9-18 % of the time in four, and for less than 2 % in the other eight. The composers had put movement into their long notes themselves, or the notes are too short.

*Kept as a switch, first off, because it could go against what the composer meant, and now on: it is there to make long notes live, and it does nothing where the composer did that already. It should still be judged by a blind test.*

**Notes that are repeated** (`src/engine/variation.rs`). In four songs with 4 to 17 voices, 56-71 % of the beginnings of notes were an exact repetition of one of the last sixteen in that voice. No drummer can do that. Now a sound that comes back at the same pitch gets eight faint echoes within 3 thousandths of a second, which lift some bands and lower others.

- **The idea** is from Fagerström, Schlecht and Välimäki, [One-to-Many Conversion for Percussive Samples](https://acris.aalto.fi/ws/portalfiles/portal/67780224/DAFx20in21_paper_22.pdf) (DAFx 2021). Their 21 listeners gave exact repetition 0 of 100 points, real strokes 100, and short random filters like ours 40-60. So this is better than a machine, and not as good as a drummer.
- **Not by chance.** A colour is made of four parts: one that belongs to the place in the pattern, one that drifts over 6 to 96 strokes, one for the other hand in a run with less than 0.19 seconds between the strokes, and a little chance. The same place in the next pattern is 0.35 times as far away as any other stroke, and in a fast run the same hand is 0.60 and the other 1.22. Räsänen and others found such patterns and drift in the hi-hat of a song that Jeff Porcaro played, in [time and strength](https://pmc.ncbi.nlm.nih.gov/articles/PMC4454559/) (PLOS ONE 2015). That colour follows along is our guess. A later study [did not find](https://arxiv.org/pdf/1904.11752) the same drift in most drummers.
- **Softer drums are duller,** by 0.25 dB above 3 kHz for each dB, 3 dB at most.
- **Time is left alone.** In a study with 160 listeners, music with exact time and with the players' own had [as much groove](https://pmc.ncbi.nlm.nih.gov/articles/PMC5050221/) (Senn and others, 2016), and the time is the composer's.
- **Measured:** bands are 2.2 dB apart from stroke to stroke in a drum and 0.9 in a tone, loudness 0.35 dB at most. The bass is off by 0.1 dB, and the first thousandth of a click loses 0.6 dB at most. Exact repetitions fell from 63 to 22 % in `stardust memories`, 41 to 19 in `cream of the earth`, 64 to 37 in `candee.it`, and in three demo songs from 59 to 9, 96 to 33 and 96 to 26. What is left is mostly bass, which stays as it is.
- **The first of its kind is as it was,** and so is a voice that never begins a note anew, as in AHX.
- **Clicks became noise.** A listener heard bright, sketchy clicks in `beyond the network` (Skaven), and only in Enhanced. The drums there begin with ticks that are over in a thousandth of a second. Echoes spread over three thousandths make several clicks of one. In a test with such a tick, what followed it was 11.5 dB stronger, and the brightest stroke 6 dB. Drums with a single tone could also get up to 10 dB louder, since the correction that was to prevent it had a limit.
  - *Now* only the body of a sound, below 2.5 kHz, has those echoes. What is above has three within a ten thousandth of a second, which colour a hi-hat and are too close to be heard one by one. Each side keeps its own loudness, and a sound with a single tone gets weaker echoes.
  - *After it:* what follows the tick is 0.0 dB stronger, the brightest stroke 0.3 dB, and a drum with a single tone 0.25 dB louder at most. Bands are 1.4 dB apart from stroke to stroke in a drum and 0.7 in a tone.
  - *Did it harm anything?* In 25 songs in nine formats the treble moved by up to 0.9 dB before and 0.3 now. The body of the drums varies nearly as much as it did, the treble less than half as much. Original and Clean are the same to the last bit.
  - *Tried on the way:* one correction for the whole sound (0.6 dB off, for a deep tone counted as treble where the two sides overlap), and none for the treble at all (hi-hats hardly varied).

*Kept as a switch. Somebody who loves a chiptune for its machine will want it off.*

**First echoes for each voice** (`src/engine/walls.rs`). All voices used to share the first echoes from the walls, wherever they stood. Now the 14 loudest within 56 thousandths of a second are worked out for the place of each in a room of 8.3 × 10.7 × 4.1 metres. They are as strong as the shared ones were, and songs are as loud within 0.1 dB. Two places have 12 % of their echoes in common on average and 37 % at most. A voice that moves fades from one place to the other. The tail of the reverb is still shared, as it is in a real room. *Kept as a switch. It should help most with headphones, and has to be judged by ear.*

**Echoes that the composer wrote** (`src/engine/written.rs`). The Amiga had no echo, so composers wrote their own: the same notes again some rows later and softer, often in the gaps of the melody itself. They came from the same spot as the melody, and just as clear. Now they stand further back: 70 % of the way from their instrument's place to the farthest there is, and all of the way for the echo of an echo, duller above 4.5 kHz and with more of the room. Their time, pitch and volume stay as they were written.

The hard part is to tell an echo from a soft stroke. The song is looked through first, and a note is an echo only if

- the same instrument played the same pitch a fixed number of rows before, at most 12, and this one has 76 % of that volume or less,
- at least three such notes follow each other in the voice, with the same distance and not all at one pitch, and at most two others between them,
- at least half of that instrument's softer repeats at that distance are of this kind, and six in the song,
- and at least half of those are not already echoes at another distance, and they are not few beside the ones there. A figure that goes round comes back to the same notes again and again.

Sounds without a pitch, as drums, are left alone. In 65 ProTracker songs, counted by the second rule alone, 38 have such echoes in more than 2 % of their notes. The middle song has 3 %, a quarter have more than 10.5 %, and most of the echoes lie in the same voice as the melody.

What the final rule finds, and what the switch does to 10 seconds of the song:

| Song | Echoes | of so many notes | Rows behind | Loudness |
|---|---|---|---|---|
| `hymn_to_aurora` | 726 | 3787 | 2 and 3 | −0.04 dB |
| `playing with delay` | 52 | 770 | 4 | 0.00 dB |
| `space_debris` | 416 | 4176 | 2 and 3 | 0.00 dB |
| `stardust title` | 313 | 2408 | 3 | −0.01 dB |
| `ascent of the cloud eagle` | 407 | 5134 | 2 and 3 | −0.04 dB |
| `clashofsynth` | 2060 | 5938 | 1 and 2 | −0.01 dB |
| `unatco` | 644 | 1677 | 2 | −0.03 dB |

It finds none in `stardust memories`, `testlast`, `solar wind`, `jesus stole my jelly beans`, `blue mazda 323` and `cybernoid2`. The width of the stereo picture is the same with and without. *Kept as a switch, on. Needs listening.*

**Drums that die away** (`let_ring` in `src/engine/modern.rs`, `src/engine/struck.rs`). A listener missed the end of a cymbal in `enlighten vector`, and OpenMPT cuts it at the same places: the composer had four voices, and something else took that one. Now a drum moves over and dies away beside the new sound. Nothing else does, for a chord that rings on may rub against the next.

- **What is a drum.** Either it has no pitch, or it is struck at least 8 times at the same one or two pitches (90 % of the strokes) and is 12 dB softer within a quarter of a second. Among 81 Amiga songs the second rule finds 115 sounds in 56 songs, nearly all of them drums. Guitar chords stay out, since they do not fall that fast.
- **What is left must only die away.** Speech and drum loops grow louder again and are cut as before, and so is what would ring for more than 2 seconds. A new stroke on the same drum ends the old one, as on a real drum.
- **Only in songs of up to 8 voices.** With more, a composer had room.
- **Measured** in 60 seconds of `enlighten vector`: 6 places, among them the two that the listener named, 0.1 dB louder in all. In the first 20 seconds of 25 songs four had such places, 1 to 8 of them, none got more than 0.04 dB louder, and the treble stayed. Before a drum with a pitch counted as one, neither of the two places rang.
- **Tried on the way:** to let the new sound use a spare voice. It then stood and moved as another voice did, and the whole song was 12 dB off. The new sound now gets a fresh voice with its own channel's place and movement.

*Kept as a switch, on. Whether it sounds right has to be judged by ear.*

**Voices that play the same** (`fall_in` in `src/engine/modern.rs`). In MusicLine and other synthesizer formats two or four voices often play the same note at once to make it stronger. On the Amiga one was on the left and the other on the right. In Enhanced deep notes come from the middle, so two waves half a turn apart are silence there. In `beat it up!` the bass lost 3-5 dB that way, for the voices began at different places of their turns. One that begins to play what another plays already, with the same instrument and at the same pitch, now begins where that one is. *Kept.*

**Every sample with a clear tone, played by a synthesizer** (`src/engine/tones.rs`, `src/engine/instead.rs`, the switch "Rebuilt synths"). A sample that is played lower gets slower and duller, as a tape does. This one takes the sample apart: how strong each overtone is, from moment to moment (rows half a turn apart, a soft window over two turns), and what is left without them. Then each note is put together anew:

- **Time** follows the pitch only a quarter of the way, but all the way where a drum strikes on the way.
- **Colour:** 1.2 dB more for each octave of overtones and each octave that the note is lower, up to 3 dB less from the usual strength to the softest. The whole is as loud as it was.
- **The end:** without a loop it dies away in 0.35 s. With one, the loop goes on in the right place of its turn.
- **Four that differ a little,** one after the other.
- **Above the sample's top** (`above`). What was there came from the old player's steps: mirror images of the bass. Now the overtones go on, as fast as they fell between 0.4 and 0.8 of the top, and at least as fast as in a sawtooth. Each turns as fast as the two whose numbers make up its own, so it stays in tune and beats as they do. In a test with a tone of 312 overtones, of which the sample has 39, the three octaves above are right within 1 dB; the images were up to 65 dB too loud. In 26 songs most lose less than 1.5 dB between 3.5 and 9 kHz, `12th warrior` 2.1 and `poseidon` 6.4. Measured voice by voice, `poseidon` has as much as before up to 5 kHz, or a little more, and all that is gone lies above the top of its samples. How a real instrument went on there nobody can hear in the sample, so this is a guess, and a guess that follows what is known. *Since then changed, for a listener heard the loss:* `ascent of the cloud eagle` plays a sample of 16 kHz one and two octaves down. Its overtones fall so steeply that hardly any were left above the top, at 4 to 6 kHz, where the old player and Enhanced without the synth had treble: one voice lost 26 dB there. Now each overtone above the top is at least as strong as what was heard around it, a half octave wide, and still in tune. That voice is within 1.2 dB. In 28 songs none loses more treble than before; `poseidon` went from -6.0 to -0.2 dB in the highest band, and the most that any loses is 1.5.
- **What false treble hides.** With the images gone, a click could be measured at the end of notes that had always been there: where a sample is cut off, its new treble rings before the cut, and the synthesizer played that too. What is left of a sample beside its overtones now ends 128 points earlier. The click fell from 65 times to 0.6 times what is usual in the note.
- **A synth with two outputs** (`src/engine/poly.rs`). Its right side is the left one without twice what it lacks, so one reader more is enough. At the usual width it is as wide as the instrument. A note takes 15 to 40 ms to make and is kept.
- **Loops without a jolt** (`join`). In `checknobankh` a listener heard that the lead was still a sample: "a simple repeated at different pitches". Its loop has 44.7 turns of the tone. So the tone jumped a quarter of a turn with each round, 7 to 10 times a second and faster for higher notes, and the rebuilt note did the same, since it was built from that loop. Now the tone turns on through the join, the overtones that are not where they began get there little by little on the way, and the rounds keep nearly the same speed at every pitch. What is no overtone comes from the middle of the loop meanwhile. In the test a leap that was 34 times what is usual became 2 to 3 times. The first try spread the jump over each overtone by itself: that put them out of tune with each other. A loop whose loudness changes by more than 8 dB, or by more than 2.5 dB at the join, is left alone, for that may be a rhythm or a stroke that comes again. *Kept, needs listening.*
- **Strings keep their treble.** In `antimatter` a listener missed the treble of the strings. Measured on the notes themselves, against the sample: a soft note had lost 9.5 dB in the highest band and one eight semitones up 6 dB, for the colour was tilted from the first overtone on, and strings have fifty and more. The tilt now turns around the middle of what is there, and takes 0.8 dB at most and gives 2, before the note is made as loud as it was. A note as the sample has it had lost 1.8 dB: its loop has 44.7 turns or the like, and was looked at as if it had 45, which misses a part of every high overtone. Now it is looked at as it is, and then once more at what that left over. That note is within 0.1 dB in the test and 0.6 dB in the song.
- **What is usual is the sample itself,** but for its loop. The song is looked through first. At the pitch and strength that an instrument has most often, the note is the sample, to −110 dB or better. So nothing is lost where the composer chose it with care.
- **What stays a sample:** where more than 4 % of the power is left without the overtones (drums, noise, speech, sounds that slide), and what is shorter than 10 turns. A chord counts as one tone with a long turn.
- **Overtones that are not quite in place.** The notes of a chord are only nearly overtones of the turn they have in common, and those of a stiff string lie a little too high. They drift slowly from row to row, and when the rows lay further apart in a lower note, the drift got slower too: a note of a chord could end 25 cents flat. Now the steady part of the drift is measured for each overtone and keeps its speed (`drift`). The same test gives 1 cent at most.
- **Of the 126 sounds** on the first sample disk, 88 can be taken apart. That takes 20-190 ms each, in the background, and a note 1-8 ms.
- **In 18 songs** picked over seven folders it had something to do in 13, and the loudness changed by 0.15 dB at most.

*Kept as a switch, off, because it changes what the composer heard. Needs listening.* Its numbers are chosen, not measured from instruments.

**Several voices for a thin synth** (`src/engine/fuller.rs`, `fuller` in `src/engine/tones.rs`, the switch "Fuller synths"). A synth with one oscillator sounds small beside one that plays two or more, a little out of tune. Until now only the drawn waves of AHX and its like got that. With this switch a note of Rebuilt synths is read four times more:

- **Two copies a side,** 10 cents up and down and 5.5 the other way, at 260 Hz. Deep notes are further apart and high ones closer, or the beating would be too slow in the bass and too fast above. Each wanders by up to 2 cents by itself. The straight note stays in the middle at its own pitch, so nothing is out of tune, and in mono at most 1.4 dB is gone in a test with a sawtooth.
- **The stroke stays one.** The copies come in 20 to 120 ms after it and begin up to 12 ms further on in the sound. Copies that begin together make the start of a note thinner.
- **As loud as before,** evened over 0.12 s.
- **Nothing below 180 Hz,** and less of all of it for deep notes: 40 % at 80 Hz.
- **More overtones,** inside the note and not by bending the finished sound. That was tried first, and a listener heard at once that it was wrong, for it bends echoes and chords together. A pure tone gets five soft ones, 22 to 48 dB down. In others the upper ones are lifted by 4 dB three octaves above the first and a little more in the stroke. Less above 4 kHz, nothing for hiss, and nothing below 200 Hz (all of it from 400 Hz on). At first those of a deep bass were lifted too. That lies in the bottom of the song, and one song had 1.9 dB more bass.
- **Which sounds are thin** (`restless`). How strong each overtone is, is followed through the sample. What all do together is taken away, and each one's own smooth way as well. What is left is beating. One oscillator has 0.1 to 0.3 dB of it, also with vibrato or while a filter closes. Two that are 5 or 12 cents apart have 4 to 6, seven have 4.5 to 5, and a pulse whose width moves has 5 to 6. All is given up to 1.3 dB and nothing from 3 dB on.
- **How pure it is.** Overtone 5 beats five times as fast as the first, and a sound with many of them lives. A tone with hardly any only gets louder and softer, by 7 to 8 dB. So it gets half: from -14 to -22 dB, all others together against the first.
- **Chords in one sample** have several notes already. Taken apart, they are overtones of a tone far below them that nobody plays: in those of 120 songs their first overtone is 21 to 55 dB below the strongest. Single notes have it at most 15 dB down. The limit is 20.
- **Who gets nothing:** chords, drums, the Poly-800 with its own chorus, and samples that no synthesizer plays. Where another voice plays the same note, the copies are a third as strong.
- **A listener** compared it in `first encounters`, `umbrellas of peru` and `masqrade`, with one voice, with two soft copies and with these, and liked these best in every pair. *One listener, three songs, with the names in view.*
- **Looking for harm.** 150 songs of all formats, 120 of them picked by chance, were played with and without it, 25 or 30 seconds of each. In 85 of them it does something. No new click was found, and no note out of tune or late; one click was gone. The largest change in a band was 2.4 dB more between 600 and 2500 Hz, in `wind in the reeds` with its thin lead. A file can become up to 1.3 dB softer as a whole, for its peaks are higher and it is written as loud as those allow. The bass was mended after that, and the twelve songs that had changed most were measured again. The comparison calls a few places uneven between 4 and 9 kHz, 2 to 4 % of the time and up to 2.3 dB. That is the beating of the voices, high up where 10 cents are 25 to 50 beats a second: with copies 1 cent apart it is gone, and the overtones alone do not make it.
- **Together with the other switches.** With all of them on, nothing new was found in 42 songs. Where *Steady hiss* gives a loop new hiss, the copies have that too, as they had the old one.
- **Not built:** an oscillator an octave lower (*Bass* does that), longer endings (the composer often cut them on purpose), a chorus on the whole song (it does harm to chords), and copies that vanish in mono (hollow in headphones).

*Kept as a switch, off, because it changes what the composer heard.* It does nothing without Rebuilt synths.

**Each voice of a synth by itself** (`src/engine/many.rs`, `several` in `src/engine/tones.rs`, the switch "Stereo synths"). Many samples are of synths that play the same note with several oscillators, a little out of tune, and most are mono. *Rebuilt synths* plays the beating of those voices as it is in the sample: the same at every note, and in the middle. With this switch each voice of a note is played by itself, two or seven of them, each with its own pitch and place. That is what the synth did.

- **How they are recognized.** Taken apart, each overtone of such a sound gets louder and softer. Overtone 10 of two voices that are 10 cents apart does so ten times as fast as the first. So it is measured after how long each overtone is no longer like itself, and if that time gets shorter in step with its number, they are voices. From that time comes how far apart they are: 4.5 to 35 cents for seven. Two voices are together again after a while, and seven are not, which tells the one from the other. In 501 sounds that had been sorted before with another method, 108 of 159 with several voices are found, 16 of 158 with one (some of these do have two), 14 of 127 with hiss, and 1 of 57 chords. How far they are apart is the same as with the other method, a quarter more or less in half of them 7 %.
- **It is decided once,** from the sample as it is in the song (`many::several`), and the list and the player both go by that. *At first the player asked again of the sample with four times the points and more treble. Where it is a close call it got another answer, and played voices that the list said were not there.*
- **What one voice plays** is the colour of the sample as it changes, without the beating: how strong each overtone is, evened out over the time the voices need to meet. It is made once and read seven times.
- **Where they stand.** Left and right in turn, up to three quarters of the way out, and nothing to the sides below 120 Hz. The sides of a sample in mono were 20 to 60 dB softer than its middle, now they are 6 to 8 dB softer.
- **No two notes begin alike,** as with real oscillators. But the first moments of a note are the sample's own, for 20 to 120 ms, and the voices begin where their first overtones fit what is there.
- **What belongs to no voice stays in the middle:** breath, hiss, and what a tone does too fast for these voices. *Without it 22 sounds had 15 to 30 dB less between their overtones than their samples, and sounded too clean.*
- **The bottom stays the sample's own,** all of it below 80 Hz and nothing above 200 Hz. *Tried without:* down there the voices are so close that they swell and fade for seconds, and the lowest octave of a bass went up and down by 4 dB.
- **Edges.** The wave of an oscillator leaps once in each turn. In a low note one hears that as ticks. The first version had them in every sound, and in `wonders never cease` 193 of them were heard as clicks in 20 seconds. But three quarters of the samples have none: there was a chorus, a room, or more voices than seven. So it is measured how uneven the treble is within one turn, and the voices get as much of an edge as the sample has. After that there was none left.
- **They wander** by up to 0.4 cents, each by itself, and go on doing so from one note to the next. A jump into the middle of a long note counts that. *At first it did not, and the voices were 3 dB apart from what is heard without a jump; now they are more than 30 dB alike.*
- **New hiss** from *Steady hiss* lies over the note in the middle, once, for it is no voice. What *Full tails* adds to a stab that was cut off is played by each voice too, and falls as fast as that of the sample.
- **What it costs:** in the 19 songs where it is heard, *Rebuilt synths* took half as much processor time again, and in the worst twice as much (`when we rise`). 15 seconds of each were made one after the other on a busy computer, and the processor time was counted. *A first number said it cost nothing. It was taken in `in safe hands`, where no sound has several voices.* With every switch on, `antimatter` needs a third of a core instead of a sixth once it plays.
- **In whole songs.** In 28 songs, chosen for this work and not by chance, it does something in 19. In three it is far below what one hears, and in six it changes nothing. The sides grow by at most 2.3 dB, for a voice is only one of many. No new click was found in 20 seconds of each. The comparison tells of some strokes that stand out more, up to 14 dB in one band for a few thousandths of a second: the first moments of a note stay as sharp as they were while its voices move aside.
- **Switched off, it changes nothing.** The 28 songs were made with the version before and with this one, in Original, in Clean and in three kinds of Enhanced, and were the same to the last bit. One of them, `tranquility`, differs 147 dB below the music with *Rebuilt synths*, but does so from one time to the next with the version before as well.
- **A listener** played `antimatter` and others with it, and found it better. *One listener, who knew when it was on.*

*Kept as a switch, off, because it changes what the composer heard.* It does nothing without Rebuilt synths.

**Clicks where loops are joined** (`src/engine/restore.rs`). In 10 ProTracker songs, 6 of 48 loops of more than 1000 points had a jump of more than 4 times what is usual in that sample. The last 64 points of such a loop now turn into what comes before its beginning, as loud on the way as at both ends. Loops without a click are not touched, and neither are short ones, where what is sharp belongs to the tone. *Kept as a switch. A small gain, in few songs.*

The three together take 9-21 % more time to calculate, measured in two songs.

### Where the treble of Enhanced went

A listener found several songs by Clawz duller in Enhanced than in Clean. Eleven of them were measured, 24 seconds of each, at equal loudness and with every switch on. Four had lost 1 to 5 dB at 5 to 9 kHz or above. There were four causes, and three of them took treble from other songs as well:

- **Rebuilt synths** (`above` in `src/engine/tones.rs`). In 81 sounds of 24 other songs, half had lost more than 2.4 dB between 0.7 and 1 times the rate of the sample, and 39 had lost more than 1.5 dB just below its top. An overtone above the top takes its strength from two lower ones, as the square root of both multiplied. Where strong ones stand beside weak ones, as in a pulse wave or when two voices beat, that is less than they have on the average, and it adds up on the way. Now the new ones are as strong on the average as they should be. The uppermost fifth of the sample's own overtones was made anew as well, for a recorder may have dulled it, but also where it was stronger than the guess. Those now stay. And an overtone that turns at random from one row to the next lost up to 1.8 dB between the two; that is given back. After that the middle of the 81 is within 0.6 dB in the same bands, and 2 instead of 39 have lost more than 1.5 dB just below the top. No new clicks in eight songs. *Kept.* Tried on the way: to make what is only a guess as strong as it says, too. One sound in `live techno` then had 7 dB more at its top than the sample. So only what was heard is given back in full. That song has up to 13 dB more between 2.5 and 7 kHz than before for a moment, and still no voice of it has more than half a dB over its samples there.
- **Depth** (`src/engine/space.rs`). Air takes treble from what is far away. It was counted from the listener, so even the nearest voice was duller than its sample, and the whole song lost about 1 dB at 9 to 14 kHz. Now it is counted from where the voices sit on the average. Near and far differ as much as before. *Kept.*
- **Tape, Triode and Push-pull** (`AVERAGED` in `src/engine/stage.rs`). Against false tones, the curve is averaged from one point to the next, and that takes 1.3 dB at 16 kHz from everything, also from what is too soft to be bent. A small filter gives it back, to 0.2 dB. *Kept.* Recordings never lost it, for there only what the stage adds is used.
- **Less hiss** took the most in `cyberotica` and `out of control`, about 2 dB at 5 to 9 kHz. It could not tell the treble of a bright sound from hiss. It was left as it was, for it is off at first. That was wrong, see "The pads at the back" below.

The fixed lift above 9 kHz (`AIR` in `src/engine/modern.rs`) was there to make up for depth and the stages. With those mended it gave 2 to 4 dB too much at the top, so it is half of what it was.

A listener compared five songs before and after, with every switch on. `hibakusha2`, `out of control` and `live techno` were better, the first two clearly: more treble, and more open. `cyberotica` and `mr. smith` were as good, perhaps a little better. None was worse. *One listener, five songs, with the names in view.*

**The pads at the back** (1 January 2027). The same listener heard a soft synth in `contrast` by Clawz that was still dull. No measure of the whole song told, for the drums had got 3 to 4 dB more treble at the same time. So each voice was played by itself, with everything on that the listener had on. The pads in voices 6, 8 and 9 had 3 to 7 dB less than in Clean between 1 and 5 kHz. Turning off one thing at a time gave two causes:

- **Less hiss** (`src/engine/hiss.rs`). It took for hiss whatever does not stand out of its neighbours. But in a chord of a synthesizer with its voices a little out of tune, the upper overtones lie as close as hiss does. Three things are different now:
  - *The hiss of a recording is about as strong everywhere.* So nothing counts as hiss that is stronger than where there is least of it, in the lowest tenth of all frequencies.
  - *What goes as hiss comes back as tone.* Around each frequency the sound is turned up again by what it lost, up to 3 dB. Where there is nothing but hiss, that is hiss again, and nothing happens.
  - *What is made up for stays near.* It was half an octave to each side before, and now it is a semitone. Otherwise a strong tone at the bottom hid what was lost at the top.

  In 618 long loops, every ninth of a list of the sounds that play most, 57 % had lost more than 1.5 dB in some third of an octave within 45 dB of the sound. Now 8 % do. It costs something: between the tones of the upper octaves the hiss goes down by 2 dB in the middle loop, where it was 5. Click-free loops with hiss put on got 4 dB closer to the clean ones in the treble before, and 1 to 2 dB now. *Kept: bright and a little hissy is better than clean and dull.*
- **Rebuilt synths** (`note` in `src/engine/instead.rs`). A softer note was made darker, as on a real synthesizer, and how soft it is was told from how it begins. Many pads begin with nothing and grow. They were played as the softest stroke from beginning to end, and lost 1 to 3 dB. Now no note is darker than the sample, and only strong and low ones are brighter. A note that is both soft and low is as the sample. At first the softness had no say at all any more, and such notes came out brighter than the sample and thinner at the bottom. *Kept.*

With both mended, voice 8 is 2 dB stronger at 500 to 1000 Hz and 4.3 dB from there to 2 kHz than before, and within 1.3 dB of Clean. *Tests:* `voices_a_little_out_of_tune_are_no_hiss`, `a_pad_keeps_its_treble_with_everything_on`.

*Measured afterwards:* each voice of 26 other songs, 14 seconds of each, against the build before. The chords in "ascent of the cloud eagle" and "starlight symphony" have 1 to 2 dB less below 1 kHz and 1.5 to 3 dB more above. They had been darker than their samples, and now they are within about 1 dB of them. One soft voice in "12th warrior", 21 dB below the song, has 1 dB less at 7 to 9 kHz. No other voice lost anything that Clean has. Original, Clean and Enhanced as it comes are the same bit for bit in 24 songs, and in none of these does Less hiss add anything that is not there without it.

*Tried on the way:* to let low notes of a rebuilt bass keep all of their first overtone. It gave 0.1 dB, for what is missing there is missing in time and not in colour. Dropped.

**Why it was not found before.** Each switch had been measured by itself, whole songs with all of them, and single voices without room, depth and output stage. Nobody had measured a single voice as it is listened to. `tools/compare/each_voice.py` does that now, and [AGENTS.md](../AGENTS.md) tells when.

**Voice by voice once more** (2 January 2027). The listener went on through `contrast` and `dazzling visions` with one voice alone. All of them were within 2 dB in every band by then, and two did not sound right. A third song had a fault that no measure had been asked about.

- **A bass without its edge.** Voice 9 of `contrast` had its treble back, but it sounded soft and far away. A bass has an edge in each turn, where all its overtones meet. The new ones above the top of the sample were as strong as they should be and met nowhere near that place. `one_voice.py` measures that now: how much of a band comes in strokes, once in each turn. The overtones above the top are taken from the highest octave that the sample has, as it is in each turn, so that they meet where those do.
- **And then it ticked.** In basses with two voices that drift past each other fast, a few turns became much sharper than the others. To tell from the numbers which ones will tick did not work. So the note is made, each turn is held against the same turn of the sample, and a sound that has one more than 1.5 dB sharper is played as before. The limit lies between two kinds that were measured: basses that are as they should be come to 1.2 dB, and those that ticked to 2 and more. It was 1.0 for an hour, and good basses lost their edge again. *Not solved:* basses with two voices 1 to 3 % out of tune still fall back to the old way.
- **Glass that became a small radio.** Voice 1 of `dazzling visions` has four tones far apart. The synthesizer took it for a sound with all overtones, some of them weak, and filled the gaps 18 dB too strong. Now it looks at which of the even and which of the odd ones are there at all.
- **Two that did the same work.** Steady hiss laid the treble of a sound over a note that had made its own already. Now it knows whether a synthesizer plays.
- **What is left in voice 1, and why.** Notes lower than the sample are 2 to 3 dB stronger than in Clean, and higher ones 2 dB softer. A synthesizer keeps its own time at every pitch, and the sample does not: played lower it also begins slower, and these notes are short. That is meant. Fuller synths adds 1 to 2 dB, for its voices beat against each other.
- **How it was missed.** Every measure asked how strong a band is. None asked where in the turn it is, or whether there is too much of it between the tones. And a new measure was wrong twice before it was tried on sounds with a known answer. So the measures have a `--prove` now, and it is the first thing that `tools/compare/gate.py` runs.

**Every rebuilt sound against its sample** (2 January 2027). All of these faults were in single sounds. So each sound that Rebuilt synths plays in the first minute of 124 songs was held against its sample, at the pitch and strength it has most often. The songs were drawn by lot from 19 folders: 44 MOD, 34 XM, 22 IT, 14 S3M and 10 in formats with synthesizers of their own, never more than two by one musician in one format. 96 of them have such sounds, 410 in all.

| dB against the sample, from the bass to its top | 0.004-0.02 | -0.05 | -0.1 | -0.18 | -0.3 | -0.42 | -0.5 |
|---|---|---|---|---|---|---|---|
| The middle sound | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 |
| The lowest 5 % | -1.5 | -0.3 | -0.3 | -0.4 | -0.9 | -1.0 | -1.3 |
| The highest 5 % | +0.4 | +0.5 | +0.3 | +0.3 | +0.3 | +0.6 | +3.7 |

The numbers at the top are cycles for each point of the sample, so 0.5 is where it ends.

- **Those that seemed to lose most were looked at one by one.** In `war14`, `groove du monde` and `synthesized samurai` the sample clicks where its loop is joined, and a click is in all bands. The note has none. In the middle of all moments, which no click changes, they are within about 1 dB. In the others what is less lies 40 dB and more below the sound.
- **Those that are stronger just below the top** have more in the last quarter of an octave, where the recorder had already dulled the sample. That is meant.
- **Short sounds without a loop ring out for a third of a second,** as when a key is let go, and that is counted here. *Not solved:* the sample of one sound in `lightforce` ends in the middle of a second note, and that note rings as well.
- *How:* `what_a_synthesizer_does_to_the_bands` with `SONGS`. HOW tells where in a sound the difference is, and with `DUMP` both can be looked at.

*Tests:* `nothing_spoils_what_a_synthesizer_plays` has two basses, a glass and a pad with everything on together with everything else, `no_turn_is_far_sharper_than_those_around_it`.

### How much each enhancement changes

The list in the program shows this with one to three steps. 41 songs were picked by chance from a collection of 598 in seven formats,
and five seconds of each were played with nothing on, and then with one enhancement at a time. The numbers say how many decibels each
of 26 bands from 45 Hz to 14 kHz moved on average, moment by moment and for each ear. What lies more than 45 dB below the loudest band
in that moment does not count.

| Enhancement | On average | Most in one song | Songs where it moves more than 0.1 dB | Steps |
|---|---|---|---|---|
| Balance | 0.71 dB | 1.91 dB | 100 % | 3 |
| Fixed places | 0.62 dB | 1.33 dB | 100 % | 3 |
| Early reflections | 0.35 dB | 0.55 dB | 100 % | 2 |
| Varied hits | 0.29 dB | 0.81 dB | 78 % | 2 |
| Less hiss | 0.13 dB | 1.56 dB | 31 % | 1 |
| Ringing drums | 0.05 dB | 0.90 dB | 14 % | 1 |
| Distant echoes | 0.03 dB | 0.17 dB | 14 % | 1 |
| Full tails | 0.02 dB | 0.26 dB | 4 % | 1 |
| Movement | 0.00 dB | 0.05 dB | 0 % | 1 |
| Click-free loops | 0.00 dB | 0.02 dB | 0 % | 1 |
| Rebuilt synths (23 other songs) | 0.8 dB | 3 dB | 70 % | 3 |
| Fuller synths, against Rebuilt synths alone (120 other songs, 25 seconds) | 0.22 dB | 1.37 dB | 43 % | 2 |

Three steps are for more than 0.5 dB on average, two for more than 0.2.
New treble is for recordings alone. Three songs were cut off at 11 and at 16 kHz as MP3 does, and measured with 26 bands up to 20 kHz:
0.72 dB and 0.22 dB, so 0.47 on average and two steps.

- **It is not a judgement.** A click that is gone hardly moves an average, and still one hears it at once. Five seconds are also short for what happens now and then.
- **Three of them do nothing in most songs:** no loop clicks, no note stands still, or no drum was cut short. That is as it should be.

### Whether one spoils another

Two enhancements that are fine by themselves could still harm the sound together. So 214 pairs were measured in six songs, in five
bands: each alone, both at once, and the difference from the sum of the two.

- **No pair took what neither takes alone.** Three of the 214 were more than 1 dB from the sum. The largest was 1.4 dB: Full tails and Rebuilt synths in one song, where the one took back what the other changed. That was a fault, and is mended: see *Tails for hits that were cut short*.
- **Less hiss and Rebuilt synths do not touch each other.** A sample that a synthesizer plays from its own numbers is no longer cleaned first. Nobody heard that, and it only cost time.
- **What it rests on:** fourteen things, twelve enhancements with Punch and Tape, make 91 kinds of pairs, and 72 of them came up in the six songs. Balance, Fixed places and Distant echoes were not measured in pairs, and three or more at once were measured only as all of them together. Bands do not show clicks.
- **A test keeps it so**, in two songs of our own (`no_two_of_them_take_what_neither_takes_alone`).

### Which of them have something to do

The list also says whether an enhancement does anything in the song that plays (`src/engine/work.rs`). The notes are gone through
once without making any sound, and each part is asked the same question that it asks itself when it plays: does this note stand still
long enough, does this loop click, was this drum cut short.

- **Held against what comes out.** 31 test songs and 18 real ones were played with one enhancement at a time and with none, and the two were subtracted. Where the list says that something works, there is a difference. Where it says that there is nothing to do, there was none, or one more than 38 dB below the song, which nobody hears. A test does this with eight songs.
- **How often.** In 83 % of 124 songs a synthesizer can play at least one sample, and in a third of them at least half of what is heard.
- **Found on the way:** Varied hits does nothing in AHX, because its notes never begin anew in the way it waits for. That could be better.

## 6. Playing and export

- **Two sounds at the same time** (A/B, `src/live.rs`). To change the sound, the player makes the new one from the place where the song is, which takes a tenth of a second or more, and one forgets quickly what one just heard. With A/B two workers make one sound each, both as far ahead as usual. Going over only decides which one is heard, with 25 ms in which one turns into the other. *Tested with a sound card of our own: back and forth six times, each sound is what it would have been alone, to the last digit for the one that began the song, and there is no gap. If the computer falls behind, the sound that is not heard is given up first, before anything gets simpler.*
- **One song over the end of the one before** (crossfade, `Live::follow` in `src/live.rs`). The thread that makes the other sound for A/B makes the beginning of the next song while the first one still plays: as much as sounds together with the first one and a second more, but only while the first one has enough ahead. With one second alone, a busy computer had two songs to make at once and got holes. When the time comes, the first thread makes only the end, as fast as it can, and the other mixes the two with a sine and a cosine, so that they are as strong together as each is alone. Each song has its loudness already. The limiter comes after the mix, for two loud songs at once went over the top when each had one of its own. Whatever is asked for before the new song is heard, such as another place or another sound, belongs to the old one, and that goes on alone. The next song is left out if there is no time for two. At first that was decided too early: many songs have samples to prepare, which takes longer than playing them, so 4 of 15 were called too much though they are not. Now one that seems too slow gets four seconds of its music to show it.
- **At least 44.1 kHz.** The program uses the sound card's own rate and asks for a better one if it is too low. It warns if that does not work.
- **It follows the output.** When Windows begins to send its sound somewhere else, as when a headset is connected, the song goes on there after a second or so. The program used to stay where it began. On Linux the sound server does this by itself.
- **Enough digits.** The whole engine was built once more with 64-bit numbers everywhere, and the two were subtracted. Original was already within −149 dB of full scale in every format, which is where a 24-bit file rounds by itself. Enhanced was not: −74 dB with the room, where the place in the echoes was counted in 32 bits, and −102 dB in deep tones, from the instrument body and the filters. Those now count in 64 bits where it matters, and Enhanced is within −141 to −156 dB. Samples and echoes are still kept in 32 bits, which is enough. *Kept. None of it could be expected to be heard, since the worst of it was a room that moved a little differently.*
- **16 bits for whoever wants smaller files** (`shorten` in `src/file.rs`). Rounded alone, a tone of 1.2 steps gets a third overtone of more than a tenth of a step. Two throws of a die added first (TPDF) leave less than a fiftieth, and an even hiss 96 dB below full scale. Silence stays silent, and a recording of 16 bits stays number for number.
- **96 kHz.** The levels below 20 kHz are practically the same at 48 and 96 kHz. Choose it only if the file is to be worked on further.
- **Our own FLAC encoder** (`src/flac.rs`). FLAC writes how far each number lies from a prediction, and has two ways to do so: one for differences that need up to about 14 bits, and a newer one for larger ones. The library we used (flacenc 0.5) only knows the first. Loud sound in 24 bits needs the second, and without it 27 seconds took 11.5 MB as FLAC and 7.8 MB as WAV. Nothing was wrong with the sound. Now a block is written in whichever of the two is shorter, or as it is when neither helps, so that a FLAC can never be larger than the WAV by more than its headers.

  | Size, against WAV | Before | Now | libFLAC 5 (its usual) | libFLAC 8 (its highest) |
  |---|---|---|---|---|
  | 24 files at 48 kHz, 24 bits | 96.3 % | 71.0 % | 72.1 % | 71.5 % |
  | 4 songs at 96 kHz, 24 bits | 76.8 % | 55.8 % | 58.8 % | 56.8 % |
  | 2 files with 16 bits of sound in 24 | 88.6 % | 38.9 % | 39.5 % | 39.1 % |

  - **What it takes.** All processors work at once, so it takes a third of the time it did: 1.9 s against 5.8 for 168 s of sound at 48 kHz, and 2.9 s against 8.4 for 120 s at 96 kHz, on a computer that was busy with other things.
  - **What helped.** How long a prediction should be is chosen by what it really leaves after its numbers have been rounded, and not by what it would leave without. At 96 kHz that saves 1.2 %, more than trying the six best guesses did. Up to 48 kHz a prediction has 12 numbers at most, which is what simple players are asked to manage. Above that it has up to 32, and they save 0.6 % against 16. Looking at each half of a block as well as the whole saves 0.2-0.6 %. More shapes than that gave 0.1 % at most.
  - **Every number comes back.** libFLAC (through libsndfile) reads 36 files number for number. In the tests Symphonia and claxon do the same with silence, noise at full strength, tones, clicks and lengths from 1 frame up, in 16 and 24 bits.
  - **Other libraries.** The fix is in flacenc's source, but not in a version that has been released. flac-codec (Rust) can do it and libflac-sys (C) is libFLAC itself; neither was tried, since they would be new libraries, and the second needs a C compiler and cmake. *Kept. flacenc and eight libraries that only it used are gone.*
- **Changing song.** Loudness and tone are measured in 8 parts at once, so it takes 0.1-0.7 s instead of 0.4-2 s, and it happens outside the window's own thread. The next song is made ready while the current one plays. The longest standstill in the window was measured to be 20-60 ms.
- **Drawing the window.** It was drawn ten times a second in a pause and 60 times while music plays, everything anew each time. Most of the work was for things that nobody sees change.

  | What the window takes, on a laptop with 4 cores | Before | Now |
  |---|---|---|
  | One picture, 4 voices and a list of 10,000 songs | 10.0-13.1 ms | 5.4-6.1 ms |
  | One picture, 8 voices | 9.2 ms | 5.4 ms |
  | 4 voices again, with all processors busy | 11.6-13.6 ms | 7.8-9.9 ms |
  | 16 voices, with all processors busy | 19.1-21.4 ms | 9.9-10.1 ms |
  | In a pause | 8.6 % of a core | 0.6 % |

  *These numbers rest on two or three runs each, old and new in turn, and one for the 8 voices. Other programs were running each time, for the computer was never quiet. On a quiet one both should be lower.*

  - **In a pause** it is drawn when something happens. (What is left in the table is one picture a second, which only the test asks for.) That is the mouse, a key, a message that goes away, news from a thread (`src/gui/rest.rs`). Meters fall first, and that takes up to half a minute.
  - **Memory was the largest part.** For each picture egui asks for pieces of 16 KB to 2 MB and gives them back. Windows takes them away and clears them when they are asked for a moment later. To make the line of one voice took 76 µs with that and 15 without. Now a few of them are kept until the next picture (`src/gui/shelf.rs`, Windows only, 25 MB at most). The other heap that Windows has was faster with small pieces and slower with those above 500 KB. *Dropped.*
  - **What stands still** is kept as finished triangles (`src/gui/still.rs`). *Test:* 120 pictures have the same corners with and without.
  - **Waves** have as many points as there are samples. Those that lie within 0.03 pixels of the line between their neighbours are left out (`src/gui/line.rs`).
  - **The spectrum** has a transform of its own in 32 bits, 8192 points in 0.08 ms. That is enough for a picture, and the sound keeps the exact one.
  - *How it was compared:* the same sound in both versions, 120 pictures, four songs with 4 to 16 voices. At most 154 of 2.4 million pixels differ by more than 5 %, all of them at the edge of a wave.
- **AVX2** (`src/wide.rs`). The processor can work on 8 numbers at a time if it has AVX2, otherwise 4. The program asks it and chooses by itself. Reading samples is 1.2-1.5 times faster, whole songs 8-20 %, and the sound is the same to the last bit. 16 and 32 numbers at a time were slower, and the loop for recordings gained nothing, so it does without. *Kept.*
- **Half the work, the same sound,** on 30 December 2026. A sampling profiler told where the time goes, and each place was made quicker without changing the sound.

  | 9 songs in 5 formats, each the quickest of a few tries | Enhanced | Rebuilt and Fuller synths | Best live |
  |---|---|---|---|
  | Until the song is ready, by the clock | 2.1 -> 1.1 s | 3.3 -> 1.6 s | not measured |
  | The same, work for all cores together | 62 % | 58 % | 58 % |
  | Work while it plays | 48 % | 46 % | 51 % |

  - **Almost zero, again.** Numbers below 1e-38 take the processor many times as long. They came each time a voice died away, in what makes it wide and in the air between it and the listener. With 32 voices that was a third of the work. What is below −400 dB is zero now (`settle`).
  - **256 points at a time** (`src/engine/past.rs`). A voice did everything for one point and then for the next. Now each part does 256 before the next one has its turn, so several can be worked out at once. That saved another 17-26 % in Enhanced.
  - **Fourier transforms** do two passes at a time with AVX2, and are three times as fast. Restoring samples needs thousands of them before a song begins.
  - **All overtones at once** (`Finder` in `src/engine/tones.rs`). To rebuild a synth, each overtone was looked for by itself. Bluestein's method finds all in one go, also when a turn is no whole number of points. It rounds differently, but less.
  - **Small things that were done for every point:** divisions to find a place in a delay, logarithms to pick a filter that was the same as before, and fades that had ended long ago. In the restoring it was powers and sorting, over and over.
  - **The notes are gone through while the loudness is measured,** and not after it. That was about half of the wait: 0.1 to 1.7 s in 30 songs.
  - **Is it the same?** 46 songs in 7 formats were rendered with the build before and the one after, in 10 to 12 ways each: the three modes, best and max, headphones, all four output stages, presets, and the switches on and off. Of 479 pairs 433 had nothing to do with Rebuilt synths, and all of those are the same bit for bit. So are two recordings in 5 ways. Of the 46 pairs with Rebuilt and Fuller synths 35 differ, by −132 dB at most: one or two steps of a 24-bit file. *Tests:* each quicker way is held against the plain one, such as `a_transform_is_the_same_on_every_processor_and_right` and `all_overtones_at_once_are_those_found_one_by_one`.
  - **Dropped:** optimising across all libraries at once (`lto`) gave between −2 and +1 %. Building the whole program for AVX2 gave another 3-19 %, but then it would not start on older processors. Reading samples straight from where they lie, without a window of their own, gave nothing.
  - **The window** took 0.2-0.25 of a core and the sound 0.25-0.3. The spectrum worked out the same 8192 cosines a hundred times a second, and keeps them now. A minimised window needs nothing: the driver lets it draw only 16 times a second already. A window in sight draws more often and takes more. That was not measured, for the tests run where nobody sees them, at 18 pictures a second.
  - Processor: Intel i7-1185G7, 4 cores. All builds from the same compiler, and nothing else heavy was running. *Kept.*
- **Best live.** Works internally at about 384 kHz. Under load that gave gaps live. Now 3 seconds are worked out ahead, and the test gave no gaps.
- **A busy computer.** With other programs wanting all of the processor, the sound broke up, although a song with 12 voices takes only a quarter of one core. A test on half of the processor, with twice as many threads in the way as it has room for, played 5.7 of 20 seconds. There were two reasons, and neither was the arithmetic. Enhanced shares many voices among threads, and made new ones for every tick; each had to get in line behind everything else before it could begin, and all waited for the last. And the thread that feeds the sound card was meant to go before all others, but the library (cpal 0.15) tells Windows the wrong thread. Now six threads stay, go before ordinary work, and take from the same line as the one that waits for them, so nobody waits for a thread that is late. The same test plays 20.0 of 20 seconds without a gap, and the sound is the same to the last bit.
- **A busy computer with Linux.** There an ordinary program cannot go before others, so the above does nothing. An export from the window therefore steps back (`nice` 10) for what is playing. Recorded from PipeWire on a virtual machine with 8 processors, playing beside its own export had no holes in 4 recordings of 10 seconds, stepping back or not. With four more programs wanting all of the processor, the version that did not step back broke up for a second in 1 of 3 recordings, and with the step back 1 of 4 had a hole of 21 ms. That is too few to say how much it helps. *Kept.*
- **More for the sound card to go on, on Linux.** 171 ms instead of 100 looked good at first, but beside the same load it was no better: one of 6 recordings had a hole of 0.4 s. It answers later when you press a key, and the pictures move less often. *Dropped.*
- **Measure on a complete system.** The first recordings on Linux had many holes, and none of it was ours. The test system had no `rtkit`, which gives PipeWire's own thread its priority and comes with every ordinary desktop. With the priority in place the holes were gone, in the old version too.
- **When that is not enough.** Each time the sound comes near to running out, twice as much is worked out ahead from then on, up to 10 seconds. If the song still takes longer than it lasts, Enhanced works at the rate that comes out instead of twice that, and goes back when there is time again: after 15 seconds at the earliest, and twice as long each time that fails. A single stop does not count as being slow. Original and Clean stay as they are, and so do files: they are made in the quality asked for, however busy the computer is. A setting turns this off, for whoever would rather have the full quality and a gap now and then. *Test:* `the_quality_stays_if_somebody_wants_it_to`. Either way the display tells of each gap (`src/gui/gaps.rs`), and whether the song takes too long to calculate or something else was in the way. *Test:* `a_gap_is_always_told`.

- **What a song is made of** (`src/engine/sounds.rs`), for the display and the filter. The notes are gone through without making any sound, each tune by itself.
  - *How high the samples sound* is where 98 % of the sound lies below, when an octave higher counts for twice as much, at the pitch they are played at in this song. Measuring down from the strongest band instead gave 20 kHz for nearly all of 37 songs, for there is always a little hiss. How fast samples are read would be easier to say, but 85 kHz tells a listener nothing.
  - *How much of a chiptune it is.* The size of the file does not tell, for many synthesizer songs are small and sound like nothing a chip could do. So it is what one hears that counts: how much of the time is filled by waveforms that go round as a tone, whether a synthesizer or a very short sample makes them, with drums and other sounds that are over by themselves counted half. A synthesizer can do more than a chip, so there it takes fast arpeggios too. Of 620 songs 81 were chiptunes, 54 had some of it and the others none; few were near the bounds. *It is a guess about a style, and will be wrong now and then.*

## 7. Recordings

A recording is a finished mix. The voices cannot be separated again without large AI models, so everything happens to the sum.

**Converting the sample rate** (`src/engine/recording.rs`). An exact ratio, 512 points per number and a Kaiser window. At the recording's own rate nothing is changed, bit for bit. *Kept.*

**Enhanced** (`src/engine/polish.rs`). The order is new treble, hits, output stage, bass, tonal balance and room. The output stage works at a higher rate, and only what it adds is put on top of the untouched recording. That way it costs no clarity. The effect is about half as strong as on tracker music, because a recording has already been finished by somebody. How hard the stage is driven follows the highest peak of the recording, so that quiet music with a few loud places keeps them. *Kept, needs listening.*

**Headphones.** The speakers are placed 30 degrees out to each side. The difference between the ears is kept, but the colour that a model of the head gives to what is in the middle is almost removed. *Kept, needs listening.*

**New treble** (`src/engine/crown.rs`). An MP3 at 64 kbit/s stops at 11 kHz, at 112 kbit/s at 15-16 kHz. The program finds the edge, moves the topmost piece up above it in time with the music, and lets it fall as steeply as the recording itself falls.

| Error from moment to moment, dB | Without | With | Average strength |
|---|---|---|---|
| MP3 112 kbit/s, three songs | 35-42 | 5-14 | −15 to −1 |
| OGG at the lowest quality, three songs | 35-42 | 4-13 | −11 to +2 |
| 22 kHz recording, three songs | 38-45 | 5-12 | −9 to +1 |
| MP3 64 kbit/s, three songs | 30-44 | 15-33 | −11 to 0 |

- **The first version was too strong**, by 2 dB on average and up to 9 dB, and a dark song got a top that had never been there. Now the fall follows the steepest end and the recording as a whole, the edge must agree with where an encoder or a sample rate cuts, and the result is 2 dB weaker than the guess. Too little treble is better than too much.
- **Single tones are not moved up.** Moved by a fixed number of Hz, they fit with nothing and sound false. So what sticks up above its neighbours is held down.
- **Hiss in pauses** at first got a top as strong as the one the music gets. Now it follows the fall of the whole recording.
- **A high tone is not an edge.** A whistle at 15.7 kHz, as from an old television, was taken for an area that had been cut off.
- **MP3 at 64 kbit/s is the hardest.** The encoder already switches on and off below the edge, and those holes come along upwards.
- **The right answer is our own songs**, played in Clean. Real records have not been measured.

**Equal loudness.** The effect of each knob on the loudness has been measured on recordings of five songs and taken off (`tools/src/bin/level_recorded.rs`). After that the difference is at most about 0.3 dB. *Kept.*

**Errors in files that we have found**

Four independent agents reviewed the code, and four others tried to disprove what they found. All 32 findings held and have been corrected. The most important ones each have a test:

- **MP3 without a length.** Without a Xing field the length is a guess, and the library cut according to the guess. Now all pieces are always counted.
- **FLAC from ourselves.** The library we then wrote FLAC with counted the short last block as the smallest block. A player then expects blocks of varying size. Now we write it correctly, and old files are corrected when they are read.
- **WAV with the wrong length.** A recording that was interrupted says that it is shorter than it is, or empty. It was refused; now it is played to the end of the file. The error appeared when a test of damaged files was to prove that its own file could be played.
- **Endless seeking.** A single wrong number in a FLAC file's seek table made the library seek for ever. We hide the table; seeking is just as fast without it. The same happened in an OGG with two audio tracks.
- **OGG made of several recordings**, as from internet radio, was only played to the end of the first one, and one picked up in the middle of a broadcast began with a silence as long as the broadcast had already lasted.
- **MP3 made of several MP3s.** A seek landed 26 ms wrong for each join.
- **The length of a FLAC.** A damaged file could claim to last for days. Now the last piece must be found, otherwise the pieces are counted.
- **Almost zero.** Long silence made the numbers in the reverb so small that the processor became about 30 times slower. Now they become zero.
- **Export in Original** is now the recording itself, bit for bit, and can be saved at its own sample rate.
- **ADPCM in WAV.** The library rounds differently from libsndfile: −35 to −38 dB at the worst number, and that is below the format's own noise. Seeks landed wrong, so it is read from the beginning instead.

**Not tried yet:** restoring peaks that have been clipped on loudly mastered records.

## 8. Is the playback right?

Original should sound as the song does on an Amiga. Everything else builds on top of it. The right answer is the original players, running as machine code in UADE, which imitates an Amiga. It has not been measured on a real machine.

**Result**

| What | AHX | Art of Noise | MusicLine | Future Composer |
|---|---|---|---|---|
| Pitch and volume, tick by tick | 100 % the same | 100 % and 98-100 % | 100 % the same | 100 % the same |
| The sound, 40 random songs of each kind, median difference | −56 dB | −56 dB | −60 dB | −58 dB |
| Voices with a difference below −35 dB | 87 % | 95 % | 99 % | 95 % |
| 8 voices, the numbers of the mixer | | 94-100 % of the pieces the same | about 99 % of all samples the same | |

For Future Composer it is 24 random songs and 7 that were chosen because they use rare commands. TFMX was measured in another way and has its own section below.

The voices above −35 dB were looked at one by one. A single one was an error (the odd addresses below) and has been corrected. The rest are noise at the chip's speed limit, or songs with 100 ticks a second, where a tick is shorter than the measurement.

**What it took**

- **The chip fetches two bytes per scan line.** Notes that play their sample at more than about 28 kHz therefore get repeated bytes instead of becoming faster. We imitate that.
- **The next piece of sound is decided when the last word of the current one begins.** A loop that is changed late only comes in the next time round.
- **Odd addresses.** Art of Noise packs its sounds with no space between them, and the chip can only begin at even addresses. In 69 of 178 songs some sounds therefore begin one byte too early. Original does the same; Clean and Enhanced play the sound as it was drawn.
- **Pauses that are too short are not seen.** To start a note, the player switches the voice off, waits ten scan lines and switches it on again. The chip only looks between two pairs of bytes, and on low notes a pair takes longer than the pause. Then nothing starts over: the old sound finishes its round and glides into the new one. That happens all the time in Future Composer and makes low notes gentler. In the song "greedy" the worst places went from −21 to −55 dB when we included it. Clean and Enhanced start the note where the composer put it.
- **A voice that is switched off** stays at its last number and can still be turned up and down. That gives small clicks, which belong to Original.
- **Sounds that run past their end** go on into the next sound in memory.
- **8 voices** were mixed in software with coarse steps. Original uses the same mixers, calculation for calculation.
- **The filters:** the fixed one in the A500, the almost inaudible one in the A1200, and the one that follows the LED, which the songs themselves switch on and off.
- **The number of voices belongs to the tune, not the song.** 8 MusicLine songs have tunes of both kinds.

**Errors that only real songs found**

All 3,112 songs in the five formats were fetched from Modland and played to the end. The first time, with AHX, Art of Noise and MusicLine:

- 35 AHX songs made the program crash. They ask for a square wave wider than the table, and we believed that the real player then reads on into the table next to it. It does not, see below.
- 178 songs never ended, because they jump back into the middle of themselves. Now the program detects it.
- 2 damaged MusicLine files were refused. Now they play.

Each of these has its own test, and besides, thousands of damaged songs are played in all three kinds of sound every time the tests run. In the window, an unknown error can at most stop one song.

**AHX: nine places where AHX itself does something else**

Our AHX is translated from ahx2play. Real songs agreed 100 %, but our own random songs with all the commands agreed only 40-96 %. The machine code of AHX 2.3d-sp3 showed that the errors are in ahx2play too:

- **A new instrument** clears the speed of slides in the track. Here the speed in the instrument's own list was cleared, so that a later slide got going where it should have stood still.
- **Cutting a note after 0 ticks** does nothing. Here it was cut at once.
- **An instrument that does not exist** clears only a little, and the old one plays on. A volume below zero then becomes full strength, because the 68000 multiplies without a sign.
- **The hundreds in a jump** to a position above 99 were in the wrong place.

Those four showed up in pitch and volume. Reading through the code found five more, which can only be heard in the waveform itself:

- **A square that is far too wide** (0x80) becomes the narrowest. AHX counts in 16 bits, and here it was counted in 8 with a sign. We had even built a special waveform for the error.
- **A filter command of 0x80 or more in the track** is saved for the instrument's list. Here it took effect at once, as the strongest filter.
- **A saved filter** is heard as soon as the list uses it. Here something else first had to renew the waveform.
- **The limits of the square's width** are swapped according to sign.
- **Noise** always begins at an even address.

So the waveform is now compared too, tick by tick, wherever the chip's loop has got to. The song `waves.ahx` is made for the five: before the correction 40 of 580 ticks were wrong, now none.

After that, 13 real songs, our own 6 and 24 random ones agree 100 % in pitch and volume. The waveform agrees in 12 real songs and our own, except for a few ticks in songs with 100 ticks a second or more, where AHX is still copying the wave while it plays, and at the chip's speed limit (period 113), where it is chance which bytes are repeated. One place is kept out of this, because it depends on what happens to be in memory: if one jumps past the end of the song or the list, AHX plays whatever is there. The same happens if a voice has the empty track 0 in the line where another voice jumps: the jump is then read 64 kB too far ahead. That cannot be imitated, and we jump correctly.

**Future Composer: read directly in the machine code**

There is no source code for the players, only translations by others. So we wrote a small program that makes the Amiga's machine code readable, and worked from that. The first 30 of 31 songs agreed 100 % at the first attempt. What is otherwise easily missed:

- 1.3 and 1.4 are not the same player. Slides go twice as fast in 1.3, the lowest note is different, only 1.4 can end a pattern early, and pauses in the volume list are counted differently.
- The speed is read for every fourth pattern that begins. If the voices have got out of step, it is read in the wrong place, and so it should be.
- Notes above the table in 1.3 read on into the list of sounds. A number in there is an address and depends on where in memory the song was. There we follow UADE.

**TFMX: the chip worked out clock by clock**

In TFMX every sound is a small program that can wait for the chip, move a loop at every tick and write waveforms itself. It is not enough to know what happens in a tick; one must know when. So here Original runs on a model of the sound chip that counts in single clocks, and the player is written from the machine code of the three versions.

| What | Result |
|---|---|
| Pitch and volume, 39 real songs and 9 of our own with all the commands | 100 % the same in 29 songs, at least 99.9 % in the rest |
| The sound in the ticks where a note begins on the same scan line | −90 dB, that is, the same |
| The rest | The note begins one scan line (64 µs) earlier or later. That cannot be heard |

The line depends on how fast the processor is. The player waits for the beam to change line, and when it begins to wait right around a change, a few clocks decide which line it will be. Measured on whole voices that gives −10 to −30 dB, even though the sound is the same.

- **Where the speed comes from.** A tick is 5 × (the number in the timer + 1) clocks, and the timer can be changed in the middle of the song.
- **7 voices.** Three voices are the chip's own, and four are mixed together into the chip's last voice at 24 kHz. The mixer also sets the speed: a tick lasts as long as a piece of sound lasts. The four voices are heard two ticks later than the others, in all modes. Clean and Enhanced play them without the mixer.
- **Sounds that begin without a pitch.** In "danger freak" one voice was off by a single word. It begins before it has been given a pitch, and the chip then uses the one that was there.
- **The emulator is not an Amiga.** The chip looks up what to go on with when it fetches the last word of a sound. The emulated one only does so at the next word. In the mixer with 7 voices it therefore loses the race in about 5 % of all pieces and repeats the old one. Original follows the real chip. For the comparison ours can do as the emulated one does, and then they agree.

Found on the way:

- Two songs by Erno have no end to their only tune and were refused. Now they play.
- A track that is to continue a pattern it has never been given plays, on an Amiga, whatever is first in memory. With us it is silent. No real song does this.
- Five tunes never ended. Two jump back several thousand times, and in three each track goes round by itself, each with its own length, so that hours pass before they meet. Now the tune counts as heard when all tracks have been round, though after two minutes at the earliest.
- Clean was slower than the music in one song, `apidya (level 3)`. Its sounds change shape at every tick, and for each shape jumps were looked for at every single place. Shapes that are only there for a moment may now jump in one place: where the end meets the beginning. On a sawtooth with one overtone the result is just as exact, and 20 seconds take 2 seconds instead of 34.
- `mdat.hanse-ascon` contains no sounds and cannot be played by anybody.
- TFMX for the Atari ST has a different sound chip and is not included.
- **Games that had a player of their own.** Such differences are listed by [libtfmxaudiodecoder](https://github.com/mschwendt/libtfmxaudiodecoder), and its list was held against ours on 28 December 2026. Three songs were wrong here, because UADE has only one player for all of them. In `softwaremanager-titel2` three tracks were silent, and in `bifi2-ongame` one: the file says that the composer had turned them off, and the games did not look. In `x-out (loader)` the vibrato was a fifth of what it should be. *Tests:* `tracks_are_silent_only_where_they_were`, `an_old_song_may_have_its_tables_elsewhere`. Not followed, since we cannot check them: Danger Freak leaves out the detuning of 13 notes, and in Turrican II the volume and pitch move before the sounds in each tick and not after.

**ProTracker: the right answer makes mistakes too**

ProTracker runs on the same model of the chip as TFMX. Ten well-known songs and five of our own with all the commands were held against the player in UADE:

| What | Result |
|---|---|
| Pitch, tick by tick | 100 % the same in seven of the ten songs, 99.5-99.99 % in the rest |
| Volume, tick by tick | At least 99.99 % in all |
| The sound | Most ticks are the same. The rest begin one scan line (64 µs) earlier or later, as in TFMX |

The last few per mille were looked at one by one. They are all errors in the player that UADE uses, and not in ours. There we follow the real ProTracker:

- Its very first slide up or down does nothing.
- Its table of notes lacks a zero for each finetune, so arpeggios above the highest note land wrong.
- It clears the first four bytes of all samples. ProTracker clears only two, and only in samples without a loop.
- It waits ten scan lines for the chip, ProTracker 2.3F only five.

Other things worth knowing:

- **Old loops.** Some programs wrote the beginning of the loop in bytes instead of words. We discover that for each sample by itself, when the loop would otherwise lie outside the sound.
- **Restored samples stay with the song.** Restoring a long sample takes 0.2 seconds. It used to happen all over again each time one turned a knob. Now they are made once, in the background, when the song is opened.
- **The oldest songs, with 15 samples,** have nothing to be recognised by: see [The first MODs](#the-first-mods). Modules with 6, 8 and more voices are played as FastTracker 2 does it.

**MODs with four voices that were made on a PC** (`src/formats/pt/pc.rs`)

ProTracker has three octaves, C-1 to B-3 (periods 856 to 113). FastTracker, Scream Tracker 3, TakeTracker, ModPlug Tracker and others had more, and saved songs with four voices under ProTracker's own sign, `M.K.`. We played them as ProTracker would. It has no note above B-3 and finds a zero there instead, which the chip plays as a deep rumble. Everything below C-1 became C-1. In `spanish blues` by Josss 78 % of the energy of the first minute lay below 60 Hz.

- **How they are told apart.** By notes outside the three octaves that are true half tones, because ProTracker could not write them. A single one is enough. In 80 of the 112 songs below there is a second sign that ProTracker did not save them, a loop with length 0, but 301 songs without such notes have one too, and nothing in those has to change. Not every number outside is a note: some songs have patterns full of rubbish, or a stray number, and those stay with ProTracker. So true half tones have to outnumber the others by three to one. Periods below 56 count for neither side, since half tones lie so close there that any number looks like one. Neither do 108 to 112 and 857 to 907, which ProTracker has itself for samples that are tuned up or down. Only patterns that are played are looked at.
- **What the count rests on.** All 4,836 MOD files in one collection on 30 December 2026, of which 4,781 have the sign of ProTracker and are long enough to read. 112 of those have notes outside the three octaves. 103 are now taken for songs from a PC. The other nine were looked at one by one: `netrunner` and `troddlers 1` have one stray number each, `kicker 2`, `playitloud2` and `retrogress` have rubbish, and the rest a few numbers that are no half tones. A song from a PC that keeps to the three octaves cannot be told from one by ProTracker this way, and is played as before. Whether the collection is typical nobody knows.
- **Which player.** They stay with the MOD player. That of FastTracker 2 has the notes, but would put all four voices in the middle, and the files don't say which program it was: what follows the last sample points to several. OpenMPT keeps them left and right as well.
- **What is different for them**, and only for them. It is what FastTracker 2, Scream Tracker 3 and OpenMPT have in common. Pitch is counted in quarters of a clock, since notes that are rounded to whole ones are up to 29 cents off in the highest octave, and more where a program cut off the rest instead. Slides go on beyond B-3 and C-1. A loop at the beginning of a sample goes round at once, where ProTracker plays the whole sample first. `9xx` always counts from the beginning of the sample, where ProTracker goes further in each time if there is no sample number. And Original has no words to repeat above B-3, for there was no Amiga that had to fetch them. True tuning has nothing to do in these songs.
- **Checked against the player for FastTracker 2.** It is in the program anyway, and has been held against ft2play. A copy of each song with the sign `04CH` goes there. We compared how strong each half tone is, moment by moment, for 40 seconds. 1 is the same:

| Song | Before | Now |
|---|---|---|
| `spanish blues` | 0.914 | 0.993 |
| `sounds in one box` | 0.941 | 0.995 |
| `free blues` | 0.948 | 0.997 |
| `hit the ground` | 0.957 | 0.995 |
| `no excuse` | 0.964 | 0.996 |
| `double dragon` | 0.973 | 0.996 |
| `space experience` | 0.981 | 0.997 |
| `cyberride`, from an Amiga, for comparison | 0.997 | 0.997 |

- **Songs that should not change** are the same bit for bit in Original, Clean and Enhanced, against a build of the version before: 48 songs, up to 40 seconds of each. They are the nine that were looked at, 16 other MODs with `M.K.`, five with signs of their own or eight voices, and two or more each of XM, S3M, IT, AHX, Art of Noise, Future Composer, MusicLine and TFMX.
- **Not done.** Nine of the 103 use `8xx` to place a voice between left and right, `saxxonpike theme` 721 times. It is ignored, as ProTracker does. In the collection of 1 January 2027 it is 10 of 111 such songs, and the numbers look like places from 0 to 255: `dragon (shian lee)` moves two voices from side to side with it.
- **Where a song begins again** is now read from the file in these songs, as FastTracker 2 and StarTrekker do. 3 of 111 have such a place: `green rain`, `particle tea can` and `would you like`. ProTracker wrote 127 there and begins at the first position, and so do we in its songs.
- *Tests:* `notes_that_protracker_had_not_tell_of_a_pc`, `only_what_is_played_counts`, `every_note_has_its_pitch`, `what_moves_goes_on_above_and_below`, `a_sample_begins_and_goes_round_where_it_is_told_to`, `notes_beyond_three_octaves_are_heard_as_written`.

**Impulse Tracker: a PC that works it all out by itself**

Here there is no sound chip to imitate. Impulse Tracker 2.14 mixes up to 128 voices in the processor, with a ramp on the volume and a filter on each voice, and the result is whole numbers. So the sound can be compared number by number. The right answer is it2play, a translation of the original source code, with the driver for Sound Blaster 16 and MMX at 45,454 Hz.

| What | Result |
|---|---|
| 6 well-known songs, 60 seconds of each | Every single sample is the same |
| 6 of our own with all the commands | The same |
| 216 random songs of six kinds | 211 the same |

The five have two explanations. In one of them the right answer reads outside its table at a very large slide, and there we stop at the end of the table. The other four are the same song in four kinds: one of the filter's numbers lies exactly halfway between two whole numbers and is rounded in different directions. The author of it2play writes that 0.06 % of those numbers can be one away from the real Impulse Tracker. The right answer also skips all samples after one with a loop that is far too short, and therefore refuses `satellite one`. We play it.

See also "Many more songs against the originals" below: two mistakes were found there.

**Clean and Enhanced** are only told which part of which sample each voice plays, and how. The rest is ours:

- **Loops back and forth** are laid out in one direction, so that the curve is also right where the sound turns.
- **Samples played faster than they can be heard** get a filter that follows the speed, four steps per octave. Otherwise the shrill tones would fold back as false deep ones.
- **The filter** has been converted from Impulse Tracker's three numbers to a cutoff and a resonance. Measured at seven settings it is within 0.4 dB up to 3 kHz. Higher up ours dampens the most, for it falls all the way to zero at the top.
- **Placing:** each voice has the place the composer gave it, also when it is to sound as if it came from behind.
- **Check:** Clean was subtracted from Original below 1 kHz. The difference was −14 to −22 dB. The worst of it was because Impulse Tracker rounds the pitch, by up to 2 cents on very low notes. With the same rounding it fell in the two worst songs from −14 and −15 to −21 dB. We keep the pure note. The rest lay where notes begin: Impulse Tracker turns them up over a few milliseconds, and ours began at once. Now they do the same (see below).
- **Soft beginnings.** All three mix so that nothing clicks when a sample does not begin in silence: FastTracker 2 turns a new sound up along a line in 5 ms or in a tick, Impulse Tracker along a curve with 2.8 ms to a third, and the Ultrasound by octaves. Composers have heard their songs that way, and some relied on it: `feng shui schematics` clicked clearly in Clean and Enhanced, 25 dB louder above 5 kHz than now. New sounds now come in the way their tracker brings them in. The Amiga and the Sound Blaster begin at once, and so do ours there.
- **Wide filters** (`Filters::wide`). A mark in the head of the file, 0x1000, says that the song wants the filters of ModPlug Tracker: an octave in 20 steps of the cutoff instead of 24, so from 131 Hz to 10.7 kHz instead of 5.1, and twice the damping. Impulse Tracker did not know it. Clean and Enhanced follow it, and Original does not. It has no switch, for it is what the song says and not an improvement. *Basis:* 6 of 187 IT songs in one collection have the mark, all by Skaven. Each was played with and without it, the first 30 seconds: Original is the same, 20 other IT songs are the same as in 0.8.0 in all three kinds of sound, and in the six the bands from 125 Hz to 9 kHz change by +0.4 to −1.8 dB. The guess was that they had been too dark. They had not: that the filter rings less counts for more than that it reaches higher. *Checked* against ModPlug's own formula at 24 settings and 6 tones each, within 1.5 dB. *Not certain:* versions 1.12 to 1.15 went to 8.7 kHz only, and nothing in the file tells them apart. *Not done:* old ModPlug Trackers had the milder resonance without the mark too, so songs from there without it still ring as in Impulse Tracker.
- **A filter that rang twice.** While one sound gives way to the next, both go through filters of their own. The old one was also run at the beginning of every tick of a note that just went on, with a copy of the ringing that the new one had as well. So every tick began with a jump, up to twice as loud in `bookworm`. A note that goes on now has one filter, and one that gets a filter or loses it fades between the two.

Found by the tests before any song found it:

- A song whose order list begins with "end" made the player search for ever. Now it is refused when it is opened.
- A seek into the middle of the song gave a shift of up to half a sample. Now the place is worked out every time.
- Damaged songs went on having samples restored in the background after they were closed. Now the work stops when nobody uses it.

**FastTracker 2: the same kind of PC, other peculiarities**

The right answer is ft2play, a translation of the source code of FastTracker 2.09, at 44,100 Hz with interpolation and smooth changes of volume. Here too the result is whole numbers that can be compared one by one. The author of ft2play writes that it has only been held against a handful of songs from the real FastTracker.

| What | Result |
|---|---|
| 8 well-known songs, 60 seconds of each | Every single sample is the same |
| 6 of our own with all the commands, one of them a module with 8 voices | The same |
| 200 random songs, 25 seconds of each | All the same |

The random songs avoid two things where the right answer reads whatever happens to be in memory or remembers something from the song before: jumps to a row past the end of the pattern, and pauses that hang on. With us the row is empty, and each song begins afresh.

- **Two tracks per voice.** When a new note begins, the old one fades out over 5 ms in the other track, so that there are no clicks.
- **The table of pitches** can be worked out with a formula, except for the last 17 numbers. So it is not in the code number by number.
- **Loops back and forth** play both end points twice. Impulse Tracker does it differently.
- **The amplification** can be set from 1 to 32 in FastTracker. At 4, where it begins, the songs are 8 dB quieter than at 10. We use 10. Then the eight songs are at −17 to −13 LUFS, and the Impulse Tracker songs at −20 to −9. At most 0.01 % of the numbers hit the ceiling.
- **Check of Clean** below 1 kHz: −13 to −20 dB from Original. `dope` looked completely wrong at first, at −3 dB. That was because FastTracker rounds the pitch. With the same rounding the difference fell to −20 dB. We keep the pure note.
- **The volume now glides in Clean.** It used to change in small steps, once per tick, where FastTracker itself glides. That brought all five measured XM songs 0.3-1.9 dB closer and did not change Impulse Tracker.
- **Best live can be too heavy.** With 24 voices in Enhanced, Best only reaches 0.8 times real time on an ordinary PC, against 2.8 at ordinary quality. Now the player measures its own speed and steps down before the sound runs out. See also "A busy computer" in section 6.
- **The filters for samples are shared by all songs.** They used to be worked out again each time something was played.

**Scream Tracker 3: two sound cards and a synthesizer**

The right answer is st3play by Olav Sørensen, which follows Scream Tracker 3.21. The program played on two very different sound cards. With the **Sound Blaster Pro** the processor mixes by itself: 8 bits, no interpolation, 21,739 Hz in stereo and 43,478 Hz in mono. With the **Gravis Ultrasound** the card mixes: 16, 24 or 32 voices with lines between the points and smooth changes of volume. Beside it there can be 9 channels on the **AdLib card's chip**, the OPL2. Which card a song was made for can be seen in the file, and Original uses it.

| What | Result |
|---|---|
| 10 well-known songs, 60 seconds of each | All numbers the same |
| 6 of our own with all the commands, both cards and AdLib | The same, the chip's own numbers too |
| More than 1,400 random songs on both cards | All the same |

The right answer is corrected in six places before comparing. `tools/compare/compare_s3m.py` does it with the option `--mend all`. Without it, st3play is used as it is:

- **A sum overflowed** in the C code and gave a negative pitch. In the real program the number has no sign.
- **The master volume in stereo** must be multiplied by 11/8. That is in Scream Tracker's own description of the format, and st3play did so until January 2026. The difference is 2.5 dB.
- **Left and right** were swapped on the Sound Blaster. The manual, the description of the format and the program's own Ultrasound part have the first eight channels on the left.
- **The length of a tick** on the Sound Blaster in stereo. The program counts whole samples and believes that the card runs at 22,000 Hz. It runs at 21,739. So both pitch and tempo are 1.2 % too low. The right answer had only corrected the pitch. This is a conclusion from the code, not a measurement. Clean and Enhanced keep the pitch and tempo that were meant. When the mode is changed in the middle of a song, the place in the music is kept and not the seconds, or it would jump by two seconds after three minutes.
- **Long loops on the Sound Blaster.** If a loop is longer than 32,768 points, it goes silent in the right answer after the first round, because a number becomes negative. In the processor's 16 bits the sum comes out right.
- **Master volume 0 in the file** means "use the usual one", which is 48.

What we learned:

- **The Ultrasound plays out of tune.** The card can only move in steps of 1/512 point per frame. A deep sound can therefore be up to 8 cents off. At first it looked as if Clean were completely wrong below 1 kHz, only −2 to −5 dB from Original. With the card's out-of-tune notes in both it became −12 to −18 dB. Clean plays the pure notes.
- **The card runs out of voices.** With 16 voices for 16 channels, a new note has to take a voice that is fading out. Clean has 64 extra.
- **Long samples.** Scream Tracker could play at most 64,000 points. `unreal - erosion`, which was saved by Impulse Tracker, has samples of 155,681. Original cuts them off, Clean plays them whole.
- **What others wrote in the files.** Many S3M files were saved by other programs and use commands that Scream Tracker skipped: panning (X, P) and channel volume (M, N). Clean and Enhanced follow them, and channels that would steal notes from each other in Scream Tracker each get their own voice. Original does as Scream Tracker.
- **The panning in the file header** applies per column in all other programs, but st3play takes it per channel. Original follows st3play. Clean follows the columns, for it is plain what is meant.
- **The Sound Blaster is hard stereo** without a middle. Clean and Enhanced put the sides where the Ultrasound card has them, so that it is bearable in headphones.
- **A voice without a pitch could silence the whole song.** The command SC2 cuts a note by giving it the speed 0. In Enhanced that became "not a number" (NaN), and the reverb never forgets one of those. The rest of the song was silent. A code review found the error. None of the ten real songs had it.
- **The same file means different things.** In a file from Impulse Tracker, V applies to the whole song at once, W slides it, T below 32 is not a tempo, SA is a long jump into a sample, and 128-192 in the volume column is panning. In Scream Tracker all of that is different. Clean and Enhanced look at who saved the file.
- **Tremolo clicked in Clean.** When a sample goes from silent to audible in the middle of a wave, it has to glide up. The jump was 0.8 of full strength and is now gone. This applies to all tracker formats.
- **The tone of the AdLib voices depended on the volume of the samples**, because that decided how hard they drove the tape machine in Enhanced. Now it is always equally hard.
- **Testing the tests.** Each of the 15 new tests was also run without its correction. All 15 failed, as they should.
- **The strength of the synthesizer** against samples is as in st3play: samples are multiplied by 2/3. That amounts to 8.5 dB between full strength on each, and that number has also been measured on a real Sound Blaster 2.0, according to a forum. Other measurements say 5-6 dB, so here there is room for taste.

**The chip without steps and aliasing.** The OPL2 works at 49,716 Hz with 10 bits of phase and a curve in steps of 0.19 dB. FM makes overtones far above what can be heard, and on the chip they fold down as false tones: from −61 dB to stronger than the tone itself. In Clean and Enhanced each voice is worked out at no less than 8 times the chip's speed (400 kHz) with real sine curves, straight lines between the steps and smoothed corners in the waveforms that are not plain sines.

| Measured on 14 sounds | The chip | Ours |
|---|---|---|
| False tones below 20 kHz | −61 to above 0 dB | −92 dB or lower |
| The 8 lowest overtones against the chip | | at most 0.13 dB difference |
| Very high tone with strong modulation | about 0 dB | −47 dB |

- **Feedback that turns into noise.** When a voice modulates itself enough, it turns into noise, and the noise depends on the chip's own speed. Worked out at high speed it became 10 dB weaker. So right there we glide over to the chip's speed. Where that happens depends on the waveform, so each has its own limit.
- **The inner speed must be a multiple of the chip's.** In the first version it was about 380 kHz, and the delay of the feedback fell between two samples. A voice with strong feedback became 1-2.7 dB too weak and full of noise. Now the speed is exactly 8 or 16 times the chip's. A sine with feedback is within 0.005 dB of the calculated right answer.
- **Feedback can run away.** A single voice could become 12 times too strong. There is a ceiling now.
- **Changes in the middle of a note** of waveform, feedback or the way the two parts are connected clicked as loudly as on the chip. Now they glide over 1.3 ms and are 7-34 dB weaker.
- **Clicks.** Changes of volume glide over 1.3 ms, and a note that is interrupted by a new one fades out in the same time.
- **Energy in 24 bands** against Original in a song with both samples and synthesizer: 0.26 dB difference as the median of all measurements.

### The first MODs

The MODs of 1987 and 1988 have 15 samples and no sign. Five groups of programs wrote them, and did not mean the same by the same command.

- **How they are recognised.** Everything has to make sense: volumes up to 64, 1 to 128 positions, patterns below 64, readable names, periods within reach, and three of four of them notes. It is asked last, when no other format fits. On one computer, 28 December 2026, none of 56 007 files was taken for one by mistake: 30 196 in folders of music and its sources, and 25 811 of Windows. None of them was such a song either, so this says nothing yet about how many real ones are missed.
- **How the program is told.** By the commands and their numbers, the length of the samples, and names such as `ST-01:strings`. A guess, and the name in the window is one.
- **What differs.** In Ultimate SoundTracker 1xy is an arpeggio, and 2xy slides down by x or up by y. SoundTracker II to VI have a volume slide in D and one in E that goes on by itself. In IX and Master SoundTracker E is the filter. Only SoundTracker 2 has the jump B, and its D always goes to the top of the next pattern. The loop of a sample begins at a byte and not a word, and only the loop is played.
- **Tempo.** Fifty ticks a second, and only Ultimate SoundTracker 1.8 and SoundTracker IX had another: (240 - tempo) x 122 steps of the timer. It counts only if all names are from the disks, for others wrote anything there.
- **Held against the Amiga.** On 28 December 2026, the first 28 seconds (or all, if shorter) of 32 old songs by 13 composers were compared with the players that the emulator UADE has for them: 11 in Ultimate SoundTracker, 9 in SoundTracker II to VI, 8 in Master SoundTracker, 2 in SoundTracker IX and 2 in SoundTracker 2, as we tell them apart. Pitch and volume of all four voices are the same in all 32. `tools/compare/compare_old.py` does it. UADE does not play a 33rd, `operation wolf - wolf66`.
- **What was wrong.** One thing: in Ultimate SoundTracker the last tone of a chord stays until something else is played. We went back to the first tone at every new row, which was heard in 2 of the 32. *Test:* `a_chord_stays_on_its_last_tone_in_the_first_program`.
- **What is not agreed on.** At the usual tempo of 120 the player in UADE has 48.5 ticks a second. The loader of pt2-clone and NostalgicPlayer take it as 50, and so do we. Of two songs in SoundTracker IX, UADE takes no notice of the tempo. In one song with tempo 125 whose names are not from the disks we do not heed it, and UADE does: 1 % in speed.
- **Whether the program is told rightly** cannot be seen from this alone, for UADE guesses too. But if the commands had been taken wrongly, pitch or volume would differ.

### Every voice by itself

On 28 December 2026 every voice in Clean was held against the same voice in Original, twelve times a second and in twelve bands from 60 Hz to 15 kHz: 97,000 pieces of 127 songs for the Amiga, 2,539 kinds of voice in all MusicLine songs, and 1,760 samples from MODs one by one. Whatever was more than 3 dB off was either mended or explained.

**What was wrong, and is mended:**

- **The second octave of new treble was too weak.** The new top of a sample is made by moving its own treble up in steps. From the second step on, the pieces were a fraction of a cycle apart, and where they overlapped they took each other away: by 3-5 dB in the middle sample and 11 dB in the worst. Voices in MODs that lacked more than 3 dB at 8 kHz went from 9.6 to 1.1 %, and at 11 kHz from 15.1 to 1.0 %. This was so in 0.6.0 too. *Test:* `every_octave_of_new_treble_is_as_strong_as_the_amiga_had_it`.
- **Short waveforms lacked 2-4 dB at the top of what their points can hold.** Points cannot tell an overtone just below half their number from its mirror image just above, so the most likely curve shares between the two. Now no overtone is weaker than the held points had it, less what may be rounding. *Test:* `no_overtone_is_weaker_than_held_points_had_it`.
- **MusicLine's filters, mixing and resonance** were worked out on curves only. Now they are worked out on the points as well, as the Amiga did, but without its rounding, and the curve gets that strength. Kinds of voice that were more than 3 dB off went from 64 to 1. *Test:* `shaped_waves_have_the_overtones_of_the_bytes`.
- **AHX waves through its own filter** likewise. *Test:* `filtered_waves_are_as_strong_as_their_points`.
- **Four of the seven voices in TFMX came 32-53 ms too early.** The player adds them up itself and they are heard two ticks later. Original did that, and Clean and Enhanced did not. *Test:* `voices_that_the_player_adds_up_come_when_they_did`.
- **Short hits in TFMX were cut off.** A drum may be a piece of hiss of 256 points that goes round until the next sound is told, and then goes on to the end of its round. We played it once and moved on, 10 ms too soon. A loop now finishes its round as well. *Tests:* `a_short_sound_goes_round_until_it_is_told_otherwise`, `a_loop_finishes_its_round_before_the_next_sound`.

**What is different and is meant to be:**

- **Tones that are not in tune.** Around the rate of a sample, the Amiga has a mirror image of its bass. For one note it is moved to the nearest overtones. For a chord or a sound between two notes there are none, so it is left out (`422 culture shock`, `242 the real at&t mix`).
- **Art of Noise with four voices starts its notes a third of a tick late,** 7 ms, and changes loops a third after that. Clean starts them on the tick, all alike.
- **Samples in PC songs are 5-7 dB brighter near their own top,** and cymbals live there. The lines that the Ultrasound and FastTracker draw between the points take that away, 7.8 dB at the very top. Clean plays the sample as it is.
- **Steps in volume** once a tick make noise that Clean has not, 3-7 dB at 4-8 kHz in MusicLine songs with straight fades. The same goes for the rounding of mixers with eight voices.
- **Very loud feedback in MusicLine** goes round past the largest number and becomes a noise generator. There ours is a noise of the same kind, and not the same.

**Each enhancement by itself,** on and off in 54 songs of all formats, 45 seconds of each. Eleven of them make no click. Rebuilt synths did, in five songs for a PC, and four things were wrong with how it plays a note:

- **It let go of the key too late.** Those songs have 32 silent points after each sample. They were taken for a part of the note, so it was cut off and then came back: a step of 0.27 of full scale in `he has no face`. *Test:* `a_synthesizer_lets_go_where_the_sound_ends`.
- **It rang on with the wrong colour.** Where the sample stops, the stop itself was measured as overtones, and came again with every turn for as long as the note rang (`stars on earth`, 635 clicks in 45 seconds). *Test:* `the_step_at_the_end_does_not_ring_on`.
- **A soft note began with a step,** 12 times as sudden as the sample does. *Test:* `it_begins_as_the_sample_did`.
- **Strokes were heard twice.** In a note that goes slower or faster than the sample, the hiss of a stroke stayed where it was, and the tone did not. *Test:* `strokes_come_with_their_tone`.

**A fifth was found later,** by a listener, in `sonarbreaks` by Skope, on 29 December 2026. The overtones of the first turn are found in that turn alone, as if it went round and round, for nothing comes before it. But a sound that begins changes fast, so the end of that turn does not meet its beginning. The sample leaves the turn just there and never plays the leap. A note that goes slower than the sample did, as higher ones do, went past it: 0.86 to 0.17 of full scale from one point to the next, one turn after each beginning. Now every note takes the first turn at the sample's own pace, and is slower or faster only after it. *Test:* `a_first_turn_unlike_the_others_does_not_click`.

**And a sixth, in the same bass.** With the leap gone, eight moments in 95 seconds still stood out of the treble by 12 to 17 times. That bass has 13 plain overtones where its sample has room for 122, and above them the treble that the old player had there (`above`, see "Above the sample's top"). In the song that treble is everywhere in the turn: its strongest point is 2.1 times its mean. In the rebuilt note it was 5.7 times, at another place in each turn. The turn of overtone 300 was worked out from those of overtones 7 to 13, so 2 degrees of doubt in these were 60 up there. Now the overtones that are so far from the plain ones, or that are there only because the song had treble, follow the turn of the tone itself, which is known to a small part of a degree. And they are spread over it: overtone `k` begins at `0.618 k²` half turns, for with that number (the golden section) no stretch of overtones meets anywhere. The strongest point is 2.6 times the mean now, and in the whole song nothing stands out, as in Clean. In the test the most that comes in a thirtieth of the turn went from 45 to 60 % down to 8 to 13. *Test:* `a_dark_bass_does_not_tick`.

**The mending of the sixth made a seventh,** and a listener heard it at once: every bass note began with a soft hiss, 5 to 14 kHz, for its first 20 ms. The leap at the end of the first turn is made of all its overtones together. Where some of them were turned another way, the others showed. So the first turn gets no overtones above those of the sample, and is left as it was. The measure for clicks had said that all was well, for a hiss that lasts a whole turn is no click. *Test:* `a_note_begins_with_no_stroke_of_its_own`. Without the mending it finds 34 dB more than the sample has there. What is below -70 dB does not count, for that is softer than the rounding of 8 bits.

**What came of it is a comparison that looks for nothing in particular.** `tools/compare/compare_builds.py` plays songs with two builds and tells every difference that an ear would notice: what came, what went, clicks, unevenness, pitch, time and place. With 14 faults put on purpose into each of three songs it found all 14 in all three, and it was silent about a change in loudness, rounding to 16 bits, and 0.2 dB more treble. Between the version before these three mendings and the one after, on 31 songs in 9 formats and 25 seconds of each: Original, Clean and Enhanced as it comes are the same bit for bit in all. With Rebuilt synths six songs are the same, four differ by nothing one could hear, and 21 do. Where they differ, the strokes are now as strong as in the song itself (in `ascent of the cloud eagle` 17 dB below the loudest where the song has 16, and 24 before; in `data jack` the same to 1 dB, and 5 dB too soft before).

**A listener found an eighth, and it was not in the synthesizers.** In `first encounters` by Quazar and Phandral a Moog on three voices clicked in Enhanced, also with every switch off: 26 clicks in 8.7 seconds, up to 24 dB above what is around them, where Clean has none. Both causes are in what makes a voice wide, which goes round for a while after the sound (`Wide` in `body.rs`):

- **It was cut off.** When a voice had nothing more to play it was let go, with what still went round in it. That was the first click. The rest lay still and came out when the next note began, which was the second.
- **Low notes are narrow and high ones are wide,** and the next note's width was used at once on what was left of the one before. So a line that leaps clicked, and an arpeggio did at each tick.

Now what is left fades out within 12 ms, and width, distance and the share to the room glide from one note to the next in about 6 ms. In that place nothing clicks any more. Letting it go round to its end was tried first. In high voices that takes up to a second, and it was 27 to 34 % more work. The fade is 4 to 5 %. On 30 songs in all formats, 20 seconds each, Original and Clean are the same bit for bit; in Enhanced one is the same, 19 differ by nothing one could hear, and ten do. In those ten the comparison named 54 places: at 23 the new one is nearer to Clean, at 31 they are as near, and at none is the old one nearer. *Tests:* `a_line_that_leaps_does_not_click`, `a_note_that_ends_leaves_no_click`.

`compare_builds.py` had not told of these clicks, for it looked for leaps in the wave, and a soft click in the treble is none. Now it looks at each half of a millisecond against the 15 before and after. It can also play every voice by itself (`--alone`), where one hears what others hide, and it tells the kinds that nobody ever wants first. Two more faults are in `--prove`: a small step in the wave, and treble that fades in by steps.

**A ninth and a tenth,** both in the treble that Rebuilt synths makes above the top of a sample (`go_on_above`). The comparison of two builds counts a click where half a millisecond stands out of its surroundings and does not in the song without the switch. So each was looked at by itself, against what the sample does at that place:

- **Some turns were sharper than others.** The bass of `the dark half` by Mosez has two voices, a little out of tune with each other, and an edge in each turn, as strong each time to 1.5 dB. In the rebuilt note some edges were up to 8 dB sharper than those around them, and ticked. An overtone above the sample's top turns as fast as the two whose numbers make up its own, and those are made up of others in turn, so what is uncertain in each of them adds up. From one row to the next, half a turn later, they were as alike as hiss is. Now each is looked at first, with the tone's own turning taken away. One that is less than 80 % steady begins from the same place in the turn all along, as those that were louder than they would have gone on already did. Those that beat steadily, as in a chorus, are 82 to 100 % steady and stay as they were. To let the unsteady ones follow the tone alone was tried first. It mended the ticks as well, but a loop of strings lost 2 dB at the top and `strings_keep_their_treble` failed. *Test:* `no_turn_is_far_sharper_than_those_around_it`, with four sounds of two voices: 2.6 dB more than in the sample before, 0.6 now. Its first version had one voice whose overtones wandered, and passed without the fix too.
- **A stroke inside a sample became a hiss.** The bass of `west history` by Scorpik has a drum in it, near the end of its first turn and again 13 turns later. The window that looks for overtones is two turns wide, so four rows see the stroke, and the treble that is made anew was as strong as the stroke in all of them, but turned otherwise: hiss from half a turn before it to a turn after it, and a later stroke 10 to 20 dB softer than in the sample. It was 2 to 8 dB softer after that, for a note that goes at another speed leaves turns out (see the next one). Now what stands out of the treble by more than 6 dB, for fewer than five rows, and has more than half of its power in an eighth of a turn, is left with what is no overtone. There it stays as it was and comes when the note gets there. In the test what lies beside the stroke was 11 dB too loud, and is within 1 dB now. Three things went wrong on the way. How strong the new treble is gets read just below the sample's top too, so the stroke has to go from there as well. It has to go before the overtones are looked for a second time, or that finds it again. And at first a bright beginning that dies away counted as a stroke: a bass in `acidation` by The Psycholizer lost 3 dB at 7 to 11 kHz. That is why the row that sees it best has to say that it is one point in time. *Test:* `a_stroke_in_a_sample_stays_a_stroke`.
- **And the second drum came at the wrong time.** A sample that is played lower gets slower, but a rebuilt synth keeps nearly its own time at any pitch, as a synthesizer does. That is right for a synth, but a drum on the way is a part of the rhythm. In `west history` it came up to 33 ms too early or 12 ms too late, and some notes that end before the drum in the sample had it all the same: those were the two strokes at 26.35 and 27.31 seconds. Now a sample that is struck once more keeps the time of the sample at every pitch, and the strokes come within 1 ms of where they do in the sample and are 2 to 4 dB softer. Hiss has points in time like a drum's too, and a test with a hissy sound failed at first, for its hiss was taken for drums. So a drum has to be 5 dB louder than nine tenths of the treble in the sound, no more than 40 dB below its loudest part, more than 400 points after the beginning, and not in the last rows, where one hears that the sample was cut. *What that rests on:* 257 songs, 57 from the comparisons here and 200 picked by chance among those of our own that can be read as MOD, XM, S3M or IT. Nine of the 200 have such a drum in a sound that is taken apart, and of the 57 only `west history`. For 12 seconds, 66 songs (the 57 and those nine) were compared with the build before: `west history` differs, and the other 65 are the same to the bit. For two minutes the nine differ in `hugi11` by Smash and `aspirating milk` by Roz. The strength above 2.5 kHz, in steps of 2 ms, follows that of the sample more closely in 24 of the 42 half seconds of `hugi11` that differ most, and less closely in none. Above 300 Hz it does so in 12, and less closely in 6. By ear the difference was hard to tell in six pairs, so this went in for what was measured. *Test:* `a_stroke_in_a_sample_stays_a_stroke`, which fails without this.
- **What is left is no fault of the sound,** though the comparison counts it. A stroke of the sample's own comes some milliseconds sooner or later in a note that goes faster or slower. And a low note goes faster than the sample does, so it may have died away when the next one begins, and that beginning then stands alone. It is as sharp as in the sample, to 2 dB.

What that rests on: 25 seconds of 57 songs in nine formats, with Rebuilt synths alone, the build before against the one after. In `the dark half` 16 clicks were counted and 5 are now, which are no sharper than the sample at that place, and in `mercury rain` by Skaven 2 and none. In `west history` there were 12 and are 29: strokes that were hiss stand out again. The 49 in voices 1 and 3 that are more than 3 ms off were held against their own in the sample, and 47 of them have it within 0.1 seconds. The other two, at 26.35 and 27.31 seconds, come 177 ms after the last one, where the sample has nothing as sharp. They were there before, 11 dB softer, and are gone since the drum keeps its time. Eight more songs have up to 27, as before to three more or less. Those looked at, in four of them, are beginnings of notes that are as sharp as in the sample to 5 dB, and mostly to 2. The bands are the same to 0.2 dB, but for `acidation`, which lost 0.5 to 1.0 dB above 3.5 kHz. One of its voices had 1.1 dB more above 7 kHz than the sample and has 0.6 dB more now, and more than half of the change is in 1 % of the time, where the first turn of a note, which stays as it was, goes over into the next.

**So that no synthesizer leaps where its sample does not:** `no_synthesizer_clicks` plays all three kinds, the one from overtones, the FM of the Yamaha and the Korg Poly-800, higher, lower, softer and stronger, and looks for half a thousandth of a second that is far sharper than the 0.1 seconds around it. `where_a_synthesizer_clicks` does the same with every sound of the songs in a list.

What is left is meant to be: a strong note is brighter than a soft one, and where a sample has a click of its own (`ssi-intro`), it comes when the note gets there. After that, no enhancement moved the loudness by more than 0.6 dB except Balance, whose job it is, and Rebuilt synths.

**Where we deliberately do not follow the right answer**

- **The volume in Art of Noise.** UADE's player for 4 voices has zeros in two places in a table that is whole in the one for 8. We follow the whole one.
- **`acid1.ml`** is damaged in the middle. The original player throws the rest of the sounds away; we save them.
- **Bytes after the last sound** are whatever is in memory on an Amiga. With us there is silence.
- **Noise at the speed limit.** Which bytes are repeated depends on where on the screen the beam happens to be. The sound is of the same kind, but never the same byte for byte.
- **The processor's time.** On an Amiga each tick comes a little late, depending on how busy it is. Ours comes exactly.

**False leads on the way**

- AHX suddenly seemed to agree only 18 %. The reference had been made at 44336 Hz and not 48000 Hz.
- A comparison found the wrong place in songs with steady notes, because they fit in many places. Now it looks close by first.
- Original lacked treble. The steps were measured in one point instead of over the whole length of the sample.

### The Atari ST

Songs in TFMX for the Atari ST were refused, because that machine has another sound chip, the YM2149: three square waves, one noise and one envelope for all. The player is written from the original one, and the chip (`src/chips/ym.rs`) from what is known of it.

- **Pitch and volume** are the same as the original player's, tick by tick, in the first tune of all 13 songs and in two of our own, one of them random with every command. The original ran in UADE, where it is adapted to the Amiga. What it tells the chip has therefore been checked.
- **The three voices share one pin**, so loud ones leave less room for each other. That is imitated. The machine's own amplifier is not.
- **How loud each step is** was wrong until January 2027. Paulo Simoes has measured all 4,096 combinations of the three volumes on a real Atari ST; the table is in the source of Hatari, from which nothing was copied but the numbers that our test needs. Our formula gave soft voices 4 to 6 dB too much, and typically 3.5 dB. The steps of 1.5 dB are what one voice has on the pin by itself, not what each resistor lets through. Worked out that way it is typically 0.45 dB off, 99.4 % of the combinations are within 1 dB, and the worst, where all is nearly silent, is 4.7 dB off. So drums and echoes in soft volumes are softer than they were, in all three modes. Tone, noise, envelope and a period of 0 agree with what the authors of Hatari measured.
- **Clean and Enhanced** take each voice apart into tone and noise. Many songs let the envelope go round as fast as a tone and tune the two against each other, 1 to 2, 3, 4, 5 or 8. Their beating is the sound that was meant, so those voices are played as the chip makes them, 250,000 values a second. Clean is mostly within 1 dB of the same balance as Original from 60 Hz up. Below that, Original has thumps when a volume jumps, which Clean leaves out.

### Many more songs against the originals

*1 January 2027.* The papers said that few real songs had been compared, and those were well-known ones. So whole collections were: all XM, IT and S3M songs in the collection that the other counts here rest on, 128 MODs picked at random from it, 60 with 6 to 32 voices from Modland, and the songs that OpenMPT made to test players with (23 MOD, 81 XM, 22 S3M and 125 IT, from https://resources.openmpt.org/player_tests). Those are the known hard ones: each is about one thing that players get wrong. They have no licence, so they are not here.

| What | Songs | The same | The others |
|---|---|---|---|
| IT against it2play, 90 s | 246 | 244 | 1 file is cut off, 1 is refused by the original |
| XM against ft2play, 90 s | 638 | 622 | 14 have loops without a length, 2 are refused |
| S3M against st3play, 90 s | 181 | 176 | 4 have 16-bit samples, 1 is refused |
| MOD against UADE, 40 s, pitch and volume only | 128 | 123 | 2 have notes without a sound, 3 from a PC have notes that ProTracker does not know. UADE refused 6 more |
| MOD with 6 to 32 voices against ft2play, 45 s | 60 | 59 | 1 has the sign `25CH`, which FastTracker 2 reads as rubbish |
| OpenMPT's tests | 251 | 249 | 1 is refused, 1 has a note without a sound |

The XM and S3M songs that differ were also played with only that one thing changed in the file: a loop switched off, or a sample turned into 8 bits. Then all 18 are the same, number for number.

What was wrong with us:

- **Chance in Impulse Tracker.** An instrument can put each note at a random place. Impulse Tracker also draws lots for notes that go to a synthesizer outside, which nobody hears, and we did not. So in `voxel` every place after the first such note was another one. Found in 1 of 246 songs.
- **A vibrato of an unknown shape** in an IT sample was left out. Impulse Tracker plays it as a sine. `voxel` has those too. Three more songs of the 246 have them without strength or speed, and sound as before.
- **A leap without a note.** In Impulse Tracker, an instrument and the command O are enough to go on at another place in the sample. Original did it, but Clean and Enhanced were never told, and played on as if nothing had happened. None of the 246 songs does it; OpenMPT's `OffsetWithInstr` does. A test now follows every voice in all songs of our own and sees that whoever leaps says so.
- **Sounds that ended too early in S3M.** The Ultrasound plays slower the more voices it has: 38,588 Hz with 16, 25,725 Hz with 24. In Clean and Enhanced the place in the sample went by the wrong one of the two, 1.5 times too fast with 24 voices and twice with 32. The pitch was right, but a sound that is played once was cut off after two thirds of it. 6 of the 181 songs play on it with 24 voices: `gateway`, `isotoxin`, `metroplex`, `revelation` and `the grey note` by Necros, and `fishpower!` by Mystical. The new test for leaps found it.
- **What commands remember in S3M files from OpenMPT,** BeRoTracker and CreamTracker. Nearly all commands share one memory in Scream Tracker, and these programs follow it. We did so in Original, but gave each command its own in Clean and Enhanced, which is right for files from Impulse Tracker, Schism Tracker and Imago Orpheus alone. So a slide could go missing. None of the 181 songs is from those three.

What is left:

- **Impulse Tracker's filter cuts off what becomes too strong.** With much resonance on a loud note, ours in Clean and Enhanced can be 7 dB louder there. Of 238 songs, the first 60 seconds or so of each, 52 use filters. It never happens in 44 of them, and in the others in at most 0.7 % of the ticks of a voice, so it was left as it is.
- MODs were compared in pitch and volume. The sound itself has been compared in fewer.

### StarTrekker with synthetic sounds

45 songs were silent, or partly so: their synthetic instruments lie in a second file, `.nt`, which was not read. They now play as the original does in UADE, with every pitch and volume the same in the first 30 seconds, from the first note to the last. Five files are rejected by the original too.

## 9. Not tried yet

### In which order

On 27 December 2026 the ideas from [the research](research.md) and the list below were weighed together. What decided was how many of the sounds in 507 songs an idea would touch, and whether one could hear it. Nothing in this table is in a release.

| | What | Why there | Work | Risk |
|---|---|---|---|---|
| 1 | **Let sounds that were cut short ring out**, by [their own modes](research-recreating-sounds.md#b-drums-and-bells-modes) | Of 4188 samples that are struck and die away, 33 % stop before they have fallen 20 dB. Memory was dear. *Built as a switch, see below: only a quarter of those are drums, and it is hard to hear* | Medium | Some were cut on purpose, as a snare with a gate |
| 2 | **Hiss that never repeats** in loops (point 8 below) | 1406 of 1861 long loops have steady hiss, and it comes round again every 0.7 s in the middle one. Less hiss takes the breath away with it; this would keep it | Medium | Small |
| 3 | **The last loops that click**, with [Janssen's method](research-clicks-and-gaps.md) | 242 of 1959 long loops click, and 209 are mended today. The other 33 are in 27 songs | Small | Small |
| 4 | **Make FM sounds again** (point 9 below) | *Two basses are built as a switch, see [the result](research-recreating-sounds.md#what-came-of-numbers-2-and-3): 0.9997 and 0.9994 alike, but in few songs, and hard to hear there. The others on the disk did not come near enough.* The largest step for a sound if it works. Of 319 MODs, 66 have samples named after a disk, and 98 have the sound of one, found by what is in it. ST-01 is in 45 of 502 songs, but its sounds from a known synth only in 8 | Large; a trial outside the program first | Large |
| 5 | **Clipped peaks once more**, with [a method that keeps to what the clipping tells](research-clipping.md) | 14 % of samples, and loud recordings | Medium | The worst cases stopped it last time |
| 6 | **Recordings taken apart** into drums, bass and the rest | For recordings only. [The first step](research-source-separation.md#a-trial-that-costs-almost-nothing) needs no AI and tells whether it is worth more | Small first step, then large | The licence of the model |
| 7 | **Holes in MP3 at low rates** | Only at about 64 kbit/s | Medium | Small |
| 8 | **The box and several windows** for 8 bits | Hardly anything, see below | Small | None |

How 1 and 2 sound cannot be told by numbers. They need a blind test, with the sound as it is today among the others.

**8 bits: the rounding is not what one hears.** The research measured the box and longer windows on sounds from Windows. Here the same was done with 226 samples of 16 bits from tracker songs, at about 11 kHz and rounded to 8 bits, so that the answer was known. Signal-to-noise against today, in dB:

| | Worst 5 % | Middle | Best 5 % |
|---|---|---|---|
| The box | 0.00 | +0.02 | +0.18 |
| Window of 1024 and the box | −0.25 | +0.06 | +0.53 |
| Mean of three windows and the box | +0.01 | +0.09 | +0.30 |

For sounds a quarter as loud the middle values are 0.05, 0.13 and 0.13 dB. Among 8073 samples of 8 bits in our songs the noise from rounding lies 42 dB below the sound in the middle one, and only 2 % have less than 30 dB. The box could be used for the 62 % that use nearly all numbers. So the longer window should not be built, and the other two only if that code is opened for something else. What makes an old sample sound old is its low rate, the hiss it was recorded with, its short loop and its cut tail, and that is where 1 and 2 are.

**Tails for hits that were cut short** (`src/engine/tail.rs`). *Tried on the same day. In a blind test with five songs the difference was hard to hear, so it is a switch, "Full tails", that is off from the beginning.*

- **How.** A model tells how each point at the end of the sample follows from those before it (Burg's method, up to 160 points at 11 kHz). It is left to run by itself, with as much hiss as the model could not foretell. So tones go on as tones without a seam, and hiss as hiss of the same colour. The modes of the research were not needed: this finds them all at once.
- **How fast it falls is the hard part.** 415 whole hits were cut where a memory might have run out. How fast they fell before the cut says little about how fast they fell after it (correlation 0.23-0.34), and nothing is won by doing it band by band. The best guess is still off by a factor of 2.5 either way. The tail is therefore made a little shorter than the guess.
- **With a known answer:** the level of the tail, in blocks of 20 ms and four bands, is 9 dB off in the middle hit, against 20 dB for the silence of today. In the worst 5 % it is 17 dB off, against 29.
- **Which ones.** Only sounds that do nothing but fall, by 12 dB within a quarter of a second, and are 8-35 dB down where they stop. That is 1028 of 3909, and only 303 of them stop above −20 dB. Chords, speech and beats are left alone; they were most of the 33 %.
- **In songs.** Of 60 songs, 30 do not change. In the middle one of the others the tails are 42 dB below the song, and in a quarter of them louder than −30 dB. No band gets louder by more than 0.1 dB.
- **Together with Rebuilt synths.** A note that got a tail is longer than its sample, and only samples that kept their length went to a synthesizer. So it did not play these, though the list in the window said so. Now it takes the tail as part of the note. What the sound is like, such as its pitch, colour and how thin it is, still goes by the sample alone, for the tail is only a guess.
  - **How many.** 5484 songs, the first minute of each: 666 such sounds in 488 of them, and in 228 they make up more than 5 % of what is heard. Not one was played. Now 664 are looked at again and 662 are played. The other two are not played without Full tails either.
  - **Before the cut the note is as it was without Full tails.** Of seven bands none differs by more than 1 dB in 663 sounds played as they were sampled, nor in soft ones. Among low notes 4 have a band that does, 2.2 dB at most, and among high ones 1.
  - **After the cut it is as strong as the tail of the sample.** 249 sounds were looked at closely: up to 0.3 of the rate of the sample, no band is more than 3 dB off. Further up a synthesizer puts overtones of its own in place of the mirror images, with a tail or without, and there the note is 3.4 dB weaker than the tail in the middle one. When the tail is over nothing is left, 74 dB below the loudest at most.
  - **Nothing else comes with it.** 28 such sounds, each played five ways, have 10 soft clicks near their beginning, and the same 10 are there without the tail. In 24 songs, 25 seconds of each, the comparison with Rebuilt synths alone found no fault.
  - **How thin a sound is** comes out a little different in 20 of them, for its last turns are no longer guessed. It matters with Fuller synths alone, and no sound changed from thin to not thin.
  - **What it costs:** getting such a sound ready takes 0.07 s where it took 0.04.

**Which songs have the old disks in them.** All samples of 319 MODs were held against 651 that are named after a disk, by the first 1024 points, wherever they begin and however loud they are. Alike by more than 0.98: 824 samples in 98 songs. Of these, 112 in 38 songs are called something else, such as "bass" or "rip it for your".

- A name that begins with "ST-01:" says little. Composers called their own disks so too, and most of the 120 such names are not on the first disk. So the disk itself was held against all songs: its sounds are in 45 of 502, and two of three have another name there. [The list](research-recreating-sounds.md#the-sounds-of-st-01-and-our-songs) says which.
- [One collector](https://www.polynominal.com/Commodore-Amiga/soundtracker-st01-original-synthesizer-source.html) has recorded 16 sounds of the first disk from the synths themselves: eight from a Roland D-50 and eight from Yamaha's family of the DX21. The maker of the disk has said in an interview that he sampled his DX21. Four of the 16 are in seven of our songs.

### To be tried

The first seven were found on 26 December 2026, and all of them are to be tried, about in this order. The first and the fourth have been, and the second and the third are built. Each gets a switch of its own, Original stays as it is, and those that change the music most (1-3) still need a blind test. The numbers are a rough count in ten ProTracker songs, up to 3 minutes of each, and nobody has listened yet.

1. **Let notes ring out.** The Amiga had four voices, so a new note ends the one before it in that voice, whether it was over or not. Half of the notes (50 % in the middle song) cut off one that was less than 20 dB below the loudest sample, and 23 % cut off another instrument. Today the old one is gone in 1.5 thousandths of a second. It could die away by itself instead, as with the "new note action" of Impulse Tracker. *Risk:* mud, notes that rub against the next chord, and cuts that the composer meant.
   - **Can the notes tell which cuts were forced?** Only partly. 25 songs with 8 voices and more were squeezed into four, as a composer had to, in three different ways, since nobody knows how they did it. There the answer is known: a note was forced to stop if it goes on in the song as it was. `tools/research/squeeze.py` does this, 2 minutes of each song:

     | Which cuts to undo | How often it is right | Forced cuts found | Wrong sound, when it fades in 0.2 s |
     |---|---|---|---|
     | All of them | 32-40 % | 100 % | 55-68 % |
     | By another instrument, not looped and not turned down by the composer | 43-50 % | 35-40 % | 32-58 % |
     | And no voice was free, and the sample rang longer elsewhere (the first idea) | 44-65 % | 17-36 % | 24-54 % |
     | Or: and 0.1 s left to hear, and a third of its plays went on for longer | 60-63 % | 12-26 % | 36-37 % |
     | And the new note is softer than the old one | 73-81 % | 6-11 % | 18-20 % |

     The middle song of 25, for each of the three ways. Each way has songs where it goes much worse. Eleven clues weighed together, learned from the other songs, did no better: right in 67-83 % when 15 % were chosen.
   - **What it comes to.** The best rule is right in three or four of five, but in the ten Amiga songs it touches 0.5 % of the notes in the middle song, about 4 in a minute, and none at all in one. The loose ones reach 7 %, and are wrong nearly half of the time.
   - **What the test cannot say.** It calls a note wrong if it rings on where the song with many voices stopped it. The tail of a drum that rings on may well sound fine all the same, and only ears can tell. *Not built for all notes: much work for a few of them a minute. Built for drums on 27 December, see part 5.*
2. **A place for each instrument.** *Built on the same day, as the switch Fixed places; see part 4.*
3. **Echoes made by hand.** *Built on the same day, as the switch Distant echoes; see part 5.* 14 % of the notes repeat one from at most 12 rows before, at 70 % of its volume or less. Many of them are echoes that the composer wrote note by note. They could stand further back and be duller, as echoes are. *Risk:* taking an ordinary soft stroke for an echo, above all in drums.
4. **Peaks that were clipped.** *Tried on the same day, and not built.* Of 187 samples, 32 % have three points in a row at the limit, and 14 % have that for more than 0.5 % of their length. The missing tops can be guessed from the rest, and the methods [have been compared](https://arxiv.org/abs/2007.07663v2). It would help loudly mastered recordings too. *Risk:* square waves are meant to be flat and must be left alone.
   - **What was tried.** A larger count found three points in a row at the limit in 338 of 797 samples. Sounds that were whole were clipped on purpose, so that the answer was known, and the tops were guessed from the points around them (Janssen's method, with an autoregressive model).
   - **What it gave.** At the tops, the middle sample came 1.4-3.7 dB closer to the right answer. In the worst 5 % it was up to 20 dB further off than the flat top was. We cannot tell beforehand which samples those are, and a flat top is what the composer heard.
5. **Tone that follows the volume.** The ear hears less bass when the sound is turned down. [One gentle filter](https://www.smc2019.uma.es/articles/S2/S2_01_SMC2019_paper.pdf) can follow the ear's own curves. Live only, never in files. *Open:* how loud it really is in the room, which the program cannot know.
6. **The headphones' own colour.** It can be measured and evened out for each model. *Open:* where to find measurements that we may use, and how to choose the model.
7. **The head's shadow on the first echoes.** With headphones, the echoes from the walls already reach each ear at their own time and strength, but with the same tone in both. The voice itself is already duller in the far ear, and the echoes could be too. A small step. The room matters as well: sound seems to be less outside the head [the less the room resembles the one we sit in](https://research.facebook.com/file/1268695427274070/Towards-determining-thresholds-for-room-divergence--A-pilot-study-on-perceived-externalization.pdf).

8. **Hiss in looped recordings.** *Built on 27 December 2026.* See "Hiss that goes round" in part 2. *Still open:* breath and other hiss that belongs to a sound repeats itself in a loop as well. It could be replaced by hiss of the same strength that never comes again, so that nothing is lost and nothing repeats.
9. **A library of known samples.** The user's idea: many songs used the same sample disks (ST-01 and so on), so one that has been cleaned or found in a better version could be put right wherever it is used. Among 3092 samples in 181 ProTracker songs, 7 % are in another song exactly as they are, and 13 % share a piece with one, in 84 of the songs. A checksum alone would miss nearly half, so they have to be known by how they look inside. *Open:* where a better version comes from. Recordings of the old synths belong to somebody, so we could only ship what is free, or what can be calculated. Two FM basses from ST-01 are calculated today, see [what came of it](research-recreating-sounds.md#what-came-of-numbers-2-and-3). The rest is open.
10. **New treble with a truer colour.** *Tried on 27 December 2026.* The strength was settled: as the tracker had it. How much is tone and how much hiss was already nearly as good as it can be told from a sample; the first measure had exaggerated the error, by counting hiss that nobody hears. But hits were smeared in time, and that is mended. See "In time as well" and "Tone against hiss" in part 2.
11. **The old top for rebuilt synths.** The user's idea. A sample has treble above its own top that comes from the old player's steps, and a synthesizer has not, so a rebuilt bass sounds a little less open than the song did. It could be given as much treble as the sample had, without the noise. That is truer to how the song sounded then. *Open:* a choice below the switch, or always so. To be heard both ways. *Built, without a choice:* above the sample's top there are overtones that go on as they fell below, but never weaker than the old top was (see "Every sample with a clear tone").
12. **Better filters for the synths of MusicLine and AHX.** What did the slow computers make them do without? MusicLine shapes each waveform once a tick, about 50 times in a second, and the filter of AHX is a very simple sum. The 8 bits, the few points and the steps in sweeps are gone in Enhanced already. What is left is how the synths are built: a filter that runs all the time instead of being worked out for each tick, for one. *Risk:* the composer wrote for the sound of the simple one, so this needs a switch of its own.
13. **Many more sounds for the synthesizer,** and not only from FM. *Built for all that have a clear tone,* see "Every sample with a clear tone" above. What is still open is to find what made them, so that the noise goes too: see [research-recreating-sounds.md](research-recreating-sounds.md#not-the-same-but-freer).

From reading the formats and the players once more, on 28 December 2026. Of them only number 14 is begun:

14. **Soundtracker modules with 15 samples.** Built, and the same as the players of the Amiga in 32 songs from that time: see [The first MODs](#the-first-mods).
15. **Drums that never repeat in the synthesizers.** AHX, TFMX and MusicLine make drums of a short piece of hiss that goes round, and one hears it as a pitch. Longer hiss of the same colour would take that away. The same for the hiss in loops (point 8). *Risk:* some use the pitch.
16. **Sweeps and slides without steps.** The volume glides already. Filters, pulse widths and pitch slides still move 50 times a second in some of the formats, as they did then. Drawn as lines through the same places they would not buzz. Needs one more tick of looking ahead.
17. **An arpeggio as a chord.** Fast arpeggios stood in for chords in four voices. Each of the three notes could ring on a little when the next one comes. *Risk:* the buzz is what many love, so it must be a switch that is off.
18. **As soft as the old cards.** Clean plays the samples of PC songs brighter near their top than FastTracker 2 and the Ultrasound did (see part 8). A switch could give the old softness back for those who find the cymbals sharp.
19. **More formats.** [formats.md](formats.md) has the list. SidMon 2, Sonic Arranger and PreTracker make their sounds themselves and would gain most.
20. **Loops that stutter without a click.** *Built,* as Flowing loops (`src/engine/flow.rs`). *Heard by a listener* in `checknobankh`, 12 seconds in. Its string is a chord that goes round every 0.40-0.48 s. The tones in it have not turned whole times when the loop begins again (468.1, 235.5, 116.4 turns), so all of them jump at once, and it is 2-3 dB louder there. Click-free loops finds no click and leaves it. No other place in the sample fits either: the best is a third as long, and would be heard more. Now the loop is woven into a longer piece of its own parts: after a third to two thirds of a round it goes over to the place that is most like where it is, in about a tenth of a second, and never crosses the join.
    - **Measured** as how much the sound changes from one look of 1024 points to the next, 128 points on. In the two strings of `checknobankh` the join had 5.2 and 6.1 dB where 2.7-2.8 is usual, and now the most anywhere is 3.3 and 3.5.
    - **Which loops.** 0.18-2 seconds, loudness steady within 4 dB, the join at least 1.25 times as sudden as anything else, and no slow change on the way round. In a first trial on 917 loops of 2000-22000 points it took 311, and in 288 of them the greatest change fell by more than 15 %; the program leaves the others as they are. It finds something in 160 of 274 MODs, 62 of 209 XMs and 48 of 186 ITs.
    - **Not tried:** several readers at once, which would be broader, like a chorus.
21. **An analogue filter for Rebuilt synths,** as a switch below that one, off by default. A listener's idea. The colour of a rebuilt note comes from the strengths of its overtones, as measured in the sample, so a filter adds nothing to a note played as the sample was. It could do what fixed overtones cannot: open with a hard touch, follow the pitch, ring at its corner and distort a little when it is driven, as a ladder of transistors does. *Risk:* it is a guess about an instrument that nobody knows, so it needs listening.
22. **The same loudness for all songs,** as an option that is off by default. A listener's idea. Measured as [EBU R 128](https://tech.ebu.ch/docs/r/r128.pdf) and ITU-R BS.1770 say (`src/engine/loudness.rs`), from beginning to end and as the song is heard, with both gates and the true peak. *Built.*
    - **The meter:** within 0.06 dB in signals 1 to 5 of EBU Tech 3341, at four rates (0.1 is allowed). Peaks between the points in signals 15 to 23 are at most 0.15 dB too low (0.4 is allowed). Signal 21 found a mistake that the limiter had as well: a peak behind a low point was not looked at. Signals 6 to 14 were not tried: they have five channels, are recordings of others, or are for meters that move.
    - **What it is good for.** Without it, a song is brought to about -15 by its first 90 seconds in Original, without the gates. 26 songs were measured whole, 108 minutes in all, out of 40 from the listening list and by chance; the others had not come to an end when it was stopped (`how_even_songs_are`). In Original, 22 of them are within 1 dB of the middle one. In Enhanced they lie between -16.1 and -9.8 LUFS, and 19 are within 1 dB. `antimatter` begins softly and is 4.5 dB louder than the middle one. The limiter had something to do in 11 of the 26, and in two of them it held peaks down by more than 5 dB.
    - **-18 LUFS, and never above -1 dBTP.** At that level none of the 26 had to stay softer because of its peaks, so nothing is pressed together. EBU wants -23, which is for broadcasts and needs an amplifier turned up.
    - **The work** took 0.12 and 0.18 seconds for each second of music in two songs in Enhanced, on one core. So a song is measured while it plays, and the one after it as well, and the number is kept in `loudness.txt`. Until then it is brought to about -18 by the old way.

From questions of a listener, on 30 December 2026. Nothing of it is built:

23. **Room for each instrument.** Vesuri's `raunio` exists as a small MOD and as [the recording it was made from](http://www.jormas.com/static/music.html) (2002, 3:08), so for once there is an answer to look at. Enhanced has the colour right within 2 dB from 40 Hz to 4 kHz in the middle, and is 2-3 dB too soft above. What it lacks is what one hears first: between the strokes the recording falls by 16-23 dB below 1.5 kHz, where bass and arpeggio play alone, and Enhanced by 33-44 dB. More *Room* is not the answer. At 1 it falls by 28-37 dB, and the preset Wide Room comes to 23-32, but then the treble fills up as well, which the recording does not do. Its drums are quite dry and in the middle: their sides are 10-15 dB softer than ours above 1.5 kHz. The arpeggio and the speaking voice have a long room, most of it at the sides, 4 to 8 dB below them after 0.1 s and 17 to 19 dB after 0.5 s. So: long notes, melodies and voices into the room, drums dry and in the middle. The program can already tell them apart. *Risk:* one song is no rule, and it changes the places composers know, so it needs a switch and ears.
24. **Fades on a line.** A volume slide moves once a tick, 50 times a second, and stands still at the first tick of each row. A fade written as a volume in each row moves eight times a second or so. In 400 MODs drawn at random, 79 % have slides and 73 % have volumes written into a note that goes on. A step of the latter is 1 dB in the middle, but one of three is more than 2 dB and one of ten more than 8. Clean takes 1.5 ms for each step. Enhanced takes the whole tick, 20 ms, but only for steps of less than a quarter of full volume, and then waits for the next row. It could go on a straight line from row to row where three or more steps go the same way at even distance. Jumps up and down are meant as such and must stay: echoes, gates, tremolo. Needs one row of looking ahead.
25. **New treble without a hump.** Around the rate of a sample the old players left a mirror image of its bass. Clean and Enhanced keep it, in tune, for songs sound shut in without it (see "A top for Clean as well"). So the treble of a dark sample has a hump up there: in a string at 16.7 kHz two tones at 15.7 and 17.8 kHz, 26 dB below its fundamental in Clean as in Original, and 22 dB in Enhanced, for Balance lifts weak treble. An instrument falls evenly instead, as the overtones of Rebuilt synths do already. The same strength, spread evenly over 6 to 16 kHz, may sound more like one. In files of 96 kHz there is also about as much again above 24 kHz, where nobody hears it and Original has nothing. That could go without a loss.
26. **Pianos made again.** Put off on purpose. What was tried, why it sounded like a synth, and what to try next is in [research-recreating-sounds.md](research-recreating-sounds.md#what-a-listener-turned-down-and-why).
27. **One loudness for a whole album,** for recordings in FLAC, MP3, OGG and WAV. Today each file gets a loudness of its own: -18 LUFS with Normalize, and about -15 without it. So a quiet piece between two loud ones may be lifted towards them. [Eelco Grimm's advice to streaming services](https://www.grimmaudio.com/wp-content/uploads/Eelco-Grimm-Recommendation-for-loudness-normalization-by-Music-Streaming-services.pdf) (2017) is to bring the loudest track of an album to the target and let the others follow by the same amount, also when they are played in a mixed list.
    - **What it rests on:** 4.2 million albums at Tidal. In 2 % of them all tracks are equally loud. 38 people heard a mixed list of 24 tracks, the loudest and the softest of 12 albums, 7 to 10 LU apart, and 71 % preferred it so without knowing which was which. He advises against the average of the album, for then one loud track among soft ones plays louder than those of other albums. For a living room he wants -18 to -20 LUFS, so our -18 can stay.
    - **Where we would differ:** he only turns down, so that nothing clips. We also turn up, as far as the peaks allow. For an album, the track that allows least would have to decide for all.
    - **What has to be settled:** what an album is, for the program does not use its name in the files today. The same folder and the same album name may do. And all tracks have to be measured before the first one plays at the right level, or be estimated until then. Modules stay as they are, for most are songs by themselves.
    - **Not looked at:** how far apart the tracks of real albums are here, and what is lifted by how much. That comes first. His longer paper (AES 10268, 2019) costs money, and only its summary was read.

### A second look, 28 December 2026

What could still be won, in sound in general and in what the formats hold. Counted in 2,228 songs: 981 ProTracker MODs, 210 S3M, 601 XM and 436 IT, all that lie in two folders of one computer (`tools/research/count_formats.py`).

| | What | What was found | Work | Risk |
|---|---|---|---|---|
| 1 | **Both sides of samples in stereo.** *Built; see "Samples in stereo" in part 4* | 11 of the 436 IT songs have them (and 4 more files, made to test programs), and in 9 of these most samples are: `beyond the network`, `bookworm`, `rama gardens`, `the goblin returns`, `winterstar` and others. We read the right side and never play it, in any mode. In the widest samples of these songs the difference between the sides is as strong as what they share, so much of the music is missing. Impulse Tracker played the left side only, so Original stays | Medium | Small. How loud the two sides are together has to be settled |
| 2 | **Songs that begin softly are too loud.** *Built; see "How loud a song is" below* | See idea 22: the limiter holds peaks down in 11 of 26 songs, by more than 5 dB in two. Listening to pieces from the whole song, and not the first 90 seconds, would mend most of it for all who do not turn on equal loudness | Small | The tone of Balance hangs on the same pieces, and must not change unnoticed |
| 3 | **Hiss that never repeats** (ideas 8 and 15). *Built for loops, as Steady hiss; see "New hiss" in part 2. The drums of the synthesizers are as they were* | 1406 of 1861 long loops have steady hiss that comes round every 0.7 s in the middle one. In AHX, TFMX and MusicLine the drums are made of a short piece of hiss | Medium | Some use the pitch of it |
| 4 | **Truer tuning on the Amiga.** *Built, as True tuning; see "Notes in tune" in part 4* | Its notes are whole numbers, so 42 % of 1,868,297 notes in MODs are more than 3 cents off, 7 % more than 5, and a chord may be 8 cents out. Drawn to the right pitch, chords would beat less | Small | The composer heard it so. Off at first |
| 5 | **MP3: the likeliest numbers behind the rounding.** *Tried, and it gives nothing; see below* | The same thought that took the grit out of 8-bit waveforms. An MP3 tells for each tone between which two numbers it lay, and players take a fixed one. No listening test of it was found | Medium | Needs a decoder that gives those numbers |
| 6 | **Bass that follows the volume knob** (idea 5). *Built as a setting, see below* | [One gentle filter](https://www.smc2019.uma.es/articles/S2/S2_01_SMC2019_paper.pdf), confirmed in a listening test of its makers | Small | How loud the room is, nobody knows. Off at first, never in files |
| 7 | **Clipped peaks once more**, and the last 33 loops that click. *The peaks were tried and dropped, the loops are mended; see below* | See the table above | Medium | The worst cases stopped it last time |
| 8 | **Better copies of a known sample** (idea 9) | The same sample may lie in another song at a higher rate or with 16 bits. *Counted, and not built; see below* | Large | A wrong match changes the instrument |

**How loud a song is, and its tone** (`measure` in `src/engine/mod.rs`). Before a song plays, 90 seconds of it are heard in eight parts at once, which tells how loud to play it and what Balance has to do. They were the first 90 seconds. Now they lie as far apart as the song is long, and what is silent does not count, as EBU R 128 says. Held against all of the song from beginning to end, for 25 songs of seven formats taken by chance:

| Off by | First 90 seconds | Pieces from all of it |
|---|---|---|
| Loudness, middle song | 0.3 dB | 0.06 dB |
| Loudness, worst song | 5.3 dB too loud (`walking blindfold`, Basehead) | 0.9 dB |
| Songs more than 1 dB off | 7 | 0 |
| Tone, in the band that is furthest off, worst song | 1.9 dB | 0.4 dB |

So Balance does another thing than before in long songs whose beginning sounds different, and it is closer to what it is meant to do. *Kept.* *Test:* `a_song_is_measured_in_parts`. Measured with `how_near_the_quick_measure_comes`.

**Other numbers for an MP3** (tried on 29 December 2026, *not built*). An MP3 has whole numbers, and each stands for all tones between two borders. A copy of the decoder got other values for 1, 2 and 3, one set for those that stand alone and one for those among others as loud. Five songs were turned into MP3s of 128 and 192 kbit/s by LAME, and the values were chosen *with the original at hand*, so no guess can do better with as many of them. The error got 0.01 to 0.24 dB smaller, 0.09 in the middle, and at most 0.44 dB in one of 18 bands. Nobody hears that. LAME rounds up a little later than half way, which is the same thought at the other end. A calculation without a real encoder had promised up to 3 dB: it let each step be as coarse as the error just allowed, which puts the tones at the edges of their steps, and encoders do not work that way.

**The last loops that click** (`mend` in `src/engine/restore.rs`, part of Click-free loops). A loop that clicks was mended by letting its end turn into what comes before its beginning. A loop that begins where the sample begins has nothing there, and was left alone. Now the last 24 points are made anew by Janssen's method: a model of the loop with 64 numbers tells which points would surprise least between what is before them and the beginning of the loop.

- **How many.** In 1806 MOD, S3M, XM and IT songs there are 10,818 different loops of more than 1000 points. 2621 click, 2174 were mended before, and 232 more are now. The older count of 33 came from fewer songs.
- **What is still left:** 215. In 172 a drum is struck where the loop begins, or it is much louder or sharper on one side, and there the sudden step is the stroke itself. 43 did not get better.
- **On the way:** at first the drums were not told apart, and new points before a stroke would have made it softer. A test holds that now. And a first count of 26,180 loops was wrong, for it took in samples that have no loop.
- *Test:* `a_loop_that_clicks_is_mended_and_others_are_left_alone`. Counted with `loops_that_click`. *Heard by nobody yet.*

*Kept.*

**Bass that follows the volume knob** (`Bass` in `src/live.rs`, the switch Fuller bass, off at first). The ear hears less bass in soft music. By the curves of equal loudness in ISO 226, with 80 phon at full volume, one gentle filter at 80 Hz comes within 0.5, 0.8, 1.2 and 1.8 dB of what is missing when the volume is 10, 20, 30 and 40 dB down, from 31.5 Hz up. It lifts the bass by 5.5, 9.8, 13.4 and 16.3 dB, which is always less than the volume was turned down, so nothing can clip that did not before. Only the volume in the window counts, for nobody tells the program about the others. Never in files. *Test:* `bass_goes_down_less_than_the_rest`. *Heard by nobody yet.*

**Clipped peaks once more** (tried on 29 December 2026, *not built*). This time with A-SPADE, which keeps all that is known: what was not clipped stays, and a top is never below the limit. Five songs were clipped by 1, 3 and 6 dB, so that the right answer was known, in blocks of 85 ms. In the middle, the louder half of the tops came 5 to 7 dB closer to the right answer. But 18 to 25 % got worse than the flat top, and the worst 5 % by 5 to 10 dB. Giving up on tops that rise more than 6 dB or last longer than 2 ms did not help. [The research](research-clipping.md) had said before the trial that the worst cases should decide, so this is dropped, for samples too. What it rests on: 1.2 seconds from each of five songs as Wavelodia plays them, no records, and the method written anew from its description.

**Better copies of a known sample** (counted on 29 December 2026, *not built*). Of 39,431 different samples in 1806 MOD, S3M, XM and IT songs on one computer, two were held to be the same recording if they were cut alike and the phases of all their tones agreed by more than 0.95.

| | Samples | Songs |
|---|---|---|
| A better copy anywhere (at least 1.2 times the rate, or 16 bits for 8) | 505 | 286 |
| Treble alike too, and only in another song | 402 | 229 |
| of these, twice the rate or more | 100 | 75 |
| and what is new is above -30 dB, held against the whole sound | 37 | |
| 16 bits for 8, and the rounding is above -40 dB | 148 | |

So a new octave that might be heard comes to 37 samples, in at most 2 to 3 % of the songs, and Enhanced already puts treble there. To do it, the program would have to know all the songs on a computer, and a song would sound different with other songs beside it. Nor may we ship the samples. *What it does not count:* copies that were cut otherwise, and the songs in other formats. In 38 songs the better copy, of 40 samples, lies in the same song; that would need no other files, and has not been tried.

**Looked at, and not worth it now:**

- **New treble by AI.** A [survey from 2026](https://arxiv.org/abs/2605.16681) names many, and says that they may invent things and are slow. [The one for music](https://arxiv.org/abs/2601.14356) has 35 million numbers and has published no model of its own for music that we found, and [RESTORE](https://arxiv.org/abs/2609.28683) is 50 times as fast as the music, but on a graphics card.
- **A better reverb.** [Networks tuned by a computer](https://www.dafx.de/paper-archive/2023/DAFx23_paper_32.pdf) are less coloured than the usual ones in a listening test. Ours has not been held against them, which would be the first thing to do.
- **Slides without steps** (idea 16): samples already glide in Enhanced, volume and pitch both. What is left is in the filters and pulse widths of AHX and MusicLine.

*What was not seen:* the list of papers of DAFx 2025 and 2026 could not be opened, and only parts of the survey.

### A third look, 1 January 2027: less low-fi

The question was what still makes a sample sound like a sample of 8 bits and 8 to 16 kHz in Enhanced, and what could make a rebuilt synthesizer better. Some of it was counted, and the rest was read. *Nothing of it is built yet.*

| | What | What was found | Work |
|---|---|---|---|
| 1 | **Attacks in Rebuilt synths.** Take the first 30 ms apart with a window of only three turns, follow each overtone along its own curve, and look again | [Caetano and others](https://www.mdpi.com/2076-3417/6/5/127/htm) did so with 89 sounds of instruments: 5 dB closer in the attack than with overtones that die away, and 31 dB closer than the usual way. Twenty listeners heard no difference from the recording in 10 of 21 sounds. Attacks are where listeners still find fault with ours | Medium |
| 2 | **A filter that follows the key and the strength**, as on a synthesizer, in place of the even tilt we have | [Derenyi and Dannenberg](https://www.cs.cmu.edu/afs/cs.cmu.edu/Web/People/rbd/papers/csis98/csis98.htm) made a trumpet from spectra between four neighbours in pitch and strength. A song often has the same synth sampled more than once, or a long sample in which the filter moves | Medium |
| 3 | **Hiss in samples without a loop.** Less hiss and Steady hiss work on loops only | 2,405 of 5,479 clear single tones have no loop. In those of 8 bits, what lies between the overtones is 30 dB below the sound in the middle one, 8 dB above the rounding, and in 9 of 100 it is above 20 dB. Turn by turn a tone can be told from hiss also without a loop | Medium |
| 4 | **Treble that is hiss and nothing else.** In many loops the tone ends where the hiss of the recording begins, at 2 to 3 kHz. Overtones could go on from there, as they do above the top of a sample now | Not counted yet | Medium |
| 5 | **A more open top in PC songs.** Our new treble is as strong as the tracker's was, which is 6 to 12 dB below what real sounds have there | Measured before, see "Above the sample's top". It would need a switch of its own and somebody to listen | Small |
| 6 | **Tone, stroke and hiss apart in drums**, each with its own new treble | [Fierro and Välimäki](https://arxiv.org/abs/2210.14041) do it in two rounds, with long and then short windows, and listeners found it better than three others or as good | Medium |
| 7 | **Chords taken apart** into their notes, each rebuilt by itself | 527 of 17,701 sounds in our list are chords | Large |
| 8 | **Known synthesizers, one by one**, with their settings found by a search that spoils each guess as the sampler did before it compares | [Instrumental](https://arxiv.org/abs/2603.15905) got half the error with several voices out of tune and a floor of hiss. [A chorus](https://arxiv.org/abs/2601.04867) can be found the same way | Large, for each |

**What gives little,** and was counted or read about:

- **Overtones folded down by the sampler.** If a sampler had no filter, overtones above half its rate lie in the sample as tones that do not belong there. Of 1,200 clear tones it shows in one of 10 to 15, and there it is 37 dB below the sound in the middle one.
- **The rounding of 8 bits.** [The best method of 2025](https://arxiv.org/abs/2510.16813) was heard with 6 and 7 bits only, and its authors say nothing of 8.
- **Folding taken out again** has been done with several microphones, and a sample has one.
- **Networks that learn from music.** They make new treble closer to the real one, but they are large, and they may invent things.

*What it rests on:* 17,701 sounds from the songs on one computer, those that play most, and the papers named. Of the first paper only part of the page could be read, and one on the same subject (HAL) could not be opened.

### Others

- **UniverSR**, AI from 2025, a possible improvement for another time. In the paper it beats AudioSR and FlashSR on both music and sound effects. The code is MIT and the model CC-BY 4.0. It was begun on 26 December 2026 and stopped after five sounds, which is too few to judge it by.
  - **Time.** 33-39 seconds for each second of sound on a laptop without an Nvidia card, in 4 steps. So whole recordings are out of the question, but the samples of a song could be done once, for files only.
  - **Error from moment to moment**, the mean of the four new bands, as for AudioSR above:

    | | recycle | ding | notify | chimes | candee.it 10 | Mean |
    |---|---|---|---|---|---|---|
    | Ours | 5.2 | 11.0 | 12.4 | 7.8 | 8.4 | 9.0 |
    | UniverSR on our cleaned sample | 12.7 | 41.1 | 17.3 | 7.2 | 19.4 | 19.5 |

    It is mostly too soft. How much of the treble is tone was closer, 5-7 dB off against 6-10 dB for ours in the first four.
  - **How to feed it.** It judges by the last bit below the edge whether there was more above. Give it a rate of 12 kHz made with torchaudio's own soft filter from the cleaned sample at four times the rate. An 8-bit sample with a sharp edge is taken for a sound without treble, and the error is 30-40 dB. The authors make their test sounds from the real ones in the same way, and that filter lets a little of the real treble through, folded down. With such a perfect sample it came to 9 and 13 dB in two sounds where ours has 8 and 5.
  - **What is left to try:** more sounds, above all tones, bells and speech; more steps; and only the top of its sound above our own.
- **The music model from Universal** (2026). No public model found.
- **Ring modulation and gliding arpeggios** as optional effects.

## Run the measurements yourself

| Measurement | Command |
|---|---|
| Waveforms | `cargo run --release -p wavelodia-tools --bin wavetables` |
| Aliasing | `cargo run --release -p wavelodia-tools --bin aliasing` (add `best` or `max`) |
| The songs that found mistakes, once more | `tools/compare/compare_known.py PROGRAM FOLDER`; see [problem-songs.md](problem-songs.md) |
| Many songs against the original players | `tools/compare/compare_many.py KIND SOURCE SECONDS WORKERS SONGS OUT` |
| Where Clean is silent and Original is not | `tools/compare/compare_loudness.py PROGRAM SECONDS WORKERS SONGS OUT` |
| Restoring samples | `cargo run --release -p wavelodia-tools --bin restoring -- FILES.wav` |
| New treble in recordings | `tools/research/measure_crown.py PROGRAM FOLDER SONGS` |
| Loudness of recordings | `cargo run --release -p wavelodia-tools --bin level_recorded -- SONGS` |
| Loudness and speed | `cargo run --release -p wavelodia-tools --bin level -- SONG` |
| Which notes were cut off for want of a voice | `tools/research/squeeze.py DUMP_TRACKER 120 SONGS`, with songs of many voices |
| Size of FLAC files, and the time they take | `cargo run --release -p wavelodia-tools --bin flac_size -- RECORDINGS` |
| Every voice by itself, in Enhanced against Clean and against an older build | `tools/compare/each_voice.py PROGRAM SONGS --against OLD` |
| Times faster than the song, in its worst second | `cargo run --release -p wavelodia-tools --bin speed -- SONGS` |
| Playing on a crowded computer (Windows) | `cargo test --release --lib a_busy_computer_is_no -- --ignored --nocapture` |
| Movement in long notes | `cargo run --release -p wavelodia-tools --bin movement -- 25 SONGS` |
| Varied hits, early reflections, distant echoes, fixed places and click-free loops | `cargo run --release -p wavelodia-tools --bin improvements -- 15 SONGS` |
| Where each instrument gets its place | `cargo run --release -p wavelodia-tools --bin chairs -- SONGS` |
| All songs in a folder to the end | `cargo run --release -p wavelodia-tools --bin all_songs -- FOLDER LOG original` |
| What each enhancement does to five bands, and what pairs of them do | `cargo test --release --lib what_each_ -- --ignored --nocapture`, with `SONGS` set to a file of paths |
| Work for the processor in two builds, to begin a song and to play it | `tools/compare/compare_speed.py OLD NEW SONGS` |
| Presets | `cargo run --release -p wavelodia-tools --bin presets -- 5 SONGS` |
| Reverb and interpolation | `cargo test --release --lib -- --nocapture` |

With Rust's GNU toolchain on Windows, put `+stable-x86_64-pc-windows-gnu` right after `cargo`.

## Linux

The same code builds on both systems. All tests have been run on Ubuntu 24.04, including those that hold Original against the old players.

- **The sound is the same.** 36 songs in the three kinds of sound, saved on Windows and Linux and subtracted from each other: Original is the same in 35 of them, and the greatest difference of all is −126 dB, that is, the last bits. It comes from the two systems rounding sines and exponentials differently.
- **Through the sound card.** Ubuntu in WSL has no sound card, so ALSA sent the sound on to a small program that takes it in at the same speed as a sound card. No gaps. It has not been tried on a real Linux machine with speakers.
- **Sound cards without floating point** get 32-bit whole numbers, or 16 bits with dither, so that the rounding becomes an even hiss and not distortion.

## Sources

- [UniverSR](https://arxiv.org/html/2510.00771v1) and [the code](https://github.com/woongzip1/UniverSR)
- [Noise removal at 8 bits, 2021](https://ar5iv.arxiv.org/html/2010.16386) and [the version with phase, 2025](https://arxiv.org/html/2510.16813v2)
- [Reverb without colour](https://arxiv.org/html/2402.11216v2)
- [Stereo spreader with transients, DAFx 2024](https://dafx.de/paper-archive/2024/papers/DAFx24_paper_92.pdf)
- [Integrated wavetables, DAFx 2012](https://www.dafx.de/paper-archive/2012/papers/dafx12_submission_69.pdf)
- [The music model from Universal](https://arxiv.org/html/2601.14356v1)
- [Survey of methods for new treble, 2026](https://arxiv.org/abs/2605.16681)
- [libsamplerate, quality](https://libsndfile.github.io/libsamplerate/quality.html) and [Secret Rabbit Code](https://www.mega-nerd.com/SRC/)
