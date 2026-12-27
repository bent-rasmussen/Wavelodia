//! Single-cycle waveforms as band-limited tables.
use super::dsp::{from_spectrum, spectrum};
use std::collections::HashMap;
use std::hash::Hash;
use std::sync::Arc;

/// Points a waveform is drawn with.
pub const FINE: usize = 16_384;
pub const TABLE: usize = 8_192;

pub type Table = Arc<[f32]>;
type Spectrum = Arc<Vec<(f64, f64)>>;

/// Tables by waveform and pitch, made when first needed.
pub struct Cycles<K> {
    spectra: HashMap<K, Spectrum>,
    tables: HashMap<(K, usize), Table>,
    top_hz: f64,
    per_octave: f64,
}

pub fn silence() -> Table {
    vec![0.0; TABLE + 3].into()
}

/// A table from the spectrum of so many points.
fn build(spectrum: &[(f64, f64)], points: usize, limit: usize) -> Table {
    let mut a = vec![(0.0, 0.0); TABLE / 2];
    for k in 1..=limit.min(spectrum.len() - 1) {
        // Undo the half-point offset of the drawing grid.
        let (s, c) = (-std::f64::consts::PI * k as f64 / points as f64).sin_cos();
        let (re, im) = spectrum[k];
        a[k] = (re * c - im * s, re * s + im * c);
    }
    let x = from_spectrum(&a);
    // One point before and two after, for interpolation.
    (0..TABLE + 3).map(|i| (x[(i + TABLE - 1) % TABLE] / points as f64) as f32).collect()
}

/// The curve through a few points and no more: nothing above what they can hold.
pub fn through(x: &[f64], points: usize) -> Vec<f64> {
    let n = x.len();
    let s = spectrum(x);
    let mut a = vec![(0.0, 0.0); points / 2];
    for (k, &(re, im)) in s.iter().enumerate() {
        // From the middle of a wide slot to the middle of a narrow one.
        let turn = std::f64::consts::PI * k as f64 * (1.0 / points as f64 - 1.0 / n as f64);
        let (s, c) = turn.sin_cos();
        a[k] = (re * c - im * s, re * s + im * c);
    }
    from_spectrum(&a).into_iter().map(|v| v / n as f64).collect()
}

/// One cycle as soft as from a tracker that draws lines between the points, of which it had `n`. The edges of a deep tone
/// take their time there, and drawn sharply they click.
pub fn soften(x: &[f64], n: usize) -> Vec<f64> {
    let much = |k: usize| {
        let r = std::f64::consts::PI * k as f64 / n as f64;
        // What lines leave of a jump goes up and down from the points' own rate on. This is its middle, and meets it.
        if r > 0.75 * std::f64::consts::PI { std::f64::consts::FRAC_1_SQRT_2 / r } else if k > 0 { r.sin() / r } else { 1.0 }
    };
    let s = spectrum(x);
    let a: Vec<_> = s[..x.len() / 2].iter().enumerate().map(|(k, &(re, im))| (re * much(k), im * much(k))).collect();
    from_spectrum(&a).into_iter().map(|v| v / x.len() as f64).collect()
}

impl<K: Hash + Eq + Clone> Cycles<K> {
    pub fn new(top_hz: f64, per_octave: f64) -> Self {
        Self { spectra: HashMap::new(), tables: HashMap::new(), top_hz, per_octave }
    }

    /// Highest harmonic at `hz`. In steps, so vibrato does not build a table per tick.
    pub fn limit(&self, hz: f64) -> usize {
        let limit = (self.top_hz / hz).max(1.0);
        let limit = 2f64.powf((limit.log2() * self.per_octave).floor() / self.per_octave).floor() as usize;
        limit.clamp(1, TABLE / 4)
    }

    /// The same as `table` for a curve that will not come again.
    pub fn once(&self, points: &[f64], hz: f64) -> Table {
        build(&spectrum(points), points.len(), self.limit(hz))
    }

    /// One cycle holding every harmonic below the limit at `hz`, and nothing above. No DC.
    /// `draw` gives `FINE` points, each in the middle of its slot.
    pub fn table(&mut self, key: &K, hz: f64, draw: impl FnOnce() -> Vec<f64>) -> Table {
        let limit = self.limit(hz);
        if let Some(t) = self.tables.get(&(key.clone(), limit)) {
            return t.clone();
        }
        let spectrum = self.spectra.entry(key.clone()).or_insert_with(|| Arc::new(spectrum(&draw())));
        let table = build(spectrum, FINE, limit);
        self.tables.insert((key.clone(), limit), table.clone());
        table
    }
}

/// The same with a curve through six points instead of four. A deep tone has overtones that get only a few points each.
#[inline]
pub fn read_finely(table: &[f32], phase: f64) -> f32 {
    let x = phase * TABLE as f64;
    let i = (x as usize).min(TABLE - 1);
    let t = x - i as f64;
    let p = |k: usize| f64::from(table[((i + TABLE + k - 2) & (TABLE - 1)) + 1]);
    // After Lagrange: each point counts in full at its own place, and for nothing at the places of the other five.
    let [a, b, c, d, e] = [t + 2.0, t + 1.0, t - 1.0, t - 2.0, t - 3.0];
    let y = -b * t * c * d * e * p(0) / 120.0 + a * t * c * d * e * p(1) / 24.0 - a * b * c * d * e * p(2) / 12.0
        + a * b * t * d * e * p(3) / 12.0 - a * b * t * c * e * p(4) / 24.0 + a * b * t * c * d * p(5) / 120.0;
    y as f32
}

/// Reads a table at `phase` (0..1) with cubic interpolation.
#[inline]
pub fn read(table: &[f32], phase: f64) -> f32 {
    let x = phase * TABLE as f64;
    let i = (x as usize).min(TABLE - 1);
    let f = (x - i as f64) as f32;
    let [a, b, c, d] = [table[i], table[i + 1], table[i + 2], table[i + 3]];
    b + 0.5 * f * (c - a + f * (2.0 * a - 5.0 * b + 4.0 * c - d + f * (3.0 * (b - c) + d - a)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Against the lines themselves, drawn between the points of a square and of a sawtooth.
    #[test]
    fn a_waveform_is_as_soft_as_lines_make_it() {
        for n in [16, 42, 64] {
            for sound in [|p: f64| if p < 0.5 { 1.0 } else { -1.0 }, |p: f64| 1.0 - 2.0 * p] {
                let points: Vec<f64> = (0..n).map(|i| sound((i as f64 + 0.5) / n as f64)).collect();
                let lines: Vec<f64> = (0..FINE).map(|i| {
                    let at = i as f64 / FINE as f64 * n as f64;
                    let (a, b) = (points[at as usize], points[(at as usize + 1) % n]);
                    a + (b - a) * at.fract()
                }).collect();
                let sharp: Vec<f64> = (0..FINE).map(|i| sound((i as f64 + 0.5) / FINE as f64)).collect();
                let [lines, sharp, soft] = [lines, sharp.clone(), soften(&sharp, n)].map(|x| spectrum(&x));
                let level = |s: &[(f64, f64)], r: [usize; 2]| 10.0 * s[r[0]..r[1]].iter().map(|(a, b)| a * a + b * b).sum::<f64>().log10();
                for (from, to) in [(1, 4), (n / 4, n / 2), (n / 2, n), (n, 2 * n), (2 * n, 4 * n), (4 * n, 8 * n)] {
                    let [l, a, b] = [&lines, &sharp, &soft].map(|s| level(s, [from, to]));
                    assert!((b - l).abs() < 1.5 && (from < n || a - l > 8.0), "{n} points, {from}-{to}: {b:.1} and sharp {a:.1} against {l:.1}");
                }
            }
        }
    }
}
