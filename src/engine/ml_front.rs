//! MusicLine for the engines.
//!
//! The Amiga shapes each waveform anew every tick, in 8 bits on as few as 16 points. The
//! replayer tells how it did so, and here the same is done to the curve behind the points:
//! on `FINE` points, without rounding, and with in-between positions for every sweep.
use super::curve;
use super::cycle::{self, Cycles, Table, through};
use super::front::{Action, Front, Note, Place, Regs, Sound, Stretch};
use super::mixers::MlMixer;
use super::restore::{self, Heard, Sample, Top, UP};
use super::{Grade, Mode, PAULA_HZ};
use crate::formats::ml::{Filter, Loop, Mix, OCTAVES, Replayer, Segment, Shape, Song, Trigger, Voice, Warp, Wave, With};
use std::collections::HashMap;
use std::sync::Arc;

/// Loops up to this long are waveforms rather than recordings.
const CYCLE: usize = 256;
/// Points that a waveform is shaped on.
const FINE: usize = 2048;
/// A moving window meets new waveforms all the time; at some point the old ones have to go.
const MOST_CURVES: usize = 1500;

type Curve = Arc<Vec<f64>>;

#[derive(Clone, Copy, Default, PartialEq)]
enum Playing {
    #[default]
    Nothing,
    Cycle,
    Pcm,
}

/// A voice between ticks.
struct Hand {
    playing: Playing,
    looped: Loop,
    /// Sample and where its first part ends.
    sample: usize,
    end: usize,
    table: Table,
    /// Harmonics in it.
    limit: usize,
    /// How the last waveform was made, and from what the filters started.
    shape: Option<(Shape, [f64; 2])>,
    made: Curve,
    mixed: Vec<f64>,
    resonance_last: f64,
    filter_last: f64,
    /// Whether `Loop::Shaped` was playing already.
    shaped: usize,
    /// Notes that a synthesizer has played.
    struck: u32,
}

pub struct MlFront<'a> {
    replayer: Replayer<'a>,
    song: &'a Song,
    tick: Vec<Voice>,
    samples: Vec<Arc<[f32]>>,
    ear: Vec<Heard>,
    cycles: Cycles<Segment>,
    curves: HashMap<Segment, Curve>,
    /// Which stretch to draw a waveform from.
    sources: HashMap<Segment, Segment>,
    restored: HashMap<(usize, usize, Option<Segment>), Arc<Sample>>,
    clean: bool,
    hands: Vec<Hand>,
    enhanced: bool,
    /// What samples get above their own top, if they are restored.
    top: Top,
    /// How the Amiga plays eight voices.
    mixer: Option<MlMixer>,
    hurry: bool,
    settle: bool,
}

/// The bytes the Amiga plays, as samples.
fn floats(x: &[i8]) -> Vec<f64> {
    x.iter().map(|&b| f64::from(b) / 128.0).collect()
}

/// The mean of `x`, a cycle of `sum`s, between two places in points.
fn mean(x: &[f64], sum: &[f64], from: f64, to: f64) -> f64 {
    let at = |p: f64| {
        let i = (p.max(0.0) as usize).min(x.len() - 1);
        sum[i] + x[i] * (p - i as f64)
    };
    (at(to) - at(from)) / (to - from)
}

fn warp(x: &[f64], w: &Warp, slot: f64) -> Vec<f64> {
    let m = x.len() as f64;
    let mut sum = vec![0.0; x.len() + 1];
    for i in 0..x.len() {
        sum[i + 1] = sum[i] + x[i];
    }
    let hold = mean(x, &sum, m - slot, m);
    let (mut out, plain) = (Vec::with_capacity(x.len()), f64::from(w.plain));
    let (mut start, mut round) = (0.0, 0);
    let mut len = f64::from(w.part) * m;
    for (i, &x_i) in x.iter().enumerate() {
        let mut at = i as f64 + 0.5 - start;
        while at >= len {
            (start, at, round) = (start + len, at - len, round + 1);
            if round > 1 {
                len += f64::from(w.drift) * m;
            }
        }
        let v = if round == 0 || w.fill {
            // Many points become one, so take them all.
            let width = (m / len - 1.0).max(0.5) / 2.0;
            // The Amiga takes the last of them.
            let ahead = (m / len - 1.0).max(0.0) / 2.0 * slot;
            let p = at * m / len + ahead;
            // One squeezed wave runs on into the next, if there is one.
            let p = if w.fill && p > m { p - m } else { p }.clamp(width, m - width);
            mean(x, &sum, p - width, p + width)
        } else {
            hold
        };
        out.push(v * (1.0 - plain) + x_i * plain);
    }
    out
}

/// Brings `y` back into range where the Amiga's bytes went round. The place is where the curve
/// itself crosses the edge, which lies between two of the Amiga's points.
fn fold(y: f64, i: usize, points: usize, wraps: &Wave, n: usize) -> f64 {
    let x = (i as f64 + 0.5) * n as f64 / points as f64;
    let here = (x as usize).min(n - 1);
    let beside = if x.fract() < 0.5 { (here + n - 1) % n } else { (here + 1) % n };
    let (a, b) = (wraps[here], wraps[beside]);
    let a = y - 2.0 * f64::from(a);
    if wraps[here] == b { a } else { let b = y - 2.0 * f64::from(b); if b.abs() < a.abs() { b } else { a } }
}

fn mix(x: &[f64], other: Option<&[f64]>, out: &mut [f64], m: &Mix, n: usize) {
    let points = x.len();
    let (shift, gain) = ((f64::from(m.shift) * points as f64).round() as usize, f64::from(m.gain));
    for i in 0..points {
        let at = (i + shift) % points;
        let y = (x[i] + other.map_or(out[at], |o| o[at])) * gain;
        out[i] = fold(y, i, points, &m.wraps, n);
    }
}

/// The same filter as on `n` points, moved to `x.len()`: poles keep their pitch and how long they ring.
fn filter(x: &mut [f64], f: &Filter, n: usize, last: &mut f64) {
    let k = x.len() as f64 / n as f64;
    if let Some(bytes) = &f.broken {
        x.copy_from_slice(&through(&floats(&bytes[..n]), x.len()));
        *last = f64::from(bytes[n - 1]) / 128.0;
        return;
    }
    let (pull, keep) = (f64::from(f.pull), f64::from(f.keep));
    let (pull, keep) = if keep > 0.0 {
        let root = keep.sqrt();
        let turn = ((1.0 - pull + keep) / (2.0 * root)).max(-1.0);
        let finer = keep.powf(1.0 / k);
        let cos = if turn > 1.0 { (turn.acosh() / k).cosh() } else { (turn.acos() / k).cos() };
        (1.0 + finer - 2.0 * finer.sqrt() * cos, finer)
    } else {
        // One pole that matters, and a tiny one.
        let sum = 1.0 - pull + keep;
        let pole = (sum + (sum * sum - 4.0 * keep).max(0.0).sqrt()) / 2.0;
        (1.0 - pole.clamp(0.0, 1.0).powf(1.0 / k), 0.0)
    };
    let (before, after) = (f64::from(f.before), f64::from(f.after));
    let (mut state, mut speed) = (*last, 0.0);
    let points = x.len();
    for (i, x) in x.iter_mut().enumerate() {
        speed += pull * (*x * before - state);
        state += speed;
        *x = fold(state * after, i, points, &f.wraps, n);
        speed *= keep;
    }
    *last = x[points - 1];
}

impl<'a> MlFront<'a> {
    pub fn new(song: &'a Song, tune: usize, mode: Mode, grade: &Grade) -> Self {
        let samples: Vec<Arc<[f32]>> = song.samples.iter().map(|s| s.data.iter().map(|&b| f32::from(b) / 128.0).collect()).collect();
        let replayer = Replayer::new(song, tune);
        let hand = |_| Hand {
            playing: Playing::Nothing,
            looped: Loop::Silence,
            sample: 0,
            end: 0,
            table: cycle::silence(),
            limit: 0,
            shape: None,
            made: Arc::new(vec![0.0; FINE]),
            mixed: vec![0.0; FINE],
            resonance_last: 0.0,
            filter_last: 0.0,
            shaped: 0,
            struck: 0,
        };
        Self {
            hands: (0..replayer.voices()).map(hand).collect(),
            replayer,
            song,
            tick: Vec::new(),
            ear: samples.iter().map(|w| restore::listen(w)).collect(),
            samples,
            cycles: Cycles::new(grade.top_hz, grade.tables_per_octave),
            curves: HashMap::new(),
            sources: HashMap::new(),
            restored: HashMap::new(),
            clean: false,
            enhanced: mode == Mode::Enhanced,
            top: grade.top(mode).unwrap_or(Top::Steps),
            mixer: (mode == Mode::Original && song.eight(tune)).then(|| MlMixer::new(8)),
            hurry: false,
            settle: false,
        }
    }

    fn stretch(&self, s: Segment) -> Stretch {
        Stretch { data: self.samples[s.sample].clone(), start: s.start, len: s.len }
    }

    fn points(&self, s: Segment) -> &[f32] {
        &self.samples[s.sample][s.start..s.start + s.len]
    }

    /// The short versions of a waveform are made by leaving points out. If one still has the
    /// shape of the whole, the whole tells better how it was meant.
    fn source(&mut self, s: Segment) -> Segment {
        if let Some(&known) = self.sources.get(&s) {
            return known;
        }
        let whole = Segment { start: 0, len: CYCLE, ..s };
        let octave = s.start == 2 * (CYCLE - s.len) && matches!(s.len, 16 | 32 | 64 | 128);
        let mut from = s;
        if octave && self.song.samples[s.sample].data.len() == OCTAVES {
            let long: Vec<f64> = self.points(whole).iter().map(|&v| f64::from(v)).collect();
            let step = CYCLE / s.len;
            // Compare with what is left when the treble that the short one cannot hold is taken away properly.
            let smooth: Vec<f64> = (0..s.len).map(|i| (0..step).map(|j| long[i * step + j]).sum::<f64>() / step as f64).collect();
            let short: Vec<f64> = self.points(s).iter().map(|&v| f64::from(v)).collect();
            let power = |x: &[f64]| x.iter().map(|v| v * v).sum::<f64>();
            let apart: Vec<f64> = smooth.iter().zip(&short).map(|(a, b)| a - b).collect();
            if power(&apart) < 0.15 * power(&short) {
                from = whole;
            }
        }
        self.sources.insert(s, from);
        from
    }

    /// The curve behind a stretch of one cycle.
    fn curve(&mut self, s: Segment) -> Curve {
        let s = self.source(s);
        if self.curves.len() > MOST_CURVES {
            self.curves.clear();
        }
        if let Some(c) = self.curves.get(&s) {
            return c.clone();
        }
        let fine = curve::redraw(self.points(s));
        let each = fine.len() / FINE;
        let c = Arc::new(fine.chunks_exact(each).map(|c| c.iter().sum::<f64>() / each as f64).collect::<Vec<_>>());
        self.curves.insert(s, c.clone());
        c
    }

    fn table(&mut self, s: Segment, hz: f64, moving: bool) -> Table {
        if moving {
            let c = self.curve(s);
            return self.cycles.once(&c, hz);
        }
        let s = self.source(s);
        let points = &self.samples[s.sample][s.start..s.start + s.len];
        self.cycles.table(&s, hz, || curve::redraw(points))
    }

    fn restored(&mut self, sample: usize, end: usize, looped: Option<Segment>) -> Arc<Sample> {
        let samples = &self.samples;
        let top = self.top;
        let make = || {
            let l = looped.map(|l| &samples[l.sample][l.start..l.start + l.len]);
            Arc::new(restore::restore(&samples[sample][..end], l, top))
        };
        self.restored.entry((sample, end, looped)).or_insert_with(make).choose(self.clean)
    }

    /// Does to the curve what the Amiga did to its points. Tells whether anything came out differently.
    fn make(&mut self, voice: usize, s: &Shape, n: usize) -> bool {
        let h = &self.hands[voice];
        let before = [h.resonance_last, h.filter_last];
        let feedback = matches!(s.mix, Some(Mix { with: With::Before, .. }));
        if !feedback && h.shape.as_ref().is_some_and(|(old, from)| old == s && *from == before) {
            return false;
        }
        let base = self.curve(s.base);
        let mut x = base.to_vec();
        if let Some(b) = s.blend {
            let from = b.from.map_or(base, |s| self.curve(s));
            let (to, amount) = (self.curve(b.to), f64::from(b.amount));
            x = from.iter().zip(to.iter()).map(|(a, b)| a + (b - a) * amount).collect();
        }
        if let Some(w) = &s.warp {
            x = warp(&x, w, (FINE / n) as f64);
        }
        if let Some(m) = &s.mix {
            let other = match m.with {
                With::Before => None,
                With::Itself => Some(Arc::new(x.clone())),
                With::Other(s) => Some(self.curve(s)),
            };
            let mixed = &mut self.hands[voice].mixed;
            mix(&x, other.as_ref().map(|o| &o[..]), mixed, m, n);
            x.copy_from_slice(mixed);
        }
        let h = &mut self.hands[voice];
        if let Some(f) = &s.resonance {
            if f.fresh {
                h.resonance_last = x[FINE - FINE / n / 2] * 0.25;
            }
            filter(&mut x, f, n, &mut h.resonance_last);
        }
        if let Some(f) = &s.filter {
            if f.fresh {
                h.filter_last = x[FINE - FINE / n / 2] * f64::from(f.before);
            }
            filter(&mut x, f, n, &mut h.filter_last);
        }
        (h.made, h.shape) = (Arc::new(x), Some((*s, before)));
        true
    }

    /// The shaped waveform as a loop for a recording, with so many points for each of the Amiga's.
    fn as_loop(&self, voice: usize, n: usize, finer: usize) -> Stretch {
        let len = n * finer;
        let data = self.hands[voice].made.chunks_exact(FINE / len).map(|c| (c.iter().sum::<f64>() / c.len() as f64) as f32).collect();
        Stretch { data, start: 0, len }
    }

    /// One voice's note from what the replayer says.
    fn note(&mut self, i: usize, v: &Voice) -> Note {
        let speed = PAULA_HZ / f64::from(v.period);
        if v.repeat != Loop::Keep {
            self.hands[i].looped = v.repeat;
        }
        let looped = self.hands[i].looped;
        let length = match looped {
            Loop::To(r) => r.len,
            Loop::Shaped { len } => len,
            _ => 0,
        };
        let short = (1..=CYCLE).contains(&length);
        let start = v.trigger.is_some();
        let mut now = None;
        match v.trigger {
            // One cycle alone is no more than a click.
            Some(Trigger::Shaped { .. }) => self.hands[i].playing = if looped == Loop::Silence { Playing::Nothing } else { Playing::Cycle },
            Some(Trigger::Sample(t)) => {
                let same = match looped {
                    Loop::To(r) => t == r || t.sample == r.sample && t.len == r.len,
                    _ => t.len == length,
                };
                let h = &mut self.hands[i];
                h.playing = if short && same { Playing::Cycle } else { Playing::Pcm };
                (h.sample, h.end, now) = (t.sample, t.start + t.len, Some(t));
            }
            None => {
                let h = &mut self.hands[i];
                match (h.playing, looped) {
                    (Playing::Cycle, Loop::To(r)) if !short => (h.playing, h.sample, h.end, now) = (Playing::Pcm, r.sample, r.start + r.len, Some(r)),
                    (Playing::Cycle, Loop::Silence) => h.playing = Playing::Nothing,
                    _ => {}
                }
            }
        }
        // The recipe is followed every tick, since the next one may build on it.
        let mut fresh = false;
        if let Some(s) = v.shape.as_ref().filter(|_| !self.hurry) {
            fresh = self.make(i, s, s.base.len);
        }
        let gain = if self.enhanced { v.fine_volume } else { f32::from(v.volume) / 64.0 };
        let (sound, heard, tone) = match self.hands[i].playing {
            Playing::Nothing => (Sound::Silence, 440.0, 0.0),
            Playing::Cycle => {
                let hz = speed / length.max(1) as f64;
                let from = self.hands[i].table.clone();
                let to = match looped {
                    _ if self.hurry => from.clone(),
                    Loop::To(s) => self.table(s, hz, v.moving),
                    Loop::Shaped { .. } if self.pitch_changed(i, speed, length) || fresh || start || self.settle => self.cycles.once(&self.hands[i].made, hz),
                    _ => from.clone(),
                };
                let h = &mut self.hands[i];
                h.table = to.clone();
                // Sweeps glide through their steps instead of jumping.
                let glide = self.enhanced && !start && !self.settle && !Arc::ptr_eq(&from, &to);
                let (from, span) = if glide { (from, [0.0, 1.0]) } else { (to.clone(), [1.0; 2]) };
                (Sound::Cycle { hz, from, to, span }, hz as f32, hz as f32)
            }
            Playing::Pcm => {
                let (sample, end) = (self.hands[i].sample, self.hands[i].end);
                let whole = if v.moving { self.samples[sample].len() } else { end };
                let part = |data: &Arc<[f32]>, s: Segment| Stretch { data: data.clone(), start: s.start * UP, len: s.len * UP };
                let (now, then) = match looped {
                    Loop::Shaped { len } => {
                        let data = self.restored(sample, whole, None).data.clone();
                        (now.map(|s| part(&data, s)), Some(self.as_loop(i, len, UP)))
                    }
                    Loop::To(r) if !v.moving => {
                        let restored = self.restored(sample, whole, Some(r));
                        (now.map(|s| part(&restored.data, s)), restored.looped.clone())
                    }
                    _ => {
                        let r = if let Loop::To(r) = looped { Some(r) } else { None };
                        let mut data = |sample: usize, end: usize| self.restored(sample, end, None).data.clone();
                        // A new instrument without a note gives the old note a loop from another sample.
                        let then = r.map(|r| part(&if r.sample == sample { data(sample, whole.max(r.start + r.len)) } else { data(r.sample, r.start + r.len) }, r));
                        let all = now.is_some_and(|s| s.start == 0 && s.len == whole) && then.is_none();
                        let own = if all { self.restored(sample, whole, None).strike(speed, 1.0, &mut self.hands[i].struck) } else { None };
                        (own.or_else(|| now.map(|s| part(&self.restored(sample, whole, None).data, s))), then)
                    }
                };
                (Sound::Pcm { speed: speed * UP as f64, now, then, part: 0.0 }, (self.ear[sample].bright * speed) as f32, (self.ear[sample].tone * speed) as f32)
            }
        };
        Note { heard, tone, gain, start, sound, seat: None, who: v.instrument, struck: false }
    }

    /// Whether the table of a shaped waveform holds too few or too many harmonics by now.
    fn pitch_changed(&mut self, i: usize, speed: f64, length: usize) -> bool {
        let h = &mut self.hands[i];
        let limit = self.cycles.limit(speed / length.max(1) as f64);
        std::mem::replace(&mut h.limit, limit) != limit
    }
}

impl Front for MlFront<'_> {
    fn advance(&mut self) -> Option<u64> {
        if self.replayer.stopped {
            return None;
        }
        self.tick = self.replayer.tick();
        Some(self.replayer.tick_clocks())
    }

    fn loops(&self) -> u32 {
        self.replayer.loops
    }

    fn place(&self) -> Place {
        let (position, row) = self.replayer.place();
        Place { position, row }
    }

    fn filter(&self) -> Option<bool> {
        self.replayer.filter
    }

    fn mixer(&self) -> Option<u32> {
        self.mixer.as_ref().map(|_| MlMixer::PERIOD)
    }

    fn mixed(&mut self) -> Vec<Vec<f32>> {
        let clocks = self.replayer.tick_clocks();
        self.mixer.as_mut().map_or_else(Vec::new, |m| m.tick(self.song, &self.tick, clocks))
    }

    fn regs(&mut self) -> Vec<Regs> {
        let mut out = Vec::with_capacity(self.tick.len());
        let wait = (self.replayer.wait as f64 / self.replayer.tick_clocks() as f64).min(1.0);
        let late = [wait, wait, 0.0];
        for (i, v) in self.tick.iter().enumerate() {
            let shaped = |len: usize| Stretch { data: v.wave[..len].iter().map(|&b| f32::from(b) / 128.0).collect(), start: 0, len };
            let was = self.hands[i].shaped;
            if v.repeat != Loop::Keep {
                self.hands[i].shaped = 0;
            }
            let then = match v.repeat {
                Loop::To(r) => Some(self.stretch(r)),
                Loop::Shaped { len } => {
                    self.hands[i].shaped = len;
                    Some(shaped(len))
                }
                _ => None,
            };
            let now = match v.trigger {
                Some(Trigger::Sample(s)) => Some(self.stretch(s)),
                Some(Trigger::Shaped { len }) => then.clone().or_else(|| Some(shaped(len))),
                None => None,
            };
            let action = match (now, then) {
                (None, None) if v.repeat == Loop::Keep => Action::Keep,
                // The waveform is written over the one that is playing.
                (None, Some(s)) if was == s.len => Action::Swap(s),
                (now, then) => Action::Play { now, queued: None, then },
            };
            out.push(Regs { period: v.period, volume: f32::from(v.volume) / 64.0, action, late });
        }
        out
    }

    fn finer(&self) -> f64 {
        UP as f64
    }

    fn clean_loops(&mut self, on: bool) {
        self.clean = on;
    }

    fn notes(&mut self) -> Vec<Option<Note>> {
        let tick = std::mem::take(&mut self.tick);
        let out = tick.iter().enumerate().map(|(i, v)| Some(self.note(i, v))).collect();
        self.settle = false;
        out
    }

    fn hurry(&mut self, on: bool) {
        if self.hurry && !on {
            // Pick up where the Amiga is by now.
            for (i, h) in self.hands.iter_mut().enumerate() {
                let (mixed, resonance, filter) = self.replayer.memory(i);
                h.mixed = through(&floats(mixed), FINE);
                (h.resonance_last, h.filter_last, h.shape) = (f64::from(resonance) / 128.0, f64::from(filter) / 128.0, None);
            }
            self.settle = true;
        }
        self.hurry = on;
    }
}
