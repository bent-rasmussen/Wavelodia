//! AHX: file loading, the replayer and the original 8-bit waveforms.
//!
//! The replayer logic is a Rust port of ahx2play by Olav Sørensen
//! (BSD-3-Clause, see licenses/ahx2play.txt), itself a port of AHX 2.3d-sp3.
mod load;
mod replay;
mod tables;
pub mod waves;
#[cfg(test)]
mod fuzz;

pub use load::{Instrument, LoadError, Song};
pub use replay::{Replayer, Shape, Tick, Voice, WaveSel};

/// PAL Paula clock in Hz.
pub const PAULA_HZ: f64 = 28_375_160.0 / 8.0;
