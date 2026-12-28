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
    tables: HashMap<(K, usize, usize), Table>,
    top_hz: f64,
    per_octave: f64,
}

pub fn silence() -> Table {
    vec![0.0; TABLE + 3].into()
}

/// A table from the spectrum of so many points.
///
/// The Amiga had only `held` points for a turn, and held each of them until the next. That puts a mirror image of the
/// waveform above its top. In something that goes round all of it is overtones, so it is in tune, and it is the treble
/// that the composer heard: a soft waveform has hardly anything else up there. It is given here too where it is stronger
/// than what the curve has itself, as `restore::Top::Steps` does with samples. Nought is for points that nobody held.
fn build(spectrum: &[(f64, f64)], points: usize, limit: usize, held: usize) -> Table {
    let mut a = vec![(0.0, 0.0); TABLE / 2];
    // Undo the half-point offset of the drawing grid.
    let own = |k: usize| {
        let (s, c) = (-std::f64::consts::PI * k as f64 / points as f64).sin_cos();
        let (re, im) = spectrum.get(k).copied().unwrap_or_default();
        (re * c - im * s, re * s + im * c)
    };
    for k in 1..=limit.min(TABLE / 2 - 1) {
        a[k] = own(k);
        if held > 0 && 2 * k > held {
            let (above, below) = (k % held, held - k % held);
            let (near, sign) = if above <= below { (above, 1.0) } else { (below, -1.0) };
            let weaker = near as f64 / k as f64;
            let (re, im) = own(near);
            let image = (sign * re * weaker, im * weaker);
            if near > 0 && image.0.hypot(image.1) > a[k].0.hypot(a[k].1) {
                a[k] = image;
            }
        }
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
    pub fn once(&self, points: &[f64], hz: f64, held: usize) -> Table {
        build(&spectrum(points), points.len(), self.limit(hz), held)
    }

    /// One cycle holding every harmonic below the limit at `hz`, and nothing above. No DC.
    /// `draw` gives `FINE` points, each in the middle of its slot. The Amiga had `held` of them, and held each until the
    /// next; nought if nobody did.
    pub fn table(&mut self, key: &K, hz: f64, held: usize, draw: impl FnOnce() -> Vec<f64>) -> Table {
        let limit = self.limit(hz);
        if let Some(t) = self.tables.get(&(key.clone(), limit, held)) {
            return t.clone();
        }
        let spectrum = self.spectra.entry(key.clone()).or_insert_with(|| Arc::new(spectrum(&draw())));
        let table = build(spectrum, FINE, limit, held);
        self.tables.insert((key.clone(), limit, held), table.clone());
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
    use std::f64::consts::TAU;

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

    /// Against the steps themselves. A soft waveform has no other treble than theirs, and a sharp one has enough of its own.
    #[test]
    fn a_waveform_has_the_treble_that_held_points_gave_it() {
        for n in [8, 32, 128, 256] {
            for (soft, sound) in [(true, (|p: f64| (TAU * p).sin() + 0.4 * (TAU * 3.0 * p + 1.0).cos()) as fn(f64) -> f64), (false, |p| 1.0 - 2.0 * p)] {
                let steps: Vec<f64> = (0..TABLE).map(|i| sound(((i * n / TABLE) as f64 + 0.5) / n as f64)).collect();
                let smooth: Vec<f64> = (0..FINE).map(|i| sound((i as f64 + 0.5) / FINE as f64)).collect();
                let limit = (6 * n).min(TABLE / 4);
                let [with, without] = [n, 0].map(|held| build(&spectrum(&smooth), FINE, limit, held));
                // Only what lies above the points' own top.
                let above = |x: &[f64]| {
                    let mut s = spectrum(x);
                    s.iter_mut().enumerate().filter(|(k, _)| *k <= n / 2 || *k > limit).for_each(|(_, v)| *v = (0.0, 0.0));
                    from_spectrum(&s)
                };
                let table = |t: &[f32]| above(&t[1..=TABLE].iter().map(|v| f64::from(*v)).collect::<Vec<_>>());
                // The points of the table lie at the beginning of their slots.
                let half: Vec<f64> = (0..TABLE).map(|i| steps[(i + TABLE - 1) % TABLE] * 0.5 + steps[i] * 0.5).collect();
                let (was, is, bare) = (above(&half), table(&with), table(&without));
                let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f64>();
                let (alike, louder) = (dot(&was, &is) / (dot(&was, &was) * dot(&is, &is)).sqrt(), 10.0 * (dot(&is, &is) / dot(&was, &was)).log10());
                let before = 10.0 * (dot(&bare, &bare).max(1e-9) / dot(&was, &was)).log10();
                println!("{n} points, soft {soft}: {alike:.4} alike, {louder:+.1} dB, and {before:+.1} without");
                assert!(alike > if soft { 0.97 } else { 0.9 } && (-0.5..3.0).contains(&louder), "{n} {soft} {alike} {louder}");
                assert!((before < -40.0) == soft && (soft || (louder - before).abs() < 0.5));
            }
        }
    }
}
