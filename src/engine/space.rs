//! Where a voice sits: between two speakers, or around a head wearing headphones.
use super::dsp::{fft, settle};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI, SQRT_2};

/// Seconds sound takes along the radius of a head.
const RADIUS: f32 = 0.0875 / 343.0;

/// One ear of a listener: how late, how loud and how dull a voice arrives.
struct Ear {
    line: Vec<f32>,
    at: usize,
    delay: f32,
    /// First-order filter: treble is boosted on the near side and shadowed on the far one.
    b: [f64; 2],
    a: f64,
    x: f64,
    y: f64,
}

impl Ear {
    fn turn(&mut self, incidence: f32, rate: f32) {
        // Brown and Duda's model of a round head.
        let shade = |angle: f32| 1.05 + 0.95 * (angle / (150.0 / 180.0 * PI) * PI).cos();
        let alpha = (shade(incidence) / shade(FRAC_PI_2)).powf(0.7);
        let late = if incidence < FRAC_PI_2 { 1.0 - incidence.cos() } else { 1.0 + incidence - FRAC_PI_2 };
        self.delay = 2.0 + late * RADIUS * rate;
        let (alpha, k, beta) = (f64::from(alpha), 2.0 * f64::from(rate), 2.0 / f64::from(RADIUS));
        self.b = [(alpha * k + beta) / (k + beta), (beta - alpha * k) / (k + beta)];
        self.a = (beta - k) / (k + beta);
    }

    fn run(&mut self, x: f32) -> f32 {
        let mask = self.line.len() - 1;
        self.line[self.at & mask] = x;
        let i = self.delay as usize;
        let f = self.delay - i as f32;
        let get = |back: usize| self.line[self.at.wrapping_sub(back) & mask];
        let [a, b, c, d] = [get(i - 1), get(i), get(i + 1), get(i + 2)];
        self.at = self.at.wrapping_add(1);
        let x = b + 0.5 * f * (c - a + f * (2.0 * a - 5.0 * b + 4.0 * c - d + f * (3.0 * (b - c) + d - a)));
        let x = f64::from(x);
        self.y = self.b[0] * x + self.b[1] * self.x - self.a * self.y;
        self.x = x;
        self.y as f32
    }
}

pub struct Spot {
    rate: f32,
    pan: f32,
    gains: [f32; 2],
    ears: Option<[Ear; 2]>,
    /// Air takes some treble from what is far away.
    air: [f32; 2],
    air_speed: f32,
    pub depth: f32,
    /// Where most of them sit. The air between there and the listener is not heard, or the whole song would be duller.
    usual: f32,
    /// How much more treble is gone, from 0 to 1.
    pub dull: f32,
}

impl Spot {
    /// `depth` is how far away it is, and `usual` how far the others are.
    pub fn new(rate: f32, headphones: bool, depth: f32, usual: f32) -> Self {
        let size = ((rate * 0.0008) as usize + 8).next_power_of_two();
        let ear = || Ear { line: vec![0.0; size], at: 0, delay: 2.0, b: [1.0, 0.0], a: 0.0, x: 0.0, y: 0.0 };
        let mut s = Self { rate, pan: f32::NAN, gains: [1.0; 2], ears: headphones.then(|| [ear(), ear()]), air: [0.0; 2], air_speed: 1.0 - (-2.0 * PI * 4500.0 / rate).exp(), depth, usual, dull: 0.0 };
        s.turn(0.0);
        s
    }

    /// -1 is left, 1 is right.
    pub fn turn(&mut self, pan: f32) {
        if pan == self.pan {
            return;
        }
        self.pan = pan;
        if let Some([left, right]) = &mut self.ears {
            let azimuth = pan * 75.0 / 180.0 * PI;
            left.turn(FRAC_PI_2 + azimuth, self.rate);
            right.turn(FRAC_PI_2 - azimuth, self.rate);
        } else {
            let a = (pan + 1.0) * FRAC_PI_4;
            self.gains = [a.cos() * SQRT_2, a.sin() * SQRT_2];
        }
    }

    pub fn run(&mut self, mut x: [f32; 2]) -> [f32; 2] {
        for (x, air) in x.iter_mut().zip(&mut self.air) {
            *air = settle(*air + (*x - *air) * self.air_speed);
            *x = (*x - (*x - *air) * (0.45 * (self.depth - self.usual) + self.dull)) * (1.0 - 0.2 * self.depth);
        }
        match &mut self.ears {
            Some([left, right]) => [left.run(x[0]), right.run(x[1])],
            None => [x[0] * self.gains[0], x[1] * self.gains[1]],
        }
    }
}

/// Two loudspeakers in front of a head wearing headphones, for recordings that were mixed for them.
/// Each ear hears both, as it would in a room. What is in the middle would then sound hollow, since one of the two
/// comes a little later; so the difference between the ears is kept as it is, and most of that colour is not.
pub struct Head {
    /// For what both sides have in common, and for what differs.
    kernels: [Vec<f32>; 2],
    before: Vec<[f32; 2]>,
}

impl Head {
    /// Where the loudspeakers stand, in degrees to the side.
    const ANGLE: f32 = 30.0;

    pub fn new(rate: f64) -> Self {
        let n = ((rate * 0.02) as usize).next_power_of_two();
        let mut ears = Spot::new(rate as f32, true, 0.0, 0.0);
        ears.turn(-Self::ANGLE / 75.0);
        // The left one, heard by both ears: near and far.
        let mut both: Vec<(f64, f64)> = (0..n).map(|i| {
            let [near, far] = ears.run([if i == 0 { 1.0 } else { 0.0 }; 2]);
            (f64::from(near), f64::from(far))
        }).collect();
        fft(&mut both, false);
        let taps = ((rate * 0.003) as usize / 8 * 8).max(16);
        let mut parts = [vec![(0.0, 0.0); n], vec![(0.0, 0.0); n]];
        for k in 0..n {
            let (a, b) = (both[k], both[(n - k) % n]);
            let (near, far) = (((a.0 + b.0) / 2.0, (a.1 - b.1) / 2.0), ((a.1 + b.1) / 2.0, (b.0 - a.0) / 2.0));
            let (same, other) = ((near.0 + far.0, near.1 + far.1), (near.0 - far.0, near.1 - far.1));
            let power = (near.0.hypot(near.1).powi(2) + far.0.hypot(far.1).powi(2)).sqrt();
            // Half of the way to a middle without any colour. At the bottom that is nothing at all.
            let g = 2f64.powf(-0.25) / (same.0.hypot(same.1).max(1e-3) * power.max(1e-3)).sqrt();
            parts[0][k] = (same.0 * g, same.1 * g);
            parts[1][k] = (other.0 * g, other.1 * g);
        }
        let kernels = parts.map(|mut p| {
            fft(&mut p, true);
            // Newest last, and the middle in the middle.
            (0..taps).map(|i| {
                let at = (n + taps / 2 - 1 - i) % n;
                let window = 0.5 + 0.5 * (std::f64::consts::PI * (i as f64 - (taps / 2 - 1) as f64) / (taps / 2) as f64).cos().max(-1.0);
                (p[at].0 / n as f64 * window.sqrt()) as f32
            }).collect::<Vec<_>>()
        });
        Self { before: vec![[0.0; 2]; taps - 1], kernels }
    }

    /// Frames, and the least that anything is late.
    pub fn late(&self) -> usize {
        self.kernels[0].len() / 2
    }

    pub fn run(&mut self, x: &mut [[f32; 2]]) {
        self.before.extend(x.iter().map(|f| [(f[0] + f[1]) * 0.5, (f[0] - f[1]) * 0.5]));
        let taps = self.kernels[0].len();
        for (i, f) in x.iter_mut().enumerate() {
            let mut all = [[0.0f32; 8]; 2];
            let window = &self.before[i..][..taps];
            for ((x, m), s) in window.chunks_exact(8).zip(self.kernels[0].chunks_exact(8)).zip(self.kernels[1].chunks_exact(8)) {
                for j in 0..8 {
                    all[0][j] += x[j][0] * m[j];
                    all[1][j] += x[j][1] * s[j];
                }
            }
            let [mid, side] = all.map(|a| a.iter().sum::<f32>());
            *f = [mid + side, mid - side];
        }
        self.before.drain(..x.len());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn response(pan: f32, hz: f32) -> [f32; 2] {
        let mut s = Spot::new(48_000.0, true, 0.0, 0.0);
        s.turn(pan);
        let mut power = [0.0f32; 2];
        for i in 0..9600 {
            let y = s.run([(i as f32 * hz / 48_000.0 * 2.0 * PI).sin(); 2]);
            if i >= 4800 {
                power[0] += y[0] * y[0];
                power[1] += y[1] * y[1];
            }
        }
        power.map(|p| 10.0 * (p / 2400.0).log10())
    }

    /// Everybody was duller than the sample, those in front as well, and with the usual setting a whole song lost 1 to 2 dB of treble.
    #[test]
    fn who_is_near_is_brighter_and_all_together_are_as_bright_as_they_were() {
        let all = super::super::modern::DEPTHS.map(|d| d * 0.7);
        let usual = all.iter().sum::<f32>() / all.len() as f32;
        let gains = all.map(|depth| {
            let mut s = Spot::new(48_000.0, false, depth, usual);
            let loud = |hz: f32, s: &mut Spot| (0..4800).map(|i| s.run([(2.0 * PI * hz * i as f32 / 48_000.0).sin(); 2])[0]).skip(480).map(|v| v * v).sum::<f32>();
            10.0 * (loud(12_000.0, &mut s) / loud(200.0, &mut s)).log10()
        });
        let middle = gains.iter().sum::<f32>() / gains.len() as f32;
        println!("{gains:.1?}, in the middle {middle:.2} dB");
        assert!(middle.abs() < 0.15 && gains[0] > 0.3 && gains[6] < -0.3);
    }

    #[test]
    fn a_head_shadows_treble_but_not_bass() {
        let (bass, treble, middle) = (response(1.0, 80.0), response(1.0, 6000.0), response(0.0, 6000.0));
        assert!((bass[0] - bass[1]).abs() < 1.0, "{bass:?}");
        assert!(treble[1] - treble[0] > 8.0, "{treble:?}");
        assert!(middle.iter().all(|db| db.abs() < 0.3), "{middle:?}");
    }

    #[test]
    fn the_far_ear_hears_later() {
        let mut s = Spot::new(48_000.0, true, 0.0, 0.0);
        s.turn(1.0);
        let out: Vec<[f32; 2]> = (0..100).map(|i| s.run([if i == 0 { 1.0 } else { 0.0 }; 2])).collect();
        let peak = |side: usize| (0..100).max_by(|a, b| out[*a][side].abs().total_cmp(&out[*b][side].abs())).unwrap();
        // About 0.6 ms.
        assert!((22..34).contains(&(peak(0) - peak(1))), "{} {}", peak(0), peak(1));
    }
}
