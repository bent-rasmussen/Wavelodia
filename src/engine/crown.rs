//! A new top for recordings that lost theirs: an MP3 at a low rate ends at 11 or 16 kHz, and so does anything that
//! was once recorded slowly. What was there cannot be found again. But the top of music nearly always goes on as
//! what lies below it: the same beginnings, and falling off as steeply. So the highest part that is left is moved
//! up to follow after itself. The recording as it is stays untouched below.
use super::dsp::{fft, smoothstep};
use std::collections::VecDeque;
use std::f64::consts::PI;

/// Where the ear stops, and with it the need.
const TOP: f64 = 20_000.0;
/// Each step up is this part of what the recording has.
const STEP: f64 = 0.28;
/// The part that tells how steeply it falls.
const HEARD: [f64; 2] = [0.42, 0.96];
/// Decibels for each octave that music may fall by up there.
const STEEP: [f64; 2] = [-96.0, -6.0];
/// How much softer than guessed; see tools/research/measure_crown.py.
const CAREFUL: f64 = -2.0;

/// Whether something is known to cut there: an encoder, or the rate that a recording was made at. Dark music may end
/// much lower by itself, and is to stay dark.
pub fn made_by_machine(edge: f32, own_rate: f32) -> bool {
    edge > 9_800.0 || edge > own_rate * 0.42
}

/// The straight line through bands of (octaves, decibels): decibels for each octave. Music that bends off near the end
/// goes on doing so, and too little is better than a top that never was.
fn fall(points: &[(f64, f64)]) -> f64 {
    let line = |p: &[(f64, f64)]| {
        let m = p.len() as f64;
        let (x, y) = p.iter().fold((0.0, 0.0), |s, p| (s.0 + p.0 / m, s.1 + p.1 / m));
        let (xy, xx) = p.iter().fold((0.0, 1e-9), |s, p| (s.0 + (p.0 - x) * (p.1 - y), s.1 + (p.0 - x).powi(2)));
        xy / xx
    };
    line(points).min(line(&points[points.len() / 2..])).clamp(STEEP[0], STEEP[1])
}

/// Collects power in a few bands of the same width in octaves, so that no single tone decides.
#[derive(Default)]
struct Bands {
    sums: [f64; 6],
    counts: [f64; 6],
}

impl Bands {
    /// `at` is where in all of them it belongs, 0..1.
    fn add(&mut self, at: f64, power: f64) {
        let b = ((at * 6.0) as usize).min(5);
        self.sums[b] += power;
        self.counts[b] += 1.0;
    }

    fn fall(&self, octaves: f64) -> f64 {
        let points: Vec<_> = (0..6).filter(|b| self.counts[*b] > 0.0).map(|b| ((b as f64 + 0.5) / 6.0 * octaves, 10.0 * (self.sums[b] / self.counts[b] + 1e-12).log10())).collect();
        if points.is_empty() { STEEP[0] } else { fall(&points) }
    }
}

/// The frequency above which a recording is empty, and by how many decibels for each octave it falls on the way there;
/// or nothing if it goes all the way. The parts may come from anywhere in it.
pub fn edge(parts: &[Vec<[f32; 2]>], rate: f64) -> Option<[f32; 2]> {
    const N: usize = 1024;
    // Blackman-Harris: a single tone hardly reaches past four neighbours.
    let window: Vec<f64> = (0..N).map(|i| [0.35875, -0.48829, 0.14128, -0.01168].iter().enumerate().map(|(k, a)| a * (2.0 * PI * (k * i) as f64 / N as f64).cos()).sum()).collect();
    let mut power = vec![0.0; N / 2];
    let mut count = 0;
    for part in parts.iter().flat_map(|p| p.chunks_exact(N)) {
        let mut a: Vec<(f64, f64)> = part.iter().zip(&window).map(|(f, w)| (f64::from(f[0]) * w, f64::from(f[1]) * w)).collect();
        fft(&mut a, false);
        let mine: Vec<f64> = (0..N / 2).map(|k| a[k].0.powi(2) + a[k].1.powi(2) + a[(N - k) % N].0.powi(2) + a[(N - k) % N].1.powi(2)).collect();
        // Silence has no top to look for.
        if mine.iter().sum::<f64>() > 1e-4 {
            power.iter_mut().zip(mine).for_each(|(p, m)| *p += m);
            count += 1;
        }
    }
    if count < 20 {
        return None;
    }
    power.iter_mut().for_each(|p| *p = *p / f64::from(count) + 1e-13);
    let bin = |hz: f64| (hz * N as f64 / rate).round() as usize;
    let db = |p: f64| 10.0 * p.log10();
    let mean = |lo: usize, hi: usize| db(power[lo..hi.min(N / 2)].iter().sum::<f64>() / (hi.min(N / 2).max(lo + 1) - lo) as f64);
    let (near, far) = (bin(120.0).max(2), bin(900.0));
    // One of the weaker, for a single high tone is no top, and looks like a cliff from above.
    let below = |k: usize| {
        let mut p = power[k - far..k - near].to_vec();
        p.sort_by(f64::total_cmp);
        db(p[p.len() / 3])
    };
    let last = bin(19_400.0).min(N / 2 - far - 1);
    let drop = |k: usize| below(k) - mean(k + near, k + far);
    let best = (bin(3_000.0)..last).max_by(|a, b| drop(*a).total_cmp(&drop(*b)))?;
    // A cliff, and nothing worth mentioning anywhere beyond it. Music itself never ends like that.
    let low = below(best);
    let loudest_above = (best + near..N / 2 - near).step_by(near).map(|k| mean(k, k + near)).fold(f64::MIN, f64::max);
    // And if hardly anything is there, nobody hears it end.
    let strongest = db(power[5..].iter().copied().fold(0.0, f64::max));
    if drop(best) < 20.0 || low - loudest_above < 14.0 || low < strongest - 85.0 {
        return None;
    }
    // Where it begins to fall, and not where it has fallen.
    let edge = (best - far..=best + near).rev().find(|k| db(power[*k]) > low - 6.0).unwrap_or(best) as f64;
    let mut bands = Bands::default();
    let octaves = (HEARD[1] / HEARD[0]).log2();
    for k in (edge * HEARD[0]).ceil() as usize..=(edge * HEARD[1]) as usize {
        bands.add((k as f64 / edge / HEARD[0]).log2() / octaves, power[k]);
    }
    Some([(edge * rate / N as f64) as f32, bands.fall(octaves) as f32])
}

/// A new part of the spectrum: which one it is, which it is made of, how many octaves lie between, and how much of it
/// is wanted.
struct Made {
    to: usize,
    from: usize,
    octaves: f64,
    share: f64,
}

pub struct Crown {
    n: usize,
    window: Vec<f64>,
    made: Vec<Made>,
    /// What tells the slope: the first part and the one after the last, and the octaves between.
    heard: [usize; 2],
    octaves: f64,
    /// How it falls on the whole. Between the notes there is often only hiss, which does not fall at all.
    fall: f64,
    /// How strong each part has been lately, and the sum of all up to it.
    power: Vec<f64>,
    sums: Vec<f64>,
    /// The last part that is whole.
    whole: usize,
    waiting: Vec<[f32; 2]>,
    ready: Vec<[f64; 2]>,
    done: VecDeque<[f32; 2]>,
    slow: f64,
}

impl Crown {
    pub fn new([edge, fall]: [f32; 2], rate: f64) -> Self {
        let n = ((rate * 0.016) as usize).next_power_of_two();
        let each = rate / n as f64;
        let edge = f64::from(edge);
        // Nobody can guess more than an octave.
        let top = TOP.min(edge * 2.0);
        // The hop is a quarter, so a move by whole fours keeps every wave in step from one window to the next.
        let step = ((edge * STEP / each / 4.0).round() as usize * 4).max(4);
        let first = ((edge - 500.0) / each) as usize;
        let last = ((top.min(rate * 0.49) + 500.0) / each) as usize;
        // The source must be whole itself.
        let whole = ((edge - 350.0) / each) as usize;
        let made = (first..last.min(n / 2)).filter_map(|to| {
            let steps = (to.saturating_sub(whole)).div_ceil(step).max(1);
            let from = to.checked_sub(steps * step).filter(|f| *f > 1)?;
            let hz = to as f64 * each;
            let share = f64::from(smoothstep((edge - 400.0) as f32, (edge + 100.0) as f32, hz as f32)) * (1.0 - f64::from(smoothstep((top - 1500.0) as f32, (top + 400.0) as f32, hz as f32)));
            Some(Made { to, from, octaves: (to as f64 / from as f64).log2(), share })
        }).collect();
        Self {
            window: (0..n).map(|i| (0.5 - 0.5 * (2.0 * PI * (i as f64 + 0.5) / n as f64).cos()) * (2.0f64 / 3.0).sqrt()).collect(),
            power: vec![0.0; whole + 1],
            sums: vec![0.0; whole + 2],
            whole,
            made,
            heard: HEARD.map(|h| ((edge * h / each).ceil() as usize).clamp(1, whole + 1)),
            octaves: (HEARD[1] / HEARD[0]).log2(),
            fall: f64::from(fall),
            waiting: vec![[0.0; 2]; n - n / 4],
            ready: vec![[0.0; 2]; n],
            done: vec![[0.0; 2]; n / 4].into(),
            // Forgets in about a third of a second.
            slow: (-(n as f64) / 4.0 / rate / 0.3).exp(),
            n,
        }
    }

    pub fn late(&self) -> usize {
        self.n
    }

    /// Decibels for each octave, by what there has been lately.
    fn listen(&mut self, a: &[(f64, f64)]) -> f64 {
        for (k, p) in self.power.iter_mut().enumerate().skip(1) {
            let now = a[k].0.powi(2) + a[k].1.powi(2) + a[self.n - k].0.powi(2) + a[self.n - k].1.powi(2);
            *p = *p * self.slow + now * (1.0 - self.slow) + 1e-30;
            self.sums[k + 1] = self.sums[k] + *p;
        }
        let mut bands = Bands::default();
        let [first, end] = self.heard;
        for k in first..end {
            bands.add((k as f64 / first as f64).log2() / self.octaves, self.power[k]);
        }
        bands.fall(self.octaves).min(self.fall)
    }

    /// A single tone does not go on higher up, so what stands out from its surroundings is held back.
    fn plain(&self, k: usize) -> f64 {
        let sum = |lo: usize, hi: usize| {
            let (lo, hi) = (lo.clamp(1, self.whole + 1), hi.clamp(1, self.whole + 1));
            (self.sums[hi.max(lo)] - self.sums[lo], hi.saturating_sub(lo) as f64)
        };
        let (low, high) = (sum(k.saturating_sub(20), k.saturating_sub(7)), sum(k + 8, k + 21));
        let around = (low.0 + high.0) / (low.1 + high.1).max(1.0);
        (4.0 * around / self.power[k.min(self.whole)].max(1e-30)).sqrt().min(1.0)
    }

    /// Replaces the frames by the same ones `late` frames ago, with a top.
    pub fn run(&mut self, x: &mut [[f32; 2]]) {
        let (n, hop) = (self.n, self.n / 4);
        for f in x.iter_mut() {
            self.waiting.push(*f);
            if self.waiting.len() == n {
                let mut a: Vec<(f64, f64)> = self.waiting.iter().zip(&self.window).map(|(f, w)| (f64::from(f[0]) * w, f64::from(f[1]) * w)).collect();
                fft(&mut a, false);
                let slope = self.listen(&a);
                let mut new = vec![(0.0, 0.0); n];
                for m in &self.made {
                    let g = m.share * self.plain(m.from) * 10f64.powf((slope * m.octaves + CAREFUL) / 20.0);
                    // Both sides at once: left is real and right imaginary, and moving both ends keeps them apart.
                    new[m.to] = (a[m.from].0 * g, a[m.from].1 * g);
                    new[n - m.to] = (a[n - m.from].0 * g, a[n - m.from].1 * g);
                }
                fft(&mut new, true);
                for ((r, v), w) in self.ready.iter_mut().zip(new).zip(&self.window) {
                    *r = [r[0] + v.0 * w / n as f64, r[1] + v.1 * w / n as f64];
                }
                // Nothing more comes to the oldest quarter.
                self.done.extend(self.waiting.drain(..hop).zip(self.ready.drain(..hop)).map(|(f, r)| [f[0] + r[0] as f32, f[1] + r[1] as f32]));
                self.ready.resize(n, [0.0; 2]);
            }
        }
        let n = x.len();
        x.iter_mut().zip(self.done.drain(..n)).for_each(|(f, y)| *f = y);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Noise that falls by 12 dB for each octave, with beats in it, up to `end`.
    fn beats(end: f64, rate: f64, n: usize) -> Vec<[f32; 2]> {
        let mut seed = 1u64;
        let mut noise = move || {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (seed >> 40) as f64 / (1u64 << 23) as f64 - 1.0
        };
        let len = n.next_power_of_two();
        let mut a: Vec<(f64, f64)> = (0..len).map(|i| { let g = 0.05 + (-((i % 12_000) as f64) / 1500.0).exp(); (noise() * g, noise() * g) }).collect();
        fft(&mut a, false);
        for k in 0..len {
            let hz = k.min(len - k) as f64 * rate / len as f64;
            let g = if hz > end { 0.0 } else { (hz.max(200.0) / 200.0).powi(-2) / len as f64 };
            a[k] = (a[k].0 * g, a[k].1 * g);
        }
        fft(&mut a, true);
        a.truncate(n);
        let peak = a.iter().fold(0.0f64, |m, v| m.max(v.0.abs()).max(v.1.abs()));
        a.into_iter().map(|v| [(v.0 / peak * 0.8) as f32, (v.1 / peak * 0.8) as f32]).collect()
    }

    #[test]
    fn the_edge_is_found_where_there_is_one() {
        for end in [5_500.0, 11_000.0, 16_000.0, 18_500.0] {
            let [found, fall] = edge(&[beats(end, 44_100.0, 100_000)], 44_100.0).unwrap_or_default();
            assert!((fall + 12.0).abs() < 3.0, "{end}: {fall}");
            assert!((f64::from(found) - end).abs() < 200.0, "{end}: {found}");
        }
        // All the way up there is none, and neither is there one in silence, nor in a single tone.
        let tone = |x: Vec<[f32; 2]>| -> Vec<[f32; 2]> { x.iter().enumerate().map(|(i, f)| f.map(|s| s + 0.02 * (2.0 * PI * 15_734.0 * i as f64 / 44_100.0).sin() as f32)).collect() };
        let (full, still) = (beats(22_050.0, 44_100.0, 100_000), vec![[0.0; 2]; 100_000]);
        for x in [full.clone(), still.clone(), tone(full), tone(still)] {
            assert_eq!(edge(&[x], 44_100.0), None);
        }
        // Parts from different places need not fit together.
        let x = beats(16_000.0, 44_100.0, 100_000);
        let parts: Vec<_> = (0..8).map(|i| x[i * 12_000..][..11_111].iter().map(|f| [f[0] + 0.1 * i as f32, f[1]]).collect()).collect();
        assert!((edge(&parts, 44_100.0).unwrap()[0] - 16_000.0).abs() < 200.0);
    }

    fn band(x: &[[f32; 2]], lo: f64, hi: f64) -> f64 {
        let len = x.len().next_power_of_two() / 2;
        // Without the window the bass spills over into the top.
        let mut a: Vec<(f64, f64)> = x[..len].iter().enumerate().map(|(i, f)| (f64::from(f[0]) * (0.5 - 0.5 * (2.0 * PI * i as f64 / len as f64).cos()), 0.0)).collect();
        fft(&mut a, false);
        let bin = |hz: f64| (hz / 44_100.0 * len as f64) as usize;
        10.0 * (a[bin(lo)..bin(hi)].iter().map(|v| v.0.powi(2) + v.1.powi(2)).sum::<f64>() + 1e-20).log10()
    }

    #[test]
    fn the_new_top_is_as_strong_as_the_lost_one_and_the_rest_is_untouched() {
        let whole = beats(20_000.0, 44_100.0, 140_000);
        let mut x = beats(11_000.0, 44_100.0, 140_000);
        let before = x.clone();
        let mut c = Crown::new([11_000.0, -12.0], 44_100.0);
        let late = c.late();
        x.chunks_mut(701).for_each(|b| c.run(b));
        for (lo, hi) in [(12_000.0, 14_000.0), (14_000.0, 17_000.0)] {
            let off = band(&x[late..], lo, hi) - band(&whole, lo, hi) - (band(&before, 1000.0, 5000.0) - band(&whole, 1000.0, 5000.0));
            assert!((off - CAREFUL).abs() < 2.5, "{lo}: {off}");
        }
        let rest: Vec<[f32; 2]> = x[late..].iter().zip(&before).map(|(a, b)| [a[0] - b[0], a[1] - b[1]]).collect();
        assert!(band(&rest, 20.0, 10_300.0) < band(&before, 20.0, 10_300.0) - 70.0);
    }

    #[test]
    fn a_single_tone_is_not_moved_up() {
        let mut x: Vec<[f32; 2]> = beats(11_000.0, 44_100.0, 140_000).iter().enumerate().map(|(i, f)| f.map(|s| s + 0.05 * (2.0 * PI * 8_800.0 * i as f64 / 44_100.0).sin() as f32)).collect();
        let mut c = Crown::new([11_000.0, -12.0], 44_100.0);
        c.run(&mut x);
        let (moved, around) = (band(&x[20_000..], 11_600.0, 12_100.0), band(&x[20_000..], 12_300.0, 12_800.0));
        assert!(moved < around + 10.0, "{moved} {around}");
    }

    /// Low rates and high ones, and edges anywhere.
    #[test]
    fn every_rate_has_room() {
        for rate in [44_100.0, 48_000.0, 96_000.0, 192_000.0, 384_000.0] {
            for edge in [3_000.0f32, 9_900.0, 16_000.0, 19_400.0] {
                let mut x = beats(f64::from(edge), rate, 40_000);
                Crown::new([edge, -90.0], rate).run(&mut x);
                assert!(x.iter().flatten().all(|v| v.abs() < 2.0));
            }
        }
    }
}
