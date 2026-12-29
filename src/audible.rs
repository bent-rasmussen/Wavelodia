//! Which voices of a song are heard. The others play along in silence, so that everything else stays as it is.

/// The voices as they are numbered in `Block::voices`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Audible(u64);

impl Default for Audible {
    fn default() -> Self {
        Self::ALL
    }
}

impl Audible {
    pub const ALL: Self = Self(u64::MAX);
    pub const NONE: Self = Self(0);

    /// Only those that `is` says yes to. No song has more than 64.
    pub fn only(is: impl Fn(usize) -> bool) -> Self {
        Self((0..64).filter(|&v| is(v)).fold(0, |all, v| all | 1 << v))
    }

    /// Those of both.
    pub fn or(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// This one too.
    pub fn with(self, voice: usize) -> Self {
        Self(self.0 | 1u64.checked_shl(voice as u32).unwrap_or(0))
    }

    pub fn has(self, voice: usize) -> bool {
        voice >= 64 || self.0 >> voice & 1 == 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Song;
    use crate::engine::{Block, Mode, Options, Player, Stage};

    /// What is heard, and every voice alone.
    fn made(song: &Song, mode: Mode, heard: Audible) -> (Vec<[f32; 2]>, Vec<Vec<f32>>) {
        let o = Options { heard, stage: Stage::Off, room: 0.0, max_seconds: 1.5, ..Options::default() };
        let (mut p, mut block, mut out, mut voices) = (Player::new(song, mode, &o), Block::default(), Vec::new(), Vec::new());
        while p.time() < 1.5 && p.next_block(&mut block) {
            out.extend_from_slice(&block.frames);
            voices.resize_with(block.voices.len(), Vec::new);
            voices.iter_mut().zip(&block.voices).for_each(|(all, v): (&mut Vec<f32>, _)| all.extend_from_slice(v));
        }
        (out, voices)
    }

    /// A voice that the program does not show must never be heard. PLACE is a folder with more songs to try.
    #[test]
    fn what_is_never_used_is_never_heard() {
        let own = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata");
        let more = std::env::var("PLACE").ok();
        let files: Vec<_> = std::fs::read_dir(more.as_ref().map_or(own, Into::into)).unwrap().map(|f| f.unwrap().path()).collect();
        let next = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|s| {
            for _ in 0..6 {
                s.spawn(|| while let Some(path) = files.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    let name = path.file_name().unwrap().to_string_lossy();
                    let Some(song) = Song::open(path).ok().filter(|s| !s.recorded()) else { continue };
                    let (seconds, analysis) = crate::engine::measure(&song, 0);
                    let o = Options { max_seconds: seconds.min(600.0), ..Options::default() };
                    let (mut p, mut block, mut loud) = (Player::new(&song, Mode::Original, &o), Block::default(), vec![0.0f32; song.channels(0)]);
                    while p.time() < seconds.min(600.0) && p.next_block(&mut block) {
                        loud.iter_mut().zip(&block.voices).for_each(|(l, v)| *l = l.max(swings(v)));
                    }
                    let shown = (0..loud.len()).filter(|v| analysis.used.has(*v)).count();
                    let heard = loud.iter().filter(|l| **l > 0.0).count();
                    // The filter in the song list says the same as the window. In torture2.s3m a card goes on with a voice that
                    // the song has stopped, which only shows when it is played.
                    let counted = analysis.sounds.voices;
                    assert!((shown.saturating_sub(1)..=shown).contains(&counted), "{name}: {counted} counted, {shown} shown, {heard} heard");
                    println!("{name}: {} voices, {counted} counted, {shown} used, {heard} heard", loud.len());
                    for (v, l) in loud.iter().enumerate() {
                        assert!(*l == 0.0 || analysis.used.has(v), "{name}: voice {} is heard, {l}", v + 1);
                    }
                });
            }
        });
    }

    /// How far it swings to and fro. A card goes on holding the last point of a sample, louder or softer, which nobody hears.
    fn swings(x: &[f32]) -> f32 {
        let (low, high) = x.iter().fold((f32::MAX, f32::MIN), |(l, h), s| (l.min(*s), h.max(*s)));
        let turns = x.windows(3).filter(|w| (w[1] - w[0]) * (w[2] - w[1]) < 0.0).count();
        if turns > 3 { high - low } else { 0.0 }
    }

    fn power(x: impl Iterator<Item = f32>) -> f64 {
        x.map(|v| f64::from(v).powi(2)).sum()
    }

    #[test]
    fn a_voice_that_is_left_out_is_not_heard_and_nothing_else_changes() {
        let songs = ["demo.ahx", "demo4.aon", "demo8.aon", "demo4.ml", "demo8.ml", "demo.fc", "demo.tfx", "seven.tfx", "atari.tfx", "demo.mod", "eight.mod", "demo.xm", "demo.it", "demo.s3m", "fm.s3m", "tone.flac"];
        std::thread::scope(|s| {
            for name in songs {
                s.spawn(move || {
                    let song = Song::open(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata").join(name)).unwrap();
                    for mode in Mode::ALL {
                        let (all, voices) = made(&song, mode, Audible::ALL);
                        let loud = power(all.iter().flatten().copied());
                        assert!(loud > 0.0, "{name} {mode:?}");
                        let (none, alone) = made(&song, mode, Audible::only(|_| false));
                        let left = 10.0 * (power(none.iter().flatten().copied()) / loud).log10();
                        assert!(left < -60.0, "{name} {mode:?}: {left:.1} dB of nothing");
                        assert!(voices == alone, "{name} {mode:?}: the pictures of the voices changed");
                        let halves = [0, 1].map(|h| made(&song, mode, Audible::only(|v| v % 2 == h)).0);
                        let off = all.iter().zip(&halves[0]).zip(&halves[1]).flat_map(|((a, x), y)| [0, 1].map(|s| a[s] - x[s] - y[s]));
                        let off = 10.0 * (power(off) / loud).log10();
                        println!("{name} {mode:?}: the halves are {off:.1} dB from the whole");
                        // The mixers of the PC round and cut off, and in Enhanced the voices do something to each other.
                        assert!(off < [-60.0, -120.0, -12.0][Mode::ALL.iter().position(|m| *m == mode).unwrap()], "{name} {mode:?}: {off:.1}");
                    }
                });
            }
        });
    }
}
