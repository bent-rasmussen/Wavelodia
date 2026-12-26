//! `Enhanced` for finished recordings, where everything has to be done to the whole.
//! Somebody has already mixed and mastered it, so every knob does less here than it does to a bare voice.
use super::body::{Attack, Bass, Pace};
use super::crown::Crown;
use super::dsp::{Care, kaiser_sinc, settle};
use super::master::Eq;
use super::reverb::Reverb;
use super::stage::{Curve, Iron, Memory, Stage};
use super::{Grade, Mode, Options};
use crate::wide::both;

/// How far a recording of the usual loudness is driven into the stage.
const DRIVE: f32 = 1.5;
/// A recording has a room of its own.
const ROOM: f32 = 0.06;
/// Bends a signal at a higher rate, and gives back only what that has added to it.
struct Bent {
    over: usize,
    /// Frames on each side that the way up and down again looks at.
    reach: usize,
    /// `over` rows to go up, and all of it to come down again.
    up: Vec<Vec<f32>>,
    down: Vec<f32>,
    before: Vec<[f32; 2]>,
    high: Vec<[f32; 2]>,
    curve: Curve,
    memory: [Memory; 2],
    last: [f32; 2],
    /// What does not move has no place in a sound; some stages add it.
    still: [f32; 2],
    slow: f32,
}

impl Bent {
    fn new(over: usize, care: Care, curve: Curve, rate: f64) -> Self {
        let reach = match care {
            Care::Usual => 48,
            Care::Utmost => 96,
        };
        let taps = 2 * reach * over + 1;
        let k: Vec<f64> = (0..taps).map(|i| kaiser_sinc(i as f64 - (reach * over) as f64, (reach * over) as f64 + 1.0, 0.47 / over as f64, care.beta())).collect();
        let sum: f64 = k.iter().sum();
        let down: Vec<f32> = k.iter().map(|k| (k / sum) as f32).collect();
        // Turned round, so that the oldest frame comes first.
        let up = (0..over).map(|p| (0..=2 * reach).map(|i| down.get((2 * reach - i) * over + p).map_or(0.0, |k| k * over as f32)).collect()).collect();
        Self { over, reach, up, before: vec![[0.0; 2]; 2 * reach], high: vec![[0.0; 2]; 2 * reach * over], down, curve, memory: Default::default(), last: [0.0; 2], still: [0.0; 2], slow: (1.0 - (-std::f64::consts::TAU * 5.0 / rate).exp()) as f32 }
    }

    /// By so many frames is the outcome late.
    fn late(&self) -> usize {
        self.reach * 2
    }

    fn run(&mut self, x: &[[f32; 2]], drive: f32, mut each: impl FnMut(usize, [f32; 2])) {
        self.before.extend_from_slice(x);
        for i in 0..x.len() {
            for row in &self.up {
                let v = both(&self.before[i..][..row.len()], row).map(|v| v * drive);
                // The curve looks at the way from one point to the next, which is where the straight line has to be as well.
                self.high.push([0, 1].map(|s| (self.curve.run(v[s], &mut self.memory[s]) - (v[s] + self.last[s]) * 0.5) / drive));
                self.last = v;
            }
            let from = i * self.over;
            let more = both(&self.high[from..][..self.down.len()], &self.down);
            for s in 0..2 {
                self.still[s] = settle(self.still[s] + (more[s] - self.still[s]) * self.slow);
            }
            each(i, [more[0] - self.still[0], more[1] - self.still[1]]);
        }
        self.before.drain(..x.len());
        self.high.drain(..x.len() * self.over);
    }
}

pub struct Polish {
    crown: Option<Crown>,
    /// The recording as loud as the rest of the program expects it.
    level: f32,
    bent: Option<Bent>,
    /// The untouched sound, waiting for what is added to it.
    late: Vec<[f32; 2]>,
    punch: f32,
    attack: Attack,
    pace: Pace,
    bass: Bass,
    iron: Iron,
    eq: Eq,
    reverb: Option<Reverb>,
    room: f32,
    makeup: f32,
}

impl Polish {
    pub fn new(&Grade { oversample: over, care, .. }: &Grade, o: &Options) -> Self {
        let rate = f64::from(o.rate);
        let curve = || Curve::new(o.stage, o.warmth, rate * over as f64);
        let bent = (!matches!(o.stage, Stage::Off | Stage::Transformer)).then(|| Bent::new(over, care, curve(), rate));
        Self {
            crown: (o.edge[0] > 0.0 && f64::from(o.edge[0]) < rate * 0.49).then(|| Crown::new(o.edge, rate)),
            level: o.level.clamp(0.05, 20.0),
            late: vec![[0.0; 2]; bent.as_ref().map_or(0, Bent::late)],
            bent,
            punch: o.punch * 0.6,
            attack: Attack::default(),
            pace: Pace::new(o.rate as f32),
            bass: Bass::new(o.rate as f32, o.bass * 0.5, 0.4, care),
            iron: Iron::new(o.stage, o.warmth, 0.4, rate),
            eq: Eq::new(rate, &o.tone.map(|t| t * 0.5), if o.stage == Stage::Tape { o.warmth } else { 0.0 }),
            reverb: (o.room > 0.0).then(|| Reverb::new(o.rate as f32, 1.4)),
            room: o.room * ROOM,
            makeup: super::makeup_recorded(Mode::Enhanced, o),
        }
    }

    /// By so many frames is everything late.
    pub fn late(&self) -> usize {
        self.late.len() + self.crown.as_ref().map_or(0, Crown::late)
    }

    /// Tells the number of the first frame it will get.
    pub fn begin(&mut self, frame: u64) {
        if let Some(r) = &mut self.reverb {
            r.begin(frame);
        }
    }

    /// `full` is false for what nobody will hear, long before the place that was jumped to. The stage takes most of the
    /// time and forgets at once, so it can wait until then.
    pub fn run(&mut self, x: &mut [[f32; 2]], full: bool) {
        if let Some(c) = &mut self.crown {
            c.run(x);
        }
        for f in x.iter_mut() {
            // Both sides rise together, so that nothing moves.
            let loud = f[0].abs().max(f[1].abs()) * self.level;
            let g = self.level * (1.0 + self.punch * self.attack.run(loud, &self.pace));
            *f = f.map(|s| s * g);
        }
        if let Some(bent) = &mut self.bent {
            self.late.extend_from_slice(x);
            let late = &self.late;
            let new = x.to_vec();
            if full {
                bent.run(&new, DRIVE, |i, more| x[i] = [late[i][0] + more[0], late[i][1] + more[1]]);
            } else {
                x.copy_from_slice(&late[..x.len()]);
            }
            self.late.drain(..x.len());
        }
        self.bass.run(x);
        self.iron.run(x);
        self.eq.run(x);
        if let Some(r) = &mut self.reverb {
            for f in x.iter_mut() {
                let wet = r.run(*f);
                *f = [f[0] + wet[0] * self.room, f[1] + wet[1] * self.room];
            }
        }
        let back = self.makeup / self.level;
        x.iter_mut().for_each(|f| *f = f.map(|s| s * back));
    }
}

#[cfg(test)]
mod tests {
    use super::super::Quality;
    use super::*;
    use std::f64::consts::TAU;

    fn sine(hz: f64, rate: f64, level: f64, n: usize) -> Vec<[f32; 2]> {
        (0..n).map(|i| [(level * (TAU * hz * i as f64 / rate).sin()) as f32; 2]).collect()
    }

    /// With every knob down it is the recording again, only later.
    #[test]
    fn nothing_is_lost_on_the_way() {
        for stage in Stage::ALL {
            let o = Options { stage, warmth: 0.0, bass: 0.0, punch: 0.0, room: 0.0, ..Options::default() };
            let mut p = Polish::new(&Quality::Live.grade(48_000), &o);
            let src = sine(19_000.0, 48_000.0, 0.01, 9600);
            let mut x = src.clone();
            x.chunks_mut(777).for_each(|b| p.run(b, true));
            let late = p.late();
            let gain = x[late + 5001][0] / src[5001][0];
            let off = (2000..9000).map(|i| (x[i + late][0] / gain - src[i][0]).abs()).fold(0.0, f32::max);
            assert!(off < 1e-4 && (0.8..1.25).contains(&gain), "{stage:?} {off} {gain}");
        }
    }

    /// The overtones of the stage must not fold back down.
    #[test]
    fn the_stage_does_not_alias() {
        for (quality, most) in [(Quality::Live, -55.0), (Quality::Best, -75.0), (Quality::Utmost, -80.0)] {
            let o = Options { stage: Stage::PushPull, warmth: 1.0, bass: 0.0, punch: 0.0, room: 0.0, ..Options::default() };
            let mut p = Polish::new(&quality.grade(48_000), &o);
            // Its third overtone would be found at 48 - 3 * 13 = 9 kHz.
            let mut x = sine(13_000.0, 48_000.0, 0.5, 48_000);
            p.run(&mut x, true);
            let part = |hz: f64| {
                let (a, b) = x[24_000..].iter().enumerate().fold((0.0, 0.0), |(a, b), (i, f)| {
                    let t = TAU * hz * i as f64 / 48_000.0;
                    (a + f64::from(f[0]) * t.cos(), b + f64::from(f[0]) * t.sin())
                });
                a.hypot(b)
            };
            let folded = 20.0 * (part(9_000.0) / part(13_000.0)).log10();
            println!("{quality:?}: {folded:.1} dB");
            assert!(folded < most, "{quality:?}: {folded}");
        }
    }

    /// A soft recording with loud moments keeps them.
    #[test]
    fn loud_moments_are_not_crushed() {
        let mut sound = Vec::new();
        for i in 0..44_100 * 8 {
            let g = if i % 44_100 < 4410 { 0.95 } else { 0.05 };
            sound.extend([((g * (TAU * 440.0 * f64::from(i) / 44_100.0).sin()) * 32_767.0) as i16; 2].map(i16::to_le_bytes).concat());
        }
        let song = crate::Song::load(&crate::formats::audio::wav(1, 16, 2, 44_100, &sound)).map_err(|e| e.to_string()).unwrap();
        let a = super::super::analyse(&song, 0);
        let o = Options { rate: 44_100, level: a.level, room: 0.0, bass: 0.0, punch: 0.0, max_seconds: f64::MAX, ..Options::default() };
        let x = super::super::render(&song, Mode::Enhanced, &o);
        let strength = |from: usize, n: usize| (x[44_100 * 3 + from..][..n].iter().map(|f| f[0] * f[0]).sum::<f32>() / n as f32).sqrt();
        let ratio = 20.0 * (strength(1000, 2205) / strength(20_000, 2205) * 0.05 / 0.95).log10();
        assert!(ratio.abs() < 1.5, "{ratio}");
    }

    #[test]
    fn nothing_stands_still_beside_the_sound() {
        let o = Options { stage: Stage::Triode, warmth: 1.0, bass: 0.0, punch: 0.0, room: 0.0, ..Options::default() };
        let mut p = Polish::new(&Quality::Live.grade(48_000), &o);
        let mut x = sine(200.0, 48_000.0, 0.4, 96_000);
        p.run(&mut x, true);
        let mean = x[48_000..].iter().map(|f| f[0]).sum::<f32>() / 48_000.0;
        assert!(mean.abs() < 1e-3, "{mean}");
    }

    /// Numbers next to nothing take the processor thirty times as long.
    #[test]
    fn silence_becomes_silence() {
        for stage in Stage::ALL {
            let o = Options { stage, edge: [11_000.0, -12.0], ..Options::default() };
            let mut p = Polish::new(&Quality::Live.grade(48_000), &o);
            let mut x = sine(440.0, 48_000.0, 0.5, 48_000);
            p.run(&mut x, true);
            for _ in 0..40 {
                x.fill([0.0; 2]);
                p.run(&mut x, true);
            }
            assert!(x[40_000..].iter().flatten().all(|v| *v == 0.0), "{stage:?} {:?}", x[47_000]);
        }
    }
}
