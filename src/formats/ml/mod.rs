//! MusicLine Editor: four or eight voices of recordings and of waveforms that are morphed,
//! squeezed, mixed and filtered while they play.
//!
//! Ported from NostalgicPlayer by Thomas Neumann (MIT, see licenses/nostalgicplayer.txt), then
//! corrected against the Amiga player by Conny and Christian Cyréus, Jimmy Fredriksson and John Carehag.
mod load;
mod replay;
mod shape;
mod tables;

pub use load::{LoadError, OCTAVES, Song};
pub use replay::{Loop, Replayer, Segment, Trigger, Voice};
pub use shape::{Blend, Filter, Mix, Shape, Warp, Wave, With, places};

#[cfg(test)]
mod fuzz;
