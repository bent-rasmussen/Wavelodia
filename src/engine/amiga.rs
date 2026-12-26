//! What is between the Amiga's sound chip and its sockets, and how its players mixed eight voices.
use super::{Grade, PAULA_HZ};
use super::dsp::StepSynth;
use std::collections::VecDeque;
use std::f64::consts::PI;

/// Which Amiga `Original` sounds like. They have the same chip, but not the same way out of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Amiga {
    /// Hardly any filter.
    #[default]
    A1200,
    /// A fixed filter that takes the treble from 4.4 kHz.
    A500,
}

impl Amiga {
    pub const ALL: [Self; 2] = [Self::A1200, Self::A500];

    pub fn name(self) -> &'static str {
        match self {
            Self::A1200 => "A1200",
            Self::A500 => "A500",
        }
    }
}

/// Corner of a resistor (ohm) and a capacitor (farad).
fn corner(r: f64, c: f64) -> f64 {
    1.0 / (2.0 * PI * r * c)
}

/// A low-pass that follows the circuit's own curve nearly up to half the sample rate,
/// and not only in the bass. The method is from Martin Vicanek, "Matched Second Order Digital Filters":
/// the poles are the circuit's, and the zeros make the curve right at 0 Hz, near 10 kHz and at the top.
#[derive(Clone, Copy)]
struct LowPass {
    b: [f64; 3],
    a: [f64; 2],
}

impl LowPass {
    /// `power` is the circuit's, at a fraction of the sample rate.
    fn matched(a: [f64; 2], power: impl Fn(f64) -> f64) -> Self {
        const MIDDLE: f64 = 0.22;
        let at = |f: f64| {
            let p = (PI * f).sin().powi(2);
            [1.0 - p, p, 4.0 * p * (1.0 - p)]
        };
        let poles = [(1.0 + a[0] + a[1]).powi(2), (1.0 - a[0] + a[1]).powi(2), -4.0 * a[1]];
        let p = at(MIDDLE);
        let (dc, top) = (poles[0], poles[1] * power(0.5));
        let bend = (power(MIDDLE) * (0..3).map(|i| poles[i] * p[i]).sum::<f64>() - dc * p[0] - top * p[1]) / p[2];
        let (dc, top) = (dc.sqrt(), top.sqrt());
        let half = (dc + top) / 2.0;
        let b = (half + (half * half + bend).max(0.0).sqrt()) / 2.0;
        Self { b: [b, (dc - top) / 2.0, -bend / (4.0 * b)], a }
    }

    fn one_pole(hz: f64, rate: f64) -> Self {
        Self::matched([-(-2.0 * PI * hz / rate).exp(), 0.0], |f| 1.0 / (1.0 + (f * rate / hz).powi(2)))
    }

    fn two_pole(hz: f64, q: f64, rate: f64) -> Self {
        let (w, damp) = (2.0 * PI * hz / rate, 0.5 / q);
        let turn = ((1.0 - damp * damp).max(0.0).sqrt() * w).cos();
        Self::matched([-2.0 * (-damp * w).exp() * turn, (-2.0 * damp * w).exp()], |f| {
            let x = f * rate / hz;
            1.0 / ((1.0 - x * x).powi(2) + (x / q).powi(2))
        })
    }

    fn run(&self, x: f64, s: &mut [f64; 2]) -> f64 {
        let y = self.b[0] * x + s[0];
        s[0] = self.b[1] * x - self.a[0] * y + s[1];
        s[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

/// The filter that songs switch together with the power light.
pub struct Led {
    filter: LowPass,
    state: [[f64; 2]; 2],
    pub on: bool,
}

impl Led {
    pub fn new(rate: f64) -> Self {
        // Two resistors of 10 kohm, capacitors of 6.8 and 3.9 nF.
        let (r, c1, c2) = (10_000.0, 6.8e-9f64, 3.9e-9f64);
        let c = (c1 * c2).sqrt();
        Self { filter: LowPass::two_pole(corner(r, c), c / (2.0 * c2), rate), state: [[0.0; 2]; 2], on: false }
    }

    /// Runs even when it is off, as the circuit does, so that switching makes no click.
    pub fn run(&mut self, x: &mut [[f32; 2]]) {
        for f in x {
            for (s, state) in f.iter_mut().zip(&mut self.state) {
                let y = self.filter.run(f64::from(*s), state);
                if self.on {
                    *s = y as f32;
                }
            }
        }
    }
}

/// From the chip to the sockets.
pub struct Circuit {
    fixed: Option<LowPass>,
    state: [[f64; 2]; 2],
    pub led: Led,
    socket: Socket,
}

/// The capacitors at the sockets take away DC, of which narrow pulses carry a lot.
pub struct Socket {
    dc: [f64; 2],
    speed: f64,
}

impl Socket {
    pub fn new(rate: f64) -> Self {
        Self { dc: [0.0; 2], speed: 1.0 - (-2.0 * PI * 5.2 / rate).exp() }
    }

    pub fn run(&mut self, x: &mut [[f32; 2]]) {
        for f in x {
            for (s, dc) in f.iter_mut().zip(&mut self.dc) {
                *dc += (f64::from(*s) - *dc) * self.speed;
                *s -= *dc as f32;
            }
        }
    }
}

impl Circuit {
    pub fn new(amiga: Amiga, rate: f64) -> Self {
        let hz = match amiga {
            Amiga::A1200 => corner(680.0, 6.8e-9),
            Amiga::A500 => corner(360.0, 0.1e-6),
        };
        Self { fixed: Some(LowPass::one_pole(hz, rate)), state: [[0.0; 2]; 2], led: Led::new(rate), socket: Socket::new(rate) }
    }

    /// Of another machine, of which we only know that it stops DC as well.
    pub fn bare(rate: f64) -> Self {
        Self { fixed: None, ..Self::new(Amiga::default(), rate) }
    }

    pub fn run(&mut self, x: &mut [[f32; 2]]) {
        if let Some(fixed) = &self.fixed {
            for f in x.iter_mut() {
                for (s, state) in f.iter_mut().zip(&mut self.state) {
                    *s = fixed.run(f64::from(*s), state) as f32;
                }
            }
        }
        self.led.run(x);
        self.socket.run(x);
    }
}

/// One voice of a software mixer: samples at a fixed rate, one after another.
pub struct Stream {
    synth: StepSynth,
    length: f64,
    next: f64,
    level: f32,
    waiting: VecDeque<f32>,
}

impl Stream {
    pub fn new(rate: f64, grade: &Grade, period: u32) -> Self {
        Self { synth: StepSynth::new(rate, grade), length: f64::from(period) * rate / PAULA_HZ, next: 0.0, level: 0.0, waiting: VecDeque::new() }
    }

    pub fn feed(&mut self, samples: &[f32]) {
        self.waiting.extend(samples);
    }

    /// The song is over.
    pub fn stop(&mut self) {
        self.waiting.push_back(0.0);
    }

    pub fn run(&mut self, n: usize, heard: bool, each: impl FnMut(usize, f32)) {
        while self.next < n as f64 {
            let Some(v) = self.waiting.pop_front() else { break };
            let v = if heard { v } else { 0.0 };
            if v != self.level {
                self.synth.step(self.next.max(0.0), f64::from(v - self.level));
                self.level = v;
            }
            self.next += self.length;
        }
        self.next -= n as f64;
        self.synth.read(n, each);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Steady level of a sine, in dB.
    fn gain(hz: f64, rate: f64, mut run: impl FnMut(&mut [[f32; 2]])) -> f64 {
        let mut x: Vec<[f32; 2]> = (0..rate as usize / 2).map(|i| [(2.0 * PI * hz * i as f64 / rate).sin() as f32; 2]).collect();
        run(&mut x);
        let tail = &x[x.len() / 2..];
        10.0 * (tail.iter().map(|f| f64::from(f[0]).powi(2)).sum::<f64>() / tail.len() as f64 * 2.0).log10()
    }

    #[test]
    fn filters_follow_the_circuits() {
        let db = |x: f64| 20.0 * x.log10();
        for rate in [44_100.0, 48_000.0, 96_000.0] {
            for (hz, allowed) in [(100.0, 0.1), (1_000.0, 0.1), (3_000.0, 0.1), (5_000.0, 0.1), (10_000.0, 0.1), (15_000.0, 0.5), (19_000.0, 1.1)] {
                let fixed = |fc: f64| db(1.0 / (1.0 + (hz / fc).powi(2)).sqrt());
                for (amiga, fc) in [(Amiga::A500, 4_420.97), (Amiga::A1200, 34_418.6)] {
                    let mut c = Circuit::new(amiga, rate);
                    let g = gain(hz, rate, |x| c.run(x));
                    assert!((g - fixed(fc)).abs() < allowed, "{amiga:?} {rate} {hz}: {g:.2} and not {:.2}", fixed(fc));
                }
                let x = hz / 3_090.53;
                let right = db(1.0 / ((1.0 - x * x).powi(2) + (x / 0.6602).powi(2)).sqrt());
                let mut led = Led::new(rate);
                led.on = true;
                let g = gain(hz, rate, |x| led.run(x));
                assert!((g - right).abs() < allowed, "LED {rate} {hz}: {g:.2} and not {right:.2}");
            }
        }
    }
}
