# How exact it is, and how good

Original is the ground everything else stands on, so it is held against the original players. The Amiga ones run as machine code
in UADE, an emulator; the PC ones are the ports by Olav Sørensen, which follow the trackers' own source code.
**Nothing has been measured on real hardware.** The scripts are in `tools/` in the source.

## Original against the original players

| What | Result |
|---|---|
| AHX: pitch and volume, tick by tick | The same in 13 real songs, 6 of our own and 24 random ones that use every command. Left out is what depends on chance: outside its tables and lists, AHX reads whatever is in memory |
| AHX: the waveform of each voice in each tick | The same in 12 real songs and in our own. In songs with 100 ticks a second or more, single ticks differ, because AHX is still copying the wave while the chip plays it. At the shortest period, 113, the chip repeats some bytes, and which ones depends on where the picture happens to be; there it is the same kind of sound only |
| MusicLine and Future Composer: pitch and volume | The same everywhere |
| Art of Noise: pitch and volume | Pitch the same, volume 98 to 100 %. UADE's player for 4 voices has zeros for +2 and +6 in the table of effects 15 and 16; the one for 8 voices has the whole table, and so do we |
| TFMX: pitch and volume, 39 real songs and 9 of our own | The same in 29 songs, at least 99.9 % in the others |
| TFMX on the Atari ST: pitch and volume, the first tune of 13 real songs and 2 of our own | The same everywhere. What the player tells the sound chip is checked, the sound of the chip is not |
| StarTrekker with synthetic sounds: pitch and volume, 45 real songs and one of our own, 30 seconds of each | The same from the first note to the last |
| ProTracker: pitch and volume | At least 99.5 % in every song |
| The sound itself, 151 songs of the Amiga formats, nearly all picked at random | Typically −56 to −60 dB apart |
| The mixers for 8 voices | 99 % of all samples the same in MusicLine; 94 to 100 % of all pieces in Art of Noise |
| Impulse Tracker against it2play | Every sample the same in 6 real songs, 6 of our own and 211 of 216 random ones |
| FastTracker 2 against ft2play | Every sample the same in 8 real songs, 6 of our own and 200 random ones |
| Scream Tracker 3 against st3play, both cards and the AdLib chip | Every number the same in 10 real songs, 6 of our own and over 1,400 random ones, once st3play is changed in six places where we think ST3 did something else (see [s3m-history.md](s3m-history.md)) |
| WAV, FLAC, MP3 and OGG against libsndfile, 39 files | WAV and FLAC number for number, MP3 and OGG within −124 dB. ADPCM in WAV is −35 to −38 dB apart |

All 3,112 songs that Modland had in AHX, Art of Noise, MusicLine, Future Composer and TFMX have been played to the end. None
hangs, and none stops the program.

In nine rare cases we follow AHX itself and not ahx2play, because the machine code of AHX 2.3d-sp3 says otherwise.
Four concern the notes: a new instrument clears the speed of slides in the track, not of those in its own list; a note cut
after 0 ticks does nothing; an instrument that does not exist leaves the last one playing; and jumps past position 99 land
where they should. Five concern the waveforms: a pulse asked to be far too wide becomes the narrowest one; filters from
0x80 in the track wait for the instrument's list; a filter that has waited is heard at once; the limits of the pulse width are
ordered with their sign; and noise begins at an even address.

## The better sound

| What | Result |
|---|---|
| Aliasing of a simple player | −11 to −27 dB |
| Aliasing, Original and Clean | −89 to −111 dB |
| Aliasing, Enhanced with Tape | −76 to −89 dB live, −88 to −106 dB in the best quality. Push-pull is the worst live, −62 dB |
| Short waveforms against the curve they were made from | Error −49 dB, against −43 dB for a plain curve through the points; false treble −79 against −54 dB |
| Reading of samples, measured as libsamplerate does | 91 dB signal to noise and 91 % bandwidth live, 111 dB and 98 % in the best quality. The best of libsamplerate: 145 dB and 96 %. An 8-bit sample has about 50 dB itself |
| The tail of the reverb against ideal noise | Varies by 5.9 dB, noise by 5.4; echo density 0.77 after 25 ms, where 1 is ideal |
| Restored treble of 8-bit samples against real recordings | 6 to 12 dB off on average in 22 sounds, for it is made as strong as the old players had it and not as the recording was. Without it, that treble is missing altogether |
| New treble of MP3, OGG and 22 kHz recordings against what the encoder took away | Typically 4 to 14 dB off from moment to moment, and 15 to 33 dB for MP3 at 64 kbit/s. Without it, 35 to 45 dB is missing |
| Loudness of the presets against Original | Within 0.3 dB on average over three songs, 0.9 dB at most |

Good numbers are not the same as good sound. The settings were chosen by such measurements, and have been judged by few
ears so far.
