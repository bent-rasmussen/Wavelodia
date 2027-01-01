//! Tick by tick what ProTracker 2.3 does, with its mistakes.
use super::load::{ROWS, Song, Tracker};
use super::pc;
use super::tables::{INVERT, NOTES, PERIODS, SINE};
use crate::chips::amiga::{Board, Register, Replay, Segment, Voice};
use crate::engine::Place;
use std::collections::HashSet;
use std::sync::Arc;

/// Paula clocks for one of the timer that calls the player.
pub(super) const TIMER: u64 = 5;
/// The timer counts from this, divided by the tempo.
pub(super) const TEMPO: u32 = 1_773_447;
/// Lines of the picture until the chip has noticed what it was told.
pub(super) const WAIT: u64 = 5;
/// Player and picture start at different times. The first tick comes so far into a line.
pub(super) const FIRST: u64 = 117;
/// Longer loops are not worth making anew because a byte of them has changed.
const SMALL: usize = 512;

#[derive(Default)]
struct Channel {
    note: [u16; 2],
    /// 0 as long as it has had no sample.
    start: usize,
    words: u16,
    loop_start: usize,
    loop_words: u16,
    /// Which byte of the loop was turned over last.
    turned: usize,
    turning: u8,
    finetune: u8,
    volume: u8,
    period: i16,
    /// How vibrato and tremolo swing, four bits each.
    waves: u8,
    /// Whether tone portamento goes by notes, and how fast the loop is turned over.
    gliss: bool,
    invert: u8,
    vibrato: u8,
    vibrato_at: u8,
    tremolo: u8,
    tremolo_at: u8,
    glide: u8,
    wanted: i16,
    up: bool,
    offset: u8,
    loop_row: usize,
    /// A volume slide that goes on by itself, which only the early programs had.
    fade: u8,
    loop_count: u8,
}

impl Channel {
    fn command(&self) -> u16 {
        self.note[1] >> 8 & 15
    }

    fn value(&self) -> u8 {
        self.note[1] as u8
    }

    fn low(&self) -> u8 {
        self.value() & 15
    }

    fn pitch(&self) -> i16 {
        (self.note[0] & 0xfff) as i16
    }

}

/// The table of periods, and how far apart its rows are.
struct Table {
    all: Vec<i16>,
    width: usize,
    /// Of a tracker on a PC: it goes further, and counts in quarters of a clock.
    pc: bool,
}

impl Table {
    /// Of the notes for this tuning, which one the period belongs to. The zero at the end takes them all, and
    /// one that has slid below zero counts as very low.
    fn find(&self, finetune: u8, period: i16) -> Option<usize> {
        if self.pc {
            return Some(pc::nearest(&self.all[usize::from(finetune) * self.width..][..self.width], period));
        }
        self.all[usize::from(finetune) * self.width..][..NOTES].iter().position(|&p| period as u16 >= p as u16)
    }

    fn period(&self, finetune: u8, note: usize) -> i16 {
        // On a PC nothing is read that lies behind the last note.
        let note = if self.pc { note.min(self.width - 1) } else { note };
        self.all.get(usize::from(finetune) * self.width + note).copied().unwrap_or(0)
    }

    /// The one that is written in the file.
    fn written(&self, period: i16) -> Option<usize> {
        self.find(0, if self.pc { period * pc::PARTS } else { period })
    }

    /// The last note if it is too high for all.
    fn nearest(&self, finetune: u8, period: i16) -> usize {
        self.find(finetune, period).unwrap_or(NOTES - 2)
    }
}

/// The next value of a swinging thing with this depth: how far it is off.
fn swing(shape: u8, at: u8, falling: bool, depth: u8) -> u16 {
    let step = at >> 2 & 31;
    let size = match shape & 3 {
        0 => SINE[usize::from(step)],
        1 if falling => 255 - (step << 3),
        1 => step << 3,
        _ => 255,
    };
    u16::from(size) * u16::from(depth & 15)
}

/// Both halves of a value that keep what they were if they are zero.
fn halves(old: &mut u8, new: u8) {
    if new & 15 != 0 {
        *old = *old & 0xf0 | new & 15;
    }
    if new & 0xf0 != 0 {
        *old = *old & 15 | new & 0xf0;
    }
}

pub struct Replayer {
    song: Arc<Song>,
    board: Board,
    channels: [Channel; 4],
    begun: u64,
    due: u64,
    wait: u64,
    table: Table,
    /// Which bits of a value the next slide looks at.
    mask: u8,
    timer: u32,
    speed: u8,
    count: u8,
    position: usize,
    row: usize,
    /// Where the song is to go on after this row.
    break_row: usize,
    jump: bool,
    repeat: bool,
    delay: u8,
    delaying: u8,
    /// Voices to be switched on when the row has been read.
    dma: u8,
    stopped: bool,
    filter: Option<bool>,
    place: Place,
    loops: u32,
    seen: HashSet<(usize, usize, [u8; 4])>,
    /// The memory as it was before a loop was turned over.
    before: Option<Vec<i8>>,
}

impl Replayer {
    pub fn new(song: Arc<Song>) -> Self {
        let mut board = Board::new(FIRST, song.memory.clone());
        let timer = song.timer;
        let pc = song.made_with == Tracker::Other;
        let table = if pc { Table { all: pc::PERIODS.clone(), width: pc::NOTES, pc } } else { Table { all: PERIODS.to_vec(), width: NOTES, pc } };
        if pc {
            board.set_free();
        }
        Self {
            board,
            song,
            channels: Default::default(),
            begun: FIRST,
            due: FIRST,
            wait: WAIT,
            table,
            mask: 0xff,
            timer,
            speed: 6,
            // The first row comes at once.
            count: 5,
            position: 0,
            row: 0,
            break_row: 0,
            jump: false,
            repeat: false,
            delay: 0,
            delaying: 0,
            dma: 0,
            stopped: false,
            filter: None,
            place: Place::default(),
            loops: 0,
            seen: HashSet::new(),
            before: None,
        }
    }

    fn read_row(&mut self) {
        let counts = [0, 1, 2, 3].map(|v| self.channels[v].loop_count);
        if !self.seen.insert((self.position, self.row, counts)) {
            // Everything from here on has been heard.
            self.seen.clear();
            self.seen.insert((self.position, self.row, counts));
            self.loops += 1;
        }
        self.place = Place { position: self.position, row: self.row };
        self.dma = 0;
        for v in 0..4 {
            self.play(v);
            self.board.volume(v, self.channels[v].volume);
        }
        self.board.lines(self.wait);
        (0..4).filter(|v| self.dma >> v & 1 != 0).for_each(|v| self.board.on(v));
        self.board.lines(self.wait);
        for v in (0..4).rev() {
            self.board.sound(v, self.channels[v].loop_start, self.channels[v].loop_words);
        }
    }

    fn set_period(&mut self, v: usize) {
        self.board.period(v, self.channels[v].period as u16);
    }

    /// Reads a note and begins it.
    fn play(&mut self, v: usize) {
        if self.channels[v].note == [0; 2] && self.song.made_with != Tracker::Ultimate {
            self.set_period(v);
        }
        // A command of the voice before may have moved `position` already.
        let note = self.song.note(self.place.position, self.place.row, v);
        let c = &mut self.channels[v];
        c.note = note;
        let number = usize::from(note[0] >> 8 & 0xf0 | note[1] >> 12) & 31;
        if let Some(s) = number.checked_sub(1).map(|n| &self.song.samples[n]) {
            (c.start, c.words, c.finetune, c.volume, c.loop_words) = (s.start, s.words, s.finetune, s.volume, s.loop_words);
            c.loop_start = s.start + 2 * usize::from(s.loop_start);
            c.turned = c.loop_start;
            if s.loop_start > 0 {
                c.words = s.loop_start.wrapping_add(s.loop_words);
            }
        }
        if c.pitch() == 0 {
            return self.more(v);
        }
        let pc = self.table.pc;
        if self.song.made_with == Tracker::Early {
            if c.command() == 0xe {
                c.fade = c.value();
            } else if c.value() == 0 {
                c.fade = 0;
            }
        }
        match c.command() {
            0xe if c.value() >> 4 == 5 => {
                c.finetune = c.low();
                self.begin(v);
            }
            3 | 5 => {
                self.aim(v);
                self.more(v);
            }
            // Without a sample number, it begins further and further in.
            9 if !pc => {
                self.more(v);
                self.begin(v);
            }
            _ => self.begin(v),
        }
    }

    fn begin(&mut self, v: usize) {
        let c = &mut self.channels[v];
        // One that is too high for all notes finds the zero.
        c.period = if self.song.made_with.old() { c.pitch() } else { self.table.period(c.finetune, self.table.written(c.pitch()).unwrap_or(NOTES)) };
        // A note that is to come later.
        if c.note[1] & 0xff0 != 0xed0 {
            if c.waves & 4 == 0 {
                c.vibrato_at = 0;
            }
            if c.waves & 0x40 == 0 {
                c.tremolo_at = 0;
            }
            if c.start == 0 {
                (c.loop_start, c.turned, c.loop_words) = (0, 0, 1);
            }
            let (mut start, mut words) = (c.start, if c.start == 0 { 1 } else { c.words });
            if self.table.pc && c.command() == 9 {
                c.offset = if c.value() == 0 { c.offset } else { c.value() };
                let skip = u16::from(c.offset) << 7;
                (start, words) = if skip < words { (start + 2 * usize::from(skip), words - skip) } else { (start, 1) };
            }
            self.board.off(v);
            self.board.sound(v, start, words);
            self.set_period(v);
            self.dma |= 1 << v;
        }
        self.more(v);
    }

    /// What a tone portamento is to reach.
    fn aim(&mut self, v: usize) {
        let c = &mut self.channels[v];
        let n = match self.table.written(c.pitch()) {
            Some(n) if self.table.pc => n,
            _ => self.table.nearest(c.finetune, c.pitch()).saturating_sub(usize::from(c.finetune & 8 != 0)),
        };
        let to = self.table.period(c.finetune, n);
        c.up = c.period > to;
        c.wanted = if c.period == to { 0 } else { to };
    }

    /// The commands that do something when a row begins.
    fn more(&mut self, v: usize) {
        let c = &mut self.channels[v];
        let value = c.value();
        match c.command() {
            9 if self.table.pc => self.set_period(v),
            9 => {
                if value != 0 {
                    c.offset = value;
                }
                let words = u16::from(c.offset) << 7;
                if words < c.words {
                    c.words -= words;
                    c.start += 2 * usize::from(words);
                } else {
                    c.words = 1;
                }
            }
            0xb => {
                // One less, because the next one follows. From 0 it goes round to the end and on to the first.
                self.position = usize::from(value.wrapping_sub(1));
                (self.break_row, self.jump) = (0, true);
            }
            0xc => c.volume = value.min(64),
            0xd => {
                let row = 10 * usize::from(value >> 4) + usize::from(value & 15);
                (self.break_row, self.jump) = (if row < ROWS { row } else { 0 }, true);
            }
            0xe if self.song.made_with != Tracker::Early => self.extended(v),
            0xf => match value {
                0 => self.stopped = true,
                ..32 => (self.speed, self.count) = (value, 0),
                // The timer runs to its end before it takes up the new number.
                _ => self.timer = TEMPO / u32::from(value),
            },
            // In the first program the last tone of a chord stays until something else is played.
            _ if self.song.made_with == Tracker::Ultimate => {}
            _ => self.set_period(v),
        }
    }

    fn extended(&mut self, v: usize) {
        let first = self.count == 0;
        let c = &mut self.channels[v];
        let x = c.low();
        match c.value() >> 4 {
            0 => self.filter = Some(x & 1 == 0),
            1 if first => {
                self.mask = 15;
                self.slide_up(v, x);
            }
            2 if first => {
                self.mask = 15;
                self.slide_down(v, x);
            }
            3 => c.gliss = x != 0,
            4 => c.waves = c.waves & 0xf0 | x,
            5 => c.finetune = x,
            6 if first => {
                if x == 0 {
                    c.loop_row = self.row;
                } else {
                    if c.loop_count == 0 {
                        c.loop_count = x;
                    } else {
                        c.loop_count -= 1;
                        if c.loop_count == 0 {
                            return;
                        }
                    }
                    (self.break_row, self.repeat) = (c.loop_row, true);
                }
            }
            7 => c.waves = c.waves & 15 | x << 4,
            9 if x > 0 && !(first && c.pitch() > 0) && self.count.is_multiple_of(x) => self.again(v),
            0xa if first => c.volume = (c.volume + x).min(64),
            0xb if first => c.volume = c.volume.saturating_sub(x),
            0xc if self.count == x => c.volume = 0,
            0xd if self.count == x && c.pitch() > 0 => self.again(v),
            0xe if first && self.delaying == 0 => self.delay = x + 1,
            0xf if first => {
                c.invert = x;
                self.turn_over(v);
            }
            _ => {}
        }
    }

    /// Starts the note once more.
    fn again(&mut self, v: usize) {
        let c = &self.channels[v];
        let (start, words, loop_start, loop_words) = (c.start, if c.start == 0 { 1 } else { c.words }, c.loop_start, c.loop_words);
        self.board.off(v);
        self.board.sound(v, start, words);
        self.set_period(v);
        self.board.lines(self.wait);
        self.board.on(v);
        self.board.lines(self.wait);
        self.board.sound(v, loop_start, loop_words);
    }

    /// Changes a loop byte by byte, for good.
    fn turn_over(&mut self, v: usize) {
        let c = &mut self.channels[v];
        c.turning += INVERT[usize::from(c.invert)];
        if c.invert == 0 || c.turning < 128 {
            return;
        }
        c.turning = 0;
        if c.loop_start == 0 {
            return;
        }
        c.turned += 1;
        if c.turned >= c.loop_start + 2 * usize::from(c.loop_words) {
            c.turned = c.loop_start;
        }
        let at = c.turned;
        self.board.settle();
        if self.before.is_none() {
            self.before = Some(self.board.memory.clone());
        }
        if let Some(b) = self.board.memory.get_mut(at) {
            *b = !*b;
        }
    }

    fn slide_up(&mut self, v: usize, by: u8) {
        let by = by & std::mem::replace(&mut self.mask, 0xff);
        let c = &mut self.channels[v];
        if self.table.pc {
            c.period = (c.period - i16::from(by) * pc::PARTS).max(pc::ends()[0]);
            return self.set_period(v);
        }
        c.period = c.period.wrapping_sub(by.into());
        // It looks at twelve bits only, so what falls below zero is not noticed.
        if c.period & 0xfff < 113 {
            c.period = (c.period as u16 & 0xf000 | 113) as i16;
        }
        self.board.period(v, c.period as u16 & 0xfff);
    }

    fn slide_down(&mut self, v: usize, by: u8) {
        let by = by & std::mem::replace(&mut self.mask, 0xff);
        let c = &mut self.channels[v];
        if self.table.pc {
            c.period = (c.period + i16::from(by) * pc::PARTS).min(pc::ends()[1]);
            return self.set_period(v);
        }
        c.period = c.period.wrapping_add(by.into());
        if c.period & 0xfff > 856 {
            c.period = (c.period as u16 & 0xf000 | 856) as i16;
        }
        self.board.period(v, c.period as u16 & 0xfff);
    }

    /// The commands that go on in every tick but the first.
    fn effects(&mut self, v: usize) {
        self.turn_over(v);
        let c = &mut self.channels[v];
        if c.note[1] & 0xfff != 0 {
            let value = c.value();
            if c.fade != 0 {
                let by = c.fade;
                self.volume_slide(v, by);
            }
            let c = &mut self.channels[v];
            match c.command() {
                0 => {
                    let up = if self.count % 3 == 1 { value >> 4 } else { value & 15 };
                    if self.count.is_multiple_of(3) {
                        self.set_period(v);
                    } else if let Some(n) = self.table.find(c.finetune, c.period) {
                        self.board.period(v, self.table.period(c.finetune, n + usize::from(up)) as u16);
                    }
                }
                1 => self.slide_up(v, value),
                2 => self.slide_down(v, value),
                3 => {
                    if value != 0 {
                        c.glide = value;
                        c.note[1] &= 0xff00;
                    }
                    self.glide(v);
                }
                4 => {
                    halves(&mut c.vibrato, value);
                    self.vibrato(v);
                }
                5 => {
                    self.glide(v);
                    self.volume_slide(v, value);
                }
                6 => {
                    self.vibrato(v);
                    self.volume_slide(v, value);
                }
                7 => {
                    self.set_period(v);
                    // It sets the volume itself.
                    return self.tremolo(v);
                }
                0xa => {
                    self.set_period(v);
                    self.volume_slide(v, value);
                }
                0xe if self.song.made_with != Tracker::Early => self.extended(v),
                _ => self.set_period(v),
            }
        }
        self.board.volume(v, self.channels[v].volume);
    }

    fn glide(&mut self, v: usize) {
        let c = &mut self.channels[v];
        if c.wanted == 0 {
            return;
        }
        let by = i16::from(c.glide) * if self.table.pc { pc::PARTS } else { 1 };
        c.period = if c.up { c.period.wrapping_sub(by) } else { c.period.wrapping_add(by) };
        if if c.up { c.period <= c.wanted } else { c.period >= c.wanted } {
            (c.period, c.wanted) = (c.wanted, 0);
        }
        let heard = if c.gliss { self.table.period(c.finetune, self.table.nearest(c.finetune, c.period)) } else { c.period };
        self.board.period(v, heard as u16);
    }

    fn vibrato(&mut self, v: usize) {
        let c = &mut self.channels[v];
        let down = c.vibrato_at >= 128;
        let pc = self.table.pc;
        let off = swing(c.waves, c.vibrato_at, down, c.vibrato) >> if pc { 5 } else { 7 };
        // It must not get so high that it comes out at the bottom.
        let period = if pc && down { (c.period as u16).max(off + pc::ends()[0] as u16) } else { c.period as u16 };
        let heard = if down { period.wrapping_sub(off) } else { period.wrapping_add(off) };
        c.vibrato_at = c.vibrato_at.wrapping_add(c.vibrato >> 2 & 0x3c);
        self.board.period(v, heard);
    }

    fn tremolo(&mut self, v: usize) {
        let c = &mut self.channels[v];
        halves(&mut c.tremolo, c.note[1] as u8);
        // It asks the vibrato which way it is going, which is a mistake.
        let off = (swing(c.waves >> 4, c.tremolo_at, c.vibrato_at >= 128, c.tremolo) >> 6) as u8;
        let heard = if c.tremolo_at >= 128 { c.volume.saturating_sub(off) } else { c.volume.saturating_add(off).min(64) };
        c.tremolo_at = c.tremolo_at.wrapping_add(c.tremolo >> 2 & 0x3c);
        self.board.volume(v, heard);
    }

    fn volume_slide(&mut self, v: usize, value: u8) {
        let c = &mut self.channels[v];
        c.volume = if value >> 4 != 0 { (c.volume + (value >> 4)).min(64) } else { c.volume.saturating_sub(value & 15) };
    }

    fn next_position(&mut self) {
        (self.row, self.break_row, self.jump) = (self.break_row, 0, false);
        self.position = (self.position + 1) & 127;
        if self.position >= self.song.positions() {
            // ProTracker always begins again at the first one.
            self.position = self.song.restart;
        }
    }

    fn end_row(&mut self) {
        self.row += 1;
        if self.delay > 0 {
            self.delaying = std::mem::take(&mut self.delay);
        }
        if self.delaying > 0 {
            self.delaying -= 1;
            if self.delaying > 0 {
                self.row -= 1;
            }
        }
        if std::mem::take(&mut self.repeat) {
            self.row = std::mem::take(&mut self.break_row);
        }
        if self.row >= ROWS {
            self.next_position();
        }
    }
}

impl Replay for Replayer {
    fn tick(&mut self) -> Option<u64> {
        if self.stopped {
            return None;
        }
        self.begun = self.due;
        // A tick that takes too long makes the next one late.
        self.board.now = self.board.now.max(self.due);
        self.due += TIMER * (u64::from(self.timer) + 1);
        self.count = self.count.wrapping_add(1);
        if self.count >= self.speed {
            self.count = 0;
            if self.delaying == 0 {
                self.read_row();
            } else {
                (0..4).for_each(|v| self.effects(v));
            }
            self.end_row();
        } else {
            (0..4).for_each(|v| self.effects(v));
        }
        if self.jump {
            self.next_position();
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
        all.iter_mut().zip(&self.channels).for_each(|(v, c)| v.tuned = c.finetune);
        if let Some(before) = &self.before {
            let part = |m: &[i8], s: Segment| m.get(s.start..s.start + s.len).map(<[i8]>::to_vec);
            for v in all.iter_mut().filter(|v| v.next.len <= SMALL && v.start.is_none()) {
                v.made = part(&self.board.memory, v.next).filter(|now| part(before, v.next).is_none_or(|b| b != *now));
            }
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

    fn filter(&self) -> Option<bool> {
        self.filter
    }

    fn compare(&mut self, first: u64) {
        (self.board.now, self.due, self.board.log) = (first, first, Some(Vec::new()));
        // The player there waits longer, has a table without the zeros, does not get its first slide right, and
        // silences the first four bytes of every sample.
        // The one for the programs before ProTracker gets it right.
        (self.wait, self.mask) = (10, if self.song.made_with.old() { 0xff } else { 0 });
        if !self.table.pc {
            self.table = Table { all: PERIODS[..NOTES * 16].chunks(NOTES).flat_map(|r| &r[..NOTES - 1]).chain(&PERIODS[NOTES * 16..]).copied().collect(), width: NOTES - 1, pc: false };
        }
        self.board.chips.iter_mut().for_each(|c| c.late = true);
        for s in self.song.samples.iter().filter(|s| s.words > 2) {
            self.board.memory[s.start..s.start + 4].fill(0);
        }
    }

    fn log(&mut self) -> Vec<(u64, usize, Register, u16)> {
        self.board.log.as_mut().map(std::mem::take).unwrap_or_default()
    }
}
