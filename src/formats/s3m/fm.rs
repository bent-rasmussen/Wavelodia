//! How Scream Tracker 3 plays the synthesizer chip of an AdLib card. After digadl.c in st3play.
use super::load::{FM, Kind, Song};
use super::tables::C2;
use crate::chips::opl::{self, Opl};

/// Instruments of a chip that nobody has used yet.
const EMPTY: [u8; 12] = [0, 0, 63, 63, 0, 0, 0, 0, 0, 0, 0, 0];
/// Where the first of the two oscillators of a channel is, and how much further the second one.
const FIRST: [u8; opl::CHANNELS] = [0, 1, 2, 8, 9, 10, 16, 17, 18];
const SECOND: u8 = 3;
/// The rate of the chip, as far as the program was concerned, in 16ths.
const CLOCK: u32 = 3125;

/// What the chip is to do for a channel.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Key {
    #[default]
    Hold,
    Again,
    Off,
}

#[derive(Debug, Clone, Default)]
pub struct Tone {
    /// Counted from 1; 0 is none.
    pub instrument: u8,
    pub key: Key,
    pub hz: u32,
    /// The pitch has changed.
    pub moved: bool,
    /// The volume has been set at least once.
    pub loud: bool,
}

pub struct Driver {
    pub chip: Opl,
    /// What each register was last told.
    told: [u8; 256],
    /// Whether anything has been played.
    pub used: bool,
}

/// The registers of an instrument are attenuations: 63 is silent.
fn softer(register: u8, volume: u8) -> u8 {
    let mut v = 63 - (register & 63);
    if (volume as i8) < 63 {
        let volume = if volume == 0 { 0 } else { volume.wrapping_add(1) };
        v = (u16::from(v) * u16::from(volume) >> 6) as u8;
    }
    63u8.wrapping_sub(v) | register & 0xc0
}

impl Driver {
    pub fn new() -> Self {
        let mut d = Self { chip: Opl::new(), told: [0xfc; 256], used: false };
        d.out(0x01, 0x20);
        d.out(0x08, 0);
        d.out(0xbd, 0);
        for c in 0..opl::CHANNELS {
            d.load(c, &EMPTY);
            d.note(c, 0);
        }
        d
    }

    fn out(&mut self, register: u8, value: u8) {
        let told = &mut self.told[usize::from(register)];
        if *told != value {
            *told = value;
            self.chip.write(register, value);
        }
    }

    fn note(&mut self, channel: usize, note: u16) {
        self.out(0xa0 + channel as u8, note as u8);
        self.out(0xb0 + channel as u8, (note >> 8) as u8);
    }

    pub fn load(&mut self, channel: usize, ins: &[u8; 12]) {
        let at = FIRST[channel];
        for (pair, register) in ins[..8].chunks_exact(2).zip([0x20, 0x40, 0x60, 0x80]) {
            self.out(register + at, pair[0]);
            self.out(register + at + SECOND, pair[1]);
        }
        self.out(0xe0 + at, ins[8]);
        self.out(0xe0 + at + SECOND, ins[9]);
        self.out(0xc0 + channel as u8, ins[10]);
    }

    /// Tells the chip what has changed. `volume` is of each channel.
    pub fn update(&mut self, song: &Song, tones: &mut [Tone], volume: impl Fn(usize) -> u8) {
        for (c, t) in tones.iter_mut().enumerate() {
            if std::mem::take(&mut t.moved) {
                let mut hz = t.hz << 1;
                let mut block = 0u32;
                while hz >= CLOCK {
                    block += 1;
                    hz >>= 1;
                }
                let note = ((block << 2 | 32) << 8 | (hz << 10) / CLOCK) as u16;
                if t.key != Key::Hold {
                    self.note(c, note & 0xdfff);
                }
                if t.key != Key::Off {
                    self.note(c, note);
                }
            }
            t.key = Key::Hold;
            let ins = usize::from(t.instrument).checked_sub(1).and_then(|n| song.instruments.get(n));
            if let Some(Kind::Fm(ins)) = ins.filter(|_| t.loud).map(|i| i.kind) {
                let volume = volume(c);
                // Without one oscillator bending the other, both are heard.
                if ins[10] & 1 != 0 {
                    self.out(0x40 + FIRST[c], softer(ins[2], volume));
                }
                self.out(0x40 + FIRST[c] + SECOND, softer(ins[3], volume));
            }
        }
    }
}

/// The rate at which an instrument plays the middle C.
pub fn c2(rate: u32) -> u16 {
    // What does not fit is lost, and not cut to the highest that would.
    let rate = rate as u16;
    if rate < 1000 { C2 as u16 } else { rate }
}

/// Which of the nine a channel of the program is.
pub fn channel(c: usize) -> Option<usize> {
    c.checked_sub(FM).filter(|n| *n < opl::CHANNELS)
}
