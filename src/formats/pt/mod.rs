//! ProTracker modules with four voices, those of its relatives NoiseTracker and StarTrekker, those from trackers on a PC,
//! and the older ones with 15 samples.
//!
//! After the replayer of ProTracker 2.3 as Olav Sørensen has written it down in PT2.3F (68000) and
//! pt2-clone (C), see licenses/pt2-clone.txt. StarTrekker has its own. They run on a model of the Amiga's sound chip.
#[cfg(test)]
mod fuzz;
mod load;
mod old;
mod pc;
mod replay;
mod star;
mod tables;

pub use load::{LoadError, ROWS, SIGNATURE, Song, Tracker, is_song};
pub use old::is_old;
pub use replay::Replayer;

/// The numbers for the notes, a row for each way to tune a sample.
pub fn periods() -> Vec<Vec<u16>> {
    tables::PERIODS.chunks_exact(tables::NOTES).map(|r| r[..tables::NOTES - 1].iter().map(|&p| p as u16).collect()).collect()
}

/// The player of the program it was made with.
pub fn replay(song: std::sync::Arc<Song>) -> Box<dyn crate::chips::amiga::Replay> {
    if song.made_with == Tracker::StarTrekker { Box::new(star::Star::new(song)) } else { Box::new(Replayer::new(song)) }
}
