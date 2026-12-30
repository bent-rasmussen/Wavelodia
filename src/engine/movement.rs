//! Life in long notes. A redrawn waveform is the same in every turn, hundreds of times a second, as no instrument is.
//!
//! Faint echoes that come a few thousandths of a second late lift some of the harmonics and lower others. How strong
//! each one is wanders slowly, and so does the colour of the note. The echoes stay where they are, which leaves the
//! pitch alone, and the note as a whole is kept as loud as it was. Only notes that stand still are touched: where the
//! song itself does something to pitch or colour, it is left to it. Most composers did, for the same reason.
use super::dsp::smoothstep;
use super::past::{PIECE, Past};
use std::f64::consts::TAU;

/// When the echoes come, in seconds. Neighbouring harmonics of a low note should not go up and down together.
const LATE: [f64; 6] = [0.0007, 0.0016, 0.0029, 0.0047, 0.0071, 0.0103];
/// How strong they are together, on average.
const DEEP: f64 = 0.18;
/// Seconds that a note has stood still when it begins to move, and when it moves as much as it will.
pub const PATIENCE: [f32; 2] = [0.25, 1.0];
/// Seconds over which loudness is evened out.
const EVEN: f64 = 0.05;
/// A loop that comes round fewer times a second than this has movement of its own.
pub const SLOWEST: f64 = 4.0;

pub struct Movement {
    rate: f64,
    voice: usize,
    line: Past,
    /// The same for what the right side lacks, once there is something.
    beside: Option<Past>,
    late: [usize; LATE.len()],
    /// Strength of each echo at the beginning of the tick, and what it changes by in each sample.
    echoes: [[f64; 2]; LATE.len()],
    /// How far the note is on its way from standing still to moving, in the same way, and where that ends.
    amount: [f64; 3],
    /// Seconds that the note has stood still.
    still: f64,
    /// Power without the echoes and with them.
    power: [f64; 2],
    pace: f64,
}

/// How strong an echo of a voice is at this time.
fn strength(voice: usize, echo: usize, time: f64) -> f64 {
    // Never two at the same pace.
    let own = |k: usize| ((voice * LATE.len() + echo) as f64 * 2.0 + k as f64).mul_add(0.618_033_988_749_895, 0.3).fract();
    let wave = |k: usize, slow: f64, more: f64| (TAU * (time * (slow + more * own(k)) + 7.0 * own(1 - k))).sin();
    DEEP / (LATE.len() as f64).sqrt() * (wave(0, 0.07, 0.13) + wave(1, 0.17, 0.21))
}

impl Movement {
    pub fn new(rate: f64, voice: usize) -> Self {
        let late = LATE.map(|s| (s * rate).round() as usize);
        Self { rate, voice, line: Past::new(late[LATE.len() - 1]), beside: None, late, echoes: [[0.0; 2]; LATE.len()], amount: [0.0; 3], still: 0.0, power: [1e-9; 2], pace: 1.0 / (EVEN * rate) }
    }

    /// Before a tick of `n` samples. If the note does not stand still, it gets back to what it was in `quick` samples.
    pub fn tick(&mut self, still: bool, time: f64, n: usize, quick: f32) {
        self.still = if still { self.still + n as f64 / self.rate } else { 0.0 };
        let to = f64::from(smoothstep(PATIENCE[0], PATIENCE[1], self.still as f32));
        let len = if still { n as f64 } else { f64::from(quick) };
        self.amount = if n == 0 { [to, 0.0, to] } else { [self.amount[0], (to - self.amount[0]) / len.max(1.0), to] };
        for (e, echo) in self.echoes.iter_mut().enumerate() {
            let [from, to] = [0.0, n as f64 / self.rate].map(|t| strength(self.voice, e, time + t));
            *echo = [from, (to - from) / n.max(1) as f64];
        }
    }

    /// Time passes unheard.
    pub fn pass(&mut self, seconds: f64) {
        if self.still > 0.0 {
            self.still += seconds;
        }
    }

    /// The next points, as many as a `Past` takes, and the same done to what the right side lacks, if it has another. The left
    /// one tells how loud.
    pub fn run(&mut self, x: &mut [f32], mut lacks: Option<&mut [f32]>) {
        let n = x.len();
        self.line.hear(x);
        if lacks.is_some() {
            self.beside.get_or_insert_with(|| Past::new(self.late[LATE.len() - 1]));
        }
        if let Some(b) = &mut self.beside {
            b.hear(lacks.as_deref().unwrap_or(&[0.0; PIECE][..n]));
        }
        let left = self.late.map(|late| self.line.before(n, late));
        let right = self.beside.as_ref().filter(|_| lacks.is_some()).map(|b| self.late.map(|late| b.before(n, late)));
        for i in 0..n {
            // What goes up or down by next to nothing in each sample has to be counted in 64 bits.
            let plain = f64::from(x[i]);
            let (mut y, mut d) = (plain, 0.0);
            for (echo, left) in self.echoes.iter().zip(&left) {
                y += echo[0] * f64::from(left[i]);
            }
            if let (Some(right), Some(l)) = (&right, &lacks) {
                d = self.echoes.iter().zip(right).fold(f64::from(l[i]), |d, (echo, right)| d + echo[0] * f64::from(right[i]));
            }
            self.echoes.iter_mut().for_each(|echo| echo[0] += echo[1]);
            for (p, v) in self.power.iter_mut().zip([plain, y]) {
                *p += (v * v + 1e-9 - *p) * self.pace;
            }
            let [now, more, to] = &mut self.amount;
            *now = if (*to - *now).abs() <= more.abs() { *to } else { *now + *more };
            if *now == 0.0 {
                continue;
            }
            let even = (self.power[0] / self.power[1]).sqrt().clamp(0.5, 2.0);
            let moved = |x: f64, y: f64| (x + (y * even - x) * *now) as f32;
            x[i] = moved(plain, y);
            if let Some(l) = &mut lacks {
                l[i] = moved(f64::from(l[i]), d);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::dsp::spectrum;
    use super::*;

    const RATE: f64 = 48_000.0;

    /// Plays a tone with so many harmonics for so many seconds, in ticks as a song has them.
    fn play(hz: f64, harmonics: usize, seconds: f64, still: impl Fn(usize) -> bool) -> [Vec<f32>; 2] {
        let mut m = Movement::new(RATE, 1);
        let tick = 960;
        let x: Vec<f32> = (0..(seconds * RATE) as usize).map(|i| (1..=harmonics).map(|k| (TAU * hz * k as f64 * i as f64 / RATE + k as f64).sin() / k as f64).sum::<f64>() as f32 * 0.3).collect();
        let y = x.chunks(tick).enumerate().flat_map(|(t, x)| {
            m.tick(still(t), (t * tick) as f64 / RATE, x.len(), 72.0);
            let mut x = x.to_vec();
            x.chunks_mut(PIECE).for_each(|x| m.run(x, None));
            x
        }).collect();
        [x, y]
    }

    /// Level of the first harmonics in dB, once for every 8192 samples.
    fn levels(x: &[f32], hz: f64, harmonics: usize) -> Vec<Vec<f64>> {
        x.chunks_exact(8192).map(|x| {
            let x: Vec<f64> = x.iter().enumerate().map(|(i, &v)| f64::from(v) * (std::f64::consts::PI * i as f64 / 8192.0).sin().powi(2)).collect();
            let s = spectrum(&x);
            (1..=harmonics).map(|k| {
                let at = (hz * k as f64 * 8192.0 / RATE).round() as usize;
                10.0 * s[at - 2..=at + 2].iter().map(|(re, im)| re * re + im * im).sum::<f64>().log10()
            }).collect()
        }).collect()
    }

    #[test]
    fn a_long_note_changes_its_colour_and_neither_pitch_nor_loudness() {
        for hz in [55.0, 220.0, 880.0] {
            let [x, y] = play(hz, 12, 24.0, |_| true);
            // Not before it has stood still for a while.
            assert_eq!(x[..(0.23 * RATE) as usize], y[..(0.23 * RATE) as usize]);
            let from = (2.0 * RATE) as usize;
            let (a, b) = (levels(&x[from..], hz, 12), levels(&y[from..], hz, 12));
            let off: Vec<f64> = a.iter().zip(&b).flat_map(|(a, b)| a.iter().zip(b).map(|(a, b)| b - a).collect::<Vec<_>>()).collect();
            let usual = (off.iter().map(|v| v * v).sum::<f64>() / off.len() as f64).sqrt();
            let most = off.iter().fold(0.0f64, |m, v| m.max(v.abs()));
            // From one of these to the next, 0.17 s later.
            let step = b.windows(2).flat_map(|w| w[0].iter().zip(&w[1]).map(|(a, b)| (a - b).abs()).collect::<Vec<_>>()).fold(0.0, f64::max);
            let power = |x: &[f32]| x.iter().map(|v| f64::from(v * v)).sum::<f64>();
            let louder = x[from..].chunks(24_000).zip(y[from..].chunks(24_000)).map(|(a, b)| (10.0 * (power(b) / power(a)).log10()).abs()).fold(0.0, f64::max);
            println!("{hz} Hz: harmonics off by {usual:.2} dB, {most:.2} at most, {step:.2} at a time; loudness {louder:.3} dB");
            assert!((0.7..1.8).contains(&usual) && most < 7.0 && step < 1.6 && louder < 0.3);
        }
        // A pure tone has no colour that could change. Whatever is left would be pitch or loudness.
        let [x, y] = play(440.0, 1, 24.0, |_| true);
        let s = |x: &[f32]| spectrum(&x[96_000..96_000 + (1 << 20)].iter().enumerate().map(|(i, &v)| f64::from(v) * (std::f64::consts::PI * i as f64 / f64::from(1 << 20)).sin().powi(2)).collect::<Vec<_>>());
        let centre = |s: &[(f64, f64)]| {
            let near = 9400..9820;
            let p = |k: usize| s[k].0.powi(2) + s[k].1.powi(2);
            near.clone().map(|k| p(k) * k as f64).sum::<f64>() / near.map(p).sum::<f64>()
        };
        let cents = 1200.0 * (centre(&s(&y)) / centre(&s(&x))).log2();
        println!("pitch off by {cents:.4} cents");
        assert!(cents.abs() < 0.05);
    }

    #[test]
    fn it_leaves_alone_what_the_song_moves_itself() {
        // Something happens every 0.2 s.
        let [x, y] = play(110.0, 12, 10.0, |t| t % 10 != 0);
        assert_eq!(x, y);
        // It moves for a while, and is what it was again a moment after the song does something.
        let [x, y] = play(110.0, 12, 10.0, |t| t < 250);
        assert_ne!(x[96_000..240_000], y[96_000..240_000]);
        assert_eq!(x[240_080..], y[240_080..]);
        // Without a click.
        let jump = |x: &[f32]| x[239_900..240_200].windows(2).map(|w| (w[0] - w[1]).abs()).fold(0.0, f32::max);
        assert!(jump(&y) < jump(&x) * 1.5);
    }

    /// Songs have ticks of any length.
    #[test]
    fn it_is_the_same_however_many_points_come_at_a_time() {
        let x: Vec<f32> = (0..9000).map(|i| (i as f32 * 0.07).sin() * 0.4 + (i as f32 * 0.31).sin() * 0.2).collect();
        let run = |pieces: &[usize]| {
            let mut m = Movement::new(RATE, 1);
            m.tick(true, 0.0, 40_000, 72.0);
            m.tick(true, 0.9, 9000, 72.0);
            let (mut left, mut right) = (x.clone(), x.iter().map(|v| v * 0.5).collect::<Vec<_>>());
            let (mut at, mut k) = (0, 0);
            while at < x.len() {
                let n = pieces[k % pieces.len()].min(x.len() - at);
                m.run(&mut left[at..at + n], Some(&mut right[at..at + n]));
                (at, k) = (at + n, k + 1);
            }
            [left, right].concat()
        };
        let one = run(&[1]);
        assert!(one[..9000] != x && one == run(&[PIECE]) && one == run(&[3, 200, 17, PIECE]));
    }
}
