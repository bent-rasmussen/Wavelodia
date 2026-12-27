# Research: noise

*Part of [the research](research.md). What Wavelodia does today: "Removing noise" in [techniques.md](techniques.md), `src/engine/restore.rs` and the hiss in loops.*

## The problem

The sound is `X = S + D` at each place in the spectrogram (`S` the music, `D` the noise). Every classic method multiplies by a gain between 0 and 1 that depends on how far `X` stands above the noise. They differ in one thing: **how they find out whether a peak is music or chance.** Noise jumps about, so some places stick up in every frame. If those are let through, the hiss turns into short false tones, "musical noise", and that is worse to hear than the hiss was.

Two signal-to-noise ratios are used throughout:

- *a posteriori*: what is measured now, `γ = |X|² / v`, where `v` is the power of the noise
- *a priori*: what the music is believed to have, `ξ`. This one is guessed, and everything depends on how

## Ephraim and Malah: follow it over time

**The guess** ("decision-directed") mixes what the last frame came to with what is seen now:

```
ξ[p] = α · |G[p−1] · X[p−1]|² / v  +  (1 − α) · max(γ[p] − 1, 0)        α ≈ 0.98
```

**The gain** of 1984, with `θ = γ · ξ / (1 + ξ)` and Bessel functions `I0`, `I1`:

```
G = (√π / 2) · √( ξ / ((1 + ξ) · γ) ) · M(θ)
M(θ) = e^(−θ/2) · [ (1 + θ) · I0(θ/2) + θ · I1(θ/2) ]
```

For strong sound it becomes the plain Wiener gain `ξ / (1 + ξ)`, which is what Wavelodia uses.

Cappé (1994) explains why it works, and his findings are practical:

- **In noise `ξ` is a smoothed version of `γ`, and in music it follows one frame behind.** That smoothing, and not the Bessel functions, removes the musical noise. It works just as well with the Wiener gain. It does not work with power subtraction.
- **The swing of `ξ` in noise is proportional to `1 − α`.** With 0.98 it lies near −15 dB. With 0.998 it is lower still, and attacks are audibly damaged.
- **A sudden sound only gets through unharmed if it is stronger than about `1/(1 − α)`**, some 15 dB over the noise at 0.98.
- **A floor for `ξ` near −15 dB** hides the last musical noise and decides how much hiss is left: a steady, soft hiss sounds better than silence with chirps.

**Against ours.** Wavelodia uses α = 0.94, so it reacts faster and lets more chance through. Two rules of its own make up for that: `burst` lifts a place at once if it and its neighbours rise together, and `REGION` shuts a neighbourhood of 29 places whose mean is no louder than the noise. The lowest gain is 0.02 (−34 dB). That is lower than Cappé recommends, but rounding noise is so soft that nobody hears what is left of it.

## Block thresholding: judge areas instead of points

Yu, Mallat and Bacry (2008) give a whole block of places the same gain, from the mean over the block:

```
a = max(0, 1 − λ / (mean of γ over the block))
```

`λ` is chosen so that a block of pure noise survives with a probability of 0.1 %. The size of the blocks is chosen for each area by an estimate of the error that needs no right answer (Stein's): tall and short blocks at attacks, long and thin ones along held tones.

- Against power subtraction, Ephraim and Malah's gain was 0.3 dB better when some noise was left and 1.3 dB when nearly all was removed. Blocks gave a further 0.9 and 0.8 dB.
- 200 listeners compared them. Power subtraction got under 4 % of the first places. For music they preferred blocks over Ephraim and Malah.
- **A second pass** takes the result as the guess for a new Wiener gain, `ξ = |first result|² / v`. It added about 0.2 dB and removed the edges of the blocks.
- Listeners liked music with nearly all noise removed better than with some left.

Wavelodia's `REGION` is a simple form of the same idea with one fixed size.

## Several windows at once (iZotope)

A window of 512 points at 8 kHz is 64 ms. A long window tells close tones apart but smears attacks; a short one does the opposite. Lukin and Todd (AES 120, 2006) run the same noise removal with windows of several lengths side by side and choose between them:

1. Windows of 24, 48 and 96 ms are cleaned separately and put together in a spectrogram of 12 ms.
2. Below 4 kHz it is a mix of 48 and 96 ms, above it one of 24 and 48 ms. How sudden the sound is, judged by the energy in 24 critical bands, decides the mix.
3. In the other version, the window whose energy is gathered in the fewest places wins. For the sorted strengths `a_i` in an area of one critical band by 48 ms it is

```
S = Σ i · a_i / √(Σ a_i)        weight of each window ∝ 1 / S⁸
```

On guitar with castanets the noisy sound had 48.17 dB, the best single window 50.90 and the adaptive one 51.14. So **0.24 dB by numbers**; the point is what happens around the hits.

## Finding the noise

Not needed for rounding noise, since its strength is known: a twelfth of a step squared. It matters for hiss in recordings.

- **Speech presence** (Gerkmann and Hendriks, WASPAA 2011 and TASLP 2012). For every place, the probability `P` that there is something besides noise, assuming that it would then be 15 dB stronger. The noise is updated by `P · old + (1 − P) · |X|²` and then smoothed by 0.8. If the smoothed probability stays above 0.99, it is capped, or the estimate would be stuck for ever. Made for noise that changes; few things we play do.
- **Quiet places** (Li and others, ISMIR 2020). For old records, noise taken from the quietest stretches of the whole recording worked better than noise from its beginning. When a short piece of noise was made longer by repeating it, one could hear the repetition, so they shifted it at random and shook its phase a little.

Our own way for loops, the middle value over time and neighbours, is a relative of both.

## Networks

| Paper | What | Result |
|---|---|---|
| Li and others, ISMIR 2020 | U-Net on the spectrogram in two sizes, about 9 million numbers each, trained on real noise from old records | 3.4-3.7 dB better signal-to-noise, where the classic methods gave −0.5 to 0.1. Listeners: +50 points against +16. Under half a second of processor time per second |
| Moliner and Välimäki, ICASSP 2022 | Two U-Nets, the first one guesses the noise and the second one repairs | 13 listeners, middle score 90 against 40 for the classic ones. Records from 1902-1966 |
| Miranda and others, JAES 2025 | Diffusion for 78 rpm records | Abstract only |
| Zhong and others, WASPAA 2023 | One network for several kinds of damage | Speech |

The step is large, but for **crackling old records**, with noise of many kinds. Rounding noise is the opposite: even, soft and fully known. Nothing suggests that a network would be as far ahead there.

## Measured here

`tools/research/rounding_box.mjs`, 37 sounds from Windows made into 8-bit samples at 11-12 kHz, cleaned as `enhance` does it. Signal-to-noise in dB, and the difference from today:

| | Mean | Worst | Middle | Best |
|---|---|---|---|---|
| As it is | 38.11 | −8.45 | −4.24 | −0.38 |
| Window of 128 points | 41.50 | −2.19 | −0.77 | +0.39 |
| 256 | 41.91 | −0.92 | −0.41 | +0.26 |
| **512, as today** | 42.28 | | | |
| 1024 | 42.51 | −0.33 | +0.24 | +0.91 |
| 2048 | 42.53 | −1.55 | +0.24 | +1.61 |
| Mean of 256, 512 and 1024 | 42.40 | 0.00 | +0.12 | +0.23 |
| 1024 and [the box](research-dequantization.md#the-box) | 42.61 | −0.15 | +0.34 | +1.00 |
| Mean of three and the box | 42.47 | +0.01 | +0.19 | +0.54 |

- **512 is close to the best single length.** What is left to win by the window is a few tenths of a decibel.
- **The mean of three never lost anything** in these sounds. It is the simple cousin of what Lukin and Todd do, and costs three times the work.
- **Mind the sounds.** They are clean, bright tones of the kind that like long windows. Real samples with drums may prefer 512. Signal-to-noise does not tell whether noise is heard just before a hit, and that is the usual price of a long window.

## What I suggest

1. Try 1024 points and the mean of three in `tools/src/bin/restoring.rs`, on the real sounds used before, and look at the error in the 20 ms before hits as well.
2. A second pass as in Yu and others: a few lines, 0.2 dB in their paper.
3. Not a network for samples. For hissing recordings it would be the right tool, but nobody has asked for it.

## Sources

- **Read:** Cappé, *Elimination of the Musical Noise Phenomenon with the Ephraim and Malah Noise Suppressor*, IEEE TSAP 2(2), 1994. [PDF](https://www.di.ens.fr/olivier.cappe/Publications/Self-archive/ephma94.pdf)
- **In part:** Ephraim and Malah, IEEE TASSP 32(6), 1984. [PDF](https://malah.net.technion.ac.il/files/2017/12/Ephraim_Speech_Enhancement_ASSP84.pdf)
- **In part:** Yu, Mallat and Bacry, *Audio Denoising by Time-Frequency Block Thresholding*, IEEE TSP 56(5), 2008. [PDF](https://www.di.ens.fr/~mallat/papiers/AudioBlock.pdf)
- **Read:** Lukin and Todd, *Adaptive Time-Frequency Resolution for Analysis and Processing of Audio*, AES 120, 2006, paper 6717. [PDF](https://www.graphicon.ru/oldgr/en/publications/text/LukinTodd.pdf). **Abstract:** the same authors on musical noise, AES 123, 2007, paper 7168
- **In part:** Gerkmann and Hendriks, [WASPAA 2011](https://www.inf.uni-hamburg.de/en/inst/ab/sp/publications/paper-for-conf-pdf/2011-gerkmann-hendriks-waspaa-newpaltz-ny-usa-oct2011.pdf) and [TASLP 20(4), 2012](https://www.inf.uni-hamburg.de/en/inst/ab/sp/publications/paper-in-journals-pdf/2012-gerkmann-hendriks-ieee-transactions-on-audio-speech-and-language-processing.pdf)
- **Read:** Li and others, *Learning to Denoise Historical Music*, [ISMIR 2020](https://arxiv.org/abs/2008.02027)
- **Read:** Moliner and Välimäki, *A Two-Stage U-Net for High-Fidelity Denoising of Historical Recordings*, [ICASSP 2022](https://arxiv.org/abs/2202.08702)
- **Abstract:** Miranda and others, JAES 73(4), 2025, pages 220-230; Irigaray and others, AES conference on archiving, 2023 (tape noise); Zhong and others, [WASPAA 2023](https://arxiv.org/abs/2305.06701); Wichern and Lukin (iZotope), [WASPAA 2017](https://doi.org/10.1109/WASPAA.2017.8169996), title only
