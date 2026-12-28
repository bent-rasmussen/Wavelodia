# Songs that found mistakes

Most mistakes in Clean and Enhanced were found because somebody listened, or because a whole collection was compared with Original. These are the songs, what was wrong in them, and what looks after it now. The songs are not ours to give away. The tests use small sounds and songs of our own that have the same problem, and run on every change.

| Song | What was wrong | Why | Test |
|---|---|---|---|
| Radix, `feng shui schematics` (XM) | Clear clicks in Clean and Enhanced, soft sounds in Original. *Heard by a listener* | FastTracker 2 turns a new sound up over a few milliseconds, and we began at once | `a_new_sound_comes_in_as_its_tracker_let_it`, `a_new_sound_comes_in_as_softly_as_on_the_ultrasound` |
| Elwood, `into the shadow` (XM) | The same | The same | The same |
| Skaven, `bookworm`, `the alchemist`; Siren, `nyc streets` (IT) | Clicks at the beginning of ticks | A filter that moved was heard ringing twice | `a_filter_that_moves_does_not_click` |
| Dubmood and Zabutom, `a tribute to kootie`; 4-Mat, `broken heart` (XM); Purple Motion, `inspiration` (S3M) | Deep chip sounds clicked at every turn | Their edges were sharper than the lines that the trackers draw between the points | `a_waveform_is_as_soft_as_lines_make_it` |
| Skaven, `beyond the network` (IT) | Bright, sketchy clicks in Enhanced. *Heard by a listener* | Varied hits put echoes within 3 ms on ticks that last for one | `a_click_stays_one_click_and_as_bright` |
| Purple Motion, `when the heavens fall`; Skaven, `data jack`; Siren, `shared dig` (S3M) | Sharp hits in Enhanced, 10-14 dB more above 8 kHz than in Original | The strength of the treble that samples get was a guess | `enhanced_keeps_the_balance_that_was_heard` |
| Merge, `enlighten vector` (MOD) | A bright drum became thin in Enhanced. *Heard by a listener* | The same guess, in a song for the Amiga | The same |
| Merge, `enlighten vector` (MOD) | A cymbal was cut off. *Heard by a listener* | The composer had four voices, and something else took that one. Original does so too | `drums_ring_out` |
| Travolta, `testlast` (MOD) | Clean was more shut in than Original. *Heard by a listener* | Nothing was put above the top of the samples, where the Amiga has false tones | `clean_is_as_open_as_the_old_players_and_in_tune` |
| Merge, `checknobankh` (MOD) | Enhanced was duller than Clean. *Heard by a listener* | Balance took treble away | `treble_is_given_but_never_taken` |
| Purple Motion, `starshine` (S3M) | A jump of up to a few seconds when going to Original and back | A Sound Blaster in stereo is 1.2 % slower than Scream Tracker believes | `all_modes_are_at_the_same_place_at_the_same_time` |
| Mr. Chaos, `beat it up!`, second tune (MusicLine) | Clean and Enhanced had 10-20 dB less above 8 kHz than Original. *Heard by a listener* | The waveforms of synthesizers were drawn as smooth curves, without the mirror images that the Amiga's held points give. Those are overtones of the note, so they are in tune | `a_waveform_has_the_treble_that_held_points_gave_it` |
| The same | The bass became up to 5 dB weaker in Enhanced where all four voices play the same | They began at different places of their turns, and deep notes come from the middle, where one can take away the other | `who_joins_in_does_not_take_the_bass_away` |

Three things that sound wrong and are not:

- **Jogeir Liljedahl, `overture` (MOD)** hisses in the background in all modes. The hiss is in the looped sample itself. *Since then:* "Less hiss" in Enhanced turns it down when it is switched on; see "Hiss that goes round" in [techniques.md](techniques.md).
- **Mr. Chaos, `beat it up!` (MusicLine)**, second tune, suddenly gets quiet 27 seconds in. The composer turned all four voices down there, and brings them up again with a roll.
- **Turrican 2 and Apidya (TFMX):** where the Amiga mixed several voices into one, those come about 30 ms later in Original than in Clean, as they did then.

## Check them again

Whoever has the songs can have them played and measured:

    python tools/compare/compare_known.py PROGRAM FOLDER

It looks for them by name, and counts the bursts above 5 kHz that Original does not have. It also compares the treble of the three modes, and says when something is out of bounds. Do it after every change to how Clean or Enhanced sound. A song that finds a new mistake belongs in the table, in the script, and in a test of its own.
