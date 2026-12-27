# Research: new treble

*Part of [the research](research.md). What Wavelodia does today: "New treble" in parts 2 and 7 of [techniques.md](techniques.md), `src/engine/restore.rs` for samples and `src/engine/crown.rs` for recordings.*

## The problem

Above some frequency there is nothing. What was there is gone, so every method guesses, and there are two questions: **what** to put there (tones or hiss, and at which places), and **how strong** it should be. The names in the papers are *bandwidth extension* and *audio super-resolution*.

## Three ways

**Copy from below.** SBR, in AAC since the 1990s, moves the band just below the edge upwards and sets its strength from a few numbers sent along with the music. Wavelodia copies too, but has no numbers from the encoder and guesses the strength from how the sound falls.

**A model of tones and hiss.** Grumiaux and Lagrange (2023) describe the sound as overtones of one pitch plus filtered noise, and a small network guesses how strong each part goes on:

```
y(t) = Σ_k A_k(t) · sin( 2π k f₀ t )  +  noise filtered by H(f, t)
```

Only what lies above the edge is used; below it the sound itself stays. It needs one clear pitch. That suits the samples of a tracker better than the mixes most papers work with.

**Generate it.** Networks that were trained on much music: AERO, AudioSR, BABE, Apollo. See also [generative restoration](research-generative.md).

## What they come to

| Paper | What | Result |
|---|---|---|
| Grumiaux and Lagrange | Tones and hiss, 2 → 8 kHz | Error in the spectrum on four collections: 5.7-10.0, copying (SBR) 8.8-13.0, a large plain network 14.0-26.8 |
| AudioSR, ICASSP 2024 | Diffusion, 2-16 kHz → 24 kHz | Listeners like it better than its numbers suggest. **No comparison with copying** |
| AERO | 11 → 44 kHz music | 84 of 100 with listeners |
| BABE | Diffusion that also finds the edge itself | Old records: middle score 64 of 100. A minute for 8 seconds on a very large graphics card |
| Apollo, 2024 | Repairs MP3 of 24-128 kbit/s, 16.5 million numbers | 16.0 dB against 12.9 for the MP3; calculated listening score 4.12 against 3.29. [Code](https://github.com/JusperLee/Apollo) |
| Lattner and Nistal, 2021 | Repairs MP3 with a GAN | Listeners preferred it at 16 and 32 kbit/s. **At 64 the MP3 itself was better** (2.92 against 2.65) |
| Mean shift, ISMIR 2026 | The mean difference between good and bad, inside an autoencoder | Close to large models, with no training. The gap was much smaller than they had expected |

What I take from it:

- **Copying is a strong opponent by numbers,** and several papers leave it out. In our own tests ours had 6-7 dB of error against 11-13 for AudioSR, and that agrees.
- **By ear it is another matter.** In Grumiaux and Lagrange copying did well in the numbers, and yet listeners gave it low scores. Probably because plain SBR puts tones where they do not belong. Ours moves by whole overtones, so that finding does not simply carry over, but it says that *our numbers do not prove that ours sounds good.*
- **Above about 64 kbit/s, leave the MP3 alone** below its edge. The damage is smaller than what the repair does.

## The strength is most of it

What we found ourselves (what is left between the new treble and real recordings is mostly its strength) fits the literature: the encoder in SBR sends nothing *but* the strength and how much is hiss. For samples the question is settled in Wavelodia, as strong as the tracker had it. For recordings the guess from the slope remains.

## MP3 at low rates: the holes

At 64 kbit/s our error is 15-33 dB, against 4-14 elsewhere. The encoder runs out of bits and switches whole bands off for a moment, just below its edge. `crown.rs` takes its treble from there, so the holes go along upwards and are heard twice.

**Fill the source before it is copied,** and leave the recording itself alone:

1. Split the band that is copied into pieces about a third of an octave wide, and follow the strength of each in time.
2. A hole is a piece that falls by more than about 20 dB from one frame to the next *while the pieces below it do not*, and comes back within about 100 ms.
3. In a hole, hold the strength from before it, falling slowly, and use noise of that strength as the source. AAC has the same trick under the name of perceptual noise substitution.
4. A real stop in the music has all pieces fall at once, and must not be filled.

That should be possible to measure with `tools/research/measure_crown.py` as it is, by the row for 64 kbit/s.

## Measuring better

The survey of 2026 points out what we have seen too: the usual measure, the distance between spectra, fails for sound that is made up. Hiss that is right in every way except the exact points gets a bad mark. For our own tests:

- **Real encoders and real old samplers** to make the test sounds, not a perfect filter. Much of what looks good in papers falls apart there. (UniverSR did that in our hands.)
- **Strength in each band over time,** as we do, *and* how much of it is tone, *and* the correlation with the band below in time.
- **A blind test with the right answer hidden among the sounds,** and the sound without treble as the lower anchor (MUSHRA). Copying, the tracker's own images and any AI as further rows. With 8-10 sounds one listener can do it in half an hour.

## What I suggest

1. The holes, as above.
2. One blind test of ours against AudioSR or UniverSR, on the same ten samples, before more time goes into the numbers.
3. No network in the program. The best of them are large, slow without a graphics card, or both.

## Sources

- **In part:** the survey, [arXiv 2605.16681](https://arxiv.org/abs/2605.16681), 2026
- **Read:** Grumiaux and Lagrange, *Efficient bandwidth extension of musical signals using a differentiable harmonic plus noise model*, [arXiv 2311.07363](https://arxiv.org/abs/2311.07363). The text and the table disagree about the size and speed of the models, so those are left out here. The listening scores were seen in a summary only
- **In part:** [AudioSR, ICASSP 2024](https://arxiv.org/abs/2309.07314); [AERO](https://arxiv.org/abs/2211.12232); [BABE](https://arxiv.org/abs/2306.01433); [Apollo](https://arxiv.org/abs/2409.08514); [Lattner and Nistal](https://arxiv.org/abs/2207.01667); [mean shift, ISMIR 2026](https://arxiv.org/abs/2608.03721)
- **Abstract:** [BEHM-GAN](https://arxiv.org/abs/2204.06478). The papers on bandwidth found from WASPAA 2025 are about speech, such as [Büthe and Valin](https://arxiv.org/abs/2412.11392)
- SBR and noise substitution are described from general knowledge, not from a source that was looked up
