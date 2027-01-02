# Tools for measuring and comparing

Nothing here is needed to build or use Wavelodia. The programs are in Rust, the scripts in Python 3.12:

```
cargo build --release --workspace
pip install -r tools/requirements.txt
```

## The original players as judges

**The PC trackers** need no more than a checkout of the player in question. The script compiles it with the small C
compiler in `cc.py`, plays songs in both, and compares every sample. Run a script without arguments to see how it is used.

| Script | Against |
|---|---|
| `compare/compare_it.py` | [it2play](https://github.com/8bitbubsy/it2play) |
| `compare/compare_xm.py` | [ft2play](https://github.com/8bitbubsy/ft2play) |
| `compare/compare_s3m.py ... --mend all` | [st3play](https://github.com/8bitbubsy/st3play), commit 14dfb28. `--mend` changes the six places told of in [s3m-history.md](../docs/s3m-history.md); without it they show as differences |

`compare/compare_many.py` does it for a list of songs, several at once, and goes on where it was stopped. It takes MODs against UADE
as well. `compare/compare_loudness.py` holds Clean against Original in such a list.

**The Amiga players** were run in [UADE](https://zakalwe.fi/uade/) with a small change, which is not included here: it
writes what the emulated sound chip is told and what comes out of it. A dump is two files:

- `NAME.regs`: for each frame and each of the four voices, period and volume as two unsigned 16-bit numbers.
- `NAME.f32`: for each frame, the output of the four voices as 32-bit floats.

The frame rate is part of the call. 44336.1875 Hz is one frame for 80 clocks, and 443361.875 Hz one for 8.

| Script | What it compares |
|---|---|
| `compare/compare_uade.py` | AHX: pitch, volume and voices |
| `compare/compare_ahx_waves.py` | AHX: the waveform in each tick |
| `compare/compare_aon.py` | Art of Noise, MusicLine and Future Composer: pitch and volume |
| `compare/compare_chip.py` | TFMX, ProTracker and StarTrekker (UADE's player AudioSculpture): pitch, volume and voices |
| `compare/compare_atari.py` | TFMX for the Atari ST (UADE's player TFMX_ST): pitch and volume |
| `compare/compare_waves.py` | MusicLine's waveforms, byte by byte |
| `compare/compare_mix.py`, `compare_aon_mix.py`, `compare_pairs.py` | The mixers for 8 voices |
| `compare/compare_sound.py`, `compare_voices.py`, `compare_ticks.py` | The sound of each voice |

**Others**

| | |
|---|---|
| `compare/compare_audio.py` | WAV, FLAC, MP3 and OGG against libsndfile |
| `compare/compare_modes.py` | Clean and Enhanced against Original, voice by voice |
| `compare/compare_builds.py` | Two builds of the player, or two ways to play, in all that an ear would notice. **For every change to the sound**; `--prove` puts known faults into a song and sees that all are found |
| `compare/each_voice.py` | Each voice of a song by itself, with everything on, against Clean or an older build: what has it less of than before? `--why` tells which switch takes it |
| `compare/one_voice.py` | One voice from one moment to another, in all that can be told of it: bands, the edge of a bass, and what lies between its tones |
| `compare/gate.py` | Runs the ones above on 21 songs of all formats, and says whether a build passed. **Nobody hears one that has not** |
| `compare/compare_speed.py` | Two builds of the player: how much work it is to begin a song and to play it, and whether the sound is the same to the last bit |
| `compare/compare_known.py` | The songs in [docs/problem-songs.md](../docs/problem-songs.md) once more: clicks, and the treble of the three modes |
| `compare/listening_page.py` | Makes a page to compare pairs of sounds by ear, with verdicts and **a field for notes at each pair**. Every page for listening is made with it |
| `compare/listen.py` | Balance, width, mono and dynamics of finished files |
| `research/measure_crown.py` | The new treble of recordings against the lost one |
| `research/wavelets_*.py` | An experiment that was dropped; kept because it says why |
| `research/fetch_modland.py` | Gets songs from Modland. Keep them outside this folder: they are the music of others |
| `what_to_test.py` | How far a change reaches, and which tests it calls for. Needs no more than Python and git |
| `notices.py` | Writes `licenses/libraries.txt` |
| `icon.py` | Makes the icon from the pictures in `packaging/icon/`. Needs [ImageMagick](https://imagemagick.org) |
| `logo.py` | Makes the logo on top of the README, with the moving tagline. Needs ImageMagick and numpy |

## Programs

`cargo run --release -p wavelodia-tools --bin NAME`

| | |
|---|---|
| `aliasing`, `wavetables`, `restoring` | The measurements in [docs/accuracy.md](../docs/accuracy.md) |
| `level`, `level_recorded`, `presets` | Loudness of modes, stages and presets, and speed |
| `speed` | How many times faster than the song each mode is, in its worst second |
| `strings` | How well the strings suit a song |
| `movement` | How much of a song has movement in long notes, and how much |
| `improvements` | What varied hits, early reflections and click-free loops each do to a song, and what they cost |
| `all_songs` | Plays every song in a folder to the end |
| `voices`, `mix`, `dump*`, `peek_chip` | What the scripts compare, and a look inside |

## Test songs

`testsongs/make_*.py FOLDER` write the songs in `testdata/`: a short tune for each format, and random ones that use every command.
`tone.*` are written by `compare/compare_audio.py tone`.
