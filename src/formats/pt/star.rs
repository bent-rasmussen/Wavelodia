//! What StarTrekker does, which can also make its sounds itself.
//!
//! After the replayer of its successor Audio Sculpture, as it is found in UADE. It does much less than
//! ProTracker: there are no fine tunings, no tempo but the number of ticks, and no commands with an E, which
//! here call programs in machine code.
use super::load::{ROWS, Song, WAVE};
use super::replay::{FIRST, TEMPO, TIMER, WAIT};
use super::tables::{NOTES, PERIODS, SINE};
use crate::chips::amiga::{Board, Register, Replay, Voice};
use crate::engine::Place;
use std::collections::HashSet;
use std::sync::Arc;

/// Clocks until the player has seen to the voices and gets to the noise.
const BUSY: u64 = 1500;
/// It waits so much longer than some lines of the picture.
const REST: u64 = 50;
/// Clocks for each number of it.
const STIR: u64 = 29;

/// A sound the program makes itself: a short wave whose volume and pitch are moved.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Synth {
    pub first: i16,
    /// Where the volume goes, one after the other, and how fast.
    pub levels: [(i16, i16); 3],
    pub hold: i16,
    pub release: i16,
    /// Sine, saw, square or noise.
    pub wave: usize,
    pub fall: i16,
    /// How far and how fast it swings.
    pub depth: i16,
    pub speed: i16,
    /// So many octaves down.
    pub octaves: u16,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
enum Stage {
    #[default]
    Over,
    Level(usize),
    Hold,
    Release,
}

#[derive(Default)]
struct Channel {
    note: [u16; 2],
    /// 0 as long as it has had no sample.
    start: usize,
    words: u16,
    loop_start: usize,
    loop_words: u16,
    volume: u8,
    period: i16,
    /// The pitch with what the commands do to it for the moment.
    heard: i16,
    up: bool,
    glide: u8,
    wanted: i16,
    vibrato: u8,
    vibrato_at: u8,
    /// Set if it plays a sound the program makes.
    synth: Option<Synth>,
    stage: Stage,
    level: i16,
    left: i16,
    /// Half degrees.
    angle: i16,
}

impl Channel {
    fn command(&self) -> u16 {
        self.note[1] >> 8 & 15
    }

    fn value(&self) -> u8 {
        self.note[1] as u8
    }
}

/// The first half of a sine, in degrees. In the program's table the number for 115 is missing.
fn sine(degree: i16) -> i16 {
    let (degree, up) = if degree > 114 { (degree + 1, 1e-9) } else { (degree, 0.0) };
    (128.0 * f64::from(degree).to_radians().sin() + up).floor() as i16
}

pub struct Star {
    song: Arc<Song>,
    board: Board,
    channels: [Channel; 4],
    begun: u64,
    due: u64,
    rest: u64,
    speed: u8,
    count: u8,
    position: usize,
    row: usize,
    jump: bool,
    dma: u8,
    place: Place,
    loops: u32,
    seen: HashSet<(usize, usize)>,
    noise: bool,
}

impl Star {
    pub fn new(song: Arc<Song>) -> Self {
        Self {
            board: Board::new(FIRST, song.memory.clone()),
            channels: Default::default(),
            begun: FIRST,
            due: FIRST,
            rest: REST,
            speed: 6,
            // The first row comes at once.
            count: 5,
            position: 0,
            row: 0,
            jump: false,
            dma: 0,
            place: Place::default(),
            loops: 0,
            seen: HashSet::new(),
            noise: song.synths.iter().flatten().any(|s| s.wave == 3),
            song,
        }
    }

    fn pitch(&mut self, v: usize, period: i16) {
        self.channels[v].heard = period;
        self.board.period(v, period as u16);
    }

    /// The volume of the sounds it makes itself is set when it is their turn.
    fn volume(&mut self, v: usize) {
        if self.channels[v].synth.is_none() {
            self.board.volume(v, self.channels[v].volume);
        }
    }

    fn read_row(&mut self) {
        if !self.seen.insert((self.position, self.row)) {
            self.seen.clear();
            self.seen.insert((self.position, self.row));
            self.loops += 1;
        }
        self.place = Place { position: self.position, row: self.row };
        self.dma = 0;
        (0..4).for_each(|v| self.play(v));
        self.pause();
        (0..4).filter(|v| self.dma >> v & 1 != 0).for_each(|v| self.board.on(v));
        self.pause();
        for v in 0..4 {
            self.board.sound(v, self.channels[v].loop_start, self.channels[v].loop_words.max(1));
            self.volume(v);
        }
        self.row += 1;
        if self.row == ROWS {
            self.next_position();
        }
    }

    /// Lets the chip notice what it was told.
    fn pause(&mut self) {
        self.board.lines(WAIT);
        self.board.now += self.rest;
    }

    fn play(&mut self, v: usize) {
        // A command of the voice before may have moved `position` already.
        let note = self.song.note(self.place.position, self.place.row, v);
        self.channels[v].note = note;
        let number = usize::from(note[0] >> 8 & 0xf0 | note[1] >> 12);
        if let Some(n) = number.checked_sub(1).filter(|&n| n < self.song.samples.len()) {
            let (s, c) = (self.song.samples[n], &mut self.channels[v]);
            (c.start, c.words, c.volume) = (s.start, s.words, s.volume);
            (c.loop_start, c.loop_words) = (s.start + 2 * usize::from(s.loop_start), s.loop_words);
            if s.loop_start > 0 {
                c.words = s.loop_start.wrapping_add(s.loop_words);
            }
            // Without a note, the volume goes on from where it is.
            c.synth = self.song.synths[n];
            let volume = c.synth.map_or(c.volume.into(), |s| loudness(s.first, c.volume));
            self.board.volume(v, volume);
        }
        let c = &mut self.channels[v];
        let pitch = (note[0] & 0xfff) as i16;
        if pitch != 0 {
            match c.synth {
                None if c.words == 0 => self.board.off(v),
                None if matches!(c.command(), 3 | 5) => {
                    c.wanted = if pitch == c.period { 0 } else { pitch };
                    c.up = pitch < c.period;
                }
                _ => self.begin(v, pitch),
            }
        }
        self.more(v);
    }

    fn begin(&mut self, v: usize, pitch: i16) {
        let c = &mut self.channels[v];
        c.vibrato_at = 0;
        let mut period = pitch;
        if let Some(s) = c.synth {
            (c.start, c.words) = (self.song.waves + WAVE * s.wave, WAVE as u16 / 2);
            (c.loop_start, c.loop_words) = (c.start, c.words);
            (c.level, c.stage, c.angle) = (s.first, Stage::Level(0), 0);
            period = ((pitch as u32) << s.octaves.min(15)) as i16;
        }
        c.period = period;
        let (start, words) = (c.start, c.words);
        self.board.off(v);
        self.board.sound(v, start, words);
        self.pitch(v, period);
        self.dma |= 1 << v;
    }

    /// The commands that do something when a row begins.
    fn more(&mut self, v: usize) {
        let c = &mut self.channels[v];
        let value = c.value();
        match c.command() {
            0xb => {
                // One less, because the next one follows.
                (self.position, self.jump) = (usize::from(value.wrapping_sub(1)), true);
            }
            0xc => {
                c.volume = value.min(64);
                self.board.volume(v, c.volume);
            }
            // Always to the top of the next pattern.
            0xd => self.jump = true,
            0xf => self.speed = value.clamp(1, 31),
            _ => {}
        }
    }

    /// The commands that go on in every tick but the first.
    fn effects(&mut self, v: usize) {
        let c = &mut self.channels[v];
        let (value, period) = (c.value(), c.period);
        if c.note[1] & 0xfff == 0 {
            return self.pitch(v, period);
        }
        match c.command() {
            0 => {
                let up = match self.count % 3 {
                    0 => return self.pitch(v, period),
                    1 => value >> 4,
                    _ => value & 15,
                };
                let table = &PERIODS[..NOTES];
                let n = table.iter().position(|&p| period & 0xfff >= p).unwrap_or(NOTES - 1) + usize::from(up);
                // Too high for the table, it reads what the player has behind it.
                let behind = [u16::from(self.speed) << 8 | u16::from(self.count), (self.row as u16) << 4, (self.position as u16) << 8, self.dma.into()];
                self.pitch(v, table.get(n).copied().or_else(|| behind.get(n - NOTES).map(|&b| b as i16)).unwrap_or(0));
            }
            1 => {
                c.period = c.period.wrapping_sub(value.into()).max(113);
                let period = c.period;
                self.pitch(v, period);
            }
            2 => {
                c.period = c.period.wrapping_add(value.into()).min(856);
                let period = c.period;
                self.pitch(v, period);
            }
            3 => {
                if value != 0 {
                    c.glide = value;
                    c.note[1] &= 0xff00;
                }
                self.glide(v);
            }
            4 => {
                if value != 0 {
                    c.vibrato = value;
                }
                self.vibrato(v);
            }
            5 => {
                self.glide(v);
                self.volume_slide(v);
            }
            6 => {
                self.vibrato(v);
                self.volume_slide(v);
            }
            0xe => {}
            command => {
                if c.synth.is_none() {
                    self.board.period(v, period as u16);
                }
                if command == 0xa {
                    self.volume_slide(v);
                }
            }
        }
    }

    fn glide(&mut self, v: usize) {
        let c = &mut self.channels[v];
        if c.wanted == 0 {
            return;
        }
        let by = i16::from(c.glide);
        c.period = if c.up { c.period.wrapping_sub(by) } else { c.period.wrapping_add(by) };
        if if c.up { c.period <= c.wanted } else { c.period >= c.wanted } {
            (c.period, c.wanted) = (c.wanted, 0);
        }
        let period = c.period;
        self.pitch(v, period);
    }

    fn vibrato(&mut self, v: usize) {
        let c = &mut self.channels[v];
        let off = (u16::from(SINE[usize::from(c.vibrato_at >> 2 & 31)]) * u16::from(c.vibrato & 15) >> 7) as i16;
        let period = if c.vibrato_at >= 128 { c.period.wrapping_sub(off) } else { c.period.wrapping_add(off) };
        c.vibrato_at = c.vibrato_at.wrapping_add(c.vibrato >> 2 & 0x3c);
        self.pitch(v, period);
    }

    fn volume_slide(&mut self, v: usize) {
        let c = &mut self.channels[v];
        let value = c.value();
        c.volume = if value >> 4 != 0 { (c.volume + (value >> 4)).min(64) } else { c.volume.saturating_sub(value & 15) };
        self.volume(v);
    }

    fn next_position(&mut self) {
        (self.row, self.jump) = (0, false);
        self.position = (self.position + 1) & 127;
        if self.position >= self.song.positions() {
            self.position = self.song.restart;
        }
    }

    /// Moves the sounds the program makes itself.
    fn shape(&mut self, v: usize) {
        let c = &mut self.channels[v];
        let Some(s) = c.synth.filter(|_| c.stage != Stage::Over) else { return };
        let mut over = false;
        match c.stage {
            Stage::Level(n) => {
                let (to, by) = s.levels[n];
                let below = c.level < to;
                c.level = match c.level {
                    l if l == to => to,
                    l if below => l.wrapping_add(by),
                    l => l.wrapping_sub(by),
                };
                if if below { c.level >= to } else { c.level <= to } {
                    c.level = to;
                    c.stage = if n < 2 { Stage::Level(n + 1) } else { Stage::Hold };
                    c.left = s.hold;
                }
            }
            Stage::Hold => {
                c.left = c.left.wrapping_sub(1);
                if c.left < 0 {
                    c.stage = Stage::Release;
                }
            }
            _ => {
                c.level = c.level.wrapping_sub(s.release);
                if c.level < 0 {
                    (c.level, c.stage, c.synth, over) = (0, Stage::Over, None, true);
                }
            }
        }
        let volume = loudness(c.level, c.volume);
        c.heard = c.heard.wrapping_add(s.fall);
        c.period = c.period.wrapping_add(s.fall);
        let (half, back) = if c.angle >= 360 { (c.angle - 360, true) } else { (c.angle, false) };
        let swing = s.depth.wrapping_mul(sine(half / 2)) >> 7;
        let period = c.heard.wrapping_add(if back { -swing } else { swing });
        c.angle = c.angle.wrapping_add(s.speed.wrapping_mul(2));
        if c.angle >= 720 {
            c.angle -= 720;
        }
        if over {
            self.board.off(v);
        }
        self.board.volume(v, volume);
        self.board.period(v, period as u16);
    }

    /// The noise is new in each tick. The Amiga gets its chance from how far the picture has come in its line.
    fn stir(&mut self) {
        self.board.now += BUSY;
        self.board.settle();
        let mut n = 0x7327u16;
        let at = self.song.waves + 3 * WAVE;
        for (k, b) in self.board.memory[at..at + WAVE].iter_mut().enumerate() {
            *b = n as i8;
            let beam = (self.board.now + STIR * k as u64) % crate::chips::amiga::LINE;
            n = (n & 0xff00 | (n as u8).wrapping_add(beam as u8) as u16) ^ 0x7c;
            n = n.rotate_left(3);
        }
    }
}

fn loudness(level: i16, volume: u8) -> u8 {
    // The chip looks at seven bits.
    ((u32::from(level as u16 >> 2) * u32::from(volume) & 0xffff) >> 6) as u8 & 0x7f
}

impl Replay for Star {
    fn tick(&mut self) -> Option<u64> {
        self.begun = self.due;
        // A tick that takes too long makes the next one late.
        self.board.now = self.board.now.max(self.due);
        self.due += TIMER * (u64::from(TEMPO / 125) + 1);
        self.count = self.count.wrapping_add(1);
        if self.count >= self.speed {
            self.count = 0;
            self.read_row();
        } else {
            (0..4).for_each(|v| self.effects(v));
        }
        if self.jump {
            self.next_position();
        }
        (0..4).for_each(|v| self.shape(v));
        if self.noise {
            self.stir();
        }
        self.board.now = self.board.now.max(self.due);
        self.board.settle();
        Some(self.due - self.begun)
    }

    fn levels(&mut self) -> Vec<Vec<(u64, f32)>> {
        self.board.levels(self.begun, self.due)
    }

    fn voices(&mut self) -> Vec<Voice> {
        let mut all = self.board.voices();
        let noise = self.song.waves + 3 * WAVE;
        for v in all.iter_mut().filter(|v| self.noise && v.next.start == noise) {
            v.made = self.board.memory.get(noise..noise + WAVE).map(<[i8]>::to_vec);
        }
        all
    }

    fn place(&self) -> Place {
        self.place
    }

    fn loops(&self) -> u32 {
        self.loops
    }

    fn mute(&mut self, on: bool) {
        self.board.chips.iter_mut().for_each(|c| c.mute = on);
    }

    fn compare(&mut self, first: u64) {
        (self.board.now, self.due, self.board.log) = (first, first, Some(Vec::new()));
        // The processor there is very fast.
        self.rest = 0;
        self.board.chips.iter_mut().for_each(|c| c.late = true);
    }

    fn log(&mut self) -> Vec<(u64, usize, Register, u16)> {
        self.board.log.as_mut().map(std::mem::take).unwrap_or_default()
    }
}
