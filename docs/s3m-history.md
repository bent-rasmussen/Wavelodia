# What the real Scream Tracker 3.21 did where st3play is unsure (research notes, 23.12.2026)

Strength of evidence: [A] official document or a measurement with a source, [B] follows from the ported code and
arithmetic, [C] opinion or indirect. Nobody's recording of a real ST3 was measured for this. "st3play" = HEAD 14dfb28.

## The six places

`tools/compare/compare_s3m.py ... --mend all` changes these in st3play before comparing:

1. **speed:** a pitch above 65535 Hz overflows into the sign, and the note loses its speed. The processor divided without a sign.
2. **ticks:** a tick on the Sound Blaster is a whole number of frames, at the rate the card really had (section 1).
3. **level:** 11/8 louder in stereo (section 2).
4. **level:** a master volume of 0 in the file means 48 (section 2).
5. **sides:** the first eight channels are on the left on a Sound Blaster (section 8).
6. **loops:** a loop of more than 32768 points does not fall silent on a Sound Blaster (section 3).

## Overview
| # | Question | Answer | Strength |
|---|---|---|---|
| 1 | Tick length on SB stereo | N samples of 1e6/46 Hz, not of 22000: tempo 1.186 % slow, like the pitch | B |
| 2 | 11/8 in stereo | Yes, it goes into the squeeze table. It is not in st3play since January 2026 | A |
| 3 | Loops > 32767 | Work in 16 bits, silence is an artefact of the 32 bit m_pos | B |
| 4 | Instrument 99 | A safety check in the port, one too low | B |
| 5 | PCM * 2/3 + OPL2 | Equals the measured balance of an SB 2.0 (8.5 dB) to 0.05 dB | A for the number, C for the motive |
| 6 | OpenMPT tests | 20 of 22 wiki tests pass by reading, 1 in its ST3 part, 1 undecided | B |
| 8 | Panning | Everybody uses 3/C, not hard sides | A |
| + | **Left and right in SB mode** | st3play puts L1-L8 on the RIGHT. Probably the byte order for an SB Pro, which swaps them | C |

## 1. Rate and tick of the Sound Blaster in stereo
- ST3 itself shows "Mono mixing rate 43478, Stereo mixing rate 22000":
  https://resources.openmpt.org/resources/screamtrackertutorial.htm . 43478 is 1e6/23 cut off; in stereo the card shares
  the same bytes between two sides, 1e6/23/2 = 1e6/46 = 21739.13. 22000 is a rounded constant.
- History: the first version of st3play (dee8fb4) had an exact tempo, outputFreq*2.5/bpm. 66fef4b (14.1.2026) put in
  "calculate ST3-lossy value": samplesPerTick = notemixingspeed*125/(bpm*50), whole samples. The comment "first constant is
  off! :-(" on the 22000 is from the same commit. He then divides by 22000 "to actual hertz"; the actual rate is 21739.13.
- A whole number of mixed samples only has a meaning if the mixer counts them. The GUS side has a PIT formula, SB has none.
  st3play is inconsistent: its pitch is 22000/21739 flat (-20.65 cents), its tempo is not.
- | bpm | samples | st3play ms | real ms | nominal |
  |---|---|---|---|---|
  | 125 | 440 | 20.000 | 20.240 | 20.000 |
  | 150 | 366 | 16.636 | 16.836 | 16.667 |
  | 255 | 215 | 9.773 | 9.890 | 9.804 |
- Mono: 43478 against 43478.26, no difference that matters.
- No statement or recording found. Test that would settle it: a long song in ST321 under DOSBox (sbpro), timed against 440/21739.13.

## 2. Master volume
- TECH.DOC, the official paper by the author of ST3, says that in stereo the mastermul is multiplied by 11/8 inside the player, and
  gives the squeeze table (z = mastervol&127, at least 16, c = 2048*16/z ...). Copy: https://raw.githubusercontent.com/lclevy/unmo3/master/spec/s3m.txt (lines 105-113, 333-363).
- st3play's checkheader has it exact: x*11>>3, -2, at most 127. 0x30 becomes 0x40, and then c = 512: that is what the -2 is for.
- Until ac1d800 (29.1.2026) the SB mixer used audio.mastermul (with 11/8). That commit brought the squeeze table and reads
  song.header.mastermul & 127, the variable of the TECH.DOC pseudocode, so audio.mastermul is now read by nothing in the mixer.
  The commit gives no reason; it looks unintended.
- Others agree: OpenMPT and libxmp take the byte as it is for stereo and *8/11 for mono; https://wiki.multimedia.cx/index.php/Scream_Tracker_3_Module and https://pollak.thebe.de/b/the-s3m-format/ (at most $7F).
- Effect: stereo songs with 0x30 are 2.5 dB louder (and clip sooner). 10->14, 20->2A, 30->40, 40->56, 50->6C, 60->7F (hex).
- Header byte 0: checkheader leaves the default, 48 (st3play's first version said so in a comment); the table in st3play uses 16.
  Byte 0x80 (stereo, 0): the sum goes below zero; the C code gives 127, what the assembler did is unknown. OpenMPT: 48.
- The GUS does not use it at all. OpenMPT and Schism put 48 there, for the balance with FM.

## 3. Loops longer than 32767
- (int16)(loop-end) for a length L > 32767 is 65536-L; with a 16 bit position that is right, modulo 65536. With 32 bits the
  position moves on past the end and the voice stays silent. `sb.rs` already does the right thing.
- No document or song found that says so. ST3 plays samples up to 64000 bytes and its manual names no limit for loops. In the about 40 S3M files here
  only "unreal - erosion" has such loops (37000 and 39881), and it was written by Impulse Tracker 2.16.

## 4. Instrument 99
- Manual: 99 instruments. donewnote only throws away > 101. The guard `ins < MAX_INSTRUMENTS` (99) is marked "added for safety"/
  "added this protection!" in digamg.c and digadl.c; with numbers from 1 it should be <=. st3play's own ins[] has 100 places.
- Next to it: `channelnum <= 16+9` lets channel type 25 into doadlib as FM channel 9, which does not exist. Should be < 16+9.

## 5. FM against samples
Peaks in st3play's chip: one oscillator 4084, an additive voice 8168 of 32768.
| | full scale PCM over an additive FM voice |
|---|---|
| SB 2.0, clones, measured (James-F, https://www.vogons.org/viewtopic.php?t=49683, read through search results and pollak only) | 8.5 dB (CT2230 8.0, CT2890 11.7) |
| **st3play, PCM*2/3** | **8.54 dB** |
| DOSBox Staging, OPL*1.5 ("2.0 was measured to be too high") | 8.54 dB |
| DOSBox 0.74, OPL*2 | 6.05 dB (measured 5.9) |
- 2/3 is 1/1.5. The commit only says "give some headroom"; before that the OPL was *3, then *2 (b607338, "slightly decrease").
- Later posts in the same thread, with another method (a game's shot against a tone), give 4.7-5.7 dB for SB 1.5, 2.0, Pro 2 and 16. So 5-8.5 dB is defensible.
- Per voice: mastermul 48 (mono) = equal to an additive FM voice; 64 (stereo, 48 in the file) = 2.5 dB louder, on one side.
- OpenMPT: factor 6169, volume 36/48, "approximately as loud as in DOSBox and a real SoundBlaster 16". From its formulas:
  stereo +0.6 dB on the near side, mono -3.4 dB. Schism before 12.11.2018 had FM too loud and scales the samples of such files by 2274/4096.
- GUS plus FM were two cards; there is no true balance. OpenMPT treats it as mastermul 48.
- FM is always in the middle, and not touched by the master volume.

## 6. OpenMPT's tests (https://wiki.openmpt.org/Development:_Test_Cases/S3M)
Verdicts from reading the code, not from playing the files.
| Test | st3play | Why |
|---|---|---|
| AdlibZeroVolumeNote | yes | updateadlib always sends key off, then on |
| AmigaLimits (no longer on the wiki) | yes | setspd limits aorgspd and aspd |
| FreqLimits | yes | slides stop at 0, setspd(0) stops the voice; 1-63 becomes 64 |
| LoopReset | yes | neworder sets patloopstart = -1 |
| NOP | yes | alastnfo is stored before the command is looked at |
| NoCombinedSlidesOnFirstTick, both | yes | K and L are s_ret on tick 0 |
| OffsetLoopWraparound | yes, both cards | GUS: over % length; SB: at >= end is silence |
| OffsetPastSampleEnd | yes | the end is length+32; an offset inside those 32 plays the fade |
| OxxMemory | yes | astartoffset only cleared by an instrument number |
| OxxMemoryWithRetrig | yes | Q starts at 0, never at the offset |
| ParamMemory | yes | D E F I J K L Q R S share; H/U share one; G its own |
| PatternDelays | ST3 part yes, S6x no | ST3 has no S6x; the test follows Impulse Tracker there |
| PatternDelaysRetrig | yes | docmd1 again on each repeat |
| PeriodLimit | yes | as FreqLimits |
| PeriodLimitUpper | yes | 32767 in slides and in scalec2spd |
| PortaAfterArp | yes | J only changes aspd, E/F go on from aspd |
| PortaSmpChange | GUS yes; SB swaps the sample | OpenMPT says the same about the two cards |
| RetrigAfterNoteCut | SB yes; GUS: speed 0, a held first point | ^^^ also sets end = 0, so no voice |
| RetrigSlide | yes | Q does not touch the pitch |
| TonePortamentoWithAdlibNote | yes | brokenPortamentos, by cwtv |
| VibratoTypeChange | yes | one memory, K always normal |
| weirdloop | not decided | file not here; OpenMPT itself fails |

Pattern flow was run: the logic of digread.c and s_patloop, rewritten in Python, against libxmp's row lists (in NostalgicPlayer's tests).
Pattern_Loop_St321: 136 of 136 rows. Pattern_Jump_St3_Break: 16 of 16. Pattern_Loop_St321_BreakJump: 38 of 38 after the two silent rows the list leaves out.
Pattern_Loop_St301 and _BreakJump differ: ST 3.01 looped in another way (no SB0 = this row; a jump on the row is not held back), and st3play is always 3.21.

Files: https://resources.openmpt.org/player_tests/s3m/ , 23 files, freely reachable, 302 bytes to 256 K, about 0.8 MB together. No licence stands in the
folder; the CC BY-SA 3.0 of the wiki is for the wiki's text. So: use for testing, do not ship without asking. Six are also
in NostalgicPlayer, with libxmp's expected values: Source/Ports/Tests/LibXmp.Test/Data/OpenMpt/S3M
(AmigaLimits, FreqLimits, ParamMemory, PatternDelaysRetrig, PeriodLimit, PortaSmpChange). Those .data are libxmp's output, not ST3's.

## 7. S3M files from other trackers
**Who wrote it** (https://wiki.openmpt.org/Development:_Formats/S3M, OpenMPT Load_s3m.cpp). cwtv>>12: 1 ST3, 2 Imago Orpheus (2013 PlayerPRO), 3 Impulse Tracker,
4 Schism (4100 BeRoTracker), 5 OpenMPT (5447 Graoumf, 57xx NESMusa, ultraclick 16 with empty reserve Liquid), 6 BeRoTracker, 7 CreamTracker, 0208 Akord, CA00 Camoto.
False 1320, all with special = 0 and ultraclick = 0: pan table, flags only 10/40, orders a multiple of 16 = ModPlug; even number = early Schism; flags 0 and no table =
PlayerPRO (global 64, volume 48) or Velvet Studio; flags 8 and no table = Impulse Tracker < 1.03. A "1301"-"1320" with samples and all Int:Gp = 0 is not ST3 (1300 may be).

**Samples**
- Length and loop are in points per side, not bytes. Address = ((b0<<16) | b1 | (b2<<8)) * 16, b0 the first byte.
- Flag 4: 16 bits, low byte first, 2*length bytes; format 2: value ^ 0x8000, format 1: signed.
- Flag 2: all of the left (length points), then all of the right. Bytes = length * (16 bits ? 2 : 1) * 2. ST3 plays only the left.
- Pack 4 (ModPlug), only when neither flag 4 nor 2 is set: 16 signed bytes T, then (length+1)/2 bytes. d = 0; per byte b: d += T[b&15], out; d += T[b>>4], out.
  d wraps in 8 bits and is signed whatever the format says. Bytes = 16 + (length+1)/2. MM2Flash.s3m in libxmp's test data is one.
- Pack 1 (DP30ADPCM): never used, nobody decodes it. Leave the sample silent.
- Do not cut at 64000 or c2spd at 65535 for files not from ST3 ("unreal - erosion": 155681 points). ST3 itself: samples min(c2spd, 65535), FM the low 16 bits.
- c2spd 0 is 8363 in OpenMPT, and it raises less than 1024 to 1024.

**Numbers**: instruments up to 255 (one byte), patterns 0-253 (254 and 255 are marks in the order list). libxmp and OpenMPT take these.
**Channels**: 0-7 left, 8-15 right, 16-24 FM, 25-29 drums that no ST3 ever played: silent. +128 = muted; ST3 does not even do the effects there, other trackers do.
OpenMPT 1.19 and older wrote 16-31 for ordinary channels 17-32; it always has the pan table (OpenMPT gives them that pan when the file is not from ST3).
More channels of one type (Impulse Tracker, aryx) must each get a voice of their own when the file is not from ST3; in ST3 they share one.
Volume column 128-192: panning 0-64 in OpenMPT.

**Effects.** ST3 ignores M N P W X Y Z and S5 S6 S7 S9 SF. A careful player:
- Xxx, *also in files from ST3*: people wrote it there for other players (Saga Musix, in libxmp's source; here: "ascent of the cloud eagle", 1320, SB). In S3M 00-80 is left to right (pan = x*2 of 256), A4 is surround, other values nothing. "Original" ignores it.
- Mxx channel volume 0-64, more is ignored. Nxy slide of it: x0 up x, 0y down y on ticks > 0; xF up x, Fy down y on tick 0.
- Pxy pan slide: 0y right by y*4, x0 left by x*4 (of 256) on ticks > 0; Fy, xF once on tick 0. Wxy global volume: x0 up, 0y down, in 64ths, fine as N.
- Yxy panbrello. S5x its wave, S6x x more ticks in the row, S77-S7C and Z are for instruments and filters S3M does not have: leave them out (OpenMPT keeps Z as macros).
- SAx before 3.20, not with a GUS, not FM: 0/2 normal, 1/3 swapped, 4-7 middle. O00 did nothing in ST3 <= 3.01.
- Files from 2, 3, 4 and false 1320: OpenMPT switches off the shared memory, the muted channels, slides from the arpeggio, offset without instrument, the upper pitch limit. (Not for 5, 6, 7.)

## 8. Panning
- OpenMPT, Schism: 0x33/0xCC (56/200 of 256), linear; libxmp 0x30/0xC0. Nobody keeps a Sound Blaster song hard. Mono songs: all in the middle.
- 3 and C are what ST3's GUS driver does with the same song, so it is an authentic sound too.
- st3play did that until 66fef4b, with the comment that ST3 is 100 % left or right and that he wants to be kind to headphones (sqrt law: 0.894/0.447). Now it is hard.
- So: Original hard, Clean and Enhanced 3/C. A pan table in the file is used by all of them.

**Left or right?** st3play, SB: channelnum < 8 goes to R, >= 8 to L (since 66fef4b, no comment). Manual, TECH.DOC, GUS driver (<8 = pan 3, left) and all other players: < 8 is left.
Likely reason: the port names the two bytes in the order the program sends them, and an SB Pro has the sides the other way round from an SB16; DOSBox Staging swaps them
for sbpro1/2 (`frames.emplace_back(right, left)`, https://github.com/dosbox-staging/dosbox-staging/issues/2942). Then the *sound* from an SB Pro had L on the left. It is disputed on VOGONS whether real cards swap
(https://www.vogons.org/viewtopic.php?t=50539, read only as search results). Advice: L left.

## Not checked
VOGONS did not answer (403, timeouts): only search extracts. No ST3 was run, no recording measured, the test modules were not played. OpenMPT, libxmp and Schism were read through a
summarising reader, OpenMPT and libxmp also in NostalgicPlayer's C# ports (their age against upstream not checked). BeRoTracker and CreamTracker: only their numbers found.
