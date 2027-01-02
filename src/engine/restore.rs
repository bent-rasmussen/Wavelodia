//! Better sound out of 8-bit data.
//!
//! * `redraw` draws a plain curve through a short looped waveform. `curve::redraw` does
//!   it better; this one remains to compare with.
//! * `Sample` cleans a recorded sample and gives it back a treble. Rounding to
//!   8 bits adds noise of known strength, which a Wiener filter can remove; the
//!   missing top is grown from the octave below it. Its tones and its hiss fall
//!   off as steeply as each of them does in the sample itself, so that breath and
//!   bows stay breath and bows. Everything the sample held is kept as it was.
//!   The top is as strong as the one the old players gave it by accident; see `Top`.
//!   For `Clean` the sample keeps its hiss as well.
use super::cycle::FINE;
use super::dsp::{fft, from_spectrum, windowed_sinc};
use super::flow;
use super::front::Stretch;
use super::hiss::{self, Hiss};
use super::instead::Synth;
use super::tones::{Fresh, Tones};
use super::{peaks, poly, rebuilt};
use super::{tail, tones};
use std::collections::HashMap;
use std::f64::consts::{PI, TAU};
use std::hash::Hash;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

/// One cycle, drawn with `FINE` points.
pub fn redraw(x: &[f32]) -> Vec<f64> {
    let n = x.len();
    let at = |i: isize| f64::from(x[i.rem_euclid(n as isize) as usize]);
    let slope = |i: isize| at(i + 1) - at(i);
    // A jump stands out from the slopes on both sides of it.
    let edge = |i: isize| {
        let around = slope(i - 1).abs().max(slope(i + 1).abs()).max(slope(i - 2).abs().min(slope(i + 2).abs()));
        slope(i).abs() > 0.12 && slope(i).abs() > 3.0 * around
    };
    let edges: Vec<bool> = (0..n as isize).map(edge).collect();
    let is_edge = |i: isize| edges[i.rem_euclid(n as isize) as usize];
    // The slope of the curve at a point, never taken across an edge.
    let tangent = |i: isize| match (is_edge(i - 1), is_edge(i)) {
        (false, false) => (at(i + 1) - at(i - 1)) / 2.0,
        (true, false) => slope(i),
        (false, true) => slope(i - 1),
        (true, true) => 0.0,
    };
    (0..FINE)
        .map(|k| {
            // Each byte stands for the middle of its slot.
            let t = (k as f64 + 0.5) / FINE as f64 * n as f64 - 0.5;
            let i = t.floor() as isize;
            let f = t - i as f64;
            if is_edge(i) {
                return if f < 0.5 { at(i) + tangent(i) * f } else { at(i + 1) - tangent(i + 1) * (1.0 - f) };
            }
            let (a, b, ta, tb) = (at(i), at(i + 1), tangent(i), tangent(i + 1));
            let (f2, f3) = (f * f, f * f * f);
            a * (2.0 * f3 - 3.0 * f2 + 1.0) + ta * (f3 - 2.0 * f2 + f) + b * (3.0 * f2 - 2.0 * f3) + tb * (f3 - f2)
        })
        .collect()
}

/// How much finer the restored sample is than the original.
pub const UP: usize = 8;
/// About how many points per second the samples of the Amiga have.
const AMIGA: f64 = 11_000.0;
const N: usize = 512;
const HOP: usize = N / 4;
const HALF: usize = N / 2;
/// Neighbours on each side that are judged together.
const REGION: usize = 14;
/// Neighbours on each side among which hiss is looked for, enough to reach the valley beside any tone but the lowest.
const VALLEY: usize = 10;
/// How much faster tones and hiss fall in the new treble than in the sample, and a little for what lies between.
/// Tuned on recordings whose real top is known; see tools/src/bin/restoring.rs. Tones do not reach as high as hiss.
const FALLS: [[f64; 2]; 2] = [[1.5, 0.1], [1.2, -0.2]];

/// A restored sample. Its first part maps straight onto the original.
pub struct Sample {
    pub data: Arc<[f32]>,
    /// How much of `data` is that first part.
    pub first: usize,
    pub looped: Option<Stretch>,
    /// The same without the click where its loop is joined, if there is one.
    pub mended: Option<Arc<Sample>>,
    /// Who can play notes of its own with it, instead of the sample at another speed.
    pub synth: Option<Arc<Synth>>,
    /// Half of what the right side lacks of this one, for each point of `data`, if it is the left side of a sample in stereo.
    pub side: Option<Arc<[f32]>>,
}

impl Sample {
    /// With clean loops or without.
    pub fn choose(self: &Arc<Self>, clean: bool) -> Arc<Self> {
        self.mended.as_ref().filter(|_| clean).unwrap_or(self).clone()
    }

    /// The left side of a sample in stereo, with what the right one lacks. Both were restored in the same way.
    pub fn beside(self, right: &Self) -> Self {
        // One of them may click where the other does not.
        let mended = (self.mended.is_some() || right.mended.is_some()).then(|| {
            let of = |s: &Self| s.mended.as_deref().unwrap_or(s).plain();
            Arc::new(of(&self).with_side(&of(right)))
        });
        Self { mended, ..self.with_side(right) }
    }

    fn plain(&self) -> Self {
        Self { data: self.data.clone(), first: self.first, looped: self.looped.clone(), mended: None, synth: None, side: None }
    }

    fn with_side(self, right: &Self) -> Self {
        // They are laid out in the same way, or one of them would be heard at the wrong time.
        let alike = |l: &Option<Stretch>| l.as_ref().map(|l| (l.start, l.len));
        let same = self.data.len() == right.data.len() && self.first == right.first && alike(&self.looped) == alike(&right.looped);
        let side = same.then(|| self.data.iter().zip(&*right.data).map(|(l, r)| (l - r) * 0.5).collect());
        Self { side, ..self }
    }

    /// With this one to play it, whether its loops are clean or not.
    fn with(mut self, synth: &Arc<Synth>) -> Self {
        self.synth = Some(synth.clone());
        if let Some(m) = self.mended.as_mut().and_then(Arc::get_mut) {
            m.synth = Some(synth.clone());
        }
        self
    }

    /// With somebody who can play notes of its own with it, if its pitch is clear. `x` and `looped` are what it was made
    /// from, `up` times finer. `again` makes it once more.
    fn played(mut self, x: &[f32], looped: Option<&[f32]>, care: Care, again: impl Fn(Care) -> Self) -> Self {
        let Care { bits, up, .. } = care;
        // The key is let go where the sound ends, and not after the silence that may follow it. Taken for a part of the
        // note, the silence would cut it off, and then it would come back.
        let heard = x.iter().rposition(|v| v.abs() > 3.0 / (bits as f32).exp2()).map_or(0, |i| i + 1);
        let own = if looped.is_none() { &x[..heard] } else { x };
        // New hiss makes a loop many times as long, and no synthesizer could tell its turns. So that goes by the sample with the old
        // hiss, and lays the new one over its loop itself.
        let old = Some(care.with_old_hiss()).filter(|_| looped.is_some() && self.first != x.len() * up).map(again);
        let who = |s: &Self| {
            let (made, fresh) = old.as_ref().and_then(|_| s.apart(care)).unzip();
            let fresh = |t: &Tones| fresh.map(|f| f(t));
            let made = made.as_deref().unwrap_or(&s.data);
            let as_long = s.first == x.len() * up;
            let made = match looped {
                Some(_) => Some(made).filter(|_| as_long),
                // A hit that was cut short may ring out for longer than its sample, and then all of that is played.
                None => made.get(..if as_long { own.len() * up } else { s.first }),
            };
            Synth::of(own, looped, made?, up, fresh).map(|s| Arc::new(s.from_sample(x, looped)))
        };
        let from = old.as_ref().unwrap_or(&self);
        let (plain, clean) = (who(from), from.mended.as_deref().and_then(who));
        self.synth = plain;
        if let Some(m) = self.mended.as_mut().and_then(Arc::get_mut) {
            m.synth = clean;
        }
        self
    }

    /// Its points and those of its loop with next to no hiss in that, and the new hiss to lay over it for whoever plays that.
    fn apart(&self, Care { up, rate, .. }: Care) -> Option<(Vec<f32>, impl FnOnce(&Tones) -> Fresh + '_)> {
        let l = self.looped.as_ref()?;
        let l = &self.data[l.start..l.start + l.len];
        let hiss = hiss::listen_finely(l, up)?;
        let (x, round, comes) = hiss.apart(&self.data[..self.first], l);
        Some(([&x[..], &round, &round].concat(), move |t: &Tones| Fresh { hiss: hiss.beside(l, &round, up, rate, |from, to| t.strong_between(from, to)), comes }))
    }
}

/// A shorter loop is a tone, and whatever is sharp in it belongs to its colour.
const LONG: usize = 1000;
/// Points over which the end of a loop turns into what comes before its beginning, at most.
const JOIN: usize = 64;
/// How many times more sudden than usual a click is.
const CLICK: f32 = 4.0;

/// How sudden the step from the end of one stretch to the beginning of the next is, against what is usual in the loop.
fn step(end: &[f32], start: &[f32], usual: f32) -> f32 {
    let around: Vec<f32> = end[end.len() - 3..].iter().chain(&start[..3]).copied().collect();
    around.windows(3).map(|w| (w[0] - 2.0 * w[1] + w[2]).abs()).fold(0.0, f32::max) / usual
}

/// Whether the loop goes on as it was across the join, as a tone does. Where a drum is struck at its beginning, what is sudden there is
/// the stroke.
fn goes_on(l: &[f32]) -> bool {
    const NEAR: usize = 256;
    let power = |x: &[f32]| (x.iter().map(|v| v * v).sum::<f32>() / NEAR as f32, x.windows(3).map(|w| (w[0] - 2.0 * w[1] + w[2]).powi(2)).sum::<f32>() / NEAR as f32);
    // The very ends are left out, for the click itself is there.
    let (end, start) = (power(&l[l.len() - NEAR - 2..l.len() - 2]), power(&l[2..NEAR + 2]));
    let alike = |a: f32, b: f32| (a + 1e-7) / (b + 1e-7) < 4.0 && (b + 1e-7) / (a + 1e-7) < 4.0;
    alike(end.0, start.0) && alike(end.1, start.1)
}

/// The last points of `all` made anew, so that they lead from what is before them to the beginning of the loop: those that a model of
/// the loop finds the least surprising (Janssen's method).
fn bridged(all: &[f32], l: &[f32]) -> Vec<f32> {
    const ORDER: usize = 64;
    const NEW: usize = 24;
    let (a, _) = super::tail::model(&l[..l.len().min(8000)].iter().map(|v| f64::from(*v)).collect::<Vec<_>>(), ORDER);
    let much: Vec<f64> = (0..=ORDER).map(|d| (d..=ORDER).map(|i| a[i] * a[i - d]).sum()).collect();
    let x: Vec<f64> = all[all.len() - NEW - ORDER..].iter().chain(&l[..ORDER]).map(|v| f64::from(*v)).collect();
    // Each new point against the others, and in the last column what the old ones around them ask for.
    let mut m: Vec<Vec<f64>> = (0..NEW).map(|i| {
        let near = |j: usize| much.get(j.abs_diff(ORDER + i)).copied().unwrap_or(0.0);
        let old: f64 = (0..ORDER).chain(ORDER + NEW..x.len()).map(|j| near(j) * x[j]).sum();
        (ORDER..ORDER + NEW).map(near).chain([-old]).collect()
    }).collect();
    (0..NEW).for_each(|i| m[i][i] *= 1.0 + 1e-9);
    for i in 0..NEW {
        let row = m[i].clone();
        for r in m.iter_mut().skip(i + 1) {
            let by = r[i] / row[i];
            r.iter_mut().zip(&row).for_each(|(v, w)| *v -= by * w);
        }
    }
    let mut new = [0.0; NEW];
    for i in (0..NEW).rev() {
        new[i] = (m[i][NEW] - (i + 1..NEW).map(|j| m[i][j] * new[j]).sum::<f64>()) / m[i][i];
    }
    all[..all.len() - NEW].iter().copied().chain(new.map(|v| v as f32)).collect()
}

/// The sample and its loop without the clicks, if it has any. Both stay as long as they were.
fn mend(x: &[f32], l: &[f32], bits: u32) -> Option<(Vec<f32>, Vec<f32>)> {
    if l.len() < LONG || x.len() < l.len() {
        return None;
    }
    // Where in the sample the loop lies, for what comes before it is what its end has to turn into.
    let begin = x.windows(l.len()).position(|w| w[..8] == l[..8] && w == l)?;
    let join = if begin < 8 { 0 } else { JOIN.min(begin) };
    let usual = (l.windows(3).map(|w| (w[0] - 2.0 * w[1] + w[2]).powi(2)).sum::<f32>() / l.len() as f32).sqrt() + 1.6 / (1u32 << bits) as f32;
    let before = &x[begin - join..begin];
    let joined = |all: &[f32]| {
        let clicks = step(all, l, usual);
        let mut out = all.to_vec();
        if clicks < CLICK {
            return (out, false);
        }
        let end = &mut out[all.len() - join..];
        let sum = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f32>();
        // As loud on the way as at both ends, however much they have in common.
        let common = (sum(end, before) / (sum(end, end) * sum(before, before) + 1e-9).sqrt()).clamp(0.0, 1.0);
        for (i, (e, b)) in end.iter_mut().zip(before).enumerate() {
            let t = (i as f32 + 1.0) / join as f32;
            *e = (*e * (1.0 - t) + b * t) / (1.0 - 2.0 * t * (1.0 - t) * (1.0 - common)).sqrt();
        }
        if join > 0 && step(&out, l, usual) < clicks * 0.7 {
            return (out, true);
        }
        // Nothing comes before the loop, or it is nothing like its end.
        if !goes_on(l) {
            return (all.to_vec(), false);
        }
        let out = bridged(all, l);
        let peak = |x: &[f32]| x.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        let better = step(&out, l, usual) < clicks * 0.7 && peak(&out[all.len() - JOIN..]) <= peak(l);
        (if better { out } else { all.to_vec() }, better)
    };
    let ((x, one), (l, other)) = (joined(x), joined(l));
    (one || other).then_some((x, l))
}

/// What is done to a sample besides, if it was asked for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct More {
    /// A long loop that stutters goes on without beginning again.
    pub flow: bool,
    /// Some of the hiss in its loop is taken out.
    pub calm: bool,
    /// What is there of it does not come round with the loop.
    pub fresh: bool,
    /// A hit that was cut short goes on dying away.
    pub tail: bool,
    /// Tops that were cut off flat are mended, if the sample proves that it works.
    pub peaks: bool,
    /// A sound that is known by its numbers is made from them.
    pub rebuilt: bool,
}

impl More {
    pub const NONE: Self = Self { flow: false, calm: false, fresh: false, tail: false, peaks: false, rebuilt: false };
}

/// What a sample gets above its own top.
///
/// The old players held each point until the next, or drew lines between them. Both put a mirror image of the sample above
/// its top. It is out of tune, but it is also the treble that the composer heard, and without it a song sounds shut in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Top {
    /// As strong as with points that are held, but in tune.
    Steps,
    /// As strong as with lines between the points, which is a good deal less, but in tune.
    Lines,
    /// As strong as with points that are held, but in tune, and the rounding noise of the sample is taken out as well.
    Heard(More),
    /// The same with lines between the points.
    Drawn(More),
    /// Nothing at all: each point stands there as often as it is asked for. This is for whoever wants to look at them.
    Held,
}

impl Top {
    fn more(self) -> More {
        match self {
            Self::Heard(more) | Self::Drawn(more) => more,
            Self::Steps | Self::Lines | Self::Held => More::default(),
        }
    }

    /// For a sample in stereo: nothing that would make one side longer than the other, and no synthesizer, for those have
    /// only learnt to play samples with one side.
    pub fn for_both_sides(self) -> Self {
        let more = |m: More| More { flow: false, fresh: false, tail: false, peaks: false, rebuilt: false, ..m };
        match self {
            Self::Heard(m) => Self::Heard(more(m)),
            Self::Drawn(m) => Self::Drawn(more(m)),
            Self::Steps | Self::Lines | Self::Held => self,
        }
    }

    /// How much weaker the image is at each of so many places than what it is an image of.
    ///
    /// The old players lost a little below the top of the sample as well, and here that is still there. The first image goes
    /// on from it, or there would be a step between them. All further ones are as strong as they were.
    fn images(self, places: usize) -> Vec<f64> {
        (0..places).map(|k| {
            let around = k % N;
            let below = around.min(N - around) as f64;
            let lost = if k > N && below > 0.0 { (PI * below / N as f64).sin() / (PI * below / N as f64) } else { 1.0 };
            let held = if k < HALF { 1.0 } else { below / k as f64 * lost };
            match self {
                Self::Steps | Self::Heard(_) | Self::Held => held,
                Self::Lines | Self::Drawn(_) => held * held,
            }
        }).collect()
    }
}

/// What is known about a sample beforehand.
#[derive(Debug, Clone, Copy)]
pub struct Care {
    pub bits: u32,
    /// How much finer it becomes.
    pub up: usize,
    pub top: Top,
    /// Points per second, more or less.
    pub rate: f64,
}

impl Care {
    /// For a sample that nobody hears.
    fn as_reserve(self) -> Self {
        let top = match self.top {
            Top::Heard(_) => Top::Heard(More::NONE),
            Top::Drawn(_) => Top::Drawn(More::NONE),
            other => other,
        };
        Self { top, ..self }
    }

    /// For a sample whose loop does not get new hiss.
    fn with_old_hiss(self) -> Self {
        self.but(|m| More { fresh: false, ..m })
    }

    fn but(self, change: impl Fn(More) -> More) -> Self {
        let more = change(self.top.more());
        let top = match self.top {
            Top::Heard(_) => Top::Heard(more),
            Top::Drawn(_) => Top::Drawn(more),
            other => other,
        };
        Self { top, ..self }
    }

    /// For one of the Amiga's.
    pub const fn amiga(top: Top) -> Self {
        Self { bits: 8, up: UP, top, rate: AMIGA }
    }
}

/// Restores 8-bit data, which goes on into `looped` for ever if there is one.
pub fn restore(x: &[f32], looped: Option<&[f32]>, top: Top) -> Sample {
    restore_with(x, looped, Care::amiga(top))
}

pub fn restore_with(x: &[f32], looped: Option<&[f32]>, care: Care) -> Sample {
    if care.top == Top::Held {
        return held(x, looped, care.up);
    }
    if care.top.more().peaks {
        // What is known by its numbers was never cut. All others are as if they had been recorded softer, whatever comes next.
        let whole = Some(()).filter(|()| !care.top.more().rebuilt || rebuilt::find(x).is_none()).and_then(|()| peaks::whole(x, looped));
        let care = care.but(|m| More { peaks: false, ..m });
        return match &whole {
            Some((x, l)) => restore_with(x, l.as_deref(), care),
            None => restore_with(x, looped, care),
        };
    }
    if !care.top.more().rebuilt {
        return restored(x, looped, care);
    }
    let Some(found) = rebuilt::find(x) else {
        return match poly_800(x, looped, care) {
            // Nobody hears the sample then. It only stands in for notes that are skipped, so nothing in it needs mending.
            Some(synth) => as_it_is(x, looped, care.as_reserve()).with(&synth),
            None => restored(x, looped, care).played(x, looped, care, |care| restored(x, looped, care)),
        };
    };
    let (new, turn) = found.instead(x, looped);
    let over = |s: &Sample| {
        let mut data = s.data.to_vec();
        found.over(&mut data, care.up, x.len(), looped.is_some());
        let data: Arc<[f32]> = data.into();
        Sample { looped: s.looped.as_ref().map(|l| Stretch { data: data.clone(), ..*l }), first: s.first, data, mended: None, synth: None, side: None }
    };
    let made = |care| {
        let s = restored(&new, turn.as_deref(), care);
        Sample { mended: s.mended.as_ref().map(|m| Arc::new(over(m))), ..over(&s) }
    };
    let all = made(care);
    // A loop is the composer's own work, and the numbers know nothing of it.
    match found.synth(x, care.up).filter(|_| looped.is_none()) {
        Some(synth) => Sample { synth: Some(Arc::new(Synth::numbers(synth, care.up))), ..all },
        None => all.played(x, looped, care, made),
    }
}

/// Who plays a sound of the Poly-800, if it is one.
fn poly_800(x: &[f32], looped: Option<&[f32]>, care: Care) -> Option<Arc<Synth>> {
    let looped = looped.filter(|l| !l.is_empty());
    if looped.is_some_and(|l| !x.ends_with(l)) {
        return None;
    }
    let found = poly::find(x)?;
    Some(Arc::new(Synth::poly_800(found.synth(x.len(), looped.map(<[f32]>::len), care.up), care.up)))
}

/// A sample that somebody can play, if anybody can.
#[cfg(test)]
pub fn rebuilt_for_a_test(x: &[f32], looped: Option<&[f32]>, care: Care) -> Sample {
    restored(x, looped, care).played(x, looped, care, |care| restored(x, looped, care))
}

fn held(x: &[f32], looped: Option<&[f32]>, up: usize) -> Sample {
    let data: Arc<[f32]> = x.iter().chain(looped.unwrap_or_default()).flat_map(|v| std::iter::repeat_n(*v, up)).collect();
    let first = x.len() * up;
    Sample { looped: looped.map(|l| Stretch { data: data.clone(), start: first, len: l.len() * up }), first, data, mended: None, synth: None, side: None }
}

/// Which of these have something to do on a sample and what it goes on with: clean loops, less hiss, full tails, flowing loops,
/// fresh hiss and full peaks.
pub fn works(x: &[f32], looped: Option<&[f32]>, care: Care) -> [bool; 6] {
    let looped = looped.filter(|l| !l.is_empty());
    let hiss = looped.and_then(|l| hiss::listen(l, care.up));
    [
        looped.is_some_and(|l| mend(x, l, care.bits).is_some()),
        hiss.as_ref().is_some_and(Hiss::bothers),
        looped.is_none() && tail::after(x, care.rate).is_some(),
        looped.is_some_and(|l| flow::flow(x, l, care.rate).is_some()),
        hiss.is_some_and(|h| h.comes_round()),
        peaks::whole(x, looped).is_some(),
    ]
}

/// What a synthesizer goes by when it plays a sample.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recipe {
    /// It is this famous sound, and made from its numbers. The second is the synthesizer that it came from, and its name there.
    Numbers(&'static str, &'static str),
    /// It is this famous sound of two oscillators and a chorus, and made from its numbers.
    Oscillators(&'static str, &'static str),
    /// Its own overtones.
    Overtones,
}

/// Whether a synthesizer can play it, and by what.
pub fn playable(x: &[f32], looped: Option<&[f32]>) -> Option<Recipe> {
    let famous = || poly::find(x).filter(|_| looped.is_none_or(|l| x.ends_with(l))).map(|f| Recipe::Oscillators(f.name(), "Korg Poly-800"));
    rebuilt::find(x).map(|f| Recipe::Numbers(f.name(), f.from())).or_else(famous).or_else(|| tones::clear(x, looped.filter(|l| !l.is_empty())).then_some(Recipe::Overtones))
}

/// Whether one that is played by this is thin, so that there is room for more voices, and whether it has several itself.
pub fn voices(x: &[f32], looped: Option<&[f32]>, by: Recipe) -> [bool; 2] {
    match by {
        // With a loop it is played by its overtones, see `restore_with`.
        Recipe::Numbers(..) if looped.is_none() => [true, false],
        Recipe::Oscillators(..) => [false; 2],
        Recipe::Numbers(..) | Recipe::Overtones => {
            let looped = looped.filter(|l| !l.is_empty());
            let made = [x, looped.unwrap_or_default(), looped.unwrap_or_default()].concat();
            tones::take_apart(x, looped, &made, 1).map_or([false; 2], |t| [t.thin() > 0.0, t.voices(1).is_some()])
        }
    }
}

fn restored(x: &[f32], looped: Option<&[f32]>, care: Care) -> Sample {
    if let Some((x, l)) = looped.filter(|_| care.top.more().flow).and_then(|l| flow::flow(x, l, care.rate)) {
        return as_it_is(&x, Some(&l), care);
    }
    let mended = looped.and_then(|l| mend(x, l, care.bits)).map(|(x, l)| Arc::new(as_it_is(&x, Some(&l), care)));
    Sample { mended, ..as_it_is(x, looped, care) }
}

fn as_it_is(x: &[f32], looped: Option<&[f32]>, care: Care) -> Sample {
    let up = care.up;
    let Some(l) = looped.filter(|l| !l.is_empty()) else {
        let longer = Some(x).filter(|_| care.top.more().tail).and_then(|x| tail::after(x, care.rate)).map(|(n, tail)| [&x[..n], &tail].concat());
        let all = longer.as_deref().unwrap_or(x);
        // The tone is that of the sample itself, or a tail would change what comes before it.
        return Sample { data: enhance(all, None, pitch(x), care).into(), first: all.len() * up, looped: None, mended: None, synth: None, side: None };
    };
    let calm = Some(l).filter(|_| care.top.more().calm).and_then(|l| hiss::listen(l, up)).filter(|h| h.bothers()).map(|h| h.less(x, l));
    let (x, l) = calm.as_ref().map_or((x, l), |(x, l)| (x, l));
    let fresh = Some(l).filter(|_| care.top.more().fresh).and_then(|l| hiss::listen(l, up)).filter(Hiss::comes_round).map(|h| h.renew(x, l, care.rate));
    let (x, l) = fresh.as_ref().map_or((x, l), |(x, l)| (x, l));
    // Room before the loop for the filters to settle, and after it for the seam.
    let turns = |len: usize| len.div_ceil(l.len());
    let (lead, body) = (turns(N), turns(N));
    let mut long = x.to_vec();
    for _ in 0..lead + body + lead {
        long.extend_from_slice(l);
    }
    let mut y = enhance(&long, Some((x.len(), l.len())), pitch(if x.len() < 400 { &long } else { x }), care);
    let start = (x.len() + lead * l.len()) * up;
    let len = body * l.len() * up;
    // The end of the loop runs into what came before its start.
    let seam = (HOP * up).min(len / 2);
    for i in 0..seam {
        let t = (i as f32 + 0.5) / seam as f32;
        let (at, before) = (start + len - seam + i, start - seam + i);
        y[at] += (y[before] - y[at]) * t;
    }
    y.truncate(start + len);
    let data: Arc<[f32]> = y.into();
    Sample { looped: Some(Stretch { data: data.clone(), start, len }), first: x.len() * up, data, mended: None, synth: None, side: None }
}

/// Restored samples of a song. It takes a while to make them, so they stay with the song and not with
/// whoever plays it: a turn of a knob begins a new player.
pub struct Kept<K> {
    made: Mutex<HashMap<K, Arc<OnceLock<Arc<Sample>>>>>,
    /// What was asked for last.
    wanted: Mutex<Vec<K>>,
}

impl<K> Default for Kept<K> {
    fn default() -> Self {
        Self { made: Mutex::default(), wanted: Mutex::default() }
    }
}

impl<K: Eq + Hash> Kept<K> {
    /// If somebody else is making it right now, this waits for it.
    pub fn get(&self, key: K, make: impl FnOnce() -> Sample) -> Arc<Sample> {
        let place = self.made.lock().unwrap_or_else(|e| e.into_inner()).entry(key).or_default().clone();
        place.get_or_init(|| Arc::new(make())).clone()
    }

    /// How many are ready of those that were asked for last, and how many these are.
    pub fn progress(&self) -> [usize; 2] {
        let wanted = self.wanted.lock().unwrap_or_else(|e| e.into_inner());
        let made = self.made.lock().unwrap_or_else(|e| e.into_inner());
        [wanted.iter().filter(|k| made.get(k).is_some_and(|p| p.get().is_some())).count(), wanted.len()]
    }
}

impl<K: Copy + Eq + Hash + Send + Sync + 'static> Kept<K> {
    /// Makes all of these in the background, so that no sound has to wait for it when its time comes. It goes on
    /// for as long as somebody keeps what this returns.
    #[must_use]
    pub fn prepare(self: &Arc<Self>, all: Vec<K>, make: impl Fn(K) -> Sample + Send + Sync + 'static) -> Arc<()> {
        let wanted = Arc::new(());
        self.wanted.lock().unwrap_or_else(|e| e.into_inner()).clone_from(&all);
        const HANDS: usize = 4;
        let next = Arc::new(AtomicUsize::new(0));
        let (all, make) = (Arc::new(all), Arc::new(make));
        for _ in 0..HANDS.min(all.len()) {
            let (kept, next, all, make, wanted) = (self.clone(), next.clone(), all.clone(), make.clone(), Arc::downgrade(&wanted));
            std::thread::spawn(move || {
                while let Some(&key) = all.get(next.fetch_add(1, Ordering::Relaxed)).filter(|_| wanted.strong_count() > 0) {
                    // If this fails, it fails again where the song is played, and is dealt with there.
                    crate::guarded(|| kept.get(key, || make(key))).ok();
                }
            });
        }
        wanted
    }
}

/// A loop on `UP` times as many points and otherwise as it was.
pub fn smooth(x: &[f32]) -> Vec<f32> {
    const TAPS: usize = 32;
    let kernels: Vec<Vec<f64>> = (0..UP).map(|p| {
        let k: Vec<f64> = (0..TAPS).map(|i| windowed_sinc(i as f64 - (TAPS / 2 - 1) as f64 - p as f64 / UP as f64, (TAPS / 2) as f64, 0.47)).collect();
        let sum: f64 = k.iter().sum();
        k.into_iter().map(|v| v / sum).collect()
    }).collect();
    // Enough of it on both sides, however short it is.
    let around: Vec<f64> = (0..x.len() + TAPS).map(|i| f64::from(x[(i + x.len() * TAPS - (TAPS / 2 - 1)) % x.len()])).collect();
    (0..x.len() * UP).map(|k| kernels[k % UP].iter().zip(&around[k / UP..]).map(|(a, b)| a * b).sum::<f64>() as f32).collect()
}

/// What a recording has more of when it is made better than when it is only made `smooth`.
pub fn above(x: &[f32], top: Top) -> Vec<f32> {
    enhance(x, None, pitch(x), Care::amiga(top)).iter().zip(smooth(x)).map(|(a, b)| a - b).collect()
}

/// How often the sample repeats itself, in cycles per point; `None` for noise.
pub fn pitch(x: &[f32]) -> Option<f64> {
    const M: usize = 4096;
    // A little way in, past the attack.
    let x = &x[(x.len() / 8).min(1000)..];
    let x = &x[..x.len().min(M / 2)];
    // Noise repeats itself by chance if there is little of it.
    if x.len() < 200 {
        return None;
    }
    let repeats = |x: &mut dyn Iterator<Item = f64>| {
        let mut a: Vec<(f64, f64)> = x.map(|v| (v, 0.0)).collect();
        a.resize(M, (0.0, 0.0));
        fft(&mut a, false);
        a.iter_mut().for_each(|v| *v = (v.0 * v.0 + v.1 * v.1, 0.0));
        fft(&mut a, true);
        a
    };
    let window = |i: usize| (PI * (i as f64 + 0.5) / x.len() as f64).sin().powi(2);
    let mut both = [repeats(&mut x.iter().enumerate().map(|(i, &v)| f64::from(v) * window(i))), repeats(&mut (0..x.len()).map(window))];
    // The window makes later repeats look worse than they are (Boersma).
    let [sound, own] = &mut both;
    let r: Vec<f64> = sound.iter().zip(own).take(x.len() / 2).map(|(r, w)| r.0 / w.0).collect();
    let start = r.iter().position(|&v| v < 0.0)?;
    // Where a repeat really lies, for that is between two points, and how good it is.
    let summit = |at: usize| {
        let (before, after) = (r[at - 1], r[at + 1]);
        let bend = before - 2.0 * r[at] + after;
        let aside = if bend < 0.0 { 0.5 * (before - after) / bend } else { 0.0 };
        (at as f64 + aside, r[at] - 0.25 * (before - after) * aside)
    };
    let tops: Vec<(f64, f64)> = (start.max(2)..r.len() - 1).filter(|&i| r[i] >= r[i - 1] && r[i] >= r[i + 1]).map(summit).collect();
    let best = tops.iter().map(|t| t.1).fold(0.6 * r[0], f64::max);
    // What repeats itself does so after two and three rounds as well, so the first good one counts.
    let mut period = tops.iter().find(|t| t.1 > 0.9 * best && t.1 > 0.6 * r[0])?.0;
    // The later ones tell it more exactly.
    for turns in [2.0, 4.0, 8.0, 16.0, 32.0] {
        let reach = (period / 4.0).min(2.0);
        let Some(t) = tops.iter().find(|t| (t.0 - period * turns).abs() < reach && t.1 > 0.3 * r[0]) else { break };
        period = t.0 / turns;
    }
    Some(1.0 / period)
}

/// How high the tone of a loop is, in cycles per point. However short it is, and whatever is in it, it is a tone once it goes
/// round, and that has a whole number of turns in each round.
fn pitch_of_loop(rounds: &[f32], len: usize) -> Option<f64> {
    let much = &rounds[..rounds.len().min(len.max(2048 + 1000))];
    let turns = pitch(much)? * len as f64;
    let whole = turns.round().max(1.0);
    Some(if (turns - whole).abs() < 0.1 { whole / len as f64 } else { turns / len as f64 })
}

/// `round` is where a loop begins, and how long it is. It goes round in `x` often enough for this. `tone` is the pitch of
/// what comes before it, which may be something else than what goes round after that.
fn enhance(x: &[f32], round: Option<(usize, usize)>, tone: Option<f64>, Care { bits, up, top: kind, .. }: Care) -> Vec<f32> {
    let window: Vec<f64> = (0..N).map(|i| (PI * (i as f64 + 0.5) / N as f64).sin().powi(2)).collect();
    // Rounding noise: a twelfth of a step squared, over the window.
    let noise = (2.0 / f64::from(bits).exp2()).powi(2) / 12.0 * window.iter().map(|w| w * w).sum::<f64>();
    // Grow the top in whole harmonics, or it would clash with the note.
    let quarter = (HALF / 2) as f64;
    let grown = |tone: Option<f64>| {
        let tone = tone.map(|p| p * N as f64);
        (tone, tone.map_or(quarter, |f0| if f0 < quarter { (quarter / f0).round() * f0 } else { quarter }))
    };
    let first = grown(tone);
    let later = round.map_or(first, |(at, len)| grown(pitch_of_loop(&x[at..], len)));
    let mut out = vec![0.0f32; (x.len() + 2 * N) * up];
    // The new treble by itself, and the one the old player had there.
    let (mut new, mut old) = (out.clone(), out.clone());
    // What was left of each frequency a moment ago, in units of the noise.
    let mut before = vec![0.0f64; HALF + 1];
    let mut region = vec![0.0f64; HALF + 1];
    // Of the tones and of the hiss.
    let mut tilts = [0.0f64; 2];
    // Two such windows on top of each other add up to 1.5.
    let weights: Vec<f64> = (0..N * up).map(|i| (PI * (i as f64 + 0.5 * up as f64) / (N * up) as f64).sin().powi(2) / (1.5 * N as f64)).collect();
    let fades: Vec<f64> = (0..HALF * up).map(fade).collect();
    let images = kind.images(HALF * up);
    // How far each frequency has fallen, for the tones and for the hiss, when they fall by one octave in each octave.
    let falls = FALLS.map(|[steep, more]| (0..HALF * up).map(|k| (k.max(1) as f64 / (HALF as f64 * 0.75)).log2() * steep + more).collect::<Vec<f64>>());
    let mut fallen = [vec![0.0; HALF * up], vec![0.0; HALF * up]];
    let mirrored = mirrored(&fades, &images, kind);
    // They are used again for each piece.
    let (mut a, mut s) = (vec![(0.0, 0.0); N], vec![(0.0, 0.0); N * up]);
    for (frame, at) in (0..x.len() + N).step_by(HOP).enumerate() {
        for (i, (a, window)) in a.iter_mut().zip(&window).enumerate() {
            let v = (at + i).checked_sub(N).and_then(|k| x.get(k)).copied().unwrap_or(0.0);
            *a = (f64::from(v) * window, 0.0);
        }
        fft(&mut a, false);
        s.fill((0.0, 0.0));
        let power: Vec<f64> = a[..=HALF].iter().map(|v| (v.0 * v.0 + v.1 * v.1) / noise).collect();
        // Rounding a pure tone gives false overtones rather than hiss. They stand out one by one,
        // but a whole region together is no louder than the noise would be.
        let mut sums = vec![0.0; HALF + 2];
        for k in 0..=HALF {
            sums[k + 1] = sums[k] + power[k];
        }
        for k in 0..=HALF {
            let (lo, hi) = (k.saturating_sub(REGION), (k + REGION + 1).min(HALF + 1));
            let now = (sums[hi] - sums[lo]) / (hi - lo) as f64;
            region[k] = now.max(region[k] * 0.6 + now * 0.4);
        }
        for k in 0..=HALF {
            // Noise jumps about; music goes on from one moment to the next (Ephraim and Malah),
            // or lifts a whole neighbourhood at once.
            let near = &power[k.saturating_sub(2)..(k + 3).min(HALF + 1)];
            let burst = near.iter().sum::<f64>() / near.len() as f64 - 2.5;
            let music = (0.94 * before[k] + 0.06 * (power[k] - 1.0)).max(burst).max(0.0);
            let gain = (music / (1.0 + music) * ((region[k] - 1.3) / 1.7).clamp(0.0, 1.0)).max(0.02);
            before[k] = gain * gain * power[k];
            s[k] = (a[k].0 * gain, a[k].1 * gain);
        }
        // The middle of this piece.
        let looping = round.is_some_and(|(start, _)| at + HALF >= start + N);
        let (tone, shift) = if looping { later } else { first };
        let mirror = from_spectrum(&mirrored.iter().map(|&(below, re, im)| (a[below].0 * re, a[below].1 * im)).collect::<Vec<_>>());
        let level: Vec<f64> = s[..=HALF].iter().map(|v| v.0 * v.0 + v.1 * v.1).collect();
        // Hiss fills the valleys between the tones, and what stands above it is tone. The average of hiss is 1.44
        // times what lies in the middle.
        let hiss: Vec<f64> = middles(&level).zip(&level).map(|(middle, all)| (middle * 1.44).min(*all)).collect();
        // How fast each kind falls towards the top of the sample, per octave.
        let tones: Vec<f64> = level.iter().zip(&hiss).map(|(all, hiss)| all - hiss).collect();
        let band = |x: &[f64], from: usize, to: usize| x[from..to].iter().sum::<f64>() / (to - from) as f64 + 1e-12;
        for (tilt, kind) in tilts.iter_mut().zip([&tones, &hiss]) {
            let falling = (band(kind, HALF * 3 / 4, HALF - 4) / band(kind, HALF * 3 / 8, HALF / 2)).sqrt().clamp(0.01, 0.6);
            *tilt += (falling - *tilt) * if frame == 0 { 1.0 } else { 0.4 };
        }
        for ((fallen, falls), tilt) in fallen.iter_mut().zip(&falls).zip(tilts) {
            crate::wide::powers(&mut fallen[HALF - 2..], &falls[HALF - 2..], tilt.log2());
        }
        // How much of each is hiss.
        let hissing: Vec<f64> = hiss.iter().zip(&level).map(|(hiss, all)| (hiss / (all + 1e-12)).sqrt()).collect();
        let source: Vec<(f64, f64)> = s[..HALF - 2].to_vec();
        let mut top = HALF - 2;
        let mut far = 0.0;
        while top < HALF * up - 2 && shift >= 0.5 {
            // The upper half of the band, moved up by whole harmonics once more.
            far = further(far, shift, tone);
            let turn = TAU * (far * (HOP * frame) as f64 / N as f64).fract();
            let whole = far.round() as usize;
            let (sin, cos) = turn.sin_cos();
            let from = top;
            while top < HALF * up - 2 {
                let Some(from) = top.checked_sub(whole).filter(|k| *k < source.len()) else { break };
                let (v, hissing) = (source[from], hissing[from]);
                let gain = fallen[0][top] * (1.0 - hissing) + fallen[1][top] * hissing;
                s[top] = ((v.0 * cos - v.1 * sin) * gain, (v.0 * sin + v.1 * cos) * gain);
                top += 1;
            }
            if top == from {
                break;
            }
        }
        as_strong_as_heard(&mut s[..HALF * up], &level, &images);
        if let Some(f0) = tone {
            images_in_tune(&mut s[..HALF * up], &level, &images, kind, f0, frame);
        }
        if matches!(kind, Top::Steps | Top::Lines) {
            // The sample itself stays as it is.
            s[..HALF - 2].copy_from_slice(&a[..HALF - 2]);
        }
        // One transform does for two sounds: what follows the old player goes along as the other half.
        s[0].1 = 0.0;
        for k in 1..HALF * up {
            let (v, part) = (s[k], fades[k]);
            let (stays, follows) = ((v.0 * (1.0 - part), v.1 * (1.0 - part)), (v.0 * part, v.1 * part));
            s[k] = (stays.0 - follows.1, stays.1 + follows.0);
            s[N * up - k] = (stays.0 + follows.1, follows.0 - stays.1);
        }
        fft(&mut s, true);
        let whole = at * up..(at + N) * up;
        let places = out[whole.clone()].iter_mut().zip(&mut new[whole.clone()]).zip(&mut old[whole]);
        for ((((out, new), old), w), (v, m)) in places.zip(&weights).zip(s.iter().zip(&mirror)) {
            *out += (v.0 * w) as f32;
            *new += (v.1 * w) as f32;
            *old += (m * w) as f32;
        }
    }
    follow(&mut new, &old, up);
    out.iter().zip(&new).skip(N * up).take(x.len() * up).map(|(a, b)| a + b).collect()
}

/// How far the sample is moved up for the next round of treble after one that was moved `far`: by whole overtones, and so
/// that it comes as close as can be to a whole number of places. What lies between two of them turns a little too fast or too
/// slowly within a piece, and then one piece takes away what the next one brings.
fn further(far: f64, usual: f64, tone: Option<f64>) -> f64 {
    let f0 = tone.unwrap_or(usual);
    let steps = (1..=(usual * 1.02 / f0) as usize).map(|m| m as f64 * f0).filter(|s| *s >= usual * 0.6);
    let off = |s: f64| (far + s - (far + s).round()).abs();
    far + steps.min_by(|a, b| off(*a).total_cmp(&off(*b))).unwrap_or(usual)
}

/// How much of each frequency is to follow the old player in time: nothing of the sample itself, and all of what lies well
/// above its top. A sharp edge would ring before and after every hit, and what is close to the top would spill below it.
fn fade(k: usize) -> f64 {
    (PI / 2.0 * ((k as f64 / HALF as f64 - 1.1) / 0.4).clamp(0.0, 1.0)).sin().powi(2)
}

/// What the old player put above the top of the sample: its images, one after another. For each place, which one of the sample's
/// frequencies is heard there, and what its two parts are multiplied by.
fn mirrored(fades: &[f64], images: &[f64], kind: Top) -> Vec<(usize, f64, f64)> {
    fades.iter().zip(images).enumerate().map(|(k, (fade, image))| {
        if k < HALF {
            return (0, 0.0, 0.0);
        }
        let around = k % N;
        // Held points turn every other image upside down.
        let gain = image * fade * if matches!(kind, Top::Steps | Top::Heard { .. }) && k / N % 2 == 1 { -1.0 } else { 1.0 };
        (around.min(N - around), gain, if around > HALF { -gain } else { gain })
    }).collect()
}

/// For each of a spectrum up to `HALF`, the one in the middle when those around it, up to `VALLEY` away, stand in line by size.
/// The very top is left out.
fn middles(x: &[f64]) -> impl Iterator<Item = f64> {
    let (mut line, mut from, mut to) = (Vec::with_capacity(2 * VALLEY + 1), 0, 0);
    (0..=HALF).map(move |k| {
        // Only one comes and one goes from each to the next, so they stay in line.
        while to < (k + VALLEY + 1).min(HALF - 2) {
            line.insert(line.partition_point(|v: &f64| v.total_cmp(&x[to]).is_lt()), x[to]);
            to += 1;
        }
        while from < k.saturating_sub(VALLEY).min(HALF - 3) {
            line.remove(line.partition_point(|v| v.total_cmp(&x[from]).is_lt()));
            from += 1;
        }
        line[line.len() / 2]
    })
}

/// How closely the new treble follows the old in time, in points of the sample: about a millisecond.
const CLOSE: usize = 8;

/// Lets the new treble come and go just when the old one did. It is made of pieces of `N` points, and what happens within
/// such a piece is spread over all of it: a hit would be heard a little before it comes, and be softer when it does.
fn follow(new: &mut [f32], old: &[f32], up: usize) {
    // What happens within a piece, point by point. Its strength as a whole is already right.
    let shape = |x: &[f32]| {
        let now = spread(x.chunks_exact(up).map(|x| x.iter().map(|&v| f64::from(v).powi(2)).sum()).collect(), CLOSE);
        let usual = spread(now.clone(), N);
        now.into_iter().zip(usual).map(|(a, b)| a / (b + 1e-18) + 1e-3).collect::<Vec<f64>>()
    };
    let gains: Vec<f32> = shape(new).into_iter().zip(shape(old)).map(|(is, was)| (was / is).sqrt().min(2.0) as f32).collect();
    let mut last = gains[0];
    for (x, &gain) in new.chunks_exact_mut(up).zip(&gains) {
        for (i, v) in x.iter_mut().enumerate() {
            *v *= last + (gain - last) * (i as f32 + 0.5) / up as f32;
        }
        last = gain;
    }
}

/// The average around each place, where what lies closer counts more, and what is `reach` away no longer does.
fn spread(mut x: Vec<f64>, reach: usize) -> Vec<f64> {
    for side in 0..2 {
        // Half of it to one side, then the other half to the other.
        let mut sum = 0.0;
        let mut sums = Vec::with_capacity(x.len() + 1);
        sums.push(0.0);
        for v in &x {
            sum += v;
            sums.push(sum);
        }
        let n = x.len();
        for (i, v) in x.iter_mut().enumerate() {
            let (lo, hi) = if side == 0 { (i.saturating_sub(reach - 1), i + 1) } else { (i, (i + reach).min(n)) };
            *v = (sums[hi] - sums[lo]) / reach as f64;
        }
    }
    x
}

/// Turns what has been grown above `HALF` up or down until it is as strong as the image of the sample that was heard there.
/// `level` is the power of the sample at each frequency, and `images` what became of it above.
fn as_strong_as_heard(s: &mut [(f64, f64)], level: &[f64], images: &[f64]) {
    // Sums from the beginning to each place, of what was heard and of what there is.
    let (mut heard, mut grown) = (vec![0.0; s.len() + 1], vec![0.0; s.len() + 1]);
    for (k, v) in s.iter().enumerate() {
        heard[k + 1] = heard[k] + level[(k % N).min(N - k % N)] * images[k] * images[k];
        grown[k + 1] = grown[k] + v.0 * v.0 + v.1 * v.1;
    }
    // But never stronger than the treble it is made from, or the image of a bass would be filled with hiss.
    let most = (heard[HALF - 2] - heard[HALF / 2]) / (HALF - 2 - HALF / 2) as f64;
    for k in HALF - 2..s.len() {
        // About a third of an octave, which is as finely as an ear judges how strong a colour is.
        let (lo, hi) = (k - k / 8, (k + k / 8 + 1).min(s.len()));
        let gain = ((heard[hi] - heard[lo]).min(most * (hi - lo) as f64) / (grown[hi] - grown[lo] + 1e-12)).sqrt();
        (s[k].0, s[k].1) = (s[k].0 * gain, s[k].1 * gain);
    }
}

/// The images of a deep tone are far stronger than what can be made from its own treble, for it has hardly any. They are
/// what makes a bass of the Amiga rough. All that is still missing is filled up with them, but each is moved to where the
/// overtones of the tone are, `f0` bins apart. Then they are in tune, and the same distance from each other as before.
fn images_in_tune(s: &mut [(f64, f64)], level: &[f64], images: &[f64], kind: Top, f0: f64, frame: usize) {
    let source = s[..HALF].to_vec();
    let (mut heard, mut there) = (vec![0.0; s.len() + 1], vec![0.0; s.len() + 1]);
    for (k, v) in s.iter().enumerate() {
        heard[k + 1] = heard[k] + level[(k % N).min(N - k % N)] * images[k] * images[k];
        there[k + 1] = there[k] + v.0 * v.0 + v.1 * v.1;
    }
    let mut round = 0;
    while round * N < s.len() + HALF {
        round += 1;
        let middle = (round * N) as f64;
        let moved = (middle / f0).round() * f0 - middle;
        let (sin, cos) = (TAU * (moved * (HOP * frame) as f64 / N as f64).fract()).sin_cos();
        for (j, v) in source.iter().enumerate().skip(1) {
            for above in [false, true] {
                let at = middle + moved.round() + if above { j as f64 } else { -(j as f64) };
                if at < HALF as f64 * 1.05 || at as usize >= s.len() {
                    continue;
                }
                let k = at as usize;
                let (lo, hi) = (k - k / 8, (k + k / 8 + 1).min(s.len()));
                let missing = 1.0 - (there[hi] - there[lo]) / (heard[hi] - heard[lo] + 1e-12);
                if missing <= 0.0 {
                    continue;
                }
                // Held points turn every other image upside down.
                let turned = matches!(kind, Top::Steps | Top::Heard { .. }) && (round % 2 == 1) == above;
                let was = images[(if above { round * N + j } else { round * N - j }).clamp(HALF, s.len() - 1)];
                let gain = was * missing.sqrt() * if turned { -1.0 } else { 1.0 };
                let v = (v.0 * gain, if above { v.1 } else { -v.1 } * gain);
                s[k].0 += v.0 * cos - v.1 * sin;
                s[k].1 += v.0 * sin + v.1 * cos;
            }
        }
    }
}

/// What a sample is like, in cycles per point.
#[derive(Debug, Clone, Copy)]
pub struct Heard {
    /// Average pitch of all that is heard in it.
    pub bright: f64,
    /// The note it holds; 0 for noise.
    pub tone: f64,
}

pub fn listen(x: &[f32]) -> Heard {
    // The balance point of a spectrum follows from how fast the wave moves.
    let power: f64 = x.iter().map(|&v| f64::from(v).powi(2)).sum::<f64>() + 1e-9;
    let moved: f64 = x.windows(2).map(|w| f64::from(w[1] - w[0]).powi(2)).sum();
    Heard { bright: (moved / power).sqrt() / TAU, tone: pitch(x).unwrap_or(0.0) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Songs for a PC have silence after each sample, and others may have it too.
    #[test]
    fn a_synthesizer_lets_go_where_the_sound_ends() {
        let string: Vec<f32> = (0..4000).map(|i| (1..6).map(|k| (std::f32::consts::TAU * (k * i) as f32 / 64.0).sin() * 0.4 / k as f32).sum::<f32>() * (0.5 + 0.5 * (-(i as f32) / 2000.0).exp())).map(|v| (v * 128.0).round() / 128.0).collect();
        let sudden = |y: &[f32]| y.windows(3).map(|w| (w[0] - 2.0 * w[1] + w[2]).abs()).fold(0.0, f32::max);
        for silence in [0, 32, 900] {
            let x = [&string[..], &vec![0.0; silence]].concat();
            let s = restore(&x, None, Top::Heard(More { rebuilt: true, ..Default::default() })).synth.unwrap();
            // Four half tones lower than usual, and softer.
            let y = s.usually(8000.0, 0.8, 0.6);
            let end = y.len() - (0.35 * 8000.0) as usize * UP;
            let (near, usual) = (sudden(&y[end - 400 * UP..end + 400 * UP]), sudden(&y[1000 * UP..2000 * UP]));
            println!("{silence}: {:.2}, {} points", near / usual, y.len() / UP);
            assert!(near < 1.5 * usual, "{silence}: {near} against {usual}");
        }
    }

    /// The strength of `data` between two places in units of the rate of the sample it was made from, in dB.
    fn strength(data: &[f32], from: f64, to: f64) -> f64 {
        const M: usize = 32_768;
        let x: Vec<f64> = data[data.len() / 2 - M / 2..][..M].iter().enumerate().map(|(i, &v)| f64::from(v) * (PI * i as f64 / M as f64).sin().powi(2)).collect();
        let place = |p: f64| (p / UP as f64 * M as f64) as usize;
        10.0 * super::super::dsp::spectrum(&x)[place(from)..place(to)].iter().map(|v| v.0 * v.0 + v.1 * v.1).sum::<f64>().log10()
    }

    /// Nothing can be made of the treble of a bass that has none. What the Amiga put there was missing by 20 dB and more.
    #[test]
    fn a_deep_tone_gets_its_treble_and_in_tune() {
        let pitch = 0.0123;
        let bass: Vec<f32> = (0..12_000).map(|i| (1..7).map(|h| (i as f64 * TAU * pitch * h as f64 + h as f64).sin() * 70.0 / (h * h) as f64).sum::<f64>().round() as f32 / 128.0).collect();
        let was = held(&bass, None, UP).data;
        for (what, is) in [("once", restore(&bass, None, Top::Steps).data.to_vec()), ("in a loop", {
            // It begins with noise, which has no pitch.
            let noise: Vec<f32> = (0..3000).map(|i| ((i * i * 7919 % 251) as f32 - 125.0) / 256.0).collect();
            let s = restore(&noise, Some(&bass[..(100.0 / pitch) as usize]), Top::Steps);
            let l = s.looped.unwrap();
            (0..2).flat_map(|_| l.data[l.start..][..l.len].to_vec()).collect()
        })] {
            // Around the first images of the tone. What is between them is rounding.
            for (from, to) in [(0.92, 1.08), (1.92, 2.08), (2.92, 3.08)] {
                let (was, is) = (strength(&was, from, to), strength(&is, from, to));
                println!("{what}, {from} to {to}: {is:.1} dB, and it was {was:.1}");
                assert!((is - was).abs() < 4.0);
            }
            let near: Vec<f64> = (76..87).map(|h| strength(&is, (h as f64 - 0.2) * pitch, (h as f64 + 0.2) * pitch)).collect();
            let between: Vec<f64> = (76..87).map(|h| strength(&is, (h as f64 + 0.3) * pitch, (h as f64 + 0.7) * pitch)).collect();
            let mean = |x: &[f64]| x.iter().sum::<f64>() / x.len() as f64;
            println!("{what}: overtones stand {:.1} dB above what is between them", mean(&near) - mean(&between));
            assert!(mean(&near) - mean(&between) > 10.0);
        }
    }

    /// Each octave of the new treble is moved from the same place in the sample, but by another number of whole overtones.
    /// Pieces that do not fit together there took up to 11 dB away. Towards the end `held` has 2 to 3 dB more than a real Amiga,
    /// for with so few steps it folds back what lies above.
    #[test]
    fn every_octave_of_new_treble_is_as_strong_as_the_amiga_had_it() {
        for pitch in [0.01245, 0.0249, 0.0424] {
            let saw: Vec<f32> = (0..24_000).map(|i| (1..(0.48 / pitch) as usize).map(|h| (i as f64 * TAU * pitch * h as f64).sin() * 60.0 / h as f64).sum::<f64>().round() as f32 / 128.0).collect();
            let (was, is) = (held(&saw, None, UP).data, restore(&saw, None, Top::Steps).data);
            for (from, to) in [(0.63, 0.8), (0.8, 1.25), (1.25, 1.6), (1.6, 2.0), (2.0, 2.5), (2.5, 3.2), (3.2, 3.9)] {
                let off = strength(&is, from, to) - strength(&was, from, to);
                println!("pitch {pitch}, {from} to {to}: {off:+.1} dB");
                assert!(off.abs() < 3.0);
            }
        }
    }

    #[test]
    fn redrawing_keeps_edges_and_smooths_slopes() {
        let square: Vec<f32> = (0..32).map(|i| if i < 16 { 0.5 } else { -0.5 }).collect();
        assert!(redraw(&square).iter().all(|v| (v.abs() - 0.5).abs() < 1e-9));
        let sine: Vec<f32> = (0..32).map(|i| ((i as f64 + 0.5) / 32.0 * TAU).sin() as f32).collect();
        for (k, v) in redraw(&sine).iter().enumerate() {
            assert!((v - ((k as f64 + 0.5) / FINE as f64 * TAU).sin()).abs() < 0.002);
        }
        let saw: Vec<f32> = (0..32).map(|i| (i as f32 + 0.5) / 16.0 - 1.0).collect();
        for (k, v) in redraw(&saw).iter().enumerate() {
            assert!((v - ((k as f64 + 0.5) / FINE as f64 * 2.0 - 1.0)).abs() < 1e-6, "{k} {v}");
        }
    }

    #[test]
    fn a_loop_that_clicks_is_mended_and_others_are_left_alone() {
        let tone = |turns: f64| (0..6000).map(|i| ((i as f64 * TAU * turns / 4000.0).sin() * 90.0 + (i as f64 * TAU * 3.0 * turns / 4000.0).cos() * 20.0).round() as f32 / 128.0).collect::<Vec<f32>>();
        // One goes round a whole number of times in 4000 points, and one does not.
        for (turns, clicks) in [(80.0, false), (80.4, true)] {
            let x = tone(turns);
            let l = &x[2000..];
            let made = mend(&x, l, 8);
            assert_eq!(made.is_some(), clicks, "{turns}");
            let s = Arc::new(restore(&x, Some(l), Top::Drawn(More::default())));
            assert_eq!(s.mended.is_some(), clicks);
            assert!(Arc::ptr_eq(&s.choose(false), &s));
            let Some((y, m)) = made else { continue };
            assert!(y.len() == x.len() && m.len() == l.len() && y[..x.len() - JOIN] == x[..x.len() - JOIN] && m[..l.len() - JOIN] == l[..l.len() - JOIN]);
            // What is above the tone, for as long as it takes to go round twice.
            let hiss = |s: &Sample| {
                let l = s.looped.as_ref().unwrap();
                let at = |i: usize| l.data[l.start + i % l.len];
                (0..l.len).map(|i| (at(i + 2 * UP) - 2.0 * at(i + UP) + at(i)).abs()).fold(0.0, f32::max)
            };
            let (before, after) = (hiss(&s), hiss(&s.choose(true)));
            println!("the sharpest bend was {before:.4}, and is {after:.4}");
            assert!(after < before * 0.6);
        }
        // With nothing before the loop there is nothing it could turn into.
        let x = &tone(80.4)[..4000];
        let (y, m) = mend(x, x, 8).unwrap();
        assert!(y == m && m.len() == 4000 && m[..3976] == x[..3976]);
        let sharp = |l: &[f32]| (0..l.len()).map(|i| (l[(i + 2) % l.len()] - 2.0 * l[(i + 1) % l.len()] + l[i]).abs()).fold(0.0, f32::max);
        println!("the sharpest bend was {:.4}, and is {:.4}", sharp(x), sharp(&m));
        assert!(sharp(&m) < 0.6 * sharp(x));
        // But a drum that is struck there stays as hard as it was.
        let drum: Vec<f32> = tone(80.4)[..4000].iter().enumerate().map(|(i, v)| (v * (-(i as f32) / 900.0).exp() * 128.0).round() / 128.0).collect();
        assert!(mend(&drum, &drum, 8).is_none());
        // A short one is a tone.
        let x = tone(80.4);
        assert!(mend(&x, &x[5500..], 8).is_none());
    }

    /// How many long loops click, and how many still do. PLACE is a folder, with all that is in it.
    #[test]
    #[ignore = "asks for a folder"]
    fn loops_that_click() {
        fn files(p: &std::path::Path, all: &mut Vec<std::path::PathBuf>) {
            for f in std::fs::read_dir(p).unwrap().flatten().map(|f| f.path()) {
                if f.is_dir() { files(&f, all) } else { all.push(f) }
            }
        }
        let (mut all, mut seen, mut counts) = (Vec::new(), std::collections::HashSet::new(), [0; 4]);
        files(std::env::var("PLACE").unwrap().as_ref(), &mut all);
        for f in all {
            let Ok(song) = crate::Song::open(&f) else { continue };
            let bank = |b: &dyn crate::formats::tracker::Bank| b.paths().into_iter().filter(|p| p.around != crate::formats::tracker::Loop::Not && p.end > p.begin + LONG).map(|p| {
                let x = b.points(p)[..p.end].to_vec();
                (x[p.begin..].to_vec(), x, if b.fine(p.sample) { 16 } else { 8 })
            }).collect::<Vec<_>>();
            let loops: Vec<(Vec<f32>, Vec<f32>, u32)> = match &song {
                crate::Song::Pt(s) => s.sounds().zip(s.loops()).filter(|(_, l)| l.1 > LONG).filter_map(|(x, l)| {
                    let part = |(start, len): (usize, usize)| s.memory.get(start..start + len).map(|m| m.iter().map(|v| f32::from(*v) / 128.0).collect::<Vec<_>>());
                    Some((part(l)?, part(x)?, 8))
                }).collect(),
                crate::Song::Xm(s) => bank(&**s),
                crate::Song::It(s) => bank(&**s),
                crate::Song::S3m(s) => bank(&**s),
                _ => continue,
            };
            for (l, x, bits) in loops {
                if !seen.insert(l.iter().map(|v| v.to_bits()).collect::<Vec<_>>()) || l.iter().all(|v| *v == 0.0) {
                    continue;
                }
                let usual = (l.windows(3).map(|w| (w[0] - 2.0 * w[1] + w[2]).powi(2)).sum::<f32>() / l.len() as f32).sqrt() + 1.6 / (1u32 << bits) as f32;
                counts[0] += 1;
                let was = step(&l, &l, usual);
                if was < CLICK {
                    continue;
                }
                counts[1] += 1;
                let begin = x.windows(l.len()).position(|w| w == l);
                let Some((_, y)) = mend(&x, &l, bits) else {
                    counts[2] += 1;
                    println!("STILL {was:5.1} {} long {} begins {begin:?} {}", if goes_on(&l) { "tone" } else { "struck" }, l.len(), f.file_name().unwrap().to_string_lossy());
                    continue;
                };
                if y[y.len() - 25] == l[l.len() - 25] {
                    counts[3] += 1;
                    println!("NEW {was:5.1} now {:4.1} long {} begins {begin:?} {}", step(&y, &y, usual), l.len(), f.file_name().unwrap().to_string_lossy());
                }
            }
        }
        println!("{} long loops, {} click, {} still do, {} are mended by what is new", counts[0], counts[1], counts[2], counts[3]);
    }

    #[test]
    fn restoring_keeps_the_sample_and_lowers_the_noise() {
        // A decaying tone, once clean and once rounded to 8 bits.
        let clean: Vec<f32> = (0..8000).map(|i| (0.6 * (-(i as f64) / 1500.0).exp() * (i as f64 * 0.21).sin()) as f32).collect();
        let rough: Vec<f32> = clean.iter().map(|v| (v * 128.0).round() / 128.0).collect();
        let y = restore(&rough, None, Top::Drawn(More::default()));
        let error = |f: &dyn Fn(usize) -> f32| (600..7400).map(|i| f64::from(f(i) - clean[i]).powi(2)).sum::<f64>().sqrt();
        let (was, is) = (error(&|i| rough[i]), error(&|i| y.data[i * UP]));
        assert!(is < was * 0.75, "{was} {is}");
    }

    #[test]
    fn the_pitch_is_told_exactly() {
        for period in [9.37, 23.61, 50.2, 101.7, 203.4] {
            let x: Vec<f32> = (0..6000).map(|i| (1..5).map(|h| (0.2 / h as f64 * (i as f64 * TAU * h as f64 / period).sin()) as f32).sum()).collect();
            let cents = 1200.0 * (pitch(&x).unwrap() * period).log2();
            assert!(cents.abs() < 3.0, "{period}: {cents} cents");
        }
        assert!(pitch(&hiss(6000, 1.0)).is_none() && pitch(&[]).is_none() && pitch(&[0.0; 5000]).is_none());
    }

    /// The same every time.
    fn hiss(n: usize, loud: f32) -> Vec<f32> {
        let mut seed = 1u32;
        (0..n).map(|_| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed as i32 as f32) / i32::MAX as f32 * loud
        }).collect()
    }

    #[test]
    fn breath_stays_breath_in_the_new_treble() {
        const LONG: usize = 4096;
        for top in [Top::Heard(More::default()), Top::Drawn(More::default())] {
            // How far tones stand above what is between them, in dB, in the octave above the old top. A quarter of it at a time, or
            // it would say how steeply the treble falls.
            let stand = |breath: f32| {
                let noise = hiss(8000, breath);
                let x: Vec<f32> = (0..8000).map(|i| {
                    let tone: f64 = (1..=20).map(|h| (i as f64 * TAU * h as f64 / 40.0 + (h * h) as f64).sin() / h as f64).sum();
                    (((tone * 0.25) as f32 + noise[i]) * 127.0).round() / 128.0
                }).collect();
                let y = restore(&x, None, top).data;
                let mut a: Vec<(f64, f64)> = (0..LONG).map(|i| (f64::from(y[12_000 + i]) * (PI * i as f64 / LONG as f64).sin().powi(2), 0.0)).collect();
                fft(&mut a, false);
                let new: Vec<f64> = a[LONG / 8 + LONG / 64..LONG / 4].iter().map(|v| v.0 * v.0 + v.1 * v.1).collect();
                let stands = new.chunks_exact(new.len() / 4).map(|part| {
                    let mut part = part.to_vec();
                    part.sort_by(f64::total_cmp);
                    10.0 * (part[part.len() - 1] / part[part.len() / 2]).log10() / 4.0
                });
                (stands.sum::<f64>(), new.iter().sum::<f64>())
            };
            let ((clean, _), (breathy, loud)) = (stand(0.0), stand(0.15));
            println!("{top:?}: tones stand out by {clean:.1} dB, and by {breathy:.1} with breath");
            assert!(clean > 30.0 && breathy < 15.0 && loud > 1.0, "{top:?}: {clean} {breathy} {loud}");
        }
    }

    #[test]
    fn clean_is_as_open_as_the_old_players_and_in_tune() {
        const LONG: usize = 8192;
        const TURNS: f64 = 40.0;
        let noise = hiss(8000, 0.05);
        let x: Vec<f32> = (0..8000).map(|i| {
            let tone: f64 = (1..20).map(|h| (i as f64 * TAU * h as f64 / TURNS + (h * h) as f64).sin() / (h as f64).powf(0.7)).sum();
            (((tone * 0.2) as f32 + noise[i]) * 127.0).round() / 128.0
        }).collect();
        // Each frequency from the same place on; 0.5 is half the rate of the finer sample.
        let waves = |y: &[f32], up: usize| {
            let n = LONG / UP * up;
            let mut a: Vec<(f64, f64)> = (0..n).map(|i| (f64::from(y[3000 * up + i]) * (PI * i as f64 / n as f64).sin().powi(2) / up as f64, 0.0)).collect();
            fft(&mut a, false);
            a
        };
        let power = |y: &[f32]| waves(y, UP)[..LONG / 2].iter().map(|v| v.0 * v.0 + v.1 * v.1).collect::<Vec<f64>>();
        let sum = |p: &[f64], from: f64, to: f64| p[(from * LONG as f64) as usize..(to * LONG as f64) as usize].iter().sum::<f64>();
        // As the Amiga plays it, but without what it loses below the top. Four steps for each point lose hardly more than one long one.
        let held = power(&(0..x.len() * UP).map(|i| x[i / UP]).collect::<Vec<_>>());
        let drawn = power(&(0..(x.len() - 1) * UP).map(|i| x[i / UP] + (x[i / UP + 1] - x[i / UP]) * (i % UP) as f32 / UP as f32).collect::<Vec<_>>());
        for (top, old) in [(Top::Steps, held), (Top::Lines, drawn)] {
            let y = restore(&x, None, top).data;
            // The sample itself is still there, to the last bit of its hiss.
            let (was, is) = (waves(&x, 1), waves(&y, UP));
            let size = |a: &[(f64, f64)]| a.iter().map(|v| v.0 * v.0 + v.1 * v.1).sum::<f64>();
            let own = LONG / UP / 2 - 20;
            let far = 10.0 * (size(&was[..own].iter().zip(&is).map(|(a, b)| (a.0 - b.0, a.1 - b.1)).collect::<Vec<_>>()) / size(&was[..own])).log10();
            println!("{top:?}: {far:.1} dB of the sample itself was moved");
            assert!(far < -60.0, "{top:?}: {far}");
            let new = power(&y);
            for (from, to) in [(0.13, 0.17), (0.17, 0.21), (0.28, 0.36)] {
                let apart = 10.0 * (sum(&new, from, to) / sum(&old, from, to)).log10();
                println!("{top:?} {from}..{to}: {apart:.1} dB from the old one");
                assert!(apart.abs() < 5.0, "{top:?} {from}..{to}: {apart} dB");
            }
            // How much lies near an overtone, in the first octave above the old top.
            let near = |p: &[f64]| {
                let (mut on, mut all) = (0.0, 0.0);
                for (k, v) in p.iter().enumerate().take(LONG / 4).skip(LONG / 8 + LONG / 64) {
                    let h = k as f64 / LONG as f64 * TURNS * UP as f64;
                    all += v;
                    on += if (h - h.round()).abs() < 0.12 { *v } else { 0.0 };
                }
                on / all
            };
            assert!(near(&new) > 0.8, "{top:?}: {}", near(&new));
        }
    }

    /// Enhanced once guessed how strong the treble of a sample should be. Hi-hats lost their body in all the hiss they got, some
    /// sounds became duller than in Clean, and in songs for a PC every hit had a sharp edge.
    #[test]
    fn enhanced_keeps_the_balance_that_was_heard() {
        // One that is nearly all treble, as many hi-hats are, and one that is not.
        let white = hiss(8000, 0.4);
        let sharp: Vec<f32> = white.windows(3).map(|w| w[0] * 0.25 - w[1] * 0.5 + w[2] * 0.25).collect();
        let soft: Vec<f32> = white.windows(3).map(|w| w[0] * 0.25 + w[1] * 0.5 + w[2] * 0.25).collect();
        for x in [sharp, soft] {
            let x: Vec<f32> = x.iter().map(|v| (v * 127.0).round() / 128.0).collect();
            let bands = |top| {
                let y = restore(&x, None, top).data;
                let mut a: Vec<(f64, f64)> = y[4096..4096 + 16_384].iter().enumerate().map(|(i, v)| (f64::from(*v) * (PI * i as f64 / 16_384.0).sin().powi(2), 0.0)).collect();
                fft(&mut a, false);
                [(256, 1024), (1024, 2048), (2100, 4096), (4096, 8192)].map(|(lo, hi)| 10.0 * a[lo..hi].iter().map(|v| v.0 * v.0 + v.1 * v.1).sum::<f64>().log10())
            };
            for (clean, enhanced) in [(Top::Steps, Top::Heard(More::default())), (Top::Lines, Top::Drawn(More::default()))] {
                let (clean, enhanced) = (bands(clean), bands(enhanced));
                println!("{clean:.1?} in Clean, {enhanced:.1?} in Enhanced");
                assert!(clean.iter().zip(&enhanced).all(|(a, b)| (a - b).abs() < 1.0), "{clean:?} {enhanced:?}");
            }
        }
    }

    #[test]
    fn hits_begin_and_end_in_the_new_treble_as_they_did() {
        // Two hits of hiss, 40 points long, over a soft tone.
        let noise = hiss(6000, 0.8);
        let x: Vec<f32> = (0..6000).map(|i| (i as f32 * 0.3).sin() * 0.05 + if (2000..2040).contains(&i) || (4000..4040).contains(&i) { noise[i] } else { 0.0 }).map(|v| (v * 128.0).round() / 128.0).collect();
        for top in [Top::Steps, Top::Lines, Top::Heard(More::default()), Top::Drawn(More::default())] {
            let y = restore(&x, None, top).data;
            // What there is above the old top, in the 32 points from here.
            let above = |from: usize| {
                let mut a: Vec<(f64, f64)> = y[from * UP..][..32 * UP].iter().enumerate().map(|(i, &v)| (f64::from(v) * (PI * (i as f64 + 0.5) / (32 * UP) as f64).sin().powi(2), 0.0)).collect();
                fft(&mut a, false);
                10.0 * (a[20..64].iter().map(|v| v.0 * v.0 + v.1 * v.1).sum::<f64>() + 1e-12).log10()
            };
            for hit in [2000, 4000] {
                let [before, during, after] = [hit - 44, hit + 4, hit + 52].map(above);
                println!("{top:?}: {:.0} dB before the hit and {:.0} after it", before - during, after - during);
                assert!(before < during - 30.0 && after < during - 30.0, "{top:?}: {before:.0} {during:.0} {after:.0}");
            }
        }
    }

    #[test]
    fn a_sine_grows_no_treble_and_odd_samples_do_no_harm() {
        let x: Vec<f32> = (0..8000).map(|i| ((0.8 * (i as f64 * TAU / 50.0).sin() * 128.0).round() / 128.0) as f32).collect();
        // The Amiga itself puts -29 dB there, out of tune.
        for (top, most) in [(Top::Heard(More::default()), -29.0), (Top::Drawn(More::default()), -50.0)] {
            let y = restore(&x, None, top).data;
            let mut a: Vec<(f64, f64)> = (0..4096).map(|i| (f64::from(y[12_000 + i]) * (PI * i as f64 / 4096.0).sin().powi(2), 0.0)).collect();
            fft(&mut a, false);
            let power = |from: usize, to: usize| a[from..to].iter().map(|v| v.0 * v.0 + v.1 * v.1).sum::<f64>();
            let new = 10.0 * (power(540, 2048) / power(0, 512)).log10();
            assert!(new < most, "{top:?}: {new}");
        }
        for x in [vec![], vec![0.5], vec![1.0, -1.0], vec![1.0; 5], vec![-1.0; 3000], (0..3000).map(|i| if i % 2 == 0 { 1.0 } else { -1.0 }).collect()] {
            for (bits, up, top) in [(8, 4, Top::Heard(More::default())), (16, 2, Top::Drawn(More::default())), (8, 4, Top::Steps), (16, 2, Top::Lines)] {
                for l in [None, Some(&x[..])] {
                    let y = restore_with(&x, l, Care { bits, up, top, rate: 11_000.0 });
                    let most = y.data.iter().fold(0.0f32, |m, v| m.max(v.abs()));
                    assert!(y.first == x.len() * up && most < 4.0, "{} points, loop {}, {bits} bits, {top:?}: {most}", x.len(), l.is_some());
                }
            }
        }
    }

    #[test]
    fn loops_meet_without_a_click() {
        let x: Vec<f32> = (0..2000).map(|i| (0.7 * (i as f64 * TAU / 50.0).sin()) as f32).collect();
        let y = restore(&x, Some(&x[..100]), Top::Drawn(More::default()));
        let l = y.looped.unwrap();
        let (last, first) = (l.data[l.start + l.len - 1], l.data[l.start]);
        assert!((last - first).abs() < 0.05, "{last} {first}");
    }

    #[test]
    fn the_one_in_the_middle_is_found_however_they_stand() {
        // Some of them are alike.
        let x: Vec<f64> = (0..=HALF as u32).map(|i| f64::from(i.wrapping_mul(2_654_435_761) >> 26)).collect();
        for (k, middle) in middles(&x).enumerate() {
            let mut near = x[k.saturating_sub(VALLEY).min(HALF - 3)..(k + VALLEY + 1).min(HALF - 2)].to_vec();
            near.sort_unstable_by(f64::total_cmp);
            assert_eq!(middle, near[near.len() / 2], "{k}");
        }
        assert_eq!(middles(&x).count(), HALF + 1);
    }
}
