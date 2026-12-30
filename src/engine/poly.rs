//! Three sounds of the disk ST-01 that came from a Korg Poly-800, and the synthesizer that plays them.
//!
//! The sample only tells which sound it is. What is heard is the instrument, with everything that the recording lost: 8 bits, a
//! top that ends at 4 kHz, and one of its two outputs. It is built as the service manual shows it. Each of two oscillators adds
//! four square waves an octave apart, 1, 1/2, 1/4 and 1/8 as strong, which gives a sawtooth in sixteen steps. All go through one
//! filter with four poles, and then a copy with a delay that goes up and down is added for one output, and taken away for the
//! other. How the filter stood was measured in the recordings, see docs/research-recreating-sounds.md.
//!
//! No recording is kept: a sample is known by comparing it with what the numbers give.
use std::collections::HashMap;
use std::f64::consts::TAU;
use std::sync::{Arc, Mutex, OnceLock};

/// Points that tell which sound it is and from which place in it.
const HEAD: usize = 512;
/// How much of these must be the same, and how much of all.
const ALIKE: f32 = 0.96;
const SAME: f32 = 0.985;
/// The least that a sample must have, or a few turns of any tone would do.
const LEAST: usize = 1024;
/// Overtones at three moments.
const MOMENTS: usize = 3;
/// Points of a turn that are worked out.
const TABLE: usize = 2048;

struct Voice {
    name: &'static str,
    /// How long it is on the disk.
    points: usize,
    /// Turns of the first oscillator for each point, and how much faster the second is, as a share.
    cycle: f64,
    apart: f64,
    /// Where in their turn the two begin.
    begins: [f64; 2],
    /// Where the chorus is at the beginning: 0 shortest, 1 longest, 2 shortest again.
    chorus: f64,
    /// What a one in the table stands for.
    loud: f64,
    /// The key that was pressed, in cycles a second, and how loud each oscillator is, in dB.
    key: f64,
    strong: [f64; 2],
    /// How loud it is at the three moments, in dB, and where the filter then has its four poles, in cycles a second.
    loudness: [f64; MOMENTS],
    open: [f64; MOMENTS],
    /// How much stronger than four plain poles it is around them, in dB, and below what there is no bass.
    knee: f64,
    bass: f64,
    /// For each overtone: the first oscillator, its copy, the second and its copy, each at three moments; real parts and then
    /// the others.
    overtones: &'static [[i16; 24]],
}

include!("poly_voices.rs");

/// The two oscillators and the chorus at one point.
#[derive(Clone, Copy)]
struct Motion {
    cycles: [f64; 2],
    begins: [f64; 2],
    chorus: f64,
    half: f64,
}

impl Motion {
    /// Where the four ways are in their turn.
    fn at(&self, t: f64) -> [f64; 4] {
        let swing = 1.0 - (1.0 - (self.chorus + t / self.half).rem_euclid(2.0)).abs();
        let late = CHORUS[0] + (CHORUS[1] - CHORUS[0]) * swing;
        let [a, b] = [0, 1].map(|i| self.begins[i] + self.cycles[i] * t);
        [a, a - self.cycles[0] * late, b, b - self.cycles[1] * late]
    }
}

impl Voice {
    fn motion(&self) -> Motion {
        Motion { cycles: [self.cycle, self.cycle * (1.0 + self.apart)], begins: self.begins, chorus: self.chorus, half: CHORUS[2] }
    }

    /// How much each moment counts at a point.
    fn moments(&self, t: f64) -> [f32; MOMENTS] {
        let at = (t / (self.points - 1) as f64).clamp(0.0, 1.0).powf(0.7) * (MOMENTS - 1) as f64;
        std::array::from_fn(|m| (1.0 - (at - m as f64).abs()).max(0.0) as f32)
    }

    /// One turn of each way at each moment, with some points of the next one.
    fn turns(&self) -> Vec<[f32; 4 * MOMENTS]> {
        (0..TABLE + 3).map(|i| {
            let mut sum = [0.0; 4 * MOMENTS];
            for (k, o) in self.overtones.iter().enumerate() {
                // One point ahead, for the curve through four of them.
                let (s, c) = (TAU * ((k + 1) * (i + TABLE - 1) % TABLE) as f64 / TABLE as f64).sin_cos();
                for (j, s_) in sum.iter_mut().enumerate() {
                    *s_ += (f64::from(o[j]) * c - f64::from(o[j + 4 * MOMENTS]) * s) * self.loud;
                }
            }
            sum.map(|v| v as f32)
        }).collect()
    }

    /// `n` points from the first on, with so much of each moment.
    fn play(&self, table: &[[f32; 4 * MOMENTS]], motion: Motion, n: usize, share: impl Fn(usize) -> [f32; MOMENTS]) -> Vec<f32> {
        (0..n).map(|i| {
            let share = share(i);
            motion.at(i as f64).iter().enumerate().map(|(way, turn)| {
                let at = turn.rem_euclid(1.0) * TABLE as f64;
                let (j, p) = ((at as usize).min(TABLE - 1), at.fract() as f32);
                let four = &table[j..j + 4];
                share.iter().enumerate().filter(|s| *s.1 > 0.0).map(|(m, s)| {
                    let [a, b, c, d] = std::array::from_fn(|x| four[x][MOMENTS * way + m]);
                    s * (b + 0.5 * p * (c - a + p * (2.0 * a - 5.0 * b + 4.0 * c - d + p * (3.0 * (b - c) + d - a))))
                }).sum::<f32>()
            }).sum()
        }).collect()
    }
}

/// A sound, and all of it as it is on the disk but without the noise.
type Known = (&'static Voice, Vec<f32>);

fn known() -> &'static [Known] {
    static ALL: OnceLock<Vec<Known>> = OnceLock::new();
    ALL.get_or_init(|| VOICES.iter().map(|v| {
        let table = v.turns();
        let plain = v.play(&table, v.motion(), v.points, |i| v.moments(i as f64));
        (v, plain)
    }).collect())
}

/// A sound that was found in a sample.
pub struct Found {
    which: &'static Known,
    /// Where in it the sample begins, and how loud it is there.
    at: usize,
    loud: f32,
}

fn both(x: &[f32], y: &[f32]) -> f32 {
    let (a, b) = (x.chunks_exact(8), y.chunks_exact(8));
    let rest = a.remainder().iter().zip(b.remainder()).map(|(a, b)| a * b).sum::<f32>();
    a.zip(b).fold([0.0f32; 8], |s, (a, b)| std::array::from_fn(|i| s[i] + a[i] * b[i])).iter().sum::<f32>() + rest
}

/// The sound that this sample is a part of, from any place in it, if it is one of the three.
pub fn find(x: &[f32]) -> Option<Found> {
    if x.len() < LEAST {
        return None;
    }
    let head = &x[..HEAD];
    let strong = both(head, head);
    if strong < 1e-3 {
        return None;
    }
    known().iter().filter_map(|which| {
        let plain = &which.1;
        let places = plain.len().checked_sub(x.len())?;
        let mut own = both(&plain[..HEAD], &plain[..HEAD]);
        let (mut best, mut at) = (0.0, 0);
        for i in 0..=places {
            let alike = both(head, &plain[i..][..HEAD]).abs() / (strong * own.max(1e-6)).sqrt();
            if alike > best {
                (best, at) = (alike, i);
            }
            own += plain.get(i + HEAD).map_or(0.0, |v| v * v) - plain[i] * plain[i];
        }
        let y = &plain[at..][..x.len()];
        let (common, own, all) = (both(x, y), both(y, y), both(x, x));
        let same = common.abs() / (own * all).sqrt();
        (best > ALIKE && same > SAME).then_some((same, Found { which, at, loud: common / own }))
    }).max_by(|a, b| a.0.total_cmp(&b.0)).map(|f| f.1)
}

impl Found {
    pub fn name(&self) -> &'static str {
        self.which.0.name
    }

    /// Who plays it: `len` points of the sample, `up` for each, and what it goes on with are the last `looped` of them.
    pub fn synth(&self, len: usize, looped: Option<usize>, up: usize) -> Synth {
        let voice = self.which.0;
        let hold = looped.map(|l| {
            // As it is on the whole in the composer's loop.
            let l = l.clamp(1, len);
            let shares: Vec<_> = (0..64).map(|i| voice.moments((self.at + len - l) as f64 + (i as f64 + 0.5) * l as f64 / 64.0)).collect();
            std::array::from_fn(|m| shares.iter().map(|s| s[m]).sum::<f32>() / 64.0)
        });
        let mut synth = Synth { voice, at: self.at, len, up, hold, level: [1.0; 2], made: Mutex::default() };
        // The two oscillators and the chorus swell and fade together, and nobody knows where the song will catch them. On the whole it
        // is to be as loud as the composer heard it, and so is what it holds.
        let (left, _, first) = synth.play(DISK, 0.0, 0);
        let power = |x: &[f32]| x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32;
        let was = &self.which.1[self.at..][..len];
        let even = |was: &[f32], is: &[f32]| self.loud * (power(was) / power(is).max(1e-9)).sqrt();
        let begins = even(was, &left[..(len * up).min(first)]);
        synth.level = [begins, looped.filter(|_| first < left.len()).map_or(begins, |l| even(&was[len - l.clamp(1, len)..], &left[first..]))];
        synth
    }
}

/// Points a second on the disk.
const DISK: f64 = 8287.0;
/// How far the filter follows the key. The synth has none, half and all of it.
const TRACKS: f64 = 0.5;
/// Seconds that the copy comes later, at least and at most, and how long it takes from one to the other and back.
const DELAY: [f64; 2] = [0.00088, 0.00626];
const SWING: f64 = 2.0 * CHORUS[2] / DISK;
/// How much of the copy goes to the first output, and how much of the straight sound and of the copy to the second. These are
/// the resistors around IC2: 47k, 39k, 100k and 75k.
const OUT: f64 = 39.0 / 47.0;
const OTHER: [f64; 2] = [75.0 / 47.0 - 0.75, -0.75 * 39.0 / 47.0];
/// The corners of the filters before and after the delay line, in cycles a second: 12k with 1.2n, and three times with 680p.
const LINE: [f64; 2] = [11_050.0, 19_500.0];
/// The highest overtone that is made, in cycles a second and as a share of the points.
const HIGHEST: f64 = 20_000.0;
const ROOM: f64 = 0.45;
/// Points of a turn for all of these.
const FINE: usize = 8192;
/// How much of the way the speed of a note follows its pitch, where a sample goes all of it.
const FOLLOW: f64 = 0.25;
/// Half tones that a note may be away from the disk's, and from the usual one.
const REACH: f64 = 36.0;
/// Seconds in which a note comes, in which it gets to what it holds, and until it is gone after the key was let go.
const COMES: f64 = 0.0015;
const SOFT: f64 = 0.25;
const RING: f64 = 0.35;
/// Notes in a row that are not the same: neither the oscillators nor the chorus wait for the key.
const TURNS: u32 = 4;
/// Points of all the notes that are kept, more or less.
const KEPT: usize = 6_000_000;

/// The first output, half of what the second one lacks of it, and where the loop begins.
pub type Note = (Arc<[f32]>, Arc<[f32]>, usize);

/// Plays one of the sounds as the Poly-800 does.
pub struct Synth {
    voice: &'static Voice,
    at: usize,
    len: usize,
    up: usize,
    /// How loud its beginning is, and what it holds.
    level: [f32; 2],
    /// How much of each moment there is for as long as the key is down, if the composer had a loop.
    hold: Option<[f32; MOMENTS]>,
    made: Mutex<HashMap<(i8, i8, u32), Note>>,
}

impl Voice {
    /// What the filter does at a moment to `hz` when `key` is down, as a factor.
    fn lets_through(&self, moment: usize, hz: f64, key: f64) -> f64 {
        let up = hz / (self.open[moment] * (key / self.key).powf(TRACKS));
        let through = self.loudness[moment] - 40.0 * (1.0 + up * up).log10() + self.knee * (-(up.ln() / 0.35).powi(2)).exp() - 10.0 * (1.0 + (self.bass / hz).powi(4)).log10();
        10f64.powf(through / 20.0)
    }

    /// One turn of an oscillator at each moment, straight on and through the delay line, with some points of the next one.
    fn fine(&self, key: f64, top: f64) -> Vec<[f32; 2 * MOMENTS]> {
        let mut all = vec![[0.0f64; 2 * MOMENTS]; FINE + 3];
        let sines: Vec<f64> = (0..FINE).map(|i| (TAU * i as f64 / FINE as f64).sin()).collect();
        for k in 1..=((top / key) as usize).clamp(1, FINE / 8) {
            // Every sixteenth overtone belongs to a fifth square wave that is not there.
            if k % 16 == 0 {
                continue;
            }
            let hz = k as f64 * key;
            let line = 1.0 / ((1.0 + (hz / LINE[0]).powi(2)) * (1.0 + (hz / LINE[1]).powi(2)).powi(3));
            let loud: [f64; MOMENTS] = std::array::from_fn(|m| self.lets_through(m, hz, key) / k as f64);
            for (i, sum) in all.iter_mut().enumerate() {
                // One point ahead, for the curve through four of them.
                let s = sines[k * (i + FINE - 1) % FINE];
                for m in 0..MOMENTS {
                    sum[m] += s * loud[m];
                    sum[m + MOMENTS] += s * loud[m] * line;
                }
            }
        }
        all.into_iter().map(|s| s.map(|v| v as f32)).collect()
    }
}

impl Synth {
    /// `speed` is points of the sample per second, `higher` how many times higher than usual, and `turn` counts the notes.
    pub fn note(&self, speed: f64, higher: f64, turn: u32) -> Note {
        let tone = |x: f64| (12.0 * x.log2()).round().clamp(-REACH, REACH) as i8;
        let key = (tone(speed / DISK), tone(higher), turn % TURNS);
        let made = || self.made.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(n) = made().get(&key) {
            return n.clone();
        }
        let note = self.play(DISK * (f64::from(key.0) / 12.0).exp2(), f64::from(key.1) / 12.0, key.2);
        let mut made = made();
        if made.values().map(|n| 2 * n.0.len()).sum::<usize>() > KEPT {
            made.clear();
        }
        made.entry(key).or_insert(note).clone()
    }

    fn play(&self, speed: f64, octaves: f64, turn: u32) -> Note {
        let v = self.voice;
        // Points a second, and cycles a second of the first oscillator.
        let rate = speed * self.up as f64;
        let key = v.cycle * speed;
        let table = v.fine(key, HIGHEST.min(ROOM * rate));
        // A high note goes on nearly as slowly as a low one.
        let hurry = ((FOLLOW - 1.0) * octaves).exp2();
        let first = (self.len as f64 / hurry * self.up as f64).round() as usize;
        // The loop closes when the chorus has come back, or nearly so, and the oscillators have met as often as they do by then.
        let beat = 1.0 / (key * v.apart);
        let beats = (1..9).map(f64::from).min_by(|a, b| (a * beat / SWING).ln().abs().total_cmp(&(b * beat / SWING).ln().abs())).unwrap_or(1.0);
        let round = (beats * beat).clamp(0.7 * SWING, 1.6 * SWING);
        let n = (round * rate).round();
        let turns = (key * n / rate).round();
        let n = if self.hold.is_some() { n as usize } else { 0 };
        let (cycles, swing) = if n > 0 { ([turns / n as f64, (turns + beats) / n as f64], n as f64) } else { ([key / rate, key * (1.0 + v.apart) / rate], SWING * rate) };
        let ring = if n > 0 { 0 } else { (RING * rate) as usize };
        let soft = (SOFT * rate) as usize;
        let on = if n > 0 { soft } else { 0 };
        let all = first + on + n + ring;
        // The first note begins as the one on the disk did.
        let by = f64::from(turn) * 0.381_966;
        let begins = [0, 1].map(|i| v.begins[i] + v.cycle * (1.0 + v.apart * i as f64) * self.at as f64 + by * (1.0 + i as f64));
        let chorus = v.chorus / 2.0 + self.at as f64 / (2.0 * CHORUS[2]) + by;
        let loud = v.strong.map(|db| 10f64.powf(db / 20.0) as f32);
        let end = v.moments((self.at + self.len) as f64);
        // How much of what it holds there is already.
        let held = |i: usize| if n > 0 && i + soft > first { ((i + soft - first) as f32 / (2 * soft) as f32).min(1.0) } else { 0.0 };
        let share = |i: usize| -> [f32; MOMENTS] {
            let own = if i < first { v.moments(self.at as f64 + i as f64 * hurry / self.up as f64) } else { end };
            match self.hold {
                Some(hold) => std::array::from_fn(|m| own[m] + (hold[m] - own[m]) * held(i)),
                None => own,
            }
        };
        let read = |turn: f64, share: &[f32; MOMENTS], way: usize| {
            let at = turn.rem_euclid(1.0) * FINE as f64;
            let (j, p) = ((at as usize).min(FINE - 1), at.fract() as f32);
            let four = &table[j..j + 4];
            let [a, b, c, d] = std::array::from_fn(|x| (0..MOMENTS).map(|m| four[x][MOMENTS * way + m] * share[m]).sum::<f32>());
            b + 0.5 * p * (c - a + p * (2.0 * a - 5.0 * b + 4.0 * c - d + p * (3.0 * (b - c) + d - a)))
        };
        let falls = 10f64.powf(-3.0 / ring.max(1) as f64);
        let (mut one, mut half) = (Vec::with_capacity(all), Vec::with_capacity(all));
        for i in 0..all {
            let t = i as f64;
            let share = share(i);
            let late = {
                let s = 1.0 - (1.0 - 2.0 * (chorus + t / swing).rem_euclid(1.0)).abs();
                (DELAY[0] + (DELAY[1] - DELAY[0]) * s) * rate
            };
            let (mut dry, mut wet) = (0.0, 0.0);
            for o in 0..2 {
                dry += loud[o] * read(begins[o] + cycles[o] * t, &share, 0);
                wet += loud[o] * read(begins[o] + cycles[o] * (t - late), &share, 1);
            }
            let mut by = (t / (COMES * rate)).min(1.0) * f64::from(self.level[0] + (self.level[1] - self.level[0]) * held(i));
            if i >= first && ring > 0 {
                let t = (i - first) as f64;
                by *= falls.powf(t) * (10.0 * (1.0 - t / ring as f64)).min(1.0);
            }
            let (dry, wet) = (f64::from(dry) * by, f64::from(wet) * by);
            let out = dry + OUT * wet;
            one.push(out as f32);
            half.push((0.5 * (out - OTHER[0] * dry - OTHER[1] * wet)) as f32);
        }
        (one.into(), half.into(), if n > 0 { first + on } else { all })
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::engine::restore::{Care, More, Top, restore_with};
    use std::sync::Arc;

    /// As it is on the disk: a part of it, some softer, rounded to 8 bits.
    fn disk(which: usize, from: usize, len: usize, loud: f32) -> Vec<f32> {
        known()[which].1[from..][..len].iter().map(|v| (v * loud * 128.0).round() / 128.0).collect()
    }

    fn db(a: f32, b: f32) -> f32 {
        20.0 * (a / b).log10()
    }

    #[test]
    fn a_part_of_each_is_known_and_where_it_is_from() {
        for (which, (voice, ..)) in known().iter().enumerate() {
            for (from, len) in [(0, voice.points), (0, 2000), (700, 1900), (voice.points - 1500, 1500)] {
                for loud in [1.0, -0.8] {
                    let f = find(&disk(which, from, len, loud)).unwrap_or_else(|| panic!("{} {from} {len} {loud}", voice.name));
                    assert_eq!((f.name(), f.at), (voice.name, from));
                    assert!((f.loud - loud).abs() < 0.01, "{} {}", voice.name, f.loud);
                }
            }
        }
    }

    #[test]
    fn nothing_else_is() {
        for (voice, ..) in known() {
            // The same tone with all its overtones, without the second oscillator and the chorus, or with others.
            for apart in [0.0, voice.apart * 0.6, voice.apart * 1.5] {
                let saw = |t: f64| 2.0 * t.rem_euclid(1.0) - 1.0;
                let x: Vec<f32> = (0..2500).map(|i| 0.3 * (saw(voice.cycle * f64::from(i)) + saw(voice.cycle * (1.0 + apart) * f64::from(i) + 0.3)) as f32).collect();
                assert!(find(&x).is_none(), "{} {apart}", voice.name);
            }
            let sine: Vec<f32> = (0..2500).map(|i| 0.5 * (TAU * voice.cycle * f64::from(i)).sin() as f32).collect();
            assert!(find(&sine).is_none());
        }
        let mut seed = 3u32;
        let hiss: Vec<f32> = (0..2500).map(|_| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 16) as f32 / 65536.0 - 0.5
        }).collect();
        assert!(find(&hiss).is_none() && find(&[0.0; 3000]).is_none() && find(&[]).is_none() && find(&[f32::NAN; 3000]).is_none());
    }

    /// The first of the sounds, as a song would have it.
    pub fn famous() -> Vec<f32> {
        one(0).0
    }

    fn one(which: usize) -> (Vec<f32>, Synth) {
        let voice = known()[which].0;
        let x = disk(which, 0, voice.points, 1.0);
        let synth = find(&x).unwrap().synth(x.len(), Some(voice.points / 2), 8);
        (x, synth)
    }

    /// How strong it is from `from` to `to`, in cycles for each point.
    fn band(x: &[f32], from: f64, to: f64) -> f64 {
        let n = x.len().min(1 << 14);
        let part = &x[(x.len() - n) / 2..][..n];
        let steps = ((to - from) * n as f64).ceil().min(3000.0);
        (0..steps as usize).map(|i| {
            let w = TAU * (from + (to - from) * (i as f64 + 0.5) / steps);
            let (re, im) = part.iter().enumerate().fold((0.0, 0.0), |(re, im), (i, v)| {
                let v = f64::from(*v) * (0.5 - 0.5 * (TAU * i as f64 / n as f64).cos());
                let (s, c) = (w * i as f64).sin_cos();
                (re + v * c, im + v * s)
            });
            re * re + im * im
        }).sum::<f64>() * (to - from) / steps / n as f64
    }

    /// It must be as loud as the sample, and brighter where the sample has nothing more. Two of the three were open to the top.
    #[test]
    fn it_is_as_loud_as_the_sample_and_goes_on_above_it() {
        let power = |x: &[f32]| x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32;
        let mut fine = true;
        for (which, bright) in [true, true, false].into_iter().enumerate() {
            let (x, synth) = one(which);
            let (left, _, first) = synth.note(DISK, 1.0, 0);
            let half = x.len() / 2;
            let off = [db(power(&left[..first]), power(&x)), db(power(&left[first..]), power(&x[half..]))];
            let rate = 8.0 * DISK;
            let [low, high] = [(1000.0, 4000.0), (4300.0, 12_000.0)].map(|(a, b)| band(&left[first..], a / rate, b / rate));
            let above = 10.0 * (high / low).log10();
            println!("{}: {off:.1?} dB against the sample, and above it {above:.1} dB", synth.voice.name);
            fine &= off.iter().all(|d| d.abs() < 2.0) && (above > -35.0) == bright;
        }
        assert!(fine);
    }

    /// The two outputs differ, both are about as loud, and the loop closes in both as smoothly as it goes on, at any pitch.
    #[test]
    fn it_has_two_outputs_and_its_loop_closes() {
        for which in 0..3 {
            let (_, synth) = one(which);
            for speed in [DISK / 2.0, 7389.0, 2.0 * DISK] {
                let (left, half, first) = synth.note(speed, speed / DISK, 1);
                let right: Vec<f32> = left.iter().zip(&half[..]).map(|(l, h)| l - 2.0 * h).collect();
                let key = synth.voice.cycle * speed;
                let on = |x: &[f32]| x[first..].iter().map(|v| v * v).sum::<f32>();
                let common = left[first..].iter().zip(&right[first..]).map(|(a, b)| a * b).sum::<f32>() / (on(&left) * on(&right)).sqrt();
                let seconds = (left.len() - first) as f64 / (speed * 8.0);
                println!("{} at {speed:.0}: alike {common:.2}, right {:.1} dB louder, loop of {seconds:.2} s", synth.voice.name, db(on(&right), on(&left)));
                // Where a turn is much longer than the delay, the copy takes the bass away from the second output.
                let least = if key < 100.0 { -15.0 } else { -3.0 };
                assert!(common < 0.8 && (least..3.0).contains(&db(on(&right), on(&left))) && (1.4..3.4).contains(&seconds));
                for x in [&left[..], &right] {
                    let bend = |a: f32, b: f32, c: f32| (a - 2.0 * b + c).abs();
                    let usual = x[first..].windows(3).map(|w| bend(w[0], w[1], w[2])).fold(0.0, f32::max);
                    let end = x.len();
                    let join = bend(x[end - 2], x[end - 1], x[first]).max(bend(x[end - 1], x[first], x[first + 1]));
                    let there = bend(x[first - 2], x[first - 1], x[first]).max(bend(x[first - 1], x[first], x[first + 1]));
                    assert!(join <= 1.5 * usual && there <= 1.5 * usual, "{join} {there} {usual}");
                }
            }
        }
    }

    /// How long a note takes to make. The song waits for it.
    #[test]
    #[ignore = "tells only"]
    fn how_long_a_note_takes() {
        for which in 0..3 {
            let (_, synth) = one(which);
            for higher in [0.5, 1.0, 2.0] {
                let speed = DISK * higher;
                let begun = std::time::Instant::now();
                (0..4).for_each(|_| _ = synth.voice.fine(synth.voice.cycle * speed, HIGHEST));
                let table = begun.elapsed().as_secs_f64() / 4.0;
                let begun = std::time::Instant::now();
                let n = (0..4).map(|t| synth.play(speed, 0.0, t).0.len()).max().unwrap();
                println!("{} x{higher}: {:.0} ms for {n} points, {:.0} ms of it for the table", synth.voice.name, begun.elapsed().as_secs_f64() * 250.0, table * 1000.0);
            }
        }
    }

    #[test]
    fn it_plays_whatever_a_song_asks_for() {
        let (_, synth) = one(0);
        for speed in [0.0, -1.0, 1e300, f64::NAN] {
            for higher in [0.0, 1e9, f64::NAN] {
                let (a, b, first) = synth.note(speed, higher, u32::MAX);
                assert!(a.len() == b.len() && first <= a.len() && a.len() < 3_000_000 && a.iter().chain(&b[..]).all(|v| v.abs() < 3.0), "{speed} {higher} {}", a.len());
            }
        }
    }

    /// Which songs have one: `SONGS` is a file with their paths.
    #[test]
    #[ignore]
    fn who_has_them() {
        for path in std::fs::read_to_string(std::env::var("SONGS").unwrap()).unwrap().lines() {
            let Ok(song) = crate::Song::open(std::path::Path::new(path)) else { continue };
            let song = Arc::new(song);
            let work = crate::engine::work::work(&song, 0, 60.0, &Default::default(), &|| true);
            for s in work.synths.iter().filter(|s| matches!(s.known, crate::engine::restore::Recipe::Oscillators(..))) {
                println!("HAS {:?} {} {path}", s.known, song.instrument(s.who).1);
            }
        }
    }

    /// The sounds of the disk itself, which is not in the repository: `DISK` is the folder with them.
    #[test]
    #[ignore]
    fn it_is_what_the_disk_has() {
        for (voice, plain) in known() {
            let raw = std::fs::read(std::path::Path::new(&std::env::var("DISK").unwrap()).join(voice.name)).unwrap();
            let raw = raw.windows(4).position(|w| w == b"BODY").map_or(&raw[..], |i| &raw[i + 8..]);
            let x: Vec<f32> = raw.iter().map(|b| f32::from(*b as i8) / 128.0).collect();
            let now = std::time::Instant::now();
            let f = find(&x);
            println!("{}: {} points, model {}, found {:?} in {:?}", voice.name, x.len(), plain.len(), f.map(|f| (f.name(), f.at, f.loud)), now.elapsed());
            let now = std::time::Instant::now();
            let s = restore_with(&x, Some(&x[x.len() / 2..]), Care::amiga(Top::Heard(More { rebuilt: true, ..More::default() })));
            let made = now.elapsed();
            let now = std::time::Instant::now();
            s.synth.unwrap().whole(8287.0, 1.5, 1.0, 0);
            println!("    made ready in {made:?}, a note in {:?}", now.elapsed());
        }
    }
}
