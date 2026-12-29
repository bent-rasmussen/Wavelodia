//! Art of Noise: four or eight voices of samples and stepped wavetables.
//!
//! Ported from NostalgicPlayer by Thomas Neumann and its C port by Peter Fors
//! (MIT, see licenses/nostalgicplayer.txt), then corrected against the Amiga player.
#[cfg(test)]
mod fuzz;
mod load;
mod replay;
mod tables;

pub use load::{Kind, LoadError, Song};
pub use tables::PERIODS;
pub use replay::{Loop, Replayer, Segment, Voice};
