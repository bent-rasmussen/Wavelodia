//! A room: early echoes, then a dense tail that loses its treble first.
use super::dsp::settle;
use std::f64::consts::TAU;

struct Delay {
    line: Vec<f32>,
    at: usize,
}

impl Delay {
    fn new(n: usize) -> Self {
        Self { line: vec![0.0; n.max(4)], at: 0 }
    }

    fn push(&mut self, x: f32) {
        self.line[self.at] = x;
        self.at = if self.at + 1 == self.line.len() { 0 } else { self.at + 1 };
    }

    /// The sample pushed `back` steps ago, 1 being the latest.
    fn get(&self, back: usize) -> f32 {
        // A division for each of the hundred that are read for one point would take longer than all the rest.
        self.line[if self.at >= back { self.at - back } else { self.at + self.line.len() - back }]
    }

    /// The same between samples, along a cubic so that no treble is lost.
    fn between(&self, back: f64) -> f32 {
        let i = back as usize;
        let f = (back - i as f64) as f32;
        let [a, b, c, d] = [self.get(i - 1), self.get(i), self.get(i + 1), self.get(i + 2)];
        b + 0.5 * f * (c - a + f * (2.0 * a - 5.0 * b + 4.0 * c - d + f * (3.0 * (b - c) + d - a)))
    }
}

/// Smears a click into a burst without colouring it.
struct Smear(Delay, usize);

impl Smear {
    fn run(&mut self, x: f32) -> f32 {
        const G: f32 = 0.62;
        let old = self.0.get(self.1);
        let v = x - G * old;
        self.0.push(settle(v));
        old + G * v
    }
}

/// Where to read is counted in 64 bits. With 32, thousands of samples back, it goes in steps that make a faint noise.
struct Line {
    delay: Delay,
    len: f64,
    phase: f64,
    speed: f64,
    /// Loss per round trip for bass, middle and treble.
    gains: [f64; 3],
    low: f64,
    high: f64,
}

const LINES: usize = 16;
const BRIDGE: f32 = 0.3;

pub struct Reverb {
    cut: [f64; 2],
    cut_speed: f64,
    early: [Delay; 2],
    /// The same for what has no place of its own, where voices have.
    rest: [Delay; 2],
    rest_cut: [[f64; 2]; 2],
    taps: [[(usize, f32); 6]; 2],
    wait: usize,
    /// Walls are not mirrors: each early echo comes back as a short burst.
    rough: [Vec<Smear>; 2],
    smears: [Vec<Smear>; 2],
    lines: Vec<Line>,
    split: [f64; 2],
    depth: f64,
}

impl Reverb {
    /// `seconds` is how long the middle takes to fall by 60 dB.
    pub fn new(rate: f32, seconds: f32) -> Self {
        const MS: [f64; LINES] = [29.7, 32.3, 34.9, 37.9, 40.1, 43.3, 46.1, 48.7, 52.3, 55.7, 58.9, 62.3, 66.1, 70.1, 74.3, 79.7];
        let samples = |ms: f32| (ms * rate / 1000.0) as usize;
        let one_pole = |hz: f64| 1.0 - (-TAU * hz / f64::from(rate)).exp();
        let taps = [[(7.1, 0.7), (12.7, -0.55), (19.3, 0.5), (27.9, -0.4), (38.3, 0.3), (51.7, 0.22)], [(8.9, 0.68), (14.3, 0.55), (21.7, -0.48), (30.1, 0.38), (41.9, -0.3), (54.1, 0.2)]];
        let smear = |ms: &[f32]| ms.iter().map(|&ms| Smear(Delay::new(samples(ms) + 1), samples(ms))).collect();
        Self {
            cut: [0.0; 2],
            cut_speed: one_pole(180.0),
            early: std::array::from_fn(|_| Delay::new(samples(60.0))),
            rest: std::array::from_fn(|_| Delay::new(samples(60.0))),
            rest_cut: [[0.0; 2]; 2],
            taps: taps.map(|side| side.map(|(ms, g)| (samples(ms), g))),
            wait: samples(16.0),
            rough: [smear(&[0.83, 1.37, 2.29, 3.61]), smear(&[0.97, 1.49, 2.11, 3.83])],
            smears: [smear(&[4.7, 7.3, 11.9, 17.3]), smear(&[5.3, 6.7, 12.7, 16.1])],
            lines: MS.iter().enumerate().map(|(i, &ms)| Line {
                delay: Delay::new(samples(ms as f32 + 2.0) + 8),
                len: ms * f64::from(rate) / 1000.0,
                phase: i as f64 / LINES as f64,
                // Each breathes at its own pace, so no resonance can settle.
                speed: (0.31 + 0.067 * i as f64) / f64::from(rate),
                gains: [1.15, 1.0, 0.38].map(|t| 10f64.powf(-3.0 * ms / 1000.0 / (f64::from(seconds) * t))),
                low: 0.0,
                high: 0.0,
            }).collect(),
            split: [one_pole(280.0), one_pole(4800.0)],
            depth: 0.00016 * f64::from(rate),
        }
    }

    /// Puts it where it would be after so many frames, so that it breathes the same wherever one begins.
    pub fn begin(&mut self, frame: u64) {
        for (i, l) in self.lines.iter_mut().enumerate() {
            l.phase = (i as f64 / LINES as f64 + l.speed * frame as f64).fract();
        }
    }

    pub fn run(&mut self, input: [f32; 2]) -> [f32; 2] {
        self.run_placed(input, None)
    }

    /// Voices that have first echoes of their own bring them along, after the part of the input that has none.
    pub fn run_placed(&mut self, input: [f32; 2], placed: Option<[[f32; 2]; 2]>) -> [f32; 2] {
        let mut out = [0.0; 2];
        let mut feed = [0.0; 2];
        for side in 0..2 {
            let x = f64::from(input[side]);
            self.cut[side] = settle(self.cut[side] + (x - self.cut[side]) * self.cut_speed);
            self.early[side].push((x - self.cut[side]) as f32);
        }
        if let Some(parts) = placed {
            for side in 0..2 {
                let [rest, own] = [0, 1].map(|k| {
                    let (x, cut) = (f64::from(parts[k][side]), &mut self.rest_cut[k][side]);
                    *cut = settle(*cut + (x - *cut) * self.cut_speed);
                    (x - *cut) as f32
                });
                self.rest[side].push(rest);
                out[side] = own;
            }
        }
        let shared = if placed.is_some() { &self.rest } else { &self.early };
        for side in 0..2 {
            for (k, &(back, g)) in self.taps[side].iter().enumerate() {
                // Every third echo has crossed the room.
                out[side] += shared[if k % 3 == 2 { 1 - side } else { side }].get(back) * g * 0.5;
            }
            for s in &mut self.rough[side] {
                out[side] = s.run(out[side]);
            }
            feed[side] = self.early[side].get(self.wait);
            for s in &mut self.smears[side] {
                feed[side] = s.run(feed[side]);
            }
            // Fills the time until the tail has gathered.
            out[side] += feed[side] * BRIDGE;
        }
        let mut v = [0.0f32; LINES];
        for (v, l) in v.iter_mut().zip(&mut self.lines) {
            l.phase = (l.phase + l.speed).fract();
            // A parabola is close enough to a sine here.
            let p = l.phase * 2.0 - 1.0;
            let wave = 4.0 * p * (1.0 - p.abs());
            let x = f64::from(l.delay.between(l.len + wave * self.depth));
            l.low = settle(l.low + (x - l.low) * self.split[0]);
            l.high = settle(l.high + (x - l.high) * self.split[1]);
            *v = (l.low * l.gains[0] + (l.high - l.low) * l.gains[1] + (x - l.high) * l.gains[2]) as f32;
        }
        for (i, v) in v.iter().enumerate() {
            out[i % 2] += if i / 2 % 2 == 0 { *v } else { -*v } * 0.36;
        }
        // Hadamard: every line feeds every other, and no energy appears or vanishes.
        let mut step = 1;
        while step < LINES {
            for i in 0..LINES {
                if i & step == 0 {
                    (v[i], v[i + step]) = (v[i] + v[i + step], v[i] - v[i + step]);
                }
            }
            step *= 2;
        }
        for (i, l) in self.lines.iter_mut().enumerate() {
            l.delay.push(settle(v[i] * 0.25 + feed[i % 2] * 0.5));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_breathes_the_same_wherever_one_begins() {
        let (mut all, mut late) = (Reverb::new(48_000.0, 1.0), Reverb::new(48_000.0, 1.0));
        const FRAMES: u32 = 480_000;
        (0..FRAMES).for_each(|_| _ = all.run([0.0; 2]));
        late.begin(FRAMES.into());
        for (a, b) in all.lines.iter().zip(&late.lines) {
            // Counted in 32 bits, it had gone up to half a percent wrong.
            let off = (a.phase - b.phase).abs();
            assert!(off.min(1.0 - off) < 1e-8, "{} {}", a.phase, b.phase);
        }
    }

    #[test]
    fn dies_away_at_the_right_pace() {
        let mut r = Reverb::new(48_000.0, 1.2);
        r.run([1.0, 0.6]);
        let mut second = || (0..24_000).map(|_| r.run([0.0; 2])[0].powi(2)).sum::<f32>();
        let parts: Vec<f32> = (0..6).map(|_| second()).collect();
        assert!(parts[0] > 0.0);
        // Half a second in, half a second is worth 25 dB at the middle; bass takes longer.
        let fall = 10.0 * (parts[1] / parts[2]).log10();
        assert!((18.0..30.0).contains(&fall), "{fall}");
        assert!(parts[5] < parts[0] * 1e-8);
    }

    /// A good room is like fading noise: no frequency rings on (Dal Santo and others, 2025, on
    /// colouration in such networks) and the echoes are too close to be told apart (Abel and Huang).
    #[test]
    fn the_tail_is_as_smooth_as_noise() {
        const N: usize = 32_768;
        let mut r = Reverb::new(48_000.0, 1.2);
        let x: Vec<f32> = (0..60_000).map(|i| r.run([f32::from(u8::from(i == 0)); 2])[0]).collect();
        let colour = |x: &[f32]| {
            let mut a: Vec<(f64, f64)> = x[..N].iter().enumerate().map(|(i, v)| (f64::from(*v) * (std::f64::consts::PI * i as f64 / N as f64).sin().powi(2), 0.0)).collect();
            super::super::dsp::fft(&mut a, false);
            let p: Vec<f64> = a[..N / 2].iter().map(|v| v.0 * v.0 + v.1 * v.1 + 1e-30).collect();
            // 500 to 4000 Hz, each against its neighbourhood of 75 Hz either way.
            let d: Vec<f64> = (341..2730).map(|k| 10.0 * (p[k] / (p[k - 50..=k + 50].iter().sum::<f64>() / 101.0)).log10()).collect();
            let mean = d.iter().sum::<f64>() / d.len() as f64;
            ((d.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / d.len() as f64).sqrt(), d.iter().copied().fold(f64::MIN, f64::max))
        };
        let mut seed = 1u32;
        let noise: Vec<f32> = (0..N).map(|i| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed as f32 / u32::MAX as f32 - 0.5) * 10f32.powf(-3.0 * i as f32 / 48_000.0 / 1.2)
        }).collect();
        let (ours, ideal) = (colour(&x[4800..]), colour(&noise));
        println!("spread and highest peak in dB: tail {ours:.1?}, noise {ideal:.1?}");
        // Part of the echoes beyond one deviation, against the 31.7 % of noise.
        let density = |at: usize| {
            let w = &x[at..at + 960];
            let dev = (w.iter().map(|v| v * v).sum::<f32>() / 960.0).sqrt();
            w.iter().filter(|v| v.abs() > dev).count() as f32 / 960.0 / 0.317
        };
        let dense: Vec<f32> = [1200, 2400, 3600, 4800, 7200, 9600].iter().map(|&at| density(at)).collect();
        println!("echo density at 25, 50, 75, 100, 150, 200 ms: {dense:.2?}");
        assert!(ours.0 < ideal.0 + 0.8 && ours.1 < ideal.1 + 3.0);
        assert!(dense[0] > 0.7 && dense[1] > 0.55 && dense[2] > 0.7 && dense[4] > 0.85);
    }
}
