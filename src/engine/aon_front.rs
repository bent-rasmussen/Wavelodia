//! Art of Noise for the engines.
use super::instead::Synth;
use super::curve;
use super::cycle::{Cycles, Table};
use super::front::{Action, Front, Note, Place, Played, Regs, Sound, Stretch};
use super::mixers::AonMixer;
use super::tuning::{self, Tuning};
use super::restore::{self, Heard, Sample, Top, UP};
use super::{Grade, Mode, PAULA_HZ};
use crate::formats::aon::{Loop, Replayer, Segment, Song, Voice};
use std::collections::HashMap;
use std::sync::Arc;

/// Loops up to this long are waveforms rather than recordings.
const CYCLE: usize = 256;

/// What a voice is playing.
#[derive(Clone, Copy, Default)]
enum Playing {
    #[default]
    Nothing,
    Cycle { from: Segment, to: Segment, age: u8 },
    Pcm,
}

pub struct AonFront<'a> {
    replayer: Replayer<'a>,
    tick: Vec<Voice>,
    /// All waves in a row, and where each starts.
    memory: Arc<[f32]>,
    starts: Vec<usize>,
    ear: Vec<Heard>,
    cycles: Cycles<Segment>,
    restored: HashMap<(usize, usize, Option<Segment>), Arc<Sample>>,
    clean: bool,
    /// With the wave and where its first part ends.
    voices: Vec<(Playing, usize, usize)>,
    enhanced: bool,
    /// What samples get above their own top, if they are restored.
    top: Top,
    /// Start sounds where the sound chip can.
    even: bool,
    /// How the Amiga plays eight voices.
    mixer: Option<AonMixer>,
    /// By which table the notes are put right, if they are.
    tuning: Option<&'static Tuning>,
    /// By which row of it, for each instrument.
    tuned: Vec<u8>,
    /// For the list of its instruments.
    played: Vec<Option<Played>>,
}

impl<'a> AonFront<'a> {
    pub fn new(song: &'a Song, mode: Mode, grade: &Grade) -> Self {
        let memory: Arc<[f32]> = song.before.iter().chain(song.waves.iter().flatten()).map(|&b| f32::from(b) / 128.0).collect();
        let starts: Vec<_> = song.room.iter().map(|r| memory.len() - r).collect();
        Self {
            replayer: Replayer::new(song),
            tick: Vec::new(),
            ear: song.waves.iter().zip(&starts).map(|(w, &s)| restore::listen(&memory[s..s + w.len()])).collect(),
            memory,
            starts,
            cycles: Cycles::new(grade.top_hz, grade.tables_per_octave),
            restored: HashMap::new(),
            clean: false,
            voices: vec![(Playing::Nothing, 0, 0); song.channels],
            enhanced: mode == Mode::Enhanced,
            top: grade.top(mode).unwrap_or(grade.plain()),
            even: mode == Mode::Original,
            tuning: None,
            tuned: song.instruments.iter().map(|i| i.fine_tune).collect(),
            played: vec![None; song.channels],
            mixer: (mode == Mode::Original && song.channels > 4).then(|| AonMixer::new(song)),
        }
    }

    fn stretch(&self, s: Segment) -> Stretch {
        let mut start = self.starts[s.wave] + s.start;
        // Songs are packed without gaps, so many waves begin at odd addresses, and the chip ignores the
        // lowest bit. The silent word at the end is the player's own.
        if self.even && s.wave + 1 < self.starts.len() {
            start &= !1;
        }
        Stretch { data: self.memory.clone(), start, len: s.len }
    }

    fn table(&mut self, s: Segment, hz: f64) -> Table {
        let wave = &self.memory[self.starts[s.wave] + s.start..][..s.len];
        self.cycles.table(&s, hz, s.len, || curve::redraw_held(wave))
    }

    fn restored(&mut self, wave: usize, end: usize, looped: Option<Segment>) -> Arc<Sample> {
        let (memory, starts) = (&self.memory, &self.starts);
        let top = self.top;
        let make = || {
            let l = looped.map(|l| &memory[starts[l.wave] + l.start..][..l.len]);
            Arc::new(restore::restore(&memory[starts[wave]..][..end], l, top))
        };
        self.restored.entry((wave, end, looped)).or_insert_with(make).choose(self.clean)
    }

    /// The parts to play, and how much finer they are.
    fn pcm(&mut self, wave: usize, end: usize, now: Option<Segment>, then: Option<Segment>) -> (Option<Stretch>, Option<Stretch>, f64, Option<Arc<Synth>>) {
        let sample = self.restored(wave, end, then);
        let own = sample.synth.clone().filter(|_| now.is_some_and(|s| s.start == 0 && s.len == end));
        let now = now.map(|s| Stretch { data: sample.data.clone(), start: s.start * UP, len: s.len * UP });
        (now, sample.looped.clone(), UP as f64, own)
    }
}

impl Front for AonFront<'_> {
    fn advance(&mut self) -> Option<u64> {
        self.tick = self.replayer.tick();
        Some(self.replayer.tick_clocks())
    }

    fn loops(&self) -> u32 {
        self.replayer.loops
    }

    fn place(&self) -> Place {
        self.replayer.place()
    }

    fn filter(&self) -> Option<bool> {
        self.replayer.filter
    }

    fn mixer(&self) -> Option<u32> {
        self.mixer.as_ref().map(|_| AonMixer::PERIOD)
    }

    fn mixed(&mut self) -> Vec<Vec<f32>> {
        let clocks = self.replayer.tick_clocks();
        self.mixer.as_mut().map_or_else(Vec::new, |m| m.tick(&self.tick, clocks))
    }

    fn played(&self, voice: usize) -> Option<Played> {
        *self.played.get(voice)?
    }

    fn regs(&mut self) -> Vec<Regs> {
        self.tick.iter().map(|v| {
            let part = |s: Option<Segment>| s.map(|s| self.stretch(s));
            let action = match v.repeat {
                Loop::Keep if v.trigger.is_none() && v.queued.is_none() => Action::Keep,
                Loop::To(r) => Action::Play { now: part(v.trigger), queued: part(v.queued), then: part(Some(r)) },
                _ => Action::Play { now: part(v.trigger), queued: part(v.queued), then: None },
            };
            // The 4-voice player starts notes a third of a tick late, and sets loops a third after that.
            let late = if self.tick.len() == 4 { [1.0 / 3.0, 2.0 / 3.0, 0.0] } else { [0.0; 3] };
            Regs { period: v.period, volume: f32::from(v.volume) / 64.0, action, late }
        }).collect()
    }

    fn finer(&self) -> f64 {
        UP as f64
    }

    fn clean_loops(&mut self, on: bool) {
        self.clean = on;
    }

    fn true_tuning(&mut self, on: bool) {
        self.tuning = on.then(|| &*tuning::AON);
    }

    fn notes(&mut self) -> Vec<Option<Note>> {
        let mut out = Vec::with_capacity(self.tick.len());
        for (c, v) in std::mem::take(&mut self.tick).into_iter().enumerate() {
            let speed = PAULA_HZ / tuning::period(self.tuning, self.tuned.get((v.instrument as usize).wrapping_sub(1)).copied().unwrap_or(0), v.period);
            // A loop of a single word is only a level or a whine at the edge of the sample rate.
            let looped = if let Loop::To(r) = v.repeat { Some(r).filter(|r| r.len > 2) } else { None };
            let trigger = v.trigger.or(v.queued);
            let (mut playing, mut wave, mut end) = self.voices[c];
            let start = trigger.is_some();
            let cycle = |t: Segment| looped.filter(|r| v.synth || r.len <= CYCLE && (t == *r || t.wave == r.wave && t.len <= CYCLE && t.len == r.len));
            let mut now = None;
            if let Some(t) = trigger {
                (wave, end) = (t.wave, t.start + t.len);
                playing = if cycle(t).is_some() { Playing::Cycle { from: t, to: t, age: 0 } } else { Playing::Pcm };
                now = Some(t);
            } else if let (Playing::Cycle { from, to, age }, Some(r)) = (playing, looped) {
                playing = if r != to && r.len <= CYCLE { Playing::Cycle { from: to, to: r, age: 0 } } else { Playing::Cycle { from, to, age: age.saturating_add(1) } };
            } else if let (Playing::Nothing, Some(r)) = (playing, looped) {
                // A loop set on a voice that never played.
                (playing, now, wave, end) = (Playing::Pcm, Some(r), r.wave, r.start + r.len);
            }
            self.voices[c] = (playing, wave, end);
            self.played[c] = (!matches!(playing, Playing::Nothing)).then_some(Played { id: v.instrument, rate: speed, lies: None });
            let (sound, heard, tone) = match playing {
                Playing::Nothing => (Sound::Silence, 440.0, 0.0),
                Playing::Cycle { from, to, age } => {
                    let hz = speed / to.len as f64;
                    // A wavetable glides through its steps instead of jumping.
                    let ticks = f32::from(v.wave_ticks);
                    let span = if self.enhanced && from != to { [0.0, 1.0].map(|t| ((f32::from(age) + t) / ticks).min(1.0)) } else { [1.0; 2] };
                    let to = self.table(to, hz);
                    let from = if span[0] < 1.0 { self.table(from, hz) } else { to.clone() };
                    (Sound::Cycle { hz, from, to, span }, hz as f32, hz as f32)
                }
                Playing::Pcm => {
                    let (now, then, finer, own) = self.pcm(wave, end, now, looped);
                    let ear = self.ear.get(wave).copied().unwrap_or(Heard { bright: 0.1, tone: 0.0 });
                    (Sound::Pcm { speed: speed * finer, now, then, part: 0.0, own, side: None }, (ear.bright * speed) as f32, (ear.tone * speed) as f32)
                }
            };
            let gain = if self.enhanced { v.fine_volume } else { f32::from(v.volume) / 64.0 };
            out.push(Some(Note { heard, tone, gain, start, sound, seat: None, who: v.instrument, struck: false }));
        }
        out
    }
}
