//! Paula channels without aliasing: every new sample is a band-limited step.
use super::dsp::StepSynth;
use super::front::{Action, Regs, Stretch};
use super::{Grade, PAULA_HZ};
use std::sync::Arc;

/// A voice whose every level is known, and when it begins.
pub struct Exact {
    synth: StepSynth,
    per_clock: f64,
    level: f64,
}

impl Exact {
    /// `clock` is how many clocks there are in a second.
    pub fn new(rate: f64, grade: &Grade, clock: f64) -> Self {
        Self { synth: StepSynth::new(rate, grade), per_clock: rate / clock, level: 0.0 }
    }

    /// `n` samples; `start` is where among them the clock of `levels` begins.
    pub fn tick(&mut self, levels: &[(u64, f32)], start: f64, n: usize, each: impl FnMut(usize, f32)) {
        for &(at, level) in levels {
            let level = f64::from(level);
            // The last moment of a tick may lie in the next block, where it is heard a sample early.
            self.synth.step((start + at as f64 * self.per_clock).clamp(0.0, n as f64), level - self.level);
            self.level = level;
        }
        self.synth.read(n, each);
    }
}

/// Clocks per line of the picture. Each voice gets one word, two samples, in a line, never more.
const LINE: f64 = 227.0;

/// Plays a stretch, then whatever is lined up after it, two samples at a time as the chip does:
/// when a word begins to sound, the next one is fetched. So what comes after a stretch is settled when
/// its last word begins. Period and volume take effect at the next sample.
pub struct Paula {
    synth: StepSynth,
    per_clock: f64,
    /// Output samples until the next sample, from the start of the coming block.
    next: f64,
    level: f64,
    /// The word that sounds, which half of it is next, and when it began.
    word: [f32; 2],
    half: usize,
    began: f64,
    /// The word after that.
    fetched: Option<[f32; 2]>,
    /// The chip has seen that it is switched off.
    idle: bool,
    /// Where words are fetched from.
    now: Option<Stretch>,
    at: usize,
    then: Option<Stretch>,
    /// `now` is the loop and not what came before it.
    looping: bool,
    /// Where the coming block begins in a line of the picture, in output samples.
    line: f64,
    /// Only keep the place, make no sound.
    mute: bool,
    pub period: u16,
    pub volume: f32,
}

impl Paula {
    pub fn new(rate: f64, grade: &Grade) -> Self {
        Self {
            synth: StepSynth::new(rate, grade),
            per_clock: rate / PAULA_HZ,
            next: 0.0,
            level: 0.0,
            word: [0.0; 2],
            half: 0,
            began: 0.0,
            fetched: None,
            idle: true,
            now: None,
            at: 0,
            then: None,
            looping: false,
            line: 0.0,
            mute: false,
            period: 200,
            volume: 0.0,
        }
    }

    /// Where in a free-running loop to begin; two players differ here.
    pub fn start_at(&mut self, sample: usize) {
        self.at = sample;
    }

    /// New contents for the loop. If it is running it keeps its place, unless its length changes:
    /// then it plays to its end first.
    pub fn swap(&mut self, s: Stretch) {
        self.then = Some(s.clone());
        match &self.now {
            Some(now) if !self.looping || now.len != s.len => {}
            Some(_) => self.now = Some(s),
            None => {
                let at = self.at % s.len.max(1);
                self.begin(s, at, true);
            }
        }
    }

    fn begin(&mut self, s: Stretch, at: usize, looping: bool) {
        (self.now, self.at, self.looping) = (Some(s), at, looping);
        (self.half, self.began, self.idle) = (0, f64::NEG_INFINITY, false);
        self.fetched = self.fetch();
    }

    fn fetch(&mut self) -> Option<[f32; 2]> {
        let now = self.now.as_ref()?;
        if self.at >= now.len {
            self.at -= now.len;
            (self.now, self.looping) = (self.then.clone(), true);
        }
        // Silence, if nothing follows.
        let Some(now) = &self.now else { return Some([0.0; 2]) };
        let word = [self.at, self.at + 1].map(|i| now.data[now.start + i % now.len.max(1)]);
        self.at += 2;
        Some(word)
    }

    fn set(&mut self, at: f64, sample: f32) {
        let level = if self.mute { 0.0 } else { f64::from(sample * self.volume) };
        if level != self.level {
            self.synth.step(at, level - self.level);
            self.level = level;
        }
    }

    pub fn run(&mut self, from: f64, to: f64) {
        self.next = self.next.max(from);
        let length = f64::from(self.period.max(1)) * self.per_clock;
        let line = LINE * self.per_clock;
        let short = f64::from(self.period) * 2.0 < LINE;
        while self.next < to {
            if self.half == 0 {
                // Below period 114 the chip wants words faster than it gets them, and plays the old one again.
                let lines = |t: f64| ((self.line + t) / line).floor();
                if !(short && lines(self.next) == lines(self.began)) {
                    let Some(word) = self.fetched else {
                        // The voice is off. Its last sample stays, at whatever volume is set.
                        self.set(self.next, self.word[1]);
                        self.next = to;
                        self.idle = true;
                        return;
                    };
                    self.word = word;
                    self.fetched = self.fetch();
                }
                self.began = self.next;
            }
            self.set(self.next, self.word[self.half]);
            self.half ^= 1;
            self.next += length;
        }
    }

    pub fn read(&mut self, n: usize, each: impl FnMut(usize, f32)) {
        self.next -= n as f64;
        self.began -= n as f64;
        self.line = (self.line + n as f64) % (LINE * self.per_clock);
        self.synth.read(n, each);
    }

    /// The tick passes unheard.
    pub fn skip(&mut self, r: &Regs, n: usize) {
        self.mute = true;
        self.tick(r, n, |_, _| {});
        self.mute = false;
    }

    pub fn skip_on(&mut self, n: usize) {
        self.mute = true;
        self.run(0.0, n as f64);
        self.read(n, |_, _| {});
        self.mute = false;
    }

    /// One tick with these registers.
    pub fn tick(&mut self, r: &Regs, n: usize, each: impl FnMut(usize, f32)) {
        let whole = n as f64;
        let [start, set, settle] = r.late.map(|t| t * whole);
        if settle == 0.0 {
            (self.period, self.volume) = (r.period, r.volume);
        }
        match &r.action {
            Action::Keep => {}
            Action::Swap(s) => self.swap(s.clone()),
            Action::Stop => (self.now, self.fetched, self.then) = (None, None, None),
            Action::Play { now, queued, then } => {
                if let Some(s) = now {
                    // The voice is switched off now and on again at `start`.
                    let before = (self.now.take(), self.fetched.take());
                    self.run(0.0, start);
                    if start > 0.0 && !self.idle {
                        // The chip looks only between two words, and a low note may take longer over one than
                        // the break lasts. Then nothing starts over: the new sound follows when the old ends.
                        (self.now, self.fetched) = before;
                        self.then = Some(s.clone());
                    } else {
                        // A note may be nothing but its loop.
                        let looping = then.as_ref().is_some_and(|t| Arc::ptr_eq(&t.data, &s.data) && (t.start, t.len) == (s.start, s.len));
                        // The registers hold the note itself until its loop is put there.
                        self.then = Some(s.clone());
                        self.begin(s.clone(), 0, looping);
                        self.next = start;
                    }
                } else {
                    if queued.is_some() {
                        self.then = queued.clone();
                    }
                    self.run(0.0, start);
                }
                self.run(start, set);
                self.then = then.clone();
                match (&self.now, &self.then, self.fetched) {
                    (None, Some(s), None) => self.begin(s.clone(), 0, true),
                    // The last word before it still sounds.
                    (None, Some(s), Some(_)) => {
                        (self.now, self.at, self.looping) = (Some(s.clone()), 0, true);
                        self.fetched = self.fetch();
                    }
                    _ => {}
                }
            }
        }
        // Anything before has been played already.
        self.run(0.0, settle);
        (self.period, self.volume) = (r.period, r.volume);
        self.run(0.0, whole);
        self.read(n, each);
    }
}
