//! Impulse Tracker for the PC, by Jeffrey Lim, 1995 to 1999: up to 64 channels, whose notes may sound on
//! after the next one has begun, envelopes, and filters.
mod bank;
#[cfg(test)]
mod fuzz;
mod load;
mod mixer;
mod replay;
mod tables;

pub use bank::path;
pub use load::{Data, LoadError, Sample, Song, flag, is_song};
pub use mixer::VOICES;
pub use replay::Replayer;
