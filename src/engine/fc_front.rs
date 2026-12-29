//! Future Composer for the engines.
use super::front::{Action, Front, Note, Place, Played, Regs, Sound};
use super::shelf::{CYCLE, Part, Shelf};
use super::tuning::{self, Tuning};
use super::{Grade, Mode, PAULA_HZ};
use crate::formats::fc::{Dma, Replayer, Segment, Song, TICK, Voice};

/// What a voice is playing.
#[derive(Clone, Copy, Default)]
enum Playing {
    #[default]
    Nothing,
    /// A waveform on its way to the next one, how long that takes and how far it is, in ticks.
    Cycle { from: Part, to: Part, ticks: u8, age: u8 },
    Pcm { first: Part, looped: Option<Part> },
}

pub struct FcFront<'a> {
    replayer: Replayer<'a>,
    tick: [Voice; 4],
    shelf: Shelf,
    voices: [Playing; 4],
    enhanced: bool,
    old: bool,
    /// By which table the notes are put right, if they are.
    tuning: Option<&'static Tuning>,
    song: &'a Song,
}

fn part(s: Segment) -> Part {
    Part { start: s.start, len: s.len }
}

impl<'a> FcFront<'a> {
    pub fn new(song: &'a Song, mode: Mode, grade: &Grade) -> Self {
        let enhanced = mode == Mode::Enhanced;
        let mut replayer = Replayer::new(song);
        // Nothing is asked for before the first `advance`; this only fills the space.
        let tick = replayer.tick();
        Self { replayer: Replayer::new(song), tick, shelf: Shelf::new(&song.memory, song.end, grade, grade.top(mode)), voices: Default::default(), enhanced, old: song.old, tuning: None, song }
    }
}

impl Front for FcFront<'_> {
    fn advance(&mut self) -> Option<u64> {
        self.tick = self.replayer.tick();
        Some(TICK)
    }

    fn loops(&self) -> u32 {
        self.replayer.loops
    }

    fn place(&self) -> Place {
        self.replayer.place()
    }

    fn played(&self, voice: usize) -> Option<Played> {
        let v = self.tick.get(voice).filter(|v| v.on)?;
        let start = match self.voices[voice] {
            Playing::Nothing => return None,
            Playing::Cycle { to, .. } => to.start,
            Playing::Pcm { first, .. } => first.start,
        };
        Some(Played { id: self.song.at(start)? as u32 + 1, rate: PAULA_HZ / f64::from(v.period.max(1)), lies: None })
    }

    fn regs(&mut self) -> Vec<Regs> {
        // Both players wait for ten lines of the picture before voices start and again before loops are set.
        // 1.3 leaves period and volume for last.
        const WAIT: f64 = 10.4 * 227.0 / TICK as f64;
        let late = [WAIT, 2.0 * WAIT, if self.old { 2.0 * WAIT } else { 0.0 }];
        self.tick.iter().map(|v| {
            let part = |s: Option<Segment>| s.map(|s| self.shelf.raw(part(s)));
            let action = match v.dma {
                Dma::Stop => Action::Stop,
                Dma::Start(s) => Action::Play { now: part(Some(s)), queued: None, then: part(v.then.or(Some(s))) },
                Dma::Keep if v.on && (v.queued.is_some() || v.then.is_some()) => Action::Play { now: None, queued: part(v.queued), then: part(v.then.or(v.queued)) },
                Dma::Keep => Action::Keep,
            };
            Regs { period: v.period, volume: f32::from(v.volume) / 64.0, action, late }
        }).collect()
    }

    fn clean_loops(&mut self, on: bool) {
        self.shelf.clean = on;
    }

    fn true_tuning(&mut self, on: bool) {
        self.tuning = on.then(|| &*tuning::USUAL);
    }

    fn notes(&mut self) -> Vec<Option<Note>> {
        let mut out = Vec::with_capacity(4);
        for (c, v) in self.tick.into_iter().enumerate() {
            let speed = PAULA_HZ / tuning::period(self.tuning, 0, v.period);
            let start = matches!(v.dma, Dma::Start(_));
            if let Playing::Cycle { age, .. } = &mut self.voices[c] {
                *age = age.saturating_add(1);
            }
            if let Some(s) = v.sound {
                let (first, looped) = (self.shelf.trim(part(s.first)), s.looped.and_then(|l| self.shelf.trim(part(l))));
                let wave = looped.filter(|l| l.len <= CYCLE && first.is_some_and(|f| f == *l));
                self.voices[c] = match (wave, self.voices[c], first) {
                    // The next waveform of a row.
                    (Some(to), Playing::Cycle { to: from, .. }, _) if !s.start && self.enhanced => Playing::Cycle { from, to, ticks: v.wave_ticks.clamp(1, 8), age: 0 },
                    (Some(to), Playing::Nothing | Playing::Cycle { .. }, _) => Playing::Cycle { from: to, to, ticks: 1, age: 0 },
                    (Some(to), _, _) if s.start => Playing::Cycle { from: to, to, ticks: 1, age: 0 },
                    // New contents for a recording that plays: they follow when it runs out.
                    (_, Playing::Pcm { first: old, .. }, Some(first)) if !s.start => Playing::Pcm { first: old, looped: Some(looped.unwrap_or(first)) },
                    (_, _, Some(first)) => Playing::Pcm { first, looped },
                    (_, _, None) => Playing::Nothing,
                };
            }
            let playing = if v.on { self.voices[c] } else { Playing::Nothing };
            let (sound, heard, tone) = match playing {
                Playing::Nothing => (Sound::Silence, 440.0, 0.0),
                Playing::Cycle { from, to, ticks, age } => {
                    let hz = speed / to.len as f64;
                    let span = if from == to { [1.0; 2] } else { [0.0, 1.0].map(|t| ((f32::from(age) + t) / f32::from(ticks)).min(1.0)) };
                    let to = self.shelf.table(to, hz);
                    let from = if span[0] < 1.0 { self.shelf.table(from, hz) } else { to.clone() };
                    (Sound::Cycle { hz, from, to, span }, hz as f32, hz as f32)
                }
                Playing::Pcm { first, looped } => {
                    let ear = self.shelf.listen(first);
                    let (now, then, finer) = self.shelf.sample(first, looped);
                    let own = if start { self.shelf.synth(first, looped) } else { None };
                    (Sound::Pcm { speed: speed * finer, now: start.then_some(now), then, part: 0.0, own, side: None }, (ear.bright * speed) as f32, (ear.tone * speed) as f32)
                }
            };
            out.push(Some(Note { heard, tone, gain: if self.enhanced { v.fine_volume } else { f32::from(v.volume) / 64.0 }, start, sound, seat: None, who: v.instrument, struck: false }));
        }
        out
    }
}
