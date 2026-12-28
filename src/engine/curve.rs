//! The curve behind a short looped waveform, guessed from its 8-bit points.
//!
//! The curve is taken to be a sum of harmonics that fall off at some even rate, plus a few
//! jumps and kinks; rounding has added noise of known strength. For every rate the odds of
//! the points can be computed, so the points themselves decide how smooth the curve was and
//! where it breaks. What comes out is the most likely curve (a Gaussian process, solved in
//! the frequency domain where it costs next to nothing).
use super::cycle::FINE;
use super::dsp::fft;
use std::f64::consts::TAU;
use std::sync::OnceLock;

type C = (f64, f64);
/// Harmonics that the curve may have.
const TOP: usize = 2048;
/// Rounding to so many bits: a twelfth of a step squared.
fn noise(bits: u32) -> f64 {
    (2.0 / f64::from(bits).exp2()).powi(2) / 12.0
}
/// Most breaks that are looked for.
const BREAKS: usize = 8;
/// How much more likely a curve must be with a break than without, as a logarithm.
const DOUBT: f64 = 3.0;
/// How freely a break may be as large as it likes.
const FREE: f64 = 4.0;

/// How the power of the harmonics falls off.
#[derive(Clone, Copy)]
enum Fall {
    Power(f64),
    Exponential(f64),
}

impl Fall {
    const ALL: [Self; 11] = [
        Self::Power(1.0),
        Self::Power(1.5),
        Self::Power(2.0),
        Self::Power(2.5),
        Self::Power(3.0),
        Self::Power(4.0),
        Self::Power(6.0),
        Self::Exponential(0.1),
        Self::Exponential(0.2),
        Self::Exponential(0.4),
        Self::Exponential(0.8),
    ];

    /// The shares of every fall-off.
    fn all() -> &'static [Vec<f64>] {
        static ALL: OnceLock<Vec<Vec<f64>>> = OnceLock::new();
        ALL.get_or_init(|| Self::ALL.iter().map(|f| f.shares()).collect())
    }

    /// Share of the power in each harmonic, from 1.
    fn shares(self) -> Vec<f64> {
        let raw: Vec<f64> = (1..=TOP).map(|k| k as f64).map(|k| match self {
            Self::Power(m) => k.powf(-2.0 * m),
            Self::Exponential(a) => (-2.0 * a * k).exp() / (k * k),
        }).collect();
        let sum: f64 = raw.iter().sum();
        raw.into_iter().map(|v| v / sum).collect()
    }
}

/// A place where the curve jumps, or where its slope does. `at` is in half points.
#[derive(Clone, Copy, PartialEq)]
struct Break {
    kink: bool,
    at: usize,
}

impl Break {
    /// Its shape at `t` cycles.
    fn shape(self, t: f64, n: usize) -> f64 {
        let t = (t - self.at as f64 / (2 * n) as f64).rem_euclid(1.0);
        if self.kink { 8.0 * (t * (1.0 - t) / 2.0 - 1.0 / 12.0) } else { 0.5 - t }
    }
}

/// Lower half of the discrete Fourier transform, for any length. Its first point is at half a slot.
fn dft(x: &[f64]) -> Vec<C> {
    let n = x.len();
    let turn: Vec<C> = (0..2 * n).map(|i| (-TAU * i as f64 / (2 * n) as f64).sin_cos()).map(|(s, c)| (c, s)).collect();
    (0..=n / 2).map(|k| x.iter().enumerate().fold((0.0, 0.0), |a, (i, &v)| {
        let (c, s) = turn[k * (2 * i + 1) % (2 * n)];
        (a.0 + v * c, a.1 + v * s)
    })).collect()
}

/// One possible curve: its fall-off, strength and breaks, and how likely it is.
struct Fit {
    score: f64,
    shares: usize,
    /// Which of the strengths, and what it is.
    step: i32,
    strength: f64,
    /// One over the variance of each frequency, counted twice where the upper half mirrors it.
    weights: Vec<f64>,
    /// Size of each break; the last one is the mean of the curve.
    sizes: Vec<f64>,
    /// Inverse of the matrix that gave the sizes.
    inverse: Vec<Vec<f64>>,
}

/// Inverse and logarithm of the determinant of a small positive matrix.
fn invert(m: &[Vec<f64>]) -> Option<(Vec<Vec<f64>>, f64)> {
    let n = m.len();
    let mut a = m.to_vec();
    let mut b: Vec<Vec<f64>> = (0..n).map(|i| (0..n).map(|j| f64::from(u8::from(i == j))).collect()).collect();
    let mut log = 0.0;
    for i in 0..n {
        let p = a[i][i];
        if p <= 1e-12 {
            return None;
        }
        log += p.ln();
        for j in 0..n {
            a[i][j] /= p;
            b[i][j] /= p;
        }
        for r in (0..n).filter(|&r| r != i) {
            let f = a[r][i];
            for j in 0..n {
                a[r][j] -= f * a[i][j];
                b[r][j] -= f * b[i][j];
            }
        }
    }
    Some((b, log))
}

struct Points {
    n: usize,
    spectrum: Vec<C>,
    /// For every fall-off, the power that lands on each frequency of the points.
    landed: Vec<Vec<f64>>,
    /// Spectra of a jump and a kink at 0 and at half a point.
    shapes: [[Vec<C>; 2]; 2],
    power: f64,
    noise: f64,
}

impl Points {
    fn new(x: &[f64], noise: f64) -> Self {
        let n = x.len();
        let landed = Fall::all().iter().map(|p| {
            let mut v = vec![0.0; n];
            for (k, p) in p.iter().enumerate() {
                let k = (k + 1) % n;
                v[k] += p * n as f64 / 2.0;
                v[(n - k) % n] += p * n as f64 / 2.0;
            }
            v.truncate(n / 2 + 1);
            v
        }).collect();
        let shape = |kink: bool, at: usize| dft(&(0..n).map(|i| Break { kink, at }.shape((i as f64 + 0.5) / n as f64, n)).collect::<Vec<_>>());
        let mean = x.iter().sum::<f64>() / n as f64;
        let power = x.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n as f64;
        Self { n, spectrum: dft(x), landed, shapes: [[shape(false, 0), shape(false, 1)], [shape(true, 0), shape(true, 1)]], power: power + 1e-9, noise }
    }

    /// Spectrum of a break: the one at the start, turned to its place.
    fn shape(&self, b: Break) -> Vec<C> {
        let whole = b.at / 2;
        self.shapes[usize::from(b.kink)][b.at % 2].iter().enumerate().map(|(k, v)| {
            let (s, c) = (-TAU * (k * whole % self.n) as f64 / self.n as f64).sin_cos();
            (v.0 * c - v.1 * s, v.0 * s + v.1 * c)
        }).collect()
    }

    /// How often frequency `k` occurs in the whole spectrum.
    fn times(&self, k: usize) -> f64 {
        if k == 0 || 2 * k == self.n { 1.0 } else { 2.0 }
    }

    fn dot(&self, a: &[C], b: &[C], weights: &[f64]) -> f64 {
        a.iter().zip(b).zip(weights).map(|((a, b), w)| (a.0 * b.0 + a.1 * b.1) * w).sum::<f64>() / self.n as f64
    }

    fn columns(&self, breaks: &[Break]) -> Vec<Vec<C>> {
        let mut mean = vec![(0.0, 0.0); self.n / 2 + 1];
        mean[0].0 = self.n as f64;
        breaks.iter().map(|b| self.shape(*b)).chain([mean]).collect()
    }

    /// The best fall-off and strength with these breaks; `near` narrows the search.
    fn fit(&self, columns: &[Vec<C>], near: Option<i32>) -> Option<Fit> {
        let mut best: Option<Fit> = None;
        for (shares, landed) in self.landed.iter().enumerate() {
            for step in near.map_or(0..=12, |s| (s - 3).max(0)..=(s + 1).min(12)) {
                let strength = self.power * 10f64.powf(f64::from(step) * 0.5 - 5.0);
                let (mut weights, mut spread) = (Vec::with_capacity(landed.len()), 1.0f64);
                let mut logs = 0.0;
                for (k, v) in landed.iter().enumerate() {
                    let v = v * strength + self.noise;
                    weights.push(self.times(k) / v);
                    // One logarithm for many factors.
                    spread *= if self.times(k) > 1.0 { v * v } else { v };
                    if spread < 1e-200 {
                        logs += spread.ln();
                        spread = 1.0;
                    }
                }
                logs += spread.ln();
                let mut m = vec![vec![1.0 / FREE; columns.len()]; columns.len()];
                for (i, a) in columns.iter().enumerate() {
                    for (j, b) in columns.iter().enumerate().take(i + 1) {
                        let v = self.dot(a, b, &weights);
                        m[i][j] = if i == j { m[i][j] + v } else { v };
                        m[j][i] = m[i][j];
                    }
                }
                let Some((inverse, log)) = invert(&m) else { continue };
                let b: Vec<f64> = columns.iter().map(|c| self.dot(c, &self.spectrum, &weights)).collect();
                let sizes: Vec<f64> = inverse.iter().map(|r| r.iter().zip(&b).map(|(x, y)| x * y).sum()).collect();
                let left = self.dot(&self.spectrum, &self.spectrum, &weights) - sizes.iter().zip(&b).map(|(x, y)| x * y).sum::<f64>();
                let score = -0.5 * (left + logs + log + columns.len() as f64 * FREE.ln());
                if best.as_ref().is_none_or(|f| score > f.score) {
                    best = Some(Fit { score, shares, step, strength, weights, sizes, inverse });
                }
            }
        }
        best
    }

    /// The break that would explain most of what is left.
    fn next(&self, fit: &Fit, columns: &[Vec<C>], breaks: &[Break]) -> Option<Break> {
        let left: Vec<C> = (0..=self.n / 2).map(|k| {
            columns.iter().zip(&fit.sizes).fold(self.spectrum[k], |a, (c, s)| (a.0 - c[k].0 * s, a.1 - c[k].1 * s))
        }).collect();
        let all = [false, true].into_iter().flat_map(|kink| (0..2 * self.n).map(move |at| Break { kink, at }))
            // A jump at a point itself would leave that point in the middle of it.
            .filter(|b| b.kink || b.at % 2 == 0);
        all.filter(|b| !breaks.contains(b)).map(|b| {
            let u = self.shape(b);
            let v: Vec<f64> = columns.iter().map(|c| self.dot(c, &u, &fit.weights)).collect();
            let known: f64 = fit.inverse.iter().zip(&v).map(|(r, a)| a * r.iter().zip(&v).map(|(x, y)| x * y).sum::<f64>()).sum();
            let g = (self.dot(&u, &u, &fit.weights) - known).max(1e-12);
            let r = self.dot(&u, &left, &fit.weights);
            (0.5 * (r * r / (1.0 / FREE + g) - (1.0 + FREE * g).ln()), b)
        }).max_by(|a, b| a.0.total_cmp(&b.0)).map(|v| v.1)
    }
}

/// One cycle, drawn with `FINE` points, each in the middle of its slot.
pub fn redraw(x: &[f32]) -> Vec<f64> {
    redraw_fine(x, 8)
}

/// The same, but no overtone is weaker than it was when each point was held until the next.
///
/// Points cannot tell an overtone just below half their number from its mirror image just above. The most likely curve shares
/// between the two, and then a loud and rough waveform lacked 2-4 dB at the top of what its points can hold.
pub fn redraw_held(x: &[f32]) -> Vec<f64> {
    as_held(redraw(x), x)
}

/// The same for `sketch`.
pub fn sketch_held(x: &[f32], points: usize) -> Vec<f64> {
    as_held(sketch(x, points), x)
}

fn as_held(mut y: Vec<f64>, x: &[f32]) -> Vec<f64> {
    let (n, fine) = (x.len(), y.len());
    if n < 4 {
        return y;
    }
    let points = dft(&x.iter().map(|&v| f64::from(v)).collect::<Vec<_>>());
    let mut s: Vec<C> = y.iter().map(|&v| (v, 0.0)).collect();
    fft(&mut s, false);
    let mut changed = false;
    for (k, p) in points.iter().enumerate().skip(1) {
        let at = std::f64::consts::PI * k as f64 / n as f64;
        // What may just as well be rounding is not to come back.
        let power = p.0 * p.0 + p.1 * p.1 - 4.0 * n as f64 * noise(8);
        if power <= 0.0 {
            continue;
        }
        let much = (power / (p.0 * p.0 + p.1 * p.1)).sqrt() * at.sin() / at * fine as f64 / n as f64;
        if s[k].0.hypot(s[k].1) < much * p.0.hypot(p.1) {
            let (sin, cos) = (std::f64::consts::PI * k as f64 / fine as f64).sin_cos();
            s[k] = (much * (p.0 * cos - p.1 * sin), much * (p.0 * sin + p.1 * cos));
            s[fine - k] = (s[k].0, -s[k].1);
            changed = true;
        }
    }
    if changed {
        fft(&mut s, true);
        y = s.iter().map(|v| v.0 / fine as f64).collect();
    }
    y
}

/// The same for points of any number of bits.
pub fn redraw_fine(x: &[f32], bits: u32) -> Vec<f64> {
    draw(x, FINE, true, bits)
}

/// The same, several times as fast, for a curve that is only there for a moment: `points` points, a power of two.
/// Only where the end meets the beginning may it break.
pub fn sketch(x: &[f32], points: usize) -> Vec<f64> {
    draw(x, points, false, 8)
}

fn draw(x: &[f32], fine: usize, search: bool, bits: u32) -> Vec<f64> {
    let n = x.len();
    let x: Vec<f64> = x.iter().map(|&v| f64::from(v)).collect();
    if n < 4 || x.iter().all(|v| (v - x[0]).abs() < 1e-9) {
        return (0..fine).map(|i| x.get(i * n / fine).copied().unwrap_or(0.0)).collect();
    }
    let points = Points::new(&x, noise(bits));
    let mut breaks = Vec::new();
    let mut columns = points.columns(&breaks);
    let Some(mut fit) = points.fit(&columns, None) else { return vec![0.0; fine] };
    // A break could be anywhere, so it takes that much more to believe in one.
    let doubt = DOUBT + (3.0 * n as f64).ln();
    while breaks.len() < if search { BREAKS.min(n / 4) } else { 1 } {
        let seam = || (!search).then_some(Break { kink: false, at: 0 });
        let Some(b) = seam().or_else(|| points.next(&fit, &columns, &breaks)) else { break };
        let mut more = breaks.clone();
        more.push(b);
        let c = points.columns(&more);
        match points.fit(&c, Some(fit.step)) {
            Some(f) if f.score > fit.score + doubt => (breaks, columns, fit) = (more, c, f),
            _ => break,
        }
    }
    // The most likely harmonics, given the points.
    let shares = &Fall::all()[fit.shares];
    let mut s = vec![(0.0, 0.0); fine];
    for k in 1..=TOP.min(fine / 2 - 1) {
        // Above the middle the spectrum is the mirror of what is below.
        let upper = k % n > n / 2;
        let i = if upper { n - k % n } else { k % n };
        let mut left = columns.iter().zip(&fit.sizes).fold(points.spectrum[i], |a, (c, s)| (a.0 - c[i].0 * s, a.1 - c[i].1 * s));
        if upper {
            // Turned half a slot too, hence the minus.
            left = (-left.0, left.1);
        }
        // The points start half a point in, so each further turn of the circle flips the sign.
        let sign = if (k / n).is_multiple_of(2) { 1.0 } else { -1.0 };
        let g = sign * shares[k - 1] * fit.strength * fit.weights[i] / points.times(i) / 2.0;
        let (sin, cos) = (TAU * k as f64 * 0.5 / fine as f64).sin_cos();
        s[k] = (g * (left.0 * cos - left.1 * sin), g * (left.0 * sin + left.1 * cos));
        s[fine - k] = (s[k].0, -s[k].1);
    }
    fft(&mut s, true);
    s.iter().enumerate().map(|(i, v)| {
        let t = (i as f64 + 0.5) / fine as f64;
        v.0 + breaks.iter().zip(&fit.sizes).map(|(b, s)| b.shape(t, n) * s).sum::<f64>() + fit.sizes[breaks.len()]
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_overtone_is_weaker_than_held_points_had_it() {
        // Rough waveforms, as in chip music, and a soft one with its rounding.
        let mut seed = 7u32;
        let mut any = || { seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); (seed >> 24) as f32 / 128.0 - 1.0 };
        let mut waves: Vec<Vec<f32>> = [28, 32, 32, 64].map(|n| (0..n).map(|_| any()).collect()).into();
        waves.push((0..32).map(|i| ((f64::from(i) * TAU / 32.0).sin() * 100.0).round() as f32 / 128.0).collect());
        let (mut old, mut new, mut quick) = (0.0f64, 0.0f64, 0.0f64);
        for (w, x) in waves.iter().enumerate() {
            let n = x.len();
            let level = |y: &[f64], k: usize| {
                let (re, im) = y.iter().enumerate().fold((0.0, 0.0), |a, (i, v)| {
                    let (s, c) = (TAU * k as f64 * i as f64 / y.len() as f64).sin_cos();
                    (a.0 + v * c, a.1 + v * s)
                });
                re.hypot(im) / y.len() as f64
            };
            let held: Vec<f64> = (0..n * 64).map(|i| f64::from(x[i / 64])).collect();
            let (before, after, sketched) = (redraw(x), redraw_held(x), sketch_held(x, 2048));
            if w == 4 {
                assert!(before.iter().zip(&after).all(|(a, b)| (a - b).abs() < 0.004), "the rounding came back");
                continue;
            }
            for k in 1..=n / 2 {
                let was = level(&held, k);
                if was > 0.02 {
                    old = old.min(20.0 * (level(&before, k) / was).log10());
                    new = new.min(20.0 * (level(&after, k) / was).log10());
                    quick = quick.min(20.0 * (level(&sketched, k) / was).log10());
                }
            }
        }
        println!("{old:.1} dB before, {new:.1} dB now, {quick:.1} dB in passing");
        assert!(old < -1.5 && new > -0.5 && quick > -0.5, "{old} {new} {quick}");
    }

    fn error(n: usize, f: impl Fn(f64) -> f64) -> f64 {
        let x: Vec<f32> = (0..n).map(|i| ((f((i as f64 + 0.5) / n as f64) * 128.0).round() / 128.0) as f32).collect();
        let y = redraw(&x);
        (y.iter().enumerate().map(|(i, v)| (v - f((i as f64 + 0.5) / FINE as f64)).powi(2)).sum::<f64>() / FINE as f64).sqrt()
    }

    #[test]
    fn finds_the_curve_behind_the_steps() {
        // Rounding alone is 0.00226 off.
        for n in [32, 64, 100, 128] {
            assert!(error(n, |t| 0.9 * (TAU * t).sin()) < 0.0012, "sine {n}: {}", error(n, |t| 0.9 * (TAU * t).sin()));
            assert!(error(n, |t| 1.8 * t - 0.9) < 0.0015, "saw {n}: {}", error(n, |t| 1.8 * t - 0.9));
            assert!(error(n, |t| 0.9 - 3.6 * (t - 0.5).abs()) < 0.003, "triangle {n}: {}", error(n, |t| 0.9 - 3.6 * (t - 0.5).abs()));
        }
        assert!(error(32, |t| if t < 0.5 { 0.5 } else { -0.5 }) < 0.0005);
    }

    #[test]
    fn a_sketch_is_quick_and_nearly_as_good() {
        for n in [32, 64, 128, 256] {
            let f = |t: f64| 0.6 * (1.0 - 2.0 * t) + 0.3 * (3.0 * TAU * t).sin();
            let x: Vec<f32> = (0..n).map(|i| ((f((i as f64 + 0.5) / n as f64) * 128.0).round() / 128.0) as f32).collect();
            let start = std::time::Instant::now();
            let slow = redraw(&x);
            let middle = std::time::Instant::now();
            let quick = sketch(&x, 2048);
            let took = [middle - start, middle.elapsed()];
            let off = |y: &[f64]| (y.iter().enumerate().map(|(i, v)| (v - f((i as f64 + 0.5) / y.len() as f64)).powi(2)).sum::<f64>() / y.len() as f64).sqrt();
            println!("{n}: {:.5} in {:.1?}, sketch {:.5} in {:.1?}", off(&slow), took[0], off(&quick), took[1]);
            assert!(off(&quick) < 0.004, "{n}: {}", off(&quick));
        }
    }

    #[test]
    fn follows_noise_without_making_things_up() {
        let mut r = 1u32;
        let x: Vec<f32> = (0..64).map(|_| { r = r.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); (r >> 24) as f32 / 128.0 - 1.0 }).collect();
        let y = redraw(&x);
        assert!(y.iter().all(|v| v.abs() < 2.0));
        let near = (0..64).map(|i| (y[(i * 2 + 1) * FINE / 128] - f64::from(x[i])).abs()).fold(0.0, f64::max);
        assert!(near < 0.1, "{near}");
    }
}
