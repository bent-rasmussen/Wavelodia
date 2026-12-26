//! TFMX on the Atari ST, written from the player "TFMX ST" by Chris Huelsbeck as UADE has it, where
//! Wanted Team made it play on an Amiga. The patterns are the same as on the Amiga, and the sounds are the
//! same kind of programs, but with commands of their own for the other chip.
//!
//! Voices 0 to 2 are the chip's. The fourth has its pitch in the period of the envelope and its volume in
//! that of the noise.
use super::load::{Song, long, word};
use super::motion::{Motion, tuned};
use super::replay::{End, PATIENCE};
use super::sequence::{Order, Sequence};
use super::tracks::{PERIODS, Rounds};
use crate::chips::ym::{self, PICTURE, Speech, Ym};
use crate::engine::{PAULA_HZ, Place};
use std::sync::Arc;

/// From C to B, five octaves and a bit. Every other number here is as on the Amiga.
const PITCHES: [u16; 64] = [
    2703, 2551, 2407, 2273, 2145, 2025, 1911, 1804, 1703, 1607, 1517, 1432, 1351, 1275, 1203, 1136, 1072, 1012, 955, 902, 851, 803, 758, 716, 675, 637, 601, 568, 536, 506, 477, 451,
    425, 401, 379, 358, 337, 318, 300, 284, 268, 253, 238, 225, 212, 200, 189, 179, 168, 159, 150, 142, 134, 126, 119, 112, 106, 100, 94, 89, 84, 79, 75, 71,
];
/// Ticks that sounds are given to end after the last pattern has, and how long silence must last.
const LAST: u32 = 250;
const QUIET: u32 = 25;
/// Tunes whose tracks go round apart are over after this at the earliest.
const APART: u64 = 120 * ym::STEPS as u64;

/// Where each voice has its pitch and its volume.
const PITCH: [usize; 4] = [0, 2, 4, 11];
const VOLUME: [usize; 4] = [8, 9, 10, 6];
const MIXER: usize = 7;
const SHAPE: usize = 13;
/// A volume that leaves it to the envelope.
const BY_ENVELOPE: u8 = 16;

#[derive(Clone, Copy, Default)]
struct Voice {
    running: bool,
    /// A new sound is given a tick before anything moves.
    begun: bool,
    note_before: u8,
    note: u8,
    loudness: u8,
    detune: i16,
    sound: usize,
    at: u16,
    back: (usize, u16),
    wait: u16,
    repeat: u8,

    motion: Motion,
    held: bool,
    once: bool,
    /// The chip shapes its volume.
    shaped: bool,
    /// A recording plays, and its volume is left alone.
    speaks: bool,
}

pub struct Replayer {
    data: Vec<u8>,
    sounds: usize,
    samples: Arc<[i8]>,
    sequence: Sequence,
    voices: [Voice; 4],
    /// What the chip gets at the end of the tick, and whether its envelope is to begin again.
    registers: [u8; 14],
    strike: bool,
    pub chip: Ym,
    /// How long each volume of a recording lasts, in steps of the chip.
    pace: f64,
    idle: u32,
    steps: u64,
    rounds: Rounds,
}

impl Replayer {
    /// `tune` counts through `Song::tunes`.
    pub fn new(song: &Song, tune: usize) -> Self {
        let tune = song.tunes[tune.min(song.tunes.len() - 1)];
        let (sequence, orders) = Sequence::new(song, tune, tune.speed);
        let mut r = Self {
            data: song.data.clone(),
            sounds: song.sounds,
            samples: song.samples.clone().into(),
            sequence,
            voices: Default::default(),
            // As the player leaves them before the first note.
            registers: [0, 0, 0, 0, 0, 4, 0, 0x3f, 0, 0, 0, 0, 0, 0],
            strike: false,
            chip: Ym::default(),
            pace: speed(576),
            idle: 0,
            steps: 0,
            rounds: Rounds::new(APART),
        };
        r.obey(orders);
        r
    }

    pub fn place(&self) -> Place {
        self.sequence.tracks.place()
    }

    pub fn loops(&self) -> u32 {
        self.rounds.loops
    }

    fn end(&self) -> End {
        End { stopped: self.sequence.stopped, idle: self.sequence.tracks.idle() && self.voices.iter().all(|v| !v.running || v.begun) }
    }

    /// Plays a tick and returns its length in steps of the chip; `None` once the song is over.
    pub fn tick(&mut self) -> Option<u64> {
        let end = self.end();
        if end.stopped {
            return None;
        }
        self.idle = if end.idle { self.idle + 1 } else { 0 };
        let quiet = self.chip.speech.is_none() && self.registers[8..11].iter().all(|v| v & 31 == 0);
        if self.idle >= LAST || self.idle >= QUIET && quiet {
            return None;
        }
        (0..4).for_each(|n| self.voice(n));
        let (orders, ended, state) = self.sequence.tick(&self.data);
        self.obey(orders);
        self.rounds.count(self.steps, ended, state);
        self.chip.write(&self.registers, std::mem::take(&mut self.strike));
        self.chip.run(PICTURE);
        self.steps += PICTURE;
        Some(PICTURE)
    }

    fn obey(&mut self, orders: Vec<Order>) {
        for o in orders {
            match o {
                Order::Note(n) => self.note(n),
                Order::Silence(v) => self.silence(v),
                // Only the Amiga has a timer to set or voices to share.
                Order::Beats(_) | Order::Share(_) => {}
            }
        }
    }

    fn sound(&self, number: u8) -> usize {
        long(&self.data, self.sounds + 4 * usize::from(number)) as usize
    }

    /// A note, or one of the commands that go to a voice.
    fn note(&mut self, [a, b, c, d]: [u8; 4]) {
        let sound = self.sound(b);
        let v = &mut self.voices[usize::from(c & 3)];
        match a {
            0xf7 => (v.motion.envelope_by, v.motion.envelope, v.motion.envelope_wait, v.motion.envelope_to) = (b, (c >> 4) + 1, (c >> 4) + 1, d),
            0xf6 => (v.motion.vibrato, v.motion.vibrato_wait, v.motion.vibrato_by, v.motion.vibrato_at) = (b & 0xfe, b >> 1, d as i8, 0),
            0xf5 => v.held = false,
            0xbf.. => {
                v.motion.glide_to(b, d.into());
                v.note = a & 0x3f;
                // These are the Amiga's. It was left like that.
                v.motion.period = PERIODS[usize::from(v.note)];
            }
            _ => {
                v.detune = (d as i8).into();
                v.loudness = c >> 4;
                (v.note_before, v.note) = (v.note, a);
                if v.sound != sound {
                    v.once = false;
                }
                (v.sound, v.at, v.wait) = (sound, 0, 0);
                (v.begun, v.repeat, v.running, v.held) = (false, 0, true, true);
            }
        }
    }

    fn silence(&mut self, number: u8) {
        let n = usize::from(number & 3);
        if number & 15 >= 6 {
            self.open(n, Some(false), Some(false));
            self.voices[n].shaped = false;
        }
        self.voices[n].running = false;
    }

    /// Lets the tone and the noise through to a voice, or not. The fourth has nothing to let through.
    fn open(&mut self, n: usize, tone: Option<bool>, noise: Option<bool>) {
        for (first, on) in [(0, tone), (3, noise)] {
            if let Some(on) = on.filter(|_| n < 3) {
                let bit = 1 << (first + n);
                self.registers[MIXER] = if on { self.registers[MIXER] & !bit } else { self.registers[MIXER] | bit };
            }
        }
    }

    fn pitch(&mut self, at: usize, period: u16) {
        [self.registers[at], self.registers[at + 1]] = period.to_le_bytes();
    }

    fn voice(&mut self, n: usize) {
        let v = &mut self.voices[n];
        if v.running {
            if v.wait > 0 {
                v.wait -= 1;
            } else {
                let mut left = PATIENCE;
                while self.command(n) {
                    left -= 1;
                    if left == 0 {
                        self.voices[n].running = false;
                        break;
                    }
                }
            }
        }
        let v = &mut self.voices[n];
        if std::mem::replace(&mut v.begun, true) {
            if let Some(p) = v.motion.vibrate() {
                self.pitch(PITCH[n], p);
            }
            if let Some(p) = self.voices[n].motion.glide() {
                self.pitch(PITCH[n], p);
            }
            self.voices[n].motion.shape();
        }
        self.sequence.fade.tick();
        let v = &mut self.voices[n];
        let volume = self.sequence.fade.apply(v.motion.volume);
        if self.sequence.fade.soft() {
            v.shaped = false;
        }
        if !v.speaks {
            let volume = volume >> 2;
            self.registers[VOLUME[n]] = if volume & 16 != 0 { 15 } else { volume } | if v.shaped { BY_ENVELOPE } else { 0 };
        }
    }

    /// Runs the next command of a voice's sound; false when that is all for this tick.
    fn command(&mut self, n: usize) -> bool {
        let v = &mut self.voices[n];
        let here = v.sound + 4 * usize::from(v.at);
        let [a, b, c, d] = long(&self.data, here).to_be_bytes();
        let x = u16::from_be_bytes([c, d]);
        let mut next = v.at.wrapping_add(1);
        let mut more = true;
        match a {
            0x04 => {
                // The other kind waits for something no sound on this machine has.
                if b & 1 != 0 {
                    return false;
                }
                v.wait = x;
                more = false;
            }
            0x05 | 0x10 => {
                if a == 0x05 || v.held {
                    if v.repeat == 0 {
                        v.repeat = b;
                        next = x;
                    } else {
                        v.repeat -= 1;
                        if v.repeat > 0 {
                            next = x;
                        }
                    }
                }
            }
            0x06 | 0x15 => {
                if a == 0x15 {
                    v.back = (v.sound, v.at);
                }
                (v.repeat, v.once) = (0, false);
                let sound = self.sound(b & 0x7f);
                self.voices[n].sound = sound;
                next = x;
            }
            0x07 => {
                v.running = false;
                return false;
            }
            0x08 | 0x09 | 0x1f | 0x43 => {
                let from = match a {
                    0x09 => 0,
                    0x1f => v.note_before,
                    _ => v.note,
                };
                self.tone(n, if a == 0x43 { PITCH[3] } else { PITCH[n] }, b.wrapping_add(from), x as i16);
                more = a == 0x43;
            }
            0x0a | 0x40 => (v.motion.envelope, v.motion.vibrato, v.motion.portamento, v.shaped) = (0, 0, 0, false),
            0x0b => v.motion.glide_to(b, x),
            0x0c => {
                (v.motion.vibrato, v.motion.vibrato_wait, v.motion.vibrato_by) = (b, b >> 1, d as i8);
                if v.motion.portamento == 0 {
                    v.motion.vibrato_at = 0;
                }
            }
            0x0d | 0x0e => {
                let loudness = v.loudness.wrapping_mul(3);
                // The note as well, all in one.
                if c == 0xfe {
                    let note = v.note;
                    self.tone(n, PITCH[n], b.wrapping_add(note), 0);
                }
                self.voices[n].motion.volume = if a == 0x0d { loudness.wrapping_add(d) } else { d };
            }
            0x0f => (v.motion.envelope, v.motion.envelope_wait, v.motion.envelope_by, v.motion.envelope_to) = (c, c, b, d),
            0x14 => {
                if v.held {
                    if v.repeat == 0 {
                        v.repeat = d;
                        return false;
                    }
                    v.repeat -= 1;
                    if v.repeat > 0 {
                        return false;
                    }
                }
            }
            0x16 => {
                v.sound = v.back.0;
                next = v.back.1.wrapping_add(1);
            }
            0x17 => v.motion.period = x,
            0x1c if b < v.note => next = x,
            0x1d if b < v.motion.volume => next = x,
            0x21 => {
                let note = [v.note, b, c | v.loudness << 4, d];
                self.note(note);
                // It may have been meant for this voice, which then leaves out the first command.
                next = self.voices[n].at.wrapping_add(1);
            }
            0x30 => {
                if v.once {
                    next = x;
                }
                v.once = true;
            }
            0x31 => self.note([0xf5, b, c, d]),
            0x32 | 0x33 => {
                let to = here + 2 * usize::from(b);
                let old = word(&self.data, to);
                let new = if a == 0x32 { old.wrapping_add(x) } else { old & x };
                if let Some(p) = self.data.get_mut(to..to + 2) {
                    p.copy_from_slice(&new.to_be_bytes());
                }
            }
            0x41 => self.open(n, Some(b != 0), Some(d != 0)),
            0x42 => {
                v.shaped = true;
                (self.registers[SHAPE], self.registers[12], self.registers[11]) = (b, c, d);
                self.strike = true;
            }
            0x44 => self.voices[3].motion.volume = b,
            0x45 => {
                v.motion.period = x;
                self.pitch(PITCH[n], x);
            }
            0x47 => self.registers[MIXER] = self.registers[MIXER] & b | d,
            0x48 => {
                v.speaks = true;
                // A tone with a period of nought is far too high to hear.
                self.open(n, Some(true), Some(false));
                self.pitch(PITCH[n], 0);
                self.voices[n].motion.period = 0;
                let at = long(&self.data, here) as usize & 0xf_ffff;
                // The fourth has nowhere to speak.
                self.chip.speech = (n < 3).then(|| Speech::new(n, self.samples.clone(), at, self.pace));
            }
            0x49 => {
                self.pace = speed(x);
                if let Some(s) = &mut self.chip.speech {
                    s.every = self.pace;
                }
            }
            0x4a => {
                v.speaks = false;
                self.chip.speech = None;
            }
            // What only the Amiga's chip has, messages for the game, and arpeggios, which no song here uses.
            ..0x50 => {}
            _ => more = false,
        }
        self.voices[n].at = next;
        more
    }

    /// Sets a voice to a note, with the period in the registers from `at`.
    fn tone(&mut self, n: usize, at: usize, note: u8, by: i16) {
        let v = &mut self.voices[n];
        v.motion.period = tuned(PITCHES[usize::from(note & 0x3f)], v.detune.wrapping_add(by));
        if v.motion.portamento == 0 {
            let period = v.motion.period;
            self.pitch(at, period);
        }
    }
}

/// A recording's pace is given in the Amiga's clocks.
fn speed(period: u16) -> f64 {
    f64::from(period.max(100)) / PAULA_HZ * ym::STEPS
}
