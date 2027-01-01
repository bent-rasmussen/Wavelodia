//! Output stages from the days before transistors.
//!
//! Every voice has a valve or a tape track of its own, as on a large mixing desk, so
//! chords grow warm without growling. The transformer carries the whole mix.
//! The valves are worked out from Norman Koren's equations for real ones in a real circuit.
use super::dsp::settle;
use std::f64::consts::TAU;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Off,
    /// Magnetic tape: round tops, treble first, and a little extra bass.
    Tape,
    /// A 12AX7 by itself: mostly the octave, soft and close.
    Triode,
    /// Two EL34 taking turns, with feedback and an output transformer: tight and strong.
    PushPull,
    /// Only the iron: the deepest bass gets overtones, all else passes.
    Transformer,
}

impl Stage {
    pub const ALL: [Self; 5] = [Self::Off, Self::Tape, Self::Triode, Self::PushPull, Self::Transformer];

    pub fn name(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Tape => "tape",
            Self::Triode => "triode",
            Self::PushPull => "pushpull",
            Self::Transformer => "transformer",
        }
    }

    /// Output for each input in `xs`, which rise evenly; any scale and offset.
    fn curve(self, xs: &[f64], warmth: f64) -> Vec<f64> {
        if self == Self::PushPull {
            return with_feedback(xs, 10.0 + 85.0 * warmth);
        }
        xs.iter().map(|&x| match self {
            Self::Tape => {
                // Bias in the recorder smooths hysteresis into Langevin's curve.
                let h = x * (0.6 + 4.0 * warmth);
                if h.abs() < 1e-3 { h / 3.0 } else { 1.0 / h.tanh() - 1.0 / h }
            }
            Self::Triode => triode(x * (0.12 + 1.7 * warmth)),
            _ => x,
        }).collect()
    }
}

/// The pair of EL34 works on the difference between what comes in and what goes out.
fn with_feedback(xs: &[f64], volts: f64) -> Vec<f64> {
    const LOOP: f64 = 2.5;
    let slope = push_pull(0.5) / 0.5 * volts;
    // Walk along that difference, closer steps in the middle, and see which input it belongs to.
    let widest = f64::from(REACH) * (1.0 + LOOP) + 1.0;
    let mut walk = (0..=4000).map(|i| {
        let t = f64::from(i) / 2000.0 - 1.0;
        let e = widest * t * (0.15 + 0.85 * t * t);
        let y = push_pull(e * volts) / slope;
        ((e + LOOP * y) / (1.0 + LOOP), y)
    }).peekable();
    let mut last = (f64::MIN, 0.0);
    xs.iter().map(|&x| {
        while let Some(p) = walk.next_if(|p| p.0 <= x) {
            last = p;
        }
        match walk.peek() {
            Some(next) if last.0 > f64::MIN => last.1 + (next.1 - last.1) * (x - last.0) / (next.0 - last.0),
            Some(next) => next.1,
            None => last.1,
        }
    }).collect()
}

/// Where a falling function crosses zero.
fn bisect(mut lo: f64, mut hi: f64, f: impl Fn(f64) -> f64) -> f64 {
    for _ in 0..36 {
        let mid = (lo + hi) / 2.0;
        if f(mid) > 0.0 { lo = mid } else { hi = mid }
    }
    (lo + hi) / 2.0
}

fn soft(x: f64) -> f64 {
    if x > 30.0 { x } else { x.exp().ln_1p() }
}

/// Plate voltage of a 12AX7 with 100 kOhm to 300 V and 1.5 V of bias, upside down.
fn triode(volts: f64) -> f64 {
    const MU: f64 = 100.0;
    const KP: f64 = 600.0;
    let grid = volts - 1.5;
    // Above zero the grid itself starts to draw current and holds the voltage down.
    let grid = grid - 0.8 * soft(grid * 8.0) / 8.0;
    let current = |plate: f64| 2.0 * (plate / KP * soft(KP * (1.0 / MU + grid / (300.0 + plate * plate).sqrt()))).powf(1.4) / 1060.0;
    -bisect(0.0, 300.0, |plate| 300.0 - 100_000.0 * current(plate) - plate)
}

/// Current of a pair of EL34 in class AB at 400 V, into 3.4 kOhm from plate to plate.
fn push_pull(volts: f64) -> f64 {
    let one = |grid: f64, plate: f64| {
        let drive = 400.0 / 60.0 * soft(60.0 * (1.0 / 11.0 + grid / 400.0));
        2.0 * drive.powf(1.35) / 650.0 * (plate.max(0.0) / 24.0).atan()
    };
    bisect(-1.0, 1.0, |i| one(-33.0 + volts, 400.0 - i * 850.0) - one(-33.0 - volts, 400.0 + i * 850.0) - i)
}

const REACH: f32 = 4.0;
const POINTS: usize = 4096;
const CELL: f64 = 2.0 * REACH as f64 / POINTS as f64;

/// A stage at one setting, ready for use.
pub struct Curve {
    table: Vec<f32>,
    /// Area under the curve up to each point; empty for a straight one.
    area: Vec<f64>,
    /// Treble is lifted before the tape and lowered after it.
    lift: Option<Lift>,
    /// See `AVERAGED`.
    gives_back: f32,
}

#[derive(Clone, Copy)]
struct Lift {
    speed: f32,
    amount: f32,
}

/// What a stage remembers, for each side.
#[derive(Clone, Copy, Default)]
pub struct Memory {
    last: f32,
    last_area: f64,
    before: f32,
    after: f32,
    /// See `AVERAGED`.
    sharp: f32,
}

/// The average of two points has less treble than they had: 1.3 dB at 16 kHz and 96,000 points per second. So much of the last
/// result is taken from the next one, which gives it back to 0.3 dB.
const AVERAGED: f32 = 0.5;

impl Curve {
    pub fn new(stage: Stage, warmth: f32, rate: f64) -> Self {
        let warmth = f64::from(warmth);
        let xs: Vec<f64> = (0..=POINTS).map(|i| (i as f64 / POINTS as f64 * 2.0 - 1.0) * f64::from(REACH)).collect();
        let ys = stage.curve(&xs, warmth);
        let rest = ys[POINTS / 2];
        // A sine at a usual level keeps its strength, so that only the sound changes.
        let level = 0.6;
        let y: Vec<f64> = (0..64).map(|i| ys[((level * (TAU * (f64::from(i) + 0.5) / 64.0).sin() / f64::from(REACH) + 1.0) * 0.5 * POINTS as f64).round() as usize] - rest).collect();
        let mean = y.iter().sum::<f64>() / 64.0;
        let strength = (y.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / 64.0).sqrt();
        let gain = level / 2f64.sqrt() / strength;
        let table: Vec<f32> = ys.iter().map(|y| ((y - rest) * gain) as f32).collect();
        let mut area = Vec::new();
        if !matches!(stage, Stage::Off | Stage::Transformer) {
            area.push(0.0);
            for w in table.windows(2) {
                area.push(area[area.len() - 1] + f64::from(w[0] + w[1]) * 0.5 * CELL);
            }
            // Counted from the middle, where the voices begin.
            let middle = area[POINTS / 2];
            area.iter_mut().for_each(|a| *a -= middle);
        }
        let lift = (stage == Stage::Tape).then(|| Lift { speed: (1.0 - (-TAU * 3200.0 / rate).exp()) as f32, amount: 0.8 });
        Self { table, area, lift, gives_back: 0.0 }
    }

    /// The same for who hears it as it is, and does not take the straight line from it again.
    pub fn as_open(self) -> Self {
        Self { gives_back: AVERAGED, ..self }
    }

    /// The bent signal, averaged over the way from the last sample to this one. Bending
    /// makes overtones without end; this keeps most of those that would fold back from doing so.
    fn bend(&self, x: f32, m: &mut Memory) -> f32 {
        if self.area.is_empty() {
            return x;
        }
        let x = x.clamp(-REACH, REACH);
        let at = (f64::from(x) / CELL + POINTS as f64 / 2.0).max(0.0);
        let i = (at as usize).min(POINTS - 1);
        let f = at - i as f64;
        let (a, b) = (f64::from(self.table[i]), f64::from(self.table[i + 1]));
        let area = self.area[i] + CELL * f * (a + (b - a) * f * 0.5);
        let (step, grown) = (f64::from(x) - f64::from(m.last), area - m.last_area);
        let y = if step.abs() > 1e-5 { (grown / step) as f32 } else { self.at((x + m.last) * 0.5) };
        (m.last, m.last_area) = (x, area);
        m.sharp = settle(y * (1.0 + self.gives_back) - m.sharp * self.gives_back);
        m.sharp
    }

    fn at(&self, x: f32) -> f32 {
        let at = (x / REACH + 1.0) * 0.5 * POINTS as f32;
        let i = (at.max(0.0) as usize).min(POINTS - 1);
        let f = at - i as f32;
        self.table[i] + (self.table[i + 1] - self.table[i]) * f
    }

    pub fn run(&self, x: f32, m: &mut Memory) -> f32 {
        let Some(l) = self.lift else { return self.bend(x, m) };
        m.before = settle(m.before + (x - m.before) * l.speed);
        let y = self.bend(x + (x - m.before) * l.amount, m);
        // Exactly the opposite: finds z for which z + (z - low) * amount is y.
        let keep = l.amount * (1.0 - l.speed);
        let z = (y + keep * m.after) / (1.0 + keep);
        m.after = settle(m.after + (z - m.after) * l.speed);
        z
    }
}

/// The iron core under the mix. It follows the sum of what has passed, so only bass can fill it.
pub struct Iron {
    amount: f32,
    /// Level of the loudest single voice.
    full: f32,
    step: f32,
    leak: f32,
    flux: [f32; 2],
}

impl Iron {
    pub fn new(stage: Stage, warmth: f32, full: f32, rate: f64) -> Self {
        let amount = match stage {
            Stage::Transformer => 0.7 * warmth,
            Stage::PushPull => 0.25 * warmth,
            _ => 0.0,
        };
        Self { amount, full, step: (TAU * 80.0 / rate) as f32 / full, leak: (TAU * 8.0 / rate) as f32, flux: [0.0; 2] }
    }

    pub fn run(&mut self, x: &mut [[f32; 2]]) {
        if self.amount == 0.0 {
            return;
        }
        for f in x {
            for (s, flux) in f.iter_mut().zip(&mut self.flux) {
                *flux += *s * self.step - *flux * self.leak;
                let p = *flux * *flux;
                *s -= self.amount * self.full * *flux * p / (1.0 + p);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Level of the overtones of a sine, in dB below it.
    fn overtones(stage: Stage, warmth: f32, level: f64) -> [f64; 4] {
        let c = Curve::new(stage, warmth, 96_000.0);
        let mut m = Memory::default();
        let y: Vec<f64> = (0..19_200).map(|i| f64::from(c.run((level * (TAU * i as f64 / 192.0).sin()) as f32, &mut m))).collect();
        let part = |k: usize| {
            let (mut a, mut b) = (0.0, 0.0);
            for (i, v) in y[9600..].iter().enumerate() {
                let p = TAU * (i * k) as f64 / 192.0;
                a += v * p.cos();
                b += v * p.sin();
            }
            a.hypot(b)
        };
        let first = part(1);
        [2, 3, 4, 5].map(|k| 20.0 * (part(k) / first + 1e-9).log10())
    }

    /// What is so soft that nothing bends it comes out as it went in. The treble did not.
    #[test]
    fn no_stage_takes_treble_from_what_is_soft() {
        for s in Stage::ALL {
            for hz in [1000.0, 7000.0, 12_000.0, 16_000.0] {
                let (c, mut m) = (Curve::new(s, 0.5, 96_000.0).as_open(), Memory::default());
                let y = (0..9600).map(|i| f64::from(c.run((0.003 * (TAU * hz * f64::from(i) / 96_000.0).sin()) as f32, &mut m))).collect::<Vec<_>>();
                let low = { let mut m = Memory::default(); (0..9600).map(|i| f64::from(c.run((0.003 * (TAU * 200.0 * f64::from(i) / 96_000.0).sin()) as f32, &mut m))).collect::<Vec<_>>() };
                let power = |y: &[f64]| { let mean = y[960..].iter().sum::<f64>() / 8640.0; y[960..].iter().map(|v| (v - mean).powi(2)).sum::<f64>() };
                let off = 10.0 * (power(&y) / power(&low)).log10();
                println!("{:12} {hz:6} Hz {off:+.2} dB", s.name());
                assert!(off.abs() < 0.3, "{} {hz} {off}", s.name());
            }
        }
    }

    #[test]
    fn each_stage_has_its_own_sound() {
        for w in [0.0, 0.5, 1.0] {
            for s in Stage::ALL {
                println!("{:12} {w} {:.0?} quiet {:.0?}", s.name(), overtones(s, w, 0.6), overtones(s, w, 0.1));
            }
        }
        let [two, three, ..] = overtones(Stage::Triode, 0.5, 0.6);
        assert!(two > three + 10.0 && (-40.0..-22.0).contains(&two), "{two} {three}");
        for s in [Stage::Tape, Stage::PushPull] {
            let [two, three, ..] = overtones(s, 0.5, 0.6);
            assert!(three > two + 20.0 && (-50.0..-22.0).contains(&three), "{s:?} {two} {three}");
        }
        assert!(overtones(Stage::Off, 0.5, 0.6).iter().all(|v| *v < -100.0));
    }

    #[test]
    fn iron_colours_bass_only() {
        let left = |hz: f64| {
            let mut x: Vec<[f32; 2]> = (0..96_000).map(|i| [(0.4 * (TAU * hz * i as f64 / 96_000.0).sin()) as f32; 2]).collect();
            let clean = x.clone();
            Iron::new(Stage::Transformer, 1.0, 0.4, 96_000.0).run(&mut x);
            let off: f32 = x.iter().zip(&clean).skip(48_000).map(|(a, b)| (a[0] - b[0]).powi(2)).sum();
            10.0 * (off / clean.iter().skip(48_000).map(|b| b[0] * b[0]).sum::<f32>()).log10()
        };
        assert!(left(50.0) > -15.0 && left(1000.0) < -50.0, "{} {}", left(50.0), left(1000.0));
    }
}
