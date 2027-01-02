//! A sound with a clear pitch, taken apart into its overtones so that a synthesizer can play it.
//!
//! A sample that is played lower gets slower and duller, as a tape does, and no instrument is like that. Here the strength
//! of each overtone is found from moment to moment, and what is left when they are taken away. Put together again as they
//! were, that is the sample to the last point. At another pitch the overtones go with the note, and time does not.
use super::dsp::{fft, from_spectrum};
use super::many::{COMES, Many, Place, bottom};
use super::restore::pitch;
use std::f64::consts::TAU;
use std::ops::Range;
use std::sync::Arc;

/// Points in a sample that is worth it, and points in a turn.
const LONG: Range<usize> = 600..100_000;
const TURN: Range<f64> = 6.0..400.0;
/// How many turns there must be, and how much may be left over, as a share of the power. Noise leaves two thirds.
const TURNS: f64 = 10.0;
const LEFT: f64 = 0.04;
/// Most overtones that are looked for, and how weak the last ones may be against the whole, as a share of the power.
const MOST: usize = 512;
const WEAK: f64 = 1e-9;
/// Most that an overtone may lose or win where a note is softer, higher or lower than usual, in dB. A loss is heard as a
/// blanket over the song, so there is little of it.
const DARKER: f64 = 0.8;
const BRIGHTER: f64 = 2.0;
/// Points over which something small ends.
const SOFT: f32 = 256.0;
/// So many points before a sample stops suddenly, its treble already rings from that.
const STOPS: f32 = 1024.0;
/// Points under one turn of the highest overtone.
const FINE: usize = 16;

/// Turns that are enough for a loop, for with whole ones no speed fits exactly, and the most rounds for that.
const ENOUGH: f64 = 200.0;
const ROUNDS: f64 = 8.0;

/// How strong each overtone is, as a complex number. The first is what does not turn at all.
pub(super) type Row = Vec<(f32, f32)>;

/// A stretch of sound.
#[derive(Clone)]
pub(super) struct Reel {
    pub rows: Vec<Row>,
    /// What is no overtone.
    pub rest: Vec<f32>,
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

/// Rows to each side of the join of a loop that see it, and so many a loop must have for something to be done about it.
pub(super) const SEES: usize = 2;
/// A sound whose first overtone is so much weaker than its strongest, in dB, is a chord. Those that were looked at have -21 to -55,
/// and bells, pianos and basses with a weak one down to -15.
const CHORD: f64 = -20.0;
/// Hz of a bass, and from where on nobody would call it one.
const BASS: [f32; 2] = [100.0, 250.0];
const ROWS: usize = 12;

/// How much louder one row of a loop is than another, at most, and one side of its join than the other, in dB. A stroke that
/// comes again, or a rhythm, is the composer's own.
const EVEN: [f64; 2] = [8.0, 2.5];

/// How a loop goes round without a leap.
struct Round {
    /// Turns of the tone on the way, which need not be whole ones.
    turns: f64,
    /// What each overtone has to do so that it ends where it began: how much further it turns, and by how much it gets
    /// louder, as a logarithm.
    turn: Vec<f64>,
    louder: Vec<f64>,
    /// How far it turns by itself from one row to the next.
    steady: Vec<f64>,
    /// Over which share of the loop they turn further. Each turns by an angle of its own, and while it does, they do not meet any more
    /// as they did: the edge that a pulse has in each turn is smeared. So where there is one, it is done soon.
    over: f64,
}

fn polar(c: (f32, f32)) -> (f64, f64) {
    (f64::from(c.0).hypot(f64::from(c.1)), f64::from(c.1).atan2(f64::from(c.0)))
}

/// Turns each overtone by so many turns of the tone.
fn turned(row: &mut Row, by: f64) {
    for (k, c) in row.iter_mut().enumerate() {
        let (s, r) = (TAU * (by * k as f64).fract()).sin_cos();
        let (a, b) = (f64::from(c.0), f64::from(c.1));
        *c = ((a * r - b * s) as f32, (a * s + b * r) as f32);
    }
}

/// The parts of a turn by which the whole tone `b` is ahead of `a`, near a guess, if there are `apart` rows between them.
fn ahead(a: &Row, b: &Row, steady: &[f64], apart: f64, guess: f64) -> f64 {
    let all: Vec<(f64, f64, f64)> = a.iter().zip(b).zip(steady).enumerate().skip(1).map(|(k, ((a, b), d))| {
        let ((a, from), (b, to)) = (polar(*a), polar(*b));
        (k as f64, (a * b).sqrt(), to - from - apart * d)
    }).collect();
    let fits = |by: f64| all.iter().map(|(k, size, off)| size * (off - TAU * k * by).cos()).sum::<f64>();
    (-300..=300).map(|i| guess + f64::from(i) / 2000.0).max_by(|a, b| fits(*a).total_cmp(&fits(*b))).unwrap_or(guess)
}

/// On the way from one row to another that is `apart` rows further on.
fn between(a: &Row, b: &Row, part: f64, apart: f64, steady: &[f64]) -> Row {
    a.iter().zip(b).zip(steady).enumerate().map(|(k, ((a, b), d))| {
        if k == 0 { return (a.0 + (b.0 - a.0) * part as f32, 0.0) }
        let ((a, from), (b, to)) = (polar(*a), polar(*b));
        let off = (to - from - apart * d) / TAU;
        let size = a.max(1e-9).powf(1.0 - part) * b.max(1e-9).powf(part);
        let (s, c) = (from + part * (apart * d + TAU * (off - off.round()))).sin_cos();
        ((size * c) as f32, (size * s) as f32)
    }).collect()
}

impl Round {
    /// Does so much of it, `at` rows after the beginning of a loop that has `count`. It gets louder from its middle on, and
    /// `some` of that.
    fn go(&self, row: &mut Row, at: f64, count: f64, some: f64) {
        let way = ((at - SEES as f64) / count).max(0.0);
        // All of it is done where the loop ends. In a hurry it begins and ends softly.
        let turned = if self.over >= 1.0 { way } else {
            let end = 1.0 - 2.0 * SEES as f64 / count;
            let t = ((way - end) / self.over + 1.0).clamp(0.0, 1.0);
            end * t * t * (3.0 - 2.0 * t)
        };
        for ((c, turn), louder) in row.iter_mut().zip(&self.turn).zip(&self.louder).skip(1) {
            let (s, r) = (turn * turned).sin_cos();
            let by = (louder * (way - 0.5) * some).exp();
            let (a, b) = (f64::from(c.0) * by, f64::from(c.1) * by);
            *c = ((a * r - b * s) as f32, (a * s + b * r) as f32);
        }
    }
}

/// Joins a loop. Few were cut after whole turns, so the tone leaps with each round, and one hears that: it is what tells a
/// sample from an instrument. Here the tone just turns on, and what else has changed on the way changes back little by little.
/// The rows are for `turns` turns, but `really` so many go by. `over` is for `Round`.
fn join(rows: &mut [Row], turns: f64, really: f64, over: f64) -> Option<Round> {
    const MOST: f64 = 1.4;
    let count = rows.len();
    if count < ROWS {
        return None;
    }
    let (last, first) = (count - SEES, SEES);
    let loud: Vec<f64> = rows[first..=last].iter().map(|r| 10.0 * (r.iter().skip(1).map(|c| f64::from(c.0 * c.0 + c.1 * c.1)).sum::<f64>() + 1e-12).log10()).collect();
    let (low, high) = loud.iter().fold((f64::MAX, f64::MIN), |(l, h), v| (l.min(*v), h.max(*v)));
    if !(high - low <= EVEN[0]) || (loud[0] - loud[loud.len() - 1]).abs() > EVEN[1] {
        return None;
    }
    let across = 2.0 * SEES as f64;
    let mut slow = |by: f64| rows.iter_mut().enumerate().for_each(|(j, r)| turned(r, by * j as f64 / count as f64));
    slow(turns - really);
    let more = {
        let steady = drift(&rows[first..=last]);
        ahead(&rows[last], &rows[first], &steady, across, 0.0)
    };
    let mut slow = |by: f64| rows.iter_mut().enumerate().for_each(|(j, r)| turned(r, by * j as f64 / count as f64));
    slow(more);
    let steady = drift(&rows[first..=last]);
    let (turn, louder) = steady.iter().enumerate().map(|(k, d)| {
        let ((a, from), (b, to)) = (polar(rows[last][k]), polar(rows[first][k]));
        if k == 0 || a.min(b) < 1e-7 { return (0.0, 0.0) }
        let off = (to - from - across * d) / TAU;
        (TAU * (off - off.round()), (b / a).ln().clamp(-MOST, MOST))
    }).unzip();
    let round = Round { turns: really - more, turn, louder, steady, over };
    (first..=last).for_each(|j| round.go(&mut rows[j], j as f64, count as f64, 1.0));
    // Those that saw the join are on the way from one side to the other.
    let sides = [rows[last].clone(), rows[first].clone()];
    for i in 1..2 * SEES {
        rows[(last + i) % count] = between(&sides[0], &sides[1], i as f64 / across, across, &round.steady);
    }
    Some(round)
}

/// New hiss over a loop that has none of its own any more.
pub struct Fresh {
    /// It goes round, and its first point belongs to the first one of the loop.
    pub hiss: Vec<f32>,
    /// Over so many points before the loop it comes in, for there the old one fades out.
    pub comes: usize,
}

#[derive(Clone)]
pub struct Tones {
    /// Points in a turn.
    period: f64,
    /// The first half turn as it was.
    start: Vec<f32>,
    /// Rows half a turn apart.
    pub(super) first: Reel,
    /// So many of them are the sample's own. If it rings out for longer, that tells nothing about it.
    pub(super) own: usize,
    /// It is struck once more on its way, as where a drum was recorded with a bass. When that comes is a part of the song's rhythm.
    pub(super) again: bool,
    /// How far each overtone of those turns by itself between two rows.
    drift: Vec<f64>,
    /// The loop and how many turns it has. Its rows lie evenly, and after the last comes the first.
    pub(super) looped: Option<(Reel, usize)>,
    /// If the loop was joined anew: how many turns of the tone it has, and how far each overtone turns by itself between two rows.
    pub(super) joined: Option<(f64, Vec<f64>)>,
    /// If the sound was given without the hiss of its loop: what is to be heard instead.
    fresh: Option<Arc<Fresh>>,
}

/// What `Tones::fuller` has to know about a sound.
pub struct Opens {
    /// How much of all that it does, 0..=1.
    much: f64,
    /// It has hardly any overtones.
    pure: bool,
    /// How sure it is of each that it is a tone and no hiss.
    sure: Vec<f64>,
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

/// Looks for the overtones of a sound at one place after another, over whole turns, so that none of them disturbs another.
///
/// One after the other they would take most of the time that a song needs to begin. Here all are found at once, though no
/// Fourier transform has so many points as there are in some turns: turned back and forth ever faster, they come out of a
/// filter one by one (Bluestein's method).
pub(super) struct Finder {
    period: f64,
    turns: f64,
    /// Overtones that are wanted.
    n: usize,
    /// How far each point is turned before the filter and after it: by half its square.
    faster: Vec<(f64, f64)>,
    /// The spectrum of the filter.
    filter: Vec<(f64, f64)>,
    /// The soft window has one wave. That is how far it is after so many points.
    wave: Vec<(f64, f64)>,
}

impl Finder {
    /// `period` points are a turn, and it looks at so many `turns` at a time. A soft window needs two or more.
    pub fn new(period: f64, turns: f64, n: usize) -> Self {
        let most = (turns.max(1.0) * period) as usize + 3;
        let size = (most + n + 1).next_power_of_two();
        let faster: Vec<(f64, f64)> = (0..most.max(n + 1)).map(|i| (TAU * ((i * i) as f64 % (2.0 * period) / (2.0 * period))).sin_cos()).map(|(s, c)| (c, -s)).collect();
        let mut filter = vec![(0.0, 0.0); size];
        for (i, v) in faster.iter().enumerate() {
            let back = (v.0 / size as f64, -v.1 / size as f64);
            if i <= n {
                filter[i] = back;
            }
            if (1..most).contains(&i) {
                filter[size - i] = back;
            }
        }
        fft(&mut filter, false);
        let wave = (0..most).map(|i| (TAU * i as f64 / (turns * period)).sin_cos()).map(|(s, c)| (c, s)).collect();
        Self { period, turns, n, faster, filter, wave }
    }

    /// The overtones around a place, as complex numbers. Where there is no room for the window, a hard one takes the nearest single turn.
    pub fn around(&self, x: &[f32], at: f64) -> Vec<(f64, f64)> {
        let half = self.turns * self.period / 2.0;
        let end = x.len() as f64 - 1.0;
        if at - half >= 0.0 && at + half <= end {
            let (from, to) = ((at - half).ceil() as usize, (at + half) as usize);
            let (sin, cos) = (TAU * (from as f64 - at) / (2.0 * half)).sin_cos();
            return self.under(x, from, self.wave[..=to - from].iter().map(|w| 0.5 + 0.5 * (w.0 * cos - w.1 * sin)));
        }
        let begin = (at - self.period / 2.0).clamp(0.0, (end + 1.0 - self.period).max(0.0));
        let (from, to) = (begin.floor() as usize, ((begin + self.period).ceil() as usize).min(x.len() - 1));
        // Those at the ends only count for as much of them as lies inside.
        self.under(x, from, (from..=to).map(|i| (i as f64 - begin + 1.0).min(begin + self.period - i as f64).clamp(0.0, 1.0)))
    }

    /// Those of what lies under a window that begins at `first`.
    fn under(&self, x: &[f32], first: usize, window: impl Iterator<Item = f64>) -> Vec<(f64, f64)> {
        let times = |a: (f64, f64), b: (f64, f64)| (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0);
        let mut z = vec![(0.0, 0.0); self.filter.len()];
        let mut all = 0.0;
        for (((z, x), w), f) in z.iter_mut().zip(&x[first..]).zip(window).zip(&self.faster) {
            let v = f64::from(*x) * w;
            *z = (v * f.0, v * f.1);
            all += w;
        }
        fft(&mut z, false);
        z.iter_mut().zip(&self.filter).for_each(|(z, f)| *z = times(*z, *f));
        fft(&mut z, true);
        // They have turned since the beginning of the sound, the second twice as far as the first.
        let (s, c) = (TAU * (first as f64 % self.period / self.period)).sin_cos();
        let (step, mut turned, all) = ((c, -s), (1.0, 0.0), f64::max(all, 1e-9));
        z.truncate(self.n + 1);
        for (k, (z, f)) in z.iter_mut().zip(&self.faster).enumerate() {
            let v = times(times(*z, *f), turned);
            *z = if k == 0 { (v.0 / all, 0.0) } else { (2.0 * v.0 / all, 2.0 * v.1 / all) };
            turned = times(turned, step);
        }
        z
    }
}

/// How much is left of a sound, as a share, when its overtones are taken away that change slowly.
fn left(x: &[f32], period: f64) -> f64 {
    let n = ((period / 2.0 - 0.01) as usize).clamp(1, MOST);
    let finder = Finder::new(period, 4.0, n);
    let rows: Vec<_> = (0..=(x.len() as f64 / period) as usize + 1).map(|i| finder.around(x, (i as f64 * period).min(x.len() as f64 - 1.0))).collect();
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
/// those that it got instead, `up` for each, with room for the loop after them. Without a loop there may be more of them: then it
/// rings out after its end, and all of that is played.
pub fn take_apart(x: &[f32], looped: Option<&[f32]>, made: &[f32], up: usize) -> Option<Tones> {
    let around_loop = looped.map_or(0, <[f32]>::len);
    let end = if looped.is_some() { x.len() * up } else { made.len().max(x.len() * up) };
    if made.len() < end + 2 * around_loop * up {
        return None;
    }
    let (period, around_it) = turn(x, around_loop)?;
    let period = period * up as f64;
    let n = ((period / 2.0 - 0.01) as usize).clamp(1, MOST);
    let made = &made[..end + 2 * around_loop * up];
    let hop = period / 2.0;
    let finder = Finder::new(period, 2.0, n);
    let mut rows: Vec<Row> = (0..(end as f64 / hop) as usize + 2).map(|i| finder.around(made, i as f64 * hop)).map(short).collect();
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
    let top = (period / up as f64 / 2.0) as usize;
    // Where nothing is made anew they may stay where they are, and it only counts that there are any. One right after the beginning
    // comes when it should at any pace, to a few thousandths of a second.
    let strokes_out = |rows: &mut [Row]| {
        let clear = if above_it(top, n) { without_strokes(rows, sure(top), n) } else { without_strokes(&mut rows.to_vec(), sure(top), n) };
        clear.is_some_and(|i| i as f64 * hop > (EARLY * up) as f64)
    };
    // Before anything is looked for in what they leave, or twice as many rows would see each stroke.
    let mut again = strokes_out(&mut rows[..=whole]);
    // What the rows lack is looked for in what they leave, once more: tones that beat change between two rows.
    let still = vec![1.0; n + 1];
    let same = play(&rows, false, end, &still, (&[], 0), |i| i / hop, |i| i / period);
    let lacks: Vec<f32> = made.iter().zip(&same).map(|(v, y)| v - y).collect();
    for (i, row) in rows.iter_mut().enumerate().take((whole + 1).saturating_sub(SEES)).skip(SEES) {
        add(row, finder.around(&lacks, i as f64 * hop));
    }
    let mut turning = None;
    if let Some((turns, own)) = around_it {
        let (len, own) = ((around_loop * up) as f64, own * up as f64);
        let count = (len / hop).ceil();
        let place = |j: usize| end as f64 + j as f64 * len / count;
        // The tone keeps its own pitch to the end of the loop. Looked at as if it had whole turns, its high overtones would
        // be missed in part.
        let mut rows: Vec<Row> = (0..=count as usize).map(|j| short(finder.around(made, place(j)))).collect();
        let from = &made[end..end + around_loop * up];
        let read = |rows: &[Row]| play(rows, false, from.len(), &still, (&[], 0), |i| i * count / len, |i| (end as f64 + i) / period);
        let leaves = |rows: &[Row]| from.iter().zip(read(rows)).map(|(v, y)| v - y).collect::<Vec<f32>>();
        let lacks = leaves(&rows).repeat(3);
        for (j, row) in rows.iter_mut().enumerate() {
            // It lies elsewhere in this one, so it has turned less.
            let mut more = short(finder.around(&lacks, place(j) - end as f64 + len));
            turned(&mut more, (len - end as f64) / period);
            row.iter_mut().zip(more).for_each(|(r, m)| *r = (r.0 + m.0, r.1 + m.1));
        }
        let rest = leaves(&rows);
        rows.pop();
        rows.iter_mut().enumerate().for_each(|(j, r)| turned(r, j as f64 * len / count * (1.0 / period - 1.0 / own)));
        turning = Some((rows, turns as usize, rest));
    }
    // Nobody hears the last ones of most sounds.
    let power = |rows: &[Row], k: usize| rows.iter().map(|r| f64::from(r[k].0 * r[k].0 + r[k].1 * r[k].1)).sum::<f64>() / rows.len() as f64;
    let share = |k: usize| power(&rows, k) + turning.as_ref().map_or(0.0, |t| power(&t.0, k));
    let all: f64 = (1..=n).map(share).sum();
    let last = (1..=n).rev().find(|&k| share(k) > WEAK * all).unwrap_or(1);
    rows.iter_mut().chain(turning.iter_mut().flat_map(|t| &mut t.0)).for_each(|r| r.truncate(last + 1));
    let reel = |rows: Vec<Row>| Reel { rows, rest: Vec::new() };
    let own = rows.len().min(((x.len() * up) as f64 / hop) as usize + 2);
    let whole = whole.min(own - 1);
    again |= strokes_out(&mut rows[..=whole]);
    let mut t = Tones { period, start: made[..hop as usize].to_vec(), drift: drift(&rows[..=whole]), first: reel(rows), own, again, looped: None, joined: None, fresh: None };
    // Whatever that did not catch.
    let gains = vec![1.0; last + 1];
    let same = t.beginning(end, 1.0, 0.0, &gains);
    t.first.rest = made.iter().zip(same).map(|(v, y)| v - y).collect();
    if let Some((rows, turns, rest)) = turning {
        // The points of what is left count from how the tone itself went on.
        t.looped = Some((Reel { rows, rest }, turns));
        // The sample has gone round once before, or the loop is another sound. What was made of the two may differ in its top.
        let all = |v: &[f32]| v.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>();
        let l = looped.unwrap_or_default();
        if x.len() >= l.len() && x[x.len() - l.len()..].iter().zip(l).map(|(a, b)| f64::from(a - b).powi(2)).sum::<f64>() < LEFT * all(l) {
            t.join(end, top);
        }
        if t.joined.is_none() {
            let same = t.turning(around_loop * up, end, &gains);
            if let Some((r, _)) = &mut t.looped {
                r.rest = made[end..].iter().zip(same).map(|(v, y)| v - y).collect();
            }
        }
    }
    let until = ((whole as f64 * hop) as usize).min(end);
    t.go_on_above(top, n, whole, (&made[..until], &made[end..end + around_loop * up]));
    Some(t)
}

/// Whether there is room for more overtones, up to `most`, above the sample's `own`.
fn above_it(own: usize, most: usize) -> bool {
    most > own + 1 && own >= 1
}

/// The last of the sample's `own` overtones that no recorder has dulled.
fn sure(own: usize) -> usize {
    ((own as f64 * SURE) as usize).max(1)
}

/// Which overtones up to the last of the `sure` ones tell how strong it is around one: the first and the last.
fn near(k: usize, sure: usize) -> (usize, usize) {
    let (from, to) = (((k as f64 * 0.75) as usize).max(1), ((k as f64 * 1.25) as usize).clamp(1, sure));
    (from.min(to), to)
}

/// A stroke is one on the way after so many points of the sample, and belongs to the beginning before that.
const EARLY: usize = 400;

/// Takes strokes out of the overtones above the first `sure`, up to the one with number `most`, so that they stay in what is left,
/// where they are. Those overtones are made anew, as strong as they were but not as they turned, and what was one point in time
/// would become hiss before and after it. Tells where the last one is that anybody hears in the whole sound.
fn without_strokes(rows: &mut [Row], sure: usize, most: usize) -> Option<usize> {
    /// A stroke is so much louder than what is around, in dB, and for fewer rows than this: the window is two turns wide, so
    /// no more than four see it.
    const LOUDER: f64 = 6.0;
    const ROWS: usize = 5;
    /// And it is one point in time: more than half of its power lies in this part of a turn. A bright beginning that dies away is none.
    const POINT: usize = 8;
    /// Hiss has points like that too. A drum is louder than nearly all of the sound by so many dB, and no softer than this against
    /// the loudest part of it. And so many rows before the end one hears where the sample was cut.
    const CLEAR: f64 = 5.0;
    const HEARD: f64 = -40.0;
    const END: usize = 12;
    // The first turn stays as it was, see `go_on_above`.
    let Some(rows) = rows.get_mut(SEES..).filter(|r| r.len() >= ROWS) else { return None };
    // How strong each row is, and what lasts there for so many rows.
    let levels = |rows: &[Row], from: usize, to: usize| -> Vec<(f64, f64)> {
        let power: Vec<f64> = rows.iter().map(|r| r.iter().take(to + 1).skip(from).map(|c| size(c).powi(2)).sum::<f64>() + 1e-15).collect();
        let lasting: Vec<f64> = power.windows(ROWS).map(|w| w.iter().copied().fold(f64::MAX, f64::min)).collect();
        power.iter().enumerate().map(|(i, p)| (*p, lasting[(i + 1).saturating_sub(ROWS)..=i.min(lasting.len() - 1)].iter().copied().fold(0.0, f64::max))).collect()
    };
    let point = |row: &Row| {
        let size = (2 * POINT * (most + 1)).next_power_of_two();
        let mut half = vec![(0.0, 0.0); size / 2];
        half.iter_mut().zip(row).skip(sure + 1).for_each(|(h, c)| *h = (f64::from(c.0), f64::from(c.1)));
        let turn: Vec<f64> = from_spectrum(&half).into_iter().map(|v| v * v).collect();
        let mut part: f64 = turn[..size / POINT].iter().sum();
        let mut loudest = part;
        for i in 0..size {
            part += turn[(i + size / POINT) % size] - turn[i];
            loudest = loudest.max(part);
        }
        loudest > 0.5 * turn.iter().sum::<f64>()
    };
    // How strong the new ones are made is read from those just below, too.
    let below = near(sure, sure).0;
    let (top, edge) = (levels(rows, sure + 1, most), levels(rows, below, sure));
    let clear = {
        let mut usual: Vec<f64> = top.iter().map(|t| t.0).collect();
        usual.sort_by(f64::total_cmp);
        let loudest = rows.iter().map(|r| r.iter().skip(1).map(|c| size(c).powi(2)).sum::<f64>()).fold(0.0, f64::max);
        (usual[usual.len() * 9 / 10] * 10f64.powf(CLEAR / 10.0)).max(loudest * 10f64.powf(HEARD / 10.0))
    };
    let (mut i, mut last) = (0, None);
    while i < rows.len() {
        let end = (i..rows.len()).find(|j| top[*j].0 <= top[*j].1).unwrap_or(rows.len());
        // The row in the middle of it tells what it is. Those beside it see only an edge, and any edge looks like a point.
        let best = (i..end).max_by(|a, b| (top[*a].0 / top[*a].1).total_cmp(&(top[*b].0 / top[*b].1)));
        if best.is_some_and(|j| top[j].0 > 10f64.powf(LOUDER / 10.0) * top[j].1 && point(&rows[j])) {
            last = best.filter(|j| top[*j].0 > clear && j + END < rows.len()).map(|j| j + SEES).or(last);
            for j in i..end {
                let [below_it, above_it] = [edge[j], top[j]].map(|(power, around)| (around / power).sqrt() as f32);
                rows[j].iter_mut().enumerate().skip(below).for_each(|(k, c)| {
                    let by = if k > sure { above_it } else { below_it };
                    *c = (c.0 * by, c.1 * by);
                });
            }
        }
        i = end + 1;
    }
    last
}

/// The share of the sample's own overtones that no recorder has dulled, and from which share on they tell how it goes on.
const SURE: f64 = 0.8;
const TELLS: f64 = 0.4;
/// How fast overtones fall above that, as a power of their number: at least as in a sawtooth, at most as after a filter with
/// four poles, and if there are too few to tell.
const FALLS: std::ops::RangeInclusive<f64> = 1.0..=5.0;
const USUALLY: f64 = 2.0;
/// An overtone that is weaker than this against the strongest, as a share of the power, may be hiss.
const PLAIN: f64 = 3e-5;

/// Overtones that go on from those of a tone meet once in each turn, as in a sawtooth. What the old player put above a dark
/// bass did not: it was everywhere in the turn. Were it to meet, the bass would tick. When each overtone begins at the square of
/// its number times this, in half turns, no part of the turn has much more of them than another, whichever of them one hears.
const GOLDEN: f64 = 0.618_033_988_749_895;
/// From here on its treble comes in strokes, see `Tones::strokes`. Hiss and choirs have 2 or less, a sawtooth far more.
const STROKES: f64 = 2.6;
/// So many times as high as the last plain overtone, the plain ones do not tell any more where one is in its turn.
const FAR: usize = 4;

/// How far the tone of a row has turned since another, by its overtones up to `plain`. The first tells it roughly, and each of the
/// others more closely.
fn turned_since(row: &Row, then: &Row, plain: usize) -> f64 {
    let (mut place, mut sure) = (0.0, 1e-30);
    for (k, (a, b)) in row.iter().zip(then).enumerate().take(plain + 1).skip(1) {
        let [a, b] = [a, b].map(|c| (f64::from(c.0), f64::from(c.1)));
        let (re, im) = (a.0 * b.0 + a.1 * b.1, a.1 * b.0 - a.0 * b.1);
        let k = k as f64;
        let off = im.atan2(re) - k * place;
        let weight = k * k * re.hypot(im);
        sure += weight;
        place += (off - TAU * (off / TAU).round()) / k * weight / sure;
    }
    place
}

/// How sure it is that a sound goes on with all its even overtones, and with all its odd ones, each 0..=1, by how strong those up to
/// `sure` are. A sawtooth has all of them and a square wave the odd ones. But a bell or a glass has three or four far apart, and
/// nothing between them, and that is what sounds clear in it. Filled up, it was a transistor radio.
fn filled(power: impl Fn(usize) -> f64, sure: usize) -> [f64; 2] {
    /// How many of them there are where nobody would call it filled, and where it is, as a share.
    const MANY: [f32; 2] = [0.45, 0.65];
    /// Fewer than this tell nothing by themselves.
    const LEAST: usize = 4;
    /// As many to each side, of its own kind and of the other, are what it is held against.
    const SIDE: usize = 4;
    let power: Vec<f64> = (0..=sure).map(|k| if k == 0 { 0.0 } else { power(k) }).collect();
    let from = (sure / 4).max(1);
    let share = |kind: usize| {
        let all: Vec<f64> = (from..=sure).filter(|k| k % 2 == kind).map(|k| {
            let near = &power[k.saturating_sub(SIDE).max(1)..=(k + SIDE).min(sure)];
            // Against what would be there if all were alike. A pulse has hills and valleys, so half of that is enough.
            (2.0 * power[k] / (near.iter().sum::<f64>() / near.len() as f64).max(1e-30)).min(1.0)
        }).collect();
        (all.iter().sum::<f64>() / all.len().max(1) as f64, all.len())
    };
    let (even, odd) = (share(0), share(1));
    let sure = |s: f64| f64::from(super::dsp::smoothstep(MANY[0], MANY[1], s as f32));
    if even.1.min(odd.1) < LEAST { [sure(even.0.min(odd.0)); 2] } else { [sure(even.0), sure(odd.0)] }
}

/// How an overtone turns that no recorder can be trusted with.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Turns {
    /// The sample has it, and as strong as it should be, so it is left alone.
    AsItDid,
    /// With the two whose numbers make up its own.
    AsTheOthers,
    /// Like the one of the same kind in the highest octave that is sure, turned on as far as the tone has: then its edges stay where they are.
    WithTheEdge,
    /// So that no part of the turn has more of them than another. This is how far it has turned anyway.
    Evenly(f64),
}

/// The overtones above the first `own`, up to the one with number `most`. What a sample played on the old computers has there
/// are mirror images of its bass. The instrument's own went on as they fell below, and `falls` tells how fast that was. But where
/// a sample ends dark, that is far less than anybody ever heard of the song, so they are at least as strong as what was there.
/// The first `plain` are strong enough to tell how they turn. Those that hardly rise above the hiss turn at random, and what
/// follows them would tremble. `turns` tells how each of them goes, and `place` is how far the tone has turned.
/// `edged` is the highest octave that is sure, see `calm`, and `edge_at` is where its edge is, see `beside`.
/// `filled` is how many of the even ones there are, and of the odd ones: see `filled`.
/// Told is how much stronger each was heard than it would have gone on by itself, and what it is.
fn above(row: &mut Row, own: usize, most: usize, (falls, filled): (f64, [f64; 2]), plain: usize, turns: &[Turns], (place, edge_at, edged): (f64, f64, &[(f64, f64)])) -> Vec<(f64, f64, f64)> {
    let sure = sure(own);
    let size = |c: &(f32, f32)| f64::from(c.0).hypot(f64::from(c.1));
    // How strong it is around an overtone.
    let near = |row: &Row, k: usize| {
        let (from, to) = near(k, sure);
        (row[from..=to].iter().enumerate().map(|(i, c)| (size(c) * ((from + i) as f64 / k as f64).powf(falls)).powi(2)).sum::<f64>() / (to - from + 1) as f64).sqrt()
    };
    row.resize(most + 1, (0.0, 0.0));
    let mut heard = heard(row, own, most);
    (sure + 1..=own).for_each(|k| heard[k] = size(&row[k]));
    let edge = near(row, sure);
    let mut more = vec![(0.0, 0.0, 0.0); most + 1];
    let level: Vec<f64> = (0..=sure).map(|k| if k == 0 { 1.0 } else { near(row, k).max(1e-12) }).collect();
    let mut all: Vec<(f64, f64)> = row[..=plain.clamp(1, sure)].iter().zip(&level).map(|(c, l)| (f64::from(c.0) / l, f64::from(c.1) / l)).collect();
    // Two overtones turn together as fast as the one whose number is their sum. So it stays in tune, and beats as they do.
    for k in all.len()..=most {
        let (a, b) = (all[k / 2], all[k - k / 2]);
        let (re, im) = (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0);
        let much = re.hypot(im).max(1e-12);
        // As strong as either, and never far from the usual.
        let by = much.sqrt().min(1.5) / much;
        all.push((re * by, im * by));
    }
    // Where strong overtones stand beside weak ones, what lies between the two is less than both together. What was heard is given
    // back in full. What nobody heard is a guess, and stays that much more careful.
    let usual = around(&all.iter().map(|c| c.0 * c.0 + c.1 * c.1).collect::<Vec<f64>>(), sure, most);
    for k in sure + 1..=most {
        let (re, im) = all[k];
        let goes_on = edge * (k as f64 / sure as f64).powf(-falls) * filled[k % 2];
        let loud = goes_on.max(heard[k] / usual[k].sqrt().max(0.05));
        more[k] = (heard[k].powi(2) - goes_on.powi(2), re * loud, im * loud);
        row[k] = match turns.get(k).copied().unwrap_or(Turns::AsTheOthers) {
            Turns::AsItDid => continue,
            // What little is uncertain in the first ones would be many times as much up here. The tone itself is surer.
            Turns::Evenly(_) if k > FAR * plain => {
                let (sin, cos) = (std::f64::consts::PI * GOLDEN * (k * k) as f64 + k as f64 * place).sin_cos();
                let loud = loud * re.hypot(im);
                ((cos * loud) as f32, (sin * loud) as f32)
            }
            Turns::Evenly(usual) => {
                let (sin, cos) = (std::f64::consts::PI * GOLDEN * (k * k) as f64 - usual).sin_cos();
                (((re * cos - im * sin) * loud) as f32, ((re * sin + im * cos) * loud) as f32)
            }
            Turns::AsTheOthers => ((re * loud) as f32, (im * loud) as f32),
            Turns::WithTheEdge => {
                let up = (k - sure).div_ceil(octave(sure)) * octave(sure);
                let (sin, cos) = (up as f64 * (place + edge_at)).sin_cos();
                let (c, loud) = (edged[k - up + octave(sure) - 1 - sure], loud / level[k - up]);
                let (re, im) = (c.0 * loud, c.1 * loud);
                ((re * cos - im * sin) as f32, (re * sin + im * cos) as f32)
            }
        };
    }
    more
}

/// How many overtones there are in the highest octave of the first `sure`. Always even, so that even ones stand for even ones.
fn octave(sure: usize) -> usize {
    (sure / 4 * 2).max(1)
}

/// The highest octave of the first `sure` in each of these rows, without what trembles in it: the rounding of 8 bits lies close below it,
/// and laid above the top of the sample again and again it would be hiss between the tones. A few rows are taken together, each turned
/// back by as much as the tone went on. `places` is how far it has turned, and `round` is for a loop.
fn calm(rows: &[&Row], places: &[f64], sure: usize, round: bool) -> Vec<Vec<(f64, f64)>> {
    /// Rows to each side. Two oscillators that beat against each other do it much slower than that.
    const WIDE: usize = 3;
    let (n, from) = (rows.len(), sure - octave(sure) + 1);
    (0..n).map(|i| {
        let mut sum = vec![(0.0, 0.0); octave(sure)];
        for d in 0..=2 * WIDE {
            let (at, w) = (i as i64 + d as i64 - WIDE as i64, 1.0 - (d as f64 - WIDE as f64).abs() / (WIDE + 1) as f64);
            let j = at.rem_euclid(n as i64) as usize;
            if !round && at != j as i64 { continue }
            for (k, s) in sum.iter_mut().enumerate() {
                let (sin, cos) = ((from + k) as f64 * (places[i] - places[j])).sin_cos();
                let c = rows[j][from + k];
                let (re, im) = (f64::from(c.0), f64::from(c.1));
                *s = (s.0 + w * (re * cos - im * sin), s.1 + w * (re * sin + im * cos));
            }
        }
        // As strong as it was.
        let was: f64 = rows[i][from..=sure].iter().map(|c| size(c).powi(2)).sum();
        let by = (was / sum.iter().map(|s| s.0 * s.0 + s.1 * s.1).sum::<f64>().max(1e-30)).sqrt();
        sum.iter().map(|s| (s.0 * by, s.1 * by)).collect()
    }).collect()
}

/// How far beside the tone the edge lies in each turn, where the overtones of the highest octave meet, in radians. All rows tell it together.
fn beside(rows: &[&Row], places: &[f64], sure: usize) -> f64 {
    let wide = octave(sure);
    let size = (16 * wide).next_power_of_two();
    let mut all = vec![0.0; size];
    for (row, place) in rows.iter().zip(places) {
        let mut x = vec![(0.0, 0.0); size];
        for (k, x) in (sure + 1 - wide..=sure).zip(&mut x) {
            let (sin, cos) = (k as f64 * place).sin_cos();
            let (re, im) = (f64::from(row[k].0), f64::from(row[k].1));
            *x = (re * cos + im * sin, im * cos - re * sin);
        }
        fft(&mut x, false);
        all.iter_mut().zip(&x).for_each(|(a, x)| *a += x.0 * x.0 + x.1 * x.1);
    }
    let top = (0..size).fold(0, |a, b| if all[b] > all[a] { b } else { a });
    let [a, b, c] = [size - 1, 0, 1].map(|d| all[(top + d) % size]);
    let off = if a + c < 2.0 * b { 0.5 * (a - c) / (a - 2.0 * b + c) } else { 0.0 };
    TAU * (top as f64 + off) / size as f64
}

/// What these are on the average, half an octave to either side of each one above the first `own`, up to the one with number `most`.
fn around(of: &[f64], own: usize, most: usize) -> Vec<f64> {
    let mut sums = vec![0.0; most + 2];
    for k in own + 1..=most {
        sums[k + 1] = sums[k] + of[k];
    }
    (0..=most).map(|k| {
        let wide = std::f64::consts::SQRT_2;
        let (from, to) = (((k as f64 / wide) as usize).max(own + 1), ((k as f64 * wide) as usize).min(most));
        if k <= own || from > to { 0.0 } else { (sums[to + 1] - sums[from]) / (to + 1 - from) as f64 }
    }).collect()
}

/// By how much each turn of a sound is sharper than those before and after it, in dB. One that stands out ticks.
fn stands_out(y: &[f32], turn: f64) -> Vec<f64> {
    /// An edge is narrower than one part of so many.
    const PARTS: f64 = 10.0;
    let mut sums = vec![0.0; y.len() + 1];
    y.iter().enumerate().for_each(|(i, v)| sums[i + 1] = sums[i] + f64::from(v * v));
    let wide = ((turn / PARTS) as usize).max(1);
    // Wherever in the turn that part lies. With borders that stand still, an edge that crosses one would seem softer. Nothing comes
    // before the first turn, and it stays as it was.
    let turns: Vec<f64> = (1..).map(|t| [f64::from(t) - 0.5 / PARTS, f64::from(t) + 1.0 - 0.5 / PARTS].map(|t| (t * turn) as usize)).take_while(|t| t[1] + wide < sums.len())
        .map(|[from, to]| 10.0 * (from..to).map(|i| sums[i + wide] - sums[i]).fold(1e-30, f64::max).log10()).collect();
    // The first one that is asked has one before it that stays as it was, and two more.
    [0.0; 3].into_iter().chain(turns.windows(5).map(|w| {
        let mut near = [w[0], w[1], w[3], w[4]];
        near.sort_by(f64::total_cmp);
        (w[2] - near[2]).max(0.0)
    })).collect()
}

/// The same for the sample itself, for its beginning and for its loop.
fn stood_out(made: &[f32], looped: &[f32], turn: f64) -> [Vec<f64>; 2] {
    [made, looped].map(|y| stands_out(&y.windows(4).map(|w| w[3] - 3.0 * w[2] + 3.0 * w[1] - w[0]).collect::<Vec<f32>>(), turn))
}

/// From one row to the next a note goes straight over. An overtone that turns meanwhile is weaker halfway than at either end, by a
/// third of its power if it turns at random. Those that were `made` get that back.
fn as_strong_between(rows: &mut [Row], made: &[usize]) {
    for &k in made {
        let (with, all) = rows.windows(2).fold((0.0, 1e-30), |(with, all), w| {
            let [a, b] = [w[0][k], w[1][k]].map(|c| (f64::from(c.0), f64::from(c.1)));
            (with + a.0 * b.0 + a.1 * b.1, all + (a.0 * a.0 + a.1 * a.1 + b.0 * b.0 + b.1 * b.1) / 2.0)
        });
        let by = ((2.0 + (with / all).clamp(0.0, 1.0)) / 3.0).sqrt().recip() as f32;
        rows.iter_mut().for_each(|r| r[k] = (r[k].0 * by, r[k].1 * by));
    }
}

/// How strong each overtone above the first `own` was in what was heard, up to the one with number `most`. The images crowd around
/// some places and leave others empty, as no instrument does, so each stands for half an octave to either side.
fn heard(row: &Row, own: usize, most: usize) -> Vec<f64> {
    // In a sound that falls by 6 dB an octave these are all alike.
    let flat: Vec<f64> = row.iter().enumerate().map(|(k, c)| f64::from(c.0 * c.0 + c.1 * c.1) * (k * k) as f64).collect();
    let mut all: Vec<f64> = around(&flat, own, most).iter().enumerate().map(|(k, v)| v.sqrt() / k.max(1) as f64).collect();
    // Shared out like that, together they are still as strong.
    let was: f64 = row.iter().skip(own + 1).map(|c| f64::from(c.0 * c.0 + c.1 * c.1)).sum();
    let by = (was / all.iter().map(|v| v * v).sum::<f64>().max(1e-30)).sqrt();
    all.iter_mut().for_each(|v| *v *= by);
    all
}

impl Tones {
    /// How much its treble, up to the overtone with number `own` and from that number by `down` on, comes in strokes, one or two in each turn: the mean square of its power
    /// against the square of its mean power. It is less than 2 when the overtones turn as they like.
    fn strokes(&self, own: usize, down: usize) -> f64 {
        /// The fewest overtones that can tell, and so many rows are looked at.
        const LEAST: usize = 8;
        const LOOKS: usize = 24;
        let own = own.min(self.telling(0).map(Vec::len).min().unwrap_or(1) - 1);
        let from = (own / down).max(1);
        if own < from + LEAST {
            return 0.0;
        }
        let rows: Vec<&Row> = self.telling(SEES).collect();
        let size = (2 * own).next_power_of_two();
        let mut told: Vec<f64> = rows.iter().step_by(rows.len().div_ceil(LOOKS).max(1)).map(|row| {
            // With nothing on the other side, its size is how strong it is from point to point.
            let mut x = vec![(0.0, 0.0); size];
            for (x, c) in x[from..=own].iter_mut().zip(&row[from..=own]) {
                *x = (f64::from(c.0), f64::from(c.1));
            }
            fft(&mut x, true);
            let (mean, square) = x.iter().map(|v| v.0 * v.0 + v.1 * v.1).fold((1e-30, 0.0), |(m, s), p| (m + p, s + p * p));
            square * size as f64 / (mean * mean)
        }).collect();
        if told.is_empty() {
            return 0.0;
        }
        let middle = told.len() / 2;
        *told.select_nth_unstable_by(middle, f64::total_cmp).1
    }

    /// The rows that tell what the sound is like, but for so many at its beginning.
    fn telling(&self, but: usize) -> impl Iterator<Item = &Row> {
        self.first.rows[..self.own].iter().skip(but).chain(self.looped.iter().flat_map(|l| &l.0.rows))
    }

    /// How much further a turn of a note stands out from those around it than it did in the sample, with the overtones up to `most`: see
    /// `stood_out`. It is played as a note is, for between two rows an edge may be softer than at either, and then it depends on where
    /// in its turn a note comes past. Where the sample ends and the note rings out is looked at by itself.
    fn ticks(&self, most: usize, [was, was_looped]: &[Vec<f64>; 2]) -> f64 {
        /// So many rows are looked at, and so many around the end.
        const LOOKS: usize = 240;
        const AROUND: usize = 12;
        /// A note that is higher or lower than the sample goes on slower or faster, turn for turn.
        const PACES: [f64; 2] = [1.0, 0.7];
        // How fast the slope of the slope changes: that is what a tick is heard by.
        let gains: Vec<f32> = (0..=most).map(|k| (k as f32 / most as f32).powi(3)).collect();
        let of = |rows: &[Row], hop: f64, turn: f64, pace: f64, was: &[f64]| {
            let rows = &rows[..rows.len().min(LOOKS)];
            if rows.len() < ROWS {
                return 0.0;
            }
            let last = (rows.len() - 1) as f64;
            let ahead: Vec<f64> = drift(rows).iter().map(|d| d * (1.0 / pace - 1.0)).collect();
            let is = stands_out(&play(rows, false, (last * hop / pace) as usize, &gains, (&ahead, 0), |i| (i * pace / hop).min(last), |i| i / turn), turn);
            is.iter().enumerate().map(|(t, is)| {
                let t = (t as f64 * pace) as usize;
                is - was.iter().take(t + 2).skip(t.saturating_sub(1)).copied().fold(0.0, f64::max)
            }).fold(0.0, f64::max)
        };
        let first = &self.first.rows[..self.own.min(self.first.rows.len())];
        // From the beginning of a turn, which is two rows.
        let from = self.own.saturating_sub(AROUND).max(SEES) & !1;
        let end = self.first.rows.get(from..(self.own + AROUND).min(self.first.rows.len())).unwrap_or_default();
        let most = PACES.iter().map(|p| {
            let looped = self.looped.as_ref().map_or(0.0, |(l, turns)| of(&l.rows, l.rest.len() as f64 / l.rows.len() as f64, l.rest.len() as f64 / *turns as f64, *p, was_looped));
            of(first, self.period / 2.0, self.period, *p, was).max(looped)
        }).fold(0.0, f64::max);
        most.max(of(end, self.period / 2.0, self.period, 1.0, was.get(from / 2..).unwrap_or_default()))
    }

    /// Gives it the overtones above the sample's `own`, up to `most`. The sound ends after `whole` rows. `made` is the sample itself, and
    /// then its loop, as fine as this.
    fn go_on_above(&mut self, own: usize, most: usize, whole: usize, (made, looped): (&[f32], &[f32])) {
        /// An overtone that is less steady than this from one row to the next, as a share, turns at random.
        const STEADY: f64 = 0.8;
        /// By so many dB a turn may stand out further than it did in the sample. Basses that are as they should be come to 1.2, and those
        /// that were heard to tick to 2 and more.
        const SHARPER: f64 = 1.5;
        if !above_it(own, most) {
            return;
        }
        let power = |k: usize| {
            self.telling(0).map(|r| r.get(k).map_or(0.0, |c| f64::from(c.0 * c.0 + c.1 * c.1))).sum::<f64>().max(1e-18)
        };
        // A straight line through what is known, in octaves.
        let [from, to] = [TELLS, SURE].map(|s| ((own as f64 * s) as usize).max(1));
        let falls = if to < from + 3 { USUALLY } else {
            let points: Vec<(f64, f64)> = (from..=to).map(|k| ((k as f64).ln(), 0.5 * power(k).ln())).collect();
            let n = points.len() as f64;
            let (x, y) = points.iter().fold((0.0, 0.0), |s, p| (s.0 + p.0 / n, s.1 + p.1 / n));
            let (up, wide) = points.iter().fold((0.0, 0.0), |s, p| (s.0 + (p.0 - x) * (p.1 - y), s.1 + (p.0 - x).powi(2)));
            (-up / wide).clamp(*FALLS.start(), *FALLS.end())
        };
        let strongest = (1..=own).map(power).fold(0.0, f64::max);
        let plain = (1..=own).rev().find(|k| power(*k) > PLAIN * strongest).unwrap_or(1);
        // Without how it falls, or only the first ones would seem to be there.
        let falls = (falls, filled(|k| power(k) * (k as f64).powf(2.0 * falls), sure(own)));
        let count = self.looped.as_ref().map_or(1, |l| l.0.rows.len()) as f64;
        // The first turn stays as it was. Its end does not meet its beginning, and what makes that leap is in all overtones: the
        // sample leaves the turn there, so nobody hears it, but would if some of them were changed. A bass began with a hiss.
        self.first.rows.iter_mut().take(SEES).for_each(|r| r.resize(most + 1, (0.0, 0.0)));
        let first = |r: &Row| r[1].0.hypot(r[1].1);
        let then = self.first.rows.iter().skip(SEES).max_by(|a, b| first(a).total_cmp(&first(b))).cloned().unwrap_or_default();
        // Each begins at the same place all the time, or it would go out of tune where that changes.
        let mut more = vec![(0.0, 0.0, 0.0); most + 1];
        // Beside what the tone itself has turned, from one row to the next: how far, and how far if it always were as much.
        let mut steady = vec![(0.0, 0.0, 1e-30); most + 1];
        let mut before: Option<(f64, Vec<(f64, f64, f64)>)> = None;
        for row in self.telling(SEES) {
            let (place, new) = (turned_since(row, &then, plain), above(&mut row.clone(), own, most, falls, plain, &[], (0.0, 0.0, &[])));
            more.iter_mut().zip(&new).for_each(|(a, b)| *a = (a.0 + b.0, a.1 + b.1, a.2 + b.2));
            if let Some((was, old)) = &before {
                for (k, (s, (a, b))) in steady.iter_mut().zip(old.iter().zip(&new)).enumerate() {
                    let (sin, cos) = (k as f64 * (place - was)).sin_cos();
                    let (re, im) = (a.1 * b.1 + a.2 * b.2, a.1 * b.2 - a.2 * b.1);
                    *s = (s.0 + re * cos + im * sin, s.1 + im * cos - re * sin, s.2 + re.hypot(im));
                }
            }
            before = Some((place, new));
        }
        // One that has edges in each turn, also in its highest octave, keeps them above that. Hiss has none, so those are tones. But with two
        // voices that go past each other fast, some turns would be sharp and others dull, and the sharp ones would tick. That is seen
        // when it is done, and then it is done the other way.
        let was = (self.strokes(sure(own), 2) > STROKES).then(|| (self.first.clone(), self.looped.clone(), stood_out(made, looped, self.period)));
        let mut sharp = was.is_some();
        let edge_at = if sharp {
            let rows: Vec<&Row> = self.telling(SEES).collect();
            beside(&rows, &rows.iter().map(|r| turned_since(r, &then, plain)).collect::<Vec<_>>(), sure(own))
        } else { 0.0 };
        loop {
            // Worked out from many others, what is uncertain in each of them adds up. In a sound with an edge in each turn, that would be
            // sharp in some turns and dull in others, and the sharp ones would tick.
            let turns: Vec<Turns> = more.iter().zip(&steady).enumerate().map(|(k, ((more, re, im), s))| {
                // Nor is anything made up where it would fill what is empty: then the sample keeps what it has.
                if k <= own && *more > 0.0 || falls.1[k % 2] < 0.5 {
                    Turns::AsItDid
                } else if sharp {
                    Turns::WithTheEdge
                } else if k > FAR * plain || *more > 0.0 || s.0.hypot(s.1) < STEADY * s.2 {
                    Turns::Evenly(im.atan2(*re))
                } else {
                    Turns::AsTheOthers
                }
            }).collect();
            let from = self.first.rows.len().min(SEES);
            for (rows, round) in [(&mut self.first.rows[from..], false), (self.looped.as_mut().map_or(&mut [][..], |l| &mut l.0.rows), true)] {
                let places: Vec<f64> = rows.iter().map(|r| turned_since(r, &then, plain)).collect();
                // After the end of the sample a note goes on as it was last, and so does its edge.
                let whole = if round { rows.len() } else { self.own.saturating_sub(from).clamp(1, rows.len().max(1)).min(rows.len()) };
                let mut edged = if sharp { calm(&rows[..whole].iter().collect::<Vec<_>>(), &places[..whole], sure(own), round) } else { vec![Vec::new(); whole] };
                let strong = |r: &Row| r[sure(own) + 1 - octave(sure(own))..=sure(own)].iter().map(|c| f64::from(c.0 * c.0 + c.1 * c.1)).sum::<f64>();
                for i in whole..rows.len() {
                    let last = edged[whole - 1].clone();
                    let by = if sharp { (strong(&rows[i]) / strong(&rows[whole - 1]).max(1e-30)).sqrt() } else { 0.0 };
                    edged.push(last.iter().zip(sure(own) + 1 - octave(sure(own))..).map(|(c, k)| {
                        let (sin, cos) = (k as f64 * (places[i] - places[whole - 1])).sin_cos();
                        (by * (c.0 * cos - c.1 * sin), by * (c.0 * sin + c.1 * cos))
                    }).collect());
                }
                for ((r, place), edged) in rows.iter_mut().zip(&places).zip(&edged) {
                    above(r, own, most, falls, plain, &turns, (*place, edge_at, edged));
                }
            }
            let made: Vec<usize> = (sure(own) + 1..=most).filter(|k| more[*k].0 > 0.0 && turns[*k] != Turns::AsItDid).collect();
            as_strong_between(&mut self.first.rows[from..], &made);
            if let Some((r, _)) = &mut self.looped {
                as_strong_between(&mut r.rows, &made);
            }
            match &was {
                Some((first, looped, was)) if sharp => {
                    // Higher up on the keys fewer of them are heard, and in a soft note as well.
                    let each: Vec<f64> = (0..4).map(|o| most >> o).chain([own * 5 / 4]).filter(|m| *m > own).map(|m| self.ticks(m, was)).collect();
                    let is = each.iter().copied().fold(0.0, f64::max);
                    if is <= SHARPER { break }
                    (self.first, self.looped, sharp) = (first.clone(), looped.clone(), false);
                }
                _ => break,
            }
        }
        self.drift = drift(&self.first.rows[..=whole]);
        if let (Some((_, steady)), Some((r, _))) = (&mut self.joined, &self.looped) {
            *steady = drift(&r.rows).iter().map(|d| TAU * (d * count / TAU).round() / count).collect();
        }
    }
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

fn add(row: &mut Row, more: Vec<(f64, f64)>) {
    row.iter_mut().zip(more).for_each(|(r, m)| *r = (r.0 + m.0 as f32, r.1 + m.1 as f32));
}

fn short(row: Vec<(f64, f64)>) -> Row {
    row.into_iter().map(|(a, b)| (a as f32, b as f32)).collect()
}

/// Plays `n` points of overtones. `own` is the row where each point is, and `turned` how many turns there were before it.
/// `ahead` is how much further each overtone is to turn from row to row than it does, if it is to at all, and from which row on.
pub(super) fn play(rows: &[Row], round: bool, n: usize, gains: &[f32], (ahead, since): (&[f64], usize), own: impl Fn(f64) -> f64 + Sync, turned: impl Fn(f64) -> f64 + Sync) -> Vec<f32> {
    let size = (FINE * (gains.len() - 1)).next_power_of_two().max(64);
    let row_at = |row: usize| if round { row % rows.len() } else { row.min(rows.len() - 1) };
    // One turn of a row, with a point before it and two after.
    let turn = |row: usize| -> Vec<f32> {
        let mut half = vec![(0.0, 0.0); size / 2];
        for (k, ((h, c), g)) in half.iter_mut().zip(&rows[row_at(row)]).zip(gains).enumerate() {
            let g = f64::from(*g) * if k == 0 { 1.0 } else { 0.5 };
            let (a, b) = (f64::from(c.0) * g, f64::from(c.1) * g);
            *h = match ahead.get(k).filter(|a| **a != 0.0) {
                Some(by) => { let (s, c) = (by * row.saturating_sub(since) as f64).sin_cos(); (a * c - b * s, a * s + b * c) }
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

/// How strong an overtone is.
fn size(c: &(f32, f32)) -> f64 {
    f64::from(c.0).hypot(f64::from(c.1))
}

/// A note, and what several voices need to play it instead.
struct Pieces {
    note: Vec<f32>,
    /// Points until the key is let go, or the loop begins.
    held: usize,
    /// How loud it still is after that, if it has no loop.
    goes: Vec<f32>,
    /// What is no overtone in it, up to its loop.
    rest: Vec<f32>,
    /// How much stronger each overtone is than in the sample.
    gains: Vec<f32>,
    /// What `beginning` was told.
    more: f64,
}

/// A note for several voices.
pub struct Several {
    /// Its stroke, and what is no tone in it.
    pub note: Vec<f32>,
    /// What each of the voices plays.
    pub one: Vec<f32>,
    /// Where the loop of both begins.
    pub first: usize,
    pub places: Vec<Place>,
}

impl Tones {
    /// What `fuller` wants to know, if there is anything for it to do.
    pub fn opens(&self) -> Option<Opens> {
        /// All the others together have less than this share of a pure tone.
        const PURE: f64 = 0.01;
        let (much, count) = (f64::from(self.thin()), self.first.rows[0].len());
        if much <= 0.0 || count < 4 {
            return None;
        }
        let (mut mean, mut steady) = (vec![0.0; count], vec![(0.0, 0.0, 1e-30); count]);
        for rows in [&self.first.rows[SEES.min(self.own - 1)..self.own]].into_iter().chain(self.looped.iter().map(|l| &l.0.rows[..])) {
            for row in rows {
                mean.iter_mut().zip(row).for_each(|(m, c)| *m += size(c).powi(2));
            }
            for (a, b) in rows.iter().zip(&rows[1..]) {
                for (s, (a, b)) in steady.iter_mut().zip(a.iter().zip(b)) {
                    let [p, q] = [a, b].map(|c| (f64::from(c.0), f64::from(c.1)));
                    *s = (s.0 + p.0 * q.0 + p.1 * q.1, s.1 + p.0 * q.1 - p.1 * q.0, s.2 + size(a) * size(b));
                }
            }
        }
        // Hiss turns at random. It stays as strong as it is.
        let sure = steady.iter().map(|s| f64::from(super::dsp::smoothstep(0.6, 0.95, (s.0.hypot(s.1) / s.2) as f32))).collect();
        Some(Opens { much, pure: mean[2..].iter().sum::<f64>() < PURE * mean[1], sure })
    }

    /// The same with more overtones, for a note of `hz`. One that has hardly any gets a few soft ones, and otherwise the upper ones are
    /// lifted a little, as when a filter opens. There is most of it in the stroke.
    pub fn fuller(&self, Opens { much, pure, sure }: &Opens, hz: f64) -> Self {
        /// How strong those of a pure tone are, from the second on, and how much more in the stroke, in dB.
        const SOFT: [(f64, f64); 5] = [(-22.0, 2.0), (-30.0, 3.0), (-37.0, 3.5), (-43.0, 4.0), (-48.0, 4.0)];
        /// How much they are lifted three octaves above the first, always and more in the stroke, in dB, and the most, as octaves.
        const LIFT: [f64; 2] = [4.0, 1.5];
        const MOST: f64 = 3.6;
        /// Turns until the stroke has settled, more or less, and rows over which all this comes in.
        const SETTLES: f64 = 80.0;
        const COMES: f64 = 16.0;
        /// Hz of an overtone up to which it stays as it is, and from where on all this is for it. Those of a deep bass lie in the bottom of
        /// the song themselves, and that is to be as strong as the composer made it.
        const LOW: [f32; 2] = [200.0, 400.0];
        /// From here on there is less, for the ear finds it sharp: so many dB an octave.
        const HIGH: f64 = 4000.0;
        const LESS: f64 = 4.0;
        let mut new = self.clone();
        let place: Vec<(f64, f64)> = (0..self.first.rows[0].len()).map(|k| {
            let at = k as f64 * hz;
            (f64::from(super::dsp::smoothstep(LOW[0], LOW[1], at as f32)), LESS * (at / HIGH).max(1.0).log2())
        }).collect();
        let high = |k: usize| (k as f64).log2().min(MOST) / 3.0;
        let change = |row: &mut Row, stroke: f64, comes: f64| {
            let one = size(&row[1]).max(1e-12);
            let turn = (f64::from(row[1].0) / one, f64::from(row[1].1) / one);
            let (mut re, mut im) = turn;
            for (k, c) in row.iter_mut().enumerate().skip(2) {
                (re, im) = (re * turn.0 - im * turn.1, re * turn.1 + im * turn.0);
                let stroke = stroke.powf((k as f64 / 2.0).sqrt());
                let (comes, less) = (comes * place[k].0, place[k].1);
                if comes == 0.0 {
                    continue;
                }
                if *pure {
                    let Some((level, more)) = SOFT.get(k - 2) else { break };
                    let add = (one * much * 10f64.powf((level + more * stroke - less) / 20.0) - size(c)).max(0.0) * comes;
                    // As in a sawtooth: each begins to rise where the tone does.
                    let (a, b) = match k % 4 { 1 => (re, im), 2 => (-im, re), 3 => (-re, -im), _ => (im, -re) };
                    *c = (c.0 + (a * add) as f32, c.1 + (b * add) as f32);
                } else {
                    let by = 10f64.powf((much * high(k) * (LIFT[0] + LIFT[1] * stroke) * sure[k] - less).max(0.0) * comes / 20.0) as f32;
                    *c = (c.0 * by, c.1 * by);
                }
            }
        };
        // The loop is what is left when the stroke has settled, however soon that is.
        let ends = self.looped.as_ref().map(|_| self.first.rest.len() as f64 / self.period);
        let comes = |i: usize| f64::from(super::dsp::smoothstep(0.0, 1.0, ((i - SEES + 1) as f64 / COMES) as f32));
        // The first turn stays as it was, see `go_on_above`.
        new.first.rows.iter_mut().enumerate().skip(SEES).for_each(|(i, r)| {
            let turns = i as f64 / 2.0;
            let left = ends.map_or(1.0, |e| (1.0 - (turns / e.max(1.0)).powi(2)).max(0.0));
            change(r, (-turns / SETTLES).exp() * left, comes(i));
        });
        if let Some((l, _)) = &mut new.looped {
            l.rows.iter_mut().for_each(|r| change(r, 0.0, 1.0));
        }
        // As loud as it was, but a bass keeps its bottom. What is lifted has its own strength to answer for, and not that of the bottom, which
        // is most of a bass: that would hide how much louder all the rest gets. A pure tone had nothing there, so it is taken as a whole.
        let counts = |k: usize| if *pure { 1.0 } else { place[k].0 };
        let power = |t: &Self| t.telling(SEES).flat_map(|r| r.iter().enumerate().skip(1)).map(|(k, c)| size(c).powi(2) * counts(k)).sum::<f64>();
        let even = (power(self) / power(&new).max(1e-15)).sqrt().min(1.0);
        let even = if *pure { even.powf(f64::from(super::dsp::smoothstep(BASS[0], BASS[1], hz as f32))) } else { even };
        new.first.rows.iter_mut().chain(new.looped.iter_mut().flat_map(|l| &mut l.0.rows)).flat_map(|r| r.iter_mut().enumerate().skip(1)).for_each(|(k, c)| {
            let by = (1.0 + (even - 1.0) * counts(k)) as f32;
            *c = (c.0 * by, c.1 * by);
        });
        if *pure {
            // They belong to the tone, wherever it goes.
            for drift in [Some(&mut new.drift), new.joined.as_mut().map(|j| &mut j.1)].into_iter().flatten() {
                let one = drift[1];
                drift.iter_mut().enumerate().skip(2).take(SOFT.len()).for_each(|(k, d)| *d = one * k as f64);
            }
        }
        new
    }

    /// How thin it is, 0..=1. A chord is not, for it has several notes.
    pub fn thin(&self) -> f32 {
        if self.first_of_all() < CHORD { 0.0 } else { super::fuller::thin(self.restless()) }
    }

    /// How strong the first overtone is against the strongest, in dB. The turn that all notes of a chord have in common is that of a
    /// tone far below them, which nobody plays.
    fn first_of_all(&self) -> f64 {
        let mut sums = vec![1e-15; self.first.rows[0].len()];
        for r in self.telling(SEES) {
            sums.iter_mut().zip(r).for_each(|(s, c)| *s += f64::from(c.0 * c.0 + c.1 * c.1));
        }
        let most = sums.iter().skip(1).fold(1e-15f64, |m, s| m.max(*s));
        10.0 * (sums.get(1).copied().unwrap_or(1e-15) / most).log10()
    }

    /// How much the overtones swell and fade each by itself, in dB. One oscillator has little of it, also while a filter closes, and
    /// several that beat against each other have a lot, as has a chorus.
    pub fn restless(&self) -> f64 {
        const EVERY: usize = 4;
        const MOST: usize = 24;
        let of = |rows: &[Row]| -> Option<(f64, f64)> {
            let rows = &rows[rows.len() / 8..];
            let n = rows.len() / EVERY;
            if n < 8 {
                return None;
            }
            let power = |c: &(f32, f32)| f64::from(c.0 * c.0 + c.1 * c.1);
            let count = rows[0].len().min(MOST + 1);
            let level: Vec<Vec<f64>> = (1..count).map(|k| rows.chunks_exact(EVERY).map(|r| 10.0 * (r.iter().map(|r| power(&r[k])).sum::<f64>() / EVERY as f64 + 1e-12).log10()).collect()).collect();
            let mean: Vec<f64> = level.iter().map(|l| l.iter().sum::<f64>() / n as f64).collect();
            let top = mean.iter().copied().fold(f64::MIN, f64::max);
            let share: Vec<f64> = mean.iter().map(|m| if *m > top - 30.0 { 10f64.powf((m - top) / 40.0) } else { 0.0 }).collect();
            let all: f64 = share.iter().sum();
            // Without what all do together, and without each one's own way of dying away.
            let shared: Vec<f64> = (0..n).map(|i| level.iter().zip(&share).map(|(l, s)| l[i] * s).sum::<f64>() / all).collect();
            // Smooth courses that are square to each other on these places (Gram-Schmidt).
            let mut smooth: Vec<Vec<f64>> = Vec::new();
            for degree in 0..=(n / 4).min(6) {
                let mut v: Vec<f64> = (0..n).map(|i| (2.0 * i as f64 / (n - 1) as f64 - 1.0).powi(degree as i32)).collect();
                for _ in 0..2 {
                    for s in &smooth {
                        let by: f64 = v.iter().zip(s).map(|(v, s)| v * s).sum();
                        v.iter_mut().zip(s).for_each(|(v, s)| *v -= by * s);
                    }
                }
                let long = v.iter().map(|v| v * v).sum::<f64>().sqrt().max(1e-9);
                v.iter_mut().for_each(|v| *v /= long);
                smooth.push(v);
            }
            let sum: f64 = level.iter().zip(&share).filter(|(_, s)| **s > 0.0).map(|(l, s)| {
                let own: Vec<f64> = l.iter().zip(&shared).map(|(l, s)| (l - s).max(-60.0)).collect();
                let all: f64 = own.iter().map(|v| v * v).sum();
                let even: f64 = smooth.iter().map(|c| c.iter().zip(&own).map(|(c, v)| c * v).sum::<f64>().powi(2)).sum();
                s * (all - even).max(0.0) / n as f64
            }).sum();
            Some((sum / all, n as f64))
        };
        let (a, b) = (of(&self.first.rows[..self.own]), self.looped.as_ref().and_then(|l| of(&l.0.rows)));
        let (sum, all) = a.iter().chain(&b).fold((0.0, 0.0), |(s, a), (v, n)| (s + v * n, a + n));
        if all > 0.0 { (sum / all).sqrt() } else { 0.0 }
    }

    /// How strong all other overtones together are against the first, in dB. A sawtooth has -2, and a flute may have -20.
    pub fn above_first(&self) -> f64 {
        let rows = || self.telling(SEES);
        let power = |c: &(f32, f32)| f64::from(c.0 * c.0 + c.1 * c.1);
        let (one, others) = rows().filter(|r| r.len() > 1).fold((1e-15, 1e-15), |(a, b), r| (a + power(&r[1]), b + r[2..].iter().map(power).sum::<f64>()));
        10.0 * (others / one).log10()
    }

    /// How many overtones lie within 30 and 50 dB of the strongest, and how fast they fall, in dB for each octave.
    #[cfg(test)]
    pub fn colour(&self) -> String {
        let rows = || self.telling(SEES);
        let level: Vec<f64> = (1..self.first.rows[0].len()).map(|k| 10.0 * (rows().map(|r| f64::from(r[k].0 * r[k].0 + r[k].1 * r[k].1)).sum::<f64>() + 1e-15).log10()).collect();
        let top = level.iter().copied().fold(f64::MIN, f64::max);
        let within = |db: f64| level.iter().filter(|l| **l > top - db).count();
        let seen: Vec<(f64, f64)> = level.iter().enumerate().filter(|(_, l)| **l > top - 50.0).map(|(i, l)| (((i + 1) as f64).log2(), *l)).collect();
        let n = seen.len() as f64;
        let (x, y) = seen.iter().fold((0.0, 0.0), |s, p| (s.0 + p.0 / n, s.1 + p.1 / n));
        let (up, wide) = seen.iter().fold((0.0, 1e-9), |s, p| (s.0 + (p.0 - x) * (p.1 - y), s.1 + (p.0 - x).powi(2)));
        // The first nine against the strongest.
        let low: Vec<String> = level.iter().take(9).map(|l| format!("{:.0}", l - top)).collect();
        format!("{}/{} overtones, {:.1} dB an octave, {} from {:.0} points", within(30.0), within(50.0), up / wide, low.join(" "), self.period)
    }

    /// How many overtones of the sample's own no recorder has dulled. `up` is points for each of the sample's.
    pub(super) fn own(&self, up: usize) -> usize {
        ((self.period / up as f64 / 2.0 * SURE) as usize).max(1)
    }

    pub(super) fn is_chord(&self) -> bool {
        self.first_of_all() < CHORD
    }

    /// The power of all overtones of the loop between two frequencies, in turns a point.
    pub fn strong_between(&self, from: f64, to: f64) -> f64 {
        let Some((l, _)) = &self.looped else { return 0.0 };
        let (from, to) = ((from * self.period).ceil().max(1.0) as usize, ((to * self.period).ceil() as usize).min(l.rows[0].len()));
        if from >= to { return 0.0 }
        l.rows.iter().flat_map(|r| &r[from..to]).map(|c| size(c).powi(2)).sum::<f64>() / l.rows.len() as f64 / 2.0
    }

    /// The same with this over its loop, which was given without hiss.
    pub fn with(self, fresh: Option<Fresh>) -> Self {
        Self { fresh: fresh.map(Arc::new), ..self }
    }

    /// What a note goes on with instead of its loop, if that has new hiss: the same again and again under it, until the hiss has
    /// nearly come round as well.
    pub fn freshened(&self, round: &[f32]) -> Option<Vec<f32>> {
        let Fresh { hiss, comes } = &**self.fresh.as_ref().filter(|f| !f.hiss.is_empty() && !round.is_empty())?;
        let (n, long) = (round.len(), hiss.len());
        let all = (long / n).max(1) * n;
        let mut y = Vec::with_capacity(all);
        while y.len() < all {
            // Both go on in one piece for so long.
            let (a, b) = (y.len() % n, y.len() % long);
            y.extend(round[a..].iter().zip(&hiss[b..]).map(|(v, h)| v + h));
        }
        // Its end turns into what came before its beginning.
        let soft = (*comes).min(n / 2);
        for i in 1..=soft {
            let (own, other) = (std::f32::consts::FRAC_PI_2 * (i as f32 - 0.5) / soft as f32).sin_cos();
            y[all - i] += hiss[(all - i) % long] * (own - 1.0) + hiss[long - 1 - (i - 1) % long] * other;
        }
        Some(y)
    }

    /// Points in a turn.
    pub fn period(&self) -> f64 {
        self.period
    }

    pub fn loops(&self) -> bool {
        self.looped.is_some()
    }

    /// How fast a note of so many points goes after its first turn.
    ///
    /// Nothing comes before that turn, so its overtones were found in it alone, as if it went round and round. Its end
    /// does not meet its beginning, for a sound that begins changes fast. The sample leaves it just there and never
    /// hears that. A note that goes slower would, as a click one turn after each beginning, so all take it at one pace.
    fn pace(&self, held: usize) -> f64 {
        let (own, held) = (self.first.rest.len() as f64, held as f64);
        if own == held { 1.0 } else if own.min(held) > 2.0 * self.period { (own - self.period) / (held - self.period) } else { own / held.max(1.0) }
    }

    /// Where the sample is when a note that goes so fast has got to a point.
    fn place(&self, at: f64, pace: f64) -> f64 {
        if pace == 1.0 || at <= self.period { at } else { self.period + (at - self.period) * pace }
    }

    fn beginning(&self, n: usize, pace: f64, more: f64, gains: &[f32]) -> Vec<f32> {
        let hop = self.period / 2.0;
        let last = (self.first.rows.len() - 1) as f64;
        // `more` whole turns than it had, spread over all of it.
        let turn = 1.0 / self.period + more / n.max(1) as f64;
        // Rows that lie closer together or further apart must not make any overtone higher or lower.
        let ahead: Vec<f64> = if pace == 1.0 { Vec::new() } else {
            let rows = (n as f64 - self.period).max(1.0) * pace / hop;
            // The loop goes on where the sample leaves it, so before that each has whole turns more or less.
            let whole = |all: f64| if self.looped.is_some() { TAU * (all / TAU).round() } else { all };
            self.drift.iter().map(|d| whole(d * (1.0 / pace - 1.0) * rows) / rows).collect()
        };
        play(&self.first.rows, false, n, gains, (&ahead, 2), |i| (self.place(i, pace) / hop).min(last), |i| i * turn)
    }

    /// Joins the loop anew, and lets the sample, which has `end` points and `own` overtones, lead there.
    fn join(&mut self, end: usize, own: usize) {
        /// Rows over which the overtones of a sound with an edge turn to where they have to be, and the least share of the loop.
        const SOON: f64 = 24.0;
        const SHARE: f64 = 1.0 / 12.0;
        let sharp = self.strokes(own, 4) > STROKES;
        let Some((looped, turns)) = &mut self.looped else { return };
        let (len, count, hop) = (looped.rest.len(), looped.rows.len(), self.period / 2.0);
        let over = if sharp { (SOON / count as f64).max(SHARE).min(1.0) } else { 1.0 };
        let Some(round) = join(&mut looped.rows, *turns as f64, len as f64 / self.period, over) else { return };
        let place = |i: usize| (i as f64 * hop - (end - len) as f64) / len as f64 * count as f64;
        let rows = &mut self.first.rows;
        let Some(last) = (0..rows.len()).rev().find(|i| place(*i) <= (count - SEES) as f64) else { return };
        for (i, row) in rows.iter_mut().enumerate().take(last + 1).filter(|(i, _)| place(*i) > 0.0) {
            round.go(row, place(i), count as f64, place(i) / count as f64);
        }
        // The loop begins where the tone is by then, and what saw the end is on the way there.
        let there = (count + SEES) as f64;
        let apart = there - place(last);
        let by = ahead(&rows[last], &looped.rows[SEES], &round.steady, apart, *turns as f64 - len as f64 / self.period);
        looped.rows.iter_mut().for_each(|r| turned(r, -by));
        for i in last + 1..rows.len() {
            rows[i] = between(&rows[last], &looped.rows[SEES], ((place(i) - place(last)) / apart).min(1.0), apart, &round.steady);
        }
        // What is no overtone comes from the middle of the loop while the join goes by.
        let wide = (1.5 * self.period).min(len as f64 / 4.0);
        let near = |i: f64| (std::f64::consts::FRAC_PI_2 * (i / wide).min(1.0)).sin_cos();
        let rest = std::mem::take(&mut looped.rest);
        looped.rest = (0..len).map(|i| {
            let (own, other) = near(i.min(len - i) as f64);
            rest[i] * own as f32 + rest[(i + len / 2) % len] * other as f32
        }).collect();
        let there = self.first.rest.len().min(end);
        for i in there.saturating_sub(wide as usize)..there {
            let (own, other) = near((there - i) as f64);
            self.first.rest[i] = self.first.rest[i] * own as f32 + rest[len / 2 + i - there] * other as f32;
        }
        self.joined = Some((round.turns, drift(&looped.rows).iter().map(|d| TAU * (d * count as f64 / TAU).round() / count as f64).collect()));
    }

    /// The points of one round of what `rounds` gives, the turns in it, and how many times the loop of the sample that is.
    fn circle(&self, hurry: f64) -> Option<(usize, f64, f64)> {
        let (r, turns) = self.looped.as_ref()?;
        let Some((really, _)) = &self.joined else { return Some((r.rest.len(), *turns as f64, 1.0)) };
        let many = (ENOUGH / *turns as f64).ceil().clamp(1.0, ROUNDS);
        let turns = (many * really / hurry).round().max(1.0);
        Some(((turns * r.rest.len() as f64 / really).round() as usize, turns, many))
    }

    /// Its loop as it goes on in a note, at the note's own speed. Where a sample is played higher, its rounds come faster.
    fn rounds(&self, end: usize, hurry: f64, gains: &[f32]) -> Vec<f32> {
        let Some((r, _)) = &self.looped else { return Vec::new() };
        let len = r.rest.len();
        let Some((really, steady)) = &self.joined else {
            return self.turning(len, end, gains).iter().zip(&r.rest).map(|(y, r)| y + r).collect();
        };
        let Some((n, turns, many)) = self.circle(hurry) else { return Vec::new() };
        let own = len as f64 / really;
        let rows = many * r.rows.len() as f64;
        // No overtone gets higher or lower by that.
        let ahead: Vec<f64> = steady.iter().map(|d| TAU * (d * (n as f64 / (many * len as f64) - 1.0) * rows / TAU).round() / rows).collect();
        let before = (end as f64 / self.period).fract();
        let mut y = play(&r.rows, true, n, gains, (&ahead, 0), |i| i * rows / n as f64, |i| before + i * turns / n as f64);
        let soft = (2.0 * own).min(n as f64 / 2.0);
        for (i, y) in y.iter_mut().enumerate() {
            let to = (n - i) as f64;
            *y += if to >= soft { r.rest[i % len] } else {
                let (own, other) = (std::f64::consts::FRAC_PI_2 * to / soft).sin_cos();
                r.rest[i % len] * own as f32 + r.rest[(i as isize - n as isize).rem_euclid(len as isize) as usize] * other as f32
            };
        }
        y
    }

    /// Its loop, after `end` points of the sample.
    fn turning(&self, n: usize, end: usize, gains: &[f32]) -> Vec<f32> {
        let Some((r, turns)) = &self.looped else { return Vec::new() };
        let before = (end as f64 / self.period).fract();
        play(&r.rows, true, n, gains, (&[], 0), |i| i * r.rows.len() as f64 / n as f64, |i| before + i * *turns as f64 / n as f64)
    }

    /// As many points to a turn as it had, and as many in all as the note is long. After the first part comes the loop, if
    /// it has one; where that begins is told too.
    pub fn note(&self, how: &Freely) -> (Vec<f32>, usize) {
        let p = self.pieces(how, true);
        (p.note, p.held)
    }

    /// The same for several voices, with `rate` points a second. `turn` counts the notes.
    pub fn several(&self, many: &Many, how: &Freely, rate: f64, turn: u64) -> Several {
        let Pieces { note, held, goes, rest, gains, more } = self.pieces(how, false);
        let (comes, hz) = (COMES.map(|s| s * rate), rate / self.period);
        let (hop, pace) = (self.period / 2.0, self.pace(held));
        let place = |i: f64| self.place(i, pace) / hop;
        // The loop goes round only when the stroke is over.
        let circle = self.circle(how.hurry);
        let (first, round, turns) = circle.map_or((note.len(), 0, 0.0), |(n, turns, _)| {
            let times = (ENOUGH / turns).ceil().clamp(1.0, ROUNDS);
            (held.max(comes[1].ceil() as usize), n * times as usize, turns * times)
        });
        // Only the stroke is as it was, and the bottom, and what is no overtone, or none of theirs.
        let (breath, blows) = &many.breath;
        let last = (breath.len() - 1) as f64;
        let bottom: Vec<f32> = gains.iter().enumerate().map(|(k, g)| g * bottom(k as f64 * hz) as f32).take_while(|g| *g > 0.0).collect();
        let few: Vec<f32> = gains.iter().take(breath[0].len()).enumerate().map(|(k, g)| g - bottom.get(k).unwrap_or(&0.0)).collect();
        let mut others = self.beginning(rest.len(), pace, more, &bottom);
        let breath = play(breath, false, held, &few, (&[], 0), |i| place(i).min(last), |i| i / self.period);
        let soft = (2.0 * self.period).min(held as f64 / 4.0);
        // How much of it is left before it ends, or leads to its loop, and how much of that there is.
        let ends = |i: usize| (std::f64::consts::FRAC_PI_2 * ((held - i) as f64 / soft).min(1.0)).sin_cos();
        others.iter_mut().zip(&breath).enumerate().for_each(|(i, (o, b))| *o += b * ends(i).0 as f32);
        others.iter_mut().zip(&rest).for_each(|(o, r)| *o += r);
        if let Some(((n, turns, times), blows)) = circle.zip(blows.as_ref()) {
            let old = self.first.rest.len();
            let (rows, before) = (times * blows.len() as f64, (old as f64 / self.period).fract());
            let blows = play(blows, true, n, &few, (&[], 0), |i| i * rows / n as f64, |i| before + i * turns / n as f64);
            for i in held - soft as usize..held {
                others[i] += blows[(i as isize - held as isize).rem_euclid(n as isize) as usize] * ends(i).1 as f32;
            }
            let mut x = self.rounds(old, how.hurry, &bottom);
            x.iter_mut().zip(&blows).for_each(|(x, b)| *x += b);
            others.extend(x.iter().cycle().take(first - held + round));
        }
        let around = |i: usize| if i < note.len() { i } else { held + (i - held) % (note.len() - held).max(1) };
        for (i, r) in others.iter_mut().enumerate().take(comes[1].ceil() as usize) {
            let own = (std::f64::consts::FRAC_PI_2 * f64::from(super::dsp::smoothstep(comes[0] as f32, comes[1] as f32, i as f32))).cos() as f32;
            *r += (note.get(around(i)).copied().unwrap_or(0.0) - *r) * own;
        }
        // Hiss is no voice of a synthesizer, and stays in the middle.
        if circle.is_some() {
            self.hiss_comes(&mut others[..first], pace);
        }
        let mut one = many.one(self.period, first, (round, turns), place, &gains, hz, comes);
        for x in [&mut others, &mut one] {
            x[held..].iter_mut().zip(&goes).for_each(|(x, g)| *x *= g);
        }
        let at = (comes[0] + comes[1]) / 2.0;
        Several { note: others, one, first, places: many.places(self, at, place(at), hz, turn) }
    }

    /// The new hiss of the loop comes in where the old one goes. The loop begins where these end.
    fn hiss_comes(&self, y: &mut [f32], pace: f64) {
        let Some(f) = self.fresh.as_ref().filter(|f| !f.hiss.is_empty()) else { return };
        let (from, end) = (self.first.rest.len() as f64 - f.comes as f64, y.len());
        for (i, y) in y.iter_mut().enumerate().rev() {
            let come = (self.place(i as f64 + 0.5, pace) - from) / f.comes as f64;
            if come <= 0.0 { break }
            *y += f.hiss[f.hiss.len() - 1 - (end - 1 - i) % f.hiss.len()] * (std::f64::consts::FRAC_PI_2 * come.min(1.0)).sin() as f32;
        }
    }

    /// See `note`. `hisses` is whether the new hiss of the loop comes in as well.
    fn pieces(&self, how: &Freely, hisses: bool) -> Pieces {
        let rows = || self.telling(0);
        // From the middle of what it has, for a chord counts as overtones of a tone far below it.
        let middle = {
            let (sum, all) = rows().flat_map(|r| r.iter().enumerate().skip(1)).fold((0.0, 1e-30), |(s, a), (k, c)| {
                let p = f64::from(c.0 * c.0 + c.1 * c.1);
                (s + p * (k as f64).log2(), a + p)
            });
            sum / all
        };
        let tilt = |k: usize| 10f64.powf((how.tilt * ((k.max(1) as f64).log2() - middle)).clamp(-DARKER, BRIGHTER) / 20.0) as f32;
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
        let pace = self.pace(held);
        let more = more * (held + ring) as f64 / held.max(1) as f64;
        let mut y = self.beginning(held + ring, pace, more, &gains);
        // What is left keeps its pitch, for it may have one of its own, and comes when the overtones do that it belongs to:
        // each turn of the note takes that of the sample which is as far on its way, a whole number of turns away. Left where
        // it was, the hiss of a stroke would be heard alone, before or after its tone. It stops softly if the note rings on.
        let away = |turn: usize| {
            let at = (turn as f64 * self.period).min(held as f64);
            ((self.place(at, pace) - at) / self.period).round() * self.period
        };
        let rest = |i: usize, away: f64| {
            let from = (i as f64 + away).round().max(0.0) as usize;
            let end = if ring == 0 { 1.0 } else { ((old.saturating_sub(from) as f32 - STOPS) / SOFT).clamp(0.0, 1.0) };
            self.first.rest.get(from).map_or(0.0, |r| r * end)
        };
        let (mut turn, mut now, mut next) = (0, away(0), away(1));
        let mut others = Vec::new();
        for (i, y) in y.iter_mut().enumerate().take(held.max(old)) {
            let at = i as f64 / self.period;
            while at >= (turn + 1) as f64 {
                turn += 1;
                (now, next) = (next, away(turn + 1));
            }
            let r = if now == next { rest(i, now) } else {
                let (s, c) = (std::f64::consts::FRAC_PI_2 * (at - turn as f64)).sin_cos();
                rest(i, now) * c as f32 + rest(i, next) * s as f32
            };
            *y += r;
            others.push(r);
        }
        if hisses {
            self.hiss_comes(&mut y[..held], pace);
        }
        // It begins as it did. Another colour of what the windows saw before it had begun would make it begin with a step.
        for (i, (y, was)) in y.iter_mut().zip(&self.start).enumerate() {
            let t = (std::f64::consts::FRAC_PI_2 * i as f64 / self.start.len() as f64).cos().powi(2) as f32;
            *y += (was - *y) * t;
        }
        let by = 10f64.powf(-3.0 / ring.max(1) as f64);
        let mut loud = 1.0;
        let mut goes = Vec::new();
        for (i, y) in y[held..].iter_mut().enumerate() {
            loud *= by;
            let loud = (loud * (10.0 * (1.0 - i as f64 / ring as f64)).clamp(0.0, 1.0)) as f32;
            *y *= loud;
            goes.push(loud);
        }
        others.resize(y.len(), 0.0);
        y.extend(self.rounds(old, how.hurry, &gains));
        Pieces { note: y, held, goes, rest: others, gains, more }
    }
}

/// By how many dB one sound is stronger than another in each band, each with what it goes on with, from its beginning to well
/// into its loop. There are `up` points for each of the sample's. The last band lies above the top of the sample, where treble was
/// once lost and nobody looked. Bands in which the first has next to nothing count for nothing.
#[cfg(test)]
pub(super) fn bands_against(was: [&[f32]; 2], is: [&[f32]; 2], up: usize) -> [f64; 7] {
    bands_between([0.004, 0.02, 0.05, 0.1, 0.18, 0.3, 0.42, 1.9], was, is, up)
}

/// The same with the last one in four: up to the top of the sample, which was once lost as well, and three above it.
#[cfg(test)]
pub(super) fn bands_finer(was: [&[f32]; 2], is: [&[f32]; 2], up: usize) -> [f64; 10] {
    bands_between([0.004, 0.02, 0.05, 0.1, 0.18, 0.3, 0.42, 0.5, 0.7, 1.0, 1.9], was, is, up)
}

/// How strong these are in one sound, in dB against all of them together.
#[cfg(test)]
pub(super) fn strong_finer(x: [&[f32]; 2], up: usize) -> [f64; 10] {
    let bands: [f64; 10] = strong_between([0.004, 0.02, 0.05, 0.1, 0.18, 0.3, 0.42, 0.5, 0.7, 1.0, 1.9], x[0], x[1], up);
    let all: f64 = bands.iter().sum();
    bands.map(|b| 10.0 * (b / all + 1e-12).log10())
}

/// The same between these, in cycles for each point of the sample.
#[cfg(test)]
fn bands_between<const N: usize, const E: usize>(edges: [f64; E], was: [&[f32]; 2], is: [&[f32]; 2], up: usize) -> [f64; N] {
    let (was, is): ([f64; N], [f64; N]) = (strong_between(edges, was[0], was[1], up), strong_between(edges, is[0], is[1], up));
    let all: f64 = was.iter().sum();
    std::array::from_fn(|b| if was[b] < 1e-6 * all { 0.0 } else { 10.0 * (is[b] / was[b]).log10() })
}

#[cfg(test)]
fn strong_between<const N: usize, const E: usize>(edges: [f64; E], start: &[f32], on: &[f32], up: usize) -> [f64; N] {
    const WINDOW: usize = 1024;
    let window = WINDOW * up;
    let n = if on.is_empty() { start.len() } else { start.len() + (3 * on.len()).max(30_000 * up) };
    let all: Vec<f64> = start.iter().chain(on.iter().cycle()).take(n).map(|v| f64::from(*v)).collect();
    let mut sums = [1e-30; N];
    let mut count = 1e-9;
    for w in all.windows(window).step_by(window / 2) {
        let w: Vec<f64> = w.iter().enumerate().map(|(i, v)| v * (std::f64::consts::PI * i as f64 / window as f64).sin().powi(2)).collect();
        for (k, (re, im)) in super::dsp::spectrum(&w).into_iter().enumerate().take(window / 2) {
            let f = k as f64 / WINDOW as f64;
            if let Some(b) = edges.windows(2).position(|e| (e[0]..e[1]).contains(&f)) {
                sums[b] += re * re + im * im;
            }
        }
        count += 1.0;
    }
    // A note without a loop rings a little longer, and is no weaker for that.
    sums.map(|s| if on.is_empty() { s } else { s / count })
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

    /// Above the sample's own top there is what the instrument had, and not the mirror of its bass, but at least as much of it as
    /// was heard.
    #[test]
    fn above_the_sample_it_goes_on_as_it_falls() {
        const UP: usize = 8;
        for falls in [1.0f64, 2.0, 3.0] {
            let sound = |len: usize, up: usize, most: usize| -> Vec<f32> {
                (0..len * up).map(|i| (1..=most).map(|k| (TAU * (k as f64 * i as f64 / (80.0 * up as f64) + 0.1 * k as f64)).sin() * 0.3 * (k as f64).powf(-falls)).sum::<f64>() as f32).collect()
            };
            // With the mirror images that the old computers added, eighty points to a turn: overtone k comes back as 80 - k, 80 + k and so on.
            // They crowd around some places, so what is as strong lies a little beside them.
            let x = sound(4000, 1, 39);
            let images = |i: usize| (1..=39).flat_map(|k| [80, 160, 240, 320].into_iter().flat_map(move |at| [(at - k, k), (at + k, k)]).filter(|a| a.0 < 312)).map(|(at, k)| (TAU * at as f64 * i as f64 / (80.0 * UP as f64)).sin() * 0.3 * (k as f64).powf(1.0 - falls) / at as f64).sum::<f64>();
            let old: Vec<f32> = sound(4000, UP, 39).into_iter().enumerate().map(|(i, v)| v + images(i) as f32).collect();
            let t = take_apart(&x, None, &old, UP).unwrap();
            let y = t.note(&Freely::NOT).0;
            let right = sound(4000, UP, 312);
            // By octaves above its top.
            for (from, to) in [(40, 80), (80, 160), (160, 300)] {
                let strong = |x: &[f32]| Finder::new(80.0 * UP as f64, 8.0, 310).around(x, 16_000.0)[from..to].iter().map(|c| c.0 * c.0 + c.1 * c.1).sum::<f64>();
                let off = db(strong(&y), strong(&right).max(strong(&old)));
                println!("{falls} from {from}: {off:.1} dB, and with images {:.1} from the instrument", db(strong(&old), strong(&right)));
                assert!(off.abs() < 3.5, "{falls} {from}: {off}");
            }
        }
    }

    /// Something steady that swirls, cut into a loop where its overtones are not where they began. After that no overtone
    /// leaps, and each stays as high as it was, whatever the speed of the note.
    #[test]
    fn a_loop_goes_round_without_a_leap() {
        let long = 61.3 * 40.0;
        let from = 2500;
        let x: Vec<f32> = (0..from + long as usize).map(|i| (1..9).map(|k| {
            let (k, i) = (f64::from(k), i as f64);
            // Two voices that are a little apart beat, faster for the higher ones.
            ((TAU * k * i / 61.3).sin() + 0.5 * (TAU * k * i / 61.3 * 1.0011 + k * k).sin()) * 0.25 / k
        }).sum::<f64>() as f32).collect();
        let made = [&x[..], &x[from..], &x[from..], &x[from..]].concat();
        let t = take_apart(&x, Some(&x[from..]), &made, 1).unwrap();
        assert!(t.joined.is_some());
        // Also if its new treble came out differently the second time, as it did in checknobankh.
        let topped: Vec<f32> = made.iter().enumerate().map(|(i, v)| v + 0.1 * (TAU * 25.0 * i as f64 / 61.3 + if i < x.len() { 0.0 } else { 2.0 }).sin() as f32).collect();
        assert!(take_apart(&x, Some(&x[from..]), &topped, 1).unwrap().joined.is_some());
        // The most that the overtones change from one half turn to the next, against what is usual.
        let leap = |y: &[f32], at: std::ops::Range<usize>| {
            let finder = Finder::new(61.3, 2.0, 9);
            let rows: Vec<Row> = at.step_by(31).map(|i| short(finder.around(y, i as f64))).collect();
            rows.windows(2).map(|w| w[0].iter().zip(&w[1]).skip(1).map(|(a, b)| {
                f64::from((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2))
            }).sum::<f64>().sqrt()).fold(0.0, f64::max)
        };
        let was = leap(&made, x.len() - 300..x.len() + 300) / leap(&made, 700..2200);
        for hurry in [1.0, 0.8, 1.3] {
            let (y, first) = t.note(&Freely { hurry, tilt: 0.0, ring: 0.0 });
            let twice = [&y[..], &y[first..]].concat();
            let usual = leap(&twice, 700..(2200.0 / hurry) as usize);
            let (enters, again) = (leap(&twice, first - 300..first + 300) / usual, leap(&twice, y.len() - 300..y.len() + 300) / usual);
            println!("{hurry}: {enters:.2} and {again:.2} of what is usual, it was {was:.2}");
            assert!(was > 20.0 && enters < 3.5 && again < 3.5, "{hurry}");
            let level = db(power(&y[first..]) / (y.len() - first) as f64, power(&x) / x.len() as f64);
            assert!(level.abs() < 1.0, "{hurry} {level}");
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
        // Darker by a little at most, whatever was asked for.
        let (soft, strong) = (level(-3.0), level(3.0));
        assert!(soft.0.abs() < 0.3 && strong.0.abs() < 0.3 && (-2.5..-0.8).contains(&soft.1) && (0.8..4.0).contains(&strong.1), "{soft:?} {strong:?}");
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

    /// The first turn of a bass begins in silence and ends high up. A slow note went from one to the other at once, one turn
    /// after its beginning, and that was a click at every note.
    #[test]
    fn a_first_turn_unlike_the_others_does_not_click() {
        let sudden = |y: &[f32]| y.windows(4).map(|w| (w[3] - 3.0 * w[2] + 3.0 * w[1] - w[0]).abs()).fold(0.0, f32::max);
        // It rises for so many points.
        for rises in [20.0, 60.0, 150.0] {
            let x: Vec<f32> = (0..6000).map(|i| {
                let i = f64::from(i);
                let tone = (1..6).map(|k| (TAU * f64::from(k) * i / TURNED - 1.0 / f64::from(k)).cos() * 0.4 / f64::from(k * k)).sum::<f64>();
                (tone * (1.0 - (-i / rises).exp()) * (-i / 4000.0).exp()) as f32
            }).collect();
            for looped in [None, Some(&x[x.len() - (10.0 * TURNED).round() as usize..])] {
                let made = [&x[..], looped.unwrap_or_default(), looped.unwrap_or_default()].concat();
                let t = take_apart(&x, looped, &made, 1).unwrap();
                for (hurry, tilt) in [(0.5, 0.0), (0.7, 1.0), (0.9, -1.0), (0.97, 0.0), (1.0, 1.0), (1.3, 0.0), (2.0, -1.0)] {
                    let (y, _) = t.note(&Freely { hurry, tilt, ring: 3000.0 });
                    let first = 4 * TURNED as usize;
                    let more = sudden(&y[..first]) / sudden(&x[..first]);
                    assert!(more < 1.5, "{rises} {hurry} {tilt}: {more}");
                }
            }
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

    /// Against the sum that each overtone is.
    #[test]
    fn all_overtones_at_once_are_those_found_one_by_one() {
        let x = string(3000);
        for period in [7.3, 61.3, 64.0, 200.7] {
            let n = ((period / 2.0 - 0.01) as usize).max(1);
            for turns in [2.0, 4.0, 8.0] {
                let finder = Finder::new(period, turns, n);
                // In the middle, and at both ends, where there is no room for a soft window.
                for at in [0.0, 1.7, period, 1000.0, 1500.4, 2990.0, 2999.0] {
                    let half = turns * period / 2.0;
                    let window: Vec<(usize, f64)> = if at - half >= 0.0 && at + half <= 2999.0 {
                        ((at - half).ceil() as usize..=(at + half) as usize).map(|i| (i, 0.5 + 0.5 * (TAU * (i as f64 - at) / (2.0 * half)).cos())).collect()
                    } else {
                        let begin = (at - period / 2.0).clamp(0.0, 3000.0 - period);
                        (begin as usize..=((begin + period).ceil() as usize).min(2999)).map(|i| (i, (i as f64 - begin + 1.0).min(begin + period - i as f64).clamp(0.0, 1.0))).collect()
                    };
                    let all: f64 = window.iter().map(|w| w.1).sum();
                    let found = finder.around(&x, at);
                    assert_eq!(found.len(), n + 1);
                    for (k, found) in found.iter().enumerate() {
                        let right = window.iter().fold((0.0, 0.0), |sum, (i, w)| {
                            let (s, c) = (TAU * k as f64 * *i as f64 / period).sin_cos();
                            (sum.0 + f64::from(x[*i]) * w * c, sum.1 - f64::from(x[*i]) * w * s)
                        });
                        let much = if k == 0 { 1.0 } else { 2.0 } / all;
                        let off = (found.0 - right.0 * much).hypot(if k == 0 { 0.0 } else { found.1 - right.1 * much });
                        assert!(off < 1e-9, "{period} {turns} {at} {k}: {found:?}, off by {off:e}");
                    }
                }
            }
        }
    }
}
