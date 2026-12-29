//! How loud a song is, as EBU R 128 and ITU-R BS.1770 measure it: "integrated loudness" of two channels, in LUFS.
//!
//! Power is taken after a filter that hears as an ear does, in blocks of 0.4 seconds, one every 0.1 seconds. Those below -70 LUFS are
//! silence and do not count, and neither do those more than 10 below the average of the others.
use std::f64::consts::PI;

const BLOCK: usize = 4;
const HOP: f64 = 0.1;
const SILENCE: f64 = -70.0;
const SOFT: f64 = -10.0;

/// The two filters of BS.1770. It tells their numbers for 48 kHz only, and these are the same filters at any rate.
pub(super) fn ear(rate: f64) -> [[f64; 5]; 2] {
    let shelf = {
        let (k, q, vh) = ((PI * 1681.974450955533 / rate).tan(), 0.7071752369554196, 10f64.powf(3.999843853973347 / 20.0));
        let (vb, a0) = (vh.powf(0.4996667741545416), 1.0 + k / q + k * k);
        [(vh + vb * k / q + k * k) / a0, 2.0 * (k * k - vh) / a0, (vh - vb * k / q + k * k) / a0, 2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0]
    };
    let (k, q) = ((PI * 38.13547087602444 / rate).tan(), 0.5003270373238773);
    let a0 = 1.0 + k / q + k * k;
    [shelf, [1.0, -2.0, 1.0, 2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0]]
}

pub(super) fn lufs(power: f64) -> f64 {
    -0.691 + 10.0 * (power + 1e-20).log10()
}

/// Hears a song piece by piece, however it is cut.
pub struct Meter {
    rate: f64,
    ear: [[f64; 5]; 2],
    held: [[[f64; 2]; 2]; 2],
    frame: usize,
    /// Power so far in the tenth of a second we are in, and the average of each before it.
    now: (f64, usize),
    tenths: Vec<f64>,
}

impl Meter {
    pub fn new(rate: f64) -> Self {
        Self { rate, ear: ear(rate), held: Default::default(), frame: 0, now: (0.0, 0), tenths: Vec::new() }
    }

    pub fn hear(&mut self, x: &[[f32; 2]]) {
        let mut end = self.end();
        for f in x {
            for (v, held) in f.iter().zip(&mut self.held) {
                let mut v = f64::from(*v);
                for (c, z) in self.ear.iter().zip(held) {
                    let y = c[0] * v + z[0];
                    *z = [c[1] * v - c[3] * y + z[1], c[2] * v - c[4] * y];
                    v = y;
                }
                self.now.0 += v * v;
            }
            (self.now.1, self.frame) = (self.now.1 + 1, self.frame + 1);
            if self.frame >= end {
                self.tenths.push(self.now.0 / self.now.1 as f64);
                self.now = (0.0, 0);
                end = self.end();
            }
        }
        // The smallest numbers there are make the processor slow.
        self.held.iter_mut().flatten().flatten().for_each(|v| *v = super::dsp::settle(*v));
    }

    /// Where the tenth of a second that we are in ends.
    fn end(&self) -> usize {
        ((self.tenths.len() + 1) as f64 * HOP * self.rate).round() as usize
    }

    /// None if there is nothing but silence, or less than one whole block.
    pub fn loudness(&self) -> Option<f64> {
        let blocks: Vec<f64> = self.tenths.windows(BLOCK).map(|w| w.iter().sum::<f64>() / BLOCK as f64).collect();
        let above = |least: f64| {
            let (sum, n) = blocks.iter().filter(|p| lufs(**p) > least).fold((0.0, 0), |(s, n), p| (s + p, n + 1));
            (n > 0).then(|| lufs(sum / f64::from(n)))
        };
        // The second gate hangs on what passes the first, and what is counted has to pass both.
        above(SILENCE).and_then(|all| above((all + SOFT).max(SILENCE)))
    }
}

#[cfg(test)]
mod tests {
    use super::super::master::true_peak;
    use super::*;
    use std::f64::consts::TAU;

    /// Tones of 1 kHz one after the other, each so many seconds and so many dB below full, in both channels.
    fn tones(rate: f64, parts: &[(f64, f64)]) -> Vec<[f32; 2]> {
        let long = parts.iter().map(|(s, db)| (vec![10f64.powf(db / 20.0); (s * rate).round() as usize]).into_iter());
        long.flatten().enumerate().map(|(i, a)| [(a * (TAU * 1000.0 * i as f64 / rate).sin()) as f32; 2]).collect()
    }

    fn measured(rate: f64, x: &[[f32; 2]]) -> Option<f64> {
        let mut m = Meter::new(rate);
        // However it is cut.
        x.chunks(977).for_each(|c| m.hear(c));
        m.loudness()
    }

    /// The signals 1 to 5 of EBU Tech 3341 (November 2023) and its tolerance. 6 has five channels, 7 and 8 are recordings of others,
    /// and 9 to 14 are for meters that move.
    #[test]
    fn it_measures_as_the_ebu_wants() {
        let cases: [(&[(f64, f64)], f64); 5] = [
            (&[(20.0, -23.0)], -23.0),
            (&[(20.0, -33.0)], -33.0),
            (&[(10.0, -36.0), (60.0, -23.0), (10.0, -36.0)], -23.0),
            (&[(10.0, -72.0), (10.0, -36.0), (60.0, -23.0), (10.0, -36.0), (10.0, -72.0)], -23.0),
            (&[(20.0, -26.0), (20.1, -20.0), (20.0, -26.0)], -23.0),
        ];
        for rate in [44_100.0, 48_000.0, 96_000.0, 11_025.0] {
            for (i, (parts, right)) in cases.iter().enumerate() {
                let l = measured(rate, &tones(rate, parts)).unwrap();
                println!("signal {} at {rate}: {l:.3}", i + 1);
                assert!((l - right).abs() <= 0.1, "signal {} at {rate}: {l}", i + 1);
            }
        }
    }

    /// What BS.1770 itself says: its numbers for 48 kHz, and that a full tone of 997 Hz in one channel is at -3.01.
    #[test]
    fn the_filters_are_those_of_the_standard() {
        let right = [[1.53512485958697, -2.69169618940638, 1.19839281085285, -1.69065929318241, 0.73248077421585], [1.0, -2.0, 1.0, -1.99004745483398, 0.99007225036621]];
        for (a, b) in ear(48_000.0).iter().flatten().zip(right.iter().flatten()) {
            assert!((a - b).abs() < 1e-6, "{a} {b}");
        }
        let x: Vec<[f32; 2]> = (0..480_000).map(|i| [(TAU * 997.0 * f64::from(i) / 48_000.0).sin() as f32, 0.0]).collect();
        assert!((measured(48_000.0, &x).unwrap() + 3.01).abs() < 0.02);
    }

    #[test]
    fn silence_and_very_short_songs_have_no_loudness() {
        for x in [vec![], vec![[0.0; 2]; 480_000], tones(48_000.0, &[(0.39, -3.0)]), tones(48_000.0, &[(5.0, -80.0)])] {
            assert_eq!(measured(48_000.0, &x), None);
        }
        // Silence around it changes nothing, and what does not fill a block at the end is left out.
        let plain = measured(48_000.0, &tones(48_000.0, &[(9.0, -20.0)])).unwrap();
        let x = tones(48_000.0, &[(30.0, -200.0), (9.0, -20.0), (30.0, -200.0)]);
        assert!((measured(48_000.0, &x).unwrap() - plain).abs() < 0.2);
        let bad = [[f32::MAX; 2], [f32::MIN_POSITIVE; 2]].repeat(48_000);
        measured(48_000.0, &bad);
    }

    /// The signals 15 to 23 of EBU Tech 3341: the peak between the points, 0.2 dB too high or 0.4 too low at most.
    #[test]
    fn the_true_peak_is_as_the_ebu_wants() {
        const RATE: usize = 48_000;
        let fade = |i: usize, n: usize, long: f64| ((i.min(n - 1 - i) as f64 + 0.5) / long).min(1.0);
        let check = |name: &str, x: Vec<f64>, right: f64| {
            let x: Vec<[f32; 2]> = x.into_iter().map(|v| [v as f32; 2]).collect();
            let off = 20.0 * f64::from(true_peak(&x)).log10() - right;
            println!("signal {name}: {off:+.2} dB off");
            assert!((-0.4..=0.2).contains(&off), "signal {name}: {off}");
        };
        for (name, part, turn, loud, right) in [("15", 4.0, 0.0, 0.5, -6.0), ("16", 4.0, 45.0, 0.5, -6.0), ("17", 6.0, 60.0, 0.5, -6.0), ("18", 8.0, 67.5, 0.5, -6.0), ("19", 4.0, 45.0, 1.41, 3.0)] {
            let n = RATE / 5;
            check(name, (0..n).map(|i| loud * fade(i, n, 480.0) * (TAU * i as f64 / part + f64::to_radians(turn)).sin()).collect(), right);
        }
        // One turn of a higher and stronger tone within another, made four times as fine and then thinned out.
        let n = 4 * RATE / 10;
        let begins = (n / 2 / 24) * 24;
        let fine: Vec<f64> = (0..n).map(|i| {
            let tone = |part: f64, i: usize| (TAU * i as f64 / (4.0 * part)).sin();
            let v = if i < begins { 0.5 * tone(6.0, i) } else if i < begins + 16 { tone(4.0, i - begins) } else { 0.5 * tone(6.0, i - begins - 16) };
            v * fade(i, n, 1920.0)
        }).collect();
        const HALF: isize = 256;
        let low: Vec<f64> = (-HALF..=HALF).map(|i| {
            let (x, w) = (i as f64 / 4.0, 0.5 + 0.5 * (PI * i as f64 / (HALF + 1) as f64).cos());
            0.25 * w * if i == 0 { 1.0 } else { (PI * x).sin() / (PI * x) }
        }).collect();
        for offset in 0..4 {
            let x = (0..n / 4).map(|i| low.iter().enumerate().map(|(k, w)| w * (4 * i + offset + k).checked_sub(HALF as usize).and_then(|j| fine.get(j)).unwrap_or(&0.0)).sum()).collect();
            check(&(20 + offset).to_string(), x, 0.0);
        }
    }
}
