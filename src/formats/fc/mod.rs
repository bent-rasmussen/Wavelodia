//! Future Composer 1.3 and 1.4: four voices, each a sound that a list of volumes and a list of pitches
//! and waveforms run over.
//!
//! Written from the two Amiga players themselves, with NostalgicPlayer by Thomas Neumann
//! (MIT, see licenses/nostalgicplayer.txt) as a guide.
#[cfg(test)]
mod fuzz;
mod load;
mod replay;
mod tables;

pub use load::{LoadError, Segment, Song};
pub use replay::{Dma, Replayer, Sound, TICK, Voice};
