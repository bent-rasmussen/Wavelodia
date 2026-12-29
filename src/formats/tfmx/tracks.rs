//! What patterns are like for both players.
use super::load::{Song, Tune, long, word};
use crate::engine::Place;
use std::collections::HashSet;
use std::hash::{DefaultHasher, Hash, Hasher};

/// From C to B, five octaves and a bit; the last two are the highest one again.
pub(crate) const PERIODS: [u16; 64] = [
    1710, 1614, 1524, 1438, 1357, 1281, 1209, 1141, 1077, 1017, 960, 908, 856, 810, 764, 720, 680, 642, 606, 571, 539, 509, 480, 454, 428, 404, 381, 360, 340, 320, 303, 286,
    270, 254, 240, 227, 214, 202, 191, 180, 170, 160, 151, 143, 135, 127, 120, 113, 214, 202, 191, 180, 170, 160, 151, 143, 135, 127, 120, 113, 214, 202, 191, 180,
];

/// The whole song growing louder or softer.
pub(super) struct Fade {
    volume: u8,
    to: u8,
    time: u8,
    wait: u8,
    by: i8,
    busy: bool,
}

impl Default for Fade {
    fn default() -> Self {
        Self { volume: 64, to: 64, time: 0, wait: 0, by: 0, busy: false }
    }
}

impl Fade {
    pub fn begin(&mut self, time: u8, to: u8) {
        if self.busy {
            return;
        }
        (self.busy, self.to, self.time, self.wait) = (true, to, time, time);
        if time == 0 {
            self.volume = to;
        }
        self.by = match self.volume.cmp(&to) {
            std::cmp::Ordering::Equal => 0,
            std::cmp::Ordering::Less => 1,
            std::cmp::Ordering::Greater => -1,
        };
        self.busy = self.by != 0;
    }

    /// Every voice moves it along.
    pub fn tick(&mut self) {
        if self.by == 0 {
            return;
        }
        self.wait = self.wait.wrapping_sub(1);
        if self.wait == 0 {
            self.wait = self.time;
            self.volume = self.volume.wrapping_add_signed(self.by);
            if self.volume == self.to {
                (self.by, self.busy) = (0, false);
            }
        }
    }

    pub fn volume(&self) -> u8 {
        self.volume & 0x7f
    }

    /// Whether it makes anything softer.
    pub fn soft(&self) -> bool {
        self.volume & 64 == 0
    }

    pub fn apply(&self, volume: u8) -> u8 {
        if self.volume & 64 != 0 { volume } else { (u32::from(volume) * 4 * u32::from(self.volume) >> 8) as u8 & 0x7f }
    }
}

/// Nobody waits for a tune to jump back more often than this.
const MANY: i16 = 255;

/// All there is to know about the patterns, as numbers to compare.
pub(super) struct State {
    pub all: u64,
    /// Each track on its own, if it plays.
    pub each: [Option<u64>; 8],
    /// Whether a step has just begun.
    pub new: bool,
}

#[derive(Clone, Copy, Default, Hash)]
pub(super) struct Track {
    /// Up to 0x8f it plays. 0xfe silences a voice, everything else waits for the next step.
    pub pattern: u8,
    pub transpose: u8,
    pub data: usize,
    pub at: u16,
    pub wait: u8,
    pub repeat: u8,
    pub back: (usize, u16),
}

pub(super) struct Tracks {
    pub all: [Track; 8],
    pub steps: usize,
    patterns: usize,
    first: u16,
    last: u16,
    pub step: u16,
    pub speed: u16,
    /// How often a jump back is still to be made; below 0 it has not begun.
    pub turns: i16,
    /// What a repetition in a pattern counts from before it has begun.
    fresh: u8,
    /// Times that patterns have been looked at since this step began.
    pub row: usize,
}

impl Tracks {
    pub fn new(song: &Song, tune: Tune, speed: u16) -> Self {
        Self { all: [Track { pattern: 0xff, ..Track::default() }; 8], steps: song.steps, patterns: song.patterns, first: tune.first, last: tune.last, step: tune.first, speed, turns: -1, fresh: 0, row: 0 }
    }

    pub fn fresh(mut self, repeat: u8) -> Self {
        self.fresh = repeat;
        self
    }

    pub fn pattern(&self, data: &[u8], number: u8) -> usize {
        long(data, self.patterns + 4 * usize::from(number)) as usize
    }

    /// Whether that was the last one.
    pub fn next(&mut self) -> bool {
        let over = self.step == self.last;
        self.step = if over { self.first } else { self.step.wrapping_add(1) };
        over
    }

    /// The eight patterns of a step.
    pub fn begin(&mut self, data: &[u8], at: usize) {
        for t in 0..8 {
            let [pattern, transpose] = word(data, at + 2 * t).to_be_bytes();
            let from = self.pattern(data, pattern);
            let track = &mut self.all[t];
            (track.pattern, track.transpose) = (pattern, transpose);
            // From 0x80 on, the one before plays on.
            if pattern < 0x80 {
                (track.data, track.at, track.wait, track.repeat) = (from, 0, 0, self.fresh);
            } else if pattern < 0x90 && track.data == 0 {
                // There was none before. The Amiga then plays whatever lies first in its memory.
                track.pattern = 0xff;
            }
        }
    }

    pub fn idle(&self) -> bool {
        self.all.iter().all(|t| t.pattern >= 0x90 && t.pattern != 0xfe)
    }

    /// Everything that decides what comes next.
    pub fn state(&self) -> State {
        let of = |v: &dyn Fn(&mut DefaultHasher)| {
            let mut h = DefaultHasher::new();
            v(&mut h);
            h.finish()
        };
        // What an idle track once did does not matter.
        let each = self.all.each_ref().map(|t| (t.pattern < 0x90 || t.pattern == 0xfe).then(|| of(&|h| t.hash(h))));
        // Some tunes jump back thousands of times, which is as good as for ever.
        let turns = if (-1..=MANY).contains(&self.turns) { self.turns } else { i16::MIN };
        let all = of(&|h| (self.step, self.speed, turns, each, self.all.each_ref().map(|t| t.back)).hash(h));
        State { all, each, new: self.row == 0 }
    }

    pub fn place(&self) -> Place {
        Place { position: self.step.into(), row: self.row.saturating_sub(1) }
    }
}

/// Notices when a tune has been round.
pub(super) struct Rounds {
    pub loops: u32,
    seen: HashSet<u64>,
    /// The same for each track since the step began, and whether it has come round.
    each: [(HashSet<u64>, bool); 8],
    /// When the step began.
    step: u64,
    /// How long tracks that go round apart are given to meet.
    apart: u64,
}

impl Rounds {
    pub fn new(apart: u64) -> Self {
        Self { loops: 0, seen: Default::default(), each: Default::default(), step: 0, apart }
    }

    /// Many tunes go round without ever saying so. Whenever everything about the patterns is as it was once
    /// before, the tune has started again. In a few, each track goes round by itself, and hours pass before
    /// they meet. Those have been heard once every track has come round, though not after a few seconds.
    pub fn count(&mut self, now: u64, ended: u32, state: Option<State>) {
        let mut again = false;
        if let Some(s) = state {
            again = !self.seen.insert(s.all);
            if s.new {
                self.each = Default::default();
                self.step = now;
            }
            for (e, (seen, round)) in s.each.iter().zip(&mut self.each) {
                *round |= e.is_none_or(|e| !*round && !seen.insert(e));
            }
            again |= now - self.step >= self.apart && self.each.iter().all(|e| e.1);
        }
        if ended > 0 || again {
            self.seen.clear();
            self.each = Default::default();
            self.step = now;
            self.loops += ended.max(1);
        }
    }
}
