//! FastTracker 2 for the PC, by Fredrik Huss and Magnus Hogdahl of Triton, 1994 to 1997: up to 32 channels,
//! instruments of up to 16 samples with envelopes and a vibrato of their own.
mod bank;
#[cfg(test)]
mod fuzz;
mod load;
mod mixer;
mod replay;
mod tables;

pub use load::{Instrument, LoadError, SAMPLES, Sample, Song, is_mod, is_song};
pub use mixer::LEVEL;
pub use replay::Replayer;
