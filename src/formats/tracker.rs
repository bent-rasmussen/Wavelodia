//! What the trackers of the PC have in common: they mix as many voices as they like themselves.
#[cfg(test)]
pub mod fuzz;

use crate::Audible;
use crate::chips::opl;

pub use crate::engine::Place;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Loop {
    #[default]
    Not,
    Forward,
    /// Back and forth, where the points at both ends are played once.
    PingPong,
    /// Back and forth, where the points at both ends are played twice.
    Mirror,
}

/// The points of a sample.
#[derive(Clone)]
pub enum Data {
    Narrow(Vec<i8>),
    Wide(Vec<i16>),
}

impl Default for Data {
    fn default() -> Self {
        Self::Narrow(Vec::new())
    }
}

impl Data {
    /// The first `length` of them in -1..=1. Goes on with the last one up to and with `end`.
    pub fn points(&self, length: usize, end: usize) -> Vec<f32> {
        let n = length.min(end + 1);
        let mut all: Vec<f32> = match self {
            Self::Narrow(d) => d.iter().take(n).map(|&v| f32::from(v) / 128.0).collect(),
            Self::Wide(d) => d.iter().take(n).map(|&v| f32::from(v) / 32768.0).collect(),
        };
        let last = all.last().copied().unwrap_or(0.0);
        all.resize(end + 1, last);
        all
    }
}

/// The way a voice takes through a sample: from where it begins to `end`, and then around between `begin` and `end`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Path {
    pub sample: usize,
    pub around: Loop,
    pub begin: usize,
    pub end: usize,
}

/// How loud what a tracker mixes is when there is a synthesizer beside it.
pub const BESIDE_SYNTH: f32 = 2.0 / 3.0;

/// How the volume of a voice gets to where it goes, in a tracker that sees to it that nothing clicks. A new sound begins
/// from silence. In seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ease {
    /// As fast all the way, in this time.
    Line(f32),
    /// Slower and slower. This long until a third is left, or a little more.
    Curve(f32),
    /// This long to be twice as loud, or half.
    Double(f32),
}

/// A voice at the beginning of a tick.
#[derive(Debug, Clone)]
pub struct Voice {
    /// The channel that began it, which may have gone on to another note since.
    pub channel: usize,
    /// A new sound, or the same one all over again.
    pub start: bool,
    /// Its last tick.
    pub stop: bool,
    pub path: Path,
    pub at: f64,
    pub backwards: bool,
    /// Points of the sample in a second.
    pub hz: f64,
    /// 0 to 1.
    pub volume: f32,
    /// `None` if it is there at once.
    pub ease: Option<Ease>,
    /// How much of it goes left and right, where 1 and 1 is the middle. Turned over on one side, it seems to
    /// come from behind.
    pub sides: [f32; 2],
    /// Hz and how much it rings, where 0.7 is not at all.
    pub filter: Option<[f32; 2]>,
}

/// Where the sounds of a song are.
pub trait Bank: Send + Sync {
    /// A sample in -1..=1, up to and with the point at `path.end`, where it turns around.
    fn points(&self, path: Path) -> Vec<f32>;
    /// Left and right of a sample in stereo, as `points` has the one that the tracker plays; `None` if both are the same.
    fn sides(&self, _path: Path) -> Option<[Vec<f32>; 2]> {
        None
    }
    /// Points per second, at the pitch it was made at.
    fn rate(&self, sample: usize) -> f64;
    /// Whether it has more than 8 bits.
    fn fine(&self, sample: usize) -> bool;
    /// Whether the tracker draws lines between the points, or holds each one until the next.
    fn lines(&self) -> bool {
        true
    }
    /// Which instrument a sample belongs to, by any number but nought.
    fn player(&self, sample: usize) -> u32 {
        sample as u32 + 1
    }
    /// All ways through all samples that the song may take.
    fn paths(&self) -> Vec<Path>;
}

pub trait Tracker: Send {
    /// Plays a tick and returns its length in frames; `None` once the song is over.
    fn tick(&mut self) -> Option<usize>;
    /// Frames in a second.
    fn rate(&self) -> f64;
    /// The sound of the last tick as the tracker made it.
    fn mixed(&self) -> &[[i16; 2]];
    /// The sound of a synthesizer beside it, in the middle and at `opl::RATE`. What is mixed is then only `BESIDE_SYNTH` as loud.
    fn synth(&self) -> Option<&[i16]> {
        None
    }
    /// Every channel on its own, and before it was cut to 16 bits.
    fn alone(&self) -> &[Vec<f32>];
    /// What sounds in the last tick, always in the same places. Only while muted.
    fn voices(&self) -> &[Option<Voice>];
    /// The voices of the synthesizer, and which channel each one is. Only while muted.
    fn shots(&self) -> &[Option<(usize, opl::Shot)>] {
        &[]
    }
    /// How loud a voice at full volume in the middle is, where 1 is all there is room for.
    fn level(&self) -> f32;
    fn place(&self) -> Place;
    fn loops(&self) -> u32;
    /// Makes no sound, only keeps the place.
    fn mute(&mut self, on: bool);
    /// Leaves the other channels out of the sound, but not out of `alone`.
    fn hear(&mut self, only: Audible);
}
