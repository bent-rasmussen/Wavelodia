# Research: generative restoration

*Part of [the research](research.md). What Wavelodia has tried: AudioSR and UniverSR in [techniques.md](techniques.md).*

The other documents take one kind of damage each. Here one large model has learned what music sounds like, and makes a clean piece of music that *fits* the damaged one.

## How it works

**Diffusion.** The model is trained to take a little noise out of music. Start with pure noise, let it do that 10-50 times, and out comes music that never existed. To restore something, pull it at each step towards what is known:

```
x ← x + step · [ what the model thinks is more like music ]  −  step · ζ · gradient of ‖ y − D(x) ‖²
```

`y` is the damaged sound and `D` the damage: a filter, clipping, a hole. The beauty of it is that the same model does all kinds of repair, by changing `D`. If `D` is not known, it can be guessed along the way ("blind"): BABE finds the edge of the treble like that, BABE-2 (DAFx 2024) a whole tone curve.

**Straight through.** A network is fed damaged music and must return the good one. One step instead of fifty. Trained with a second network that tells real from made (GAN), or without.

**Flow matching.** A newer relative of diffusion that needs about 10 steps.

## What they come to

| Paper | What | Result |
|---|---|---|
| Lemercier and others, IEEE Signal Processing Magazine | Overview of diffusion for restoring | Gives *plausible* answers. Slow, and invents things when the noise is stronger than the sound |
| [BABE-2](https://arxiv.org/abs/2403.18636), DAFx 2024 | Caruso and Melba from 1910 | Fuller sound. The authors say themselves that it puts consonants in places where they do not fit the words, and that Melba's voice gets another colour. No listening test |
| [Music restoration challenge](https://arxiv.org/abs/2601.04343), ICASSP 2026 | Mixed and mastered songs back to clean tracks | **The winner was no generative model** but separation networks one after another with a plain error to learn from. Cleaning the training songs helped more than having more of them. Bass 4.6 dB, percussion 0.3 |
| [LOUDAR](https://arxiv.org/abs/2608.01972), ISMIR 2026 | The damage is described inside an autoencoder, and diffusion keeps the answer to what music sounds like | [Apollo](research-new-treble.md) better by numbers, LOUDAR by listeners |
| [End-to-end restoration of old music](https://arxiv.org/abs/2610.00607), Sony and others, 2026 | Flow, 40 million numbers, 10 steps | [Code](https://github.com/SonyResearch/historical_music_restoration) |
| [RESTORE](https://arxiv.org/abs/2609.28683), 2026 | Six tracks out, **with hiss, attacks and new treble each on their own** | 42 million numbers, fast on a large graphics card. No listening test |
| [AnyEnhance2](https://arxiv.org/abs/2612.37562), 2026 | 470 million numbers, speech and singing | Listeners' score from 2.6 to 4.1, but a program that writes down speech understood it no better than before. The authors advise against it for archives |

## Three lessons

1. **It sounds better and is less true.** Numbers and listeners point in opposite directions again and again. AnyEnhance2 says it most plainly: clearer sound, not one word more.
2. **Simple and well fed beats clever.** The challenge was won with plain training and clean material.
3. **Keep apart what was there and what was added.** RESTORE gives the new treble and the repaired attacks as tracks of their own, with a knob for each.

## For Wavelodia

The third lesson is one we already live by: *only what it adds is put on top of the untouched recording.* It could go further. If each addition (new treble, hits, output stage, room) were kept as a layer until the last sum, two things would follow almost for free:

- **"What was added"** as something to listen to by itself. The best way to find out whether an improvement does harm.
- **A knob for each layer** that really turns down only that.

Generation itself does not fit now:

- *The time.* Our own trial of UniverSR took 33-39 seconds for each second of sound, and AudioSR 3-8 minutes for each sample.
- *The sounds.* Trained on finished music, not on a bass drum of 0.2 seconds at 8 kHz. Our numbers say the same.
- *The promise.* Original is exact, and Enhanced is "the same song, better". A model that puts in notes breaks that. If it ever comes, it must be a mode of its own that says so.

## What I suggest

Nothing to build. Look again when a model of under about 50 million numbers with a free licence can do 10 steps on a processor faster than the song plays. Sony's from 2026 is nearest, so begin there.

## Sources

- **In part:** Lemercier and others, *Diffusion Models for Audio Restoration*, [arXiv 2402.09821](https://arxiv.org/abs/2402.09821); BABE-2; the challenge; LOUDAR; RESTORE; AnyEnhance2, all linked in the table
- **Abstract:** [SonicMaster](https://arxiv.org/abs/2508.03448); end-to-end restoration of old music
