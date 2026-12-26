//! `Original` for trackers that mix everything themselves: their sound at the rate of their sound card, brought
//! to ours without adding anything.
use super::dsp::{Care, kaiser_sinc};

const PHASES: usize = 512;

pub struct Finished {
    taps: usize,
    phases: usize,
    kernel: Vec<f32>,
    /// Frames in for each one out.
    step: f64,
    /// By so many frames may what comes in be early or late.
    slack: f64,
    waiting: [Vec<f32>; 2],
    /// So many are kept before what comes next.
    behind: usize,
    width: f32,
}

impl Finished {
    pub fn new(from: f64, to: f64, taps: usize, care: Care, width: f32) -> Self {
        let phases = PHASES * care.finer();
        let cutoff = (0.5 - 0.9 * care.slower() / taps as f64) * (to / from).min(1.0);
        let mut kernel = Vec::with_capacity((phases + 1) * taps);
        for p in 0..=phases {
            let row: Vec<f64> = (0..taps).map(|i| kaiser_sinc(i as f64 - (taps / 2 - 1) as f64 - p as f64 / phases as f64, (taps / 2) as f64, cutoff, care.beta())).collect();
            let sum: f64 = row.iter().sum();
            kernel.extend(row.iter().map(|v| (v / sum) as f32));
        }
        // As late as the filter needs to have heard what comes.
        let step = from / to;
        let behind = taps + 1 + step.ceil() as usize;
        Self { taps, phases, kernel, step, slack: 0.0, waiting: std::array::from_fn(|_| vec![0.0; behind]), behind, width }
    }

    /// The same for sound that comes in ticks which are not quite as long as those that go out.
    pub fn beside(from: f64, to: f64, taps: usize, care: Care, width: f32) -> Self {
        const SLACK: usize = 8;
        let f = Self::new(from, to, taps, care, width);
        let behind = f.behind + SLACK;
        Self { slack: SLACK as f64, waiting: std::array::from_fn(|_| vec![0.0; behind]), behind, ..f }
    }

    /// Takes a tick of the tracker, which begins `start` of a frame after the first of the `n` that this gives.
    pub fn run(&mut self, frames: &[[i16; 2]], start: f64, n: usize, mut each: impl FnMut(usize, [f32; 2])) {
        for f in frames {
            let [l, r] = f.map(|v| f32::from(v) / 32768.0);
            let (mid, side) = ((l + r) * 0.5, (l - r) * 0.5 * self.width);
            self.waiting[0].push(mid + side);
            self.waiting[1].push(mid - side);
        }
        // Silence, if it ever runs dry.
        let first = (1.0 + self.step.ceil() + self.slack - self.step * start).max(0.0);
        let needed = (first + self.step * n as f64) as usize + self.taps;
        self.waiting.iter_mut().for_each(|w| if w.len() < needed { w.resize(needed, 0.0) });
        for i in 0..n {
            let at = first + self.step * i as f64;
            let from = at as usize;
            let x = (at - from as f64) * self.phases as f64;
            let (p, f) = (x as usize, x.fract() as f32);
            let row = |p: usize| &self.kernel[p * self.taps..][..self.taps];
            let (a, b) = (row(p), row(p + 1));
            each(i, [0, 1].map(|side| crate::wide::between(&self.waiting[side][from..][..self.taps], a, b, f)));
        }
        let done = self.waiting[0].len() - self.behind;
        self.waiting.iter_mut().for_each(|w| { w.drain(..done); });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    #[test]
    fn the_rate_changes_and_nothing_else_does() {
        for to in [44_100.0, 48_000.0, 96_000.0] {
            let mut f = Finished::new(45_454.0, to, 128, Care::Usual, 1.0);
            let (mut out, mut fed) = (Vec::new(), 0);
            while out.len() < 20_000 {
                let frames: Vec<[i16; 2]> = (fed..fed + 909).map(|i| { let v = 16_000.0 * (TAU * 5_000.0 * i as f64 / 45_454.0).sin(); [v as i16, (v / 2.0) as i16] }).collect();
                fed += 909;
                let start = (fed - 909) as f64 * to / 45_454.0;
                let n = (fed as f64 * to / 45_454.0) as usize - start as usize;
                f.run(&frames, start.fract(), n, |_, v| out.push(v));
            }
            // It arrives a few frames late, and otherwise as it was.
            let late = 65.0 / 45_454.0;
            for (i, v) in out.iter().enumerate().skip(2000) {
                let right = 16_000.0 / 32_768.0 * (TAU * 5_000.0 * (i as f64 / to - late)).sin();
                assert!((f64::from(v[0]) - right).abs() < 2e-4, "{to} {i}: {} {right}", v[0]);
            }
        }
    }
}
