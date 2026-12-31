//! Sounds of several voices that play the same, each a little out of tune: a unison, an ensemble, a chorus.
//!
//! A sample of that is one recording of how they met just then, in mono and always the same. Here the voices are played
//! themselves, each at its own pitch and in its own place, so no two notes beat alike and they stand in the room. Only the
//! stroke is that of the sample.
//!
//! How far apart they are can be read from the overtones. Each is compared with itself some turns later. One voice is as
//! it was. Several have drifted apart by then, and the higher the overtone, the sooner: the tenth after a tenth of the time.
//! So all of them tell the same distance in cents. Noise and rooms do not do that, nor does a chord.
use super::dsp::smoothstep;
use super::tones::{Row, SEES, Tones, play, take_apart};
use std::f64::consts::{FRAC_PI_2, LN_2, TAU};
use std::ops::Range;

/// So alike are the overtones of many voices when the usual one is a sixth of a turn away from the middle.
const HALF: f64 = 0.606_530_66;
/// Overtones that are looked at, and how weak they may be against the strongest, as a share of the power.
const LOOKS: usize = 40;
const WEAK: f64 = 3e-5;
/// How many have to tell a distance, how much of them the same one, and how much that may change with each octave of overtones.
const LEAST: usize = 4;
const SAME: f64 = 0.6;
const EVEN: f64 = 0.45;
/// How near that is, in octaves.
const NEAR: f64 = 0.6;
/// How much the overtones have to swell and fade by themselves, in dB, and how far the voices may be apart, in cents. With less
/// it may be one that moves a little, and with more it is noise.
const RESTLESS: f64 = 1.8;
const APART: Range<f64> = 4.5..35.0;
/// So much of it comes back if there are two voices, and they may be closer.
const BACK: f64 = 0.7;
const TWO: Range<f64> = 2.0..35.0;
/// How much the colour of a loop may differ from what comes before it, in dB, if the two do not go together otherwise.
const ALIKE: f64 = 6.0;
/// Voices: how far from the pitch, in shares of the usual distance, and where they stand from left to right.
const MANY: [(f64, f64); 7] = [(-1.62, -0.75), (-0.93, 0.5), (-0.3, 0.0), (0.0, -0.5), (0.3, 0.75), (0.93, 0.25), (1.62, -0.25)];
const PAIR: [(f64, f64); 2] = [(-1.0, -0.5), (1.0, 0.5)];
/// How much that differs from note to note.
const UNEVEN: f64 = 0.06;
/// Below so many Hz they stand in the middle, for the bottom is held together by being one.
pub const LOW: f64 = 120.0;
/// Hz, see `bottom`.
const BOTTOM: [f32; 2] = [80.0, 200.0];
/// Seconds after the stroke in which the voices come. The stroke is that of the sample.
pub const COMES: [f64; 2] = [0.02, 0.12];
/// Moments at which the colour is told, at most.
const MOMENTS: usize = 256;
/// So many times as fast as the furthest voice, against the pitch, is too fast for them. With fewer rows than this for it, that
/// cannot be told.
const FAST: f64 = 12.0;
const LEAST_ROWS: f64 = 1.5;
/// So many ways to begin are tried for each note.
const TRIES: u64 = 48;

/// Any number from 0 to 1, but always the same one for `n`.
fn chance(n: u64) -> f64 {
    let mut x = n.wrapping_mul(0x9e37_79b9_7f4a_7c15).wrapping_add(0x1234_5678_9abc_def1);
    x = (x ^ x >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ x >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((x ^ x >> 31) >> 11) as f64 / (1u64 << 53) as f64
}

fn power(c: &(f32, f32)) -> f64 {
    f64::from(c.0 * c.0 + c.1 * c.1)
}

/// How much an overtone is like itself so many rows later, 1 is all of it. Nothing if there are not three times as many.
fn alike(parts: &[&[Row]], k: usize, lag: usize) -> Option<f64> {
    let (mut re, mut im, mut a, mut b, mut any) = (0.0, 0.0, 1e-30, 1e-30, false);
    for (x, y) in parts.iter().filter(|p| p.len() > 3 * lag).flat_map(|p| p.iter().zip(&p[lag..])) {
        let [x, y] = [x[k], y[k]].map(|c| (f64::from(c.0), f64::from(c.1)));
        re += x.0 * y.0 + x.1 * y.1;
        im += x.0 * y.1 - x.1 * y.0;
        a += x.0 * x.0 + x.1 * x.1;
        b += y.0 * y.0 + y.1 * y.1;
        any = true;
    }
    any.then(|| f64::hypot(re, im) / f64::sqrt(a * b))
}

/// How much of it comes back when two voices would have met again. More of them do not all meet then.
pub fn returns(parts: &[&[Row]], falls: &[(usize, f64)]) -> f64 {
    /// Two are down to `HALF` after 0.146 of the way.
    const AGAIN: f64 = 3.42;
    let mut all: Vec<f64> = falls.iter().filter_map(|&(k, u)| alike(parts, k, (AGAIN * u / (0.5 * k as f64)).round() as usize)).collect();
    all.sort_by(f64::total_cmp);
    if all.len() < 3 { 0.0 } else { all[all.len() / 2] }
}

/// After how many turns, times its number, each overtone is no longer like itself: number and turns.
pub fn falls(parts: &[&[Row]], own: usize) -> Vec<(usize, f64)> {
    let all: Vec<f64> = (0..=own).map(|k| parts.iter().flat_map(|p| p.iter()).map(|r| r.get(k).map_or(0.0, power)).sum()).collect();
    let most = all[1..].iter().copied().fold(1e-30, f64::max);
    let mut strong: Vec<usize> = (1..=own).filter(|k| all[*k] > WEAK * most).collect();
    if strong.len() > LOOKS {
        // The first ones, and some of the others.
        let step = (strong.len() - LOOKS / 2) as f64 / (LOOKS / 2) as f64;
        strong = (0..LOOKS).map(|i| strong[if i < LOOKS / 2 { i } else { LOOKS / 2 + ((i - LOOKS / 2) as f64 * step) as usize }]).collect();
    }
    let of = |k: usize| {
        let (mut before, mut lag) = ((0.5 * k as f64, 1.0), 1usize);
        while let Some(alike) = alike(parts, k, lag) {
            let far = 0.5 * (k * lag) as f64;
            if alike < HALF {
                let part = (before.1 - HALF) / (before.1 - alike);
                return Some((k, (before.0.log2() + part * (far / before.0).log2()).exp2()));
            }
            before = (far, alike);
            lag = (lag + 1).max((lag as f64 * 1.19).round() as usize);
        }
        None
    };
    strong.into_iter().filter_map(of).collect()
}

/// How far from the pitch the voices usually are, in cents, if all overtones tell the same.
pub fn apart(falls: &[(usize, f64)]) -> Option<f64> {
    if falls.len() < LEAST {
        return None;
    }
    // The first ones tell most, for the last may be noise.
    let mut all: Vec<(f64, f64, f64)> = falls.iter().map(|&(k, u)| (1200.0 / LN_2 / (TAU * u), 1.0 / (k as f64).sqrt(), (k as f64).log2())).collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    let whole: f64 = all.iter().map(|a| a.1).sum();
    let mut sum = 0.0;
    let middle = all.iter().find(|a| { sum += a.1; sum >= whole / 2.0 })?.0;
    let same = all.iter().filter(|a| (a.0 / middle).log2().abs() < NEAR).map(|a| a.1).sum::<f64>() / whole;
    let (x, y) = all.iter().fold((0.0, 0.0), |s, a| (s.0 + a.1 * a.2 / whole, s.1 + a.1 * a.0.log2() / whole));
    let (up, wide) = all.iter().fold((0.0, 1e-9), |s, a| (s.0 + a.1 * (a.2 - x) * (a.0.log2() - y), s.1 + a.1 * (a.2 - x).powi(2)));
    (same > SAME && (up / wide).abs() < EVEN).then_some(middle)
}

/// How strong each overtone is from moment to moment, without what the voices of the sample did when they met.
struct Course {
    /// Rows from one moment to the next.
    every: f64,
    moments: Vec<Vec<f32>>,
}

/// The middle of `x` over `wide` points to each side, that goes round or not.
fn smooth(x: &[f64], wide: usize, round: bool) -> Vec<f64> {
    let n = x.len();
    let wide = wide.min(if round { (n - 1) / 2 } else { n });
    if wide == 0 {
        return x.to_vec();
    }
    let ends = if round { wide } else { 0 };
    let mut sums = vec![0.0];
    for i in 0..n + 2 * ends {
        sums.push(sums[i] + x[(i + n - ends) % n]);
    }
    (0..n).map(|i| {
        let (from, to) = ((i + ends).saturating_sub(wide), (i + ends + wide + 1).min(n + 2 * ends));
        (sums[to] - sums[from]) / (to - from) as f64
    }).collect()
}

impl Course {
    /// `far` is how far the voices are apart, as a share of the pitch.
    fn of(rows: &[Row], round: bool, far: f64) -> Self {
        let (n, count) = (rows.len(), rows[0].len());
        let level: Vec<Vec<f64>> = (0..count).map(|k| rows.iter().map(|r| power(&r[k]) + 1e-18).collect()).collect();
        let mean: Vec<f64> = level.iter().map(|l| l.iter().sum::<f64>() / n as f64).collect();
        // Each against its own middle, so that all of them have the same say, and added up for the many sums below.
        let mut sums = vec![vec![0.0; n]];
        for k in 1..count {
            let next = sums[k - 1].iter().zip(&level[k]).map(|(s, l)| s + l / mean[k]).collect();
            sums.push(next);
        }
        let step = (n as f64 / MOMENTS as f64).max(1.0);
        let places = ((n as f64 / step).round() as usize).max(1);
        let mut moments = vec![vec![0.0f32; count]; places];
        for k in 1..count {
            // What it does together with those around it, for they do not beat together.
            let (from, to) = ((k / 2).max(1), (2 * k).max(8).min(count - 1).max(k));
            let all: Vec<f64> = (0..n).map(|r| (sums[to][r] - sums[from - 1][r]) / (to + 1 - from) as f64).collect();
            // Turns until the voices have met several times.
            let meets = 1.0 / (far * k as f64);
            let all = smooth(&all, (0.12 * meets).clamp(3.0, 60.0) as usize, round);
            let own: Vec<f64> = level[k].iter().zip(&all).map(|(l, a)| l / a).collect();
            let wide = (1.5 * meets).min(n as f64) as usize;
            let own = smooth(&smooth(&own, wide, round), wide / 2, round);
            for (i, m) in moments.iter_mut().enumerate() {
                let r = ((i as f64 * step) as usize).min(n - 1);
                m[k] = (all[r] * own[r]).sqrt() as f32;
            }
        }
        Self { every: n as f64 / places as f64, moments }
    }
}

/// How much two colours differ, in dB. The strong overtones have most to say.
fn differ(a: &[f32], b: &[f32]) -> f64 {
    let most = a.iter().chain(b).skip(1).copied().fold(1e-9, f32::max);
    let (sum, all) = a.iter().zip(b).skip(1).fold((0.0, 1e-30), |(s, w), (&a, &b)| {
        let own = f64::from(a.max(b) / most).sqrt();
        (s + own * (20.0 * f64::from(a.max(1e-4 * most) / b.max(1e-4 * most)).log10()).powi(2), w + own)
    });
    (sum / all).sqrt()
}

/// How much of an edge each of so many `voices` has: 1 as the waves of an oscillator have it, where all overtones rise together, and 0
/// if they rise whenever they like, as after a chorus or a room, or from more voices than anybody could count. Low notes tell it best:
/// the treble of the one comes in ticks, once in each turn, and that of the other does not.
pub(super) fn edges(parts: &[&[Row]], voices: usize) -> f64 {
    const POINTS: usize = 128;
    const LOOKS: usize = 24;
    let count = parts.iter().map(|p| p[0].len()).min().unwrap_or(0);
    let from = (count / 4).max(4);
    let all = from..count.min(4 * from).min(from + 48);
    if all.len() < 6 {
        return 1.0;
    }
    // How uneven the strength is within a turn, in the middle of all `rows`.
    let uneven = |rows: Vec<Vec<(f64, f64)>>| {
        let mut all: Vec<f64> = rows.iter().map(|row| {
            let mut power = [0.0; POINTS / 4];
            for i in 0..POINTS {
                let (step, by) = (TAU * i as f64 / POINTS as f64).sin_cos();
                let (mut sum, mut turn) = ((0.0, 0.0), (1.0, 0.0));
                for c in row {
                    sum = (sum.0 + c.0 * turn.0 - c.1 * turn.1, sum.1 + c.0 * turn.1 + c.1 * turn.0);
                    turn = (turn.0 * by - turn.1 * step, turn.0 * step + turn.1 * by);
                }
                power[i / 4] += sum.0 * sum.0 + sum.1 * sum.1;
            }
            let middle = power.iter().sum::<f64>() / power.len() as f64;
            (power.iter().map(|p| (p - middle).powi(2)).sum::<f64>() / power.len() as f64).sqrt() / middle.max(1e-30)
        }).collect();
        all.sort_by(f64::total_cmp);
        all[all.len() / 2]
    };
    let rows: Vec<&Row> = parts.iter().flat_map(|p| p.iter()).collect();
    // All as strong as each other, for a filter tells nothing about this.
    let level: Vec<f64> = all.clone().map(|k| (rows.iter().map(|r| power(&r[k])).sum::<f64>() / rows.len() as f64).sqrt().max(1e-12)).collect();
    let told = uneven((0..LOOKS).map(|i| rows[(2 * i + 1) * rows.len() / (2 * LOOKS)]).map(|r| {
        all.clone().zip(&level).map(|(k, l)| (f64::from(r[k].0) / l, f64::from(r[k].1) / l)).collect()
    }).collect());
    let made = |edges: bool| uneven((0..LOOKS).map(|i| all.clone().map(|k| (0..voices).fold((0.0, 0.0), |a, v| {
        let one = (i * voices + v) as u64 + 500;
        let (s, c) = (TAU * if edges { (k as f64 * chance(one)).fract() } else { chance(one * 997 + k as u64) }).sin_cos();
        (a.0 + c, a.1 + s)
    })).collect()).collect());
    let (none, full) = (made(false), made(true));
    ((told - none) / (full - none).max(0.05)).clamp(0.0, 1.0)
}

/// Overtones without what is too fast for these voices to do it when they meet, and that by itself: breath, and what a tone does at
/// once. Where the voices are so far apart that they fill all the room between two overtones nobody could tell, and it is all theirs.
fn parted(rows: &[Row], round: bool, far: f64) -> (Vec<Row>, Vec<Row>) {
    let count = rows[0].len();
    // Rows to each side until an overtone has turned once more or less than the furthest voice could.
    let wide = |k: usize| (1.0 / (FAST * far * k as f64)).max(1.0);
    let few = (1..count).take_while(|k| wide(*k) > LEAST_ROWS).count();
    let mut slow = rows.to_vec();
    let mut fast: Vec<Row> = rows.iter().map(|r| r[..=few].to_vec()).collect();
    // The one below the first is nobody's.
    slow.iter_mut().for_each(|r| r[0] = (0.0, 0.0));
    let n = rows.len() as isize;
    for k in 1..=few {
        let reach = (2.0 * wide(k)).ceil() as isize;
        let bell: Vec<f32> = (0..=reach).map(|i| (0.5 + 0.5 * (std::f64::consts::PI * i as f64 / (reach + 1) as f64).cos()) as f32).collect();
        for (i, (s, f)) in slow.iter_mut().zip(&mut fast).enumerate() {
            let (mut re, mut im, mut all) = (0.0, 0.0, 0.0);
            for d in -reach..=reach {
                let at = i as isize + d;
                let at = if round { at.rem_euclid(n) } else if (0..n).contains(&at) { at } else { continue };
                let (w, c) = (bell[d.unsigned_abs()], rows[at as usize][k]);
                (re, im, all) = (re + w * c.0, im + w * c.1, all + w);
            }
            s[k] = (re / all, im / all);
            f[k] = (f[k].0 - s[k].0, f[k].1 - s[k].1);
        }
    }
    (slow, fast)
}

/// Which voices play a sound, and how far from its pitch they usually are, in cents.
#[derive(Debug, Clone, Copy)]
pub struct Unison {
    voices: &'static [(f64, f64)],
    cents: f64,
}

/// Whether several voices play a sample. What the list tells and what is heard both go by this. Where it is a close call, the
/// same sample with more points and more treble gives another answer.
pub fn several(x: &[f32], looped: Option<&[f32]>) -> Option<Unison> {
    let looped = looped.filter(|l| !l.is_empty());
    let l = looped.unwrap_or_default();
    take_apart(x, looped, &[x, l, l].concat(), 1)?.voices(1)
}

/// A sound of several voices.
pub struct Many {
    voices: &'static [(f64, f64)],
    /// See `apart`, as a share of the pitch.
    far: f64,
    /// How far each overtone is ahead of where it would be in a sawtooth, in turns, see `edges`. The same for all voices.
    ahead: Vec<f64>,
    first: Course,
    looped: Option<Course>,
    /// What belongs to none of them, see `parted`.
    pub(super) breath: (Vec<Row>, Option<Vec<Row>>),
}

/// One of the voices that play a note.
#[derive(Debug, Clone, Copy)]
pub struct Place {
    /// How many times faster it goes than the note.
    pub ratio: f64,
    /// -1 is left and 1 is right.
    pub side: f32,
    /// So many points of its sound are over when it begins.
    pub begins: f64,
}

impl Tones {
    /// If it is played by several voices. `up` is points for each of the sample's.
    pub fn voices(&self, up: usize) -> Option<Unison> {
        if self.restless() < RESTLESS || self.is_chord() {
            return None;
        }
        let falls = self.falls(up);
        let cents = apart(&falls)?;
        let two = returns(&self.parts(), &falls) > BACK;
        let (voices, may): (&'static [_], _) = if two { (&PAIR, TWO) } else { (&MANY, APART) };
        if !may.contains(&cents) {
            return None;
        }
        if self.joined.is_none() && self.looped.is_some() {
            // A loop that could not be joined may be a rhythm, or something else than what comes before it.
            let (first, looped, _) = self.courses(cents * LN_2 / 1200.0);
            let n = first.moments.len();
            if looped.is_some_and(|l| differ(&first.moments[n - n / 6 - 1], &l.moments[0]) > ALIKE) {
                return None;
            }
        }
        Some(Unison { voices, cents })
    }

    /// How the voices go from its beginning and in its loop, and what belongs to none of them, if they are so far apart.
    fn courses(&self, far: f64) -> (Course, Option<Course>, (Vec<Row>, Option<Vec<Row>>)) {
        let (own, breath) = parted(&self.first.rows, false, far);
        let first = Course::of(&own[..own.len() - 1], false, far);
        // Overtones leap where a loop begins again that is not joined.
        let rounds = self.looped.as_ref().map(|l| parted(&l.0.rows, self.joined.is_some(), far));
        let (looped, blows) = rounds.map(|(own, breath)| (Course::of(&own, true, far), breath)).unzip();
        (first, looped, (breath, blows))
    }

    /// The same sound, played by those.
    pub fn many(&self, Unison { voices, cents }: Unison) -> Many {
        let far = cents * LN_2 / 1200.0;
        let (mut first, looped, breath) = self.courses(far);
        if let Some(l) = &looped {
            // The one leads to the other.
            let n = first.moments.len();
            let from = n - n / 6;
            for (i, m) in first.moments.iter_mut().enumerate().skip(from) {
                let t = (i + 1 - from) as f32 / (n - from) as f32;
                m.iter_mut().zip(&l.moments[0]).for_each(|(a, b)| *a = (a.max(1e-9).ln() * (1.0 - t) + b.max(1e-9).ln() * t).exp());
            }
        }
        let loose = 1.0 - edges(&self.parts(), voices.len());
        let ahead = (0..first.moments[0].len()).map(|k| loose * (chance(k as u64 * 7919 + 13) - 0.5) * f64::from(smoothstep(3.0, 9.0, k as f32))).collect();
        Many { voices, far, ahead, first, looped, breath }
    }

    /// See the function of that name.
    pub fn falls(&self, up: usize) -> Vec<(usize, f64)> {
        let parts = self.parts();
        falls(&parts, self.own(up).min(self.first.rows[0].len() - 1))
    }

    /// The rows that tell something about it.
    pub(super) fn parts(&self) -> Vec<&[Row]> {
        let rows = &self.first.rows[..self.own];
        // Not the stroke, and not what saw the end.
        let from = (rows.len() / 16).max(SEES);
        let first = &rows[from..(rows.len() - 3).max(from)];
        [first].into_iter().chain(self.looped.iter().map(|l| &l.0.rows[..])).collect()
    }
}

/// How much of a tone of so many Hz is not left to them. Down there they are so close to each other that they would swell and fade for
/// seconds, and a bass be gone in between. The sample has its own there, and always the same.
pub(super) fn bottom(hz: f64) -> f64 {
    1.0 - f64::from(smoothstep(BOTTOM[0], BOTTOM[1], hz as f32))
}

/// The side of a voice for a tone of so many Hz, as a share of what it has for a high one. `Copies` has the filter that does it.
fn aside(hz: f64) -> f64 {
    1.0 / (1.0 + (LOW / hz.max(1.0)).powi(2))
}

impl Many {
    /// What one voice plays, all by itself, as strong as it is among the others: `held` points and the `round` that it goes on with, if it does,
    /// with `period` of them in a turn. `place` tells where the sample is by then, in rows. A tone of `hz` has overtones stronger by `gains`.
    /// `comes` is when it is there, in points.
    pub(super) fn one(&self, period: f64, held: usize, (round, turns): (usize, f64), place: impl Fn(f64) -> f64 + Sync, gains: &[f32], hz: f64, [from, to]: [f64; 2]) -> Vec<f32> {
        let count = self.voices.len() as f64;
        let spread = self.voices.iter().map(|v| v.1 * v.1).sum::<f64>() / count;
        let gains: Vec<f32> = gains.iter().enumerate().map(|(k, g)| (k as f64 * hz, f64::from(*g))).map(|(hz, g)| (g * ((1.0 - bottom(hz).powi(2)) / (count * (1.0 + aside(hz).powi(2) * spread))).sqrt()) as f32).collect();
        // As in a sawtooth, all overtones begin to rise together, as far as they do.
        let turned: Row = self.ahead.iter().map(|a| (TAU * a).sin_cos()).map(|(s, c)| (s as f32, -c as f32)).collect();
        let rows = |c: &Course| -> Vec<Row> { c.moments.iter().map(|m| m.iter().zip(&turned).map(|(l, t)| (l * t.0, l * t.1)).collect()).collect() };
        let (first, last) = (rows(&self.first), (self.first.moments.len() - 1) as f64);
        let mut y = play(&first, false, held, &gains, (&[], 0), |i| (place(i) / self.first.every).min(last), |i| i / period);
        for (i, y) in y.iter_mut().enumerate().take(to.ceil() as usize) {
            *y *= (FRAC_PI_2 * f64::from(smoothstep(from as f32, to as f32, i as f32))).sin() as f32;
        }
        if let Some(l) = self.looped.as_ref().filter(|_| round > 0) {
            let rows = rows(l);
            let before = (held as f64 / period).fract();
            y.extend(play(&rows, true, round, &gains, (&[], 0), |i| i * rows.len() as f64 / round as f64, |i| before + i * turns / round as f64));
        }
        y
    }

    /// Who plays a note. `turn` counts them, for none begins like the one before, and `at` is the point when they come in.
    pub(super) fn places(&self, t: &Tones, at: f64, place: f64, hz: f64, turn: u64) -> Vec<Place> {
        let ratio = |(v, a): (usize, &(f64, f64))| 1.0 + self.far * a.0 * (1.0 + UNEVEN * (2.0 * chance(turn * 101 + v as u64) - 1.0));
        let ratios: Vec<f64> = self.voices.iter().enumerate().map(ratio).collect();
        let steps: Vec<f64> = ratios.iter().map(|r| r / t.period()).collect();
        let begins = self.begins(t, &steps, at, place, hz, turn);
        self.voices.iter().zip(ratios).zip(begins).map(|((v, ratio), b)| Place { ratio, side: v.1 as f32, begins: b.fract() * t.period() }).collect()
    }

    /// Where each voice begins in its turn, so that they are together as the sample is when they come in. Its first overtones are
    /// what one would hear leap.
    fn begins(&self, t: &Tones, steps: &[f64], at: f64, place: f64, hz: f64, turn: u64) -> Vec<f64> {
        const FIRST: usize = 6;
        const SHIFTS: usize = 32;
        let row = &t.first.rows[(place as usize).min(t.first.rows.len() - 1)];
        let level = &self.first.moments[((place / self.first.every) as usize).min(self.first.moments.len() - 1)];
        let count = FIRST.min(row.len() - 1);
        // What the sample has there, against how strong it usually is, turned as in a sawtooth.
        let there: Vec<(f64, f64, f64)> = (1..=count).map(|k| {
            let by = 1.0 / f64::from(level[k]).max(1e-9);
            let (a, b) = (f64::from(row[k].0) * by, f64::from(row[k].1) * by);
            let (s, c) = (TAU * (k as f64 * (at / t.period()).fract() - self.ahead[k])).sin_cos();
            let (a, b) = (a * c - b * s, a * s + b * c);
            (-b, a, f64::from(level[k]).powi(2) * (1.0 - bottom(k as f64 * hz).powi(2)))
        }).collect();
        let voices = steps.len();
        let mut best = (f64::MAX, Vec::new());
        for go in 0..TRIES {
            let own: Vec<f64> = (0..voices).map(|v| chance((turn * TRIES + go) * voices as u64 + v as u64)).collect();
            let sums: Vec<(f64, f64)> = (1..=count).map(|k| own.iter().zip(steps).fold((0.0, 0.0), |a, (o, s)| {
                let (sin, cos) = (TAU * k as f64 * (o + s * at).fract()).sin_cos();
                (a.0 + cos / (voices as f64).sqrt(), a.1 + sin / (voices as f64).sqrt())
            })).collect();
            for shift in 0..SHIFTS {
                let shift = shift as f64 / SHIFTS as f64;
                let off: f64 = sums.iter().zip(&there).enumerate().map(|(i, (s, t))| {
                    let (sin, cos) = (TAU * (i + 1) as f64 * shift).sin_cos();
                    t.2 * ((s.0 * cos - s.1 * sin - t.0).powi(2) + (s.0 * sin + s.1 * cos - t.1).powi(2))
                }).sum();
                if off < best.0 {
                    best = (off, own.iter().map(|o| o + shift).collect());
                }
            }
        }
        best.1
    }
}

#[cfg(test)]
mod tests {
    use super::super::tones::{Freely, take_apart};
    use super::*;

    const TURN: f64 = 71.3;

    /// Sawtooth waves so many cents away and so many times higher, added up, and dying away over `long` points.
    fn saws(all: &[(f64, f64)], n: usize, long: f64) -> Vec<f32> {
        (0..n).map(|i| {
            let y: f64 = all.iter().enumerate().map(|(v, (cents, times))| {
                let at = times * (cents / 1200.0).exp2() * i as f64 / TURN + chance(v as u64 + 40);
                (1..(TURN / times / 2.2) as usize).map(|k| (TAU * k as f64 * at).sin() / k as f64).sum::<f64>()
            }).sum();
            (0.35 * y / (all.len() as f64).sqrt() * (-(i as f64) / long).exp()) as f32
        }).collect()
    }

    fn told(x: &[f32]) -> Option<(usize, f64)> {
        several(x, None).map(|s| (s.voices.len(), s.cents))
    }

    /// As it is played in a song.
    fn many(t: &Tones) -> Many {
        t.many(t.voices(1).unwrap())
    }

    fn seven(cents: f64) -> Vec<(f64, f64)> {
        MANY.iter().map(|v| (v.0 * cents, 1.0)).collect()
    }

    #[test]
    fn several_voices_are_told_from_one() {
        for (what, x, voices, cents) in [
            ("seven", saws(&seven(12.0), 40_000, 1e9), 7, 12.0),
            ("seven that die away", saws(&seven(9.0), 30_000, 15_000.0), 7, 9.0),
            ("two", saws(&[(-7.0, 1.0), (7.0, 1.0)], 40_000, 1e9), 2, 7.0),
        ] {
            let (v, c) = told(&x).unwrap_or_else(|| panic!("{what}: none"));
            assert!(v == voices && (c / cents - 1.0).abs() < 0.35, "{what}: {v} voices, {c:.1} cents");
        }
        let mut seed = 0;
        let hiss: Vec<f32> = (0..30_000).map(|_| { seed += 1; (chance(seed) - 0.5) as f32 }).collect();
        for (what, x) in [
            ("one", saws(&[(0.0, 1.0)], 40_000, 1e9)),
            ("one that dies away", saws(&[(0.0, 1.0)], 30_000, 9000.0)),
            ("a chord", saws(&[(0.0, 4.0), (0.0, 5.0), (0.0, 6.0)], 40_000, 1e9)),
            ("hiss", hiss),
        ] {
            assert_eq!(told(&x), None, "{what}");
        }
    }

    /// The treble of voices from an oscillator comes in ticks if they play a low note. Where that of the sample does not, for it went
    /// through a chorus or there were more of them, theirs must not either.
    #[test]
    fn they_have_an_edge_where_the_sample_has() {
        let sharp = saws(&seven(12.0), 40_000, 1e9);
        let mut loose = vec![0.0f32; 40_000];
        for (v, (cents, _)) in seven(12.0).iter().enumerate() {
            for k in 1..(TURN / 2.2) as usize {
                let from = chance((v * 100 + k) as u64 + 4000);
                loose.iter_mut().enumerate().for_each(|(i, y)| *y += (0.13 / k as f64 * (TAU * (k as f64 * (cents / 1200.0).exp2() * i as f64 / TURN + from)).sin()) as f32);
            }
        }
        for (x, least, most) in [(&sharp, 0.6, 1.0), (&loose, 0.0, 0.3)] {
            let t = take_apart(x, None, x, 1).unwrap();
            let edge = edges(&t.parts(), 7);
            assert!((least..=most).contains(&edge), "{edge:.2} is not from {least} to {most}");
            // One voice by itself: how far the strongest point stands out of the treble.
            let m = many(&t);
            let s = t.several(&m, &Freely { hurry: 1.0, tilt: 0.0, ring: 0.0 }, TURN * 220.0, 0);
            let y: Vec<f32> = s.one[20_000..20_000 + 713].windows(3).map(|w| w[0] - 2.0 * w[1] + w[2]).collect();
            let crest = y.iter().fold(0.0f32, |a, b| a.max(b.abs())) / (y.iter().map(|v| v * v).sum::<f32>() / y.len() as f32).sqrt();
            assert!(if least > 0.5 { crest > 5.0 } else { crest < 4.5 }, "{crest:.1} with {edge:.2}");
        }
    }

    /// The first overtones of a bass are as strong as in the sample at every moment, and in the middle.
    #[test]
    fn a_bass_keeps_its_bottom() {
        let x = saws(&seven(12.0), 40_000, 1e9);
        let t = take_apart(&x, None, &x, 1).unwrap();
        let s = t.several(&many(&t), &Freely { hurry: 1.0, tilt: 0.0, ring: 0.0 }, TURN * 40.0, 0);
        let strong = |x: &[f32], k: f64| {
            let (a, b) = x.iter().enumerate().fold((0.0, 0.0), |a, (i, y)| {
                let (s, c) = (TAU * k * i as f64 / TURN).sin_cos();
                let w = f64::from(*y) * (1.0 - (TAU * i as f64 / x.len() as f64).cos());
                (a.0 + w * c, a.1 + w * s)
            });
            20.0 * (a.hypot(b) / x.len() as f64 + 1e-9).log10()
        };
        // From the end of the stroke.
        for from in (1_000..34_000).step_by(3_000) {
            let part = from..from + (TURN * 40.0) as usize;
            for k in [1.0, 2.0] {
                let [sample, note, voice] = [&x, &s.note, &s.one].map(|x| strong(&x[part.clone()], k));
                assert!((sample - note).abs() < 0.7 && voice < note - 30.0, "overtone {k} at {from}: {sample:.1}, {note:.1} and {voice:.1} dB");
            }
            assert!(strong(&s.one[part.clone()], 8.0) > strong(&s.note[part], 8.0));
        }
    }

    /// Their notes are as strong as the sample in every octave, stand to both sides, and the bottom stays in the middle.
    #[test]
    fn played_one_by_one_they_are_as_strong() {
        let x = saws(&seven(12.0), 40_000, 1e9);
        let t = take_apart(&x, None, &x, 1).unwrap();
        let rate = TURN * 220.0;
        let s = t.several(&many(&t), &Freely { hurry: 1.0, tilt: 0.0, ring: 0.0 }, rate, 0);
        assert_eq!((s.first, s.places.len()), (s.note.len(), 7));
        // After the stroke nothing is left of the sample in the middle.
        let power = |x: &[f32]| 10.0 * (x.iter().map(|v| f64::from(v * v)).sum::<f64>() / x.len() as f64 + 1e-20).log10();
        let from = (COMES[1] * rate) as usize + 10;
        assert!(power(&s.note[from..]) < power(&x[from..]) - 30.0);
        assert!(power(&s.note[..(COMES[0] * rate) as usize]) > power(&x[..(COMES[0] * rate) as usize]) - 0.5);
        // All of them, without what is taken from the sides: as loud as the sample.
        let count = s.places.len() as f64;
        let spread = s.places.iter().map(|p| f64::from(p.side).powi(2)).sum::<f64>() / count;
        let all = power(&s.one[from..]) + 10.0 * (count * (1.0 + spread)).log10();
        assert!((all - power(&x[from..])).abs() < 1.0, "{all:.1} against {:.1}", power(&x[from..]));
        assert!(s.places.iter().map(|p| p.side).sum::<f32>().abs() < 1e-6);
        // No two notes begin alike.
        let begins = |turn| t.several(&many(&t), &Freely { hurry: 1.0, tilt: 0.0, ring: 0.0 }, rate, turn).places.iter().map(|p| p.begins).collect::<Vec<_>>();
        assert_ne!(begins(0), begins(1));
    }
}
