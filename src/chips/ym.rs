//! The YM2149, the sound chip of the Atari ST: three square waves, one noise that they share, and one envelope.
//!
//! Everything in it moves in steps of eight of its clocks. The volumes are steps of 3 dB, those of the envelope
//! 1.5 dB, and the three voices leave through one pin, where loud ones leave less room for the others. Because of
//! that pin the loudest steps are a little further apart.
use std::sync::{Arc, LazyLock};

/// Steps a second. The Atari's processor gets 8.010613 MHz, the chip a quarter of that.
pub const STEPS: f64 = 8_010_613.0 / 32.0;
/// Steps for one of the Atari's 50 pictures a second: 313 lines of 512 of the processor's clocks.
pub const PICTURE: u64 = 313 * 512 / 32;

/// How loud a voice alone is at each step of the envelope, 0..=1. A volume of the chip's own is every other of these.
pub fn loudness(step: u8) -> f32 {
    static ALL: LazyLock<[f32; 32]> = LazyLock::new(|| std::array::from_fn(|s| {
        let step = if s < 2 { 0.0 } else { 10f32.powf(-1.5 * (31.0 - s as f32) / 20.0) };
        3.0 * step / (4.0 - step)
    }));
    ALL[usize::from(step.min(31))]
}

/// The step of the envelope that a volume of 0..=15 is as loud as.
pub fn step(volume: u8) -> u8 {
    2 * (volume & 15) + 1
}

/// Goes once through its 32 steps, or round and round.
#[derive(Clone, Copy, Default)]
pub struct Envelope {
    shape: u8,
    at: u8,
    wait: u32,
    /// How many times it has been through.
    rounds: u32,
}

impl Envelope {
    pub fn strike(&mut self, shape: u8) {
        *self = Self { shape: shape & 15, ..Self::default() };
    }

    /// Whether it goes on for ever, and there and back.
    pub fn round(&self) -> (bool, bool) {
        (self.shape & 9 == 8, self.shape & 2 != 0)
    }

    pub fn shape(&self) -> u8 {
        self.shape
    }

    /// 0..=31
    pub fn level(&self) -> u8 {
        let [goes_on, up, turns, holds] = [8, 4, 2, 1].map(|b| self.shape & b != 0);
        if self.rounds > 0 && !goes_on {
            return 0;
        }
        if self.rounds > 0 && holds {
            return if up != turns { 31 } else { 0 };
        }
        if up != (turns && self.rounds % 2 == 1) { self.at } else { 31 - self.at }
    }

    /// Whether that made a difference. A period of nought counts as one.
    pub fn run(&mut self, steps: u32, period: u16) -> bool {
        let period = u32::from(period.max(1));
        self.wait += steps;
        let on = self.wait / period;
        self.wait %= period;
        if on == 0 {
            return false;
        }
        let at = u32::from(self.at) + on;
        self.at = (at % 32) as u8;
        // Whether it is the first time and whether it is an odd one is all that matters.
        self.rounds = match self.rounds + at / 32 {
            r if r > 2 => 1 + (r + 1) % 2,
            r => r,
        };
        true
    }
}

/// The noise: a register of 17 bits that is moved along.
#[derive(Clone)]
pub struct Noise(u32);

impl Default for Noise {
    fn default() -> Self {
        Self(1)
    }
}

impl Iterator for Noise {
    type Item = bool;

    fn next(&mut self) -> Option<bool> {
        self.0 = self.0 >> 1 | ((self.0 ^ self.0 >> 3) & 1) << 16;
        Some(self.0 & 1 != 0)
    }
}

/// Recorded sound, which the processor plays by writing volumes.
#[derive(Clone)]
pub struct Speech {
    pub voice: usize,
    data: Arc<[i8]>,
    pub from: usize,
    at: usize,
    /// Steps from one volume to the next.
    pub every: f64,
    wait: f64,
    begun: bool,
    /// It began in this tick.
    pub fresh: bool,
}

impl Speech {
    pub fn new(voice: usize, data: Arc<[i8]>, from: usize, every: f64) -> Self {
        Self { voice, data, from, at: from, every, wait: 0.0, begun: false, fresh: true }
    }

    fn volume(&self) -> u8 {
        // It rests at 13, which is a little less than half as loud as 15.
        self.data.get(self.at).map_or(13, |&v| v as u8 & 15)
    }

    /// Whether that made a difference.
    fn run(&mut self, steps: f64) -> bool {
        self.wait += steps;
        let on = (self.wait / self.every) as usize;
        self.wait -= on as f64 * self.every;
        self.at = (self.at + on).min(self.data.len());
        on > 0
    }
}

#[derive(Default)]
pub struct Ym {
    registers: [u8; 14],
    tones: [(u16, bool); 3],
    noise: (u8, bool, Noise),
    pub envelope: Envelope,
    pub speech: Option<Speech>,
    /// Every change of each voice, -1..=1, and when.
    levels: [Vec<(u64, f32)>; 3],
    now: [f32; 3],
    /// Nobody wants to know them. Everything goes on all the same.
    pub mute: bool,
    /// In their place: what each voice lets through in every step if its own volume is at full, 0..=1.
    pub alone: Option<[Vec<f32>; 3]>,
}

impl Ym {
    pub fn registers(&self) -> &[u8; 14] {
        &self.registers
    }

    /// All of them, but the last, which starts the envelope, only when it is written on purpose.
    pub fn write(&mut self, registers: &[u8; 14], strike: bool) {
        self.registers = *registers;
        if strike {
            self.envelope.strike(registers[13]);
        }
    }

    /// The period of a tone, in twelve bits.
    pub fn tone(&self, voice: usize) -> u16 {
        u16::from_le_bytes([self.registers[2 * voice], self.registers[2 * voice + 1] & 15])
    }

    pub fn noise(&self) -> u8 {
        self.registers[6] & 31
    }

    pub fn slope(&self) -> u16 {
        u16::from_le_bytes([self.registers[11], self.registers[12]])
    }

    /// Whether a voice lets its tone and the noise through.
    pub fn open(&self, voice: usize) -> [bool; 2] {
        [0, 3].map(|n| self.registers[7] >> (n + voice) & 1 == 0)
    }

    /// Whether tone and noise let anything through a voice at this moment.
    fn passes(&self, voice: usize) -> bool {
        let [tone, noise] = self.open(voice);
        (!tone || self.tones[voice].1) && (!noise || self.noise.1)
    }

    fn mix(&mut self, at: u64) {
        let mut open = [0.0f32; 3];
        for (v, open) in open.iter_mut().enumerate() {
            if !self.passes(v) {
                continue;
            }
            let volume = self.registers[8 + v];
            let alone = loudness(match &self.speech {
                Some(s) if s.voice == v => step(s.volume()),
                _ if volume & 16 != 0 => self.envelope.level(),
                _ => step(volume),
            });
            // What it takes to be that loud with nobody else there.
            *open = alone / (3.0 - alone);
        }
        // Each voice pulls the pin up through as much as its volume lets through, and one resistor pulls it down.
        let share = 2.0 * 5.0 / 3.0 / (1.0 + open.iter().sum::<f32>());
        for ((levels, now), open) in self.levels.iter_mut().zip(&mut self.now).zip(open) {
            let level = open * share;
            if level != *now {
                levels.push((at, level));
                *now = level;
            }
        }
    }

    /// The next `steps` steps. The registers stay as they are.
    pub fn run(&mut self, steps: u64) {
        if let Some(s) = &mut self.speech {
            s.fresh = !std::mem::replace(&mut s.begun, true);
        }
        let slope = self.slope();
        let tones = [0, 1, 2].map(|v| self.tone(v).max(1));
        let noise = 2 * self.noise().max(1);
        if self.mute && self.alone.is_none() {
            self.envelope.run(steps as u32, slope);
            for ((count, high), period) in self.tones.iter_mut().zip(tones) {
                let all = u64::from((*count).min(period - 1)) + steps;
                (*count, *high) = ((all % u64::from(period)) as u16, *high != (all / u64::from(period) % 2 == 1));
            }
            let all = u64::from(self.noise.0.min(noise - 1)) + steps;
            self.noise.0 = (all % u64::from(noise)) as u8;
            for _ in 0..all / u64::from(noise) {
                self.noise.1 = self.noise.2.next().unwrap_or_default();
            }
            if let Some(s) = &mut self.speech {
                s.run(steps as f64);
            }
            return;
        }
        let mut alone = self.alone.take();
        if let Some(a) = &mut alone {
            a.iter_mut().for_each(Vec::clear);
        }
        let mut moved = true;
        let mut now = [0.0; 3];
        for at in 0..steps {
            if moved {
                match &alone {
                    None => self.mix(at),
                    Some(_) => {
                        let shape = loudness(self.envelope.level());
                        now = [0, 1, 2].map(|v| if !self.passes(v) { 0.0 } else if self.registers[8 + v] & 16 != 0 { shape } else { 1.0 });
                    }
                }
            }
            if let Some(a) = &mut alone {
                a.iter_mut().zip(now).for_each(|(a, now)| a.push(now));
            }
            moved = self.envelope.run(1, slope);
            for ((count, high), period) in self.tones.iter_mut().zip(tones) {
                *count += 1;
                if *count >= period {
                    (*count, *high, moved) = (0, !*high, true);
                }
            }
            self.noise.0 += 1;
            if self.noise.0 >= noise {
                self.noise.0 = 0;
                self.noise.1 = self.noise.2.next().unwrap_or_default();
                moved = true;
            }
            if let Some(s) = &mut self.speech {
                moved |= s.run(1.0);
            }
        }
        self.alone = alone;
    }

    pub fn levels(&mut self) -> Vec<Vec<(u64, f32)>> {
        self.levels.iter_mut().map(std::mem::take).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A second of one voice, one value for each step.
    fn play(registers: [u8; 14]) -> Vec<f32> {
        let mut ym = Ym::default();
        ym.write(&registers, true);
        let mut out = Vec::new();
        let mut now = 0.0;
        for _ in 0..50 {
            ym.run(PICTURE);
            let levels = ym.levels().swap_remove(0);
            let mut next = levels.into_iter().peekable();
            for at in 0..PICTURE {
                while let Some((_, l)) = next.next_if(|n| n.0 == at) {
                    now = l;
                }
                out.push(now);
            }
        }
        out
    }

    fn ups(x: &[f32]) -> usize {
        x.windows(2).filter(|w| w[0] < w[1]).count()
    }

    #[test]
    fn tones_have_the_right_pitch() {
        // 2,002,653 Hz / 16 / 284 is an A.
        let x = play([28, 1, 0, 0, 0, 0, 0, 0b111_110, 15, 0, 0, 0, 0, 0]);
        assert!((440..=441).contains(&ups(&x)), "{}", ups(&x));
        let high = x.iter().filter(|&&v| v > 0.0).count() as f64 / x.len() as f64;
        assert!((high - 0.5).abs() < 0.01, "{high}");
    }

    #[test]
    fn noise_is_even_and_as_fast_as_it_should_be() {
        let x = play([0, 0, 0, 0, 0, 0, 10, 0b110_111, 15, 0, 0, 0, 0, 0]);
        // It moves on every 160 clocks, and one time in four it goes up.
        let want = 2_002_653.0 / 160.0 / 4.0;
        assert!((ups(&x) as f64 / want - 1.0).abs() < 0.05, "{} and not {want}", ups(&x));
        assert_eq!(Noise::default().take(1 << 17).filter(|&b| b).count(), 1 << 16);
    }

    #[test]
    fn envelopes_have_their_shapes() {
        let shapes: [(u8, [u8; 6]); 8] = [
            // At the beginning and the end of the first three rounds.
            (0, [31, 0, 0, 0, 0, 0]), (4, [0, 31, 0, 0, 0, 0]), (8, [31, 0, 31, 0, 31, 0]), (10, [31, 0, 0, 31, 31, 0]),
            (11, [31, 0, 31, 31, 31, 31]), (12, [0, 31, 0, 31, 0, 31]), (13, [0, 31, 31, 31, 31, 31]), (14, [0, 31, 31, 0, 0, 31]),
        ];
        for (shape, want) in shapes {
            let mut e = Envelope::default();
            e.strike(shape);
            let mut got = Vec::new();
            for _ in 0..3 {
                got.push(e.level());
                e.run(31 * 7, 7);
                got.push(e.level());
                e.run(7, 7);
            }
            assert_eq!(got, want, "shape {shape}");
        }
        // One round is 256 periods of the clock.
        let x = play([0, 0, 0, 0, 0, 0, 0, 0b111_111, 16, 0, 0, 0, 1, 8]);
        assert!((ups(&x) as f64 - 2_002_653.0 / 256.0 / 256.0).abs() < 1.1, "{}", ups(&x));
    }

    /// Passing over a stretch unheard must not change what comes after it.
    #[test]
    fn it_goes_on_while_nobody_listens() {
        let registers = [101, 0, 33, 1, 250, 0, 9, 0b010_100, 15, 16, 12, 57, 0, 10];
        let [heard, passed] = [false, true].map(|mute| {
            let mut ym = Ym::default();
            ym.write(&registers, true);
            ym.run(PICTURE);
            ym.levels();
            ym.mute = mute;
            (0..7).for_each(|_| ym.run(PICTURE));
            // A tone that gets much shorter in the meantime.
            ym.write(&[7, 0, 33, 1, 250, 0, 3, 0b010_100, 15, 16, 12, 57, 0, 10], false);
            (0..3).for_each(|_| ym.run(PICTURE));
            ym.levels();
            ym.mute = false;
            ym.run(PICTURE);
            // At the beginning it tells the level once more.
            ym.levels().into_iter().map(|l| l.into_iter().filter(|l| l.0 > 0).collect::<Vec<_>>()).collect::<Vec<_>>()
        });
        assert_eq!(heard, passed);
    }

    #[test]
    fn loud_voices_leave_less_room() {
        let top = |volumes: [u8; 3]| {
            let mut ym = Ym::default();
            ym.write(&[0, 0, 0, 0, 0, 0, 0, 0b111_111, volumes[0], volumes[1], volumes[2], 0, 0, 0], false);
            ym.run(1);
            ym.levels().iter().filter_map(|l| Some(l.last()?.1)).sum::<f32>()
        };
        let [one, two, three] = [[15, 0, 0], [15, 15, 0], [15, 15, 15]].map(top);
        assert!((three - 2.0).abs() < 1e-5 && one * 2.0 > two && two + one > three && two > one, "{one} {two} {three}");
        // Measured on a real Atari ST by Paulo Simoes, against one voice at 15.
        for (volumes, measured) in [([14, 0, 0], 0.665), ([13, 0, 0], 0.425), ([10, 0, 0], 0.149), ([5, 0, 0], 0.0244), ([15, 10, 0], 1.048), ([13, 13, 0], 0.780), ([10, 10, 10], 0.409), ([15, 15, 0], 1.607), ([15, 15, 15], 1.889)] {
            let off = 20.0 * (top(volumes) / one / measured).log10();
            assert!(off.abs() < 1.0, "{volumes:?}: {off} dB");
        }
    }
}
