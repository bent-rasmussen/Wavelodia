//! Hiss in recordings that go round.
//!
//! Many strings and choirs of the nineties were sampled with the noise of the synthesizer and the sampler in them. A loop
//! says the same second of it again and again, and that is easier to hear than hiss that never repeats itself. But a loop
//! has no end, so it can be looked at for as long as it takes to tell tones from what lies between them.
//!
//! What does not stand out above its neighbours is turned down, never taken away, and only where there are clear tones
//! to be found: a loop of a drum or of the wind is all hiss, and is left alone. Many voices a little out of tune do not stand
//! out either. But the hiss of a recording is about as strong everywhere, and they are not: so nothing counts as hiss that is
//! stronger than where there is least of it. And what goes as hiss comes back as tone, so that the sound stays as bright.
//!
//! Or it is as strong as it was, but new: then the loop becomes many times as long, with hiss of the same colour that does not come
//! round with it.
use super::dsp::fft;
use std::collections::VecDeque;
use std::f64::consts::TAU;

type Wave = Vec<(f64, f64)>;

/// Neighbours on each side among which the level of the hiss is looked for, and over which it is evened out.
const AROUND: usize = 24;
const EVEN: usize = 16;
/// Moments before and after that are judged together, or what is left of the hiss would twinkle.
const CALM: usize = 2;
/// How much more is taken than the usual level of the hiss, since it goes up and down.
const OVER: f64 = 2.0;
/// Moments that are enough to know a loop by, however long it is.
const MOMENTS: usize = 300;
/// How far the hiss is turned down at most, in dB, and how much any part of the sound may lose with all that is in it:
/// where there is little else than hiss, it is the treble of the sound.
const MOST: f64 = 12.0;
const LOSS: f64 = 4.0;
/// How much stronger the tones may get for it, in dB. So none of it is more than 1 dB softer than it was.
const BACK: f64 = 3.0;
/// Where there is least of it: this part of all frequencies has less, and they are looked at between these two parts of the highest.
/// At the very bottom is the rest of a tone, and at the very top a filter may have taken it.
const LEAST: f64 = 0.1;
const LOOKED: [f64; 2] = [0.06, 0.85];
/// It goes up and down by about so much, as a factor.
const ROUGH: f64 = 1.26;

/// Hiss is as strong in one part of a turn of the tone as in any other, and the treble of a pulse comes in strokes, one or two in each
/// turn. However dense its overtones lie, that tells it from hiss: the mean square of its power against the square of its mean power is
/// 2 for hiss, 1.7 to 2.2 as it is measured here, and 2.7 to 11 for basses and pads with an edge. Up to the first number it is hiss,
/// and from the second on it is not.
const STROKES: [f64; 2] = [2.25, 2.6];
/// Octaves from the top of the sample that are looked at, and so many moments of each. What was made finer has empty ones above those.
const OCTAVES: usize = 4;
const LOOKS: usize = 40;

/// The same for hiss that is put back again.
const DEEP: f64 = 24.0;
/// Hiss that is new comes round again after this many seconds at the least, if the loop does not get longer than that.
const FRESH: f64 = 5.0;
const LONGEST: usize = 240_000;

/// How many times a loop of so many points goes round before new hiss does. `rate` is points per second.
fn times(len: usize, rate: f64) -> usize {
    ((FRESH * rate.clamp(4000.0, 60_000.0)) as usize).min(LONGEST).div_ceil(len).max(2)
}

/// What is known about the hiss of a loop.
#[derive(Debug, Clone)]
pub struct Hiss {
    /// How strong it is at each frequency, with the breath of a flute, but without what comes in strokes as the tone does.
    level: Vec<f64>,
    /// All of that against all the rest, in dB.
    anew: f64,
    /// The same with all that is as dense as hiss.
    pub against: f64,
    /// How strong the hiss of the recording is, which is as strong everywhere.
    even: Vec<f64>,
    /// How much of the power around there goes if nothing is left of it.
    share: Vec<f64>,
    /// And all of it against all the rest, in dB.
    below: f64,
    /// How unsteady it is: 0 dB for hiss that is always there, more for what comes and goes.
    pub unsteady: f64,
}

/// How many points are looked at together: about a fifth of a second at the usual rates.
fn size(up: usize) -> usize {
    8192 / up.clamp(1, 4)
}

fn window(n: usize) -> Vec<f64> {
    // Used twice, and four of those on top of each other add up to 2.
    (0..n).map(|i| (0.5 - 0.5 * (TAU * i as f64 / n as f64).cos()).sqrt()).collect()
}

fn look(at: impl Fn(usize) -> f32, window: &[f64]) -> Wave {
    let mut a: Wave = window.iter().enumerate().map(|(i, w)| (f64::from(at(i)) * w, 0.0)).collect();
    fft(&mut a, false);
    a.truncate(window.len() / 2 + 1);
    a
}

fn power(v: &(f64, f64)) -> f64 {
    v.0 * v.0 + v.1 * v.1
}

fn median(mut x: Vec<f64>, part: f64) -> f64 {
    let at = ((x.len() - 1) as f64 * part) as usize;
    *x.select_nth_unstable_by(at, f64::total_cmp).1
}

/// Listens to a loop. `up` is how much finer it is going to be, which tells how fast it is played; `None` if it is too short.
pub fn listen(l: &[f32], up: usize) -> Option<Hiss> {
    listen_by(l, size(up), OCTAVES)
}

/// The same for a loop that is `up` times finer already.
pub fn listen_finely(l: &[f32], up: usize) -> Option<Hiss> {
    listen_by(l, size(up) * up, OCTAVES + up.max(1).ilog2() as usize)
}

fn listen_by(l: &[f32], n: usize, octaves: usize) -> Option<Hiss> {
    if l.len() < n {
        return None;
    }
    let window = window(n);
    let moments = l.len().div_ceil(n / 4).min(MOMENTS);
    // A sample that lies beside nought has no tone there.
    let beside = l.iter().sum::<f32>() / l.len() as f32;
    let seen = |f: usize| look(|i| l[(f * l.len() / moments + i) % l.len()] - beside, &window);
    let frames: Vec<Vec<f64>> = (0..moments).map(|f| seen(f).iter().map(power).collect()).collect();
    // The usual strength of each frequency, and what is usual among its neighbours.
    let usual: Vec<f64> = (0..=n / 2).map(|k| median(frames.iter().map(|f| f[k]).collect(), 0.5)).collect();
    let near = |x: &[f64], k: usize, by: usize| x[k.saturating_sub(by)..(k + by + 1).min(x.len())].to_vec();
    let floor: Vec<f64> = (0..=n / 2).map(|k| (median(near(&usual, k, AROUND), 0.4) + 1e-12).ln()).collect();
    let level: Vec<f64> = (0..=n / 2).map(|k| {
        let near = near(&floor, k, EVEN);
        (near.iter().sum::<f64>() / near.len() as f64).exp()
    }).collect();
    let mean: Vec<f64> = (0..=n / 2).map(|k| frames.iter().map(|f| f[k]).sum::<f64>() / frames.len() as f64).collect();
    let least = ROUGH * median(level[(LOOKED[0] * n as f64 / 2.0) as usize..(LOOKED[1] * n as f64 / 2.0) as usize].to_vec(), LEAST);
    let even = level.iter().map(|l| l.min(least));
    // The average of hiss is 1.44 times what lies in the middle of it.
    let against = |level: &[f64]| {
        let hiss: f64 = level.iter().zip(&mean).map(|(l, m)| (1.44 * l).min(*m)).sum();
        10.0 * ((hiss + 1e-12) / (mean.iter().sum::<f64>() - hiss + 1e-12)).log10()
    };
    let same = same_all_the_time(&level, &window, octaves, (0..moments).step_by(moments.div_ceil(LOOKS)).map(seen));
    let even: Vec<f64> = even.zip(&same).map(|(l, s)| l * s).collect();
    let steady: Vec<f64> = level.iter().zip(&same).map(|(l, s)| l * s).collect();
    let (anew, against, below) = (against(&steady), against(&level), against(&even));
    // How much it changes, where there is no tone. A click where the loop is joined does not count.
    let inside = (0..moments).take_while(|f| f * l.len() / moments + n <= l.len()).count();
    let frames = &frames[..if inside < 4 { moments } else { inside }];
    let (mut now, mut all) = (0.0, 0.0);
    for k in (2..n / 2).filter(|&k| usual[k] < 2.0 * level[k]) {
        now += frames.iter().map(|f| f[k]).sum::<f64>() / frames.len() as f64;
        all += 1.44 * median(frames.iter().map(|f| f[k]).collect(), 0.5);
    }
    let unsteady = 10.0 * ((now + 1e-12) / (all + 1e-12)).log10();
    // A tone to each side, for what goes in one place is not made up for by what stays far from it.
    let sums = |x: &mut dyn Iterator<Item = f64>| x.fold(vec![0.0], |mut s, v| {
        s.push(s[s.len() - 1] + v);
        s
    });
    let (noise, whole) = (sums(&mut even.iter().zip(&mean).map(|(l, m)| (OVER * l).min(*m))), sums(&mut mean.iter().copied()));
    let share = (0..=n / 2).map(|k| {
        let (a, b) = ((k * 16 / 17).min(k.saturating_sub(AROUND / 2)), (k * 17 / 16).max(k + AROUND / 2).min(n / 2) + 1);
        ((noise[b] - noise[a]) / (whole[b] - whole[a] + 1e-12)).clamp(0.0, 1.0)
    }).collect();
    Some(Hiss { level: steady, anew, against, even, share, below, unsteady })
}

/// How much of what would go as hiss is as strong all the time, 0..=1 for each frequency. The rest comes in strokes.
fn same_all_the_time(level: &[f64], window: &[f64], octaves: usize, moments: impl Iterator<Item = Wave>) -> Vec<f64> {
    let n = window.len();
    // From the top down, as long as a stroke is many times shorter than what is looked at.
    let bands: Vec<(usize, usize)> = (0..octaves).map(|o| ((n / 2) >> (o + 1), (n / 2) >> o)).filter(|b| b.0 >= 32).collect();
    let mut told = vec![Vec::new(); bands.len()];
    for a in moments {
        for (&(from, to), told) in bands.iter().zip(&mut told) {
            let mut band: Wave = vec![(0.0, 0.0); n];
            for k in from..to {
                let goes = (OVER * level[k] / (power(&a[k]) + 1e-12)).min(1.0).sqrt();
                band[k] = (a[k].0 * goes, a[k].1 * goes);
            }
            // With nothing on the other side its size is how strong it is from point to point.
            fft(&mut band, true);
            let (mut mean, mut square) = (1e-12, 0.0);
            for (v, w) in band.iter().zip(window).take(3 * n / 4).skip(n / 4) {
                let p = power(v) / (w * w);
                mean += p;
                square += p * p;
            }
            told.push(square * (n / 2) as f64 / (mean * mean));
        }
    }
    let same: Vec<f64> = told.into_iter().map(|t| if t.is_empty() { 1.0 } else { 1.0 - f64::from(super::dsp::smoothstep(STROKES[0] as f32, STROKES[1] as f32, median(t, 0.5) as f32)) }).collect();
    (0..level.len()).map(|k| {
        // From the middle of one octave to that of the next.
        let at = ((n / 2) as f64 / k.max(1) as f64).log2() - 0.5;
        let of = |o: f64| same.get(o as usize).copied().unwrap_or(if o < 0.0 { same.first().copied().unwrap_or(1.0) } else { 1.0 });
        let o = at.floor();
        if at <= 0.0 { of(0.0) } else { of(o) + (of(o + 1.0) - of(o)) * (at - o) }
    }).collect()
}

impl Hiss {
    /// How much to do about it, from nothing to all. Hiss that is almost as strong as the tones belongs to the sound, and
    /// so does what comes and goes; what is far below them nobody hears.
    fn care(&self) -> f64 {
        let between = |x: f64, none: f64, all: f64| ((x - none) / (all - none)).clamp(0.0, 1.0);
        between(self.against, -12.0, -16.0) * between(self.below, -12.0, -16.0) * between(self.unsteady, 4.0, 2.0) * between(self.below, -34.0, -30.0)
    }

    pub fn bothers(&self) -> bool {
        self.care() > 0.05
    }

    /// Whether it can be made new: it is always there, and somebody could hear it. How much tone there is does not matter, for as
    /// much is put back as is taken.
    pub fn comes_round(&self) -> bool {
        self.unsteady < 3.0 && self.anew > -34.0
    }

    /// `x`, which goes on into `l` for ever, and `l`, with less of it. Both stay as long as they were.
    pub fn less(&self, x: &[f32], l: &[f32]) -> (Vec<f32>, Vec<f32>) {
        let power_of = |db: f64| 10f64.powf(-db * self.care() / 10.0);
        let least: Vec<f64> = self.share.iter().map(|s| power_of(MOST).max((power_of(LOSS) - 1.0 + s) / (s + 1e-12))).collect();
        let back: Vec<f64> = self.share.iter().zip(&least).map(|(s, least)| (1.0 / (1.0 - s * (1.0 - least))).min(10f64.powf(BACK / 10.0))).collect();
        self.down(x, l, &self.even, &least, &back)
    }

    /// `x`, which goes on into `l` for ever, and what it can go on into instead: many times the same, with hiss that is as strong as
    /// before and never the same. `x` gets longer by one time around, in which one turns into the other. `rate` is points per second.
    pub fn renew(&self, x: &[f32], l: &[f32], rate: f64) -> (Vec<f32>, Vec<f32>) {
        let (_, tones) = self.without(&[], l);
        let new: Vec<f32> = self.anew(l, &tones, times(l.len(), rate)).iter().enumerate().map(|(i, h)| tones[i % l.len()] + h).collect();
        let seam = (self.level.len() - 1) / 2;
        let mut first = x.to_vec();
        first.extend(l.iter().zip(&new).enumerate().map(|(i, (old, new))| old + (new - old) * ((i as f32 + 0.5) / seam as f32).min(1.0)));
        (first, [&new[l.len()..], &new[..l.len()]].concat())
    }

    /// For whoever lays the new hiss over the loop himself, see `beside`: `x` and `l` with next to no hiss in the loop. In `x` the old one
    /// fades out before that, over as many points as the last number says.
    pub fn apart(&self, x: &[f32], l: &[f32]) -> (Vec<f32>, Vec<f32>, usize) {
        let fades = ((self.level.len() - 1) / 2).min(x.len());
        let (before, end) = x.split_at(x.len() - fades);
        // With enough before that to know what is hiss there.
        let known = &x[x.len().saturating_sub(8 * fades)..];
        let (tones, round) = self.without(known, l);
        let mut first = before.to_vec();
        first.extend(end.iter().zip(&tones[known.len() - fades..]).enumerate().map(|(i, (was, is))| {
            is + (was - is) * ((i as f32 + 0.5) / fades as f32 * std::f32::consts::FRAC_PI_2).cos()
        }));
        (first, round, fades)
    }

    /// The new hiss for that, from where `l` begins, which is `up` times finer than the sample and became `round`. Above the top of the
    /// sample whoever plays it has made up overtones of his own, as strong as all that was there, and hiss on top of them would be
    /// twice the treble. So there only what is left goes to the hiss. `plays` is how strong he is between two frequencies, in turns a point.
    pub fn beside(&self, l: &[f32], round: &[f32], up: usize, rate: f64, plays: impl Fn(f64, f64) -> f64) -> Vec<f32> {
        /// From this part of what the sample can have on, and how far to each side both are counted, in octaves.
        const TOP: f64 = 0.75;
        const WIDE: f64 = 0.25;
        let n = 2 * (self.level.len() - 1);
        let top = (TOP * n as f64 / 2.0 / up as f64) as usize;
        let wide = WIDE.exp2();
        self.anew_within(l, round, times(l.len() / up, rate), |was, k| {
            if k <= top { return f64::MAX }
            let (from, to) = ((k as f64 / wide) as usize, ((k as f64 * wide) as usize + 1).min(was.len()));
            let of = |k: usize| k as f64 / n as f64;
            // As `look` sees it, a tone of this power is so strong in all its frequencies together.
            let his = plays(of(from), of(to)) * (n * n) as f64 / 4.0;
            ((was[from..to].iter().sum::<f64>() - his) / (to - from) as f64).max(0.0)
        })
    }

    /// Next to nothing is left of it before it is made new.
    fn without(&self, x: &[f32], l: &[f32]) -> (Vec<f32>, Vec<f32>) {
        let all = |v: f64| vec![v; self.level.len()];
        self.down(x, l, &self.level, &all(10f64.powf(-DEEP / 10.0)), &all(1.0))
    }

    /// New hiss that goes round once while `l` does so many times, as strong as what is missing in `tones`.
    fn anew(&self, l: &[f32], tones: &[f32], times: usize) -> Vec<f32> {
        self.anew_within(l, tones, times, |_, _| f64::MAX)
    }

    /// The same, but never stronger than `most` of how strong `l` is at all frequencies and the number of one of them.
    fn anew_within(&self, l: &[f32], tones: &[f32], times: usize, most: impl Fn(&[f64], usize) -> f64) -> Vec<f32> {
        let n = 2 * (self.level.len() - 1);
        let (window, moments) = (window(n), l.len().div_ceil(n / 4).min(MOMENTS));
        let mean = |x: &[f32]| (0..moments).fold(vec![0.0; n / 2 + 1], |mut sum: Vec<f64>, f| {
            sum.iter_mut().zip(look(|i| x[(f * x.len() / moments + i) % x.len()], &window)).for_each(|(s, v)| *s += power(&v) / moments as f64);
            sum
        });
        let was = mean(l);
        let gone: Vec<f64> = was.iter().zip(mean(tones)).map(|(was, is)| was - is).collect();
        // Hiss is as strong between two frequencies as at them, so a single one says little. And what was taken beside a tone is not all
        // hiss: the mean of that is 1.44 times what lies in the middle of it.
        let near = |k: usize| &gone[k.saturating_sub(4)..(k + 5).min(gone.len())];
        let hiss: Vec<f64> = self.level.iter().enumerate().map(|(k, level)| (near(k).iter().sum::<f64>() / near(k).len() as f64).clamp(0.0, 1.44 * level).min(most(&was, k))).collect();
        // Its end turns into what came before its beginning.
        let (seam, len) = (n / 4, l.len() * times);
        let fresh = coloured(&hiss, len + seam, l.len() as u32);
        (0..len).map(|i| match i.checked_sub(len - seam) {
            None => fresh[i + seam],
            Some(k) => {
                let turn = (k as f32 + 0.5) / seam as f32 * std::f32::consts::FRAC_PI_2;
                fresh[i + seam] * turn.cos() + fresh[k] * turn.sin()
            }
        }).collect()
    }

    /// The same with what is as weak as `level` turned down to `least` of its power, and then all of it up by `back`.
    fn down(&self, x: &[f32], l: &[f32], level: &[f64], least: &[f64], back: &[f64]) -> (Vec<f32>, Vec<f32>) {
        let n = 2 * (level.len() - 1);
        let (hop, window) = (n / 4, window(n));
        // The loop is taken from where it has forgotten what came before it.
        let start = x.len() + (2 * n).div_ceil(l.len()) * l.len();
        let whole = start + l.len();
        let at = |i: usize| match i.checked_sub(n) {
            None => 0.0,
            Some(i) if i < x.len() => x[i],
            Some(i) => l[(i - x.len()) % l.len()],
        };
        let count = (whole + n).div_ceil(hop);
        let mut near: VecDeque<Wave> = (0..CALM.min(count)).map(|f| look(|i| at(f * hop + i), &window)).collect();
        let mut out = vec![0.0f64; whole + 3 * n];
        for f in 0..count {
            if f + CALM < count {
                near.push_back(look(|i| at((f + CALM) * hop + i), &window));
            }
            if f > CALM {
                near.pop_front();
            }
            let mut a: Wave = near[f.min(CALM)].iter().enumerate().map(|(k, v)| {
                let now = near.iter().map(|f| power(&f[k])).sum::<f64>() / near.len() as f64;
                let gain = ((1.0 - OVER * level[k] / (now + 1e-12)).max(least[k]) * back[k]).sqrt();
                (v.0 * gain, v.1 * gain)
            }).collect();
            a.resize(n, (0.0, 0.0));
            for k in 1..n / 2 {
                a[n - k] = (a[k].0, -a[k].1);
            }
            fft(&mut a, true);
            for (i, (v, w)) in a.iter().zip(&window).enumerate() {
                out[f * hop + i] += v.0 * w / (2 * n) as f64;
            }
        }
        let mut out: Vec<f32> = out[n..n + whole].iter().map(|&v| v as f32).collect();
        let mut round = out[start..].to_vec();
        // The end runs into what came before the beginning.
        let seam = hop.min(l.len() / 2);
        for (i, before) in out[start - seam..start].iter().enumerate() {
            let v = &mut round[l.len() - seam + i];
            *v += (before - *v) * (i as f32 + 0.5) / seam as f32;
        }
        // The first time around it is a little different. Its end becomes that of all others, if it is the same.
        if x.ends_with(&l[l.len() - seam..]) {
            for i in 0..seam {
                out[x.len() - seam + i] += (out[start - seam + i] - out[x.len() - seam + i]) * (i as f32 + 0.5) / seam as f32;
            }
        }
        out.truncate(x.len());
        (out, round)
    }
}

/// So many points of hiss that has this power at each frequency, as `look` sees it.
fn coloured(power: &[f64], len: usize, seed: u32) -> Vec<f32> {
    let n = 2 * (power.len() - 1);
    let (hop, window) = (n / 4, window(n));
    let strong: Vec<f64> = power.iter().map(|p| (p * 0.5).sqrt()).collect();
    let mut s = u64::from(seed) | 1 << 40;
    let mut chance = move || {
        s = s.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((s >> 11) as f64 + 0.5) / (1u64 << 53) as f64
    };
    let mut out = vec![0.0f64; len + 2 * n];
    for f in 0..(len + n).div_ceil(hop) {
        let mut a: Wave = vec![(0.0, 0.0); n];
        for k in 1..n / 2 {
            let (far, turn) = ((-2.0 * chance().ln()).sqrt(), TAU * chance());
            a[k] = (strong[k] * far * turn.cos(), strong[k] * far * turn.sin());
            a[n - k] = (a[k].0, -a[k].1);
        }
        fft(&mut a, true);
        for (i, (v, w)) in a.iter().zip(&window).enumerate() {
            out[f * hop + i] += v.0 * w / n as f64;
        }
    }
    out[n..n + len].iter().map(|v| *v as f32).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEN: usize = 12_000;

    /// White noise in -1..1, the same every time.
    fn noise(seed: u32) -> impl FnMut() -> f32 {
        let mut s = seed;
        move || {
            s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            s as i32 as f32 / i32::MAX as f32
        }
    }

    /// Three notes with overtones, each a whole number of cycles in the loop.
    fn chord() -> Vec<f32> {
        let tones = [220, 277, 331].into_iter().flat_map(|f| (1..12).map(move |h| (f * h, 0.12 / h as f64)));
        let tones: Vec<(usize, f64)> = tones.collect();
        (0..LEN).map(|i| tones.iter().map(|&(f, a)| a * (TAU * (f * i % LEN) as f64 / LEN as f64 + f as f64).sin()).sum::<f64>() as f32).collect()
    }

    fn power(x: impl Iterator<Item = f32>) -> f64 {
        x.map(|v| f64::from(v).powi(2)).sum::<f64>()
    }

    fn with_hiss(x: &[f32], below: f64) -> Vec<f32> {
        let mut n = noise(7);
        let k = (power(x.iter().copied()) / x.len() as f64 * 3.0 * 10f64.powf(-below / 10.0)).sqrt() as f32;
        x.iter().map(|v| v + k * n()).collect()
    }

    fn apart(a: &[f32], b: &[f32]) -> f64 {
        10.0 * (power(b.iter().copied()) / power(a.iter().zip(b).map(|(a, b)| a - b))).log10()
    }

    /// A loop of 1.3 seconds once said the same hiss again and again. New hiss has the same strength in every octave, and the tones
    /// are what they were.
    #[test]
    fn new_hiss_is_as_strong_and_does_not_come_round() {
        let clean = chord();
        // Among clear tones, nearly as strong as they are, and nothing but hiss.
        for (tones, below) in [(1.0f32, 24.0), (1.0, 10.0), (0.0, 0.0)] {
            let hiss = with_hiss(&clean, below).iter().zip(&clean).map(|(a, b)| a - b).collect::<Vec<_>>();
            let l: Vec<f32> = clean.iter().zip(&hiss).map(|(c, h)| c * tones + h).collect();
            let h = listen(&l, 4).unwrap();
            assert!(h.comes_round(), "{h:?}");
            let (first, round) = h.renew(&l, &l, 8000.0);
            assert_eq!((first.len(), round.len() % LEN, &first[..LEN]), (2 * LEN, 0, &l[..]));
            assert!(round.len() >= 4 * LEN, "{}", round.len());
            // What two times around have in common once the tones are gone.
            let without = |k: usize| round[k * LEN..][..LEN].iter().zip(&clean).map(|(v, c)| v - c * tones).collect::<Vec<_>>();
            let (a, b) = (without(0), without(1));
            let common = a.iter().zip(&b).map(|(a, b)| f64::from(a * b)).sum::<f64>() / (power(a.iter().copied()) * power(b.iter().copied())).sqrt();
            assert!(common < 0.25, "{below}: {common}");
            // As strong as it was in each octave, and the hiss by itself as well, but for what is close to a tone.
            let bands = |x: &[f32]| {
                let mut w = look(|i| x[i % x.len()], &window(16_384)).iter().map(power_).collect::<Vec<_>>();
                w[0] = 0.0;
                [200, 400, 800, 1600, 3200].map(|k| 10.0 * w[k..2 * k].iter().sum::<f64>().log10())
            };
            // One time around is stronger or weaker than another by chance, as hiss is.
            let often = |x: &dyn Fn(usize) -> Vec<f32>| (0..4).map(|k| bands(&x(k))).fold([0.0; 5], |s, b| std::array::from_fn(|i| s[i] + b[i] / 4.0));
            for (now, was, most) in [(often(&|k| round[k * LEN..][..LEN].to_vec()), bands(&l), 0.8), (often(&without), bands(&hiss), 3.0)] {
                assert!(now.iter().zip(was).all(|(a, b)| (a - b).abs() < most), "{below}: {now:.1?} {was:.1?}");
            }
            // And nowhere does it jump, neither where it begins nor where it is joined.
            let all: Vec<f32> = first.iter().chain(&round).chain(&round[..100]).copied().collect();
            let steps = |x: &[f32]| x.windows(3).map(|w| (w[0] - 2.0 * w[1] + w[2]).abs()).fold(0.0, f32::max);
            assert!(steps(&all) < 1.5 * steps(&l), "{below}: {} {}", steps(&all), steps(&l));
        }
    }

    fn power_(v: &(f64, f64)) -> f64 {
        super::power(v)
    }

    #[test]
    fn tones_come_out_of_the_hiss_as_they_went_in() {
        let clean = chord();
        for (below, better) in [(18.0, 3.5), (24.0, 3.5)] {
            let l = with_hiss(&clean, below);
            let h = listen(&l, 4).unwrap();
            assert!(h.bothers() && (h.against + below).abs() < 2.0 && h.unsteady.abs() < 1.0, "{h:?}");
            let (first, round) = h.less(&l, &l);
            assert_eq!((first.len(), round.len()), (LEN, LEN));
            // What lies between the tones, each of which is at one frequency of the whole loop. Above them is nothing but hiss, and that stays.
            let between = |x: &[f32]| {
                let hiss = (1..331 * 11).filter(|k| ![220, 277, 331].iter().any(|f| k % f == 0 && k / f < 12)).map(|k| {
                    // One frequency at a time (Goertzel), for the length is no power of two.
                    let turn = 2.0 * (TAU * k as f64 / LEN as f64).cos();
                    let (a, b) = x.iter().fold((0.0, 0.0), |(a, b), &v| (f64::from(v) + turn * a - b, a));
                    a * a + b * b - turn * a * b
                });
                10.0 * hiss.sum::<f64>().log10()
            };
            let less = between(&l) - between(&round);
            println!("{below} below: {less:.1} dB less between the tones, {:.1} dB from the clean one", apart(&round, &clean));
            assert!(less > better && apart(&round, &clean) > below + 2.0, "{below}: {less}");
            // Each tone by itself, against what it was. It may be stronger, for it takes the place of the hiss around it.
            for f in [220, 277, 331, 4 * 220, 5 * 331] {
                let strength = |x: &[f32]| {
                    let (a, b) = x.iter().enumerate().fold((0.0, 0.0), |(a, b), (i, &v)| {
                        let (s, c) = (TAU * (f * i % LEN) as f64 / LEN as f64).sin_cos();
                        (a + f64::from(v) * s, b + f64::from(v) * c)
                    });
                    20.0 * a.hypot(b).log10()
                };
                let off = strength(&round) - strength(&l);
                println!("{f}: {off:.2} dB");
                assert!((-0.3..3.1).contains(&off), "{f}: {off} dB");
            }
            // From the first time around into the next, and from there into itself, as smoothly as anywhere else.
            let steps = |x: &[f32]| x.windows(3).map(|w| (w[0] - 2.0 * w[1] + w[2]).abs()).fold(0.0, f32::max);
            for ends in [&first, &round] {
                let around: Vec<f32> = ends[LEN - 4..].iter().chain(&round[..4]).copied().collect();
                assert!(steps(&around) < 1.1 * steps(&round));
            }
        }
    }

    #[test]
    fn what_is_no_hiss_or_nothing_but_hiss_is_left_alone() {
        let mut n = noise(3);
        let wind: Vec<f32> = (0..LEN).map(|_| 0.3 * n()).collect();
        let beside = wind.iter().map(|v| 0.2 * v + 0.5).collect();
        // Four strokes on a drum, with a tone below them.
        let drums: Vec<f32> = (0..LEN).map(|i| (-((i % 3000) as f32) / 300.0).exp() * n() * 0.5 + 0.3 * (TAU as f32 * (i % 120) as f32 / 120.0).sin()).collect();
        for (name, l) in [("chord", chord()), ("wind", wind), ("wind beside nought", beside), ("drums", drums), ("silence", vec![0.0; LEN])] {
            let h = listen(&l, 4).unwrap();
            assert!(!h.bothers(), "{name}: {} dB, {} dB unsteady", h.against, h.unsteady);
        }
        assert!(listen(&chord()[..2000], 4).is_none());
    }

    /// How much stronger each octave of `b` is than in `a`, in dB, from a 64th of the highest frequency up.
    fn octaves(a: &[f32], b: &[f32]) -> [f64; 6] {
        let all = |x: &[f32]| look(|i| x[i % x.len()], &window(16_384)).iter().map(power_).collect::<Vec<_>>();
        let (a, b) = (all(a), all(b));
        std::array::from_fn(|o| (128 << o, 256 << o)).map(|(from, to)| 10.0 * (b[from..to].iter().sum::<f64>() / a[from..to].iter().sum::<f64>()).log10())
    }

    /// The pads of "contrast" by Clawz lost 3 to 7 dB of their treble. They are four notes of a synthesizer with its voices a little out
    /// of tune, and high up these lie as close as hiss does. They fall towards the top, and the hiss of the recording does not.
    #[test]
    fn voices_a_little_out_of_tune_are_no_hiss() {
        let mut n = noise(9);
        let mut pad = vec![0.0f64; LEN];
        for f in [131, 196, 247, 311] {
            for voice in 0..9 {
                for h in 1..40 {
                    let at = ((f * h) as f64 * (1.0 + 0.0021 * (f64::from(voice) - 4.0 + 0.37 * f64::from(n())))).round();
                    if at < 0.48 * LEN as f64 {
                        let (strong, from) = (0.03 / (h as f64).powf(1.4), 9.0 * f64::from(n()));
                        pad.iter_mut().enumerate().for_each(|(i, v)| *v += strong * (TAU * (at * i as f64 / LEN as f64) + from).sin());
                    }
                }
            }
        }
        let pad: Vec<f32> = pad.iter().map(|v| *v as f32).collect();
        for below in [26.0, 30.0] {
            let l = with_hiss(&pad, below);
            for up in [1, 2, 4] {
                let Some(h) = listen(&l, up) else { continue };
                let new = h.less(&l, &l).1;
                let off = octaves(&l, &new);
                println!("hiss {below} below, {up} times finer, care {:.2}: {off:.1?} dB, {:.1} dB and now {:.1} from the clean one", h.care(), apart(&l, &pad), apart(&new, &pad));
                assert!(h.bothers() && off.iter().all(|d| d.abs() < 1.3), "{below} {up}: {off:?}");
            }
        }
    }

    #[test]
    fn treble_that_is_mostly_hiss_is_hardly_softer() {
        // Tones below, and above them nothing else than hiss.
        let mut n = noise(5);
        let low: Vec<f32> = (0..LEN).map(|i| [300, 377, 451].iter().map(|f| 0.2 * (TAU * (f * i % LEN) as f64 / LEN as f64).sin() as f32).sum::<f32>() + 0.06 * n()).collect();
        let h = listen(&low, 4).unwrap();
        assert!(h.bothers(), "{h:?}");
        let new = h.less(&low, &low).1;
        let treble = |x: &[f32]| 10.0 * power(x.windows(3).map(|w| w[0] - 2.0 * w[1] + w[2])).log10();
        let softer = treble(&low) - treble(&new);
        assert!((-0.2..1.3).contains(&softer), "{softer}");
    }

    #[test]
    fn nothing_is_too_odd() {
        let mut n = noise(11);
        for up in [0, 1, 2, 4, 100] {
            for len in [0, 1, 2, 2047, 2048, 2049, 4097, 8191, 8192, 9001] {
                for kind in 0..3 {
                    let l: Vec<f32> = (0..len).map(|i| [1.0, 0.7 * (i as f32 * 0.31).sin() + 0.05 * n(), if i == 5 { -1.0 } else { 0.0 }][kind]).collect();
                    let Some(h) = listen(&l, up) else { continue };
                    assert!(!h.against.is_nan() && !h.unsteady.is_nan());
                    for first in [0, 1, 300, len, 2 * len + 1] {
                        let x: Vec<f32> = (0..first).map(|i| l[i % len]).collect();
                        let (a, b) = h.less(&x, &l);
                        assert_eq!((a.len(), b.len()), (first, len));
                        assert!(a.iter().chain(&b).all(|v| v.abs() < 2.0));
                    }
                }
            }
        }
    }
}
