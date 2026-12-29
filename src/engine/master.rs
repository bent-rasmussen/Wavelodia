//! Keeps the finished sound below full scale, also between the samples.
use super::dsp::{fft, windowed_sinc};
use std::collections::VecDeque;

const TAPS: usize = 24;
const BETWEEN: usize = 4;

/// Looks ahead and turns down just in time; quiet music passes untouched.
pub struct Limiter {
    ceiling: f32,
    kernels: [[f32; TAPS]; BETWEEN - 1],
    history: VecDeque<[f32; 2]>,
    /// Wanted gain for each of the last `ahead` samples.
    wanted: VecDeque<f32>,
    lowest: VecDeque<f32>,
    sum: f64,
    held: f32,
    release: f32,
}

impl Limiter {
    pub fn new(rate: f64, ceiling: f32) -> Self {
        let ahead = (rate * 0.002) as usize;
        let kernels = std::array::from_fn(|p| {
            let frac = (p + 1) as f64 / BETWEEN as f64;
            let k: [f64; TAPS] = std::array::from_fn(|i| windowed_sinc(i as f64 - (TAPS / 2 - 1) as f64 - frac, (TAPS / 2) as f64, 0.5));
            let sum: f64 = k.iter().sum();
            k.map(|v| (v / sum) as f32)
        });
        Self {
            ceiling,
            kernels,
            history: vec![[0.0; 2]; TAPS + 2 * ahead].into(),
            wanted: vec![1.0; ahead].into(),
            lowest: vec![1.0; ahead].into(),
            sum: ahead as f64,
            held: 1.0,
            release: 1.0 - (-1.0 / (0.12 * rate as f32)).exp(),
        }
    }

    pub fn run(&mut self, block: &mut [[f32; 2]]) {
        for f in block {
            self.history.push_back(*f);
            let from = self.history.len() - TAPS;
            let mut peak = 0.0f32;
            for side in 0..2 {
                peak = peak.max(self.history[from + TAPS / 2 - 1][side].abs());
                // Only loud places can hide a peak above the ceiling: beside the point before it, or the one behind it.
                if peak.max(self.history[from + TAPS / 2][side].abs()) > self.ceiling * 0.5 {
                    for k in &self.kernels {
                        peak = peak.max(k.iter().enumerate().map(|(i, k)| k * self.history[from + i][side]).sum::<f32>().abs());
                    }
                }
            }
            self.wanted.pop_front();
            self.wanted.push_back((self.ceiling / peak.max(1e-9)).min(1.0));
            let low = if self.wanted.iter().any(|w| *w < 1.0) { self.wanted.iter().copied().fold(1.0, f32::min) } else { 1.0 };
            // Down at once, up slowly; the average then rounds off the corners.
            self.held = if low < self.held { low } else { self.held + (low - self.held) * self.release };
            self.sum += f64::from(self.held) - f64::from(self.lowest.pop_front().unwrap_or(1.0));
            self.lowest.push_back(self.held);
            let gain = (self.sum / self.lowest.len() as f64) as f32;
            // The sample whose own wish entered the averages first.
            self.history.pop_front();
            let out = self.history[TAPS / 2 - 1 + self.wanted.len()];
            *f = out.map(|s| s * gain.min(1.0));
        }
    }

    /// Frames of delay.
    pub fn delay(&self) -> usize {
        TAPS / 2 + self.wanted.len()
    }
}

/// Edges of the bands whose balance is judged and corrected, in Hz.
pub const BANDS: [(f64, f64); 5] = [(40.0, 125.0), (125.0, 400.0), (400.0, 1200.0), (1200.0, 3500.0), (3500.0, 9000.0)];
/// How loud well-mastered music is in those bands, in dB per octave of width.
const USUAL: [f64; 5] = [0.0, -2.0, -5.5, -9.5, -14.5];

/// Level of each band, in dB per octave.
pub fn balance(x: &[[f32; 2]], rate: f64) -> [f64; 5] {
    const N: usize = 8192;
    let win: Vec<f64> = (0..N).map(|i| (std::f64::consts::PI * i as f64 / N as f64).sin().powi(2)).collect();
    let of = |x: &[[f32; 2]]| {
        let mut power = [0.0; 5];
        for w in x.chunks_exact(N) {
            // Left and right at once, as the two halves of a complex number.
            let mut a: Vec<(f64, f64)> = w.iter().zip(&win).map(|(f, win)| (f64::from(f[0]) * win, f64::from(f[1]) * win)).collect();
            fft(&mut a, false);
            for (p, (lo, hi)) in power.iter_mut().zip(BANDS) {
                let k = |hz: f64| (hz / rate * N as f64) as usize;
                *p += (k(lo)..k(hi)).map(|k| a[k].0.powi(2) + a[k].1.powi(2) + a[N - k].0.powi(2) + a[N - k].1.powi(2)).sum::<f64>();
            }
        }
        power
    };
    // A window waits for this, so it is shared out.
    let part = (x.len() / N).div_ceil(8).max(1) * N;
    let mut power = [1e-12; 5];
    std::thread::scope(|s| {
        let parts: Vec<_> = x.chunks(part).map(|x| s.spawn(|| of(x))).collect();
        for p in parts {
            power.iter_mut().zip(p.join().unwrap_or_default()).for_each(|(all, p)| *all += p);
        }
    });
    std::array::from_fn(|i| 10.0 * (power[i] / (BANDS[i].1 / BANDS[i].0).log2()).log10())
}

/// Half the way to the usual balance, and never more than 3 dB. Bass and top are lifted when they are weak, but never
/// lowered: the treble of a tracker song is most of what makes it sound open, half of them have more of it than other music,
/// and who wrote a strong bass wanted one.
pub fn correction(x: &[[f32; 2]], rate: f64) -> [f32; 5] {
    let now = balance(x, rate);
    let off: [f64; 5] = std::array::from_fn(|i| USUAL[i] - now[i]);
    // The middle bands carry the music; they decide what is loud and what is soft.
    let middle = (off[1] + off[2] + off[3]) / 3.0;
    std::array::from_fn(|i| ((off[i] - middle) * 0.5).clamp(if i == 0 || i == 4 { 0.0 } else { -3.0 }, 3.0) as f32)
}

/// Five gentle tone controls.
pub struct Eq {
    /// Coefficients and memory of each.
    parts: Vec<([f64; 5], [[f64; 2]; 2])>,
}

impl Eq {
    /// `bump` is the extra bass of a tape machine, in dB.
    pub fn new(rate: f64, gains: &[f32; 5], bump: f32) -> Self {
        let all = BANDS.iter().zip(gains).chain([(&(50.0, 98.0), &bump)]);
        let parts = all.enumerate().filter(|(_, (_, g))| **g != 0.0).map(|(i, (&(lo, hi), &g))| {
            // The well-known formulas by Robert Bristow-Johnson.
            let a = 10f64.powf(f64::from(g) / 40.0);
            let hz = match i {
                0 => hi,
                4 => lo,
                _ => (lo * hi).sqrt(),
            };
            let w = std::f64::consts::TAU * hz / rate;
            let (sin, cos) = w.sin_cos();
            let alpha = sin / 2.0 / if i == 0 || i == 4 { 0.6 } else { 0.8 };
            let shelf = |s: f64| {
                let r = 2.0 * a.sqrt() * alpha;
                let (p, m) = (a + 1.0, a - 1.0);
                [a * (p - s * m * cos + r), s * 2.0 * a * (m - s * p * cos), a * (p - s * m * cos - r), p + s * m * cos + r, -s * 2.0 * (m + s * p * cos), p + s * m * cos - r]
            };
            let c = match i {
                0 => shelf(1.0),
                4 => shelf(-1.0),
                _ => [1.0 + alpha * a, -2.0 * cos, 1.0 - alpha * a, 1.0 + alpha / a, -2.0 * cos, 1.0 - alpha / a],
            };
            ([c[0], c[1], c[2], c[4], c[5]].map(|v| v / c[3]), [[0.0; 2]; 2])
        }).collect();
        Self { parts }
    }

    pub fn run(&mut self, x: &mut [[f32; 2]]) {
        for (c, z) in &mut self.parts {
            for f in x.iter_mut() {
                for (s, z) in f.iter_mut().zip(z.iter_mut()) {
                    let v = f64::from(*s);
                    let y = c[0] * v + z[0];
                    *z = [c[1] * v - c[3] * y + z[1], c[2] * v - c[4] * y];
                    *s = y as f32;
                }
            }
        }
    }
}

/// Highest level of the curve through the samples.
pub fn true_peak(x: &[[f32; 2]]) -> f32 {
    let k = Limiter::new(48_000.0, 1.0).kernels;
    let mut peak = x.iter().flatten().fold(0.0f32, |m, s| m.max(s.abs()));
    let floor = peak * 0.6;
    for w in x.windows(TAPS) {
        for side in 0..2 {
            if w[TAPS / 2 - 1][side].abs().max(w[TAPS / 2][side].abs()) > floor {
                for k in &k {
                    peak = peak.max(k.iter().zip(w).map(|(k, f)| k * f[side]).sum::<f32>().abs());
                }
            }
        }
    }
    peak
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stroke that jumps up from a low point has its peak behind that point, and was not looked at. Signal 21 of EBU Tech 3341 found it.
    #[test]
    fn a_peak_is_found_wherever_it_lies_between_two_points() {
        // A tone of a quarter of the rate that begins at once, a little later each time, and its peak as a much finer look finds it.
        let curve = |x: &[f64], at: f64| (0..x.len()).map(|i| x[i] * windowed_sinc(i as f64 - at, 40.0, 0.5)).sum::<f64>() / (-40..=40).map(|i| windowed_sinc(f64::from(i), 40.0, 0.5)).sum::<f64>();
        for late in 0..16 {
            let x: Vec<f64> = (0..200).map(|i| if i < 100 { 0.0 } else { (std::f64::consts::TAU * (f64::from(i) + f64::from(late) / 16.0) / 4.0).sin() * (-f64::from(i - 100) / 3.0).exp() }).collect();
            let right = (96 * 32..108 * 32).map(|i| curve(&x, f64::from(i) / 32.0).abs()).fold(0.0, f64::max);
            for x in [x.clone(), x.iter().rev().copied().collect()] {
                let mut x: Vec<[f32; 2]> = x.iter().map(|v| [0.0, *v as f32]).collect();
                let found = true_peak(&x);
                assert!((20.0 * (f64::from(found) / right).log10()).abs() < 0.4, "{late}: {found} and not {right}");
                // The limiter has to find it as well.
                x.resize(2000, [0.0; 2]);
                let ceiling = found / 1.5;
                Limiter::new(48_000.0, ceiling).run(&mut x);
                assert!(true_peak(&x) < 1.02 * ceiling, "{late}: {} and not {ceiling}", true_peak(&x));
            }
        }
    }

    #[test]
    fn holds_the_ceiling_and_leaves_quiet_alone() {
        let rate = 48_000.0;
        let mut l = Limiter::new(rate, 0.9);
        let tone = |i: usize| (i as f32 * 0.71).sin();
        let src: Vec<[f32; 2]> = (0..48_000).map(|i| [tone(i) * if (10_000..20_000).contains(&i) { 2.5 } else { 0.3 }; 2]).collect();
        let mut x = src.clone();
        x.chunks_mut(777).for_each(|b| l.run(b));
        assert!(true_peak(&x) < 0.905, "{}", true_peak(&x));
        let d = l.delay();
        assert!((1000..9000).all(|i| (x[i + d][0] - src[i][0]).abs() < 1e-5));
    }

    /// In wavecoast the bass lost its strength in Enhanced: it was stronger than usual, so Balance took 3 dB off it.
    #[test]
    fn bass_is_given_but_never_taken() {
        let song = |bass: f64| {
            let x: Vec<[f32; 2]> = (0..48_000).map(|i| {
                let t = i as f64 / 48_000.0 * std::f64::consts::TAU;
                let s = [(60.0, bass), (240.0, 0.12), (700.0, 0.08), (2000.0, 0.05), (5600.0, 0.03)];
                [s.iter().map(|(hz, a)| (t * hz).sin() * a).sum::<f64>() as f32; 2]
            }).collect();
            correction(&x, 48_000.0)[0]
        };
        assert_eq!(song(0.7), 0.0);
        assert!(song(0.03) > 1.5);
    }

    /// Balance used to take up to 3 dB off the treble of every other song, which made Enhanced duller than Clean.
    #[test]
    fn treble_is_given_but_never_taken() {
        let song = |treble: f64| {
            let x: Vec<[f32; 2]> = (0..48_000).map(|i| {
                let t = i as f64 / 48_000.0 * std::f64::consts::TAU;
                let s = [(80.0, 0.3), (240.0, 0.25), (700.0, 0.17), (2000.0, 0.1), (5600.0, treble)];
                [s.iter().map(|(hz, a)| (t * hz).sin() * a).sum::<f64>() as f32; 2]
            }).collect();
            correction(&x, 48_000.0)
        };
        let (bright, dull) = (song(0.4), song(0.002));
        println!("bright {bright:.1?}, dull {dull:.1?}");
        assert!(bright[4] == 0.0 && dull[4] > 2.0, "{bright:?} {dull:?}");
        assert!(bright.iter().chain(&dull).all(|g| g.abs() <= 3.0));
    }

    #[test]
    fn tone_controls_do_what_they_say() {
        let gains = [3.0, -2.0, 1.5, -1.0, 2.5];
        for (k, hz) in [20.0, 224.0, 693.0, 2049.0, 16_000.0].into_iter().enumerate() {
            let only: [f32; 5] = std::array::from_fn(|i| if i == k { gains[i] } else { 0.0 });
            let mut x: Vec<[f32; 2]> = (0..96_000).map(|i| [(std::f64::consts::TAU * hz * i as f64 / 48_000.0).sin() as f32; 2]).collect();
            Eq::new(48_000.0, &only, 0.0).run(&mut x);
            let rms = (x[48_000..].iter().map(|f| f[0] * f[0]).sum::<f32>() / 48_000.0).sqrt();
            let db = 20.0 * (rms * std::f32::consts::SQRT_2).log10();
            assert!((db - gains[k]).abs() < 0.35, "{hz} Hz: {db}");
        }
    }
}
