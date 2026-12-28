//! The Yamaha YM3812 (OPL2), the synthesizer on the AdLib and Sound Blaster cards that Scream Tracker 3 plays its
//! AdLib instruments on. `Opl` is the chip number for number, after opl2.c in st3play by Olav Sorensen (BSD-3), which
//! comes from the Opal of Reality Adlib Tracker with fixes from OpenMPT (see licenses/README.md). `Fm` plays the same voices without what was wrong with the chip.
use crate::Audible;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

/// The clock of the card, one frame of all channels each 288 beats of it: about 49716 Hz.
pub const RATE: f64 = 157_500_000.0 / 11.0 / 288.0;
pub const CHANNELS: usize = 9;

/// How often the fast rates between two powers of two pause. A 1 halves the step.
const PAUSES: [[u8; 8]; 4] = [[1, 0, 1, 0, 1, 0, 1, 0], [1, 0, 1, 0, 0, 0, 1, 0], [1, 0, 0, 0, 1, 0, 0, 0], [1, 0, 0, 0, 0, 0, 0, 0]];

/// Powers of two in the ROM, 1024 already added.
#[rustfmt::skip]
const POWER: [u16; 256] = [
    2042, 2037, 2031, 2026, 2020, 2015, 2010, 2004, 1999, 1993, 1988, 1983, 1977, 1972, 1966, 1961,
    1956, 1951, 1945, 1940, 1935, 1930, 1924, 1919, 1914, 1909, 1904, 1898, 1893, 1888, 1883, 1878,
    1873, 1868, 1863, 1858, 1853, 1848, 1843, 1838, 1833, 1828, 1823, 1818, 1813, 1808, 1803, 1798,
    1794, 1789, 1784, 1779, 1774, 1769, 1765, 1760, 1755, 1750, 1746, 1741, 1736, 1732, 1727, 1722,
    1717, 1713, 1708, 1704, 1699, 1694, 1690, 1685, 1681, 1676, 1672, 1667, 1663, 1658, 1654, 1649,
    1645, 1640, 1636, 1631, 1627, 1623, 1618, 1614, 1609, 1605, 1601, 1596, 1592, 1588, 1584, 1579,
    1575, 1571, 1566, 1562, 1558, 1554, 1550, 1545, 1541, 1537, 1533, 1529, 1525, 1520, 1516, 1512,
    1508, 1504, 1500, 1496, 1492, 1488, 1484, 1480, 1476, 1472, 1468, 1464, 1460, 1456, 1452, 1448,
    1444, 1440, 1436, 1433, 1429, 1425, 1421, 1417, 1413, 1409, 1406, 1402, 1398, 1394, 1391, 1387,
    1383, 1379, 1376, 1372, 1368, 1364, 1361, 1357, 1353, 1350, 1346, 1342, 1339, 1335, 1332, 1328,
    1324, 1321, 1317, 1314, 1310, 1307, 1303, 1300, 1296, 1292, 1289, 1286, 1282, 1279, 1275, 1272,
    1268, 1265, 1261, 1258, 1255, 1251, 1248, 1244, 1241, 1238, 1234, 1231, 1228, 1224, 1221, 1218,
    1214, 1211, 1208, 1205, 1201, 1198, 1195, 1192, 1188, 1185, 1182, 1179, 1176, 1172, 1169, 1166,
    1163, 1160, 1157, 1154, 1150, 1147, 1144, 1141, 1138, 1135, 1132, 1129, 1126, 1123, 1120, 1117,
    1114, 1111, 1108, 1105, 1102, 1099, 1096, 1093, 1090, 1087, 1084, 1081, 1078, 1075, 1072, 1069,
    1066, 1064, 1061, 1058, 1055, 1052, 1049, 1046, 1044, 1041, 1038, 1035, 1032, 1030, 1027, 1024,
];

/// The first quarter of a sine as an attenuation, 256 for each halving.
#[rustfmt::skip]
const SINE: [u16; 256] = [
    2137, 1731, 1543, 1419, 1326, 1252, 1190, 1137, 1091, 1050, 1013, 979, 949, 920, 894, 869,
    846, 825, 804, 785, 767, 749, 732, 717, 701, 687, 672, 659, 646, 633, 621, 609,
    598, 587, 576, 566, 556, 546, 536, 527, 518, 509, 501, 492, 484, 476, 468, 461,
    453, 446, 439, 432, 425, 418, 411, 405, 399, 392, 386, 380, 375, 369, 363, 358,
    352, 347, 341, 336, 331, 326, 321, 316, 311, 307, 302, 297, 293, 289, 284, 280,
    276, 271, 267, 263, 259, 255, 251, 248, 244, 240, 236, 233, 229, 226, 222, 219,
    215, 212, 209, 205, 202, 199, 196, 193, 190, 187, 184, 181, 178, 175, 172, 169,
    167, 164, 161, 159, 156, 153, 151, 148, 146, 143, 141, 138, 136, 134, 131, 129,
    127, 125, 122, 120, 118, 116, 114, 112, 110, 108, 106, 104, 102, 100, 98, 96,
    94, 92, 91, 89, 87, 85, 83, 82, 80, 78, 77, 75, 74, 72, 70, 69,
    67, 66, 64, 63, 62, 60, 59, 57, 56, 55, 53, 52, 51, 49, 48, 47,
    46, 45, 43, 42, 41, 40, 39, 38, 37, 36, 35, 34, 33, 32, 31, 30,
    29, 28, 27, 26, 25, 24, 23, 23, 22, 21, 20, 20, 19, 18, 17, 17,
    16, 15, 15, 14, 13, 13, 12, 12, 11, 10, 10, 9, 9, 8, 8, 7,
    7, 7, 6, 6, 5, 5, 5, 4, 4, 4, 3, 3, 3, 2, 2, 2,
    2, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0,
];

/// How much softer high notes are, by octave and the four highest bits of the frequency.
#[rustfmt::skip]
const KEY_LEVEL: [u8; 128] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 8, 12, 16, 20, 24, 28, 32,
    0, 0, 0, 0, 0, 12, 20, 28, 32, 40, 44, 48, 52, 56, 60, 64,
    0, 0, 0, 20, 32, 44, 52, 60, 64, 72, 76, 80, 84, 88, 92, 96,
    0, 0, 32, 52, 64, 76, 84, 92, 96, 104, 108, 112, 116, 120, 124, 128,
    0, 32, 64, 84, 96, 108, 116, 124, 128, 136, 140, 144, 148, 152, 156, 160,
    0, 64, 96, 116, 128, 140, 148, 156, 160, 168, 172, 176, 180, 184, 188, 192,
    0, 96, 128, 148, 160, 172, 180, 188, 192, 200, 204, 208, 212, 216, 220, 224,
];
const KEY_LEVEL_SHIFT: [u8; 4] = [8, 1, 2, 0];

/// Twice the multiplier.
const TIMES: [u32; 16] = [1, 2, 4, 6, 8, 10, 12, 14, 16, 18, 20, 20, 24, 24, 30, 30];

/// The envelope is at its softest.
const SOFTEST: i16 = 0x1ff;
/// Clocks around for the tremolo, and for each of the eight steps of the vibrato.
const TREMOLO: u16 = 13440;
const VIBRATO: u16 = 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Off,
    Attack,
    Decay,
    Sustain,
    Release,
}

/// How fast an envelope moves: `add`, or half of it, whenever the lowest `shift` bits of the clock are zero.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Pace {
    rate: u8,
    shift: u8,
    add: u16,
    pauses: u8,
}

impl Pace {
    fn new(rate: u8, key: u8) -> Self {
        let all = rate * 4 + key;
        let high = all >> 2;
        Self { rate, shift: 12u8.saturating_sub(high), add: 1 << high.saturating_sub(12), pauses: all & 3 }
    }

    fn mask(self) -> u16 {
        (1 << self.shift) - 1
    }

    fn at(self, clock: u16) -> u16 {
        if self.rate == 0 || clock & self.mask() != 0 { 0 } else { self.add >> PAUSES[usize::from(self.pauses)][usize::from(clock >> self.shift & 7)] }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Operator {
    key: bool,
    /// Key-scaled rates, held at the sustain level for as long as the key is, and the two kinds of low frequency.
    quicker: bool,
    held: bool,
    tremolo: bool,
    vibrato: bool,
    times: u32,
    wave: u8,
    loudness: u16,
    key_shift: u8,
    key_level: u16,
    /// Attack, decay and release.
    pace: [Pace; 3],
    sustain: i16,
    stage: Stage,
    level: i16,
    phase: u32,
    last: [i16; 2],
}

/// What all channels share.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Clocks {
    clock: u16,
    tremolo: u16,
    /// What the tremolo takes away in this frame. A new depth is only heard from the next one on.
    softer: u16,
    vibrato: u16,
    vibrato_step: u16,
    deep_tremolo: bool,
    deep_vibrato: bool,
}

#[derive(Debug, Clone, PartialEq)]
struct Channel {
    frequency: u16,
    octave: u8,
    /// By how much the last two outputs of the first operator are shifted down before they turn its phase. 0 is none.
    feedback: u8,
    additive: bool,
    operators: [Operator; 2],
    /// Keyed on since the last shot.
    start: bool,
}

/// The chip, bit for bit.
#[derive(Debug, Clone, PartialEq)]
pub struct Opl {
    channels: [Channel; CHANNELS],
    clocks: Clocks,
    /// Which bit of the frequency counts as half an octave for the key-scaled rates.
    split: bool,
    /// Which channels go into the sum.
    pub heard: Audible,
}

impl Clocks {
    fn tremolo_at(self) -> u16 {
        self.tremolo.min(TREMOLO - self.tremolo) >> if self.deep_tremolo { 8 } else { 10 }
    }

    fn pass(&mut self, frames: usize) {
        if frames == 0 {
            return;
        }
        self.clock = self.clock.wrapping_add(frames as u16);
        self.tremolo = ((usize::from(self.tremolo) + frames) % usize::from(TREMOLO)) as u16;
        self.softer = self.tremolo_at();
        let vibrato = usize::from(self.vibrato) + frames;
        self.vibrato = (vibrato % usize::from(VIBRATO)) as u16;
        self.vibrato_step = ((usize::from(self.vibrato_step) + vibrato / usize::from(VIBRATO)) & 7) as u16;
    }
}

impl Operator {
    fn new() -> Self {
        Self { key: false, quicker: false, held: false, tremolo: false, vibrato: false, times: 1, wave: 0, loudness: 0, key_shift: 0, key_level: 0, pace: [Pace::new(0, 0); 3], sustain: 0, stage: Stage::Off, level: SOFTEST, phase: 0, last: [0; 2] }
    }

    fn set_key(&mut self, on: bool) {
        if self.key == on {
            return;
        }
        self.key = on;
        if on {
            self.phase = 0;
            // The fastest attack takes no time at all.
            if self.pace[0].rate == 15 { (self.stage, self.level) = (Stage::Decay, 0) } else { self.stage = Stage::Attack }
        } else if self.stage != Stage::Off {
            self.stage = Stage::Release;
        }
    }

    fn turn(&self, step: u32, vibrato: i32) -> u32 {
        (if self.vibrato { step.wrapping_add_signed(vibrato) } else { step }).wrapping_mul(self.times) >> 1
    }

    /// The pace of the stage it is in, or none if it stays where it is.
    fn pace(&self) -> Option<Pace> {
        match self.stage {
            Stage::Off => None,
            Stage::Attack => Some(self.pace[0]),
            Stage::Decay => Some(self.pace[1]),
            Stage::Sustain if self.held => None,
            Stage::Sustain | Stage::Release => Some(self.pace[2]),
        }
    }

    /// One clock of the envelope.
    fn evolve(&mut self, clock: u16) {
        let Some(add) = self.pace().map(|p| p.at(clock)) else { return };
        match self.stage {
            Stage::Attack => {
                // With an instant attack that is chosen too late, this goes round in circles. So it did.
                self.level = self.level.wrapping_add(((i32::from(add) * !i32::from(self.level)) >> 3) as i16);
                if self.level <= 0 {
                    (self.stage, self.level) = (Stage::Decay, 0);
                }
            }
            Stage::Decay => {
                self.level = self.level.wrapping_add(add as i16);
                if self.level >= self.sustain {
                    (self.stage, self.level) = (Stage::Sustain, self.sustain);
                }
            }
            _ => {
                self.level = self.level.wrapping_add(add as i16);
                if self.level >= SOFTEST {
                    (self.stage, self.level) = (Stage::Off, SOFTEST);
                }
            }
        }
    }

    /// The same as `evolve` many times, but from one clock on which something may happen to the next.
    fn pass(&mut self, clock: u16, frames: usize) {
        let mut done = 0;
        while done < frames && self.stage != Stage::Off {
            let stage = self.stage;
            self.evolve(clock.wrapping_add(done as u16));
            done += 1;
            if self.stage == stage {
                match self.pace().filter(|p| p.rate > 0) {
                    Some(p) => done += usize::from(clock.wrapping_add(done as u16).wrapping_neg() & p.mask()),
                    None => break,
                }
            }
        }
    }

    fn output(&mut self, clocks: &Clocks, step: u32, vibrato: i32, mut turned: i32, feedback: u8) -> i16 {
        self.phase = self.phase.wrapping_add(self.turn(step, vibrato));
        let level = (self.level as u16).wrapping_add(self.loudness + self.key_level + if self.tremolo { clocks.softer } else { 0 }) << 3;
        self.evolve(clocks.clock);
        if self.stage == Stage::Off {
            self.last = [0; 2];
            return 0;
        }
        if feedback != 0 {
            turned += (i32::from(self.last[0]) + i32::from(self.last[1])) >> feedback;
        }
        let phase = (self.phase >> 10) as u16;
        let phase = phase.wrapping_add(turned as u16);
        let (back, second) = (phase & 0x100 != 0, phase & 0x200 != 0);
        let silent = match self.wave {
            1 => second,
            3 => back,
            _ => false,
        };
        let sine = if silent { 0x1000 } else { SINE[usize::from(phase as u8 ^ if back { 0xff } else { 0 })] };
        let mix = sine.wrapping_add(level).min(0x1fff);
        let v = (u32::from(POWER[usize::from(mix & 0xff)]) >> (mix >> 8)) as i16 * 2;
        let v = if self.wave == 0 && second { !v } else { v };
        self.last = [v, self.last[0]];
        v
    }
}

impl Channel {
    fn step(&self) -> u32 {
        u32::from(self.frequency) << self.octave
    }

    fn set_paces(&mut self, split: bool) {
        let key = self.octave << 1 | (self.frequency >> if split { 9 } else { 8 } & 1) as u8;
        for o in &mut self.operators {
            o.pace = o.pace.map(|p| Pace::new(p.rate, if o.quicker { key } else { key >> 2 }));
            if o.pace[0].rate == 15 {
                o.pace[0].add = 0xfff;
            }
        }
    }

    /// Not done when only the lower bits of the frequency change, though they count.
    fn set_key_level(&mut self, operator: usize) {
        let level = KEY_LEVEL[usize::from(self.octave) << 4 | usize::from(self.frequency >> 6)];
        let o = &mut self.operators[operator];
        o.key_level = u16::from(level) >> o.key_shift;
    }

    /// How far the vibrato bends the step at its full extent.
    fn bend(&self, clocks: &Clocks) -> i32 {
        i32::from(self.frequency >> 7) >> u8::from(!clocks.deep_vibrato)
    }

    fn vibrato(&self, clocks: &Clocks) -> i32 {
        let step = clocks.vibrato_step;
        if step & 3 == 0 {
            return 0;
        }
        let v = self.bend(clocks) >> (step & 1) << self.octave;
        if step & 4 != 0 { -v } else { v }
    }

    fn output(&mut self, clocks: &Clocks) -> i16 {
        let (step, vibrato) = (self.step(), self.vibrato(clocks));
        let [a, b] = &mut self.operators;
        let first = a.output(clocks, step, vibrato, 0, self.feedback);
        if self.additive { first + b.output(clocks, step, vibrato, 0, 0) } else { b.output(clocks, step, vibrato, first.into(), 0) }
    }
}

impl Default for Opl {
    fn default() -> Self {
        Self::new()
    }
}

impl Opl {
    pub fn new() -> Self {
        let channel = Channel { frequency: 0, octave: 0, feedback: 0, additive: false, operators: [Operator::new(), Operator::new()], start: false };
        Self { channels: std::array::from_fn(|_| channel.clone()), clocks: Clocks::default(), split: false, heard: Audible::ALL }
    }

    pub fn write(&mut self, register: u8, value: u8) {
        match register {
            0xbd => (self.clocks.deep_tremolo, self.clocks.deep_vibrato) = (value & 0x80 != 0, value & 0x40 != 0),
            0x08 => {
                self.split = value & 0x40 != 0;
                for c in &mut self.channels {
                    c.set_paces(self.split);
                    (0..2).for_each(|i| c.set_key_level(i));
                }
            }
            0xa0..=0xcf => {
                let Some(c) = self.channels.get_mut(usize::from(register & 15)) else { return };
                match register >> 4 {
                    0xa => c.frequency = c.frequency & 0x300 | u16::from(value),
                    0xb => {
                        let on = value & 0x20 != 0;
                        c.start |= on && !c.operators[0].key;
                        c.operators.iter_mut().for_each(|o| o.set_key(on));
                        (c.octave, c.frequency) = (value >> 2 & 7, c.frequency & 0xff | u16::from(value & 3) << 8);
                        c.set_paces(self.split);
                        (0..2).for_each(|i| c.set_key_level(i));
                    }
                    _ => {
                        let feedback = value >> 1 & 7;
                        (c.feedback, c.additive) = (if feedback == 0 { 0 } else { 9 - feedback }, value & 1 != 0);
                    }
                }
            }
            0x20..=0x9f | 0xe0..=0xff => {
                let (row, column) = (usize::from(register >> 3 & 3), usize::from(register & 7));
                if row > 2 || column > 5 {
                    return;
                }
                let (c, i) = (&mut self.channels[row * 3 + column % 3], column / 3);
                let o = &mut c.operators[i];
                match register >> 5 {
                    1 => {
                        (o.tremolo, o.vibrato, o.held, o.quicker) = (value & 0x80 != 0, value & 0x40 != 0, value & 0x20 != 0, value & 0x10 != 0);
                        o.times = TIMES[usize::from(value & 15)];
                        c.set_paces(self.split);
                    }
                    2 => {
                        (o.key_shift, o.loudness) = (KEY_LEVEL_SHIFT[usize::from(value >> 6)], u16::from(value & 0x3f) << 2);
                        c.set_key_level(i);
                    }
                    3 => {
                        (o.pace[0].rate, o.pace[1].rate) = (value >> 4, value & 15);
                        c.set_paces(self.split);
                    }
                    4 => {
                        let level = i16::from(value >> 4);
                        (o.sustain, o.pace[2].rate) = (if level < 15 { level } else { 31 } << 4, value & 15);
                        c.set_paces(self.split);
                    }
                    _ => o.wave = value & 3,
                }
            }
            _ => {}
        }
    }

    /// Appends the sum of all channels, as it is before the high-pass filter, and each channel by itself, 1 being 32768.
    pub fn run(&mut self, frames: usize, mixed: &mut Vec<i16>, alone: &mut [Vec<f32>]) {
        for _ in 0..frames {
            let mut sum = 0;
            for (i, c) in self.channels.iter_mut().enumerate() {
                let v = c.output(&self.clocks);
                sum += if self.heard.has(i) { i32::from(v) } else { 0 };
                if let Some(a) = alone.get_mut(i) {
                    a.push(f32::from(v) / 32768.0);
                }
            }
            mixed.push(sum.clamp(-0x8000, 0x7fff) as i16);
            self.clocks.pass(1);
        }
    }

    /// Everything is afterwards as it would be after `run`, except what the feedback remembers.
    pub fn skip(&mut self, frames: usize) {
        for c in &mut self.channels {
            let mut clocks = self.clocks;
            let mut left = frames;
            while left > 0 {
                let n = left.min(usize::from(VIBRATO - clocks.vibrato));
                let (step, vibrato) = (c.step(), c.vibrato(&clocks));
                for o in &mut c.operators {
                    o.phase = o.phase.wrapping_add(o.turn(step, vibrato).wrapping_mul(n as u32));
                }
                clocks.pass(n);
                left -= n;
            }
            for o in &mut c.operators {
                o.pass(self.clocks.clock, frames);
                o.last = [0; 2];
            }
        }
        self.clocks.pass(frames);
    }
}

/// The card lets nothing below about 3 Hz through: a capacitor and a resistor on the Sound Blaster 1.0.
#[derive(Debug, Clone)]
pub struct HighPass {
    slow: f32,
    keep: f32,
    take: f32,
}

impl HighPass {
    pub fn new(rate: f64) -> Self {
        let keep = (-std::f64::consts::TAU * 3.18309886184 / rate).exp() as f32;
        Self { slow: 0.0, keep, take: 1.0 - keep }
    }

    pub fn next(&mut self, v: f32) -> f32 {
        self.slow = v * self.take + self.slow * self.keep;
        v - self.slow
    }
}

/// How loud an operator gets, in turns of the phase of the one it bends: 4085 of 1024. The sum of all channels takes
/// 32768 for 1, so that 32 turns are full scale.
const TURNS: f64 = 4085.0 / 1024.0;
const FULL: f32 = 1.0 / 32.0;
/// An envelope that has ended.
const GONE: f64 = SOFTEST as f64;
/// Clocks over which levels that a register changed at once get to where they are going, and over which the last note
/// makes room for the next: 1.3 milliseconds.
const GLIDE: f64 = 64.0;
/// Where feedback turns a tone into noise, as the peak bend in radians, for each waveform. From the first on, the voice
/// is mixed with one that is made at the rate of the chip, and from the second on it is all there is.
const NOISE: [[f32; 2]; 4] = [[3.7, 4.05], [4.2, 4.7], [2.2, 2.6], [3.3, 3.8]];
/// Inner samples for each clock of the chip, and how many it is from 300 kHz on: enough for what folds back to have died
/// out. A whole number, as what feedback looks back on is then there, and not between two samples: it can make so much
/// of the smallest error that a tone gets softer and noisy.
const FINE: usize = 8;
const FINER: usize = 16;
/// Everything is computed in blocks of this many clocks, 0.08 milliseconds, and levels are lines from one end of them to
/// the other.
const BLOCK: usize = 4;
const MOST: usize = BLOCK * FINER;
/// More than twice the clock of the chip, which is as far as feedback looks back.
const PAST: usize = 2 * FINER + 4;
/// How many samples of the chip the filter takes that puts others between them, and how many places between two inner
/// samples the filter knows that takes those of the output from them.
const TAPS: usize = 32;
const PHASES: usize = 32;
/// A break of less than this, in turns, is not worth following.
const FAINT: f32 = 0.00001;
/// Nothing is taken to change faster than this, in turns per sample, where it breaks: what does is runaway feedback, gone
/// again before the next sample, and to follow it would only make it louder.
const STEEP: f32 = 0.25;

/// One of the two operators, as far as it can be told in a few words.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Part {
    /// Frequency over that of the channel.
    pub times: f64,
    /// 0 is a sine, 1 its upper half, 2 its absolute value, 3 the rising quarters of that.
    pub wave: u8,
    /// Attenuation by the envelope, the output level and the key scale, in dB. The tremolo is not in it.
    pub softer: f64,
    pub on: bool,
}

/// One channel at the beginning of a tick, with all that decides how it goes on until a register changes.
#[derive(Debug, Clone)]
pub struct Shot {
    /// Keyed on since the last shot was taken.
    pub start: bool,
    /// Without multipliers and vibrato.
    pub hz: f64,
    /// Both operators are heard. Otherwise the first bends the phase of the second.
    pub additive: bool,
    /// How far the first operator bends its own phase at full level, in radians.
    pub feedback: f64,
    pub parts: [Part; 2],
    channel: Channel,
    clocks: Clocks,
}

impl Shot {
    /// Whether it goes on as it is until a register changes: no envelope moves, and nothing trembles.
    pub fn holds(&self) -> bool {
        self.channel.operators.iter().all(|o| o.pace().is_none() && (o.stage == Stage::Off || !o.tremolo && !o.vibrato))
    }
}

impl Opl {
    /// To be taken once per tick, after its registers are written and before `run` or `skip`. None if nothing is heard.
    pub fn shot(&mut self, channel: usize) -> Option<Shot> {
        let c = self.channels.get_mut(channel)?;
        let on = c.operators.each_ref().map(|o| o.stage != Stage::Off);
        if !on[1] && !(c.additive && on[0]) {
            return None;
        }
        let part = |o: &Operator| Part { times: f64::from(o.times) / 2.0, wave: o.wave, softer: f64::from(o.level as u16 + o.loudness + o.key_level) * 6.0206 / 32.0, on: o.stage != Stage::Off };
        let feedback = if c.feedback == 0 { 0.0 } else { std::f64::consts::TAU * TURNS * 2.0 / f64::from(1 << c.feedback) };
        let shot = Shot { start: c.start, hz: f64::from(c.step()) * RATE / f64::from(1 << 20), additive: c.additive, feedback, parts: c.operators.each_ref().map(part), channel: c.clone(), clocks: self.clocks };
        c.start = false;
        Some(shot)
    }
}

/// A number on its way to another.
#[derive(Debug, Clone, Copy, Default)]
struct Glide {
    now: f64,
    to: f64,
    left: f64,
}

impl Glide {
    fn aim(&mut self, to: f64, at_once: bool) {
        *self = if at_once { Self { now: to, to, left: 0.0 } } else { Self { now: self.now, to, left: GLIDE } };
    }

    fn pass(&mut self, clocks: f64) -> f64 {
        self.now = if clocks >= self.left { self.to } else { self.now + (self.to - self.now) * clocks / self.left };
        self.left = (self.left - clocks).max(0.0);
        self.now
    }
}

/// An operator of a voice that is being played.
#[derive(Debug, Clone)]
struct Line {
    /// The one on the chip. It is as far as the change that is `next`, `done` clocks into the tick.
    ahead: Operator,
    done: usize,
    /// Where the envelope comes from and where it goes, in a line: when, and how soft.
    from: (f64, f64),
    to: (f64, f64),
    /// The last change on the way, and the next one, never if there is none.
    changed: f64,
    next: (f64, f64),
    /// Output level and key scale, and how much of the tremolo it takes.
    fixed: Glide,
    trembles: Glide,
    /// The envelope, and all of it together, when last asked for.
    level: f64,
    softer: f64,
    /// At the end of the last block, in turns.
    gain: f32,
    phase: f64,
    /// All that turned it included, at the last two samples, the newest first. NaN if there was none, or if it broke
    /// between them.
    before: [f32; 2],
}

/// A place where a waveform jumps or has a corner: after sample `at` - 1 of the block and before `at`.
#[derive(Debug, Clone, Copy)]
struct Edge {
    at: usize,
    part: f32,
    value: [f32; 2],
    /// Per sample.
    slope: [f32; 2],
}

/// A break in what the first operator did, which its feedback has still to repeat: how many samples after the beginning
/// of the stretch, so before it, how high it is, and how much steeper it goes on.
#[derive(Debug, Clone, Copy)]
struct Echo {
    at: f32,
    jump: f32,
    corner: f32,
}

impl Echo {
    /// How much higher it is at `when` than it would be without the break.
    fn step(&self, when: f32) -> f32 {
        self.jump + self.corner * (when - self.at)
    }
}

/// The sum of what was there one and two clocks before `t`, and how fast it changes: `past` twice, each time a cubic
/// through four samples. What is behind a break is moved to where it would be without it. The echoes are from either
/// way, with the number of clocks and when they are heard; the first `gone` have been.
fn echoed(past: &[f32], clock: usize, echoes: &[(usize, f32, Echo)], t: f32, gone: usize) -> (f32, f32) {
    let mut sum = (0.0, 0.0);
    for clocks in [1, 2] {
        let there = t - (clocks * clock) as f32;
        let before = there.ceil() - 1.0;
        let from = (past.len() as i32 + before as i32 - 1) as usize;
        for (k, (part, slope)) in between_four(there - before).into_iter().enumerate() {
            let when = before - 1.0 + k as f32;
            let mut v = past[from + k];
            for (i, (_, _, e)) in echoes.iter().enumerate().filter(|(_, e)| e.0 == clocks) {
                if i < gone && when < e.at {
                    v += e.step(when);
                } else if i >= gone && when >= e.at {
                    v -= e.step(when);
                }
            }
            sum = (sum.0 + part * v, sum.1 + slope * v);
        }
    }
    sum
}

/// What to take of each of four samples for the place this far from the second to the third, and for how steep it is there.
fn between_four(x: f32) -> [(f32, f32); 4] {
    let (a, b, c, s) = (x + 1.0, x - 1.0, x - 2.0, 3.0 * x * x);
    [(-x * b * c / 6.0, (6.0 * x - s - 2.0) / 6.0), (a * b * c / 2.0, (s - 4.0 * x - 1.0) / 2.0), (-a * x * c / 2.0, (2.0 * x + 2.0 - s) / 2.0), (a * x * b / 6.0, (s - 1.0) / 6.0)]
}

impl Line {
    fn new() -> Self {
        Self { ahead: Operator::new(), done: 0, from: (0.0, GONE), to: (f64::INFINITY, GONE), changed: 0.0, next: (f64::INFINITY, GONE), fixed: Glide::default(), trembles: Glide::default(), level: GONE, softer: f64::INFINITY, gain: 0.0, phase: 0.0, before: [f32::NAN; 2] }
    }

    /// The next change of the envelope.
    fn change(&mut self, clock: u16) -> (f64, f64) {
        let level = self.ahead.level;
        while let Some(pace) = self.ahead.pace().filter(|p| p.rate > 0) {
            let stage = self.ahead.stage;
            self.ahead.evolve(clock.wrapping_add(self.done as u16));
            self.done += 1;
            if self.ahead.level != level {
                return (self.done as f64, self.ahead.level.into());
            }
            if self.ahead.stage == stage {
                self.done += usize::from(clock.wrapping_add(self.done as u16).wrapping_neg() & pace.mask());
            }
        }
        (f64::INFINITY, level.into())
    }

    /// The stairs of the chip become a line through the middle of each step. They are up to 48 dB high at the beginning
    /// of an attack, and may be as long as half a second.
    fn look_ahead(&mut self, clock: u16) {
        self.from = self.to;
        let (at, level) = self.next;
        if at.is_finite() {
            self.next = self.change(clock);
            self.to = (at + (self.next.0 - at).min(at - self.changed) / 2.0, level);
            self.changed = at;
        } else {
            // Nothing more happens. If a register stopped it between two steps, it still has to get to the last one.
            self.to = (if self.from.1 == level { f64::INFINITY } else { self.from.0 + GLIDE }, level);
        }
    }

    /// It may be there already without having been heard until now, as after a jump in the song.
    fn begin(&mut self, o: &Operator, clocks: &Clocks, start: bool, unheard: bool) {
        // If it was not cut short, it is between two steps, and goes on from there.
        let now = if start || unheard { o.level.into() } else { self.level };
        (self.ahead, self.done, self.to, self.changed) = (o.clone(), 0, (0.0, now), 0.0);
        self.next = self.change(clocks.clock);
        self.look_ahead(clocks.clock);
        self.fixed.aim((o.loudness + o.key_level).into(), start || unheard);
        self.trembles.aim(if !o.tremolo { 0.0 } else if clocks.deep_tremolo { 1.0 } else { 0.25 }, start || unheard);
        if start {
            (self.phase, self.before) = (f64::from(o.phase) / f64::from(1 << 20), [f32::NAN; 2]);
        }
    }

    /// The gain at `t` clocks into the tick, `passed` after the last time it was asked for.
    fn gain(&mut self, t: f64, passed: f64, clocks: &Clocks) -> f32 {
        while t >= self.to.0 {
            self.look_ahead(clocks.clock);
        }
        self.level = self.from.1 + (self.to.1 - self.from.1) * (t - self.from.0) / (self.to.0 - self.from.0);
        let trembles = self.trembles.pass(passed);
        let mut softer = if self.level >= GONE { f64::INFINITY } else { self.level } + self.fixed.pass(passed);
        if trembles > 0.0 {
            let mut around = f64::from(clocks.tremolo) + t;
            while around >= f64::from(TREMOLO) {
                around -= f64::from(TREMOLO);
            }
            // The chip cuts off what is behind the point.
            softer += trembles * (around.min(f64::from(TREMOLO) - around) / 256.0 - 0.5).max(0.0);
        }
        // Mostly nothing has happened, and powers take their time.
        if softer != self.softer {
            self.softer = softer;
            self.gain = (TURNS * halved(softer / 32.0)) as f32;
        }
        self.gain
    }

    /// Where the waveform breaks while the phase goes from one place to another before sample `at`, `gain` at that time.
    fn cross(&self, at: usize, path: Path, gain: f32, edges: &mut Vec<Edge>) {
        // There is nothing left to be smoothed. Only runaway feedback does that.
        if (path.to.1 - path.from.1).abs() > STEEP * (path.to.0 - path.from.0) {
            return;
        }
        let turning = path.turning();
        if turning > path.from.0 && turning < path.to.0 {
            let middle = (turning, path.phase(turning));
            self.cross_one_way(at, Path { to: middle, ..path }, gain, edges);
            self.cross_one_way(at, Path { from: middle, ..path }, gain, edges);
        } else {
            self.cross_one_way(at, path, gain, edges);
        }
    }

    fn cross_one_way(&self, at: usize, path: Path, gain: f32, edges: &mut Vec<Edge>) {
        let per_turn = pieces(self.ahead.wave);
        let (first, last) = (floor(path.from.1 * per_turn), floor(path.to.1 * per_turn));
        if path.to.0 <= path.from.0 {
            return;
        }
        let up = last > first;
        for edge in if up { first + 1..last + 1 } else { last + 1..first + 1 } {
            if edges.len() == edges.capacity() {
                return;
            }
            let part = path.when(edge as f32 / per_turn);
            let (speed, [below, above]) = (path.speed(part), sides(self.ahead.wave, edge));
            let (then, now) = if up { (below, above) } else { (above, below) };
            edges.push(Edge { at, part, value: [then.0 * gain, now.0 * gain], slope: [then.1 * gain * speed, now.1 * gain * speed] });
        }
    }

    /// One stretch without anything but a phase that goes on evenly and is turned by `bend` on top. `bent` is where
    /// `bend` breaks, `edges` where the result does.
    #[allow(clippy::too_many_arguments)]
    fn play(&mut self, phase: f64, turn: f64, gain: [f32; 2], bend: &[f32], bent: &[Edge], out: &mut [f32], edges: &mut Vec<Edge>) {
        let (n, wave) = (out.len(), self.ahead.wave);
        let (start, turn) = (phase as f32, turn as f32);
        let rise = (gain[1] - gain[0]) / n as f32;
        let mut at = [0.0f32; MOST];
        let at = &mut at[..n];
        for (i, (a, b)) in at.iter_mut().zip(bend).enumerate() {
            *a = start + turn * i as f32 + b;
        }
        match wave {
            0 => out.iter_mut().zip(&*at).for_each(|(o, a)| *o = sine(part(*a))),
            1 => out.iter_mut().zip(&*at).for_each(|(o, a)| *o = sine(part(*a)).max(0.0)),
            2 => out.iter_mut().zip(&*at).for_each(|(o, a)| *o = sine(part(*a)).abs()),
            _ => out.iter_mut().zip(&*at).for_each(|(o, a)| *o = quarter(*a)),
        }
        for (i, o) in out.iter_mut().enumerate() {
            *o *= gain[0] + rise * i as f32;
        }
        let mut bent = bent.iter().peekable();
        if wave == 0 && bent.peek().is_none() {
            self.before = [at[n - 1], if n > 1 { at[n - 2] } else { self.before[0] }];
            return;
        }
        let mut pieces = [0; MOST];
        pieces.iter_mut().zip(&*at).for_each(|(p, a)| *p = floor(a * self::pieces(wave)));
        let mut piece = floor(self.before[0] * self::pieces(wave));
        for (i, (&now, &next)) in at.iter().zip(&pieces).enumerate() {
            let [before, earlier] = self.before;
            let broken = bent.peek().is_some_and(|e| e.at == i);
            self.before = [now, if broken { f32::NAN } else { before }];
            let bow = now - 2.0 * before + earlier;
            // More than that is no curve, but a leap of runaway feedback.
            let bow = if broken || bow.is_nan() || bow.abs() > STEEP { 0.0 } else { bow };
            // Even if it is on the same piece again, it may have been on another in between.
            let same = wave == 0 || std::mem::replace(&mut piece, next) == next && (now - before).abs() >= 0.5 * bow.abs();
            if same && !broken {
                continue;
            }
            let gain = gain[0] + rise * i as f32;
            let mut from = (0.0, before);
            while let Some(e) = bent.next_if(|e| e.at == i) {
                if before.is_nan() {
                    continue;
                }
                let base = start + turn * (i as f32 - 1.0 + e.part);
                let (a, b) = (base + e.value[0], base + e.value[1]);
                if wave != 0 {
                    self.cross(i, Path { from, to: (e.part, a), bow }, gain, edges);
                }
                if edges.len() < edges.capacity() {
                    let ((v, d), (w, f)) = (value_and_slope(wave, a), value_and_slope(wave, b));
                    edges.push(Edge { at: i, part: e.part, value: [v * gain, w * gain], slope: [d * gain * (turn + e.slope[0].clamp(-STEEP, STEEP)), f * gain * (turn + e.slope[1].clamp(-STEEP, STEEP))] });
                }
                from = (e.part, b);
            }
            if wave != 0 && !before.is_nan() {
                self.cross(i, Path { from, to: (1.0, now), bow }, gain, edges);
            }
        }
    }
}

/// How the phase goes from one place to another, both as part of a sample and phase: a parabola with this second derivative.
#[derive(Debug, Clone, Copy)]
struct Path {
    from: (f32, f32),
    to: (f32, f32),
    bow: f32,
}

impl Path {
    fn phase(self, part: f32) -> f32 {
        let (x, y) = (part - self.from.0, part - self.to.0);
        self.from.1 + (self.to.1 - self.from.1) * x / (self.to.0 - self.from.0) + self.bow / 2.0 * x * y
    }

    fn speed(self, part: f32) -> f32 {
        (self.to.1 - self.from.1) / (self.to.0 - self.from.0) + self.bow * (part - (self.from.0 + self.to.0) / 2.0)
    }

    /// Where it turns back. Not a number if it is a line.
    fn turning(self) -> f32 {
        (self.from.0 + self.to.0) / 2.0 - (self.to.1 - self.from.1) / (self.to.0 - self.from.0) / self.bow
    }

    /// When it is at `phase`, which is between the two ends, on a way that does not turn back.
    fn when(self, phase: f32) -> f32 {
        let (mut low, mut high) = (self.from.0, self.to.0);
        let up = self.to.1 >= self.from.1;
        let mut part = low + (phase - self.from.1) / (self.to.1 - self.from.1) * (high - low);
        if self.bow == 0.0 {
            return part.clamp(low, high);
        }
        // Newton's way, but never out of what is left.
        for _ in 0..5 {
            let off = self.phase(part) - phase;
            if (off > 0.0) == up { high = part } else { low = part }
            let next = part - off / self.speed(part);
            part = if next >= low && next <= high { next } else { (low + high) / 2.0 };
        }
        part
    }
}

/// How many pieces a turn of a waveform has.
fn pieces(wave: u8) -> f32 {
    if wave == 3 { 4.0 } else { 2.0 }
}

/// How far from the nearest whole number. Adding this much leaves no room for anything behind the point.
fn part(turns: f32) -> f32 {
    const LARGE: f32 = 12_582_912.0;
    turns - ((turns + LARGE) - LARGE)
}

/// 1 halved this many times, to 0.000000001. The one of the system takes longer than all else in a block.
fn halved(times: f64) -> f64 {
    if times >= 1000.0 {
        return 0.0;
    }
    let whole = (times + 0.5) as u64;
    let x = (whole as f64 - times) * std::f64::consts::LN_2;
    const PARTS: [f64; 8] = [1.0 / 8.0, 1.0 / 7.0, 1.0 / 6.0, 1.0 / 5.0, 1.0 / 4.0, 1.0 / 3.0, 1.0 / 2.0, 1.0];
    let near = PARTS.iter().fold(1.0, |sum, part| 1.0 + sum * x * part);
    near * f64::from_bits((1023 - whole) << 52)
}

fn floor(v: f32) -> i32 {
    let i = v as i32;
    i - i32::from(i as f32 > v)
}

/// The sine of -1/2 to 1/2 turns, to 0.0000002.
fn sine(x: f32) -> f32 {
    let s = x * x;
    let p = ((((-3.193_375 * s + 14.065_506) * s - 38.498_42) * s + 67.076_76) * s - 64.835_82) * s + 25.132_741;
    x * (0.5 - x) * (0.5 + x) * p
}

/// Rises from 0 to 1 in the first and the third quarter, and is 0 in the others.
fn quarter(turns: f32) -> f32 {
    // From -1/4 to 1/4: what is below 0 is a falling quarter.
    let x = part(turns * 2.0) * 0.5;
    if (0.0..0.25).contains(&x) { sine(x) } else { 0.0 }
}

fn wave_at(wave: u8, turns: f32) -> f32 {
    match wave {
        0 => sine(part(turns)),
        1 => sine(part(turns)).max(0.0),
        2 => sine(part(turns)).abs(),
        _ => quarter(turns),
    }
}

/// The slope is per turn. On a break it must be the piece that `floor` says it is, or a jump is made up for that never was.
fn value_and_slope(wave: u8, turns: f32) -> (f32, f32) {
    let x = part(turns);
    let (v, d) = (sine(x), sine(part(x + 0.25)) * std::f32::consts::TAU);
    match (wave, floor(turns * pieces(wave)) & 1) {
        (0, _) | (1 | 2, 0) => (v, d),
        (2, _) => (-v, -d),
        (3, 0) => (v.abs(), d.abs()),
        _ => (0.0, 0.0),
    }
}

/// Value and slope per turn just before and just after a break. Waveform 3 has one each quarter, the others each half.
fn sides(wave: u8, edge: i32) -> [(f32, f32); 2] {
    const S: f32 = std::f32::consts::TAU;
    match (wave, edge & 1) {
        (1, 0) => [(0.0, 0.0), (0.0, S)],
        (1, _) => [(0.0, -S), (0.0, 0.0)],
        (2, _) => [(0.0, -S), (0.0, S)],
        (3, 0) => [(0.0, 0.0), (0.0, S)],
        (3, _) => [(1.0, 0.0), (0.0, 0.0)],
        _ => [(0.0, 0.0); 2],
    }
}

/// What is missing from a jump of 1, and from a corner that is 1 per sample sharper, `x` samples after it, for it to
/// be as smooth as four boxes in a row make it. That takes 100 dB from what would fold back to where it is heard.
fn smooth(x: f32) -> (f32, f32) {
    let y = x.abs();
    let (jump, corner) = if y >= 2.0 {
        (0.0, 0.0)
    } else if y >= 1.0 {
        let z = 2.0 - y;
        let z4 = z * z * z * z;
        (z4 / 24.0, z4 * z / 120.0)
    } else {
        let y2 = y * y;
        (0.5 - y * (2.0 / 3.0) + y2 * y / 3.0 - y2 * y2 / 8.0, 7.0 / 30.0 - y / 2.0 + y2 / 3.0 - y2 * y2 / 12.0 + y2 * y2 * y / 40.0)
    };
    (if x < 0.0 { jump } else { -jump }, corner)
}

/// One note.
#[derive(Debug, Clone)]
struct Voice {
    channel: Channel,
    clocks: Clocks,
    /// Clocks into the tick.
    t: f64,
    lines: [Line; 2],
    /// The first operator until now, in turns, for its feedback, with its breaks, and the same at the rate of the chip.
    past: [f32; PAST + MOST],
    echoes: Vec<Echo>,
    last: [f32; 2],
    noise: f32,
    fade: Glide,
}

/// Where a block goes: what is made inside, from two samples before its own first one on, and what is made at the
/// rate of the chip, the first of which is due at this sample of the block.
struct Room<'a> {
    fine: &'a mut [f32],
    due: usize,
    coarse: &'a mut [f32],
    scrap: &'a mut Scrap,
}

/// Lists that every block needs, kept so that nobody has to ask for memory all the time: where the first operator and
/// where the second breaks, what the feedback repeats in a stretch, and where that breaks.
#[derive(Debug, Clone, Default)]
struct Scrap {
    bent: Vec<Edge>,
    edges: Vec<Edge>,
    heard: Vec<(usize, f32, Echo)>,
    turned: Vec<Edge>,
}

impl Voice {
    fn new() -> Self {
        let channel = Channel { frequency: 0, octave: 0, feedback: 0, additive: false, operators: [Operator::new(), Operator::new()], start: false };
        Self { channel, clocks: Clocks::default(), t: 0.0, lines: [Line::new(), Line::new()], past: [0.0; PAST + MOST], echoes: Vec::new(), last: [0.0; 2], noise: 0.0, fade: Glide::default() }
    }

    fn heard(&self) -> bool {
        self.fade.now > 0.0 && (self.lines[1].gain > 0.0 || self.channel.additive && self.lines[0].gain > 0.0)
    }

    fn is_built_otherwise(&self, c: &Channel) -> bool {
        let of = |c: &Channel| (c.additive, c.feedback, c.operators.each_ref().map(|o| o.wave));
        of(c) != of(&self.channel)
    }

    fn begin(&mut self, shot: &Shot, start: bool, unheard: bool) {
        (self.channel, self.clocks, self.t) = (shot.channel.clone(), shot.clocks, 0.0);
        for (l, o) in self.lines.iter_mut().zip(&shot.channel.operators) {
            l.begin(o, &shot.clocks, start, unheard);
        }
        if start {
            let turns = shot.channel.operators.each_ref().map(|o| self.turn(o, 0.0));
            for (l, turn) in self.lines.iter_mut().zip(turns) {
                l.gain(0.0, 0.0, &shot.clocks);
                // The chip moves on first and then looks.
                l.phase += turn;
            }
            self.forget();
            self.last = [0.0; 2];
            self.noise = self.noise_now();
        }
    }

    /// How much of the sum of its last two outputs bends the first operator.
    fn back(&self) -> f32 {
        if self.channel.feedback == 0 { 0.0 } else { 1.0 / (1 << self.channel.feedback) as f32 }
    }

    /// How much of the voice is made at the rate of the chip.
    fn noise_now(&self) -> f32 {
        let bend = std::f32::consts::TAU * 2.0 * self.lines[0].gain * self.back();
        let [from, to] = NOISE[usize::from(self.channel.operators[0].wave)];
        let x = ((bend - from) / (to - from)).clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    }

    /// How far an operator gets in a clock, in turns. The vibrato goes in a line from the middle of a step to that of the next.
    fn turn(&self, o: &Operator, t: f64) -> f64 {
        let turn = |step: u16| f64::from(o.turn(self.channel.step(), self.channel.vibrato(&Clocks { vibrato_step: step & 7, ..self.clocks }))) / f64::from(1 << 20);
        if !o.vibrato {
            return turn(0);
        }
        // Half a step back, and once around so that it stays above 0.
        let at = (f64::from(self.clocks.vibrato) + t) / f64::from(VIBRATO) + 7.5;
        let step = self.clocks.vibrato_step + at as u16;
        let now = turn(step);
        now + (turn(step + 1) - now) * (at - f64::from(at as u16))
    }

    /// Adds `n` inner samples, `clock` of which are one of the chip.
    fn render(&mut self, n: usize, clock: usize, room: &mut Room) {
        let passed = n as f64 / clock as f64;
        let middle = self.t + passed / 2.0;
        let turns = [0, 1].map(|i| self.turn(&self.channel.operators[i], middle) / clock as f64);
        self.t += passed;
        let gains = self.lines.each_mut().map(|l| [l.gain, l.gain(self.t, passed, &self.clocks)]);
        let phases = self.lines.each_ref().map(|l| l.phase);
        let noise = [self.noise, self.noise_now()];
        self.noise = noise[1];
        let fade = [self.fade.now as f32, self.fade.pass(passed) as f32];
        for (l, turn) in self.lines.iter_mut().zip(turns) {
            l.phase += turn * n as f64;
        }
        let additive = self.channel.additive;
        let on = gains.map(|g| g != [0.0; 2]);
        if on[1] || additive && on[0] {
            if noise != [1.0; 2] {
                let loud = [0, 1].map(|i| (1.0 - noise[i]) * fade[i] * FULL);
                self.tone(n, clock, phases, turns, gains, loud, room);
            } else {
                self.forget();
            }
            if noise != [0.0; 2] {
                let loud = [0, 1].map(|i| noise[i] * fade[i] * FULL);
                let back = self.back();
                let along = |x: [f32; 2], part: f32| x[0] + (x[1] - x[0]) * part;
                for (due, out) in (room.due..n).step_by(clock).zip(&mut *room.coarse) {
                    let part = due as f32 / n as f32;
                    let play = |i: usize, bend: f32| wave_at(self.channel.operators[i].wave, (phases[i] + turns[i] * due as f64) as f32 + bend) * along(gains[i], part);
                    let a = play(0, (self.last[0] + self.last[1]) * back);
                    self.last = [a, self.last[0]];
                    *out += along(loud, part) * if additive { a + play(1, 0.0) } else { play(1, a) };
                }
            } else {
                self.last = [0.0; 2];
            }
        } else {
            self.forget();
        }
        for l in &mut self.lines {
            let whole = l.phase as u32 as f64;
            l.phase -= whole;
            l.before = l.before.map(|b| b - whole as f32);
        }
    }

    /// Nothing breaks or feeds back from before a gap.
    fn forget(&mut self) {
        self.past = [0.0; PAST + MOST];
        self.echoes.clear();
        self.lines.iter_mut().for_each(|l| l.before = [f32::NAN; 2]);
    }

    /// What is made inside. `gains` and `loud` are for the beginning and the end of the block.
    #[allow(clippy::too_many_arguments)]
    fn tone(&mut self, n: usize, clock: usize, phases: [f64; 2], turns: [f64; 2], gains: [[f32; 2]; 2], loud: [f32; 2], room: &mut Room) {
        let (additive, back) = (self.channel.additive, self.back());
        let [first, second] = &mut self.lines;
        let Scrap { bent, edges, heard: again, turned } = &mut *room.scrap;
        bent.clear();
        edges.clear();
        let flat = [0.0f32; MOST];
        let rise = (loud[1] - loud[0]) / n as f32;
        let mut heard = |of: &[f32], edges: &[Edge]| {
            for (i, (o, v)) in room.fine[2..].iter_mut().zip(of).enumerate() {
                *o += v * (loud[0] + rise * i as f32);
            }
            for e in edges {
                let loud = loud[0] + rise * e.at as f32;
                let (jump, corner) = ((e.value[1] - e.value[0]) * loud, (e.slope[1] - e.slope[0]) * loud);
                for (k, o) in room.fine[e.at..e.at + 4].iter_mut().enumerate() {
                    let (a, b) = smooth(k as f32 - 1.0 - e.part);
                    *o += jump * a + corner * b;
                }
            }
        };
        if gains[0] == [0.0; 2] {
            self.past = [0.0; PAST + MOST];
            self.echoes.clear();
            first.before = [f32::NAN; 2];
        } else if self.channel.feedback == 0 {
            first.play(phases[0], turns[0], gains[0], &flat[..n], &[], &mut self.past[PAST..PAST + n], bent);
        } else {
            // On the chip these are the last two samples. Here it is what was there as long ago, and as nothing of that
            // is younger than a clock, as many samples can be done at once, or one less if there is something to be
            // looked up between them.
            let mut from = 0;
            while from < n {
                let len = if first.ahead.wave == 0 && self.echoes.is_empty() { clock } else { clock - 1 }.min(n - from);
                let here = PAST + from;
                let mut bend = [0.0f32; FINER];
                for (b, (once, twice)) in bend[..len].iter_mut().zip(self.past[here - clock..].iter().zip(&self.past[here - 2 * clock..])) {
                    *b = back * (once + twice);
                }
                // Where it breaks.
                again.clear();
                turned.clear();
                for e in &self.echoes {
                    again.extend([1, 2].map(|clocks| (clocks, e.at + (clocks * clock) as f32, *e)).into_iter().filter(|e| e.1 > -3.0 && e.1 < len as f32 + 1.0));
                }
                again.sort_by(|a, b| a.1.total_cmp(&b.1));
                let mut i = 0;
                while i < again.len() {
                    // What came from one break by either way is at the same time again, and would become more and more.
                    let t = again[i].1;
                    let next = i + again[i..].partition_point(|e| e.1 < t + 0.001);
                    if t > -1.0 && t <= (len - 1) as f32 {
                        let near = again[..i].partition_point(|e| e.1 < t - 2.0)..next + again[next..].partition_point(|e| e.1 < t + 2.0);
                        let (v, d) = echoed(&self.past[..here], clock, &again[near.clone()], t, i - near.start);
                        let (w, f) = again[i..next].iter().fold((v, d), |(w, f), (_, _, e)| (w + e.jump, f + e.corner));
                        if (w - v).abs() > FAINT || (f - d).abs() > FAINT {
                            turned.push(Edge { at: t.ceil() as usize, part: t - t.ceil() + 1.0, value: [v * back, w * back], slope: [d, f].map(|s| (s * back).clamp(-STEEP, STEEP)) });
                        }
                    }
                    i = next;
                }
                let gain = [from, from + len].map(|i| gains[0][0] + (gains[0][1] - gains[0][0]) * i as f32 / n as f32);
                let had = bent.len();
                first.play(phases[0] + turns[0] * from as f64, turns[0], gain, &bend[..len], turned, &mut self.past[here..here + len], bent);
                self.echoes.iter_mut().for_each(|e| e.at -= len as f32);
                self.echoes.retain(|e| e.at > -((2 * clock + 3) as f32));
                for e in &mut bent[had..] {
                    let echo = Echo { at: e.at as f32 - 1.0 + e.part - len as f32, jump: e.value[1] - e.value[0], corner: (e.slope[1] - e.slope[0]).clamp(-STEEP, STEEP) };
                    if (echo.jump.abs() > FAINT || echo.corner.abs() > FAINT) && self.echoes.len() < MOST {
                        self.echoes.push(echo);
                    }
                    e.at += from;
                }
                from += len;
            }
        }
        let first = &self.past[PAST..PAST + n];
        if additive {
            heard(first, bent);
            bent.clear();
        }
        if gains[1] != [0.0; 2] {
            let mut out = [0.0f32; MOST];
            second.play(phases[1], turns[1], gains[1], if additive { &flat[..n] } else { first }, bent, &mut out[..n], edges);
            heard(&out[..n], edges);
        } else {
            second.before = [f32::NAN; 2];
        }
        self.past.copy_within(n.., 0);
        // What is copied from behind the end was never played.
        self.past[PAST..].fill(0.0);
    }
}

/// A voice of the chip as it would be without steps in level, phase and time, and without what folds back at its low
/// rate. Only what depends on that rate is left as it is: how long feedback takes, and the noise that much of it makes.
#[derive(Debug, Clone)]
pub struct Fm {
    /// Inner samples for each clock of the chip, and for each sample that comes out.
    clock: usize,
    step: f64,
    lower: Arc<Lower>,
    between: &'static [f32],
    /// How many inner samples late all of it is.
    late: usize,
    now: Voice,
    old: Voice,
    begun: bool,
    /// Nobody heard the last tick.
    skipped: bool,
    /// Inner samples. Those that are half of `between` before `head` are ready.
    fine: Vec<f32>,
    head: usize,
    /// The part of an inner sample that is still to be made.
    owed: f64,
    /// Until the next sample at the rate of the chip, and until nothing is left that could be heard, in inner samples.
    due: usize,
    left: usize,
    scrap: Scrap,
}

/// Reads anywhere between inner samples, and lets nothing through that would fold back to below 20 kHz.
#[derive(Debug)]
struct Lower {
    taps: usize,
    /// One for each of `PHASES` places between two samples, and one more.
    rows: Vec<f32>,
}

/// Kaiser's window on a sinc, `x` samples from the middle, `cutoff` in cycles per sample.
fn windowed(x: f64, half: f64, cutoff: f64) -> f64 {
    let bessel = |x: f64| (1..40).fold((1.0, 1.0), |(sum, term), k| { let term = term * (x / 2.0 / f64::from(k)).powi(2); (sum + term, term) }).0;
    let angle = std::f64::consts::TAU * cutoff * x;
    if x.abs() >= half { 0.0 } else { (if angle == 0.0 { 1.0 } else { angle.sin() / angle }) * bessel(9.5 * (1.0 - (x / half).powi(2)).sqrt()) }
}

fn to_one(mut row: Vec<f64>) -> impl Iterator<Item = f32> {
    let sum: f64 = row.iter().sum();
    row.iter_mut().for_each(|v| *v /= sum);
    row.into_iter().map(|v| v as f32)
}

/// Puts others between the samples of the chip: all up to 20 kHz stays, and nothing from where they begin to be mirrored.
fn between(clock: usize) -> &'static [f32] {
    static FILTERS: [OnceLock<Vec<f32>>; 2] = [const { OnceLock::new() }; 2];
    FILTERS[usize::from(clock == FINER)].get_or_init(|| {
        let rows: Vec<Vec<f32>> = (0..clock).map(|p| to_one((0..TAPS).map(|i| windowed(i as f64 - (TAPS / 2) as f64 + p as f64 / clock as f64, (TAPS / 2) as f64, 0.5)).collect()).collect()).collect();
        (0..TAPS * clock).map(|i| rows[i % clock][i / clock]).collect()
    })
}

impl Lower {
    /// At 44100 Hz they are so long that every voice cannot have its own.
    fn of(rate: f64, inside: f64) -> Arc<Self> {
        static KNOWN: Mutex<Vec<(f64, Arc<Lower>)>> = Mutex::new(Vec::new());
        let find = |known: &[(f64, Arc<Lower>)]| known.iter().find(|l| l.0 == rate).map(|l| l.1.clone());
        if let Some(l) = find(&KNOWN.lock().unwrap_or_else(PoisonError::into_inner)) {
            return l;
        }
        // Made while nobody is locked out: the sound must not wait for a thread that has all the time in the world.
        let gap = (rate.min(inside) - 40_000.0).max(3000.0) / inside;
        let taps = ((6.2 / gap).ceil() as usize).next_multiple_of(8);
        // What comes out is this far behind the sample before the middle.
        let row = |far: f64| to_one((0..taps).map(|i| windowed(i as f64 + 1.0 - (taps / 2) as f64 - far, (taps / 2) as f64, rate.min(inside) / 2.0 / inside)).collect());
        let lower = Arc::new(Self { taps, rows: (0..=PHASES).flat_map(|p| row(p as f64 / PHASES as f64)).collect() });
        let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
        find(&known).unwrap_or_else(|| {
            known.push((rate, lower.clone()));
            lower
        })
    }

    fn read(&self, from: &[f32], at: f64) -> f32 {
        let whole = at as usize;
        let place = (at - whole as f64) * PHASES as f64;
        let row = place as usize;
        let window = &from[whole + 1 - self.taps / 2..][..self.taps];
        let (a, b) = self.rows[row * self.taps..][..2 * self.taps].split_at(self.taps);
        crate::wide::between(window, a, b, (place - row as f64) as f32)
    }
}

impl Default for Fm {
    fn default() -> Self {
        Self::new(96_000.0)
    }
}

impl Fm {
    pub fn new(rate: f64) -> Self {
        let clock = if rate < 300_000.0 { FINE } else { FINER };
        let inside = RATE * clock as f64;
        let lower = Lower::of(rate, inside);
        // The next sample of the chip reaches half its filter back, and what comes out may be a sample ahead.
        let late = TAPS / 2 * clock + lower.taps / 2 + 3;
        let before = late + lower.taps / 2 + 2;
        let scrap = Scrap { bent: Vec::with_capacity(256), edges: Vec::with_capacity(256), ..Scrap::default() };
        Self { clock, step: inside / rate, lower, between: between(clock), late, now: Voice::new(), old: Voice::new(), begun: false, skipped: false, fine: vec![0.0; before + TAPS / 2 * clock + 1024], head: before, owed: 0.0, due: 0, left: 0, scrap }
    }

    /// How many samples late everything comes out: about 0.4 milliseconds, but 1.1 at 44100 Hz, where the filter is steep.
    pub fn delay(&self) -> f64 {
        self.late as f64 / self.step
    }

    /// Fills `out` with the whole of one tick, which begins with `shot`; 1 is full scale, as in `Opl::run`. It wants every
    /// tick for which there is a shot, one call each. When there is none any more, nothing is left that could be heard.
    pub fn run(&mut self, shot: &Shot, out: &mut [f32]) {
        let fresh = shot.start || !self.begun;
        if fresh {
            if self.now.heard() {
                std::mem::swap(&mut self.now, &mut self.old);
                self.old.fade.aim(0.0, false);
            }
            // Someone who comes in the middle of a note does not hear it break in.
            self.now.fade = Glide { now: if shot.start { 1.0 } else { 0.0 }, to: 1.0, left: GLIDE };
        } else if self.now.is_built_otherwise(&shot.channel) && self.now.heard() {
            // The chip jumps from one sound to the other. Here it turns into it.
            self.old = self.now.clone();
            self.old.fade.aim(0.0, false);
            self.now.fade = Glide { now: 0.0, to: 1.0, left: GLIDE };
            self.now.lines.iter_mut().for_each(|l| l.before = [f32::NAN; 2]);
        }
        self.begun = true;
        self.now.begin(shot, fresh, self.skipped);
        self.skipped = out.is_empty();
        // Where the next sample that comes out belongs, from `head`.
        let mut at = self.owed;
        self.owed += out.len() as f64 * self.step;
        let mut to_make = self.owed as usize;
        self.owed = self.owed.fract();
        let mut out = out.iter_mut();
        loop {
            while at < 1.0 && let Some(o) = out.next() {
                *o = if self.left == 0 { 0.0 } else { self.lower.read(&self.fine, self.head as f64 + at - self.late as f64) };
                at += self.step;
            }
            let n = to_make.min(BLOCK * self.clock);
            if n == 0 {
                return;
            }
            self.block(n);
            to_make -= n;
            at -= n as f64;
        }
    }

    /// Makes `n` inner samples.
    fn block(&mut self, n: usize) {
        let (half, before) = (TAPS / 2 * self.clock, self.late + self.lower.taps / 2 + 2);
        if self.head + n + half + 2 > self.fine.len() {
            self.fine.copy_within(self.head - before..self.head + half + 2, 0);
            self.fine[before + half + 2..].fill(0.0);
            self.head = before;
        }
        let mut coarse = [0.0; BLOCK];
        let coarse = &mut coarse[..n.saturating_sub(self.due).div_ceil(self.clock)];
        let mut room = Room { fine: &mut self.fine[self.head - 2..self.head + n + 2], due: self.due, coarse, scrap: &mut self.scrap };
        self.left = self.left.saturating_sub(n);
        for v in [&mut self.now, &mut self.old] {
            if v.fade.now == 0.0 && v.fade.to == 0.0 {
                continue;
            }
            let heard = v.heard();
            v.render(n, self.clock, &mut room);
            if heard || v.heard() {
                self.left = before + n + half;
            }
        }
        if coarse.iter().any(|v| *v != 0.0) {
            for (i, v) in coarse.iter().enumerate() {
                let at = self.head + self.due + i * self.clock - half;
                self.fine[at..at + 2 * half].iter_mut().zip(self.between).for_each(|(o, part)| *o += v * part);
            }
        }
        self.due = (self.due + coarse.len() * self.clock) - n;
        self.head += n;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    /// The registers of an operator (0x20, 0x40, 0x60, 0x80, 0xe0), first and second, and 0xc0.
    #[derive(Debug, Clone, Copy)]
    struct Patch([u8; 5], [u8; 5], u8);

    /// Never heard.
    const OFF: [u8; 5] = [0x21, 0x3f, 0, 0, 0];

    /// At once on, and stays there.
    const fn hold(times: u8, softer: u8, wave: u8) -> [u8; 5] {
        [0x20 | times, softer, 0xf0, 0x0f, wave]
    }

    fn random(seed: &mut u32) -> u8 {
        *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (*seed >> 24) as u8
    }

    fn put(o: &mut Opl, p: Patch) {
        for (at, r) in [(0, p.0), (3, p.1)] {
            [0x20, 0x40, 0x60, 0x80, 0xe0].iter().zip(r).for_each(|(b, v)| o.write(b + at, v));
        }
        o.write(0xc0, p.2);
    }

    fn key(o: &mut Opl, (frequency, octave): (u16, u8), on: bool) {
        o.write(0xa0, frequency as u8);
        o.write(0xb0, u8::from(on) << 5 | octave << 2 | (frequency >> 8) as u8);
    }

    const TICK: usize = 994;

    /// Both ways to play the first channel, `each` tick as it likes. The chip is as late as `Fm` is, to a whole sample.
    fn both(rate: f64, ticks: usize, mut each: impl FnMut(&mut Opl, usize)) -> (Vec<f64>, Vec<f64>) {
        let (mut o, mut fm) = (Opl::new(), Fm::new(rate));
        let (mut mixed, mut alone) = (Vec::new(), vec![vec![0.0; (fm.delay() / rate * RATE).round() as usize]]);
        let (mut out, mut at) = (Vec::new(), 0.0);
        for t in 0..ticks {
            each(&mut o, t);
            at += TICK as f64 * rate / RATE;
            let from = out.len();
            out.resize(at as usize, 0.0f32);
            if let Some(s) = o.shot(0) {
                fm.run(&s, &mut out[from..]);
            }
            o.run(TICK, &mut mixed, &mut alone);
        }
        (alone[0].iter().map(|v| f64::from(*v)).collect(), out.iter().map(|v| f64::from(*v)).collect())
    }

    /// The end of a note that is held, ready to be looked at.
    fn held(p: Patch, note: (u16, u8), rate: f64) -> (Vec<f64>, Vec<f64>) {
        let (chip, fm) = both(rate, 40, |o, t| if t == 0 { put(o, p); key(o, note, true) });
        (windowed(&chip[chip.len() - 32768..]), windowed(&fm[fm.len() - if rate < 90_000.0 { 32768 } else { 65536 }..]))
    }

    fn hz((frequency, octave): (u16, u8)) -> f64 {
        f64::from(u32::from(frequency) << octave) * RATE / f64::from(1 << 20)
    }

    /// Leaves nothing louder than -92 dB beside a partial.
    fn windowed(y: &[f64]) -> Vec<f64> {
        y.iter().enumerate().map(|(i, v)| {
            let c = (TAU * i as f64 / y.len() as f64).cos();
            // The cosines of twice and three times that.
            let (c2, c3) = (2.0 * c * c - 1.0, 4.0 * c * c * c - 3.0 * c);
            v * (0.35875 - 0.48829 * c + 0.14128 * c2 - 0.01168 * c3) / 0.35875
        }).collect()
    }

    /// How strong the partial at `hz` is.
    fn partial(y: &[f64], hz: f64, rate: f64) -> f64 {
        let (sin, cos) = (TAU * hz / rate).sin_cos();
        let mut turn = (1.0, 0.0);
        let sum = y.iter().fold((0.0, 0.0), |sum, v| {
            let now = turn;
            turn = (now.0 * cos - now.1 * sin, now.0 * sin + now.1 * cos);
            (sum.0 + v * now.0, sum.1 + v * now.1)
        });
        2.0 * f64::hypot(sum.0, sum.1) / y.len() as f64
    }

    fn fft(z: &mut [(f64, f64)]) {
        let bits = z.len().trailing_zeros();
        for i in 0..z.len() {
            let j = i.reverse_bits() >> (usize::BITS - bits);
            if i < j {
                z.swap(i, j);
            }
        }
        for half in (0..bits).map(|b| 1 << b) {
            let turns: Vec<_> = (0..half).map(|k| (-TAU * k as f64 / (2 * half) as f64).sin_cos()).collect();
            for block in z.chunks_exact_mut(2 * half) {
                let (low, high) = block.split_at_mut(half);
                for ((a, b), (s, c)) in low.iter_mut().zip(high).zip(&turns) {
                    let t = (b.0 * c - b.1 * s, b.0 * s + b.1 * c);
                    (*a, *b) = ((a.0 + t.0, a.1 + t.1), (a.0 - t.0, a.1 - t.1));
                }
            }
        }
    }

    fn spectrum(y: &[f64]) -> Vec<f64> {
        let mut z: Vec<_> = y.iter().map(|v| (*v, 0.0)).collect();
        fft(&mut z);
        z[..y.len() / 2].iter().map(|c| 2.0 * c.0.hypot(c.1) / y.len() as f64).collect()
    }

    fn db(v: f64) -> f64 {
        20.0 * v.max(1e-12).log10()
    }

    /// The loudest below 20 kHz that is not a multiple of `hz`, against the loudest that is.
    fn astray(y: &[f64], hz: f64, rate: f64) -> f64 {
        let (mut wrong, mut right) = (0.0f64, 0.0f64);
        let bin = rate / y.len() as f64;
        for (i, v) in spectrum(y).into_iter().enumerate().take_while(|(i, _)| *i as f64 * bin < 20_000.0) {
            let off = (i as f64 * bin - (i as f64 * bin / hz).round() * hz).abs();
            if off > 6.0 * bin { wrong = wrong.max(v) } else { right = right.max(v) }
        }
        db(wrong / right)
    }

    fn loud(y: &[f64]) -> f64 {
        (y.iter().map(|v| v * v).sum::<f64>() / y.len() as f64).sqrt()
    }

    /// The numbers come from opl2.c in st3play itself, given the same registers. It was also compared number
    /// by number over 600 random sequences.
    #[test]
    fn the_chip_is_exact() {
        let (mut o, mut seed) = (Opl::new(), 1);
        let (mut mixed, mut alone) = (Vec::new(), vec![Vec::new(); CHANNELS]);
        let mut digests = Vec::new();
        for round in 0..144u8 {
            let c = round % 9;
            for slot in 0..2 {
                let at = c / 3 * 8 + c % 3 + slot * 3;
                o.write(0x20 + at, random(&mut seed));
                o.write(0x40 + at, random(&mut seed) & 0xc7);
                o.write(0x60 + at, (((round + slot * 5) % 16) << 4) | ((round / 2 + slot * 3) % 16));
                o.write(0x80 + at, (random(&mut seed) & 0xf0) | ((round / 3 + slot) % 16));
                o.write(0xe0 + at, round / 4 + slot);
            }
            o.write(0xc0 + c, random(&mut seed));
            o.write(0xbd, random(&mut seed));
            o.write(0x08, random(&mut seed));
            o.write(0xa0 + c, random(&mut seed));
            o.write(0xb0 + c, random(&mut seed) | 0x20);
            o.run(500, &mut mixed, &mut alone);
            // Lets one go, and presses another without having let it go, or after it.
            o.write(0xb0 + (c + 5) % 9, random(&mut seed) & 0x1f);
            o.write(0xb0 + (c + 7) % 9, random(&mut seed) | 0x20);
            o.run(200, &mut mixed, &mut alone);
            if round % 36 == 35 {
                let numbers = (0..mixed.len()).flat_map(|i| std::iter::once(mixed[i]).chain(alone.iter().map(move |a| (a[i] * 32768.0) as i16)));
                digests.push(numbers.fold(0xcbf2_9ce4_8422_2325u64, |h, v| (h ^ u64::from(v as u16)).wrapping_mul(0x100_0000_01b3)));
                mixed.clear();
                alone.iter_mut().for_each(Vec::clear);
            }
        }
        assert_eq!(digests, [0x7bca_b1b8_cd23_f5eb, 0xf94c_487a_fdad_b58f, 0xad29_9768_1f2b_0419, 0xaa64_d3b2_6591_9ff3]);
    }

    #[test]
    fn skipping_leaves_the_same_behind() {
        let mut seed = 7;
        for _ in 0..60 {
            let (mut a, mut b) = (Opl::new(), Opl::new());
            for _ in 0..30 {
                for _ in 0..40 {
                    let (register, value) = (random(&mut seed), random(&mut seed));
                    // Mostly keys and rates.
                    let register = match value % 5 { 0 => 0xb0 + register % 9, 1 => 0x60 + register % 22, 2 => 0x80 + register % 22, _ => register };
                    a.write(register, value.rotate_left(3));
                    b.write(register, value.rotate_left(3));
                }
                let frames = [0, 1, 3, 200, 994, 1500, 5000][usize::from(random(&mut seed)) % 7];
                a.run(frames, &mut Vec::new(), &mut []);
                b.skip(frames);
                for o in [&mut a, &mut b] {
                    o.channels.iter_mut().flat_map(|c| &mut c.operators).for_each(|o| o.last = [0; 2]);
                }
                assert_eq!(a, b);
            }
        }
    }

    #[test]
    fn nothing_below_three_hertz() {
        let mut f = HighPass::new(96_000.0);
        let rest = (0..96_000).map(|_| f.next(0.5)).last();
        assert!(rest.is_some_and(|v| v.abs() < 0.0001), "{rest:?}");
        // 3 dB less where it begins.
        let mut f = HighPass::new(96_000.0);
        let y: Vec<f64> = (0..960_000).map(|i| f64::from(f.next((TAU * 3.18309886 / 96_000.0 * i as f64).sin() as f32))).skip(96_000 * 2).collect();
        assert!((db(loud(&y)) + 6.02).abs() < 0.1, "{}", db(loud(&y)));
    }

    #[test]
    fn a_sine_is_as_loud_and_as_high() {
        for rate in [48_000.0, 96_000.0, 192_000.0, 768_000.0] {
            for note in [(345, 4), (600, 7)] {
                for softer in [0, 16, 32] {
                    let (chip, fm) = held(Patch(OFF, hold(1, softer, 0), 0), note, rate);
                    let (a, b) = (partial(&chip, hz(note), RATE), partial(&fm, hz(note), rate));
                    // The steps of the chip are coarser the softer it is.
                    assert!(db(b / a).abs() < if softer == 32 { 0.1 } else { 0.05 }, "{rate} {note:?} {softer}: {}", db(b / a));
                    assert!(softer > 0 || astray(&fm, hz(note), rate) < -90.0);
                }
            }
        }
    }

    const PATCHES: [(&str, Patch); 14] = [
        ("both heard", Patch(hold(2, 5, 0), hold(1, 0, 0), 1)),
        ("gently bent", Patch(hold(1, 24, 0), hold(1, 0, 0), 0)),
        ("strongly bent", Patch(hold(1, 0, 0), hold(1, 0, 0), 0)),
        ("bell", Patch(hold(7, 20, 0), hold(2, 0, 0), 0)),
        ("feedback 3", Patch(hold(1, 0, 0), OFF, 7)),
        ("feedback 4", Patch(hold(1, 16, 0), hold(1, 0, 0), 8)),
        ("feedback 5", Patch(hold(1, 10, 0), hold(1, 0, 0), 10)),
        ("feedback 6", Patch(hold(1, 14, 0), hold(1, 0, 0), 12)),
        ("half sine", Patch(OFF, hold(1, 0, 1), 0)),
        ("absolute sine", Patch(OFF, hold(1, 0, 2), 0)),
        ("quarter sines", Patch(OFF, hold(1, 0, 3), 0)),
        ("bent by half sines", Patch(hold(1, 16, 1), hold(1, 0, 0), 0)),
        ("quarter sines bent by themselves", Patch(hold(1, 16, 3), hold(1, 0, 3), 0)),
        ("all at once", Patch(hold(2, 18, 2), hold(1, 0, 1), 4)),
    ];

    #[test]
    fn the_lowest_partials_agree() {
        for (name, patch) in PATCHES {
            let note = (345, 4);
            let (chip, fm) = held(patch, note, 96_000.0);
            let of = |y: &[f64], rate| (1..=8).map(|k| partial(y, hz(note) * f64::from(k), rate)).collect::<Vec<_>>();
            let (a, b) = (of(&chip, RATE), of(&fm, 96_000.0));
            let most = b.iter().copied().fold(0.0, f64::max);
            for (k, (a, b)) in a.iter().zip(&b).enumerate() {
                println!("{name:34} {} {:6.1} dB {:+.2}", k + 1, db(b / most), db(b / a));
                // Those that are 30 dB below the others drown in the noise of the chip.
                assert!(*b < most * 0.03 || db(b / a).abs() < 0.3, "{name}, partial {}: {:.2} dB", k + 1, db(b / a));
            }
        }
    }

    /// What each patch without feedback is by definition, from one turn of it in very small steps.
    #[test]
    fn all_partials_are_right() {
        let wave = |wave: u8, turns: f64| {
            let s = (TAU * turns).sin();
            match wave { 0 => s, 1 => s.max(0.0), 2 => s.abs(), _ => if (turns * 2.0).rem_euclid(1.0) < 0.5 { s.abs() } else { 0.0 } }
        };
        let note = (345, 4);
        for (name, Patch(a, b, c)) in PATCHES.into_iter().filter(|(_, p)| p.2 < 2) {
            let (_, fm) = held(Patch(a, b, c), note, 96_000.0);
            let part = |[times, softer, _, _, w]: [u8; 5], t: f64, bend: f64| wave(w, t * f64::from(times & 15) + bend) * TURNS * (-f64::from(softer) / 8.0).exp2();
            const STEPS: usize = 100_000;
            let turn: Vec<f64> = (0..STEPS).map(|i| {
                let t = (i as f64 + 0.5) / STEPS as f64;
                let first = if a == OFF { 0.0 } else { part(a, t, 0.0) };
                (if c == 1 { first + part(b, t, 0.0) } else { part(b, t, first) }) / 32.0
            }).collect();
            for k in [1, 2, 3, 4, 5, 6, 7, 8, 13, 22, 40] {
                let (want, got) = (partial(&turn, f64::from(k), STEPS as f64), partial(&fm, hz(note) * f64::from(k), 96_000.0));
                // Jumps are made a little smoother than they are, by 0.05 dB at 11 kHz.
                assert!((want - got).abs() < 0.125 * 0.0005, "{name}, partial {k}: {:.2} instead of {:.2} dB", db(got), db(want));
            }
        }
    }

    #[test]
    fn nothing_folds_back() {
        // Every jump that feedback hears makes others.
        for (name, patch) in PATCHES.into_iter().chain([("quarter sines with feedback", Patch(hold(1, 14, 3), hold(1, 0, 3), 4)), ("half sines with feedback", Patch(hold(1, 14, 1), hold(1, 0, 1), 8))]) {
            for note in [(345, 4), (517, 5)] {
                let b = astray(&held(patch, note, 96_000.0).1, hz(note), 96_000.0);
                println!("{name:34} {:6.0} Hz: {b:6.1} dB", hz(note));
                assert!(b < -80.0, "{name} {note:?}: {b}");
            }
        }
    }

    /// Real numbers in many small steps for each of the chip's, with feedback that looks back exactly as far: what a patch
    /// that is held is by definition, but for what still folds back.
    fn by_definition(Patch(a, b, c): Patch, note: (u16, u8), frames: usize) -> (Vec<f64>, f64) {
        const STEPS: usize = 32;
        let back = if c >> 1 == 0 { 0.0 } else { (f64::from(c >> 1) - 9.0).exp2() };
        let part = |[times, softer, _, _, w]: [u8; 5], step: usize, bend: f64| {
            let turns = hz(note) / RATE * f64::from(TIMES[usize::from(times & 15)]) / 2.0 * step as f64 / STEPS as f64 + bend;
            let s = (TAU * turns).sin();
            TURNS * (-f64::from(softer) / 8.0).exp2() * match w { 0 => s, 1 => s.max(0.0), 2 => s.abs(), _ => if (turns * 2.0).rem_euclid(1.0) < 0.5 { s.abs() } else { 0.0 } }
        };
        let mut past = vec![0.0; 2 * STEPS];
        // Half of it is for getting there.
        for i in 0..2 * frames * STEPS {
            // The chip moves on first and then looks.
            past.push(part(a, i + STEPS, back * (past[i] + past[i + STEPS])));
        }
        let all = past[2 * STEPS..].iter().enumerate().skip(frames * STEPS);
        (all.map(|(i, a)| if c & 1 == 1 { a + part(b, i + STEPS, 0.0) } else { part(b, i + STEPS, *a) } / 32.0).collect(), RATE * STEPS as f64)
    }

    /// Strong feedback, short of noise, takes the smallest error for an occasion to turn the tone into another.
    #[test]
    fn strong_feedback_is_right() {
        for (patch, note) in [
            (Patch(hold(1, 10, 0), hold(1, 0, 0), 12), (345, 4)),
            (Patch(hold(1, 8, 0), hold(1, 0, 0), 12), (345, 3)),
            (Patch(hold(1, 2, 0), hold(2, 0, 0), 10), (577, 4)),
            (Patch(hold(1, 14, 1), hold(1, 0, 0), 12), (345, 5)),
            (Patch(hold(1, 9, 3), hold(1, 0, 0), 12), (345, 4)),
            (Patch(hold(1, 16, 3), hold(1, 63, 0), 15), (345, 5)),
        ] {
            let (_, fm) = held(patch, note, 96_000.0);
            let (ideal, rate) = by_definition(patch, note, 8192);
            let ideal = windowed(&ideal);
            let of = |y: &[f64], rate| (1..=10).map(|k| partial(y, hz(note) * f64::from(k), rate)).collect::<Vec<_>>();
            let (a, b) = (of(&ideal, rate), of(&fm, 96_000.0));
            let most = a.iter().copied().fold(0.0, f64::max);
            for (k, (a, b)) in a.iter().zip(&b).enumerate().filter(|(_, (a, _))| **a > most * 0.03) {
                println!("{patch:?} {} {:6.1} {:+.3}", k + 1, db(a / most), db(b / a));
                assert!(db(b / a).abs() < 0.1, "{patch:?}, partial {}: {:.2} dB", k + 1, db(b / a));
            }
        }
    }

    /// Where a tick ends is nothing that could be heard.
    #[test]
    fn ticks_leave_no_seams() {
        for (name, patch) in PATCHES {
            let play = |lengths: &[usize]| {
                let (mut o, mut fm, mut out) = (Opl::new(), Fm::new(96_000.0), Vec::new());
                put(&mut o, patch);
                o.write(0xbd, 0xc0);
                key(&mut o, (577, 4), true);
                for n in lengths {
                    let from = out.len();
                    out.resize(from + n, 0.0);
                    fm.run(&o.shot(0).unwrap(), &mut out[from..]);
                    // The chip has only whole clocks, and this patch only what is held.
                    o.skip((out.len() as f64 / 96_000.0 * RATE) as usize - (from as f64 / 96_000.0 * RATE) as usize);
                }
                out
            };
            let (cut, whole) = (play(&[1000, 1, 2, 999, 1777, 3, 2500, 640, 3000]), play(&[9922]));
            let most = cut.iter().zip(&whole).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
            assert!(db(most.into()) < -90.0, "{name}: {}", db(most.into()));
        }
    }

    /// What feedback makes of a voice when it is too much is noise, as loud and as bright as on the chip.
    #[test]
    fn noise_stays_noise() {
        for patch in [
            Patch(hold(1, 0, 0), OFF, 15),
            Patch(hold(1, 0, 0), hold(1, 0, 0), 14),
            Patch(hold(2, 0, 0), hold(1, 0, 1), 12),
            // Not all waveforms take as much.
            Patch(hold(1, 17, 2), OFF, 15),
            Patch(hold(1, 14, 2), OFF, 15),
        ] {
            let (chip, fm) = both(96_000.0, 120, |o, t| if t == 0 { put(o, patch); key(o, (577, 4), true) });
            let bands = |y: &[f64], rate: f64| {
                let mut sums = [0.0; 5];
                for part in y.chunks_exact(2048) {
                    for (i, v) in spectrum(&windowed(part)).into_iter().enumerate() {
                        let hz = i as f64 * rate / 2048.0;
                        if let Some(band) = [500.0, 2000.0, 5000.0, 10_000.0, 15_000.0, 20_000.0].windows(2).position(|b| hz >= b[0] && hz < b[1]) {
                            sums[band] += v * v / (y.len() / 2048) as f64;
                        }
                    }
                }
                sums
            };
            for (a, b) in bands(&chip, RATE).iter().zip(bands(&fm, 96_000.0)) {
                assert!((10.0 * (b / a).log10()).abs() < 1.5, "{patch:?}: {}", 10.0 * (b / a).log10());
            }
        }
    }

    /// Envelopes of many kinds, with keys let go and pressed again, tremolo, and volumes that slide.
    #[test]
    fn levels_follow_the_chip() {
        let note = (600, 6);
        let mut seed = 3;
        for round in 0..24u8 {
            let rates = [random(&mut seed) % 11 + 2, random(&mut seed) % 9 + 1, random(&mut seed) % 8 + 3];
            let flags = [0x01, 0x21, 0x81, 0xa1, 0x11, 0x31][usize::from(round) % 6];
            let line = [flags, 0, rates[0] << 4 | rates[1], (round % 4 + 1) << 4 | rates[2], 0];
            let (chip, fm) = both(96_000.0, 60, |o, t| {
                match t {
                    0 => {
                        put(o, Patch(OFF, line, 0));
                        o.write(0xbd, if round % 2 == 0 { 0x80 } else { 0 });
                    }
                    20 => key(o, note, false),
                    _ => {}
                }
                if t == 0 || t == 30 {
                    key(o, note, true);
                }
                if t > 40 {
                    o.write(0x43, (t - 40) as u8);
                }
            });
            // Four milliseconds at a time. The chip climbs stairs, so that a line has to be between the steps around it.
            let levels = |y: &[f64], rate: f64| (0..290).map(|i| { let at = |i: usize| (i as f64 * 200.0 / RATE * rate) as usize; db(loud(&y[at(i)..at(i + 1)])) }).collect::<Vec<_>>();
            let (a, b) = (levels(&chip, RATE), levels(&fm, 96_000.0));
            let (mut off, mut many) = (0.0, 0.0);
            // Any softer, and the chip has only a few numbers left.
            for i in (0..a.len()).filter(|&i| a[i] > -48.0) {
                let around = &a[i.saturating_sub(6)..a.len().min(i + 7)];
                let [low, high] = [f64::min, f64::max].map(|of| around.iter().copied().reduce(of).unwrap());
                // When a key is pressed again, both notes are heard for a moment.
                let room = if (148..=151).contains(&i) { 1.0 } else { 0.2 };
                assert!(b[i] > low - room && b[i] < high + room, "round {round}, {rates:?} at {i}: {} is not between {low} and {high}", b[i]);
                (off, many) = (off + b[i] - a[i], many + 1.0);
            }
            println!("round {round}, {rates:?}: {:+.3} dB over {many}", off / many);
            assert!(many > 8.0 && f64::abs(off / many) < 0.15, "round {round}, {rates:?}: {}", off / many);
        }
    }

    /// A vibrato in a line from step to step is on average where the staircase of the chip is.
    #[test]
    fn vibrato_stays_in_step() {
        let note = (577, 5);
        let (chip, fm) = both(96_000.0, 100, |o, t| if t == 0 {
            put(o, Patch(OFF, [0x61, 0, 0xf0, 0x0f, 0], 0));
            o.write(0xbd, 0x40);
            key(o, note, true);
        });
        let angle = |y: &[f64], rate: f64, at: f64| {
            let (from, n) = ((at * rate) as usize, (0.004 * rate) as usize);
            let (s, c) = (from..from + n).fold((0.0, 0.0), |(s, c), i| { let (a, b) = (TAU * hz(note) * i as f64 / rate).sin_cos(); (s + y[i] * a, c + y[i] * b) });
            c.atan2(s) / TAU
        };
        let mut most = 0.0f64;
        for i in 1..450 {
            let at = f64::from(i) * 0.004;
            let bent = angle(&chip, RATE, at);
            let off = bent - angle(&fm, 96_000.0, at);
            assert!((off - off.round()).abs() < 0.04, "at {at}: {off}");
            most = most.max((bent - angle(&chip, RATE, at - 0.004)).abs());
        }
        assert!(most > 0.02, "no vibrato at all: {most}");
    }

    /// Slow envelopes are lines, a new volume glides, and a note that is cut off by the next one fades.
    #[test]
    fn nothing_clicks() {
        let note = (345, 2);
        let slow = Patch(OFF, [0x01, 0, 0xf3, 0xf3, 0], 0);
        // A tone that low has nothing up here.
        let high = |y: &[f64], rate: f64| spectrum(&windowed(&y[y.len() - 32768..])).iter().enumerate().filter(|(i, _)| { let hz = *i as f64 * rate / 32768.0; hz > 2000.0 && hz < 20_000.0 }).map(|(_, v)| v * v).sum::<f64>().sqrt();
        let (chip, fm) = both(96_000.0, 40, |o, t| if t == 0 { put(o, slow); key(o, note, true) });
        assert!(db(high(&fm, 96_000.0)) < -95.0 && db(high(&fm, 96_000.0)) < db(high(&chip, RATE)) - 15.0, "{} {}", db(high(&fm, 96_000.0)), db(high(&chip, RATE)));
        let (chip, fm) = both(96_000.0, 40, |o, t| {
            if t == 0 { put(o, Patch(OFF, hold(1, 0, 0), 0)) }
            if t % 3 == 1 { key(o, note, false) }
            if t % 3 != 2 { key(o, note, true) }
            if t % 3 == 2 { o.write(0x43, (t as u8 & 1) * 20) }
        });
        assert!(db(high(&fm, 96_000.0)) < db(high(&chip, RATE)) - 15.0, "{} {}", db(high(&fm, 96_000.0)), db(high(&chip, RATE)));
        // An instrument that is changed without a new note.
        for (register, values) in [(0xc0, [0, 1]), (0xc0, [0, 6]), (0xc0, [0, 10])] {
            let (chip, fm) = both(96_000.0, 40, |o, t| {
                if t == 0 { put(o, Patch(hold(1, 24, 0), hold(1, 0, 0), 0)); key(o, note, true) }
                if t > 1 { o.write(register, values[t % 2]) }
            });
            assert!(db(high(&fm, 96_000.0)) < db(high(&chip, RATE)) - 15.0, "{register:#x} {values:?}: {} {}", db(high(&fm, 96_000.0)), db(high(&chip, RATE)));
        }
    }

    #[test]
    fn shots_say_what_is_heard() {
        let mut o = Opl::new();
        assert!(o.shot(0).is_none() && o.shot(9).is_none());
        put(&mut o, Patch(hold(3, 8, 1), [0x02, 16, 0xf0, 0x0f, 2], 11));
        key(&mut o, (577, 4), true);
        let s = o.shot(0).unwrap();
        assert!(s.start && s.additive && (s.hz - 437.7).abs() < 0.1 && s.parts[0].times == 3.0 && s.parts[1].times == 2.0);
        assert!((s.parts[0].softer - 6.0).abs() < 0.05 && s.parts[0].wave == 1 && s.parts[1].wave == 2 && (s.feedback - 3.133).abs() < 0.01);
        assert!(!o.shot(0).unwrap().start);
        // The second one ends as soon as it is let go. It is only silent if the first one is not heard either.
        key(&mut o, (577, 4), false);
        o.skip(2000);
        assert!(o.shot(0).is_none());
        put(&mut o, Patch([0x21, 8, 0xf0, 0x00, 1], hold(2, 16, 2), 0));
        key(&mut o, (577, 4), true);
        key(&mut o, (577, 4), false);
        o.skip(2000);
        assert!(o.channels[0].operators[0].stage != Stage::Off && o.shot(0).is_none());
        o.write(0xc0, 1);
        assert!(o.shot(0).is_some_and(|s| s.start && s.parts[0].on && !s.parts[1].on));
    }

    /// Feedback that leaps from one sample to the next while the second operator hardly moves: nothing to be made smooth,
    /// and a voice never gets louder than it is.
    #[test]
    fn leaps_are_not_mended() {
        for softer in 0..12 {
            for (first, second) in [(2, 3), (0, 3), (1, 2), (3, 3)] {
                let (_, fm) = both(384_000.0, 40, |o, t| if t == 0 { put(o, Patch(hold(0, softer, first), hold(0, 0, second), 10)); key(o, (490, 0), true) });
                let most = fm.iter().fold(0.0, |m: f64, v| m.max(v.abs()));
                assert!(most < 0.22, "{softer} {first} {second}: {most}");
            }
        }
    }

    /// Any registers at any rate: nothing is too large, not a number, or out of bounds, and every tick can end anywhere.
    #[test]
    fn nothing_breaks_it() {
        let mut seed = 11;
        for rate in [22_050.0, 44_100.0, 48_000.0, 96_000.0, 299_999.0, 384_000.0, 768_000.0, 1_500_000.0] {
            let (mut o, mut fm, mut out) = (Opl::new(), Fm::new(rate), vec![0.0; (rate / 50.0) as usize]);
            for _ in 0..150 {
                for _ in 0..random(&mut seed) % 12 {
                    let (at, value) = (random(&mut seed), random(&mut seed));
                    let register = [0x20, 0x23, 0x40, 0x43, 0x60, 0x63, 0x80, 0x83, 0xe0, 0xe3, 0xc0, 0xa0, 0xb0, 0xb0, 0xb0, 0xbd][usize::from(at % 16)];
                    o.write(register, if register & 0xf0 == 0x40 { value & 0xcf } else { value });
                }
                let n = out.len() - usize::from(random(&mut seed));
                if let Some(s) = o.shot(0) {
                    fm.run(&s, &mut out[..n]);
                    // Two operators, and two more of the note before.
                    let most = out[..n].iter().fold(0.0, |m, v| if v.is_nan() { f32::NAN } else { v.abs().max(m) });
                    assert!(most < 0.5, "{most} at {rate} {s:?}");
                }
                o.skip(TICK);
            }
        }
    }
}
