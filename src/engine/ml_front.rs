//! MusicLine for the engines.
//!
//! The Amiga shapes each waveform anew every tick, in 8 bits on as few as 16 points. The
//! replayer tells how it did so, and here the same is done to the curve behind the points:
//! on `FINE` points, without rounding, and with in-between positions for every sweep.
//!
//! On so few points as the Amiga had, the same step may do something else, and a filter set high does. So the overtones that
//! the points can hold are made on just as many points, though without rounding.
use super::curve;
use super::cycle::{self, Cycles, Table, through};
use super::dsp::{fft, from_spectrum, spectrum};
use super::front::{Action, Front, Note, Place, Played, Regs, Sound, Stretch};
use super::mixers::MlMixer;
use super::restore::{self, Heard, Sample, Top, UP};
use super::{Grade, Mode, PAULA_HZ};
use crate::formats::ml::{Filter, Loop, Mix, OCTAVES, Replayer, Segment, Shape, Song, Trigger, Voice, Warp, Wave, With, places};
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
    /// The same on as few points as the Amiga had.
    held_mixed: Vec<f64>,
    resonance_last: f64,
    filter_last: f64,
    /// The same two on as few points as the Amiga had.
    held_last: [f64; 2],
    /// And what came of it.
    held: Vec<f64>,
    /// Whether `Loop::Shaped` was playing already.
    shaped: usize,
    /// For the list of its samples.
    played: Option<Played>,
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

/// The curve behind the points of `s`. What lies above the overtones that they can hold is taken from the longer `from`.
fn redrawn(samples: &[Arc<[f32]>], s: Segment, from: Segment) -> Vec<f64> {
    let points = |s: Segment| &samples[s.sample][s.start..s.start + s.len];
    let c = curve::redraw(points(from));
    if from == s { c } else { as_played(&c, &points(s).iter().map(|&v| f64::from(v)).collect::<Vec<_>>()) }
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
    let a = if wraps[here] == b { a } else { let b = y - 2.0 * f64::from(b); if b.abs() < a.abs() { b } else { a } };
    if a.abs() < 1.2 { a } else { a - 2.0 * (a / 2.0).round() }
}

/// The same on the Amiga's own points: as often round as its bytes went, unless this one is far from doing so. An edge
/// between two points swings a little over the top, and that is no reason to go round.
fn round(sum: f64, wraps: i8) -> f64 {
    let y = sum - 2.0 * f64::from(wraps);
    if y.abs() < 1.05 && sum.abs() > 0.95 { y } else if sum.abs() < 1.2 { sum } else { sum - 2.0 * (sum / 2.0).round() }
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

/// The overtones of `x` that `points` can hold, as they have them.
fn as_played(x: &[f64], points: &[f64]) -> Vec<f64> {
    let (n, fine) = (points.len(), x.len());
    if n < 4 {
        return x.to_vec();
    }
    let held = spectrum(&(0..fine).map(|i| points[i * n / fine]).collect::<Vec<_>>());
    let mut all = spectrum(x);
    all[1..n / 2].copy_from_slice(&held[1..n / 2]);
    from_spectrum(&all).into_iter().map(|v| v / fine as f64).collect()
}

/// What a step of the Amiga's gives between two places in whole points: each overtone as strong as it is on the way from one
/// to the other. Simply adding them would lose the highest ones, which have half a turn between them.
fn between(place: f64, exact: usize, step: impl Fn(usize) -> Vec<f64>) -> Vec<f64> {
    let (low, part) = (place.floor(), place.fract());
    if (place - exact as f64).abs() < 1e-4 {
        return step(exact);
    }
    // A damaged song may have cut a waveform anywhere.
    if !step(exact).len().is_power_of_two() {
        return step(place.round() as usize);
    }
    let [low, high] = [low as usize, low as usize + 1].map(|p| {
        let mut a: Vec<(f64, f64)> = step(p).into_iter().map(|v| (v, 0.0)).collect();
        fft(&mut a, false);
        a
    });
    let n = low.len() as f64;
    let mut both: Vec<(f64, f64)> = low.iter().zip(&high).map(|(a, b)| {
        let v = (a.0 + (b.0 - a.0) * part, a.1 + (b.1 - a.1) * part);
        let strong = a.0.hypot(a.1) * (1.0 - part) + b.0.hypot(b.1) * part;
        let gain = strong / (v.0.hypot(v.1) + 1e-9) / n;
        (v.0 * gain, v.1 * gain)
    }).collect();
    fft(&mut both, true);
    both.into_iter().map(|v| v.0).collect()
}

/// The Amiga's own steps on as many points as it had, without rounding. `mixed` is what its mixer put out last.
fn warp_points(x: &[f64], w: &Warp) -> Vec<f64> {
    let (n, plain) = (x.len(), f64::from(w.plain));
    between(f64::from(w.part) * n as f64, usize::from(w.bytes), |part| {
        if part == 0 || part >= n {
            return x.to_vec();
        }
        places(part, n, w.drift > 0.0, w.fill).iter().zip(x).map(|(&from, x_i)| x[usize::from(from)] * (1.0 - plain) + x_i * plain).collect()
    })
}

/// `x` from a place `by` points ahead, which may lie between two of them.
fn ahead(x: &[f64], by: f64) -> Vec<f64> {
    let n = x.len();
    if by.fract() == 0.0 || !n.is_power_of_two() {
        return (0..n).map(|i| x[(i + by.round() as usize) % n]).collect();
    }
    let mut a: Vec<(f64, f64)> = x.iter().map(|&v| (v, 0.0)).collect();
    fft(&mut a, false);
    for (k, v) in a.iter_mut().enumerate() {
        let turns = if k > n / 2 { k as f64 - n as f64 } else { k as f64 } * by / n as f64;
        let (sin, cos) = (std::f64::consts::TAU * turns).sin_cos();
        *v = if k == n / 2 { (v.0 * cos, 0.0) } else { (v.0 * cos - v.1 * sin, v.0 * sin + v.1 * cos) };
    }
    fft(&mut a, true);
    a.into_iter().map(|v| v.0 / n as f64).collect()
}

fn mix_points(x: &[f64], other: Option<&[f64]>, mixed: &[f64], m: &Mix) -> Vec<f64> {
    let n = x.len();
    let shift = f64::from(m.shift) * n as f64;
    let shift = if (shift - f64::from(m.bytes)).abs() < 1e-3 { f64::from(m.bytes) } else { shift };
    let sum = |i: usize, other: f64| round((x[i] + other) * f64::from(m.gain), m.wraps[i]);
    let from = ahead(other.unwrap_or(&mixed[..n]), shift);
    let mut out: Vec<f64> = from.iter().enumerate().map(|(i, &v)| sum(i, v)).collect();
    if other.is_none() {
        // It mixes in place, and the last ones meet the first, which are new already. Those may be made of new ones too.
        for _ in 0..(n as f64 / (n as f64 - shift).max(n as f64 / 8.0)).ceil() as usize {
            let new = ahead(&out, shift);
            for i in 0..n {
                let part = (i as f64 + shift - (n - 1) as f64).clamp(0.0, 1.0);
                if part > 0.0 {
                    out[i] = sum(i, from[i]) * (1.0 - part) + sum(i, new[i]) * part;
                }
            }
        }
    }
    out
}

/// The Amiga's own filter, without rounding.
fn spring(x: &mut [f64], f: &Filter, last: &mut f64) {
    if let Some(bytes) = &f.broken {
        x.iter_mut().zip(bytes).for_each(|(x, &b)| *x = f64::from(b) / 128.0);
    } else {
        let (mut state, mut speed) = (*last, 0.0);
        for (x, &wraps) in x.iter_mut().zip(&f.wraps) {
            speed += f64::from(f.pull) * (*x * f64::from(f.before) - state);
            state += speed;
            *x = round(state * f64::from(f.after), wraps);
            speed *= f64::from(f.keep);
        }
    }
    *last = x[x.len() - 1];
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
            held_mixed: vec![0.0; CYCLE],
            resonance_last: 0.0,
            filter_last: 0.0,
            held_last: [0.0; 2],
            held: Vec::new(),
            shaped: 0,
            played: None,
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
            top: grade.top(mode).unwrap_or(grade.plain()),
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
    /// shape of the whole, the whole tells better what lies above the overtones that it can hold.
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
        let from = self.source(s);
        if self.curves.len() > MOST_CURVES {
            self.curves.clear();
        }
        if let Some(c) = self.curves.get(&s) {
            return c.clone();
        }
        let fine = redrawn(&self.samples, s, from);
        let each = fine.len() / FINE;
        let c = Arc::new(fine.chunks_exact(each).map(|c| c.iter().sum::<f64>() / each as f64).collect::<Vec<_>>());
        self.curves.insert(s, c.clone());
        c
    }

    fn table(&mut self, s: Segment, hz: f64, moving: bool) -> Table {
        let held = s.len;
        if moving {
            let c = self.curve(s);
            return self.cycles.once(&c, hz, held);
        }
        let from = self.source(s);
        let samples = &self.samples;
        self.cycles.table(&s, hz, held, || redrawn(samples, s, from))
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

    /// The waveform on the Amiga's own points, but without rounding.
    fn on_points(&mut self, voice: usize, s: &Shape, n: usize) -> Vec<f64> {
        let few = |s: Segment| self.points(s).iter().map(|&v| f64::from(v)).collect::<Vec<f64>>();
        let mut points = few(s.base);
        if let Some(b) = s.blend.filter(|b| b.to.len == n && b.from.is_none_or(|s| s.len == n)) {
            let (from, amount) = (b.from.map_or(points, few), f64::from(b.amount));
            points = from.iter().zip(few(b.to)).map(|(a, b)| a + (b - a) * amount).collect();
        }
        if let Some(w) = &s.warp {
            points = warp_points(&points, w);
        }
        if let Some(m) = &s.mix {
            let other = match m.with {
                With::Before => None,
                With::Itself => Some(points.clone()),
                With::Other(s) => Some(few(s)).filter(|o| o.len() == n),
            };
            points = mix_points(&points, other.as_deref(), &self.hands[voice].held_mixed, m);
            self.hands[voice].held_mixed[..n].copy_from_slice(&points);
        }
        let h = &mut self.hands[voice];
        for (f, last) in [&s.resonance, &s.filter].into_iter().zip(&mut h.held_last) {
            let Some(f) = f else { continue };
            if f.fresh {
                *last = points[n - 1] * f64::from(f.before);
            }
            spring(&mut points, f, last);
        }
        h.held = points.clone();
        points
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
        let points = self.on_points(voice, s, n);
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
        (h.made, h.shape) = (Arc::new(as_played(&x, &points)), Some((*s, before)));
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
        let sample = match (self.hands[i].playing, looped) {
            (Playing::Nothing, _) => None,
            (Playing::Cycle, Loop::To(r)) => Some(r.sample),
            // A waveform that is made over and over begins as one of the song's.
            (Playing::Cycle, _) => v.shape.as_ref().map(|s| s.base.sample),
            (Playing::Pcm, _) => Some(self.hands[i].sample),
        };
        self.hands[i].played = sample.map(|n| Played { id: n as u32, rate: speed, lies: None });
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
                    Loop::Shaped { .. } if self.pitch_changed(i, speed, length) || fresh || start || self.settle => self.cycles.once(&self.hands[i].made, hz, length),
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
                let all = now.is_some_and(|s| s.start == 0 && s.len == whole);
                let (now, then, own) = match looped {
                    Loop::Shaped { len } => {
                        let data = self.restored(sample, whole, None).data.clone();
                        (now.map(|s| part(&data, s)), Some(self.as_loop(i, len, UP)), None)
                    }
                    Loop::To(r) if !v.moving => {
                        let restored = self.restored(sample, whole, Some(r));
                        (now.map(|s| part(&restored.data, s)), restored.looped.clone(), restored.synth.clone().filter(|_| all))
                    }
                    _ => {
                        let r = if let Loop::To(r) = looped { Some(r) } else { None };
                        let mut data = |sample: usize, end: usize| self.restored(sample, end, None).data.clone();
                        // A new instrument without a note gives the old note a loop from another sample.
                        let then = r.map(|r| part(&if r.sample == sample { data(sample, whole.max(r.start + r.len)) } else { data(r.sample, r.start + r.len) }, r));
                        let restored = self.restored(sample, whole, None);
                        let own = restored.synth.clone().filter(|_| all && then.is_none());
                        (now.map(|s| part(&restored.data, s)), then, own)
                    }
                };
                (Sound::Pcm { speed: speed * UP as f64, now, then, part: 0.0, own, side: None }, (self.ear[sample].bright * speed) as f32, (self.ear[sample].tone * speed) as f32)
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

    fn played(&self, voice: usize) -> Option<Played> {
        self.hands.get(voice)?.played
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
                h.held_mixed = floats(mixed);
                let last = [resonance, filter].map(|v| f64::from(v) / 128.0);
                (h.resonance_last, h.filter_last, h.held_last, h.shape) = (last[0], last[1], last, None);
            }
            self.settle = true;
        }
        self.hurry = on;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Quality;

    /// How strong the lowest quarter of the overtones is, the next quarter and the upper half, in steps of a byte.
    fn bands(x: &[f64]) -> [f64; 3] {
        let (s, n) = (spectrum(x), x.len());
        [(1, n / 8), (n / 8, n / 4), (n / 4, n / 2)].map(|(a, b)| s[a..b].iter().map(|v| v.0 * v.0 + v.1 * v.1).sum::<f64>() * 128.0 * 128.0 / (n * n) as f64)
    }

    /// Voice, length, what is done to it, and whether it is made louder and may go round on the way: by a filter, and
    /// by being mixed with what it was itself.
    type Kind = (usize, usize, [bool; 5], [bool; 2]);

    /// What voices, lengths and ways of shaping a song has, in how many ticks, and `bands` of ours and of the Amiga's.
    fn shaped(song: &Song, tune: usize, ticks: usize) -> HashMap<Kind, (usize, [f64; 3], [f64; 3])> {
        let mut f = MlFront::new(song, tune, Mode::Clean, &Quality::Live.grade(48_000));
        let mut heard: HashMap<Kind, (usize, [f64; 3], [f64; 3])> = HashMap::new();
        for _ in 0..ticks {
            if f.advance().is_none() {
                break;
            }
            let tick = f.tick.clone();
            f.notes();
            for (i, (v, h)) in tick.iter().zip(&f.hands).enumerate() {
                let Some(s) = &v.shape else { continue };
                let kind = [s.blend.is_some(), s.warp.is_some(), s.mix.is_some(), s.resonance.is_some(), s.filter.is_some()];
                let loud = [&s.resonance, &s.filter].iter().any(|f| f.as_ref().is_some_and(|f| f.after > 1.0));
                let noise = s.mix.as_ref().is_some_and(|m| matches!(m.with, With::Before) && m.gain == 1.0);
                let e = heard.entry((i, h.held.len(), kind, [loud, noise])).or_default();
                let (is, was) = (bands(&h.held), bands(&floats(&v.wave[..h.held.len()])));
                e.0 += 1;
                (0..3).for_each(|k| (e.1[k], e.2[k]) = (e.1[k] + is[k], e.2[k] + was[k]));
            }
        }
        heard.values_mut().for_each(|(n, a, b)| a.iter_mut().chain(b).for_each(|v| *v /= *n as f64));
        heard
    }

    /// Every waveform that is made while the song plays has the overtones that the Amiga's bytes had, but for what rounding
    /// adds to them. With the curve alone, filters set high were up to 9 dB off, and waves that went round 12 dB too strong.
    #[test]
    fn shaped_waves_have_the_overtones_of_the_bytes() {
        for name in ["demo4.ml", "demo8.ml", "mixed.ml", "torture1.ml", "torture2.ml", "torture3.ml", "torture8.ml"] {
            let song = Song::load(&std::fs::read(format!("{}/testdata/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap();
            let heard = shaped(&song, 0, 1000);
            assert!(!heard.is_empty());
            for (what, (_, is, was)) in heard.iter().filter(|(_, h)| h.0 > 40) {
                for (k, share) in [0.125, 0.125, 0.25].into_iter().enumerate() {
                    // Rounding once adds a twelfth, and it is done in up to five steps. A loud filter doubles it.
                    let rounding = 5.0 * share / 12.0 * if what.3[0] { 4.0 } else { 1.0 };
                    // A wave that grows on itself and goes round is as good as noise, and not the same twice.
                    let near = if what.3[1] { 4.0 } else { 1.5 };
                    let off = 10.0 * ((is[k] + 1e-9) / (was[k] + 1e-9)).log10();
                    assert!(off.abs() < near || (was[k] - is[k]).abs() < rounding, "{name} {what:?} {k}: {off:+.1} dB, {:.2} for {:.2}", is[k], was[k]);
                }
            }
        }
    }
}
