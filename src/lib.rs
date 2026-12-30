//! Plays Amiga and PC tracker music: exactly as it was, clean, or taken further.
mod artist;
mod audible;
pub mod chips;
pub mod day;
pub mod engine;
pub mod file;
mod flac;
pub mod formats;
pub mod listed;
#[cfg(feature = "play")]
pub mod live;
pub mod preset;
pub mod score;
mod song;
pub mod tags;
pub mod urgent;
mod wide;

pub use artist::{Source, artist, artist_and_title, artist_from};
pub use audible::Audible;
pub use song::{HEAD, Song, companion, sounds_of, title, typed};

/// Runs something that a song could go wrong in. Songs come from anywhere, and one that finds a mistake in
/// our code must not take the program down with it.
pub fn guarded<T>(what: impl FnOnce() -> T) -> Result<T, String> {
    // What was being made is thrown away, so nobody sees it half done.
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(what)).map_err(|_| "something in this song could not be played".into())
}
