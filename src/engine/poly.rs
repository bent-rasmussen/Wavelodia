//! Three sounds of the disk ST-01 that came from a Korg Poly-800, made again and made longer.
//!
//! They are two oscillators a little out of tune, straight on and through a chorus: a copy whose delay goes up and down, at
//! the same pace in all three. Two of them last half a second on the disk and the longest one, so a song goes round in a
//! loop, and the chorus with it. Here it goes on for as long as the note lasts, and the loop only has to close after
//! two seconds, where nobody hears it. How strong each overtone is on each of the four ways was found by calculation, see
//! docs/research-recreating-sounds.md. No recording is kept: a sample is known by comparing it with what the numbers give.
//!
//! The notes are played by `tones`, as those of any other sound.
use std::f64::consts::TAU;
use std::sync::OnceLock;

/// Points that tell which sound it is and from which place in it.
const HEAD: usize = 512;
/// How much of these must be the same, and how much of all.
const ALIKE: f32 = 0.96;
const SAME: f32 = 0.985;
/// The least that a sample must have, or a few turns of any tone would do.
const LEAST: usize = 1024;
/// Points of the loop, more or less: the chorus has then gone up and down once.
const ROUND: std::ops::Range<f64> = 14_000.0..24_000.0;
/// Points in which the loudness of the end becomes that of the loop.
const SOFT: usize = 2000;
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

    /// How strong each overtone is on average over `n` points from `t` on, as a share of the power.
    fn mean(&self, motion: Motion, t: f64, n: usize, share: impl Fn(f64) -> [f32; MOMENTS]) -> Vec<f64> {
        const PLACES: usize = 200;
        let places: Vec<_> = (0..PLACES).map(|i| t + (i as f64 + 0.5) * n as f64 / PLACES as f64).map(|t| (motion.at(t), share(t))).collect();
        self.overtones.iter().enumerate().map(|(k, o)| places.iter().map(|(turns, share)| {
            let (mut re, mut im) = (0.0, 0.0);
            for (way, turn) in turns.iter().enumerate() {
                let (s, c) = (TAU * ((k + 1) as f64 * (turn - turns[0])).fract()).sin_cos();
                for (m, by) in share.iter().enumerate() {
                    let (a, b) = (f64::from(o[MOMENTS * way + m]), f64::from(o[MOMENTS * (way + 4) + m]));
                    re += f64::from(*by) * (a * c - b * s);
                    im += f64::from(*by) * (a * s + b * c);
                }
            }
            (re * re + im * im) / PLACES as f64
        }).sum()).collect()
    }

    /// One turn of each way at each moment, with some points of the next one, and each overtone as strong as `gains` say.
    fn turns(&self, gains: impl Fn(usize) -> f64) -> Vec<[f32; 4 * MOMENTS]> {
        let gains: Vec<f64> = (0..self.overtones.len()).map(gains).collect();
        (0..TABLE + 3).map(|i| {
            let mut sum = [0.0; 4 * MOMENTS];
            for (k, o) in self.overtones.iter().enumerate() {
                // One point ahead, for the curve through four of them.
                let (s, c) = (TAU * ((k + 1) * (i + TABLE - 1) % TABLE) as f64 / TABLE as f64).sin_cos();
                let loud = self.loud * gains[k];
                for (j, s_) in sum.iter_mut().enumerate() {
                    *s_ += (f64::from(o[j]) * c - f64::from(o[j + 4 * MOMENTS]) * s) * loud;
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

/// A sound, the points of its table, and all of it as it is on the disk but without the noise.
type Known = (&'static Voice, Vec<[f32; 4 * MOMENTS]>, Vec<f32>);

fn known() -> &'static [Known] {
    static ALL: OnceLock<Vec<Known>> = OnceLock::new();
    ALL.get_or_init(|| VOICES.iter().map(|v| {
        let table = v.turns(|_| 1.0);
        let plain = v.play(&table, v.motion(), v.points, |i| v.moments(i as f64));
        (v, table, plain)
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
        let plain = &which.2;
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

    /// The first `len` points without their noise. If the sample has a loop at its end, of `looped` points, a little more than
    /// that, and one that goes on with the chorus for much longer and closes without a step.
    pub fn longer(&self, len: usize, looped: Option<usize>) -> (Vec<f32>, Option<Vec<f32>>) {
        let (voice, table, plain) = self.which;
        let own = |y: Vec<f32>| y.into_iter().map(|v| v * self.loud).collect::<Vec<_>>();
        let mut first = own(plain[self.at..][..len].to_vec());
        let Some(turn) = looped else { return (first, None) };
        let from = (self.at + len) as f64;
        // The two oscillators must have made whole turns, and the chorus have come back.
        let beat = 1.0 / (voice.cycle * voice.apart);
        let beats = (1..9).map(f64::from).find(|n| ROUND.contains(&(n * beat))).unwrap_or(1.0);
        let turns = (beats * beat * voice.cycle).round();
        let n = (turns / voice.cycle).round();
        let old = voice.motion();
        let motion = Motion {
            cycles: [turns / n, (turns + beats) / n],
            begins: [0, 1].map(|i| old.begins[i] + old.cycles[i] * from),
            chorus: old.chorus + from / old.half,
            half: n / 2.0,
        };
        // Little by little it goes from what the end has to what the composer's loop has on the whole, overtone by overtone:
        // two oscillators and their copies beat, and a short loop holds on to one place in that.
        let turn = turn.clamp(1, len);
        let end = voice.moments(from);
        let was = voice.mean(old, from - turn as f64, turn, |t| voice.moments(t));
        let is = voice.mean(motion, 0.0, n as usize, |_| end);
        let all = is.iter().sum::<f64>() * 1e-6;
        let other = voice.turns(|k| ((was[k] + all) / (is[k] + all)).sqrt().clamp(0.4, 2.5));
        let mut on = own(voice.play(table, motion, SOFT, |_| end));
        let mut round = own(voice.play(&other, motion, n as usize + SOFT, |_| end));
        on.iter_mut().zip(&round).enumerate().for_each(|(i, (v, r))| *v += (r - *v) * (i as f32 / SOFT as f32));
        round.drain(..SOFT);
        first.extend(on);
        (first, Some(round))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::restore::{Care, More, Top, restore_with};
    use crate::engine::tones::bands_against;
    use std::sync::Arc;

    /// As it is on the disk: a part of it, some softer, rounded to 8 bits.
    fn disk(which: usize, from: usize, len: usize, loud: f32) -> Vec<f32> {
        known()[which].2[from..][..len].iter().map(|v| (v * loud * 128.0).round() / 128.0).collect()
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

    /// The new loop is far longer, closes as smoothly as it goes on, and is as loud as the old one.
    #[test]
    fn its_loop_goes_on_with_the_chorus() {
        for (which, (voice, ..)) in known().iter().enumerate() {
            for (len, turn) in [(voice.points, voice.points), (voice.points - 200, 1500), (2000, 300)] {
                let x = disk(which, 0, len, 1.0);
                let (first, round) = find(&x).unwrap().longer(len, Some(turn));
                let round = round.unwrap();
                assert!(round.len() > 14_000 && first.len() == len + SOFT, "{} {}", voice.name, round.len());
                // From the last points into the loop, and from its end to its beginning.
                let steps = |a: &[f32], b: &[f32]| {
                    let y = [&a[a.len() - 4..], &b[..4]].concat();
                    y.windows(4).map(|w| (w[3] - 3.0 * w[2] + 3.0 * w[1] - w[0]).abs()).fold(0.0, f32::max)
                };
                let usual = round.windows(4).map(|w| (w[3] - 3.0 * w[2] + 3.0 * w[1] - w[0]).abs()).fold(0.0, f32::max);
                for s in [steps(&first, &round), steps(&round, &round), steps(&first[..len], &first[len..])] {
                    assert!(s < 1.2 * usual, "{} {len} {turn}: {s} {usual}", voice.name);
                }
                let power = |x: &[f32]| (both(x, x) / x.len() as f32).sqrt();
                let louder = db(power(&round), power(&x[len - turn..]));
                assert!(louder.abs() < 1.5, "{} {len} {turn}: {louder} dB", voice.name);
            }
        }
    }

    /// What is heard at last has as much in each band as the sample without its noise, or nearly so.
    #[test]
    fn it_loses_no_treble() {
        let mut worst = 0.0;
        for (which, (voice, ..)) in known().iter().enumerate() {
            let x = &known()[which].2;
            let turn = voice.points / 2;
            let care = Care::amiga(Top::Heard(More { rebuilt: true, ..More::default() }));
            // Without the click where the loop is joined, which is no treble.
            let s = Arc::new(restore_with(x, Some(&x[voice.points - turn..]), care)).choose(true);
            let synth = s.synth.as_ref().expect(voice.name);
            let on = s.looped.as_ref().map(|l| l.data[l.start..][..l.len].to_vec()).unwrap();
            for (higher, touch) in [(1.0, 1.0), (1.0, 0.3), (1.5, 1.0), (0.67, 1.0)] {
                let (note, looped) = synth.whole(8287.0, higher, touch, 0);
                let l = looped.expect("a loop");
                assert!(l.len > 14_000 * care.up, "{}: not the long one", voice.name);
                let is = bands_against([&s.data[..s.first], &on], [&note.data[..note.len], &l.data[l.start..][..l.len]], care.up);
                println!("{} {higher} {touch}: {is:.1?}", voice.name);
                worst = is.iter().copied().fold(worst, f64::min);
            }
        }
        assert!(worst > -2.0, "{worst} dB");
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
        for (voice, _, plain) in known() {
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
