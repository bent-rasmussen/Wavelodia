# Research: taking a mix apart

*Part of [the research](research.md). Wavelodia today: "A recording is a finished mix. The voices cannot be separated again without large AI models, so everything happens to the sum" (part 7 of [techniques.md](techniques.md), `src/engine/polish.rs`).*

That is still true, but the models have become so good and so small that it is worth knowing where the border is.

## The problem

`x = voice + drums + bass + the rest`, one or two channels in and four out. No classic method does it well. All that follows are networks, trained on songs whose tracks are known, nearly always MUSDB18 (150 songs). The usual score is SDR in dB: how far what comes out lies from the right track.

## How they work

**In the spectrogram, band by band** (Band-Split RNN, BS-RoFormer). The spectrum is cut into some 60 bands, narrow in the bass and wide in the treble, for an overtone of the bass and a cymbal need different care. Then one layer looks along time within each band, and the next across the bands at each moment, turn and turn about, 6-12 times. What comes out is a mask, a complex number for each place in the spectrogram, that is multiplied on the mix. iZotope tells that RX uses networks of this kind.

**In time and spectrogram at once** (HT Demucs). Two U-Nets side by side, one on the wave itself, one on the spectrogram, that look at each other in the middle.

**While it plays** (HS-TasNet and others). Short pieces, and nothing that looks ahead.

## Where they stand

| Model | Size, million numbers | SDR, dB | Speed |
|---|---|---|---|
| [BS-RoFormer](https://arxiv.org/abs/2309.02612), ICASSP 2024 | 72-93 | 9.8; 12.0 with more songs | Needs a graphics card |
| [Moises-Light](https://arxiv.org/abs/2510.06785), WASPAA 2025 | 5 for each track | 10.0 | |
| [HT Demucs](https://arxiv.org/abs/2211.08553), ICASSP 2023 | | 7.5; 9.0 with more songs, tuned for each track | About 1.5 times the length of the song on a processor; the tuned one four times slower |
| Band-SCNet, Interspeech 2025 | 2.6 | 7.8 | 92 ms behind |
| [RT-STT](https://arxiv.org/abs/2511.13146), 2025 | 0.4 | 5.2 | 23 ms behind |
| [HS-TasNet](https://arxiv.org/abs/2402.17701), ICASSP 2024 | 42, or 16 | 4.7, or 4.5 | 23 ms behind. On a laptop processor 4-9 ms of work for each 23 ms, or 2-4 ms for the small one |

- **What the numbers mean by ear.** In the HS-TasNet paper listeners gave it 37 of 100, and Demucs, some 3 dB better, 66. So 5 dB is a toy, and 9-10 dB is useful.
- **The errors.** Something of the others is left in each track, mostly as watery treble. BS-RoFormer is described as sharp, with pieces missing. MSG (ISMIR 2022) lets a second network mend that afterwards; listeners preferred it for bass and drums but not for the voice.
- **The errors vanish in the sum.** If the tracks are added again without change, one gets nearly the mix back (exactly, if what is left over goes to "the rest"). The less each track is changed, the less one hears.

That last point decides what it can be used for.

## What it could give

Today `polish.rs` gives the whole mix the same treatment. With four tracks:

- **Hits** (`punch`) on the drums only, so that the voice does not jump along.
- **Bass** tightened without the bass drum pulling at it.
- **Room** on voice and the rest, with a dry bass.
- **New treble** made from each track by itself: hiss from drums, tones by whole overtones from the voice. Moving tones in a mix is impossible today, since there is no single pitch (`crown.rs` holds single tones down for that reason).

All of it gentle, 1-3 dB, and as a difference: `out = recording + Σ (treated track − track)`. If nothing is done to a track it adds nothing, so the recording stays bit for bit in the places that are left alone. That is the rule we already follow in the output stage.

## A trial that costs almost nothing

**We have something the researchers lack: any number of songs with known tracks.** Wavelodia can play each voice of a tracker song by itself. So:

1. Play ten songs as four tracks (drums, bass, lead, the rest) and as a mix.
2. Take the mix apart with HT Demucs outside the program.
3. Treat (a) the right tracks, (b) the separated ones, (c) the mix as today.
4. If one cannot hear that (a) is better than (c), stop. No separation can be better than the right answer. **This step needs no AI at all and can be done today.**
5. If it is, see how much of the gain is left in (b).

One reservation: the models learned from songs with singing and real instruments. Tracker music is strange to them, and real recordings will come out better than this test says.

## If it is to be built

- **Files, not live.** Take the song apart once, in the background, and keep the result. HT Demucs takes about as long as the song and a half on a processor.
- **The runtime.** The model as ONNX, run by onnxruntime through a Rust library, or a separate program that is fetched only by those who want it. The second keeps Wavelodia small.
- **The licence is not clear.** The code of Demucs is MIT, and copies of the model are labelled so as well. But [it is disputed](https://huggingface.co/adefossez/HTDemucs/discussions/1) whether that covers the weights, since the songs behind them were given for research. The project was archived on 1 January 2025. Do not ship the weights before that is settled.

## Sources

- **In part:** BS-RoFormer, HT Demucs, Moises-Light and RT-STT, linked in the table
- **Read:** Venkatesh and others, *Real-time Low-latency Music Source Separation using Hybrid Spectrogram-TasNet*, ICASSP 2024
- **In part:** [MSG, ISMIR 2022](https://arxiv.org/abs/2208.12387)
- **Abstract:** [Mel-RoFormer](https://arxiv.org/abs/2310.01809); Band-SCNet; separation by flow matching, training without right answers and FasTUSS, all at WASPAA 2025; [separation in real time on small processors](https://arxiv.org/abs/2609.12201)
