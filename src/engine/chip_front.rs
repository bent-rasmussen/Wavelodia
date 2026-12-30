//! TFMX and ProTracker for the engines: players that run the sound chip themselves.
//!
//! `Original` gets what the replayer's own sound chip puts out. For the others, the replayer runs a little
//! ahead: a sound often begins before the Amiga is told what it goes on with, and here it is good to know.
use super::cycle::{self, Table};
use super::front::{Front, Note, Place, Played, Regs, Sound, Stretch};
use super::shelf::{CYCLE, Part, Shelf};
use super::tuning::{self, Tuning};
use super::{Grade, Mode, PAULA_HZ};
use crate::chips::amiga::{Replay, Segment, Voice};
use crate::formats::{pt, tfmx};
use std::collections::VecDeque;
use std::sync::Arc;

/// How many ticks it runs ahead.
const AHEAD: usize = 3;
/// How many ticks it takes from when the player with seven voices has decided on something until it is heard in the four that
/// it adds up itself. It does so at the beginning of the next tick, and by then the chip still has one piece to play.
const MIXED: usize = 2;
/// A loop that has moved so many ticks in a row is not worth cleaning up each time.
const RESTLESS: u8 = 3;

/// How many seconds of a round may be left that nobody waits for.
const SOON: f64 = 0.003;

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
    /// How far into its round the chip is by the end of the tick, in samples.
    at: f64,
    restless: u8,
    /// Where in memory the sample it began with lies, which is as good as a number.
    who: u32,
    /// Points in a second.
    speed: f64,
}

pub struct ChipFront {
    replayer: Box<dyn Replay>,
    levels: Vec<Vec<(u64, f32)>>,
    now: Option<Tick>,
    ahead: VecDeque<Tick>,
    /// What the last voices are to do `MIXED` ticks from when they were told.
    waiting: VecDeque<Vec<Voice>>,
    shelf: Shelf,
    hands: Vec<Hand>,
    mode: Mode,
    hurry: bool,
    /// Whether there is nothing but samples, as in ProTracker. TFMX makes sounds of the shortest of them.
    plain: bool,
    /// The notes come from a PC, and nothing has to be put right.
    in_tune: bool,
    /// By which table the notes are put right, if they are.
    tuning: Option<&'static Tuning>,
}

fn part(s: Segment) -> Part {
    Part { start: s.start, len: s.len }
}

impl ChipFront {
    /// `memory` holds the sounds, `whole` those of them that are recordings from which parts may be played.
    pub fn new(mut replayer: Box<dyn Replay>, voices: usize, memory: Vec<i8>, whole: Vec<Part>, mode: Mode, grade: &Grade) -> Self {
        let (mut ahead, mut waiting) = (VecDeque::new(), VecDeque::new());
        // `Original` never asks for them.
        let memory = if mode == Mode::Original { Vec::new() } else { memory };
        if mode != Mode::Original {
            replayer.mute(true);
            while ahead.len() < AHEAD && let Some(t) = Self::tick(&mut *replayer, &mut waiting) {
                ahead.push_back(t);
            }
        }
        Self {
            replayer,
            levels: Vec::new(),
            now: None,
            ahead,
            waiting,
            shelf: Shelf::new(&memory, memory.len(), grade, grade.top(mode)).with_whole(whole),
            hands: (0..voices).map(|_| Hand { playing: Playing::Nothing, table: cycle::silence(), at: 0.0, restless: 0, who: 0, speed: 0.0 }).collect(),
            mode,
            hurry: false,
            plain: false,
            in_tune: false,
            tuning: None,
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
        f.plain = true;
        f.in_tune = song.made_with == pt::Tracker::Other;
        // Here it is known beforehand what each sample goes on with.
        let loops = song.loops().map(|(start, len)| Part { start, len });
        let all = whole.into_iter().zip(loops).filter_map(|(first, l)| Some((f.shelf.trim(first)?, f.shelf.trim(l)))).collect();
        f.shelf.prepare(all);
        f
    }

    fn tick(r: &mut dyn Replay, waiting: &mut VecDeque<Vec<Voice>>) -> Option<Tick> {
        let clocks = r.tick()?;
        let mut voices = r.voices();
        if voices.len() > 4 {
            waiting.push_back(voices.split_off(3));
            if waiting.len() > MIXED {
                voices.extend(waiting.pop_front().into_iter().flatten());
            } else {
                let silent = |v: &Voice| Voice { start: None, on: false, made: None, ..v.clone() };
                voices.extend(waiting[0].iter().map(silent));
            }
        }
        Some(Tick { clocks, voices, place: r.place(), loops: r.loops(), filter: r.filter() })
    }

    /// What a sound that begins now goes on with: what the chip is told before it is needed. A short one that is through
    /// before that begins again. `period` is how fast it goes, in quarters of a clock, and `clocks` how long this tick is.
    fn sequel(&self, v: usize, first: Segment, now: Segment, period: u64, clocks: u64) -> Segment {
        let long = first.len as u64 * period / 4;
        let (mut last, mut told) = (now, clocks);
        for tick in &self.ahead {
            let t = &tick.voices[v];
            if last != first || long < told || t.start.is_some() || t.made.is_some() {
                break;
            }
            last = t.next;
            told += tick.clocks;
        }
        last
    }

    fn sound(&mut self, v: usize, voice: &Voice, clocks: u64) -> (Sound, [f64; 2]) {
        let speed = PAULA_HZ / (tuning::period(self.tuning, voice.tuned, voice.period.max(1)) + f64::from(voice.quarters) / 4.0);
        let enhanced = self.mode == Mode::Enhanced;
        let next = if let Some(s) = voice.start { self.sequel(v, s, voice.next, 4 * u64::from(voice.period) + u64::from(voice.quarters), clocks) } else { voice.next };
        let looped = self.shelf.trim(part(next));
        let wave = match &voice.made {
            Some(bytes) => Some(Wave::Made(bytes.iter().map(|&b| f32::from(b) / 128.0).collect())),
            None => looped.filter(|l| l.len <= CYCLE).map(Wave::At),
        };
        let hand = &mut self.hands[v];
        hand.speed = speed;
        let (mut moved, mut now) = (false, false);
        // Where in it a recording begins.
        let mut from = 0.0;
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
            (now, hand.restless, hand.at) = (true, 0, 0.0);
        } else {
            match (&mut hand.playing, wave) {
                (Playing::Cycle(old), Some(w)) => {
                    moved = *old != w;
                    *old = w;
                }
                // From a waveform to a longer loop.
                (Playing::Cycle(old), None) => {
                    let first = match old {
                        // The chip finishes its round first. Drums that are made of a short piece of hiss live on that.
                        Wave::At(p) if (p.len as f64 - hand.at) > speed * SOON => {
                            from = hand.at;
                            Some(*p)
                        }
                        _ => looped,
                    };
                    hand.playing = first.filter(|_| looped.is_some()).map_or(Playing::Nothing, |f| Playing::Pcm { first: f, looped, left: f.len as f64 - from });
                    now = true;
                }
                (Playing::Pcm { looped: old, left, .. }, w) => {
                    if *old != looped || matches!(w, Some(Wave::Made(_))) {
                        moved = true;
                        // The chip finishes what it is at. A waveform is through in no time, but a recording that goes round may not be.
                        if let Some(old) = old.filter(|o| o.len > CYCLE && *left <= 0.0) {
                            *left = old.len as f64 - (-*left % old.len as f64);
                        }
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
                let len = match w {
                    Wave::At(p) => p.len,
                    Wave::Made(m) => m.len(),
                } as f64;
                let hz = speed / len;
                hand.at = (hand.at + speed * clocks as f64 / PAULA_HZ) % len;
                let to = match w {
                    // Those of a tracker come again, and tell how much treble it has.
                    _ if self.hurry && !(self.plain && hand.restless == 0) => hand.table.clone(),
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
                *left -= speed * clocks as f64 / PAULA_HZ;
                let ear = self.shelf.listen(*first);
                let mut own = None;
                let (start, then, finer) = match looped {
                    // The loop has moved on, so what came before it does not matter.
                    Some(l) if moved && ended && !now => {
                        let (stretch, finer) = if hand.restless > RESTLESS { self.shelf.finer(*l) } else { let (_, then, finer) = self.shelf.sample(*l, Some(*l)); (then, finer) };
                        (None, stretch, finer)
                    }
                    _ => {
                        let (a, b, finer) = self.shelf.sample(*first, *looped);
                        own = if now && from == 0.0 { self.shelf.synth(*first, *looped) } else { None };
                        let skip = ((from * finer) as usize).min(a.len);
                        (Some(Stretch { data: a.data, start: a.start + skip, len: a.len - skip }), b, finer)
                    }
                };
                (Sound::Pcm { speed: speed * finer, now: start.filter(|_| now), then, part: 0.0, own, side: None }, [ear.bright * speed, ear.tone * speed])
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
        self.ahead.extend(Self::tick(&mut *self.replayer, &mut self.waiting));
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

    fn points(&self, voice: usize) -> Option<usize> {
        match self.hands.get(voice).filter(|_| self.plain)?.playing {
            Playing::Cycle(Wave::At(p)) => Some(p.len),
            _ => None,
        }
    }

    fn played(&self, voice: usize) -> Option<Played> {
        let h = self.hands.get(voice).filter(|h| h.who > 0)?;
        let ends = |p: Part| [p.start, p.start + p.len];
        let lies = match h.playing {
            Playing::Nothing | Playing::Cycle(Wave::Made(_)) => return None,
            Playing::Cycle(Wave::At(p)) => ([p.start, p.len], Some(ends(p))),
            Playing::Pcm { first, looped, .. } => ([first.start, first.len], looped.map(ends)),
        };
        Some(Played { id: h.who, rate: h.speed, lies: Some(lies) })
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

    fn true_tuning(&mut self, on: bool) {
        self.tuning = (on && !self.in_tune).then(|| if self.plain { &*tuning::PROTRACKER } else { &*tuning::TFMX });
    }

    fn notes(&mut self) -> Vec<Option<Note>> {
        let Some(tick) = self.now.take() else { return Vec::new() };
        let notes = tick.voices.iter().enumerate().map(|(v, voice)| {
            let (sound, [heard, tone]) = self.sound(v, voice, tick.clocks);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chips::amiga::Register;
    use crate::engine::Quality;

    /// Ticks of a fiftieth of a second, told beforehand.
    struct Told(VecDeque<Vec<Voice>>, Vec<Voice>);

    const TICK: u64 = 70_937;

    impl Replay for Told {
        fn tick(&mut self) -> Option<u64> {
            self.1 = self.0.pop_front()?;
            Some(TICK)
        }
        fn levels(&mut self) -> Vec<Vec<(u64, f32)>> {
            Vec::new()
        }
        fn voices(&mut self) -> Vec<Voice> {
            self.1.clone()
        }
        fn place(&self) -> Place {
            Place::default()
        }
        fn loops(&self) -> u32 {
            0
        }
        fn mute(&mut self, _: bool) {}
        fn compare(&mut self, _: u64) {}
        fn log(&mut self) -> Vec<(u64, usize, Register, u16)> {
            Vec::new()
        }
    }

    fn told(ticks: Vec<Vec<Voice>>) -> ChipFront {
        let memory = (0..8000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as i8).collect();
        let voices = ticks[0].len();
        ChipFront::new(Box::new(Told(ticks.into(), Vec::new())), voices, memory, Vec::new(), Mode::Clean, &Quality::Live.grade(48_000))
    }

    fn voice(period: u16, start: Option<(usize, usize)>, next: (usize, usize)) -> Voice {
        let s = |(start, len)| Segment { start, len };
        Voice { period, quarters: 0, tuned: 0, volume: 1.0, start: start.map(s), next: s(next), on: true, made: None }
    }

    #[test]
    fn voices_that_the_player_adds_up_come_when_they_did() {
        let tick = |i: usize| vec![voice(200, (i == 0).then_some((0, 2000)), (0, 2000)); 7];
        let mut f = told((0..6).map(tick).collect());
        let mut first = [None; 7];
        for t in 0..5 {
            f.advance().unwrap();
            for (v, n) in f.notes().into_iter().enumerate() {
                if n.is_some_and(|n| n.start) {
                    first[v] = Some(t);
                }
            }
        }
        assert_eq!(first, [Some(0), Some(0), Some(0), Some(MIXED), Some(MIXED), Some(MIXED), Some(MIXED)]);
    }

    /// The chip would begin again with all that it plays. What is given something else in time, or is silent by then, has no loop.
    #[test]
    fn a_loop_is_what_goes_round() {
        let whole = (100, 2000);
        // It takes a little less than six ticks.
        let heard = |then: (usize, usize), ends: usize| {
            let mut all: Vec<Vec<Voice>> = (0..10).map(|t| vec![voice(200, (t == 0).then_some(whole), if t < 4 { whole } else { then })]).collect();
            all.iter_mut().skip(ends).for_each(|v| v[0].volume = 0.0);
            let heard = super::super::work::heard_in(&mut told(all), 10);
            assert_eq!(heard.len(), 1);
            heard[0].lies.unwrap()
        };
        assert_eq!(heard(whole, 10), ([100, 2000], Some([100, 2100])));
        assert_eq!(heard(whole, 5), ([100, 2000], None));
        assert_eq!(heard((1500, 600), 10), ([100, 2000], Some([1500, 2100])));
        assert_eq!(heard((1500, 600), 5), ([100, 2000], None));
    }

    #[test]
    fn a_short_sound_goes_round_until_it_is_told_otherwise() {
        // 256 points at this speed are through in half a tick, so it goes round before the next sound is told.
        let (short, long) = ((0, 256), (3000, 1000));
        let mut f = told(vec![vec![voice(135, Some(short), short)], vec![voice(303, None, long)], vec![voice(303, None, long)], vec![voice(303, None, long)]]);
        f.advance().unwrap();
        assert!(matches!(f.notes()[0].as_ref().unwrap().sound, Sound::Cycle { .. }));
        let at = TICK as f64 / 135.0 % 256.0;
        f.advance().unwrap();
        // Then the chip is in the middle of a round, and finishes it.
        let Sound::Pcm { now: Some(now), then: Some(then), .. } = f.notes().remove(0).unwrap().sound else { panic!() };
        let finer = then.len as f64 / 1000.0;
        assert!((now.len as f64 / finer - (256.0 - at)).abs() < 1.0, "{} of {}", now.len as f64 / finer, 256.0 - at);
        // One that lasts longer than that is told in time what it goes on with, and does not go round.
        let mut f = told(vec![vec![voice(428, Some(short), short)], vec![voice(428, None, long)], vec![voice(428, None, long)]]);
        f.advance().unwrap();
        let Sound::Pcm { now: Some(now), then: Some(then), .. } = f.notes().remove(0).unwrap().sound else { panic!() };
        assert_eq!((now.len as f64 / finer, then.len as f64 / finer), (256.0, 1000.0));
    }

    #[test]
    fn a_loop_finishes_its_round_before_the_next_sound() {
        let (one, two) = ((0, 1000), (3000, 1200));
        let mut ticks = vec![vec![voice(300, Some(one), one)]];
        ticks.extend((0..6).map(|_| vec![voice(300, None, one)]));
        ticks.extend((0..3).map(|_| vec![voice(300, None, two)]));
        let mut f = told(ticks);
        for _ in 0..8 {
            f.advance().unwrap();
            f.notes();
        }
        // It had been told so long when the new one came, and here is one tick more.
        let points = TICK as f64 / 300.0;
        let round = 1000.0 - 7.0 * points % 1000.0;
        let Playing::Pcm { left, .. } = f.hands[0].playing else { panic!() };
        assert!((left - (round - points)).abs() < 1.0, "{left} is not {}", round - points);
    }
}
