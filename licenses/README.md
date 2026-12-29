# Whose work is in here

Wavelodia itself is under the MIT licence, see [LICENSE](../LICENSE). Some of its players are translations of players
that others wrote, and those parts keep the licence they had:

| Where | From | Licence |
|---|---|---|
| `src/formats/ahx/` | ahx2play by Olav Sørensen | BSD-3-Clause, [ahx2play.txt](ahx2play.txt) |
| `src/formats/pt/` | pt2-clone and PT2.3F by Olav Sørensen | BSD-3-Clause, [pt2-clone.txt](pt2-clone.txt) |
| What the programs before ProTracker did, in `src/formats/pt/old.rs` | NostalgicPlayer by Thomas Neumann | MIT, [nostalgicplayer.txt](nostalgicplayer.txt) |
| `src/formats/xm/` | ft2play by Olav Sørensen | BSD-3-Clause, [ft2play.txt](ft2play.txt) |
| `src/formats/it/` | it2play by Olav Sørensen, after Impulse Tracker by Jeffrey Lim | BSD-3-Clause, [it2play.txt](it2play.txt) and [impulse-tracker.txt](impulse-tracker.txt) |
| `src/formats/s3m/` | st3play by Olav Sørensen | BSD-3-Clause, [st3play.txt](st3play.txt) |
| `src/chips/opl.rs` | st3play, after Opal from Reality Adlib Tracker (public domain) with fixes from OpenMPT | BSD-3-Clause, [st3play.txt](st3play.txt) and [openmpt.txt](openmpt.txt) |
| `src/formats/aon/`, `src/formats/ml/`, and the waveforms in `src/formats/fc/tables.rs` | NostalgicPlayer by Thomas Neumann, and its C port by Peter Fors | MIT, [nostalgicplayer.txt](nostalgicplayer.txt) |
| How to tell the TFMX players apart, in `src/formats/tfmx/load.rs` | amifilemagic.c in UADE by Heikki Orsila and Michael Doering | GPL or public domain, used here as public domain |
| `native/libshlwapi.a` | the crate winapi | MIT or Apache-2.0, see `native/README.md` in the source |

The licences of every library and font that is built into the programs are in [libraries.txt](libraries.txt). It is
written by `tools/notices.py`. One of them asks for more than its text: Symphonia reads the recordings, is under
MPL-2.0 and is used unchanged; its source is at <https://github.com/pdeljanov/Symphonia>.

## The original players

The code for Art of Noise and MusicLine began as translations of NostalgicPlayer. That for Future Composer and TFMX was
written from how the Amiga players themselves behave: by studying the programs, and by listening to what they send to the
sound chip; NostalgicPlayer was a guide for Future Composer. The parts for StarTrekker's synthetic sounds and for TFMX on the
Atari ST were written in the same way, from the Audio Sculpture replayer by The Synchron Assembly and the Atari player
adapted by Wanted Team, both as found in UADE. All were then corrected against those programs.

The formats and players are the work of others, and this would be nothing without them: AHX by Dexter and Pink of Abyss,
Art of Noise by Bastian Spiegel, MusicLine Editor by Conny and Christian Cyréus, Jimmy Fredriksson and John Carehag, Future Composer by SuperSero, TFMX by Chris Huelsbeck, StarTrekker by Exolon of Fairlight, ProTracker by Lars Hamre, Anders Hamre, Sven
Vahsen and Rune Johnsrud, FastTracker 2 by Fredrik Huss and Magnus Högdahl, Impulse Tracker by Jeffrey Lim, and
Scream Tracker 3 by Sami Tammilehto.

Do you hold the rights to something here, and want it done differently? Please open an issue.

No music by others is in this repository. Everything in `testdata/` is made by scripts in `tools/`.
