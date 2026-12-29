//! Sounds that everybody had, made again by the kind of chip they came from.
//!
//! In 1987 the first tracker came with a disk of sounds, ST-01. Some of them were recorded from a Yamaha with four
//! operators, and such a sound is no more than some forty numbers. They were found by listening to the recordings
//! until chip and disk agreed point by point; see docs/research-recreating-sounds.md. Made from the numbers a sound
//! has neither the noise of 8 bits nor a top that stops at half the rate. No recording is kept here: a sample is
//! known by comparing it with what the numbers give, and one that is not known is left alone.
//!
//! And a synthesizer does what no recording can: each note is played for its own pitch and strength, see `Synth`.
use super::dsp::windowed_sinc;
use super::front::Stretch;
use std::collections::HashMap;
use std::f64::consts::{PI, SQRT_2, TAU};
use std::sync::{Arc, Mutex, OnceLock};

/// The chip's own points per second, against the lowest C that the sounds were recorded from.
const CHIP: f64 = HZ / 130.812_8;
const HZ: f64 = 55_930.39;
/// Points at the beginning that tell which sound it is, and how many may have been put before it.
const HEAD: usize = 1024;
const LATE: usize = 32;
/// How much of these must be the same, and what may be left over in a stretch of `BLOCK` points and altogether, as shares of the power.
const ALIKE: f32 = 0.985;
const BLOCK: usize = 256;
const LEFT: [f32; 2] = [0.04, 0.008];
/// Points that go from one sound to the other.
const FADE: usize = 400;

/// How much of the way the speed of a note follows its pitch, where a sample goes all of it.
const FOLLOW: f64 = 0.25;
/// How much more the waves bend each other, in dB: always, for each octave down, and from the softest to the strongest note.
const BITE: f64 = 2.0;
const DEEPER: f64 = 2.5;
const TOUCH: f64 = 5.4;
/// How much two notes in a row differ by chance, in dB, and how many there are before they come again.
const CHANCE: f64 = 0.7;
const TURNS: u32 = 4;
/// Two more voices beside the first, in cents, and how strong they are above the first overtones.
const BESIDE: [f64; 2] = [6.0, -4.8];
const THICK: f64 = 0.4;
/// Seconds until a note is gone after the key was let go.
const RING: f64 = 0.35;
/// Half tones from the middle, and from there on notes only differ as those of a sample do.
const REACH: f64 = 24.0;
/// Notes that are kept, at most.
const KEPT: usize = 64;

/// One of the four waves. Everything about time is for each point of the sample.
struct Wave {
    /// How many turns it takes while the sound takes one.
    ratio: u8,
    /// How far below its loudest it stays, in dB.
    down: f64,
    /// Logarithm of how fast it comes.
    attack: f64,
    /// Logarithm of how many dB it falls by, until it is so many dB down, and after that.
    fall: f64,
    until: f64,
    then: f64,
    /// Turns that it gains on the others with each point.
    ahead: f64,
}

struct Voice {
    /// What it is called on the disk.
    name: &'static str,
    /// What the synthesizer that it was taken from calls it, and which one that was, as far as anybody knows.
    from: &'static str,
    /// Points on the disk, and points in a turn.
    points: usize,
    period: f64,
    /// Who bends whom, as the synthesizers number it, and how much the last one bends itself.
    way: u8,
    own: f64,
    waves: [Wave; 4],
    /// Points between the key and the beginning of the recording.
    before: f64,
    cents: f64,
    /// Where the recorder stopped, in cycles for each point: twice below, and a logarithm above.
    recorder: [f64; 2],
    /// How far, how fast and from where it sways, in turns.
    sway: [f64; 3],
    /// Points per second where it is played as it was recorded, and how loud its own notes are against the recording.
    middle: f64,
    level: f64,
}

/// What a note does otherwise than the recording.
struct Freely {
    /// How much faster it goes on, whatever its pitch.
    hurry: f64,
    /// How much more the waves bend each other.
    bite: f64,
    /// Turns by which it sways later.
    late: f64,
}

const fn wave(ratio: u8, [down, attack, fall, until, then, ahead]: [f64; 6]) -> Wave {
    Wave { ratio, down, attack, fall, until, then, ahead }
}

include!("rebuilt_voices.rs");

/// A sine of so many turns, 120 dB nearer than one can hear and much faster than the exact one.
fn sine(turns: f64) -> f64 {
    // Adding this leaves no room for anything behind the point.
    const WHOLE: f64 = 6_755_399_441_055_744.0;
    const NEAR: [f64; 7] = [0.609_481_128_272, -3.618_711_939_48, 14.178_225_721_6, -38.512_544_269_8, 67.077_603_864_7, -64.835_843_781_1, 25.132_741_228];
    let x = turns - ((turns + WHOLE) - WHOLE);
    let square = x * x;
    x * (0.25 - square) * NEAR.iter().fold(0.0, |sum, c| sum * square + c)
}

/// How strong a wave is from one of the chip's points to the next.
struct Level<'a> {
    wave: &'a Wave,
    now: f64,
    /// What it falls by with each point, and for how many of them that holds.
    by: f64,
    left: u32,
}

impl Level<'_> {
    /// At `t` points of the sample after the key, where `step` more of them come with each of the chip's.
    fn next(&mut self, t: f64, step: f64) -> f64 {
        const SOME: u32 = 64;
        const SILENT: f64 = 96.8;
        const OVER: f64 = 0.8;
        if self.left > 0 {
            self.left -= 1;
            self.now *= self.by;
            return self.now;
        }
        let w = self.wave;
        let speed = w.attack.exp();
        let top = (SILENT / OVER).ln() / speed;
        // Once it has come it falls evenly, first at one speed and then at another.
        let (down, falls) = if t < top {
            (SILENT * (-speed * t).exp() - OVER, None)
        } else {
            let (t, fall, then) = (t - top, w.fall.exp(), w.then.exp());
            let turn = w.until / fall;
            if t >= turn { (w.until + then * (t - turn), Some(then)) } else { (fall * t, Some(fall).filter(|_| t + f64::from(SOME) * step < turn)) }
        };
        if let Some(fall) = falls {
            (self.by, self.left) = (10f64.powf(-fall * step / 20.0), SOME);
        }
        let db = w.down + down;
        self.now = if db > 96.0 { 0.0 } else { 10f64.powf(-db / 20.0) };
        self.now
    }
}

impl Voice {
    /// The first `len` points of the sound, `up` for each on the disk. What lies above the recorder's upper corner is
    /// left in if the points are to be finer than they were.
    fn play(&self, len: usize, up: usize) -> Vec<f32> {
        let key = (127.8 / self.period).log2().round();
        // The chip's points for each of the sample's.
        let rate = CHIP / key.exp2() / self.period;
        let total = ((self.before + len as f64 + 60.0) * rate) as usize;
        let [mut out] = self.sound(rate, total, [0.0], &Freely { hurry: 1.0, bite: 1.0, late: 0.0 });
        without_bass(&mut out, self.recorder[0] / rate);
        if up == 1 {
            self.record(&mut out, rate);
        }
        finer(&out, self.before * rate, rate / up as f64, len * up)
    }

    /// What the chip makes of it in `total` of its points, `rate` for each of the sample's, once for each tuning.
    fn sound<const N: usize>(&self, rate: f64, total: usize, cents: [f64; N], how: &Freely) -> [Vec<f64>; N] {
        let back = if self.own < 0.01 { 0.0 } else { (self.own - 7.0).exp2() };
        // Those that are not heard themselves only bend the others.
        let heard: &[usize] = match self.way {
            1..=4 => &[0],
            5 => &[0, 2],
            6 | 7 => &[0, 1, 2],
            _ => &[0, 1, 2, 3],
        };
        let bite: [f64; 4] = std::array::from_fn(|k| if heard.contains(&k) { 1.0 } else { how.bite });
        let speed = cents.map(|c| ((self.cents + c) / 1200.0).exp2() / self.period);
        let mut levels = [0, 1, 2, 3].map(|k| Level { wave: &self.waves[k], now: 0.0, by: 0.0, left: 0 });
        let mut last = [[0.0; 2]; N];
        let mut out = [(); N].map(|()| Vec::with_capacity(total));
        for i in 0..total {
            let t = i as f64 / rate;
            // The envelopes have a time of their own.
            let own = t * how.hurry;
            let sway = self.sway[0] * sine(self.sway[1] * (own - self.before) + self.sway[2] + how.late);
            let strength: [f64; 4] = std::array::from_fn(|k| levels[k].next(own, how.hurry / rate) * bite[k]);
            for ((out, last), speed) in out.iter_mut().zip(&mut last).zip(speed) {
                let base = t * speed + sway;
                // At its loudest one wave turns another by four turns.
                let wave = |k: usize, bent: f64| strength[k] * sine(base * f64::from(self.waves[k].ratio) + self.waves[k].ahead * own + 4.0 * bent);
                let four = wave(3, (last[0] + last[1]) * back / 4.0);
                *last = [four, last[0]];
                out.push(match self.way {
                    1 => wave(0, wave(1, wave(2, four))),
                    2 => wave(0, wave(1, wave(2, 0.0) + four)),
                    3 => wave(0, wave(1, wave(2, 0.0)) + four),
                    4 => wave(0, wave(2, four) + wave(1, 0.0)),
                    5 => wave(2, four) + wave(0, wave(1, 0.0)),
                    6 => wave(0, four) + wave(1, four) + wave(2, four),
                    7 => wave(0, 0.0) + wave(1, 0.0) + wave(2, four),
                    _ => wave(0, 0.0) + wave(1, 0.0) + wave(2, 0.0) + four,
                });
            }
        }
        out
    }

    /// A note of its own, `finer_by` for each point on the disk, that is held for as long as `len` points of it. At `speed`
    /// points per second it has the pitch of the recording there. `touch` is how hard it is struck, up to 1, and `turn`
    /// tells it from the one before.
    fn note(&self, len: usize, finer_by: usize, speed: f64, touch: f64, turn: u32) -> Vec<f32> {
        // Two numbers between -1 and 1 that look like chance and are not.
        let chance = [0.618_034, 0.754_878].map(|g| (f64::from(turn) * g + 0.25).fract() * 2.0 - 1.0);
        let rate = HZ / speed;
        let hurry = (self.middle / speed).powf(1.0 - FOLLOW);
        let bite = BITE + DEEPER * (self.middle / speed).log2() + TOUCH * (touch - 1.0) + CHANCE * chance[0];
        let begin = self.before / hurry;
        let held = len as f64 / hurry;
        let ring = RING * speed;
        let total = ((begin + held + ring + 60.0) * rate) as usize;
        let [mut out, above, below] = self.sound(rate, total, [0.0, BESIDE[0], BESIDE[1]], &Freely { hurry, bite: 10f64.powf(bite / 20.0), late: 0.1 * chance[1] });
        // The bass itself stands still.
        let mut beside: Vec<f64> = above.iter().zip(&below).map(|(a, b)| THICK * (a + b)).collect();
        without_bass(&mut beside, 2.2 / self.period / rate);
        // It falls by 60 dB from where the key is let go, and is gone at the end of that.
        let (last, more) = ((begin + held) * rate, 1.0 / (ring * rate));
        let by = 10f64.powf(-3.0 * more);
        let mut loud = self.level;
        for (i, (v, b)) in out.iter_mut().zip(&beside).enumerate() {
            let gone = (i as f64 - last) * more;
            if gone > 0.0 {
                loud *= by;
            }
            *v = (*v + b) * loud * (10.0 * (1.0 - gone)).clamp(0.0, 1.0);
        }
        without_bass(&mut out, self.recorder[0] * self.middle / HZ);
        // The recording begins in the middle of a turn, and a note where it goes up through nought, at its fastest.
        let from = (begin * rate) as usize;
        let turn = out.get(from..).unwrap_or_default().windows(2).take((self.period * rate) as usize + 1).enumerate();
        let up = turn.filter(|(_, w)| w[0] < 0.0 && w[1] >= 0.0).max_by(|(_, a), (_, b)| (a[1] - a[0]).total_cmp(&(b[1] - b[0])));
        let at = up.map_or(begin * rate, |(i, w)| (from + i) as f64 - w[0] / (w[1] - w[0]));
        finer(&out, at, rate / finer_by as f64, ((held + ring) * finer_by as f64) as usize)
    }

    /// What the recorder did to its top.
    fn record(&self, x: &mut [f64], rate: f64) {
        let w = (PI * (self.recorder[1].exp() / rate).min(0.45)).tan();
        let all = 1.0 + SQRT_2 * w + w * w;
        let (b, a1, a2) = (w * w / all, 2.0 * (w * w - 1.0) / all, (1.0 - SQRT_2 * w + w * w) / all);
        let mut s = [0.0; 2];
        for v in x {
            let y = b * *v + s[0];
            s = [2.0 * b * *v - a1 * y + s[1], b * *v - a2 * y];
            *v = y;
        }
    }
}

/// Without what lies below a corner, in cycles for each point.
fn without_bass(x: &mut [f64], corner: f64) {
    let keep = (-TAU * corner).exp();
    for _ in 0..2 {
        let (mut before, mut y) = (0.0, 0.0);
        for v in x.iter_mut() {
            y = keep * y + (*v - before) * (1.0 + keep) / 2.0;
            before = std::mem::replace(v, y);
        }
    }
}

/// `n` points of a sound from a place in it, so many of its own points apart.
fn finer(x: &[f64], at: f64, step: f64, n: usize) -> Vec<f32> {
    // Between two rows of the table a straight line is as good as the window.
    const ROWS: usize = 128;
    let cutoff = 0.49 * (1.0 / step).min(1.0);
    let half = (16.0 / cutoff).ceil();
    // The window is not as loud as what it is a window of.
    let sum: f64 = (-(half as i64)..=half as i64).map(|k| windowed_sinc(k as f64, half, cutoff)).sum();
    // One row for each place between two points, and in it what every neighbour counts for.
    let (half, wide) = (half as usize, 2 * half as usize);
    let one_side: Vec<f64> = (0..=(half + 1) * ROWS).map(|k| windowed_sinc(k as f64 / ROWS as f64, half as f64, cutoff) / sum).collect();
    let table: Vec<f64> = (0..=ROWS).flat_map(|row| (0..wide).map(move |k| (row + (half - 1) * ROWS).abs_diff(k * ROWS))).map(|k| one_side[k]).collect();
    (0..n).map(|i| {
        let at = at + i as f64 * step;
        let place = at.fract() * ROWS as f64;
        let (row, part) = (place as usize, place.fract());
        // The first of the neighbours, which may lie before the beginning.
        let first = at as isize - (half as isize - 1);
        let before = first.min(0).unsigned_abs();
        let near = x.get(first.max(0) as usize..).unwrap_or_default();
        let sum = |row: usize| {
            // Four at a time, as the processor likes it.
            let mut four = [0.0; 4];
            let row = table[row * wide..][..wide].get(before..).unwrap_or_default();
            let n = row.len().min(near.len());
            let (row, near) = (row[..n].chunks_exact(4), near[..n].chunks_exact(4));
            let rest = row.remainder().iter().zip(near.remainder()).map(|(a, b)| a * b).sum::<f64>();
            for (a, b) in row.zip(near) {
                for k in 0..4 {
                    four[k] += a[k] * b[k];
                }
            }
            four.iter().sum::<f64>() + rest
        };
        (sum(row) * (1.0 - part) + sum(row + 1) * part) as f32
    }).collect()
}

/// A sound of the disk that was found in a sample.
pub struct Found {
    voice: &'static Voice,
    /// Where it begins in the sample, how far it goes and how loud it is there.
    at: usize,
    len: usize,
    loud: f32,
    /// The same points as on the disk, but without their noise.
    plain: Vec<f32>,
}

/// What two sounds have in common, and the power of the second.
fn both(x: &[f32], y: &[f32]) -> [f32; 2] {
    x.iter().zip(y).fold([0.0; 2], |s, (a, b)| [s[0] + a * b, s[1] + b * b])
}

/// What is left of `x` when `y` is taken away.
fn left(x: &[f32], y: &[f32], loud: f32) -> f32 {
    x.iter().zip(y).map(|(a, b)| (a - loud * b).powi(2)).sum()
}

fn power(x: &[f32]) -> f32 {
    x.iter().map(|v| v * v).sum()
}

/// The sound that this sample begins with, if it is one of those that can be made again.
pub fn find(x: &[f32]) -> Option<Found> {
    static HEADS: OnceLock<Vec<Vec<f32>>> = OnceLock::new();
    if x.len() < HEAD + LATE {
        return None;
    }
    let heads = HEADS.get_or_init(|| VOICES.iter().map(|v| v.play(HEAD, 1)).collect());
    // It may stand on its head.
    let alike = |head: &[f32], at: usize| {
        let x = &x[at..][..HEAD];
        let [common, own] = both(x, head);
        common.abs() / (own * power(x)).sqrt()
    };
    let (voice, at, _) = VOICES.iter().zip(heads).flat_map(|(v, head)| (0..=LATE).map(move |at| (v, at, alike(head, at)))).filter(|f| f.2 > ALIKE).max_by(|a, b| a.2.total_cmp(&b.2))?;
    let x = &x[at..];
    let mut plain = voice.play(voice.points.min(x.len()), 1);
    let [common, own] = both(&x[..HEAD], &plain);
    // Something else may come after it.
    let rounding = 1.5 * BLOCK as f32 / (128.0 * 128.0);
    let same = x.chunks(BLOCK).zip(plain.chunks(BLOCK)).take_while(|(x, y)| left(x, y, common / own) < LEFT[0] * power(x) + rounding);
    let len = same.map(|(x, y)| x.len().min(y.len())).sum::<usize>();
    plain.truncate(len);
    let [common, own] = both(x, &plain);
    let loud = common / own;
    (len >= HEAD && left(x, &plain, loud) < LEFT[1] * power(&x[..len])).then(|| {
        plain.iter_mut().for_each(|v| *v *= loud);
        Found { voice, at, len, loud, plain }
    })
}

impl Found {
    /// How much of the new sound there is at a place in it. It turns into the old one where that goes on without it.
    fn share(&self, place: f32, on: bool) -> f32 {
        if on { ((self.len as f32 - place) / FADE as f32).clamp(0.0, 1.0) } else { 1.0 }
    }

    /// The sample and its loop with the new sound in place of the old one, as many points as before.
    pub fn instead(&self, x: &[f32], looped: Option<&[f32]>) -> (Vec<f32>, Option<Vec<f32>>) {
        let all = self.at + self.len == x.len();
        let inside = looped.filter(|l| all && x.ends_with(l) && l.len() <= self.len);
        let mut new = x.to_vec();
        for (i, (v, y)) in new[self.at..].iter_mut().zip(&self.plain).enumerate() {
            *v += (y - *v) * self.share(i as f32, !all || inside.is_none() && looped.is_some());
        }
        let turn = looped.map(|l| if inside.is_some() { new[x.len() - l.len()..].to_vec() } else { l.to_vec() });
        (new, turn)
    }

    /// Puts the sound with its own top over the sample that was made finer. `points` is how many it had before.
    pub fn over(&self, data: &mut [f32], up: usize, points: usize, looped: bool) {
        let on = looped || self.at + self.len < points;
        let fine = self.voice.play(self.len, up);
        for (i, (v, y)) in data.iter_mut().skip(self.at * up).zip(fine).enumerate() {
            *v += (y * self.loud - *v) * self.share(i as f32 / up as f32, on);
        }
    }

    pub fn name(&self) -> &'static str {
        self.voice.name
    }

    pub fn from(&self) -> &'static str {
        self.voice.from
    }

    /// Who plays notes of their own with it, `up` for each point of the sample, if nothing but silence comes after it.
    pub fn synth(&self, x: &[f32], up: usize) -> Option<Synth> {
        x[self.at + self.len..].iter().all(|v| v.abs() < 1.5 / 128.0).then(|| Synth { voice: self.voice, at: self.at, len: self.len, loud: self.loud, up, made: Mutex::default() })
    }
}

/// Plays a sound of the disk as the synthesizer would have, had it been there instead of the recording.
///
/// A sample that is played lower gets slower and duller, and each note is like the one before. Here a low note comes
/// and goes about as fast as a high one and keeps its bite, a soft one is darker than a strong one, and none stops at once.
pub struct Synth {
    voice: &'static Voice,
    /// Silence before it, how much of the recording there was, and how loud that is.
    at: usize,
    len: usize,
    loud: f32,
    up: usize,
    /// By half tones from the middle, strength and turn.
    made: Mutex<HashMap<(i8, u8, u32), Arc<[f32]>>>,
}

impl Synth {
    /// `speed` is points of the sample per second, `touch` how strong the note is against others with this sound, and
    /// `turn` counts them.
    pub fn note(&self, speed: f64, touch: f32, turn: u32) -> Stretch {
        const STEPS: f32 = 16.0;
        let tone = (12.0 * (speed / self.voice.middle).log2()).round().clamp(-REACH, REACH) as i8;
        let touch = (touch * STEPS).round().clamp(0.0, STEPS) as u8;
        let mut made = self.made.lock().unwrap_or_else(|e| e.into_inner());
        if made.len() >= KEPT {
            made.clear();
        }
        let data = made.entry((tone, touch, turn % TURNS)).or_insert_with(|| {
            let note = self.voice.note(self.len, self.up, self.voice.middle * (f64::from(tone) / 12.0).exp2(), f64::from(touch) / f64::from(STEPS), turn % TURNS);
            std::iter::repeat_n(0.0, self.at * self.up).chain(note.into_iter().map(|v| v * self.loud)).collect()
        }).clone();
        Stretch { start: 0, len: data.len(), data }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// The first of the sounds in 8 bits, as a song would have it.
    pub fn famous() -> Vec<f32> {
        disk(&VOICES[0], 0.8, 0, VOICES[0].points)
    }

    /// A sound as it lies on the disk, at some loudness, with `before` points of silence before it.
    fn disk(voice: &Voice, loud: f32, before: usize, len: usize) -> Vec<f32> {
        let sound = voice.play(len, 1).into_iter().map(|v| (v * loud * 128.0).round().clamp(-128.0, 127.0) / 128.0);
        std::iter::repeat_n(0.0, before).chain(sound).collect()
    }

    /// Hiss, or a tone with some.
    fn other(len: usize, tone: f32) -> Vec<f32> {
        let mut seed = 5u32;
        (0..len).map(|i| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            tone * (i as f32 * 0.049).sin() + (1.0 - tone) * 0.5 * (seed as i32 as f32 / i32::MAX as f32)
        }).collect()
    }

    fn db(a: f32, b: f32) -> f32 {
        10.0 * (a / b).log10()
    }

    #[test]
    fn each_sound_is_known_and_made_anew_without_its_noise() {
        for v in &VOICES {
            let whole = v.play(v.points, 1);
            let loud = 0.9 / whole.iter().fold(0.0, |a: f32, b| a.max(b.abs()));
            for (gain, before, len) in [(loud, 0, v.points), (-0.5 * loud, 3, v.points), (loud, 0, v.points / 2)] {
                let x = disk(v, gain, before, len);
                let f = find(&x).unwrap();
                assert_eq!((f.name(), f.at, f.at + f.len), (v.name, before, x.len()));
                assert!((f.loud / gain - 1.0).abs() < 0.01);
                let clean: Vec<f32> = whole[..len].iter().map(|y| y * gain).collect();
                let (new, _) = f.instead(&x, None);
                let [was, is] = [&x, &new].map(|y| db(left(&y[before..], &clean, 1.0), power(&clean)));
                println!("{} {len}: noise {was:.1} dB, now {is:.1}", v.name);
                assert!(is < was - 15.0);
                // The finer one is the same sound, with a top.
                let mut fine = vec![0.0; x.len() * 4];
                f.over(&mut fine, 4, x.len(), false);
                assert_eq!(fine.len(), x.len() * 4);
                assert!(fine[..before * 4].iter().all(|v| *v == 0.0) && fine.iter().all(|v| v.is_finite() && v.abs() < 1.5));
            }
        }
    }

    #[test]
    fn what_comes_after_it_and_its_loop_go_on_as_they_were() {
        let v = &VOICES[0];
        let sound = disk(v, 0.8, 0, v.points);
        let x = [&sound[..], &other(3000, 0.5)].concat();
        let f = find(&x).unwrap();
        assert!(f.len.abs_diff(v.points) <= BLOCK, "{}", f.len);
        let (new, turn) = f.instead(&x, Some(&x[4000..5000]));
        assert_eq!((&new[f.len..], turn.as_deref(), new.len()), (&x[f.len..], Some(&x[4000..5000]), x.len()));
        let mut fine = vec![9.0; x.len() * 2];
        f.over(&mut fine, 2, x.len(), true);
        assert!(fine[f.len * 2..].iter().all(|v| *v == 9.0) && fine.len() == x.len() * 2);
        // A loop at the end of the sound itself is made anew with it, and joins as it did.
        let f = find(&sound).unwrap();
        let (new, turn) = f.instead(&sound, Some(&sound[2000..]));
        assert_eq!(turn.as_deref(), Some(&new[2000..]));
    }

    fn synth(v: &Voice) -> Synth {
        let x = disk(v, 0.8, 0, v.points);
        find(&x).unwrap().synth(&x, 4).unwrap()
    }

    /// How strong it is between two moments, in dB, and how much of that lies above the first few overtones.
    fn strength(x: &[f32], rate: f64, [from, to]: [f64; 2], corner: f64) -> [f32; 2] {
        let part = &x[(from * rate) as usize..((to * rate) as usize).min(x.len())];
        let mut high: Vec<f64> = part.iter().map(|v| f64::from(*v)).collect();
        without_bass(&mut high, corner / rate);
        let high: Vec<f32> = high.into_iter().map(|v| v as f32).collect();
        [db(power(part), part.len() as f32), db(power(&high), power(part))]
    }

    #[test]
    fn a_note_of_its_own_is_as_high_and_as_loud_as_on_the_disk() {
        for v in &VOICES {
            let s = synth(v);
            let recording = v.play(v.points, 4);
            for tone in [-12, -7, -3, 0, 4, 7, 12] {
                let speed = v.middle * (f64::from(tone) / 12.0).exp2();
                let n = s.note(speed, 1.0, 0).data;
                let rate = speed * 4.0;
                let [[own, its_top], [was, top]] = [&n, &recording[..]].map(|x| strength(x, rate, [0.0, 0.25], 700.0));
                let louder = own - was - db(s.loud * s.loud, 1.0);
                let [hz, disk] = [&n, &recording[..]].map(|x| crate::engine::restore::pitch(&x.iter().step_by(4).copied().collect::<Vec<_>>()).unwrap());
                let cents = 1200.0 * (hz / disk).log2();
                println!("{} {tone:+}: {louder:+.2} dB, {cents:+.0} cents, top {its_top:.1} dB, disk {top:.1}", v.name);
                assert!(louder.abs() < 1.5 && cents.abs() < 25.0);
                // Where the disk gets dull, this does not.
                assert!(tone > -12 || its_top > top + 4.0);
            }
        }
    }

    #[test]
    fn a_note_follows_the_hand_and_ends_softly() {
        for v in &VOICES {
            let s = synth(v);
            let long = |octaves: f64| s.note(v.middle * octaves.exp2(), 1.0, 0).len as f64 / octaves.exp2();
            // A sample would be four times as long.
            assert!((1.0..1.6).contains(&(long(-1.0) / long(1.0))), "{}", long(-1.0) / long(1.0));
            let rate = v.middle * 4.0;
            let [soft, strong, next, again] = [(0.25, 0), (1.0, 0), (1.0, 1), (1.0, 4)].map(|(touch, turn)| s.note(v.middle, touch, turn).data);
            let top = |x: &[f32]| strength(x, rate, [0.02, 0.25], 700.0)[1];
            println!("{}: top {:.1} dB, soft {:.1}", v.name, top(&strong), top(&soft));
            assert!(top(&strong) > top(&soft) + 2.0);
            let apart = db(left(&strong, &next, 1.0), power(&strong));
            println!("{}: {apart:.1} dB from one to the next", v.name);
            assert!((-40.0..-8.0).contains(&apart) && Arc::ptr_eq(&strong, &again));
            for x in [soft, strong, next] {
                let most = x.iter().fold(0.0, |a: f32, b| a.max(b.abs()));
                let end = x[x.len() - 100..].iter().fold(0.0, |a: f32, b| a.max(b.abs()));
                assert!(x[0].abs() < 0.02 * most && end < 0.003 * most, "{} {end} {most}", x[0]);
            }
        }
    }

    #[test]
    fn no_note_is_too_much() {
        let s = synth(&VOICES[1]);
        for speed in [0.0, -1.0, 1e-300, 54.0, 1e5, 1e300, f64::INFINITY, f64::NAN] {
            for touch in [-1.0, 0.0, 9.0, f32::NAN] {
                let n = s.note(speed, touch, u32::MAX);
                assert!(n.len == n.data.len() && (4000..400_000).contains(&n.len) && n.data.iter().all(|v| v.abs() < 1.5), "{speed} {touch} {}", n.len);
            }
        }
        for turn in 0..KEPT as u32 + 4 {
            s.note(5e4, (turn / 4) as f32 / 16.0, turn);
        }
        assert!((1..=KEPT).contains(&s.made.lock().unwrap().len()));
    }

    #[test]
    fn only_a_sound_that_is_whole_is_played_by_the_synth() {
        let sound = famous();
        let has = |x: &[f32], looped: Option<&[f32]>, rebuilt| {
            let top = crate::engine::restore::Top::Heard(crate::engine::restore::More { rebuilt, ..Default::default() });
            crate::engine::restore::restore(x, looped, top).synth.is_some_and(|s| s.known())
        };
        assert!(has(&sound, None, true) && has(&[&sound[..], &[0.0; 5000]].concat(), None, true) && has(&sound[..2000], None, true));
        assert!(!has(&sound, None, false) && !has(&sound, Some(&sound[1000..]), true) && !has(&[&sound[..], &other(3000, 0.5)].concat(), None, true));
    }

    #[test]
    fn everything_else_is_left_alone() {
        let own = famous();
        let backwards: Vec<f32> = own.iter().rev().copied().collect();
        let faster: Vec<f32> = own.iter().step_by(2).copied().collect();
        for x in [vec![], vec![0.0; 9000], vec![1.0; 5000], vec![f32::NAN; 5000], vec![f32::INFINITY; 5000], vec![1e30; 5000], other(9000, 0.0), other(9000, 0.98), backwards, faster, own[..HEAD].to_vec(), own[600..].to_vec()] {
            assert!(find(&x).is_none());
        }
    }
}
