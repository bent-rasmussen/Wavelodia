//! Shared signal processing.
use super::Grade;
use std::f64::consts::PI;
use std::sync::{Arc, LazyLock, Mutex, OnceLock};

/// For `x` up to 20, to the last digit. Filters have millions of points, and each needs one of these.
fn bessel_i0(x: f64) -> f64 {
    const TERMS: usize = 48;
    /// One over the square of each factorial.
    static SHARES: LazyLock<[f64; TERMS]> = LazyLock::new(|| {
        let mut share = 1.0;
        std::array::from_fn(|k| {
            share /= (k.max(1) as f64).powi(2);
            share
        })
    });
    let y = (x / 2.0).powi(2);
    SHARES.iter().rev().fold(0.0, |sum, share| sum * y + share)
}

/// Kaiser-windowed sinc at `x` samples from its centre; `cutoff` in cycles per sample.
pub fn windowed_sinc(x: f64, half: f64, cutoff: f64) -> f64 {
    kaiser_sinc(x, half, cutoff, 9.0)
}

/// The same with a window of another shape: a larger `beta` leaves less of what is stopped, but takes longer to stop it.
pub fn kaiser_sinc(x: f64, half: f64, cutoff: f64, beta: f64) -> f64 {
    if x.abs() >= half {
        return 0.0;
    }
    let sinc = if x == 0.0 { 1.0 } else { (2.0 * PI * cutoff * x).sin() / (2.0 * PI * cutoff * x) };
    sinc * bessel_i0(beta * (1.0 - (x / half).powi(2)).sqrt())
}

/// How much trouble is taken over a filter. The points it is kept for lie so close that a straight line between two of
/// them is as good as the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Care {
    /// What is stopped is 90 dB down and more.
    Usual,
    /// 140 dB, which is as much as 24 bits can hold.
    Utmost,
}

impl Care {
    /// The shape of Kaiser's window.
    pub fn beta(self) -> f64 {
        match self {
            Self::Usual => 9.0,
            Self::Utmost => 14.5,
        }
    }

    /// By how much longer it takes to fall than the usual one.
    pub fn slower(self) -> f64 {
        self.beta() / Self::Usual.beta()
    }

    /// By how much closer the points lie.
    pub fn finer(self) -> usize {
        match self {
            Self::Usual => 1,
            Self::Utmost => 4,
        }
    }
}

/// Places between two points that the usual filters are kept for.
const PHASES: usize = 512;

/// Band-limited steps: a level change at any fractional time, without aliasing.
pub struct StepSynth {
    /// `phases + 1` rows of `taps`.
    kernel: Arc<Vec<f64>>,
    taps: usize,
    phases: usize,
    pending: Vec<f64>,
    level: f64,
}

/// How much a band-limited step rises during the sample around `t`. Taking the impulse at `t` alone
/// instead would lift the treble once it is summed: 0.6 dB at 10 kHz and 2.6 dB at 20 kHz.
fn rise(t: f64, half: f64, cutoff: f64, beta: f64) -> f64 {
    // Five points of Gauss and Legendre.
    const AT: [(f64, f64); 5] = [(0.0, 0.568_888_888_888_889), (0.538_469_310_105_683, 0.478_628_670_499_366), (-0.538_469_310_105_683, 0.478_628_670_499_366), (0.906_179_845_938_664, 0.236_926_885_056_189), (-0.906_179_845_938_664, 0.236_926_885_056_189)];
    AT.iter().map(|(x, w)| w / 2.0 * kaiser_sinc(t + x / 2.0, half, cutoff, beta)).sum()
}

/// The same filter serves every voice.
fn step_kernel(taps: usize, cutoff: f64, care: Care) -> Arc<Vec<f64>> {
    type Made = ((usize, u64, Care), Arc<Vec<f64>>);
    static MADE: Mutex<Vec<Made>> = Mutex::new(Vec::new());
    let key = (taps, cutoff.to_bits(), care);
    let known = |made: &[Made]| made.iter().find(|k| k.0 == key).map(|k| k.1.clone());
    if let Some(k) = known(&MADE.lock().unwrap_or_else(|e| e.into_inner())) {
        return k;
    }
    // Made while nobody is locked out: the sound must not wait for a thread that has all the time in the world.
    let phases = PHASES * care.finer();
    let mut all = Vec::with_capacity((phases + 1) * taps);
    for p in 0..=phases {
        let frac = p as f64 / phases as f64;
        let k: Vec<f64> = (0..taps).map(|i| rise(i as f64 - (taps / 2) as f64 + 1.0 - frac, (taps / 2) as f64, cutoff, care.beta())).collect();
        let sum: f64 = k.iter().sum();
        all.extend(k.iter().map(|v| v / sum));
    }
    let mut made = MADE.lock().unwrap_or_else(|e| e.into_inner());
    known(&made).unwrap_or_else(|| {
        let k = Arc::new(all);
        made.push((key, k.clone()));
        k
    })
}

impl StepSynth {
    pub fn new(rate: f64, &Grade { step_taps: taps, top_hz, care, .. }: &Grade) -> Self {
        // Kaiser with beta 9 needs about 5.8 / taps to fall from pass to stop.
        let cutoff = (top_hz / rate + 2.9 * care.slower() / taps as f64).min(0.5 - 1.6 * care.slower() / taps as f64);
        Self { kernel: step_kernel(taps, cutoff, care), taps, phases: PHASES * care.finer(), pending: vec![0.0; taps], level: 0.0 }
    }

    /// Adds a step of `amount` at `at` samples into the block that is read next.
    pub fn step(&mut self, at: f64, amount: f64) {
        let whole = at as usize;
        let phase = (at - whole as f64) * self.phases as f64;
        let (p, f) = (phase as usize, phase.fract());
        if self.pending.len() < whole + self.taps {
            self.pending.resize(whole + self.taps, 0.0);
        }
        let row = |p: usize| &self.kernel[p * self.taps..][..self.taps];
        let (a, b) = (row(p), row((p + 1).min(self.phases)));
        for ((out, a), b) in self.pending[whole..].iter_mut().zip(a).zip(b) {
            *out += amount * (a + (b - a) * f);
        }
    }

    pub fn read(&mut self, n: usize, mut each: impl FnMut(usize, f32)) {
        if self.pending.len() < n {
            self.pending.resize(n, 0.0);
        }
        for (i, d) in self.pending.drain(..n).enumerate() {
            self.level += d;
            each(i, self.level as f32);
        }
    }
}

/// The first half turn in steps of 1/`n`. Kept, since they take longer to work out than to use.
fn turns(n: usize) -> &'static [(f64, f64)] {
    static TURNS: [OnceLock<Vec<(f64, f64)>>; 32] = [const { OnceLock::new() }; 32];
    TURNS[n.trailing_zeros() as usize].get_or_init(|| (0..n / 2).map(|k| (2.0 * PI * k as f64 / n as f64).sin_cos()).map(|(s, c)| (c, s)).collect())
}

/// The lower half of the spectrum of real points. Two of them share a complex one, for half the work.
pub fn spectrum(x: &[f64]) -> Vec<(f64, f64)> {
    let mut z: Vec<(f64, f64)> = x.chunks_exact(2).map(|p| (p[0], p[1])).collect();
    fft(&mut z, false);
    let half = z.len();
    (0..half).map(|k| {
        let (a, b, w) = (z[k], z[(half - k) % half], turns(x.len())[k]);
        let (even, odd) = ((a.0 + b.0, a.1 - b.1), (a.1 + b.1, b.0 - a.0));
        ((even.0 + odd.0 * w.0 + odd.1 * w.1) / 2.0, (even.1 + odd.1 * w.0 - odd.0 * w.1) / 2.0)
    }).collect()
}

/// The way back, unscaled, to twice as many points. Nothing at the very top of the spectrum.
pub fn from_spectrum(half: &[(f64, f64)]) -> Vec<f64> {
    let n = half.len();
    let mut z: Vec<(f64, f64)> = (0..n).map(|k| {
        let (a, w) = (half[k], turns(2 * n)[k]);
        let b = if k == 0 { (0.0, 0.0) } else { half[n - k] };
        let (even, odd) = ((a.0 + b.0, a.1 - b.1), (a.0 - b.0, a.1 + b.1));
        let odd = (odd.0 * w.0 - odd.1 * w.1, odd.0 * w.1 + odd.1 * w.0);
        (even.0 - odd.1, even.1 + odd.0)
    }).collect();
    fft(&mut z, true);
    z.into_iter().flat_map(|(a, b)| [a, b]).collect()
}

/// In-place radix-2 FFT of (re, im) pairs; the inverse is unscaled.
pub fn fft(a: &mut [(f64, f64)], inverse: bool) {
    let n = a.len();
    assert!(n.is_power_of_two());
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            a.swap(i, j);
        }
    }
    let sign = if inverse { 1.0 } else { -1.0 };
    let mut len = 2;
    while len <= n {
        let turns = turns(len);
        for block in a.chunks_exact_mut(len) {
            let (lo, hi) = block.split_at_mut(len / 2);
            for ((x, y), w) in lo.iter_mut().zip(hi).zip(turns) {
                let w = (w.0, sign * w.1);
                let t = (y.0 * w.0 - y.1 * w.1, y.0 * w.1 + y.1 * w.0);
                *y = (x.0 - t.0, x.1 - t.1);
                *x = (x.0 + t.0, x.1 + t.1);
            }
        }
        len *= 2;
    }
}

/// The part of the final rate that is kept as it is: 22.2 kHz of 48.
const KEPT: f64 = 0.463;

/// Halves the sample rate of a stereo stream.
pub struct Halver {
    kernel: Vec<f32>,
    history: Vec<[f32; 2]>,
}

impl Halver {
    /// After this one, the rate is still `over` times the final one.
    pub fn new(care: Care, over: usize) -> Self {
        let (n, cutoff) = match care {
            // Input rate 1.0: pass 20/96, stop from 26/96.
            Care::Usual => (127, 22.5 / 96.0),
            Care::Utmost => {
                // Only what would fold back to where something is heard in the end has to go.
                let fall = 0.5 - 2.0 * KEPT / (2 * over) as f64;
                ((5.8 * care.slower() / fall) as usize | 1, 0.25)
            }
        };
        let mid = (n / 2) as f64;
        let k: Vec<f64> = (0..n).map(|i| kaiser_sinc(i as f64 - mid, mid + 1.0, cutoff, care.beta())).collect();
        let sum: f64 = k.iter().sum();
        Self { kernel: k.iter().map(|v| (v / sum) as f32).collect(), history: vec![[0.0; 2]; n - 1] }
    }

    /// `input` must hold an even number of frames.
    pub fn run(&mut self, input: &[[f32; 2]], out: &mut Vec<[f32; 2]>) {
        self.history.extend_from_slice(input);
        let n = self.kernel.len();
        for at in (0..input.len()).step_by(2) {
            out.push(crate::wide::both(&self.history[at..at + n], &self.kernel));
        }
        self.history.drain(..input.len());
    }
}

/// Loudness by the ear's sensitivity (ITU-R BS.1770 K-weighting, ungated), in LUFS.
pub fn loudness(x: &[[f32; 2]], rate: f64) -> f64 {
    let shelf = {
        let (k, q, vh) = ((PI * 1681.974450955533 / rate).tan(), 0.7071752369554196, 10f64.powf(3.999843853973347 / 20.0));
        let (vb, a0) = (vh.powf(0.4996667741545416), 1.0 + k / q + k * k);
        [(vh + vb * k / q + k * k) / a0, 2.0 * (k * k - vh) / a0, (vh - vb * k / q + k * k) / a0, 2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0]
    };
    let high_pass = {
        let (k, q) = ((PI * 38.13547087602444 / rate).tan(), 0.5003270373238773);
        let a0 = 1.0 + k / q + k * k;
        [1.0, -2.0, 1.0, 2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0]
    };
    let mut power = 0.0;
    for side in 0..2 {
        let mut z = [[0.0f64; 2]; 2];
        for f in x {
            let mut v = f64::from(f[side]);
            for (c, z) in [shelf, high_pass].iter().zip(&mut z) {
                let y = c[0] * v + z[0];
                *z = [c[1] * v - c[3] * y + z[1], c[2] * v - c[4] * y];
                v = y;
            }
            power += v * v;
        }
    }
    -0.691 + 10.0 * (power / x.len().max(1) as f64 + 1e-20).log10()
}

/// What is far below hearing becomes nothing. Left alone it goes on getting smaller for ever, and the processor is slow
/// with the smallest numbers there are.
pub fn settle<T: Copy + Default + Into<f64>>(v: T) -> T {
    if v.into().abs() < 1e-20 { T::default() } else { v }
}

pub fn smoothstep(lo: f32, hi: f32, x: f32) -> f32 {
    let t = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
pub mod tests {
    use super::super::Quality;
    use super::*;

    /// How much rounding leaves behind, against the sound itself in dB. In something that is as it should be, a sound a
    /// little louder comes out as the same, only louder. Rounding is never the same twice.
    pub fn rounding(rate: f64, mut run: impl FnMut(&[f32]) -> Vec<f32>) -> f64 {
        const LOUDER: f32 = 1.37;
        // A deep tone with overtones, for deep ones are the hardest.
        let x: Vec<f32> = (0..(rate * 1.5) as usize).map(|i| (1..6).map(|k| (std::f64::consts::TAU * 41.0 * f64::from(k) * i as f64 / rate).sin() * 0.3 / f64::from(k)).sum::<f64>() as f32).collect();
        let louder: Vec<f32> = x.iter().map(|v| v * LOUDER).collect();
        let (y, louder) = (run(&x), run(&louder));
        let (mut off, mut all) = (0.0, 0.0);
        for (y, l) in y.iter().zip(&louder) {
            let y = f64::from(*y) * f64::from(LOUDER);
            off += (y - f64::from(*l)).powi(2);
            all += y * y;
        }
        10.0 * (off / all).log10()
    }

    #[test]
    fn windows_have_the_right_shape() {
        // From the tables of Abramowitz and Stegun, and beyond them from the series itself.
        for (x, right) in [(0.0, 1.0), (1.0, 1.266_065_877_752_008_4), (5.0, 27.239_871_823_604_442), (10.0, 2_815.716_628_466_254)] {
            assert!((bessel_i0(x) / right - 1.0).abs() < 1e-14, "{x}");
        }
        let (mut sum, mut term) = (1.0, 1.0);
        for k in 1..200 {
            term *= (10.0 / f64::from(k)).powi(2);
            sum += term;
        }
        assert!((bessel_i0(20.0) / sum - 1.0).abs() < 1e-14);
    }

    #[test]
    fn steps_settle_on_the_exact_level() {
        let mut s = StepSynth::new(48_000.0, &Quality::Live.grade(48_000));
        s.step(3.3, 1.0);
        s.step(100.7, -0.25);
        let mut out = vec![];
        s.read(400, |_, v| out.push(v));
        assert!((out[90] - 1.0).abs() < 1e-6 && (out[399] - 0.75).abs() < 1e-6);
    }

    #[test]
    fn fft_round_trips() {
        let src: Vec<(f64, f64)> = (0..64).map(|i| ((i * i % 17) as f64, 0.0)).collect();
        let mut a = src.clone();
        fft(&mut a, false);
        fft(&mut a, true);
        assert!(a.iter().zip(&src).all(|(a, b)| (a.0 / 64.0 - b.0).abs() < 1e-9 && a.1.abs() < 1e-9));
    }

    #[test]
    fn real_fft_is_the_same_as_the_complex_one() {
        let x: Vec<f64> = (0..256).map(|i| ((i * i * 7 + 13 * i) % 101) as f64 - 50.0).collect();
        let mut a: Vec<_> = x.iter().map(|&v| (v, 0.0)).collect();
        fft(&mut a, false);
        let half = spectrum(&x);
        assert_eq!(half.len(), 128);
        assert!(half.iter().zip(&a).all(|(p, q)| (p.0 - q.0).abs() + (p.1 - q.1).abs() < 1e-9));
        let top = a[128].0 / 256.0;
        for (i, (y, x)) in from_spectrum(&half).iter().zip(&x).enumerate() {
            let top = if i % 2 == 0 { top } else { -top };
            assert!((y / 256.0 - (x - top)).abs() < 1e-9);
        }
    }

    #[test]
    fn loudness_matches_the_standard() {
        // BS.1770: a full-scale 997 Hz sine in one channel reads -3.01 LUFS.
        let x: Vec<[f32; 2]> = (0..96_000).map(|i| [(i as f32 * 997.0 / 48_000.0 * std::f32::consts::TAU).sin(), 0.0]).collect();
        assert!((loudness(&x, 48_000.0) + 3.01).abs() < 0.05);
    }
}
