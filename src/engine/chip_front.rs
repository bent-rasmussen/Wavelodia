//! TFMX and ProTracker for the engines: players that run the sound chip themselves.
//!
//! `Original` gets what the replayer's own sound chip puts out. For the others, the replayer runs a little
//! ahead: a sound often begins before the Amiga is told what it goes on with, and here it is good to know.
use super::cycle::{self, Table};
use super::front::{Front, Note, Place, Regs, Sound};
use super::shelf::{CYCLE, Part, Shelf};
use super::{Grade, Mode, PAULA_HZ};
use crate::chips::amiga::{Replay, Segment, Voice};
use crate::formats::{pt, tfmx};
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

/// How many ticks it runs ahead.
const AHEAD: usize = 3;
/// A loop that has moved so many ticks in a row is not worth cleaning up each time.
const RESTLESS: u8 = 3;

struct Tick {
    clocks: u64,
    voices: Vec<Voice>,
    place: Place,
    loops: u32,
    filter: Option<bool>,
}

#[derive(Clone, PartialEq)]
enum Wave {
    At(Part),
    Made(Arc<[f32]>),
}

#[derive(Clone, Default)]
enum Playing {
    #[default]
    Nothing,
    Cycle(Wave),
    /// `left` is how many of its samples are still to come before the loop.
    Pcm { first: Part, looped: Option<Part>, left: f64 },
}

struct Hand {
    playing: Playing,
    /// The waveform of the last tick.
    table: Table,
    restless: u8,
    /// Where in memory the sample it began with lies, which is as good as a number.
    who: u32,
    /// Notes that a synthesizer has played.
    struck: u32,
}

pub struct ChipFront {
    replayer: Box<dyn Replay>,
    levels: Vec<Vec<(u64, f32)>>,
    now: Option<Tick>,
    ahead: VecDeque<Tick>,
    shelf: Shelf,
    hands: Vec<Hand>,
    /// How loud each sample is if the song says nothing else, by where it starts.
    usual: HashMap<usize, f32>,
    mode: Mode,
    hurry: bool,
}

fn part(s: Segment) -> Part {
    Part { start: s.start, len: s.len }
}

impl ChipFront {
    /// `memory` holds the sounds, `whole` those of them that are recordings from which parts may be played.
    pub fn new(mut replayer: Box<dyn Replay>, voices: usize, memory: Vec<i8>, whole: Vec<Part>, mode: Mode, grade: &Grade) -> Self {
        let mut ahead = VecDeque::new();
        // `Original` never asks for them.
        let memory = if mode == Mode::Original { Vec::new() } else { memory };
        if mode != Mode::Original {
            replayer.mute(true);
            while ahead.len() < AHEAD && let Some(t) = Self::tick(&mut *replayer) {
                ahead.push_back(t);
            }
        }
        Self {
            replayer,
            levels: Vec::new(),
            now: None,
            ahead,
            shelf: Shelf::new(&memory, memory.len(), grade, grade.top(mode)).with_whole(whole),
            hands: (0..voices).map(|_| Hand { playing: Playing::Nothing, table: cycle::silence(), restless: 0, who: 0, struck: 0 }).collect(),
            usual: HashMap::new(),
            mode,
            hurry: false,
        }
    }

    pub fn tfmx(song: &tfmx::Song, tune: usize, mode: Mode, grade: &Grade) -> Self {
        let mut memory = song.samples.clone();
        // The players keep these silent.
        memory.iter_mut().take(4).for_each(|b| *b = 0);
        let mut f = Self::new(Box::new(tfmx::Replayer::new(song, tune)), if song.kind == tfmx::Kind::Seven { 7 } else { 4 }, memory, Vec::new(), mode, grade);
        f.shelf = f.shelf.with_restored(song.restored.clone());
        f
    }

    pub fn pt(song: &Arc<pt::Song>, mode: Mode, grade: &Grade) -> Self {
        let whole: Vec<_> = song.sounds().map(|(start, len)| Part { start, len }).collect();
        let mut f = Self::new(pt::replay(song.clone()), 4, song.memory.clone(), whole.clone(), mode, grade);
        f.shelf = f.shelf.with_restored(song.restored.clone());
        f.usual = song.volumes().filter(|v| v.1 > 0.0).collect();
        // Here it is known beforehand what each sample goes on with.
        let loops = song.loops().map(|(start, len)| Part { start, len });
        let all = whole.into_iter().zip(loops).filter_map(|(first, l)| Some((f.shelf.trim(first)?, f.shelf.trim(l)))).collect();
        f.shelf.prepare(all);
        f
    }

    fn tick(r: &mut dyn Replay) -> Option<Tick> {
        let clocks = r.tick()?;
        Some(Tick { clocks, voices: r.voices(), place: r.place(), loops: r.loops(), filter: r.filter() })
    }

    /// What a sound that begins now goes on with: what the chip is told before it is needed.
    fn sequel(&self, v: usize, first: Segment, now: Segment) -> Segment {
        let mut last = now;
        for t in self.ahead.iter().map(|t| &t.voices[v]) {
            if last != first || t.start.is_some() || t.made.is_some() {
                break;
            }
            last = t.next;
        }
        last
    }

    fn sound(&mut self, v: usize, voice: &Voice, seconds: f64) -> (Sound, [f64; 2]) {
        let speed = PAULA_HZ / f64::from(voice.period.max(1));
        let enhanced = self.mode == Mode::Enhanced;
        let next = if let Some(s) = voice.start { self.sequel(v, s, voice.next) } else { voice.next };
        let looped = self.shelf.trim(part(next));
        let wave = match &voice.made {
            Some(bytes) => Some(Wave::Made(bytes.iter().map(|&b| f32::from(b) / 128.0).collect())),
            None => looped.filter(|l| l.len <= CYCLE).map(Wave::At),
        };
        let hand = &mut self.hands[v];
        let (mut moved, mut now) = (false, false);
        if let Some(s) = voice.start {
            let first = self.shelf.trim(part(s));
            hand.playing = match (first, wave) {
                // A waveform from the beginning.
                (_, Some(w @ Wave::Made(_))) => Playing::Cycle(w),
                (Some(f), Some(Wave::At(l))) if f == l => Playing::Cycle(Wave::At(l)),
                (Some(first), _) => Playing::Pcm { first, looped, left: first.len as f64 },
                (None, Some(w)) => Playing::Cycle(w),
                (None, None) => looped.map_or(Playing::Nothing, |l| Playing::Pcm { first: l, looped, left: l.len as f64 }),
            };
            (now, hand.restless) = (true, 0);
        } else {
            match (&mut hand.playing, wave) {
                (Playing::Cycle(old), Some(w)) => {
                    moved = *old != w;
                    *old = w;
                }
                // From a waveform to a longer loop.
                (Playing::Cycle(_), None) => {
                    hand.playing = looped.map_or(Playing::Nothing, |l| Playing::Pcm { first: l, looped, left: l.len as f64 });
                    now = true;
                }
                (Playing::Pcm { looped: old, left, .. }, w) => {
                    if *old != looped || matches!(w, Some(Wave::Made(_))) {
                        moved = true;
                        match w {
                            // The recording is over and its loop moves on.
                            Some(w) if *left <= 0.0 => hand.playing = Playing::Cycle(w),
                            _ => *old = looped,
                        }
                    }
                }
                (Playing::Nothing, _) => {}
            }
            hand.restless = if moved { hand.restless.saturating_add(1) } else { 0 };
        }
        if !voice.on {
            hand.playing = Playing::Nothing;
        }
        match &mut hand.playing {
            Playing::Nothing => (Sound::Silence, [440.0, 0.0]),
            Playing::Cycle(w) => {
                let hz = speed / match w {
                    Wave::At(p) => p.len,
                    Wave::Made(m) => m.len(),
                } as f64;
                let to = match w {
                    _ if self.hurry => hand.table.clone(),
                    // It will not come again.
                    Wave::Made(m) => self.shelf.passing(m, hz),
                    Wave::At(p) if hand.restless > 0 => self.shelf.passing(self.shelf.wave(*p), hz),
                    Wave::At(p) => self.shelf.table(*p, hz),
                };
                let from = std::mem::replace(&mut hand.table, to.clone());
                // One waveform turns into the next instead of making way for it.
                let (from, span) = if moved && enhanced { (from, [0.0, 1.0]) } else { (to.clone(), [1.0; 2]) };
                (Sound::Cycle { hz, from, to, span }, [hz; 2])
            }
            Playing::Pcm { first, looped, left } => {
                let ended = *left <= 0.0;
                *left -= speed * seconds;
                let ear = self.shelf.listen(*first);
                let (start, then, finer) = match looped {
                    // The loop has moved on, so what came before it does not matter.
                    Some(l) if moved && ended && !now => {
                        let (stretch, finer) = if hand.restless > RESTLESS { self.shelf.finer(*l) } else { let (_, then, finer) = self.shelf.sample(*l, Some(*l)); (then, finer) };
                        (None, stretch, finer)
                    }
                    _ => {
                        let (a, b, finer) = self.shelf.sample(*first, *looped);
                        let touch = self.usual.get(&first.start).map_or(1.0, |usual| voice.volume / usual);
                        // On the way to somewhere else one note is as good as the next, and need not be made.
                        let turn = if self.hurry { &mut 0 } else { &mut hand.struck };
                        let own = if now && looped.is_none() { self.shelf.strike(*first, speed, touch, turn) } else { None };
                        (Some(own.unwrap_or(a)), b, finer)
                    }
                };
                (Sound::Pcm { speed: speed * finer, now: start.filter(|_| now), then, part: 0.0 }, [ear.bright * speed, ear.tone * speed])
            }
        }
    }
}

impl Front for ChipFront {
    fn advance(&mut self) -> Option<u64> {
        if self.mode == Mode::Original {
            let clocks = self.replayer.tick()?;
            self.levels = self.replayer.levels();
            return Some(clocks);
        }
        self.now = self.ahead.pop_front();
        self.ahead.extend(Self::tick(&mut *self.replayer));
        self.now.as_ref().map(|t| t.clocks)
    }

    fn loops(&self) -> u32 {
        self.now.as_ref().map_or_else(|| self.replayer.loops(), |t| t.loops)
    }

    fn place(&self) -> Place {
        self.now.as_ref().map_or_else(|| self.replayer.place(), |t| t.place)
    }

    fn filter(&self) -> Option<bool> {
        self.now.as_ref().map_or_else(|| self.replayer.filter(), |t| t.filter)
    }

    fn regs(&mut self) -> Vec<Regs> {
        Vec::new()
    }

    fn exact(&self) -> bool {
        true
    }

    fn levels(&mut self) -> Vec<Vec<(u64, f32)>> {
        std::mem::take(&mut self.levels)
    }

    fn clean_loops(&mut self, on: bool) {
        self.shelf.clean = on;
    }

    fn notes(&mut self) -> Vec<Option<Note>> {
        let Some(tick) = self.now.take() else { return Vec::new() };
        let seconds = tick.clocks as f64 / PAULA_HZ;
        let notes = tick.voices.iter().enumerate().map(|(v, voice)| {
            let (sound, [heard, tone]) = self.sound(v, voice, seconds);
            if let Some(s) = voice.start {
                self.hands[v].who = self.shelf.whole(part(s)).start as u32 + 1;
            }
            Some(Note { heard: heard as f32, tone: tone as f32, gain: voice.volume, start: voice.start.is_some(), sound, seat: None, who: self.hands[v].who, struck: false })
        }).collect();
        self.now = Some(tick);
        notes
    }

    fn hurry(&mut self, on: bool) {
        self.hurry = on;
    }
}
