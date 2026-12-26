# Amiga formats for later

A selection of music formats that might be added, not a complete list. What the player plays today is in the [README](../README.md).

- **Names and endings** were checked against [UADE's list of formats](https://gitlab.com/uade-music-player/uade/-/blob/master/eagleplayer.conf) and [the folders at Modland](https://ftp.modland.com/pub/modules/) on 23 December 2026. Formats marked \* are not in UADE's list, and their endings have not been checked.
- **Descriptions and games** are written from memory.
- Many Amiga files have the type at the front of the name, for example `mdat.song` instead of `song.mdat`.

## Synthesis and chip sound

| Format | Ending | Why it is interesting |
|---|---|---|
| HivelyTracker \* | `.hvl` | AHX extended to 16 channels and stereo |
| PreTracker | `.prt` | Modern, from one of the people behind AHX |
| SidMon 1 and 2 | `.sid1` `.sid` `.sid2` | Two rather different formats. `.sid` is also used for C64 music |
| Sonic Arranger | `.sa` | Many synthesis effects, used in Ambermoon |
| Digital Mugician 1 and 2 | `.dmu` `.dmu2` | Wavetable effects, 7 voices in version 2 |
| SoundMon 2.0 and 2.2 | `.bp` `.bp3` | Samples and small synth waves |
| Delta Music 1 and 2 | `.dm1` `.dm2` | Simple, characteristic synthesis |
| Synthesis and InStereo! | `.syn` `.is` `.is20` | Related wavetable formats |
| Voodoo Supreme Synthesizer | `.vss` | Rare, pure synthesis |
| OctaMED | `.med` `.mmd0`-`.mmd3` | Synth and hybrid sounds, many channels |

## The composers' own formats

| Format | Ending | Known from |
|---|---|---|
| Jochen Hippel | `.hip` `.hipc` `.hip7` | Wings of Death, Amberstar |
| David Whittaker | `.dw` | Shadow of the Beast |
| Richard Joseph | `.rjp` + samples in a file of their own | The Chaos Engine |
| Tim Follin | `.tf` | Ghouls 'n Ghosts |
| Rob Hubbard | `.rh` | Various game conversions |
| Maniacs of Noise | `.mon` | The music of Jeroen Tel |
| Ben Daglish | `.bd` | Various games |
| Ron Klaren | `.rk` | Various games |
| Fred | `.fred` | Various games |

## Unusual trackers

| Format | Ending | Why it is interesting |
|---|---|---|
| JamCracker | `.jam` | Samples mixed with small synth waves |
| Oktalyzer | `.okt` | 8 channels by mixing in software |
| Face The Music | `.ftm` | 8 channels and small effect scripts |
| DigiBooster | `.digi` | Up to 8 channels |
| DigiBooster Pro \* | `.dbm` | Many channels and echo |
| Symphonie \* | `.symmod` | Mixing in software on a grand scale, with DSP effects |
| SoundFX | `.sfx` | Close to ordinary MOD |
| Quadra Composer | `.emod` | Close to ordinary MOD |
| Game Music Creator | `.gmc` | Close to ordinary MOD |
| Aegis Sonix | `.smus` `.snx` `.tiny` | Written in notes, and with real synth instruments |

## Packed or generated

- **The Player 6.1** (`.p61` \*), **ProRunner** and **NoisePacker**: packed MOD files.
- **Cinter** and **AmigaKlang** \*: work out samples at the start and are used in 4K and 64K intros. They are tools for the code of intros, not song formats with files of their own at Modland.

## In which order

1. **SidMon 2**: a clear synth character, which suits the project.
2. **Sonic Arranger**: for the same reason, and with more synthesis effects.
3. **PreTracker**: closest to AHX in spirit and still in use.
4. **Jochen Hippel**: related to Future Composer, so some of the work may be of use again.

## What to work from

- **Songs for testing:** Modland, sorted by format. `tools/research/fetch_modland.py` fetches them.
- **How it should sound:** UADE, which runs the original 68k players. It does not cover the formats marked \*.
- **Readable code:** NostalgicPlayer (C#) has many of the formats. Check the licence of each format before using any of it.
