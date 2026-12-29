//! TFMX by Chris Huelsbeck: eight tracks of patterns, and sounds that are small programs of their own.
//!
//! Two players, each written from the Amiga's own: the first one, and Pro, which most games use. And a third
//! for the Atari ST, which reads the same patterns.
#[cfg(test)]
mod fuzz;
pub mod atari;
mod load;
mod mixer;
mod motion;
mod old;
mod pro;
mod replay;
mod sequence;
mod tracks;

pub use load::{Kind, LoadError, Song, is_song};
pub use replay::{MADE, Replayer};
pub(crate) use tracks::PERIODS;

/// How loud a voice of the Atari's is, and how many we need for its three: each may be a tone, a noise and an
/// envelope at once.
pub const ATARI_LEVEL: f32 = 0.19;
pub const ATARI_VOICES: usize = 9;
