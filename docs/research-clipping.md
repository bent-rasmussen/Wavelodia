# Research: clipping

*Part of [the research](research.md). What Wavelodia has tried: "Peaks that were clipped" in [techniques.md](techniques.md), part 9. A record that was mastered too loudly has the same damage.*

## The problem

Everything above a limit `θ` was cut flat. The points fall into three groups, and we know something about each:

| Group | What is known |
|---|---|
| **R**, below the limit | The value is right: `x = y` |
| **H**, at the upper limit | The value was at least that: `x ≥ θ` |
| **L**, at the lower limit | The value was at most that: `x ≤ −θ` |

A method that keeps to all of it is called *consistent*. Janssen's method, which we tried, uses only the first line. It treats the tops as [holes](research-clicks-and-gaps.md) and may well put a top *below* the limit, where it cannot have been.

## Why Janssen's method failed

The large comparison by Záviška, Rajmic, Ozerov and Rencker (IEEE JSTSP, 2021) saw the same as we did: it is good only when very little was clipped. Otherwise there are too few right points between the holes, and it can run away. Ours was 1.4-3.7 dB better for the middle sample and up to 20 dB worse in the worst 5 %. The paper gives only means, so **nobody there says how bad the worst cases are.**

## A-SPADE: the simplest sound that keeps to all three

The method that does well everywhere in the comparison. It looks for few frequencies, as with [rounding](research-dequantization.md), but lets in more of them step by step until the sound fits. For each block of 8192 points, with `A` a Fourier transform with twice as many places as points:

```
k = 1, u = 0, x = y
repeat
    z = the k strongest places of (A x + u), the rest set to 0
    x = put (A* (z − u)) back into R, H and L          (point by point, as in the table)
    if ‖A x − z‖ ≤ 0.1: stop
    u = u + A x − z
    k = k + 1
```

- "Put back" costs nothing: points in R get their old value, points in H at least `θ`, points in L at most `−θ`.
- When extremely much was clipped, letting `k` grow only every second round gave 1.2 dB more.
- The blocks overlap and are added, with a window as in our other tools.

## How they compare

| Method | Good at | Time for a second of sound (MATLAB) |
|---|---|---|
| A-SPADE, S-SPADE | Good everywhere | 14-64 s |
| ℓ1 with weights that grow as a parabola (treble costs more) | Best by listening score when much is clipped | about 20-60 s |
| Social sparsity (neighbours in the spectrogram count together) | Best signal-to-noise overall | about 2 min |
| NMF | Best listening score when little or some is clipped | 30 min |
| Janssen | Very little clipping only | 5 s to 16 min |

- **Weights taken from hearing failed,** and the plain parabola, which has nothing to do with hearing, was the best of them.
- **Putting the right points back at the end** helps when little was clipped. When much was, it makes new corners, and those are heard.
- Written in Rust with a fast transform this would be far quicker, but how much has not been tried.

## Networks

- **APPLADE** (ICASSP 2022): the loop above, with a small network (0.9 million numbers) that chooses which places to keep. About 2 dB over the best classic one, on speech. Networks *without* the loop failed completely on some sounds. The rule is worth remembering: let the network guess, and let the arithmetic keep it honest.
- **Diffusion** (CQT-Diff, ICASSP 2023, piano): far better when almost everything was clipped, **worse than the classic methods when little was**.
- **De-limiter** (Jeon and Lee, WASPAA 2023) treats what really happened to loud records: a *limiter* turns the sound down for a moment and does not cut it flat. The network guesses a gain between 0 and 1 for each point; 2.4-5.2 million numbers, signal-to-noise from 20.4 to 24.4 dB. Trained on a simple limiter it made real music worse; it had to be trained with a commercial one. No listening test.
- **Guitar distortion** (Imort and others, ISMIR 2022): networks beat A-SPADE by about 1 dB, but not by listening score.

So **ask first which damage it is.** Flat tops can be counted. If a loud record has none, it was a limiter, and none of the classic methods applies.

## Three things the papers do not deal with

1. **Sounds that are flat on purpose.** Square waves, and drums that somebody overdrove because it sounded good. The simplest test: where do the flat pieces lie? If they are as long as each other and come once in each period, and the points beside them *jump* to the limit, it is a pulse wave. A clipped top is reached by a slope, and the slope continues in the direction of the top.
2. **Finding the limit.** All assume that it is known. In a sample it is mostly ±127/128, but a sample can have been turned down after it was clipped. Look for a value with many points in a row at the edge of the range.
3. **What the composer heard.** In a tracker song the flat top *is* the sound. In Original nothing may be touched, and in Enhanced it is a matter of taste.

## What I suggest

A trial on **recordings** first, for there the clipping was hardly ever wanted. In a tool, not in the program:

1. Take our own songs, clip them by 1, 3 and 6 dB, and keep the right answer.
2. A-SPADE with blocks of about 50-190 ms. Only blocks with flat tops are touched; everything else stays bit for bit.
3. **Judge by the worst 5 %,** not by the mean. That is what stopped us last time.
4. **Rules for giving up,** for each top by itself: keep the flat top if the new one is more than, say, 6 dB over the limit, if the gap is longer than about 2 ms, or if the loop did not settle. Between "keep" and "use" the two can be mixed.
5. If the worst 5 % are still worse than doing nothing: drop it for good, samples included.

New tops need room. The song must be turned down by as much as they stick up, and that has to be told to whoever compares loudness.

## Sources

- **Read:** Záviška, Rajmic, Ozerov and Rencker, *A Survey and an Extensive Evaluation of Popular Audio Declipping Methods*, IEEE JSTSP 15(1), 2021, [arXiv 2007.07663](https://arxiv.org/abs/2007.07663), with [code and sounds](https://rajmic.github.io/declipping2020/)
- **In part:** [S-SPADE Done Right](https://arxiv.org/abs/1809.09847); [APPLADE, ICASSP 2022](https://arxiv.org/abs/2202.08028); [CQT-Diff, ICASSP 2023](https://arxiv.org/abs/2210.15228)
- **In part:** Jeon and Lee, *Music De-limiter Networks via Sample-wise Gain Inversion*, [WASPAA 2023](https://arxiv.org/abs/2308.01187), with [code](https://github.com/jeonchangbin49/De-limiter)
- **In part:** Imort and others, *Distortion Audio Effects: Learning How to Recover the Clean Signal*, [ISMIR 2022](https://arxiv.org/abs/2202.01664)
- **Abstract:** Emura and Harada, ICASSP 2021 (stereo and more channels); [VRDMG](https://arxiv.org/abs/2309.06934); [without right answers, 2026](https://arxiv.org/abs/2602.22279)
