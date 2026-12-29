//! A sound with a clear pitch, taken apart into its overtones so that a synthesizer can play it.
//!
//! A sample that is played lower gets slower and duller, as a tape does, and no instrument is like that. Here the strength
//! of each overtone is found from moment to moment, and what is left when they are taken away. Put together again as they
//! were, that is the sample to the last point. At another pitch the overtones go with the note, and time does not.
use super::dsp::from_spectrum;
use super::restore::pitch;
use std::f64::consts::TAU;
use std::ops::Range;

/// Points in a sample that is worth it, and points in a turn.
const LONG: Range<usize> = 600..100_000;
const TURN: Range<f64> = 6.0..400.0;
/// How many turns there must be, and how much may be left over, as a share of the power. Noise leaves two thirds.
const TURNS: f64 = 10.0;
const LEFT: f64 = 0.04;
/// Most overtones that are looked for, and how weak the last ones may be against the whole, as a share of the power.
const MOST: usize = 512;
const WEAK: f64 = 1e-9;
/// Most that an overtone may be changed, in dB.
const FAR: f64 = 12.0;
/// Points over which something small ends.
const SOFT: f32 = 256.0;
/// Points under one turn of the highest overtone.
const FINE: usize = 16;

/// How strong each overtone is, as a complex number. The first is what does not turn at all.
type Row = Vec<(f32, f32)>;

/// A stretch of sound.
struct Reel {
    rows: Vec<Row>,
    /// What is no overtone.
    rest: Vec<f32>,
}

/// How far each overtone turns by itself from one row to the next, in radians. The overtones of a stiff string lie a little
/// too high, and the notes of a chord are only nearly overtones of the turn that they have in common.
fn drift(rows: &[Row]) -> Vec<f64> {
    /// Less steady than this it is hiss, or one tone after another. And no more than this, for it might be the other way round.
    const STEADY: f64 = 0.9;
    const FAR: f64 = 1.5;
    let of = |k: usize| {
        let (mut re, mut im, mut all) = (0.0, 0.0, 1e-30);
        for (a, b) in rows.iter().zip(&rows[1..]).map(|(a, b)| (a[k], b[k])) {
            let [a, b] = [a, b].map(|c| (f64::from(c.0), f64::from(c.1)));
            re += a.0 * b.0 + a.1 * b.1;
            im += a.0 * b.1 - a.1 * b.0;
            all += a.0.hypot(a.1) * b.0.hypot(b.1);
        }
        let turn = im.atan2(re);
        if k > 0 && re.hypot(im) > STEADY * all && turn.abs() < FAR { turn } else { 0.0 }
    };
    (0..rows[0].len()).map(of).collect()
}

pub struct Tones {
    /// Points in a turn.
    period: f64,
    /// The first half turn as it was.
    start: Vec<f32>,
    /// Rows half a turn apart.
    first: Reel,
    /// How far each overtone of those turns by itself between two rows.
    drift: Vec<f64>,
    /// The loop and how many turns it has. Its rows lie evenly, and after the last comes the first.
    looped: Option<(Reel, usize)>,
}

/// What a note does otherwise than the sample.
#[derive(Debug, Clone, Copy)]
pub struct Freely {
    /// How much faster it goes on, whatever its pitch.
    pub hurry: f64,
    /// How much stronger the overtones get with each octave above the first, in dB.
    pub tilt: f64,
    /// Points until it is gone after the key was let go, if it has no loop.
    pub ring: f64,
}

#[cfg(test)]
impl Freely {
    const NOT: Self = Self { hurry: 1.0, tilt: 0.0, ring: 0.0 };
}

/// The first `n` overtones of what lies under a window: its first point, and a weight for each. `period` points are a turn.
fn overtones(x: &[f32], first: usize, window: &[f64], period: f64, n: usize) -> Vec<(f64, f64)> {
    let step: Vec<(f64, f64)> = (0..=n).map(|k| (TAU * k as f64 / period).sin_cos()).map(|(s, c)| (c, -s)).collect();
    let (mut re, mut im): (Vec<f64>, Vec<f64>) = (0..=n).map(|k| (TAU * (k as f64 * first as f64 / period).fract()).sin_cos()).map(|(s, c)| (c, -s)).unzip();
    let (step_re, step_im): (Vec<f64>, Vec<f64>) = step.into_iter().unzip();
    let (mut a, mut b) = (vec![0.0; n + 1], vec![0.0; n + 1]);
    for (v, w) in x[first..].iter().zip(window) {
        let v = f64::from(*v) * w;
        for k in 0..=n {
            a[k] += v * re[k];
            b[k] += v * im[k];
            (re[k], im[k]) = (re[k] * step_re[k] - im[k] * step_im[k], re[k] * step_im[k] + im[k] * step_re[k]);
        }
    }
    let all = window.iter().sum::<f64>().max(1e-9);
    a.into_iter().zip(b).enumerate().map(|(k, (a, b))| if k == 0 { (a / all, 0.0) } else { (2.0 * a / all, 2.0 * b / all) }).collect()
}

/// The overtones around a place. Over whole turns none of them disturbs another: a soft window needs two turns or more,
/// and where there is no room for that, a hard one takes the nearest single turn.
pub(super) fn around(x: &[f32], at: f64, turns: f64, period: f64, n: usize) -> Vec<(f64, f64)> {
    let half = turns * period / 2.0;
    let end = x.len() as f64 - 1.0;
    if at - half >= 0.0 && at + half <= end {
        let (from, to) = ((at - half).ceil() as usize, (at + half) as usize);
        let window: Vec<f64> = (from..=to).map(|i| 0.5 + 0.5 * (TAU * (i as f64 - at) / (2.0 * half)).cos()).collect();
        return overtones(x, from, &window, period, n);
    }
    let begin = (at - period / 2.0).clamp(0.0, (end + 1.0 - period).max(0.0));
    let (from, to) = (begin.floor() as usize, ((begin + period).ceil() as usize).min(x.len() - 1));
    // Those at the ends only count for as much of them as lies inside.
    let window: Vec<f64> = (from..=to).map(|i| (i as f64 - begin + 1.0).min(begin + period - i as f64).clamp(0.0, 1.0)).collect();
    overtones(x, from, &window, period, n)
}

/// How much is left of a sound, as a share, when its overtones are taken away that change slowly.
fn left(x: &[f32], period: f64) -> f64 {
    let n = ((period / 2.0 - 0.01) as usize).clamp(1, MOST);
    let rows: Vec<_> = (0..=(x.len() as f64 / period) as usize + 1).map(|i| around(x, (i as f64 * period).min(x.len() as f64 - 1.0), 4.0, period, n)).collect();
    // Neither the first turns nor the last, for there a sound may do as it likes.
    let within = 2.0 * period..x.len() as f64 - 2.0 * period;
    let (mut gone, mut all) = (0.0, 1e-9);
    for (i, v) in x.iter().enumerate().filter(|(i, _)| within.contains(&(*i as f64))) {
        let (row, t) = ((i as f64 / period) as usize, (i as f64 / period).fract());
        let (s, c) = (TAU * t).sin_cos();
        let (mut z, mut y) = ((1.0, 0.0), 0.0);
        for (a, b) in rows[row].iter().zip(&rows[row + 1]) {
            y += (a.0 + (b.0 - a.0) * t) * z.0 - (a.1 + (b.1 - a.1) * t) * z.1;
            z = (z.0 * c - z.1 * s, z.0 * s + z.1 * c);
        }
        let v = f64::from(*v);
        gone += (v - y) * (v - y);
        all += v * v;
    }
    gone / all
}

/// How many points there are in a turn of a sound, if its pitch is clear. If it goes on with a loop, that has turns of its own,
/// for it has to end where it began: as many as this, each so long.
pub(super) fn turn(x: &[f32], around_loop: usize) -> Option<(f64, Option<(f64, f64)>)> {
    const SEEN: usize = 8000;
    if !LONG.contains(&x.len()) || around_loop > LONG.end {
        return None;
    }
    let about = 1.0 / pitch(x)?;
    if !TURN.contains(&about) || x.len() as f64 / about < TURNS {
        return None;
    }
    let seen = &x[..x.len().min(SEEN)];
    let best = |around: f64, wide: f64| {
        let tried = (-2..=2).map(|i| around * (1.0 + wide * f64::from(i))).map(|p| (left(seen, p), p));
        tried.min_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or((1.0, around))
    };
    let (rough, period) = best(about, 0.002);
    // Much too much is left whatever its pitch.
    if !(rough < 3.0 * LEFT) {
        return None;
    }
    let (_, period) = best(period, 0.0005);
    if !(left(x, period) < LEFT) {
        return None;
    }
    if around_loop == 0 {
        return Some((period, None));
    }
    let turns = (around_loop as f64 / period).round();
    let own = around_loop as f64 / turns.max(1.0);
    (turns >= 1.0 && (own / period - 1.0).abs() <= 0.03).then_some((period, Some((turns, own))))
}

/// Whether a sound can be taken apart.
pub fn clear(x: &[f32], looped: Option<&[f32]>) -> bool {
    turn(x, looped.map_or(0, <[f32]>::len)).is_some()
}

/// Takes a sound apart if it has a clear pitch. `x` is its points as they were and `looped` what it goes on with, and `made`
/// those that it got instead, `up` for each, with room for the loop after them.
pub fn take_apart(x: &[f32], looped: Option<&[f32]>, made: &[f32], up: usize) -> Option<Tones> {
    let around_loop = looped.map_or(0, <[f32]>::len);
    let end = x.len() * up;
    if made.len() < end + 2 * around_loop * up {
        return None;
    }
    let (period, around_it) = turn(x, around_loop)?;
    let period = period * up as f64;
    let n = ((period / 2.0 - 0.01) as usize).clamp(1, MOST);
    let made = &made[..end + 2 * around_loop * up];
    let hop = period / 2.0;
    let mut rows: Vec<Row> = (0..(end as f64 / hop) as usize + 2).map(|i| around(made, i as f64 * hop, 2.0, period, n)).map(short).collect();
    // Where the window reaches over the end, the sudden stop would be taken for a part of the sound, and be heard for as
    // long as it rings. So there it is as it last was, only as loud as what is left.
    let whole = if looped.is_some() { rows.len() - 1 } else { ((end as f64 - period) / hop) as usize };
    let mut before = level(made, whole as f64 * hop, period).unwrap_or(0.0).max(1e-9);
    for i in whole + 1..rows.len() {
        let now = level(made, i as f64 * hop, period).unwrap_or(before);
        let by = (now / before).min(1.0) as f32;
        before = now.max(1e-9);
        rows[i] = rows[i - 1].iter().map(|c| (c.0 * by, c.1 * by)).collect();
    }
    let mut turning = None;
    if let Some((turns, own)) = around_it {
        let (len, own) = ((around_loop * up) as f64, own * up as f64);
        let count = (len / hop).ceil();
        let aside = TAU * (end as f64 / own - end as f64 / period).fract();
        let rows: Vec<Row> = (0..count as usize).map(|j| {
            let row = around(made, end as f64 + j as f64 * len / count, 2.0, own, n);
            // Counted from where the first part leaves it.
            row.into_iter().enumerate().map(|(k, (a, b))| (a, b, (aside * k as f64).sin_cos())).map(|(a, b, (s, c))| (a * c - b * s, a * s + b * c)).collect()
        }).map(short).collect();
        turning = Some((rows, turns as usize));
    }
    // Nobody hears the last ones of most sounds.
    let power = |rows: &[Row], k: usize| rows.iter().map(|r| f64::from(r[k].0 * r[k].0 + r[k].1 * r[k].1)).sum::<f64>() / rows.len() as f64;
    let share = |k: usize| power(&rows, k) + turning.as_ref().map_or(0.0, |t| power(&t.0, k));
    let all: f64 = (1..=n).map(share).sum();
    let last = (1..=n).rev().find(|&k| share(k) > WEAK * all).unwrap_or(1);
    rows.iter_mut().chain(turning.iter_mut().flat_map(|t| &mut t.0)).for_each(|r| r.truncate(last + 1));
    let reel = |rows: Vec<Row>| Reel { rows, rest: Vec::new() };
    let mut t = Tones { period, start: made[..hop as usize].to_vec(), drift: drift(&rows[..=whole]), first: reel(rows), looped: turning.map(|(rows, turns)| (reel(rows), turns)) };
    // Whatever that did not catch.
    let gains = vec![1.0; last + 1];
    let same = t.beginning(end, 1.0, 0.0, &gains);
    t.first.rest = made.iter().zip(same).map(|(v, y)| v - y).collect();
    if around_loop > 0 {
        let same = t.turning(around_loop * up, end, &gains);
        if let Some((r, _)) = &mut t.looped {
            r.rest = made[end..].iter().zip(same).map(|(v, y)| v - y).collect();
        }
    }
    Some(t)
}

/// How loud `x` is around a place, within a turn to each side, if it goes on there for at least half a turn.
fn level(x: &[f32], at: f64, period: f64) -> Option<f64> {
    let from = (at - period).max(0.0) as usize;
    let near = x.get(from..((at + period) as usize).min(x.len())).filter(|x| x.len() as f64 > period / 2.0)?;
    let (sum, all) = near.iter().enumerate().fold((0.0, 0.0), |(sum, all), (i, &v)| {
        let w = (std::f64::consts::PI * ((from + i) as f64 - at) / period / 2.0).cos().powi(2);
        (sum + w * f64::from(v).powi(2), all + w)
    });
    Some((sum / f64::max(all, 1e-9)).sqrt())
}

/// Notes shorter than this many points are made by one alone, longer ones by so many at once.
const ALONE: usize = 20_000;
const HANDS: usize = 4;

fn short(row: Vec<(f64, f64)>) -> Row {
    row.into_iter().map(|(a, b)| (a as f32, b as f32)).collect()
}

/// Plays `n` points of overtones. `own` is the row where each point is, and `turned` how many turns there were before it.
/// `ahead` is how much further each overtone is to turn from row to row than it does, if it is to at all.
fn play(rows: &[Row], round: bool, n: usize, gains: &[f32], ahead: &[f64], own: impl Fn(f64) -> f64 + Sync, turned: impl Fn(f64) -> f64 + Sync) -> Vec<f32> {
    let size = (FINE * (gains.len() - 1)).next_power_of_two().max(64);
    let row_at = |row: usize| if round { row % rows.len() } else { row.min(rows.len() - 1) };
    // One turn of a row, with a point before it and two after.
    let turn = |row: usize| -> Vec<f32> {
        let mut half = vec![(0.0, 0.0); size / 2];
        for (k, ((h, c), g)) in half.iter_mut().zip(&rows[row_at(row)]).zip(gains).enumerate() {
            let g = f64::from(*g) * if k == 0 { 1.0 } else { 0.5 };
            let (a, b) = (f64::from(c.0) * g, f64::from(c.1) * g);
            *h = match ahead.get(k).filter(|a| **a != 0.0) {
                Some(by) => { let (s, c) = (by * row as f64).sin_cos(); (a * c - b * s, a * s + b * c) }
                None => (a, b),
            };
        }
        let x = from_spectrum(&half);
        (0..size + 3).map(|i| x[(i + size - 1) % size] as f32).collect()
    };
    // A song waits for this. Every point is found by itself, so it does not matter who finds it.
    let part = |points: std::ops::Range<usize>| {
        let mut row = own(points.start as f64) as usize;
        let (mut now, mut next) = (turn(row), turn(row + 1));
        points.map(|i| {
            let own = own(i as f64);
            while row < own as usize {
                row += 1;
                now = std::mem::replace(&mut next, turn(row + 1));
            }
            let at = turned(i as f64).fract() * size as f64;
            let (k, t) = ((at as usize).min(size - 1), at.fract() as f32);
            let read = |x: &[f32]| {
                let [a, b, c, d] = [x[k], x[k + 1], x[k + 2], x[k + 3]];
                b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)))
            };
            let part = (own - row as f64) as f32;
            read(&now) * (1.0 - part) + read(&next) * part
        }).collect::<Vec<f32>>()
    };
    if n < ALONE {
        return part(0..n);
    }
    let (part, urgency, share) = (&part, crate::urgent::Urgency::mine(), n.div_ceil(HANDS));
    std::thread::scope(|s| {
        let others: Vec<_> = (1..HANDS).map(|h| s.spawn(move || {
            urgency.take();
            part((h * share).min(n)..((h + 1) * share).min(n))
        })).collect();
        let mut all = part(0..share);
        for o in others {
            all.extend(o.join().unwrap_or_else(|e| std::panic::resume_unwind(e)));
        }
        all
    })
}

impl Tones {
    pub fn loops(&self) -> bool {
        self.looped.is_some()
    }

    fn beginning(&self, n: usize, hurry: f64, more: f64, gains: &[f32]) -> Vec<f32> {
        let hop = self.period / 2.0;
        let last = (self.first.rows.len() - 1) as f64;
        // `more` whole turns than it had, spread over all of it.
        let turn = 1.0 / self.period + more / n.max(1) as f64;
        // Rows that lie closer together or further apart must not make any overtone higher or lower.
        let ahead: Vec<f64> = if hurry == 1.0 { Vec::new() } else {
            let rows = n as f64 * hurry / hop;
            // The loop goes on where the sample leaves it, so before that each has whole turns more or less.
            let whole = |all: f64| if self.looped.is_some() { TAU * (all / TAU).round() } else { all };
            self.drift.iter().map(|d| whole(d * (1.0 / hurry - 1.0) * rows) / rows).collect()
        };
        play(&self.first.rows, false, n, gains, &ahead, |i| (i * hurry / hop).min(last), |i| i * turn)
    }

    /// Its loop, after `end` points of the sample.
    fn turning(&self, n: usize, end: usize, gains: &[f32]) -> Vec<f32> {
        let Some((r, turns)) = &self.looped else { return Vec::new() };
        let before = (end as f64 / self.period).fract();
        play(&r.rows, true, n, gains, &[], |i| i * r.rows.len() as f64 / n as f64, |i| before + i * *turns as f64 / n as f64)
    }

    /// As many points to a turn as it had, and as many in all as the note is long. After the first part comes the loop, if
    /// it has one; where that begins is told too.
    pub fn note(&self, how: &Freely) -> (Vec<f32>, usize) {
        let rows = || self.first.rows.iter().chain(self.looped.iter().flat_map(|l| &l.0.rows));
        let tilt = |k: usize| 10f64.powf((how.tilt * (k.max(1) as f64).log2()).clamp(-FAR, FAR) / 20.0) as f32;
        let mut gains: Vec<f32> = (0..self.first.rows[0].len()).map(tilt).collect();
        if how.tilt != 0.0 {
            // It is as loud as it was, whatever its colour.
            let power = |gains: &dyn Fn(usize) -> f32| rows().flat_map(|r| r.iter().enumerate().skip(1)).map(|(k, c)| f64::from((c.0 * c.0 + c.1 * c.1) * gains(k) * gains(k))).sum::<f64>();
            let even = (power(&|_| 1.0) / power(&|k| gains[k]).max(1e-12)).sqrt() as f32;
            gains.iter_mut().for_each(|g| *g *= even);
        }
        let old = self.first.rest.len();
        let (mut held, mut more) = (old as f64 / how.hurry, 0.0);
        if self.looped.is_some() {
            // The loop goes on in the middle of a turn, and always the same one.
            more = ((held - old as f64) / self.period).round();
            held = old as f64 + more * self.period;
        }
        let held = held.round() as usize;
        let ring = if self.looped.is_some() { 0 } else { how.ring as usize };
        // `more` turns fit exactly into the points that were added, but for the rounding.
        let more = if self.looped.is_some() { old as f64 / self.period + more - held as f64 / self.period } else { 0.0 };
        let hurry = old as f64 / held.max(1) as f64;
        let mut y = self.beginning(held + ring, hurry, more * (held + ring) as f64 / held.max(1) as f64, &gains);
        // What is left keeps its pitch, for it may have one of its own, and comes when the overtones do that it belongs to:
        // each turn of the note takes that of the sample which is as far on its way, a whole number of turns away. Left where
        // it was, the hiss of a stroke would be heard alone, before or after its tone. It stops softly if the note rings on.
        let away = |turn: usize| {
            let at = (turn as f64 * self.period).min(held as f64);
            ((at * hurry - at) / self.period).round() * self.period
        };
        let rest = |i: usize, away: f64| {
            let from = (i as f64 + away).round().max(0.0) as usize;
            let end = if ring == 0 { 1.0 } else { (old.saturating_sub(from) as f32 / SOFT).min(1.0) };
            self.first.rest.get(from).map_or(0.0, |r| r * end)
        };
        let (mut turn, mut now, mut next) = (0, away(0), away(1));
        for (i, y) in y.iter_mut().enumerate().take(held.max(old)) {
            let at = i as f64 / self.period;
            while at >= (turn + 1) as f64 {
                turn += 1;
                (now, next) = (next, away(turn + 1));
            }
            *y += if now == next { rest(i, now) } else {
                let (s, c) = (std::f64::consts::FRAC_PI_2 * (at - turn as f64)).sin_cos();
                rest(i, now) * c as f32 + rest(i, next) * s as f32
            };
        }
        // It begins as it did. Another colour of what the windows saw before it had begun would make it begin with a step.
        for (i, (y, was)) in y.iter_mut().zip(&self.start).enumerate() {
            let t = (std::f64::consts::FRAC_PI_2 * i as f64 / self.start.len() as f64).cos().powi(2) as f32;
            *y += (was - *y) * t;
        }
        let by = 10f64.powf(-3.0 / ring.max(1) as f64);
        let mut loud = 1.0;
        for (i, y) in y[held..].iter_mut().enumerate() {
            loud *= by;
            *y *= (loud * (10.0 * (1.0 - i as f64 / ring as f64)).clamp(0.0, 1.0)) as f32;
        }
        if let Some((r, _)) = &self.looped {
            y.extend(self.turning(r.rest.len(), old, &gains).iter().zip(&r.rest).map(|(y, r)| y + r));
        }
        (y, held)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TURNED: f64 = 61.3;

    /// Something like a string: overtones that die away the faster the higher they are, in 8 bits.
    fn string(len: usize) -> Vec<f32> {
        (0..len).map(|i| {
            let (at, long) = (i as f64 / TURNED, i as f64 / 6000.0);
            let y: f64 = (1..12).map(|k| (TAU * k as f64 * at + k as f64).sin() * 0.45 / k as f64 * (-long * (1.0 + 0.4 * k as f64)).exp()).sum();
            (y * 128.0).round() as f32 / 128.0
        }).collect()
    }

    fn hiss(len: usize) -> Vec<f32> {
        let mut seed = 5u32;
        (0..len).map(|_| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            0.4 * (seed as i32 as f32 / i32::MAX as f32)
        }).collect()
    }

    fn power(x: &[f32]) -> f64 {
        x.iter().map(|v| f64::from(v * v)).sum::<f64>()
    }

    fn db(a: f64, b: f64) -> f64 {
        10.0 * (a / b).log10()
    }

    fn off(a: &[f32], b: &[f32]) -> f64 {
        db(power(&a.iter().zip(b).map(|(a, b)| a - b).collect::<Vec<_>>()), power(b))
    }

    #[test]
    fn put_together_again_it_is_the_same() {
        let x = string(6000);
        let t = take_apart(&x, None, &x, 1).unwrap();
        assert!((t.period / TURNED - 1.0).abs() < 1e-3);
        let (y, first) = t.note(&Freely::NOT);
        assert!((y.len(), first) == (6000, 6000) && off(&y, &x) < -120.0 && db(power(&t.first.rest), power(&x)) < -30.0);
        // With a loop that has whole turns, or nearly.
        for from in [2000, 4038] {
            let made = [&x[..], &x[from..], &x[from..], &x[from..]].concat();
            let t = take_apart(&x, Some(&x[from..]), &made, 1).unwrap();
            let (y, first) = t.note(&Freely::NOT);
            assert!((y.len(), first) == (6000 + 6000 - from, 6000) && off(&y, &made[..y.len()]) < -110.0, "{}", off(&y, &made[..y.len()]));
        }
    }

    #[test]
    fn time_and_colour_are_what_was_asked_for() {
        let x = string(6000);
        let t = take_apart(&x, None, &x, 1).unwrap();
        let bright = |y: &[f32]| y.windows(2).map(|w| f64::from(w[1] - w[0]).powi(2)).sum::<f64>() / power(y);
        for hurry in [0.4, 1.0, 2.5] {
            let (y, first) = t.note(&Freely { hurry, tilt: 0.0, ring: 0.0 });
            assert_eq!((y.len(), first), ((6000.0 / hurry).round() as usize, y.len()));
            // As strong at each place of its way as the sample was there, and with the same turn.
            for part in 1..7 {
                let at = |len: usize| (len * part / 10)..(len * part / 10 + 613);
                let level = db(power(&y[at(y.len())]), power(&x[at(6000)]));
                assert!(level.abs() < if hurry > 1.0 { 1.5 } else { 0.8 }, "{hurry} {part}: {level}");
            }
        }
        let level = |tilt| {
            let (y, _) = t.note(&Freely { hurry: 1.0, tilt, ring: 0.0 });
            (db(power(&y), power(&x)), db(bright(&y), bright(&x)))
        };
        let (soft, strong) = (level(-3.0), level(3.0));
        assert!(soft.0.abs() < 0.3 && strong.0.abs() < 0.3 && soft.1 < -2.0 && strong.1 > 2.0, "{soft:?} {strong:?}");
    }

    #[test]
    fn it_ends_softly_and_a_loop_goes_on_without_a_click() {
        let x = string(5000);
        let sudden = |y: &[f32]| y.windows(3).map(|w| (w[0] - 2.0 * w[1] + w[2]).abs()).fold(0.0, f32::max);
        let t = take_apart(&x, None, &x, 1).unwrap();
        for hurry in [0.6, 1.0, 1.7] {
            let (y, _) = t.note(&Freely { hurry, tilt: -1.0, ring: 3000.0 });
            let end = (5000.0 / hurry).round() as usize;
            assert!(y.len() == end + 3000 && y[y.len() - 1].abs() < 1e-3 && sudden(&y[end - 300..]) < sudden(&y[..end - 300]));
            assert!(db(power(&y[end..end + 613]) , power(&y[end - 613..end])) > -20.0);
        }
        // 31 turns are 1900.3 points.
        let from = x.len() - 1900;
        let made = [&x[..], &x[from..], &x[from..], &x[from..], &x[from..]].concat();
        let t = take_apart(&x, Some(&x[from..]), &made, 1).unwrap();
        for (hurry, tilt) in [(0.6, 0.0), (0.9, 2.0), (1.3, -2.0), (1.0, 1.0)] {
            let (y, first) = t.note(&Freely { hurry, tilt, ring: 3000.0 });
            assert_eq!(y.len() - first, 1900);
            // Where the loop begins, and where it begins again. The sample is a little sudden there too.
            let twice = [&y[..], &y[first..]].concat();
            let (seams, usual) = ([first, y.len()].map(|s| sudden(&twice[s - 20..s + 20])), sudden(&twice[first + 100..y.len() - 100]));
            let was = sudden(&made[x.len() - 20..x.len() + 20]) / sudden(&made[x.len() + 100..x.len() + 1800]);
            println!("{hurry} {tilt}: {:.2} {:.2}, it was {was:.2}", seams[0] / usual, seams[1] / usual);
            assert!(seams.iter().all(|s| *s < (1.5 * was).max(1.5) * usual));
        }
    }

    /// A sample that has nearly died away when it stops. The step at its end was once taken for a part of the sound, and came
    /// again with every turn for as long as the note rang.
    #[test]
    fn the_step_at_the_end_does_not_ring_on() {
        let sudden = |y: &[f32]| y.windows(3).map(|w| (w[0] - 2.0 * w[1] + w[2]).abs()).fold(0.0, f32::max);
        for (len, gone) in [(4000, 4300.0), (4021, 1e9), (4040, 4041.0)] {
            // A bass whose overtones are gone long before it is.
            let x: Vec<f32> = (0..len).map(|i| (1..20).map(|k| (TAU * f64::from(k * i) / TURNED).sin() as f32 * 0.5 / k as f32 * (-f64::from(k * i) / 3000.0).exp() as f32).sum::<f32>() * (1.0 - f64::from(i) / gone).min(0.1) as f32 * 10.0).collect();
            let t = take_apart(&x, None, &x, 1).unwrap();
            for hurry in [0.6, 1.0, 1.5] {
                let (y, end) = t.note(&Freely { hurry, tilt: 1.0, ring: 3000.0 });
                let (near, after) = (&y[end - 300..end], &y[end + 1..]);
                println!("{len} {gone} {hurry}: {:.2} as sudden, {:.1} dB", sudden(after) / sudden(near), db(power(&after[..150]), power(&near[..150])));
                assert!(sudden(after) < 1.1 * sudden(near) && power(&after[..150]) < 1.1 * power(&near[..150]), "{len} {gone} {hurry}");
            }
        }
    }

    /// A soft note, a strong one and one of another speed begin like the sample, and not with a step of their own.
    #[test]
    fn it_begins_as_the_sample_did() {
        let sudden = |y: &[f32]| [&[0.0; 3][..], &y[..30]].concat().windows(3).map(|w| (w[0] - 2.0 * w[1] + w[2]).abs()).fold(0.0, f32::max);
        // It comes in within 40 points.
        let x: Vec<f32> = (0..4000).map(|i| (1..9).map(|k| (TAU * f64::from(k * i) / TURNED + f64::from(k)).cos() as f32 * 0.4 / k as f32).sum::<f32>() * (i as f32 / 40.0).min(1.0) * (-(i as f32) / 2000.0).exp()).collect();
        let t = take_apart(&x, None, &x, 1).unwrap();
        for (hurry, tilt) in [(1.0, -3.0), (1.0, 2.0), (0.6, 1.0), (1.6, -1.0)] {
            let (y, _) = t.note(&Freely { hurry, tilt, ring: 3000.0 });
            println!("{hurry} {tilt}: {:.2} as sudden, from {:.3}", sudden(&y) / sudden(&x), y[0]);
            assert!(sudden(&y) < 2.0 * sudden(&x) && (y[0] - x[0]).abs() < 1e-3, "{hurry} {tilt}");
        }
    }

    /// It is struck again on the way, and the hiss of that stroke comes when its tone does, however fast the note goes.
    #[test]
    fn strokes_come_with_their_tone() {
        const AGAIN: usize = 2400;
        let mut seed = 5u32;
        let x: Vec<f32> = (0..5000).map(|i| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let since = (if i < AGAIN { i } else { i - AGAIN }) as f32;
            let tone: f32 = (1..6).map(|k| (TAU * f64::from(k * i as u32) / TURNED).sin() as f32 * 0.4 / k as f32).sum();
            tone * (0.8 + 0.2 * (-since / 500.0).exp()) + 0.05 * (seed as i32 as f32 / i32::MAX as f32) * (-since / 60.0).exp()
        }).collect();
        // What changes from point to point is the hiss.
        let bright = |y: &[f32]| y.windows(4).map(|w| w[0] - 3.0 * w[1] + 3.0 * w[2] - w[3]).collect::<Vec<_>>();
        let t = take_apart(&x, None, &x, 1).unwrap();
        for hurry in [0.6, 1.0, 1.5] {
            let (y, _) = t.note(&Freely { hurry, tilt: 0.0, ring: 3000.0 });
            let b = bright(&y[1000..]);
            let (at, there) = b.chunks(100).map(power).enumerate().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
            let there = db(there, power(&bright(&x[AGAIN..AGAIN + 103])));
            // Where it was in the sample there is nothing now, but what is there anyway.
            let left = if hurry == 1.0 { -99.0 } else { db(power(&bright(&y[AGAIN..AGAIN + 103])), power(&bright(&y[AGAIN - 300..AGAIN - 197]))) };
            println!("{hurry}: again at {} for {:.0}, {there:.1} dB, and {left:.1} dB where it was", 1000 + at * 100, AGAIN as f64 / hurry);
            assert!((1050.0 + at as f64 * 100.0 - AGAIN as f64 / hurry).abs() < 160.0 && there.abs() < 6.0 && left < 1.0, "{hurry}");
        }
    }

    /// Two notes have a long turn in common, or nearly, and are taken for overtones of that. They must stay as far apart.
    #[test]
    fn a_chord_stays_in_tune() {
        let long = [61.3, 43.35];
        let x: Vec<f32> = (0..6000).map(|i| long.iter().map(|l| (TAU * f64::from(i) / l).sin() as f32 * 0.3).sum()).collect();
        let t = take_apart(&x, None, &x, 1).unwrap();
        for hurry in [0.6, 0.8, 1.0, 1.4] {
            let (y, _) = t.note(&Freely { hurry, tilt: 0.0, ring: 0.0 });
            let part = &y[500..3500];
            for l in long {
                let strong = |cents: f64| {
                    let turn = TAU / l * (cents / 1200.0).exp2();
                    let (a, b) = part.iter().enumerate().map(|(i, v)| (f64::from(*v), (turn * i as f64).sin_cos())).fold((0.0, 0.0), |(a, b), (v, (s, c))| (a + v * s, b + v * c));
                    a.hypot(b) * 2.0 / part.len() as f64
                };
                let best = (-40..=40).map(f64::from).max_by(|a, b| strong(*a).total_cmp(&strong(*b))).unwrap();
                println!("{l} points, {hurry}: {best} cents off, {:.2} strong", strong(best));
                assert!(best.abs() <= 4.0 && (0.24..0.36).contains(&strong(best)));
            }
        }
    }

    #[test]
    fn only_a_clear_tone_is_taken_apart() {
        let x = string(6000);
        let some = |x: &[f32], l: Option<&[f32]>| take_apart(x, l, &[x, l.unwrap_or(&[]), l.unwrap_or(&[])].concat(), 1).is_some();
        assert!(some(&x, None) && some(&x, Some(&x[2000..])));
        let mixed: Vec<f32> = x.iter().zip(hiss(6000)).map(|(a, b)| a * 0.5 + b).collect();
        // One note after the other. Both at once is a chord, see above.
        let other: Vec<f32> = (0..6000).map(|i| (TAU * f64::from(i) / 43.35).sin() as f32 * 0.3).collect();
        let row = [&x[..3000], &other[..3000]].concat();
        for (i, bad) in [&[][..], &[0.0; 9000], &[1.0; 9000], &[f32::NAN; 9000], &[f32::INFINITY; 9000], &[1e30; 9000], &hiss(9000), &mixed, &row, &x[..500]].iter().enumerate() {
            assert!(!some(bad, None), "{i}");
        }
        // A loop that is no whole turns, one of silence, and none at all.
        assert!(!some(&x, Some(&x[..35])) && !some(&x, Some(&x[..3])));
        some(&x, Some(&[0.0; 613]));
        some(&x, Some(&[f32::NAN; 613]));
        some(&x, Some(&[]));
        assert!(take_apart(&x, None, &x[..5000], 1).is_none());
    }
}
