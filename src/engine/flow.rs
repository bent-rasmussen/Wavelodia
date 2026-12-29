//! Long loops that never seem to begin again.
//!
//! A string or a choir was sampled for less than a second, and goes round for as long as the note lasts. Where the end does
//! not lead to the beginning, one hears it stutter, even if nothing clicks: all tones jump at once. Here such a loop becomes
//! a longer piece that is made of its own parts. It goes on from the middle of the loop to another place where the sound
//! swings the same way, and never over the place where it was joined, so that there is nothing to hear and no beat to count.
//!
//! It only does so where that place stands out and the rest is steady: a rhythm or a sound that changes on its way round
//! is the composer's own, and in a short loop the round is the tone itself. If the new piece is not smoother, the old one stays.
use super::dsp::fft;
use std::f64::consts::TAU;

/// How long a loop is that this is for, in seconds.
const LONG: [f64; 2] = [0.18, 2.0];
/// Points that are looked at together, and how far it is to the next look.
const LOOK: usize = 1024;
const HOP: usize = 128;
/// How much more the sound must change at the join than anywhere else, and how much of that may be left.
const STANDS_OUT: f64 = 1.25;
const LEFT: f64 = 0.85;
/// By how many dB its loudness may go up and down, and how much more its beginning, its middle and its end may differ than
/// two looks beside each other.
const STEADY: f64 = 4.0;
const SAME: f64 = 2.2;
/// How many times the loop fits into the new piece, and seconds that are enough.
const ROUNDS: [f64; 2] = [3.0, 8.0];
const ENOUGH: f64 = 2.5;
/// Points of loudness.
const SWELL: usize = 1000;

type Look = Vec<f64>;

/// The strength of each frequency in dB, but for the lowest, which no look is long enough for, and the highest.
fn look(at: impl Fn(usize) -> f32, window: &[f64]) -> Look {
    let mut a: Vec<(f64, f64)> = window.iter().enumerate().map(|(i, w)| (f64::from(at(i)) * w, 0.0)).collect();
    fft(&mut a, false);
    a[3..200].iter().map(|v| 20.0 * (v.0.hypot(v.1) + 0.05).log10()).collect()
}

fn apart(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(a, b)| (a - b).abs()).sum::<f64>() / a.len() as f64
}

fn mean(looks: &[Look]) -> Look {
    (0..looks[0].len()).map(|k| looks.iter().map(|l| l[k]).sum::<f64>() / looks.len() as f64).collect()
}

/// By how many dB the loudness goes up and down.
fn swells(x: &[f32]) -> f64 {
    let (low, high) = x.windows(SWELL).step_by(SWELL / 4).map(|w| 10.0 * (w.iter().map(|v| f64::from(v * v)).sum::<f64>() / SWELL as f64 + 1e-6).log10()).fold((f64::MAX, f64::MIN), |(l, h), v| (l.min(v), h.max(v)));
    high - low
}

/// How much the sound of a loop changes from look to look all the way round, beginning with those that see the join, and
/// the looks that do not see it.
fn changes(l: &[f32]) -> (Vec<f64>, Vec<Look>) {
    let window: Vec<f64> = (0..LOOK).map(|i| 0.5 - 0.5 * (TAU * i as f64 / LOOK as f64).cos()).collect();
    let n = l.len();
    let looks: Vec<Look> = (0..=n / HOP).map(|k| look(|i| l[(2 * n - LOOK + k * HOP + i) % n], &window)).collect();
    (looks.windows(2).map(|w| apart(&w[0], &w[1])).collect(), looks)
}

/// How much the join of a loop stands out, if it does and all the rest is steady.
fn stutters(l: &[f32], rate: f64) -> Option<f64> {
    /// Looks that see the join.
    const SEE: usize = LOOK / HOP + 1;
    let seconds = l.len() as f64 / rate;
    if !(LONG[0]..=LONG[1]).contains(&seconds) || l.len() < 2 * LOOK || swells(l) > STEADY {
        return None;
    }
    let (all, looks) = changes(l);
    let (join, mut rest) = (all[..SEE].iter().copied().fold(0.0, f64::max), all[SEE..].to_vec());
    let looks = &looks[SEE..];
    if rest.len() < 3 || looks.len() < 3 {
        return None;
    }
    rest.sort_by(f64::total_cmp);
    let (usual, most) = (rest[rest.len() / 2], rest[rest.len() - 1]);
    let thirds: Vec<Look> = looks.chunks(looks.len().div_ceil(3)).map(mean).collect();
    let on_its_way = thirds.iter().flat_map(|a| thirds.iter().map(|b| apart(a, b))).fold(0.0, f64::max);
    // In silence nothing stands out.
    (join > STANDS_OUT * most && join > 1.0 && on_its_way < (SAME * usual).max(2.0)).then_some(join)
}

/// The sum of what two stretches have in common.
fn common(a: &[f32], b: &[f32]) -> f32 {
    // Eight at a time, which the processor does at once.
    let mut sums = [0.0f32; 8];
    for (a, b) in a.chunks_exact(8).zip(b.chunks_exact(8)) {
        for ((s, a), b) in sums.iter_mut().zip(a).zip(b) {
            *s += a * b;
        }
    }
    sums.iter().sum()
}

struct Weaver<'a> {
    l: &'a [f32],
    /// Points over which one place turns into another.
    fade: usize,
    /// How strong the loop is from each place on, for so long.
    power: Vec<f32>,
}

impl<'a> Weaver<'a> {
    fn new(l: &'a [f32]) -> Self {
        let fade = (l.len() / 5).min(LOOK) / 8 * 8;
        let power = (0..=l.len() - fade).map(|p| common(&l[p..p + fade], &l[p..p + fade]).sqrt() + 1e-6).collect();
        Self { l, fade, power }
    }

    /// How much one place is like another: 1 if they are the same.
    fn like(&self, a: usize, b: usize) -> f32 {
        common(&self.l[a..a + self.fade], &self.l[b..b + self.fade]) / (self.power[a] * self.power[b])
    }

    /// One turns into the other, as loud on the way as at both ends however much they have in common.
    fn join(&self, from: &[f32], to: &[f32], like: f32) -> impl Iterator<Item = f32> {
        let (n, like) = (from.len() as f32, like.clamp(0.0, 1.0));
        from.iter().zip(to).enumerate().map(move |(i, (a, b))| {
            let t = (i as f32 + 0.5) / n;
            (a * (1.0 - t) + b * t) / (1.0 - 2.0 * t * (1.0 - t) * (1.0 - like)).sqrt()
        }).collect::<Vec<_>>().into_iter()
    }

    /// Goes through the loop here and there until there is so much of it, and ends where it began, which is at `fade`.
    fn weave(&self, points: usize) -> Vec<f32> {
        let (n, fade) = (self.l.len(), self.fade);
        let (mut out, mut at, mut last) = (Vec::with_capacity(points + 2 * n), fade, [usize::MAX / 2; 2]);
        let mut dice = 0x2545_f491_u32;
        loop {
            dice = dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let go = 0.3 + 0.3 * f64::from(dice >> 16) / 65_536.0;
            let end = (at + (go * n as f64) as usize).min(n - fade);
            out.extend_from_slice(&self.l[at..end]);
            let whole = &self.l[end..end + fade];
            // Home, if it is time and the way is good, or no better one came.
            let home = self.like(end, 0);
            if out.len() > points && (home > 0.3 || out.len() > points * 3 / 2) {
                out.extend(self.join(whole, &self.l[..fade], home));
                return out;
            }
            // Not to where it is, nor so far on that the end is near, nor always to the same places.
            let near = n / 8;
            let score = |p: usize| {
                let again = last.iter().filter(|q| p.abs_diff(**q) < fade / 2).count() as f32;
                self.like(end, p) - 0.15 * again
            };
            let best = (0..=(n * 11 / 20).min(n - fade)).filter(|p| p.abs_diff(end) >= near).map(|p| (p, score(p))).max_by(|a, b| a.1.total_cmp(&b.1));
            let to = best.map_or(0, |b| b.0);
            out.extend(self.join(whole, &self.l[to..to + fade], self.like(end, to)));
            (at, last) = (to + fade, [to, last[0]]);
        }
    }
}

/// Whether it has anything to do.
pub fn bothers(l: &[f32], rate: f64) -> bool {
    longer(l, rate).is_some()
}

/// The new piece that goes round instead of the loop, as loud as that is, and how much louder it had to be made for it.
fn longer(l: &[f32], rate: f64) -> Option<(Vec<f32>, f32)> {
    let join = stutters(l, rate)?;
    let rounds = (ENOUGH * rate / l.len() as f64).clamp(ROUNDS[0], ROUNDS[1]);
    let mut new = Weaver::new(l).weave((rounds * l.len() as f64) as usize);
    let power = |x: &[f32]| x.iter().map(|v| f64::from(v * v)).sum::<f64>() / x.len() as f64;
    let gain = (power(l) / power(&new).max(1e-12)).sqrt().clamp(0.8, 1.25) as f32;
    new.iter_mut().for_each(|v| *v *= gain);
    let left = changes(&new).0.into_iter().fold(0.0, f64::max);
    (left < LEFT * join && swells(&new) < swells(l) + 2.5).then_some((new, gain))
}

/// A sample and what it goes on with for ever. The sample stays as long as it was, but its end leads to the new piece.
pub fn flow(x: &[f32], l: &[f32], rate: f64) -> Option<(Vec<f32>, Vec<f32>)> {
    let (new, gain) = longer(l, rate)?;
    let w = Weaver::new(l);
    let mut x = x.to_vec();
    let from = x.len().checked_sub(w.fade)?;
    // As strong as each of them is where it turns into the other.
    let start: Vec<f32> = l[..w.fade].iter().map(|v| v * gain).collect();
    let (end, start) = (&x[from..], &start[..]);
    let like = common(end, start) / (common(end, end).sqrt() * common(start, start).sqrt() + 1e-6);
    let joined: Vec<f32> = w.join(end, start, like).collect();
    x[from..].copy_from_slice(&joined);
    Some((x, new))
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 11_000.0;

    /// So many tones that sway a little, as strings do.
    fn strings(points: usize) -> Vec<f32> {
        let tones = [220.0, 277.3, 329.7, 441.1, 660.9, 887.0, 1318.0];
        (0..points).map(|i| tones.iter().enumerate().map(|(k, hz)| {
            let t = i as f64 / RATE;
            (TAU * hz * t + 0.3 * (TAU * (2.1 + 0.3 * k as f64) * t).sin()).sin() / (k + 2) as f64
        }).sum::<f64>() as f32 * 0.4).collect()
    }

    #[test]
    fn a_loop_that_stutters_flows() {
        for n in [2500, 3724, 9001] {
            let x = strings(500 + n);
            let l = &x[500..];
            let (all, _) = changes(l);
            println!("{n}: join {:.1}, elsewhere {:.1} dB, swells {:.1} dB", all[..9].iter().copied().fold(0.0, f64::max), all[9..].iter().copied().fold(0.0, f64::max), swells(l));
            let before = stutters(l, RATE).unwrap();
            let (new, turn) = flow(&x, l, RATE).unwrap();
            let after = changes(&turn).0.into_iter().fold(0.0, f64::max);
            println!("{n}: {before:.1} dB -> {after:.1} dB, {} points", turn.len());
            let power = |x: &[f32]| 10.0 * (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).log10();
            assert!((power(l) - power(&turn)).abs() < 0.05);
            assert!(after < before * 0.7 && swells(&turn) < 3.0 && turn.len() >= 3 * n);
            // The sample is what it was until near its end, and leads to what comes then without a jump.
            assert!(new.len() == x.len() && new[..x.len() - 1100] == x[..x.len() - 1100]);
            let steps = |x: &[f32]| x.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
            let all = [&new[..], &turn, &turn].concat();
            assert!(steps(&all) < steps(&x) * 1.2, "{} {}", steps(&all), steps(&x));
            // It does not come round again after a loop, as it did.
            let again = turn.iter().zip(&turn[n..]).map(|(a, b)| a * b).sum::<f32>() / turn.iter().map(|a| a * a).sum::<f32>();
            assert!(again < 0.7, "{again}");
        }
    }

    #[test]
    fn what_is_not_a_steady_sound_with_a_bad_join_stays() {
        let round = |n: usize, f: &dyn Fn(f64) -> f64| (0..n).map(|i| f(i as f64 / n as f64) as f32).collect::<Vec<_>>();
        // A tone that meets its beginning, a rhythm, a sound that falls, one that opens on its way round, silence, and a short one.
        let tone = round(4000, &|t| 0.5 * (TAU * 80.0 * t).sin() + 0.2 * (TAU * 161.0 * t).sin());
        let beat: Vec<f32> = strings(4000).iter().enumerate().map(|(i, v)| v * (-((i % 1000) as f32) / 200.0).exp()).collect();
        let falls: Vec<f32> = strings(4000).iter().enumerate().map(|(i, v)| v * (1.0 - i as f32 / 5000.0)).collect();
        let opens = round(6000, &|t| (1..30).map(|k| (TAU * 60.3 * f64::from(k) * t).sin() / f64::from(k) * (-f64::from(k) * (1.0 - t)).exp()).sum::<f64>() * 0.5);
        for (n, l) in [tone, beat, falls, opens, vec![0.0; 4000], strings(1500), strings(30_000), vec![], vec![0.3; 5]].iter().enumerate() {
            assert!(!bothers(l, RATE) && flow(l, l, RATE).is_none(), "{n}");
        }
    }

    /// Which songs in the folder PLACE have such loops: in how many of their samples.
    #[test]
    #[ignore = "asks for a folder"]
    fn songs_with_loops_that_stutter() {
        let mut files: Vec<_> = std::fs::read_dir(std::env::var("PLACE").unwrap()).unwrap().map(|f| f.unwrap().path()).collect();
        files.sort();
        let next = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|s| for _ in 0..6 {
            s.spawn(|| while let Some(path) = files.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                let Ok(song) = crate::Song::open(path) else { continue };
                let w = super::super::work::work(&song, 0, 600.0, &Default::default(), &|| true);
                println!("{} of {} in {}", w.flows, w.sounds, path.file_name().unwrap().to_string_lossy());
            });
        });
    }

    /// Whatever a file holds.
    #[test]
    fn strange_loops_are_no_trouble() {
        let mut dice = 7u32;
        for n in (2000..22_000).step_by(1733) {
            let noise: Vec<f32> = (0..n).map(|_| {
                dice = dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (dice >> 24) as f32 / 128.0 - 1.0
            }).collect();
            for x in [noise.clone(), noise.iter().map(|v| v.signum()).collect(), strings(n), vec![1.0; n]] {
                if let Some((a, b)) = flow(&x, &x, RATE) {
                    assert!(a.len() == n && !b.is_empty() && a.iter().chain(&b).all(|v| v.is_finite() && v.abs() < 3.0));
                }
                // A sample that goes on with something else.
                flow(&noise[..n / 2], &x, RATE);
            }
        }
    }
}
