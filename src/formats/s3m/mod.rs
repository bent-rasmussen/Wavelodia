//! Scream Tracker 3 for the PC, by Sami Tammilehto of Future Crew, 1994: up to 16 channels of samples, on a Sound
//! Blaster or a Gravis Ultrasound, and 9 of the synthesizer that sat on most sound cards.
mod bank;
mod fm;
#[cfg(test)]
mod fuzz;
#[cfg(test)]
mod heard;
mod gus;
mod load;
mod replay;
mod sb;
mod slot;
mod tables;

pub use load::{Card, Instrument, Kind, LoadError, Song, is_song};
pub use replay::{Replayer, level, slower};
