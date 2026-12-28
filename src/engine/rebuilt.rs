//! Sounds that everybody had, made again by the kind of chip they came from.
//!
//! In 1987 the first tracker came with a disk of sounds, ST-01. Some of them were recorded from a Yamaha with four
//! operators, and such a sound is no more than some forty numbers. They were found by listening to the recordings
//! until chip and disk agreed point by point; see docs/research-recreating-sounds.md. Made from the numbers a sound
//! has neither the noise of 8 bits nor a top that stops at half the rate. No recording is kept here: a sample is
//! known by comparing it with what the numbers give, and one that is not known is left alone.
use super::dsp::windowed_sinc;
use std::f64::consts::{PI, SQRT_2, TAU};
use std::sync::OnceLock;

/// The chip's own points per second, against the lowest C that the sounds were recorded from.
const CHIP: f64 = 55_930.39 / 130.812_8;
/// Points at the beginning that tell which sound it is, and how many may have been put before it.
const HEAD: usize = 1024;
const LATE: usize = 32;
/// How much of these must be the same, and what may be left over in a stretch of `BLOCK` points and altogether, as shares of the power.
const ALIKE: f32 = 0.985;
const BLOCK: usize = 256;
const LEFT: [f32; 2] = [0.04, 0.008];
/// Points that go from one sound to the other.
const FADE: usize = 400;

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
}

const fn wave(ratio: u8, [down, attack, fall, until, then, ahead]: [f64; 6]) -> Wave {
    Wave { ratio, down, attack, fall, until, then, ahead }
}

include!("rebuilt_voices.rs");

impl Wave {
    /// How strong it is so many points after the key.
    fn strength(&self, t: f64) -> f64 {
        const SILENT: f64 = 96.8;
        const OVER: f64 = 0.8;
        let speed = self.attack.exp();
        let top = (SILENT / OVER).ln() / speed;
        let down = if t < top {
            SILENT * (-speed * t).exp() - OVER
        } else {
            let (t, fall) = (t - top, self.fall.exp());
            let turn = self.until / fall;
            if t < turn { fall * t } else { self.until + self.then.exp() * (t - turn) }
        };
        let db = self.down + down;
        if db > 96.0 { 0.0 } else { 10f64.powf(-db / 20.0) }
    }
}

impl Voice {
    /// The first `len` points of the sound, `up` for each on the disk. What lies above the recorder's upper corner is
    /// left in if the points are to be finer than they were.
    fn play(&self, len: usize, up: usize) -> Vec<f32> {
        let key = (127.8 / self.period).log2().round();
        // The chip's points for each of the sample's.
        let rate = CHIP / key.exp2() / self.period;
        let speed = (self.cents / 1200.0).exp2() / self.period;
        let total = ((self.before + len as f64 + 60.0) * rate) as usize;
        let sine = |turns: f64| (turns * TAU).sin();
        let back = if self.own < 0.01 { 0.0 } else { (self.own - 7.0).exp2() };
        let mut last = [0.0; 2];
        let mut out: Vec<f64> = (0..total).map(|i| {
            let t = i as f64 / rate;
            let base = t * speed + self.sway[0] * sine(self.sway[1] * (t - self.before) + self.sway[2]);
            let strength: [f64; 4] = std::array::from_fn(|k| self.waves[k].strength(t));
            // At its loudest one wave turns another by four turns.
            let wave = |k: usize, bent: f64| strength[k] * sine(base * f64::from(self.waves[k].ratio) + self.waves[k].ahead * t + 4.0 * bent);
            let four = wave(3, (last[0] + last[1]) * back / 4.0);
            last = [four, last[0]];
            match self.way {
                1 => wave(0, wave(1, wave(2, four))),
                2 => wave(0, wave(1, wave(2, 0.0) + four)),
                3 => wave(0, wave(1, wave(2, 0.0)) + four),
                4 => wave(0, wave(2, four) + wave(1, 0.0)),
                5 => wave(2, four) + wave(0, wave(1, 0.0)),
                6 => wave(0, four) + wave(1, four) + wave(2, four),
                7 => wave(0, 0.0) + wave(1, 0.0) + wave(2, four),
                _ => wave(0, 0.0) + wave(1, 0.0) + wave(2, 0.0) + four,
            }
        }).collect();
        self.record(&mut out, rate, up > 1);
        let step = rate / up as f64;
        let cutoff = 0.49 * (1.0 / step).min(1.0);
        let half = (16.0 / cutoff).ceil();
        // The window is not as loud as what it is a window of.
        let sum: f64 = (-(half as i64)..=half as i64).map(|k| windowed_sinc(k as f64, half, cutoff)).sum();
        (0..len * up).map(|i| {
            let at = self.before * rate + i as f64 * step;
            let from = (at - half).ceil().max(0.0) as usize;
            let to = ((at + half) as usize + 1).min(out.len());
            let near = out.get(from..to).unwrap_or_default();
            (near.iter().enumerate().map(|(k, v)| v * windowed_sinc(at - (from + k) as f64, half, cutoff)).sum::<f64>() / sum) as f32
        }).collect()
    }

    /// What the recorder did to it.
    fn record(&self, x: &mut [f64], rate: f64, open: bool) {
        let keep = (-TAU * self.recorder[0] / rate).exp();
        for _ in 0..2 {
            let (mut before, mut y) = (0.0, 0.0);
            for v in x.iter_mut() {
                y = keep * y + (*v - before) * (1.0 + keep) / 2.0;
                before = std::mem::replace(v, y);
            }
        }
        if open {
            return;
        }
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
