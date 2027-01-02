# Research: clicks and gaps

*Part of [the research](research.md). What Wavelodia does today: "Click-free loops" in [techniques.md](techniques.md), `mend` in `src/engine/restore.rs`.*

## The problem

A click is a few points that are wrong. Mending it takes two steps that have nothing to do with each other: **find** the points, and **make new ones** from what is around them. A gap is the same with the first step already done.

## Making new points: Janssen's method

From 1986, made at Philips for the CD, and still the one to beat for short gaps. It says that each point can nearly be told from the `p` points before it (an autoregressive model, AR):

```
e[n] = s[n] + a₁ s[n−1] + a₂ s[n−2] + … + a_p s[n−p]        e is small
```

Neither the model `a` nor the missing points are known, so they take turns:

1. Set the missing points to zero.
2. **Find the model** from the whole stretch, missing points included (autocorrelation and Levinson-Durbin, or Burg).
3. **Find the points** that make `Σ e²` smallest with that model. Write all the equations as `A s = e`, where every row of the matrix `A` is the model moved one point along, and split its columns in those for unknown (`u`) and known (`k`) points:

```
s_u = −(A_uᵀ A_u)⁻¹ · A_uᵀ · A_k · s_k
```

4. Back to 2, a few times.

`A_uᵀ A_u` is small (as many rows as there are missing points), symmetric and has the correlation of the model on its diagonals. For one gap in a row it is solved by Levinson in the square of the length. No large matrix is ever needed.

**How long can it be?** The authors' paper from ICASSP 1985 gives up to 32 points at 44.1 kHz without audible error for music, and up to 100 at 8 kHz for speech. Later work goes much further with larger models:

| Question | Finding (Mokrý and Rajmic, EUSIPCO 2025) |
|---|---|
| How many points around the gap? | 4096 on each side |
| How large a model? | Up to `p` = 2048; more gave nothing |
| One gap at a time, or in overlapping pieces? | One gap at a time, best in the listening test |
| How long does it take? | 11.5-16 s for 7 s of sound with gaps, in MATLAB. Guessing forwards and backwards and fading between takes 0.15 s |

**Against everything else:**

- *Audio Inpainting, Revisited and Reweighted* (TASLP 2020): unsurpassed up to about 25 ms, and by a calculated listening score over all lengths tried.
- A diffusion model with 242 million numbers (Moliner and Välimäki, JAES) is equal at 50 ms, better from 100 ms, "good" up to 200 and "fair" at 300. Trained on classical music only.
- "Janssen 2.0" (EUSIPCO 2025) has gaps in the spectrogram instead of in time, and takes 10-20 minutes per sound.

## Finding the clicks

- **By the model** (Godsill and Rayner). Run the sound through its own AR model. Music nearly vanishes, and a click stands out in what is left. Everything above a threshold, such as 4-5 times the usual, is a click. The usual must be a middle value, or the clicks raise their own threshold.
- **By how sudden it is.** The second difference `s[n−1] − 2 s[n] + s[n+1]`, as in the free program Gnome Wave Cleaner and in our own `step`.
- **By a network** (Wolff, Mignot and Roebel, ISMIR 2021). 27 million numbers, clicks of 1-3 points. It found and was right about 99.5 % (F1), against 84.6 % for the detector in Essentia. The interesting part is *where* the old detector fails: in **electronic music**, where only 80 % of what it found was wrong points, for the clicks are part of the music.

That is our situation exactly. A tracker sample with a click in its middle most likely has it because somebody wanted it. **Do not look for clicks inside samples.** The seam of a loop is different: there we know where to look, and that nobody recorded it that way.

## What Wavelodia could use

**Seams that `mend` cannot do.** Today the end of the loop fades into what came *before* its start. That needs at least 8 points there, a loop of at least 1000 points, and that the two are alike. A loop that begins at the start of the sample gets no help at all.

With Janssen's method the seam is a gap in a sound that goes round:

1. Put three turns of the loop after one another.
2. Take away `g` points around the middle seam, for example 16-48 (2-6 ms at 8 kHz), well inside the range where the method is best.
3. Find the model from the turn itself, `p` = 32-128, and make the points.
4. Write them back at the end and the beginning of the loop. The length stays, so the pitch does too.
5. **Keep it only if `step` falls,** the same test as today, and if the new points are no louder than the turn is.

*What it does not cure:* a loop whose two ends have different loudness or colour. Then there is no click left, but still a bump once in each turn. Fading, as today, is better there, so try both and keep the smoother.

*A cost to weigh:* the first time through, the beginning of the sample must stay as it was. `mended` already keeps two versions apart.

**Recordings with scratches.** The whole chain (finding by the model, mending by Janssen) is some 200 lines without libraries. But a program that plays files should not guess that a record is scratched, so it would have to be a switch, and nobody has asked for it.

**Measured here** (`tools/research/seam_janssen.mjs`), on one made-up loop of 2000 points with six overtones and a little hiss. How far the new points are below the sound, in dB, after five rounds:

| Points taken away | `p` = 32 | 64 | 128 |
|---|---|---|---|
| 16 | 30.0 | 33.5 | 34.4 |
| 32 | 24.6 | 33.1 | 34.8 |
| 48 | 14.5 | 26.1 | 32.5 |

So `p` should be 2-3 times as large as the gap. It only shows that the method and the equations hold; real loops are less even.

## What I suggest

1. Count how many loops in the collection click (`CLICK` = 4) and are refused by `mend` today, and why. If it is only a few, stop here.
2. Build the seam as above in a tool first, on clean loops with a seam that was spoiled on purpose, so that the answer is known.

## Sources

- **In part:** Veldhuis, Janssen and Vries, *Adaptive Restoration of Unknown Samples in Certain Time-Discrete Signals*, ICASSP 1985. **Not read:** the longer version, IEEE TASSP 34(2), 1986, [DOI](https://doi.org/10.1109/TASSP.1986.1164824)
- **Read:** Mokrý and Rajmic, *Tweaking autoregressive methods for inpainting of gaps in audio signals*, [EUSIPCO 2025](https://arxiv.org/abs/2403.04433), with [code](https://github.com/ondrejmokry/InpaintingAutoregressive)
- **In part:** [Janssen 2.0](https://arxiv.org/abs/2409.06392); [Audio Inpainting: Revisited and Reweighted](https://arxiv.org/abs/2001.02480); [Diffusion-Based Audio Inpainting](https://arxiv.org/abs/2305.15266)
- **In part:** Wolff, Mignot and Roebel, *Audio Defect Detection in Music with Deep Networks*, [ISMIR 2021](https://arxiv.org/abs/2202.05718)
- **Read:** [the mathematics behind Gnome Wave Cleaner](https://gwc.sourceforge.net/gwc_science/node7.html)
- **Not read:** Godsill and Rayner, *Digital Audio Restoration*, Springer 1998, the standard book
