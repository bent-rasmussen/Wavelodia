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

Somebody else went through the disk in 2008 and wrote [a list of 40 sounds](https://remix64.com/community/viewtopic.php?t=5727) with the number and name that each has in the synth, "99 %" sure of it all. It was put on [another forum](https://modarchive.org/forums/index.php?topic=1577.0) too, where people have gone on until 2026. How each one was compared is not told.

| Synth | Sound on the disk: what the synth calls it |
|---|---|
| Roland D-50 | Call and Touch: Living Calliope. DigiHarp and JahrMarkt2: Metal Harp. Heaven: Staccato Heaven. Hooman: Choir. Jetes: Jete Strings. Licks: Bones. Mechanic1: Intruder FX. NightMare: Nightmare. Outlaw: DigitalNativeDance. Pizza: Pizzagogo. PolySynth: Stereo Polysynth. RingPiano: Pianissimo. Shamus: Shamus Theme. SlapBass: Synth Bass. Stabs: Harpsichord Stabs. Strings7: Legato Strings. TineWave: Tine Wave. Voices: D50 Voices |
| Yamaha DX21 | DigDug, DXBass and PopBass: Solid Bass. DxTom: Electro Tom. FunkBass: Elec Bass. HeavySynth: Heavy Synth. Heifer: Heifer Bell. Horns: Horns. Koto: Kotokoto. MetalKeys: Metal Keys. MonoBass: Mono Bass. MuteClav: Mute Clav. RichString: Richstring. SixTease: <6 Tease>. Steinway: Deep Grand. SynClaves: Breakin. SyntheBass: Synthe Bass |
| Roland Juno-106 | Nice: Xylophone. PingBells: Pingbell |
| Casio CZ-101 | FaeryTale: Fairytail |

What others say, and where they differ:

- **DigDug** is a sound of the DX27 for the collector, of the DX21 on the list, and "RubBass" of the FB-01 for a third. All of them have the same four operators.
- **Marimba** is MARIMBA2 of the Fairlight CMI, say two. **Gato** is a D-50 sound called Wave, and strings6 may be its Glass Voices.
- **Asia and PanFlute** come from a Yamaha DX, says one. **Chink and Klickorgan** are near two sounds of the Roland Alpha Juno 2, and **SineCZ** is a Casio.
- **Some drums** (BassDrum2, Claves, Conga, HiHat2, PopSnare2) are said to be on Dynamic Drums, an Amiga program from 1987, and Snare1 and Claps2 in the Kawai R-50 and R-100.

### The Korg Poly-800 can be measured

A [comment under the collector's page](https://www.polynominal.com/Commodore-Amiga/soundtracker-st01-original-synthesizer-source.html) says that eleven sounds come from this synth, and that it is no guess: it adds up its waves from square waves an octave apart, and then **every 16th overtone is missing**. We looked at how far the 16th lies below those beside it, in every sound of the disk that has so many:

| Sounds | How deep the hole is |
|---|---|
| Squares, Detune, AnalogString, KorgString, Aligator, Dangerous, WabberString, KorgBeau, KorgBass, BigBow | 18–31 dB |
| All the others | 14 dB at most (SyntheBass), and most under 7 |

**So it is right,** and BigBow belongs there too, which the comment did not name. KorgBow, KorgFilter and HallBrass were recorded too high to have a 16th overtone at all. For FilterBass and MonsterBass, which the same person names elsewhere, we found no hole (3 and 7 dB).

This matters, for the wave of a Poly-800 can be calculated: steps from four square waves, one filter and an envelope.

A first trial had only two such oscillators a little out of tune, an envelope, and a filter that stands still. Aligator came to 0.973 alike and KorgString to 0.940, nine cents apart. The others lie between 0.71 and 0.96. 0.99 or more is what we ask before a sound is taken for a known one.

**Then with the chorus** (28 December 2026). The overtones beat along straight lines that bend, which is a chorus whose delay goes up and down as a triangle. The table has the model with two oscillators of four squares, one copy through the chorus and a filter that moves, and beside it one where every overtone has a strength and a turn of its own on each of the four ways: two oscillators, straight and through the chorus. That one has many more numbers, so it could just have learned them by heart. Therefore a tenth of the sound was kept from it, in four places, and it had to tell what was there:

| Sound | Four squares, 32-48 numbers | Own overtones, 720 numbers | What was kept from it |
|---|---|---|---|
| Aligator | 0.994 | 0.998 | 0.999 |
| KorgString | 0.977 | 0.999 | 0.996 |
| AnalogString | 0.984 | 0.999 | 0.993 |
| Squares | 0.934 | 0.980 | 0.959 |
| Detune | 0.900 | not tried | |

- **Three can be made again:** Aligator, KorgString and AnalogString. A synthesizer with these numbers would keep the pace of the chorus at every pitch, and never come round. The other seven are not good enough or were not tried with this model.
- **What did not help:** four poles in the filter instead of two, with feedback (0.9847 for 0.9844 in AnalogString, and the same in KorgString); a filter of its own for the chorus; one oscillator with two copies, which was worse; a delay or a pitch that moves freely. Finer envelopes helped a little.
- **All three have the same chorus.** Fitted one by one, its delay changed by 0.0052, 0.0053 and 0.0050 points for each point. In AnalogString one hears it turn: from 197 to 241 points and back in 2 x 8508. With just that for all three they are alike by 0.998, 0.999 and 0.999, no worse than with a chorus of their own. The synth had a single chorus, so this speaks for the model, and tells how it goes on after the two short sounds have ended.
- **Then as an instrument** (`src/engine/poly.rs`). First they were built in with every overtone of the samples, and were so like them that nobody heard a difference. That was the wrong aim. Now the sample only sets the synth.
- **The circuit is in the [service manual](https://archive.org/details/sm_POLY-800_Service_Manual).** Four square waves, 1, 1/2, 1/4 and 1/8 as strong, make the sawtooth. That is why every sixteenth overtone is missing in all three sounds. The filter has four poles. The straight sound goes into both outputs, and the copy into one as it is, into the other turned round and 0.74 as strong (47k and 39k; 75k, 39k and 100k around IC2). The copy fits all three sounds only as it is, so the recordings are of the first output alone.
- **Two numbers for each of three moments are enough:** how loud it is and where the filter stands. AnalogString 1.1 to 1.3 kHz, Aligator 4.4 to 6.4 kHz, KorgString 4.6 to 8.2 kHz. On average 1.3, 1.9 and 2.0 dB are left between synth and recording, in nine or ten bands and three parts of each sound.
- **Are there overtones above the 4.1 kHz of the disk?** In KorgString they came back folded: at the places where overtones 32 to 62 have to turn up there is on average six times as much as next to them, and most of it from 33 to 40. They fall there as the filter says.
- **To fit the waves point by point was wrong for the filter.** Whatever did not fit came out too weak, by 16 dB between 600 and 1200 Hz in AnalogString. To compare the strength of bands gave the numbers above.
- **What is guessed:** that the filter follows the key by half, for the sounds do not tell, and the shortest delay of the chorus (0.9 ms), which fits two sounds and is one of several possible ones. Its swing and its pace are measured.
- **Few songs have them.** Of our 1754 songs one or two have AnalogString, and none has Aligator or KorgString. The disk is from 1987, and the songs that use it most should be the first MODs, with 15 samples.

### Other songs and disks

- **Turrican II**: "mainly Korg M1 and Ensoniq ESQ-1", perhaps with basses from a Waldorf Microwave and an Oberheim Matrix-1000. A comment, by ear. In three interviews and a note on a remake we found nothing that says so or denies it; what Chris Huelsbeck listed in 2001 was an SQ-80, a relative of the ESQ-1, and a Wavestation.
- **The R-Type string on ST-09**: Korg M1, second hand from its musician; another thinks of the Wavestation.
- **Crystal Hammer**: a D-50, says one who built it again with a D-50 in software and calls it "not completely matching".
- **Heatbeat's Street Jungle II**: its samples are called Matrix_MSynBrass, matrix fatbase and m1r_miamipatch, so an Oberheim Matrix and a Korg M1R.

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
| Korg Poly-800 | [Measured](#the-korg-poly-800-can-be-measured) | AnalogString (1), Squares (1), Aligator, BigBow, Dangerous, Detune, KorgBass, KorgBeau, KorgString, WabberString |
| Korg | The name | KorgBow, KorgFilter |
| Strings, not known | | Strings2 (6), Strings3 (4), Strings8 (4), strings6 (3), Strings1 (1), Strings7 (1), Strings4, Strings5 |
| Other tones, some of them [named above](#where-the-old-samples-came-from) | | FunBass (3), SynBrass (3), Leader (2), Pulse (2), Shamus (2), Blast (1), Breath (1), DeepBass (1), Great (1), MonsterBass (1), PanFlute (1), RubberBass (1), SlapBass (1), SoftBass (1), Soundtrack (1), WowBass (1), Asia, Blubzing, Celeste, Cinema, DreamBells, EPiano, ExBells, FaeryTale, FilterBass, Gato, HallBrass, Hooman, JahrMarkt1, Licks, Magic, Marimba, Mechanic2, MuteClav, Nice, NoteMan, Organ, PolySynth, RichString, RingPiano, RoomBrass, Stabs, Steinway, Strange, Sweep, SynthPiano, SyntheBass, TechBass, Touch, TuneBass, Voices |
| Drums | | HiHat2 (4), Shaker (4), HiHat1 (2), PopSnare2 (2), BassDrum3 (1), Claps1 (1), Snare5 (1), BassDrum1, BassDrum2, BassDrum4, Claps2, Claves, CloseHiHat, Conga, CowBell, ElecTom, PopSnare1, PopSnare3, Smash1, Smash2, Snare1, Snare2, Snare3, Snare4, SynClaves, WoodBlock |

- **What a synth can be calculated for** (FM and CZ) is in 5 of our songs, and what came from a D-50 in 4.
- **The strings are used most,** in 17 songs, and nobody knows what made them. For them there is only [the way without a known synth](#d-held-tones-without-a-known-synth).
- *What it does not say:* how it is in other people's songs. Ours are mostly from 1990 and later, and the disk is from 1987.

### All our songs

*Counted on 28 and 29 December 2026, in five rounds.* Every sample that is heard in our songs was looked at, not only those that are on the disk. **This is one collection, and no picture of all the modules there are:** well over 150 000 are said to exist, and these are about one in fifteen, chosen by taste and not by chance.

| What was looked at | |
|---|---|
| Songs | 9769, from a private collection: 4686 MOD, 3116 XM, 1238 IT, 526 S3M, 63 AHX, 59 MusicLine, 36 TFMX, 23 Art of Noise, 22 Future Composer |
| Songs with samples in them | 9697. The AHX songs have none, and nine others |
| Samples that are heard | 193 771 |
| With a clear tone, so that a synth can play them | 46 375, in 8988 songs |
| Different ones among those | 28 979 |
| In more than one song | 5740 |

The fourth round is 1564 songs that were collected for their synths: trance, acid and space music. None of them was in the list before. They brought 4263 new tones, and share 1555 with the others. The fifth is 3017 more of that kind, of which one could not be opened, because it has more in it than Impulse Tracker can hold. They brought 7078 new tones, and share 2725.

What it does not cover: only the first 150 seconds of each song and only its first tune, and no format that Wavelodia cannot open. Drums and hiss were counted and not compared. Loops of fewer than 2048 points, with which many tracker songs make simple waves, are not among the clear tones.

**The lists**, so that nobody needs to go the same way again:

- [research-songs.tsv](research-songs.tsv) has every song that was looked at, also those in which nothing was found, with the MD5 of the file and the print that Wavelodia itself uses for favourites: how long the file is, and its FNV-1a. A song is known by those, whatever its name or folder. `cargo test --release --lib catalogue -- --ignored`, with `LIST` and `OUT` set, looks at more songs.
- [research-sounds.tsv](research-sounds.tsv) has the sounds that are in two songs or more, with a print of each: how strong 16 bands are, a third of an octave wide and the first at a 128th of the sample's rate, in dB below the strongest. Two recordings count as the same when they are alike by 0.985 wherever they fit best within 256 points. The names are those that say something about the sound.

**What the lists tell:**

- **Few sounds are everywhere.** The one that is used most, a string that goes by "NiceStrings", "Great string" and many other names, is in 248 songs, a piano ("Synth Piano" and other names) in 147, and a slow string and the bass "cleanbass" of the disk ST-01 in 106 each. 23 239 of the 28 979 are in one song only.
- **One acid bass went from hand to hand.** Five notes of the same instrument, called "zeqwaves" or "acid.synth", are in 68 to 75 songs each, all with another place of the filter.
- **A name with a synth in it is rare.** In the first round, among the clear tones there is Korg in 27 songs, a Roland Juno or Jupiter in 12, Moog in 11, Roland's D series in 9, Yamaha in 7 and Oberheim in 2.
- **The hole of the Poly-800** (first round only) is in 29 of the 4605 sounds that go high enough, in 35 songs. Under their old names there are KorgBeau, Squares, AnalogString and BigBow. Some of the rest will be chance, for "Piano1" is among them.

### Which synths the songs name

Many composers wrote what they had sampled into the names of the samples. On 29 December 2026 the words in all our songs were read: names of samples and instruments, and the message in IT songs. 9524 of 9839 files have such words. The number is that of songs that name the machine in some way.

| | Songs |
|---|---|
| Drum machines | Roland TR-909 694, TR-808 357, TR-606 13, R-8 16 |
| Basses and acid | Roland TB-303 379, Minimoog and other Moogs 94, MC-303 64, SH-101 and SH-09 23, Korg MS-10 and MS-20 11 |
| Waves from memory, with filter | Roland JV and XP 106, Korg X3, X5 and N5 98, Yamaha CS1x 86, Kurzweil K2000 77, Ensoniq VFX, SQ and TS 59, Korg M1 47, Korg Wavestation 46, Korg 01/W 37, Roland JD-800 27 |
| Analogue strings and pads | Roland Juno 6, 60 and 106 69, Alpha Juno 50, "Juno" alone 81, Korg Polysix 37, Jupiter 16, Oberheim 11, Roland JX-3P 9 |
| Half sample, half synth | Roland D-50 72, D-5 to D-110 17 |
| FM and its kin | Yamaha DX and TX 25, Casio CZ 12 |
| Synths calculated then as we do now | Korg Prophecy 28, Roland JP-8000 16, Yamaha AN1x 11, Clavia Nord Lead 9 |
| Disks | ST-xx 264, patches of the Gravis Ultrasound 123 (first four rounds) |

*What this rests on:* a search for the names with patterns (`gear.py`), and only samples of each group of finds were read. Some finds are something else, such as "K303" of a composer or "303" as a style, and most songs name nothing. So it says which machines are worth knowing, not how often they were used.

**Lizardking** (Gustaf Grefberg) is an example. Between 1991 and 1998 the songs name Korg Wavestation, 01/W, Yamaha SY22, SY77 and CS-5, Minimoog, Roland Alpha Juno II, Jupiter 8, TR-909 and R-8, Ensoniq VFX-SD and EPS, Kurzweil K2000, Fairlight and sample CDs. The Wavestation comes back most.

Who used what, song by song, with what the musicians said elsewhere and what each machine would take, is in [synths-of-musicians.md](synths-of-musicians.md).

### Finding the oscillators in a sample

This is done beforehand, for minutes if need be, and the player is to get only the result. The questions are how many oscillators there are, how far they are apart, and what moves: vibrato, chorus. Each way of answering has a rule that nothing else follows: **overtone k turns k times as far as the first.** So a few numbers have to explain all overtones, and the strengths follow by least squares (variable projection). Stretches of the sound are kept from the search, and it is judged by those.

| What | From | Tried on sounds with a known answer |
|---|---|---|
| One to four oscillators, vibrato, chorus | Our own, with variable projection ([O'Leary and Rust, 2013](http://www.cs.umd.edu/~oleary/software/varpro.pdf)) | All right |
| Chorus of the Juno-60: triangle, 0.513 and 0.863 Hz, 1.66 to 5.35 ms, the right side against the left | [Measured by A. Harman](https://github.com/pendragon-andyh/Juno60/blob/master/Chorus) | All right, one side alone and both sides recorded as one |
| Super Saw of the Roland JP-8000: seven sawtooths whose distances are fixed, so that one number tells all | [Measured by Szabo, 2010](https://www.adamszabo.com/internet/adam_szabo_how_to_emulate_the_super_saw.pdf) | The number was found to four digits |
| Sawtooth of a real Moog: a cosine that rises for 99 % of the turn. Its fundamental is 2 to 2.5 dB stronger against the overtones than that of an ideal one | [Measured by Pekonen and others, 2011](https://mural.maynoothuniversity.ie/4185/1/VL_Discrete-time.pdf) | Told from an ideal sawtooth, a pulse and a triangle, with 0.5 dB of noise |

*Strings8* of ST-01 is the first that was gone through to the end: two equal sawtooths, 13.5 cents apart and half a turn from each other, and one filter that stands still. On stretches that the search had not seen the likeness is 0.998, where 1 is the same.

**Tried on sounds from real songs whose synth is known** (29 December 2026): 36 clear tones from [songs that name it](synths-of-musicians.md#songs-where-the-answer-is-known), of which the first 16 384 points were looked at. The first round explains 7 of them by more than 0.9. That is much worse than with sounds of our own making, and it taught this:

- **A good likeness does not say what the synth was.** One sound of a Juno-60, which has one oscillator, is explained equally well (0.993 to 0.995) by three oscillators, by four, by a Super Saw, and by one oscillator with chorus. Among all sounds that the first round explains by more than 0.95 and that were done by then, 165 of 290 have more than one such explanation.
- **The whole sound does not always tell either, but it has to be looked at.** The same Juno-60 in full is still explained equally well (0.992 to 0.994) by two oscillators as by one with chorus. A Kawai K1 stays well explained, by two oscillators ten cents apart (0.97). But an Alpha Juno falls from 0.96 to 0.4 and a CZ-101 from 0.97 to 0.2, with every explanation that was tried, though both hold their note to the end. What changed in them is told below. 887 of the 2262 sounds in the first round are longer than what was looked at, so what it says of those counts for their beginning only.
- **Vibrato has to be taken out first.** Both CZ-101 sounds get a vibrato of about 12 cents after a while. All overtones follow it together, so it can be found and undone before the search. That took them from 0.22 to 0.85 and from 0.05 to 0.63, on the worse of the two parts that were kept from the search. Of 32 whole sounds 15 became better by more than 0.02 and 7 worse, so both ways have to be tried. The mean went from 0.51 to 0.58.
- **Some sounds are many voices at once, and no search will find each of them.** In four of the AN1x and one of the Alpha Juno every overtone is spread out by the same number of cents, 7 to 16, as in seven sawtooths of our own that are detuned by up to 15. Such a sound has to be known by its spread and its colour, and not wave by wave.
- **What kind of sound it is comes first.** Of 21,964 clear tones, now kept whole, 6802 have few steady lines, 6433 are many voices, 653 are chords, 1084 are mostly noise, 3440 are too short to tell, and in 3552 no pitch was found. (That is 21 more than there are different ones: the last round showed that some belong together.) The sorting was right for 45 of 48 sounds of our own. Nobody has listened to check the others.
- **With all of this, more than half of the thin-lined sounds are explained.** Of 910 that are in more than one song, 489 are explained by more than 0.9 on both parts that were kept from the search, now over the whole sound (up to 65,536 points). Taking the vibrato out helped 276 of the 658 where it was tried. Only 100 of the 489 have a single explanation. The rest have several that are as good, and all of them are kept.
- **Many voices can be made again from their spread, their colour over time and their breath.** On 59 such sounds from songs, spread over the 900 that most songs have, the level in bands of a third of an octave is typically 3.3 dB off, and 4.5 without the breath and the highest overtones. How strongly and how fast the voices beat fits about as well. It has not been compared by ear yet.
- **The attack has to be made by itself.** The first sounds we listened to were close, but a piano and another had lost their attack: overtones are measured over a tenth of a second, and a blow is over in five thousandths. Its loudness was right and its colour was not, which a measure of the whole did not show. Now the beginning follows the sample band by band, and what comes neither one period before nor one after is made as a short noise. A sample of eight bits has noise of its own, which must not be taken for breath.
- **The sample is a guide, not the goal.** One listener judged 16 pairs of the first try: 5 better, 8 as good, 3 worse, and wondered that they were not more open. They were not, for two mistakes of ours. The treble above the end of the sample went on as it fell in the last octave, and that fall is mostly the filter of the sampler and not of the synth. And everything was in one channel. Now the treble goes on as the instrument falls over all overtones that can be trusted, the loss near the sample's end is lifted by up to 8 dB, and the voices stand beside each other. That is a guess about what the sample cannot tell, so ears have to decide. The new version has not been judged yet.
- **A piano is no synth.** Two of the three that were judged worse are pianos, and the third is an electric one. Their overtones are stretched, as those of a string are, so they were wrongly taken for several oscillators or voices. Such sounds now keep the sample's own attack, and only the treble above it is made.
- **Some are chords.** Three that come from a Juno or an SH-101 have clear overtones only at multiples of 4 and of 5, which is a major third. They need the notes taken apart first. This is how it looks, and it has not been tested yet.
- **The list must hold the whole sound.** The survey kept only the first 16 384 points. Our first try "in full" read on into the next sound in the file and gave a fine answer that was wrong. It showed because so many sounds seemed to change at the same point. `WHOLE` now keeps everything.
- **The search must not stop at the first good answer.** It did, above 0.985, and so never tried the chorus on the Juno-60.
- **Fast changes were too fast for the model.** With more steps for each overtone, two of nine hard sounds went from 0.55 to 0.74 and from 0.41 to 0.65. Most did not get better, and why is not known. Some may be chords, or not from the synth at all.

### The first sound from the machine itself: Casio CZ-101

*29 December 2026.* So far the oscillators were found, and played by a synth of our own. For the CZ-101 there is something better. All of its sound is arithmetic in one chip, the uPD933, and [Devin Acker wrote down how it works](https://github.com/mamedev/mame/blob/master/src/devices/sound/upd933.cpp) for MAME, under the BSD licence. We carried that over to Rust.

- **The copy is exact.** The same random settings were sent to both, and 2,000,000 numbers came out the same.
- **One song has the answers.** In Skaven's *The Occasion* 22 sounds are from a CZ-101 and three from a Korg N364, mostly in 44.1 kHz and 16 bits, so there is something to compare with up to 20 kHz.
- **Every setting was tried** on a moment of each sound: 10,920 combinations of two waves, window and bend. *Dimp*, a pluck that he sampled at four pitches in 8 bits, is explained best by the resonance wave with a sawtooth window, at all four.

| What *Dimp* is | How we know |
|---|---|
| Two oscillators with the resonance wave, the second 27.1 semitones above the first. The first has the sawtooth window and the second none | Between the beats of the first the second is alone, and its peak lies at 12 times a tone that much higher |
| The second is not added to the first but multiplied with it: ring modulation, which the CZ-101 has a button for | Around each tone of the second there are others, 12 times the first one away to both sides. All six windows were tried both ways: 3.0 dB off with this, and 5.3 dB at best when added |
| The bend begins at 789 of 1023 and falls evenly, by 2.10 to 2.19 in a millisecond | Measured in each of the four by itself. The chip has a step of 2.1875 |
| The pitch begins about 10.4 semitones too high and is down after 6.3 ms | The two higher ones say 10.4 and 10.5 semitones, 6.3 and 6.4 ms. The two lower ones have too few turns in that time to tell (7.9 and 12.2 semitones, 6.1 and 4.1 ms) |
| The second begins with a bend of 770 and falls at 0.8 of the pace of the first. It begins 5 to 10 dB above the first, and falls evenly, by 10 dB in 100 ms in the lowest note and 25 dB in the highest | All four fitted at once, in bands of a sixth of an octave every 5 ms |
| The highest note has treble between 11 and 15 kHz that is on no overtone | The chip works at 40 kHz, and what is above 20 kHz is thrown back. Tones that should be at 26.5 kHz are at 13.5 |
| A slow vibrato, and the loudness over time | The two higher ones, and used for all four |

**So the attack is no noise. It is a fast fall in pitch,** and with that the attack comes out of the synth by itself.

*What is not explained:* at single moments the first oscillator alone is like the sample by 0.90 to 0.98. Over the whole note, point by point, both together account for 58 to 86 % of the power, and in the first 16 ms for 37 to 54 %. The mixer he recorded through and small errors in the pitch may be the reason. Those numbers are from before the ring modulation was found.

**A listener found the mistake.** In the first version both oscillators were added, and it was heard as "a tone on top of the tone". It was there: the second one brought its own low tones along, 11 to 19 dB above anything the sample has at that pitch. With the ring modulation they are gone, and what is left is a few moments in a hundred. Then the listener heard that the lowest was not as long as the sample, turned downwards, and that the highest had less treble. All three were so: it was 13 cents flat and 40 ms short, and we had left out what the chip throws back. A synth that is built after a chip has to work at the rate of that chip. Nothing of this is in the program.

The other 18 sounds of that song are not done. Seven are drums or too short to have a pitch. The bass and the leads were explained by 0.55 to 0.96 with one oscillator, so they need the second as well.

### Measuring a Juno-60

*29 and 30 December 2026,* with the 167 recordings by [Andy Harman](https://github.com/pendragon-andyh/Juno60) (MIT). Each has one part of the synth by itself. None of them is in our repository; what follows are numbers.

| Part | Measured |
|---|---|
| Oscillator | The sawtooth is 0.357 from top to bottom, the pulse 0.340, the sub 0.325. The sub turns over half a turn after the sawtooth falls. Together they are 0.5-1 dB softer than their sum |
| Filter | Four equal poles, right to 0.04-0.2 dB. The slider at 2.5, 5 and 7.5 is 63 Hz, 1.2 kHz and 18 kHz, and it stops at 37 kHz. At full key follow it is exactly one octave for one octave, around 263 Hz |
| Resonance | Each stage and the loop have a limit of their own, which is what keeps it from howling |
| High-pass, positions 1, 2 and 3 | 250, 555 and 1170 Hz |
| Envelope | The attack aims at 1.74 times the top and is cut off there; decay and release aim just below zero. From 1 ms to 5.4 s |
| Chorus | A triangle at 0.51 Hz (I) or 0.86 Hz (II), 1.66 to 5.35 ms, the right side the other way round. Both together: 9.75 Hz, 3.3 to 3.7 ms |

**Our voice against the machine,** as what is left when one is taken from the other: a sawtooth at 55 Hz -40 dB, at 440 Hz -31 dB, pulse and sawtooth -45 dB, with the sub as well -25 dB, resonance half way up -47 dB. Overtones are right to 0.1-0.3 dB.

**What the papers tell, and what they do not.** [How its oscillators work](https://blog.thea.codes/the-design-of-the-juno-dco/) is well written up, so are [the differences to the Juno-106](http://sequence15.blogspot.com/2008/10/why-does-juno-60-sound-different-from.html), [the filter chip](https://sdiy.info/wiki/IR3109) and [the service notes](https://archive.org/details/synthmanual-roland-juno-60-service-notes). They give the plan, and it is right. But numbers worked out from a diagram are not always what the machine does: for the high-pass they give 154, 339 and 720 Hz, and this one has 1.6 times as much in all three positions. So: the plan from the papers, the numbers from recordings.

**Tried on a song.** Nine sounds in Mindfuck's *analog talking*, which he says are from a Juno-60, were looked at for the chorus alone, whose speed can be told without knowing the pitch. Seven have that of chorus II (0.0066 to 0.0070 seconds in a second, the machine has 0.0064) and one that of chorus I (0.0042 against 0.0038); one fits neither. With oscillator, filter and envelope fitted as well, three of them are 2.5, 3.9 and 4.3 dB off in the middle. That is not good enough yet.

**For the other synths there is less.**

| Synth | What there is | Where it could make ours better |
|---|---|---|
| Korg Poly-800 | [How its oscillators work](https://sequence15.blogspot.com/2013/08/how-korg-poly-800-dco-works.html), and the service manual. No measurements | Its filter chip, once somebody has measured one |
| Yamaha DX21, DX100, TX81Z | The chips themselves are decoded, in [ymfm](https://github.com/aaronsgiles/ymfm) | Little: ours calculates the same |
| Roland Alpha Juno | Only [threads that disagree](https://www.kvraudio.com/forum/viewtopic.php?p=8367138) | Unknown until somebody records one |
| Yamaha AN1x | [A review](https://www.soundonsound.com/reviews/yamaha-an1x), and no numbers | The same |
| Casio CZ-101 | The chip is decoded in full | Nothing to gain in the chip. The settings are what one has to find |

### What others have built, and may be built on

A real synth has a plan: which oscillators, which filter, which envelopes. Where somebody has measured or decoded it, we need not guess. Only code under MIT, BSD, Apache or a similar licence can be carried over; from the others we may learn how things are, and not copy. *The licences were read on GitHub and crates.io on 29 December 2026, and have to be read again in the file itself before anything is used.*

| For | May be used | May not |
|---|---|---|
| Casio CZ | [uPD933 in MAME](https://github.com/mamedev/mame/blob/master/src/devices/sound/upd933.cpp), BSD. Done | Mz106, AGPL |
| Yamaha DX and TX | [ymfm](https://github.com/aaronsgiles/ymfm), BSD; [Google's DX7](https://github.com/google/music-synthesizer-for-android), Apache | Dexed, Hexter |
| Roland Juno-6, 60, 106 | [Measurements and code of pendragon-andyh](https://github.com/pendragon-andyh/Juno60), MIT; [its chorus](https://github.com/peterall/junologue-chorus), MIT; the parts in MAME for analogue oscillators, filters, envelopes and bucket-brigade chips, BSD | Ultramaster KR-106, both that go by the name junox |
| Moog and other ladder filters | [MoogLadders](https://github.com/ddiakopoulos/MoogLadders), several, most of them free; [fundsp](https://github.com/SamiPerttu/fundsp), MIT or Apache | Surge and its filters, OB-Xd in Surge's version, Vital, Helm, Odin 2 |
| Filters with OTA chips, as in many analogue synths | [ReplicantPeak](https://github.com/DanimanX/ReplicantPeak), MIT for its own code. It is modelled on a synth of 2017, which none of the old songs have, and wants that synth's own program from the user, which we would not touch | |
| Roland D-50, JV, Korg M1, Wavestation and others that play recordings | Nothing. In MAME most of them are only begun, and without sound | The recordings themselves belong to the makers |

**Recordings of the real machines**, to measure against, as long as none of them is shipped. The first of these was fetched on 29 December 2026, see [Measuring a Juno-60](#measuring-a-juno-60).

- [Juno-60](https://github.com/pendragon-andyh/Juno60): 167 files, 297 MB, MIT. Oscillator, envelope, filter, chorus and unison, each by itself. This is the best that was found.
- [Juno-6, open pad](https://freesound.org/people/modularsamples/packs/17475/): single notes, 24 bits, 44.1 kHz, free of rights, needs an account.
- For the Alpha Juno and the AN1x nothing was found.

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

### What came of numbers 2 and 3

*Tried on 27 December 2026, outside the program.* The first try drew the settings by chance and improved them. It came no nearer than 0.86 for DigDug and 0.82 for MonoBass (1 is the same waveform). The second try follows the chip itself, the YM2151 family that is in the DX21, DX27 and DX100, and does much better:

1. **One moment first.** All 26,835 ways to couple and tune the four operators are held against the overtones of a single moment, with strength and phase. That takes about ten seconds.
2. **Then through the sound.** The 400 best are followed from moment to moment, which gives each operator's strength over time.
3. **Then downhill.** 31 numbers that can glide, among them the envelopes, a little detuning, vibrato, when the key was pressed and what the recorder took away, are improved together (Levenberg-Marquardt), first on the overtones and at last on the points themselves.

**With a known answer** (number 2, but only the choice of settings): an exact emulator of the chip made eight sounds in 8 bits. The right way to couple the operators, or one that sounds the same, was found in six. The two others show themselves by a large error. One sound that was carried through to the end came out right in all its settings, and as near as the rounding lets anybody see.

**With the disk:**

| Sound | Alike, point by point | What is left over | Rounding alone |
|---|---|---|---|
| DigDug | 0.9997 | −32.5 dB | −42.2 dB |
| MonoBass | 0.9994 | −28.2 dB | −43.9 dB |
| Koto | 0.9986 | −20.9 dB | −38.9 dB |
| Horns, Perco, SixTease | 0.978-0.984 | −12 to −14 dB | −41 to −44 dB |
| DXBass | 0.91 | −8 dB | −44 dB |
| Heifer, TheEgg, Alien, PopBass, MetalKeys, FunkBass | 0.61-0.77 | −2 to −4 dB | −37 to −43 dB |

- **DigDug is very likely the "Solid Bass" that the collector says it is.** The search found algorithm 3, feedback 6 and the ratios 1, 4, 3 and 1 by itself. That sound, as [somebody read it from a DX100](https://www.kvraudio.com/forum/viewtopic.php?t=142341), has the same algorithm and feedback, but only two of the four ratios are the same.
- **None passes the hard test** in its strict form. DigDug and MonoBass are left with 10 and 16 dB more than rounding alone, which is still about 30 dB below the sound itself.
- **HeavySynth is not solved** (more than half of its strength is unexplained at a single moment, and 0.7 to 0.8 over the whole sound). Its overtones beat against each other as in a chorus, and neither operators that begin wherever they like nor a second copy of the sound explains it. It would have gained the most, for its treble was cut off in the middle.
- **Bells are not in the model.** They need ratios that are not whole numbers.
- **Tones that nobody knows the origin of** were tried the same way, those that our songs use: SoftBass came to 0.989, SlapBass 0.967, RubberBass 0.949, FunBass 0.945, MonsterBass 0.932, SynBrass 0.919 and Strings2 0.899. That is too little for a chip that is modelled so closely. Either they are not from this one, or the search was too short: each sound had about half a minute.
- **Then 43 more sounds of the disk** (28 December 2026). Most of those that are said to be from a D-50, or were measured to be from a Poly-800, were left out. None can be used. The four that the list of 2008 gives to the DX21 came to 0.943 (MuteClav), 0.912 (SyntheBass), 0.902 (Steinway) and 0.714 (RichString), and Asia, a DX sound for one listener, to 0.879.
- **A high number is not enough.** Marimba came to 0.992 and Nice to 0.990, but 98 % of the power in them is one pure tone that dies away, and almost any synth can make that. What was left lay 18 dB below the sound, and for DigDug it is 33. So a find must be good in its overtones as well, and leave little more than the rounding to 8 bits. The same holds for finding a sound in a song: Nice is "alike" by 0.985 to sounds in 20 songs that have nothing to do with it.

**What is built:** DigDug and MonoBass, as the switch "Rebuilt synths" (`src/engine/rebuilt.rs`). The program ships some forty numbers for each and no recording. A sample is known by comparing it with what the numbers give, however loud it is, up to 32 points late, and also if it was cut short or if something else comes after it. Where the disk's sound ends, the new one turns into the old within 400 points.

- **In our songs** they are in three of 502: "purple bananas", "occ-san-geen" and "vortex 42". The change is 0.11-0.17 dB in the measure of [techniques.md](techniques.md#how-much-each-enhancement-changes), and what differs lies 28 dB below the song. So one hardly hears it there. Alone, the hiss from 8 bits is gone, which one may hear as the sound dies away.
- **No new top.** The two had lost hardly any treble when they were sampled.
- **It is off until somebody turns it on,** because they are similar and not the same, and by the rule above that is a matter of choice.

### What a listener turned down, and why

*30 December 2026.* 21 sounds, each as the sample and made again, were judged by one listener on headphones. Better: 11. Worse: 7. Not sure: 3, all of the CZ-101, and mended since.

| Turned down | What was heard | What it was |
|---|---|---|
| Two pianos | "A lovely clean synth, but certainly no piano" | Below the top of the sample they are its own sound, and differ from it by 0.7 dB. So the treble that was put on top is what makes a synth of them |
| A sound without a name, 87 Hz | Flicker, half a click, lo-fi | The new overtones all began at one place in the turn, and the edge of the tone was at another. That is a click 87 times a second. Mended: 21 leaps are now one, the stroke itself |
| A guitar, and a bell with noise | Larger and wider, but noisy, with clicks; too much ring | Both were made as seven voices slightly out of tune. That is right for a string machine and wrong for these. Overtones 30 and up then beat so fast that they are noise |
| A pluck and a bass | The attack was missing | Their first 40 ms lack 3 and 9 dB in the treble |

**No number told it beforehand.** Flicker, colour, attack, holes in it and width were measured for all of them, and none sorts better from worse much more often than a coin does (0.58 at best, where 0.5 is chance). The nearest to the sample were not the best. So what goes into the program is decided by ear.

**Pianos later, with every tool there is** except trained models, as the listener asked: a hammer, strings and a soundboard as physics; overtones that are slightly sharp and die each at its own pace, the high ones fast; FM; and the sample's own stroke with a new tone after it. Until then pianos, guitars and bells keep their samples.

### Not the same, but freer

A listener said it best: if the new sound is 99.99 % the same, how should one hear a difference? A copy takes away the noise. That is worth having for its own sake, the same listener says, and it stays the aim for every sound that is made again. But the noise is soft, so few hear that it is gone. What a synthesizer has over a sample is that **it plays each note anew**. So the settings above are used for that (`Synth` in `src/engine/rebuilt.rs`):

| | A sample at another speed | The synthesizer |
|---|---|---|
| An octave lower | Everything takes twice as long, and the top goes down with the pitch | The note goes on about as fast (a quarter of the change), and is bent 2.5 dB more to keep its bite |
| A softer note | The same, only softer | Darker, by up to 5.4 dB less bend. The loudness is still the composer's |
| The same note again | The same to the last bit | Four that differ a little, one after the other |
| The end | Stops where the memory did | The key is let go there, and it dies away in 0.35 s |
| Tone | One voice | Two more beside it, 6 cents up and 5 down, only above the first overtones, so that the bass stands still |

- **How much it changes the songs:** 1.3 to 2 dB in the three that have such a sound, where the faithful copy changed 0.11-0.17.
- **Strength is known in ProTracker songs only,** where each sample has a volume of its own to compare with. In these three nearly all bass notes are equally strong, so one hears it in other songs, or not at all.
- **When it stays a sample:** if it has a loop, if something else comes after it, or if the note begins in the middle. What the composer made of it is kept, and it gets the faithful copy where that is possible.
- **A note takes about 30 ms to make,** and is kept.
- *The bite, the width and the time it takes to die away are chosen by measuring.* One listener has heard the trial, in two songs and alone, and wanted it built.

**Then for all.** Two basses are few. The same freedom is now given to every sample with a clear tone, without knowing what made it: it is taken apart into its overtones, see [techniques.md](techniques.md). The noise stays there, since nobody knows what it hides.

**In other people's songs.** The disk was held against another collection, 27 265 files in many formats, byte for byte (`modland`): 899 have at least one of its sounds. The drums and the strings are used most (HiHat2 in 189 files, PopSnare2 121, Strings2 71), but MonoBass is in 44 and DigDug in 23. Only 126 of these files are in a format that Wavelodia plays. In the TFMX songs with DigDug that were looked at, the composer had shortened it and made a loop, so there it stays a sample.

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
- Of ymfm only the description and the licence were seen. The chip of the CZ was read in full, in MAME. CMA-ES is described from general knowledge
