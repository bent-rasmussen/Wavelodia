//! Things that make a bare waveform sound like an object in the world.
use super::dsp::{Care, settle};
use std::f32::consts::TAU;

/// The wooden box of an instrument, as the notes it likes to ring at.
/// Tones that pass by a resonance swell and change colour, as on a real instrument.
pub struct Body {
    modes: Vec<Mode>,
}

/// In 64 bits. A deep tone changes so little from one sample to the next that 32 leave an error 100 dB down.
struct Mode {
    b: f64,
    a: [f64; 2],
    /// Which way it moves the air towards each ear.
    sides: [f64; 2],
    x: [f64; 2],
    y: [f64; 2],
}

/// Frequency, sharpness, strength and how far to the side; close to a guitar's.
const MODES: [(f64, f64, f64, f64); 14] = [
    (103.0, 9.0, 0.8, 0.0),
    (207.0, 14.0, 1.0, 0.0),
    (281.0, 16.0, 0.7, 0.3),
    (376.0, 18.0, 0.8, -0.4),
    (447.0, 20.0, 0.6, 0.5),
    (598.0, 20.0, 0.8, -0.5),
    (764.0, 22.0, 0.6, 0.6),
    (967.0, 22.0, 0.7, -0.6),
    (1240.0, 24.0, 0.6, 0.7),
    (1590.0, 24.0, 0.6, -0.7),
    (2030.0, 22.0, 0.6, 0.6),
    (2640.0, 20.0, 0.5, -0.6),
    (3420.0, 18.0, 0.5, 0.5),
    (4500.0, 16.0, 0.4, -0.5),
];

impl Body {
    pub fn new(rate: f32) -> Self {
        let modes = MODES.iter().enumerate().map(|(i, &(hz, q, strength, side))| {
            let w = std::f64::consts::TAU * hz / f64::from(rate);
            let alpha = w.sin() / (2.0 * q);
            // Neighbours pull in opposite directions, so there are valleys as well as peaks.
            let sign = if i % 2 == 0 { strength } else { -strength };
            Mode { b: alpha / (1.0 + alpha), a: [-2.0 * w.cos() / (1.0 + alpha), (1.0 - alpha) / (1.0 + alpha)], sides: [sign * (1.0 - side), sign * (1.0 + side)], x: [0.0; 2], y: [0.0; 2] }
        }).collect();
        Self { modes }
    }

    pub fn run(&mut self, x: f32) -> [f32; 2] {
        let x = f64::from(x);
        let mut out = [0.0; 2];
        for m in &mut self.modes {
            let y = m.b * (x - m.x[1]) - m.a[0] * m.y[0] - m.a[1] * m.y[1];
            m.x = [x, m.x[0]];
            m.y = [y, m.y[0]];
            out[0] += y * m.sides[0];
            out[1] += y * m.sides[1];
        }
        out.map(|v| v as f32)
    }
}

/// Spreads one signal over both sides. Left and right get opposite echoes too short to
/// hear as such, so together, in mono, nothing is left of them.
pub struct Wide {
    stages: [(Vec<f32>, usize); 3],
    low: f32,
    speed: f32,
}

impl Wide {
    pub fn new(rate: f32, voice: usize) -> Self {
        // As long at the highest rate as at the one below it, so that both have the same colour.
        let times = (rate / 400_000.0).ceil();
        let line = |ms: f32| (vec![0.0; (ms * (1.0 + 0.07 * voice as f32) * (rate / times) / 1000.0) as usize * times as usize], 0);
        Self { stages: [line(1.7), line(3.1), line(5.9)], low: 0.0, speed: 1.0 - (-TAU * 350.0 / rate).exp() }
    }

    pub fn run(&mut self, x: f32) -> f32 {
        self.low += (x - self.low) * self.speed;
        let mut x = x - self.low;
        for (line, at) in &mut self.stages {
            let old = line[*at];
            let v = x - 0.55 * old;
            line[*at] = v;
            *at = if *at + 1 == line.len() { 0 } else { *at + 1 };
            x = old + 0.55 * v;
        }
        x
    }
}

/// Deeper bass that never booms: soft notes are lifted most and loud ones hardly at all.
/// Overtones of the bass are added too, from which the ear makes up the note where a
/// small speaker or an earphone cannot reach it.
/// It moves in steps so small that it needs numbers with many digits.
pub struct Bass {
    amount: f64,
    full: f64,
    low: [f64; 2],
    tones: [f64; 4],
    speed: [f64; 2],
    level: f64,
    fall: f64,
    /// It looks so many times on the way from one frame to the next. Its measure of loudness has corners, which make
    /// overtones without end, and those that fold back lie 103 dB down with one look, and 115 with eight.
    looks: u8,
    last: f64,
}

impl Bass {
    /// `full` is the level of the loudest single voice.
    pub fn new(rate: f32, amount: f32, full: f32, care: Care) -> Self {
        let looks = match care {
            Care::Usual => 1,
            Care::Utmost => 8,
        };
        let rate = f64::from(rate) * f64::from(looks);
        let speed = |hz: f64| 1.0 - (-std::f64::consts::TAU * hz / rate).exp();
        Self { amount: f64::from(amount), full: f64::from(full), low: [0.0; 2], tones: [0.0; 4], speed: [speed(110.0), speed(90.0)], level: 0.0, fall: 1.0 - (-1.0 / (0.08 * rate)).exp(), looks, last: 0.0 }
    }

    pub fn run(&mut self, x: &mut [[f32; 2]]) {
        if self.amount == 0.0 {
            return;
        }
        for f in x {
            let mid = f64::from(f[0] + f[1]) * 0.5;
            // The bass is so far below the rate that a straight line does, and so does the mean of what comes out.
            let way = (mid - self.last) / f64::from(self.looks);
            let sum: f64 = (1..=self.looks).map(|k| self.look(mid - way * f64::from(self.looks - k))).sum();
            let y = (sum / f64::from(self.looks)) as f32;
            self.last = mid;
            *f = [f[0] + y, f[1] + y];
        }
    }

    fn look(&mut self, mut v: f64) -> f64 {
        let [low, high] = self.speed;
        for l in &mut self.low {
            *l = settle(*l + (v - *l) * low);
            v = *l;
        }
        self.level = settle(v.abs().max(self.level - self.level * self.fall));
        let loud = self.level / (self.full * 0.5);
        let lift = 1.7 * v / (1.0 + loud * loud);
        // Chebyshev: a sine of full height turns into exactly its octave and twelfth.
        let p = v / (self.level + self.full * 0.003);
        let mut t = (0.6 * (2.0 * p * p - 1.0) + 0.45 * (4.0 * p * p * p - 3.0 * p)) * self.level;
        // Without the thump and the note itself, and without anything harsh.
        for m in &mut self.tones[..2] {
            *m = settle(*m + (t - *m) * high);
            t -= *m;
        }
        for m in &mut self.tones[2..] {
            *m = settle(*m + (t - *m) * high * 5.0);
            t = *m;
        }
        (lift + t) * self.amount
    }
}

/// Tells the beginning of a sound from the rest of it.
#[derive(Default)]
pub struct Attack {
    fast: f64,
    slow: f64,
}

/// How quickly its two measures rise and fall, for a sample rate.
#[derive(Clone, Copy)]
pub struct Pace([f64; 3]);

impl Pace {
    pub fn new(rate: f32) -> Self {
        Self([0.0008, 0.018, 0.07].map(|s| 1.0 - (-1.0 / (s * f64::from(rate))).exp()))
    }
}

impl Attack {
    /// 0 for what goes on, up to 1 at a sharp beginning.
    pub fn run(&mut self, x: f32, pace: &Pace) -> f32 {
        let a = f64::from(x.abs());
        let [up, slow_up, down] = pace.0;
        self.fast += (a - self.fast) * if a > self.fast { up } else { down };
        self.slow += (a - self.slow) * if a > self.slow { slow_up } else { down };
        ((self.fast - self.slow) / (self.slow + 0.03) * 0.5).clamp(0.0, 1.0) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_body_adds_no_noise() {
        let off = crate::engine::dsp::tests::rounding(48_000.0, |x| {
            let mut b = Body::new(48_000.0);
            x.iter().map(|&x| b.run(x)[0]).collect()
        });
        assert!(off < -135.0, "{off}");
    }

    #[test]
    fn a_body_rings_and_stops() {
        let mut b = Body::new(48_000.0);
        let mut part = |x: f32| (0..9600).map(|i| b.run(if i == 0 { x } else { 0.0 })[0].powi(2)).sum::<f32>();
        let (first, second) = (part(1.0), part(0.0));
        assert!(first > 1e-4 && second < first * 1e-3, "{first} {second}");
        // Never louder than a few dB, whatever is played.
        for hz in (50..6000).step_by(7) {
            let mut b = Body::new(48_000.0);
            let y = (0..9600).map(|i| b.run((TAU * hz as f32 * i as f32 / 48_000.0).sin())).fold(0.0f32, |m, y| m.max(y[0].abs()).max(y[1].abs()));
            assert!(y < 1.8, "{hz} Hz: {y}");
        }
    }

    #[test]
    fn soft_bass_is_lifted_most_and_treble_not_at_all() {
        let lift = |hz: f32, level: f32, care| {
            let mut x: Vec<[f32; 2]> = (0..48_000).map(|i| [level * (TAU * hz * i as f32 / 48_000.0).sin(); 2]).collect();
            let power = |x: &[[f32; 2]]| x[24_000..].iter().map(|f| f[0] * f[0]).sum::<f32>();
            let before = power(&x);
            Bass::new(48_000.0, 1.0, 0.4, care).run(&mut x);
            10.0 * (power(&x) / before).log10()
        };
        let all = [Care::Usual, Care::Utmost].map(|care| [lift(45.0, 0.03, care), lift(45.0, 0.4, care), lift(2000.0, 0.2, care)]);
        let [soft, loud, high] = all[0];
        assert!((4.0..9.0).contains(&soft) && loud < soft - 2.0 && loud > 0.0 && high.abs() < 0.2, "{soft} {loud} {high}");
        // More trouble does not make it another sound.
        assert!(all[0].iter().zip(all[1]).all(|(a, b)| (a - b).abs() < 0.05), "{all:?}");
    }

    #[test]
    fn widening_keeps_the_level() {
        let mut w = Wide::new(96_000.0, 3);
        let (mut a, mut b) = (0.0, 0.0);
        for i in 0..96_000 {
            let x = (TAU * 2300.0 * i as f32 / 96_000.0).sin();
            a += x * x;
            b += w.run(x).powi(2);
        }
        assert!((b / a - 1.0).abs() < 0.1, "{}", b / a);
    }

    #[test]
    fn attacks_are_found() {
        let (mut a, pace) = (Attack::default(), Pace::new(96_000.0));
        let y: Vec<f32> = (0..48_000).map(|i| a.run((TAU * 440.0 * i as f32 / 96_000.0).sin(), &pace)).collect();
        assert!(y[..600].iter().any(|v| *v > 0.9));
        assert!(y[24_000..].iter().all(|v| *v < 0.12), "{:?}", y[24_000..].iter().fold(0.0f32, |m, v| m.max(*v)));
    }
}
