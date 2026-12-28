# Research: making sounds again

*Part of [the research](research.md). It belongs to point 9, "A library of known samples", in part 9 of [techniques.md](techniques.md).*

All the other techniques polish a sample of 8 bits and 8-16 kHz. This one asks whether the sound itself can be made anew: find what made it, and let that make it again, at full quality.

## Three kinds of knowledge

| We know | Then | What becomes of the missing treble |
|---|---|---|
| **Which recording it was** (a better copy exists) | Use it | It is right |
| **Which synth, but not the settings** | Search for the settings | It is right, if they are |
| **Nothing** | Describe the sound as tones and hiss | Still a guess, but noise, clicks and length can be mended |

The kinds differ more than the methods do. **Only the first two give back what was lost.**

## Where the old samples came from

[One collector](https://www.polynominal.com/Commodore-Amiga/soundtracker-st01-original-synthesizer-source.html) has compared the disk ST-01 with old synths. They name three sources, from the names and by ear, so take it as a lead and not as proof:

- **Roland D-50**: "Heaven" is Staccato Heaven, "TineWave" Tine Wave, "Pizza" Pizzagogo, "Jetes" Jete Strings, "Nightmare" Nightmare, and others.
- **Yamaha with four FM operators** (DX21, DX27, DX100): "Heifer", "FunkBass", "Koto", "DigDug" and more. Which of the machines it was cannot be told.
- **Casio CZ**: named, but without examples.

What that means for us:

- **FM can be calculated.** Sine waves, envelopes and a few dozen settings; nothing recorded is in it. [ymfm](https://github.com/aaronsgiles/ymfm) emulates Yamaha's chips under the BSD licence, among them the YM2151, which its list connects with the DX21, DX27 and DX100.
- **CZ can too.** Its "phase distortion" is a cosine read at uneven speed.
- **D-50 cannot, or only half.** Its attacks are short recordings that belong to Roland. The collector writes the same about sharing them.
- **[The disk's own text](https://aminet.net/mods/inst/st-01.readme) says nothing about rights,** and only guesses who made it.

### The sounds of ST-01 and our songs

*Counted on 27 December 2026.* All 126 sounds of [the disk](https://aminet.net/mods/inst/st-01.readme) were held against 9431 samples in 502 songs: a piece of 1024 points near the beginning, wherever it fits in a sound of the disk, however loud, and at half and twice the rate as well. Alike by 0.99 or more, 68 samples in 45 songs come from it. Below that the finds are no longer sure, for sounds that are nearly pure tones fit much else. Two of those, FaeryTale and Nice, were left out for that reason.

**Names do not tell.** In the ProTracker songs 17 of the finds have their old name and 35 have another, such as "sawsynth", "by barry leitch" or nothing at all. And of the 24 songs with a sample called "ST-01:" something, 11 have a sound of this disk.

The number is how many of our songs have it:

| What made it | How we know | Sounds |
|---|---|---|
| Yamaha with four FM operators | Compared by ear with the synth, [by the collector](https://www.polynominal.com/Commodore-Amiga/soundtracker-st01-original-synthesizer-source.html) | DigDug (2), HeavySynth (2), FunkBass, Heifer, Horns, Koto, MetalKeys, SixTease |
| The same | Told in [a forum](https://remix64.com/community/viewtopic.php?t=5708), or only the name | MonoBass (1), Alien, DXBass, DxTom, Perco, PopBass, TheEgg |
| Roland D-50 | Compared by ear with the synth, by the collector | Call (2), TineWave (1), Heaven, JahrMarkt2, Jetes, Mechanic1, NightMare, Pizza |
| The same | Told in the forum | Outlaw (1), DigiHarp |
| Casio CZ | The name | SineCZ |
| Roland Juno | Told in the forum | Chink, Klickorgan, PingBells |
| Korg, which one is disputed | The name | KorgBass, KorgBeau, KorgBow, KorgFilter, KorgString |
| Strings, not known | | Strings2 (6), Strings3 (4), Strings8 (4), strings6 (3), Strings1 (1), Strings7 (1), Strings4, Strings5 |
| Other tones, not known | | FunBass (3), SynBrass (3), Leader (2), Pulse (2), Shamus (2), AnalogString (1), Blast (1), Breath (1), DeepBass (1), Great (1), MonsterBass (1), PanFlute (1), RubberBass (1), SlapBass (1), SoftBass (1), Soundtrack (1), Squares (1), WowBass (1), Aligator, Asia, BigBow, Blubzing, Celeste, Cinema, Dangerous, Detune, DreamBells, EPiano, ExBells, FaeryTale, FilterBass, Gato, HallBrass, Hooman, JahrMarkt1, Licks, Magic, Marimba, Mechanic2, MuteClav, Nice, NoteMan, Organ, PolySynth, RichString, RingPiano, RoomBrass, Stabs, Steinway, Strange, Sweep, SynthPiano, SyntheBass, TechBass, Touch, TuneBass, Voices, WabberString |
| Drums | | HiHat2 (4), Shaker (4), HiHat1 (2), PopSnare2 (2), BassDrum3 (1), Claps1 (1), Snare5 (1), BassDrum1, BassDrum2, BassDrum4, Claps2, Claves, CloseHiHat, Conga, CowBell, ElecTom, PopSnare1, PopSnare3, Smash1, Smash2, Snare1, Snare2, Snare3, Snare4, SynClaves, WoodBlock |

- **What a synth can be calculated for** (FM and CZ) is in 5 of our songs, and what came from a D-50 in 4.
- **The strings are used most,** in 17 songs, and nobody knows what made them. For them there is only [the way without a known synth](#d-held-tones-without-a-known-synth).
- *What it does not say:* how it is in other people's songs. Ours are mostly from 1990 and later, and the disk is from 1987.

## A. Finding the same sample again

Before anything is made anew: is there a better copy? 13 % of the samples in our songs share a piece with one in another song, and a checksum misses nearly half.

The research is about harder things: a sample sped up and buried in a hip-hop track. The [graph network from ISMIR 2025](https://arxiv.org/abs/2506.14684) finds the right one with a mean precision of 44 %. **We do not need that.** Our copies are the same numbers, only cut, turned up, or at another rate. So:

1. Bring all to the same loudness, and find how often they repeat (`pitch`).
2. Compare a small print of each: the strength in 16 bands over 8 moments, relative to the pitch.
3. For the nearest few, move one along the other and compare the points themselves (cross-correlation through a Fourier transform). Above about 0.98 it is the same recording.
4. Of those that belong together, the best is the longest one with the highest rate and the most numbers in use. If two were rounded differently, both tell something: the true value lies in [both boxes](research-dequantization.md).

That is ordinary arithmetic and works on the songs one already has. **Nothing has to be shipped.**

## B. Drums and bells: modes

What is struck rings in a number of tones that each die away at their own pace:

```
s(t) = Σ_n a_n · e^(−d_n t) · cos( 2π f_n t + φ_n )  +  what is left
```

Four numbers for each mode. The best known way to find them is **ESPRIT**:

1. Put the sample in a matrix whose rows are the sample moved one point at a time (Hankel), about half as wide as the sample is long.
2. Split it by singular values. The strong ones are tones, the weak ones noise. **Here we know the noise:** 8 bits give a twelfth of a step squared, so the border need not be guessed.
3. Moving on by one point turns and shrinks each mode by a fixed amount. With `U` the strong vectors, without the last row (`U↓`) and without the first (`U↑`):

```
Φ = pinv(U↓) · U↑         its eigenvalues are  z_n = e^(−d_n/fs + i·2π f_n/fs)
```

4. With the `z_n` known, `a_n` and `φ_n` are an ordinary least-squares problem.

*The cost* grows with the third power of the length. 2000 points are easy, a whole sample is not, so it is split in bands first and each is thinned out.

Wells (JAES 2021) compares it with a simple relative: take the strongest peak in the spectrum, work out its four numbers from the shape of the peak, take it away, and go on. That was about as good on real sounds (rooms, in his case), much cheaper, and it needs no matrices. **Begin with that one.** A single look at the spectrum without taking away was useless.

**From graphics.** The people at SIGGRAPH do this to give sound to objects in films and games:

- Ren, Yeh and Lin (2013) start from **one recording** of something being struck. They find the modes, work out from them what the *material* is like, and keep what the modes cannot explain as a separate remainder. Then they can strike an object of another shape. (Known only from descriptions; the paper would not open.)
- DiffSound (SIGGRAPH 2024) finds material, thickness or shape by sending the error backwards through the whole calculation. It needs a 3D model and takes hours for each object. The losses are worth borrowing: first one that measures how far each tone must be *moved* (optimal transport), then the ordinary difference between spectra. The ordinary one alone does not know which way to go when two tones do not overlap.
- Wang and others, *Toward Wave-based Sound Synthesis* (SIGGRAPH 2018), calculate the pressure in the air around a moving object. **It does not start from a recording but from an animation,** and it is heavy: from half an hour to more than two days for each example of up to 11 seconds, on 32 to 640 processor cores. Beautiful cymbals and water, but not a way back from a sample.

*What modes give us:* no rounding noise, a sound that **rings out** where the sample was cut short (that is wanted in point 1 of part 9), any rate, and other pitches without the strange speed of a tape. *What they do not give:* treble that was never in the sample.

**What is left** after the modes is the hit itself and the hiss. Shier and others (2023) make drums of three layers: tones, filtered noise, and a network for the attack. Even with a trained network the third layer sounded like a comb filter at times. For us the simplest remainder is best: **the sample's own beginning, cleaned as today,** and the modes take over as it fades.

## C. FM and other synths: search for the settings

The research on this ("sound matching") has three camps:

| Way | Example | Finding |
|---|---|---|
| **A network that guesses the settings**, trained on random settings of one synth | InverSynth II, ISMIR 2023: a second network imitates the synth so that errors can be sent back; then a little more training on the one sound that is asked for | Best on all three synths tried, among them a DX7. On the DX7 86.7 % of the settings that are choices were right, 85.4-86.1 % for the older methods. [Code](https://github.com/inversynth/InverSynth2) |
| **The synth itself made so that errors can be sent back** | DDX7, ISMIR 2022: the frequency ratios are given, a network finds the envelopes. DiffMoog 2024 | DDX7 is good with a known patch, and the plain model of tones and hiss beat it on violin and trumpet. DiffMoog **did not settle for FM**, and calls finding frequencies this way an open problem |
| **Flow matching** | ISMIR 2025, on synths where several settings give the same sound | Several right answers are the normal case, so do not train on "the" right one |

**We can do something simpler, for we have few sounds and plenty of time.** The error need not be sent backwards at all; it is enough to try:

1. **The presets first.** If the collector is right, the sounds are factory presets. Play all of them at the right pitch and compare. That is a few hundred tries. Whether a list of factory settings may be shipped has to be looked into; that a user has one is another matter.
2. **Spoil the candidate in the same way.** This is the most important step, and none of the papers take it. Do not compare a sound of 44 kHz with a sample of 8 bits. Send it down to the sample's rate with its filter, set the loudness, round it to 8 bits, and *then* compare. What the sample cannot tell then does not count against anybody.
3. **Search** from the best few. For each of the 8 algorithms, a search that needs no slopes (CMA-ES) over ratios, levels and envelopes. Ratios are few and fixed, so take them one by one and leave the search to the rest.
4. **Measure** by the logarithm of spectra with several window lengths, from short to long, as nearly all of the papers do.
5. **Prove it.** With the right settings, nearly all points should end up [within half a step](research-dequantization.md#another-use-which-sounds-are-possible-at-all) of the sample, apart from phase and the noise of the old sampler. Hardly any other technique has such a hard test. If it is not met, the sound is *similar*, and similar is not good enough to put in somebody's song.

*What stands in the way:* chorus in the synth, noise from the sampler, that the sample may have been worked on, and that the free phase of the operators makes points differ although the sound is right.

## D. Held tones without a known synth

Strings, organs and voices: overtones of one pitch, each with its own strength over time, and hiss with its own. `pitch` and `curve.rs` have most of it for short loops already. The new treble comes from [the model of tones and hiss](research-new-treble.md). That is Enhanced as it is today, seen from another side, and I do not expect much more from it.

## A trial

| | What | Known answer | Good enough if |
|---|---|---|---|
| **1** | Ten drums and bells, by peaks that are taken away one by one | Real sounds, made into 8 bits | Less error than today's cleaning in the tail, and a listener does not prefer the sample |
| **2** | Ten FM sounds with random settings from an emulator, made into samples | The settings | The new sound at full rate is within 1 dB of the true one *above* the sample's own top |
| **3** | "FunkBass", "Koto" and "DigDug" from ST-01 | None | The points fit within the rounding |

2 before 3: if the search cannot find settings that we chose ourselves, it will not find Yamaha's. The whole trial can be done with tools outside the program.

### What came of number 3

*Tried on 27 December 2026, with a small FM synth outside the program: four operators, 8 algorithms, sines alone, about 30 numbers for a sound. The search goes from random tries to CMA-ES, and then changes one ratio or the algorithm at a time. 50-100 seconds on 7 threads for each sound.* Three sounds that our songs use:

| Sound | Waveform alike | Spectrum, middle / worst tenth | In songs |
|---|---|---|---|
| DigDug | 0.86 | 1.2 / 4.4 dB off | "purple bananas", "occ-san-geen" |
| MonoBass | 0.82 | 1.6 / 6.6 dB off | "vortex 42" |
| HeavySynth | 0.41 | 5.6 / 12.6 dB off | Not good enough to try |

- **None of them passes the hard test.** The points do not fit within the rounding. DigDug and MonoBass are *similar*, and by the rule above that is not enough to put them in somebody's song. Whether an ear can tell them from the disk has not been judged.
- **There is little to win where it works.** The top fifth of the sample's own band lies 45 dB below the rest in MonoBass and 47 dB in DigDug, where rounding to 8 bits alone gives 51 and 49. So hardly any treble was lost when they were sampled, and a new sound gives less noise, not a new top.
- **There is much to win where it does not work.** HeavySynth has its top fifth at −23 dB, and five of the six strings in our songs between −24 and −32 dB. Those are cut off in the middle of their treble.
- **HeavySynth is more than one voice.** One steady tone leaves 69 % of its power unexplained, two that are 2.6 cents apart 43 %, and three 26 %. That may be chorus, or two voices out of tune, and the small synth has neither.
- *What it does not say:* number 2 was not done, so it is not known how often the search finds settings that we chose ourselves. The ratios it found differ from one run to the next, so they are not Yamaha's settings. Nor were factory presets tried, or an exact emulator of the chip.

**So it is not built.** The next step would be the presets, through an emulator that is exact.

**If it works,** the program could ship settings instead of sounds: a few dozen numbers for each sample, and a small synth. That answers the open question in point 9, where a better version may come from without belonging to somebody else. In the song it belongs in Enhanced behind a switch, and only for samples that met the hard test.

## Sources

- **Read:** Wells, *Modal Decompositions of Impulse Responses for Parametric Interaction*, JAES 2021. [PDF](https://eprints.whiterose.ac.uk/id/eprint/176328/)
- **Abstract:** Sirdey and others, *Modal analysis of impact sounds with ESPRIT in Gabor transforms*, [DAFx 2011](https://dafx.de/paper-archive/details/FFUfGYL5vi45itmRbPWC4w): bands before ESPRIT, for struck objects. The nearest to our drums
- **Abstract:** Ren, Yeh and Lin, *Example-Guided Physically Based Modal Sound Synthesis*, ACM Transactions on Graphics 32(1), 2013
- **Read:** [DiffSound, SIGGRAPH 2024](https://arxiv.org/abs/2409.13486)
- **In part:** Wang, Qu, Langlois and James, *Toward Wave-based Sound Synthesis for Computer Animation*, [SIGGRAPH 2018](https://graphics.stanford.edu/projects/wavesolver)
- **Read:** Shier and others, [drums from tones, noise and attacks](https://arxiv.org/abs/2309.06649), 2023, with [code](https://github.com/jorshi/drumblender)
- **In part:** Barkan and others, *InverSynth II*, [ISMIR 2023](https://archives.ismir.net/ismir2023/paper/000076.pdf)
- **Read:** [DDX7, ISMIR 2022](https://arxiv.org/abs/2208.06169); [DiffMoog](https://arxiv.org/abs/2401.12570)
- **In part:** [The Inverse Drum Machine](https://arxiv.org/abs/2505.03337), drums out of a finished mix; [finding samples, ISMIR 2025](https://arxiv.org/abs/2506.14684)
- **Abstract:** *Audio Synthesizer Inversion in Symmetric Parameter Spaces with Approximately Equivariant Flow Matching*, ISMIR 2025; Masuda and Saito, ISMIR 2021; [finding samples, Sony](https://arxiv.org/abs/2510.11507); [survey of sound in graphics](https://arxiv.org/abs/2011.05538)
- ymfm was seen through a search only. The CZ and CMA-ES are described from general knowledge
