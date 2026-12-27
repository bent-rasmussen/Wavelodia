# Research: rounding to 8 bits

*Part of [the research](research.md). What Wavelodia does today: "Removing noise" and "The simplest sound within the rounding" in [techniques.md](techniques.md), `src/engine/restore.rs` and `src/engine/curve.rs`.*

## The problem

An 8-bit sample has steps of `Δ = 1/128`. The true value of each point lies somewhere in a cell around the number, so what is known is not a value but **a box**:

```
|x[n] − q[n]| ≤ Δ/2        for every point n
```

There are endlessly many sounds in the box. The methods differ in which one they choose. Noise removal, as today, uses the mean strength of the error (`Δ²/12`) and does not look at the box at all.

## The simplest sound in the box

Záviška, Rajmic and Mokrý (ICASSP 2021) take the sound with the fewest frequencies:

```
minimise  ‖ A x ‖₁     so that  x is in the box        A = spectrogram
```

They try several solvers (Douglas-Rachford, Chambolle-Pock, and SPADQ, a relative of the [method for clipping](research-clipping.md)), with a Hann window of 8192 points and 75 % overlap.

- **No method wins everywhere.** SPADQ was good at 4 to 7 bits.
- **It gets worse if it runs for long.** After about 100 rounds signal-to-noise falls again, for the solution is pushed out to the walls of the box, where the true sound seldom is. The best place to stop was found with the right answer at hand, which nobody has in real life.

We tried it: 35 dB against our 38. The paper's own finding explains that. The noise removal of today aims for the *mean* of the likely sounds, and signal-to-noise rewards the mean; the simplest sound lies at the edge.

## With the phase as well

Kovanda and Rajmic (2025) use that a steady tone turns its phase evenly from frame to frame. Turn each frame back by the frequency found in the sample, and a tone stands still, so that the *difference* between frames is nearly empty:

```
minimise  λ · ‖ difference over time of the phase-corrected spectrogram ‖₁   so that  x is in the box
```

- 60 rounds; at 8 bits `λ` is 0.0002.
- **Signal-to-noise is still best with the older method.** The new one wins in a calculated listening score.
- People listened only at 6 and 7 bits.

## Networks

- Brauer and others unroll the solver into a network with learned steps: 15.06 dB became 18.90, against 16.85 for the solver itself. Speech, at far fewer bits than 8.
- With two versions of the same sound at different depths, [one paper](https://arxiv.org/abs/2409.08071) gets far more out, but we never have two.

**What is missing everywhere:** results at 8 bits against ordinary noise removal. Nothing found here contradicts our own measurement.

## The box

There is one safe thing to take from all this. After the noise removal of today, some points lie outside their cell, where the true value cannot be. Put them back:

```
y[n] ← min( q[n] + Δ/2, max( q[n] − Δ/2, y[n] ) )
```

**It can never make a point worse** if the sample was made by rounding: when the truth is in the cell and `y` is outside it, the nearest wall is closer to the truth than `y` was. That holds for every point by itself, so it needs no test to be true. How much it gives does, so it was measured (`tools/research/rounding_box.mjs`, 37 sounds, signal-to-noise in dB against today):

| | Worst | Middle | Best |
|---|---|---|---|
| Today and the box | 0.00 | +0.07 | +0.36 |
| Window of 1024 and the box | −0.15 | +0.34 | +1.00 |
| Mean of three windows and the box | +0.01 | +0.19 | +0.54 |

About 2 % of the points were outside.

**When the box is wrong.** The rule stands on how the sample was made.

- *Cut off instead of rounded:* the box is half a step off. In the test it did no harm (0.00 to +0.03 dB), since the whole sound is then half a step off anyway.
- *Turned up or converted after it became 8 bits:* the real steps are coarser than one number, and the true value can be outside. Such samples can be told by the numbers that never occur. Use the box only when nearly all numbers between the lowest and the highest are used, or make it wider.
- *Dither:* noise added before the rounding also puts the truth outside. Rare on the Amiga, as far as I know.
- *New treble:* the box is for the sample's own points and must be used **before** anything is put above its top.
- *16 bits:* no reason to.

## Another use: which sounds are possible at all

The box is also a test. A guess at the original, from `curve.rs`, from a cleaner copy in another song or [made again by a synth](research-recreating-sounds.md), can be rounded the same way and held against the sample. If more than a few points fall outside their cell, it is not the same sound.

## What I suggest

1. **Build the box** in `enhance`, before the new treble, behind the check for unused numbers. Little to win, almost nothing to lose.
2. **Do not try the phase version** for signal-to-noise; its authors say it does not help there. It would have to be judged by ear, and the noise is 40 dB down already.

## Sources

- **Read:** Záviška, Rajmic and Mokrý, *Audio Dequantization Using (Co)Sparse (Non)Convex Methods*, [ICASSP 2021](https://arxiv.org/abs/2010.16386)
- **Read, second version:** Kovanda and Rajmic, *Audio dequantization using instantaneous frequency*, [arXiv 2510.16813](https://arxiv.org/abs/2510.16813)
- **Abstract:** [a flexible framework, DAFx 2020](https://arxiv.org/abs/2004.11162); [speech, 2020](https://arxiv.org/abs/2003.04222); Brauer and Lorenz, [arXiv 1806.05823](https://arxiv.org/abs/1806.05823); [two observations](https://arxiv.org/abs/2409.08071)
- The papers use cells with a border at zero, and samples have a cell around zero. Taken over as it is, their box would be half a step off.
