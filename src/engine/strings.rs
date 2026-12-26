//! Strings that nobody plays but that ring along, as on a sitar or in a piano with the pedal down. They are tuned
//! to the notes the song uses most, so what they add always belongs to it, and they go on for a moment after a note.
use super::dsp::settle;
use super::front::Note;
use std::f64::consts::TAU;

pub const STRINGS: usize = 12;
/// Where they are, in Hz: high enough not to boom, low enough to answer to the overtones of most notes.
const LOWEST: f64 = 130.0;
/// Seconds until a string at 220 Hz has lost 60 dB, by itself and with a finger on it.
const RINGS: [f64; 2] = [2.4, 0.3];
/// How much of the treble it loses in every turn.
const DULL: f64 = 0.2;

/// One string: what runs along it comes back a little softer and duller.
struct Wire {
    hz: f64,
    line: Vec<f32>,
    at: usize,
    /// The part of the way that is no whole number of samples.
    bend: f32,
    late: f32,
    last: f32,
    /// What is left after one turn, free and with a finger on it, and now.
    keeps: [f32; 2],
    keep: f32,
    sides: [f32; 2],
}

impl Wire {
    fn new(hz: f64, rate: f64, side: f32) -> Self {
        let w = TAU * hz / rate;
        // How late the loss of treble makes it, and what it takes from the note itself.
        let (re, im) = (1.0 - DULL + DULL * w.cos(), DULL * w.sin());
        let left = rate / hz - im.atan2(re) / w;
        // Between 0.5 and 1.5 samples, the filter for the rest of the way does its work best.
        let whole = ((left - 0.5).floor() as usize).max(1);
        let rest = left - whole as f64;
        let bend = (0.5 * w * (1.0 - rest)).sin() / (0.5 * w * (1.0 + rest)).sin();
        // Low strings ring longer.
        let keeps = RINGS.map(|s| (10f64.powf(-3.0 / (s * (220.0 / hz).sqrt() * hz)) / re.hypot(im)).min(0.9999) as f32);
        Self { hz, line: vec![0.0; whole], at: 0, bend: bend as f32, late: 0.0, last: 0.0, keeps, keep: keeps[0], sides: [1.0 - side, 1.0 + side] }
    }

    fn run(&mut self, x: f32) -> f32 {
        let out = self.line[self.at];
        // An all-pass filter takes the rest of the way, and its delay is spread over two samples.
        let there = self.bend * out + self.late;
        self.late = out - self.bend * there;
        let dull = there + (self.last - there) * DULL as f32;
        self.last = there;
        self.line[self.at] = settle(x * (1.0 - self.keep) + dull * self.keep);
        self.at = if self.at + 1 == self.line.len() { 0 } else { self.at + 1 };
        there
    }
}

pub struct Strings {
    wires: Vec<Wire>,
    amount: f32,
    /// How fast a finger comes and goes.
    touch: f32,
}

impl Strings {
    /// Strings at 0 Hz are left out.
    pub fn new(tuned: &[f32; STRINGS], amount: f32, rate: f64) -> Self {
        let there = tuned.iter().filter(|hz| amount > 0.0 && f64::from(**hz) >= LOWEST * 0.9 && f64::from(**hz) < rate / 8.0);
        // Neighbours stand on different sides.
        let wires = there.enumerate().map(|(i, hz)| Wire::new(f64::from(*hz), rate, 0.6 * (2.4 * i as f32 + 0.5).sin())).collect();
        Self { wires, amount: amount * LOUD, touch: 1.0 - (-1.0 / (0.01 * rate as f32)).exp() }
    }

    pub fn silent(&self) -> bool {
        self.wires.is_empty()
    }

    /// Adds what rings along with `x`, while these notes (in Hz) are played.
    pub fn run(&mut self, x: impl Iterator<Item = f32> + Clone, played: &[f32], out: &mut [[f32; 2]]) {
        for w in &mut self.wires {
            // As a harpist would, it stops a string that now rubs against another note.
            let rubs = played.iter().any(|hz| (0.6..1.5).contains(&steps(f64::from(*hz), w.hz).abs()));
            let to = w.keeps[usize::from(rubs)];
            for (o, x) in out.iter_mut().zip(x.clone()) {
                w.keep += (to - w.keep) * self.touch;
                let y = w.run(x) * self.amount;
                *o = [o[0] + y * w.sides[0], o[1] + y * w.sides[1]];
            }
        }
    }
}

/// How loud they are with the knob all the way up.
const LOUD: f32 = 0.8;

/// Semitones from one note to another, whatever octave they are in: -6..=6.
fn steps(a: f64, b: f64) -> f64 {
    let s = 12.0 * (a / b).log2();
    s - 12.0 * (s / 12.0).round()
}

/// Listens to a song, for strings to be tuned to it.
#[derive(Default)]
pub struct Tuner {
    /// Notes, and how long and loud they were.
    heard: Vec<(f64, f64)>,
}

impl Tuner {
    pub fn hear(&mut self, notes: &[Option<Note>], long: f64) {
        self.heard.extend(notes.iter().flatten().filter(|n| n.gain > 0.0 && n.tone > 25.0 && n.tone < 5000.0).map(|n| (f64::from(n.tone), long * f64::from(n.gain))));
    }

    /// The notes it plays most.
    pub fn tune(self) -> [f32; STRINGS] {
        tune(self.heard)
    }
}

fn tune(heard: Vec<(f64, f64)>) -> [f32; STRINGS] {
    // Few songs are in tune with the concert hall. How far from it each note is, taken around a circle.
    let (mut re, mut im) = (0.0, 0.0);
    for (hz, much) in &heard {
        let (sin, cos) = (TAU * 12.0 * (hz / 440.0).log2()).sin_cos();
        (re, im) = (re + much * cos, im + much * sin);
    }
    let middle = 440.0 * 2f64.powf(im.atan2(re) / TAU / 12.0);
    // Two octaves of places. Higher and lower notes go to the nearest of the same name.
    let lowest = middle * 2f64.powf(((12.0 * (LOWEST / middle).log2()).round()) / 12.0);
    let mut places = [(0.0f64, 0.0f64); 24];
    for (hz, much) in heard {
        let mut step = 12.0 * (hz / lowest).log2();
        while step < -0.5 {
            step += 12.0;
        }
        while step >= 23.5 {
            step -= 12.0;
        }
        let p = &mut places[(step.round() as usize).min(23)];
        *p = (p.0 + much * step, p.1 + much);
    }
    let all: f64 = places.iter().map(|p| p.1).sum();
    let mut best: Vec<(f64, f64)> = places.into_iter().filter(|p| p.1 > all * 0.03).map(|(at, much)| (lowest * 2f64.powf(at / much / 12.0), much)).collect();
    best.sort_by(|a, b| b.1.total_cmp(&a.1));
    best.truncate(STRINGS);
    best.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut tuned = [0.0; STRINGS];
    tuned.iter_mut().zip(best).for_each(|(t, b)| *t = b.0 as f32);
    tuned
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Song;
    use crate::engine::{Mode, Quality};

    const RATE: f64 = 48_000.0;

    fn sine(hz: f64, seconds: f64) -> Vec<f32> {
        (0..(seconds * RATE) as usize).map(|i| (TAU * hz * i as f64 / RATE).sin() as f32 * 0.5).collect()
    }

    fn one(hz: f32) -> Strings {
        let mut tuned = [0.0; STRINGS];
        tuned[0] = hz;
        Strings::new(&tuned, 1.0, RATE)
    }

    /// How loud the string is during the last tenth of a second.
    fn after(s: &mut Strings, x: &[f32], played: &[f32]) -> f32 {
        let mut out = vec![[0.0; 2]; x.len()];
        s.run(x.iter().copied(), played, &mut out);
        let end = &out[out.len() - (RATE / 10.0) as usize..];
        (end.iter().map(|f| ((f[0] + f[1]) * 0.5).powi(2)).sum::<f32>() / end.len() as f32).sqrt()
    }

    #[test]
    fn a_string_answers_to_its_own_note_and_its_overtones() {
        for hz in [131.0f32, 220.0, 311.13, 518.7] {
            let answer = |played: f64| after(&mut one(hz), &sine(played, 3.0), &[]);
            let own = answer(f64::from(hz));
            // As loud as the knob says, so it is in tune to a fraction of a hertz.
            assert!((own / (0.5 * std::f32::consts::FRAC_1_SQRT_2 * LOUD) - 1.0).abs() < 0.12, "{hz}: {own}");
            assert!(answer(f64::from(hz) * 3.0) > own * 0.3, "{hz}");
            assert!(answer(f64::from(hz) * 1.0595) < own * 0.05, "{hz}");
        }
    }

    #[test]
    fn it_goes_on_for_a_while_unless_it_rubs() {
        let ring = |played: &[f32]| {
            let mut s = one(220.0);
            let loud = after(&mut s, &sine(220.0, 3.0), &[220.0]);
            after(&mut s, &vec![0.0; RATE as usize], played) / loud
        };
        let (free, stopped) = (ring(&[330.0]), ring(&[466.16]));
        // 60 dB in 2.4 seconds is 24 dB in the one before the last tenth.
        assert!((0.04..0.1).contains(&free) && stopped < 0.001, "{free} {stopped}");
        let mut s = one(220.0);
        after(&mut s, &sine(220.0, 1.0), &[]);
        assert!(after(&mut s, &vec![0.0; 20 * RATE as usize], &[]) == 0.0);
    }

    #[test]
    fn nothing_makes_them_grow() {
        for rate in [8000.0, 44_100.0, 192_000.0] {
            let tuned = [0.0, f32::NAN, 130.0, 138.0, 146.0, 200.0, 300.0, 400.0, 500.0, 520.0, 5000.0, 1e9];
            let mut s = Strings::new(&tuned, 1.0, rate);
            let mut out = vec![[0.0f32; 2]; 200_000];
            s.run((0..200_000).map(|i| if i / 37 % 2 == 0 { 1.0 } else { -1.0 }), &[], &mut out);
            assert!(out.iter().flatten().all(|v| v.abs() < 8.0), "{rate}");
        }
        assert!(Strings::new(&[220.0; STRINGS], 0.0, RATE).silent() && Strings::new(&[0.0; STRINGS], 1.0, RATE).silent());
    }

    #[test]
    fn they_are_tuned_to_the_song() {
        for name in ["demo.ahx", "demo4.aon", "demo4.ml", "demo.fc", "demo.tfx", "atari.tfx", "demo.mod", "demo.xm", "demo.it", "demo.s3m"] {
            let song = Song::open(format!("{}/testdata/{name}", env!("CARGO_MANIFEST_DIR")).as_ref()).unwrap();
            let tuned = crate::engine::analyse(&song, 0).tuned;
            let there: Vec<f32> = tuned.into_iter().filter(|hz| *hz > 0.0).collect();
            assert!(there.len() >= 3 && there.iter().all(|hz| (120.0..560.0).contains(hz)) && there.is_sorted(), "{name}: {tuned:?}");
            // Every string is a note of the song: it stands in the middle of what was played there.
            let grade = Quality::Live.grade(48_000);
            let mut front = crate::engine::front(&song, Mode::Clean, &grade, 0, 0);
            front.hurry(true);
            let mut close = vec![f64::MAX; there.len()];
            while front.loops() == 0 && front.advance().is_some() {
                for n in front.notes().into_iter().flatten().filter(|n| n.gain > 0.0 && n.tone > 0.0) {
                    for (c, hz) in close.iter_mut().zip(&there) {
                        *c = c.min(steps(f64::from(n.tone), f64::from(*hz)).abs());
                    }
                }
            }
            assert!(close.iter().all(|c| *c < 0.25), "{name}: {close:?}");
            println!("{name}: {there:?}");
        }
    }
}
