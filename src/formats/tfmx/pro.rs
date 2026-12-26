//! TFMX Pro, and the player with seven voices that was made from it. First the voices, each running the
//! program of its sound, then the patterns; so a note sounds a tick after it is read.
//!
//! With seven voices, 0 to 2 are the sound chip's own and 4 to 7 share its last one. The one in between
//! would switch them off. No song uses it, and here it does nothing.
use super::motion::{Motion, tuned};
use super::load::{Kind, Song, Tune, long, word};
use super::replay::{Desk, End, PATIENCE};
use super::sequence::{Order, Sequence};
use super::tracks::{PERIODS, State as Patterns};
use crate::engine::Place;

/// The timer for so many beats a minute. If the number does not fit, the processor leaves things as they were.
fn beats(n: u16) -> u32 {
    const CLOCK: u32 = 0x1b51f8;
    let t = CLOCK / u32::from(n);
    if t > 0xffff { CLOCK & 0xffff } else { t }
}

/// A program whose turn it is, or that has more to do in this tick.
#[derive(PartialEq, Eq)]
enum Next {
    Go,
    Rest,
    /// The same, except for what comes right after a sound has been switched off.
    RestOnce,
}

#[derive(Clone, Copy, Default)]
struct Arpeggio {
    speed: u8,
    /// 1: notes in any order, 2: an echo on the next voice, 4: every note.
    flags: u8,
    wait: u8,
    begin: bool,
    on: bool,
    notes: usize,
    at: u16,
    sound: u8,
}

/// Something that goes up and down: by how much, and in how many steps it turns.
#[derive(Clone, Copy, Default)]
struct Swing {
    by: i16,
    wait: u16,
    turn: u16,
}

impl Swing {
    /// Whether it is time to turn.
    fn due(&mut self) -> bool {
        self.wait = self.wait.wrapping_sub(1);
        let over = self.wait == 0;
        if over {
            self.wait = self.turn;
        }
        over && self.turn != 0
    }
}

/// A waveform that is read from a sound at changing speeds and written anew in every tick.
#[derive(Clone, Copy, Default)]
struct Maker {
    /// One less than its bytes; none at all is off.
    last: u16,
    source: i64,
    mask: u16,
    from: u32,
    from_swing: Swing,
    speed: u32,
    speed_swing: Swing,
    /// How far a byte may be from the one before; the lower half counts fractions.
    limit: u16,
    limit_swing: Swing,
    before: i8,
    mirrored: bool,
}

#[derive(Clone, Copy, Default)]
struct Voice {
    running: bool,
    /// Effects wait until the sound has begun: 0 not yet, below 0 never.
    effects: i8,
    slide: u8,
    slide_time: u8,
    slide_by: i64,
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
    start: i64,
    length: u16,
    held: bool,
    locked: u8,
    lock: i16,
    once: bool,
    /// Waits for the arpeggio to say when.
    paced: bool,
    mask: u8,
    /// It has been switched off in this tick, and the first command that waits does not.
    hurried: bool,
    arpeggio: Arpeggio,
    maker: Maker,
}

pub(super) struct Player {
    data: Vec<u8>,
    sounds: usize,
    seven: bool,
    voices: [Voice; 8],
    sequence: Sequence,
    chance: u16,
    /// The last note of an arpeggio in this tick.
    figure: u8,
}

impl Player {
    pub fn new(song: &Song, tune: Tune, desk: &mut Desk) -> Self {
        let mut speed = tune.speed;
        let seven = song.kind == Kind::Seven;
        if speed > 15 && !seven {
            desk.timer = beats(speed);
            speed = 5;
        }
        let (sequence, orders) = Sequence::new(song, tune, speed);
        let mut p = Self {
            data: song.data.clone(),
            sounds: song.sounds,
            seven,
            voices: std::array::from_fn(|_| Voice { lock: -1, ..Voice::default() }),
            sequence,
            chance: 0,
            figure: 0,
        };
        p.obey(orders, desk);
        p
    }

    pub fn end(&self) -> End {
        End { stopped: self.sequence.stopped, idle: self.sequence.tracks.idle() && self.voices.iter().all(|v| !v.running || v.effects != 0) }
    }

    pub fn makes(&self, v: usize) -> bool {
        self.voices[v].maker.last > 0
    }

    pub fn place(&self) -> Place {
        self.sequence.tracks.place()
    }

    /// Returns how often the tune has ended, and all there is to know about the patterns if they have moved.
    pub fn tick(&mut self, desk: &mut Desk) -> (u32, Option<Patterns>) {
        self.figure = 0;
        for &v in match &desk.mixer {
            None => &[0, 1, 2, 3][..],
            Some(m) if m.busy => &[0, 1, 2, 4, 5, 6, 7],
            Some(_) => &[0, 1, 2],
        } {
            self.voice(v, desk);
            desk.now += 2;
        }
        let (orders, ended, state) = self.sequence.tick(&self.data);
        self.obey(orders, desk);
        (ended, state)
    }

    fn obey(&mut self, orders: Vec<Order>, desk: &mut Desk) {
        for o in orders {
            match o {
                Order::Note(n) => self.note(n, desk),
                Order::Silence(v) => self.silence(self.who(v), desk),
                Order::Beats(n) => desk.timer = beats(n),
                Order::Share(stretch) => desk.share(stretch),
            }
        }
    }

    fn sound(&self, number: u8) -> usize {
        long(&self.data, self.sounds + 4 * usize::from(number)) as usize
    }

    /// The voice with this number.
    fn who(&self, number: u8) -> usize {
        let n = usize::from(number & 15);
        if self.seven && n < 8 { n } else { n & 3 }
    }

    /// A note, or one of the commands that go to a voice.
    fn note(&mut self, [a, b, c, d]: [u8; 4], desk: &mut Desk) {
        let n = self.who(c);
        if self.seven && n == 3 {
            return;
        }
        if n > 3 && desk.mixer.as_ref().is_some_and(|m| !m.busy) {
            desk.share(None);
        }
        let sound = self.sound(b);
        let v = &mut self.voices[n];
        if a == 0xfc {
            v.locked = b;
            v.lock = d.into();
            return;
        }
        if v.locked != 0 {
            return;
        }
        match a {
            0xf7 => (v.motion.envelope_by, v.motion.envelope, v.motion.envelope_wait, v.motion.envelope_to) = (b, (c >> 4) + 1, (c >> 4) + 1, d),
            0xf6 => (v.motion.vibrato, v.motion.vibrato_wait, v.motion.vibrato_by, v.motion.vibrato_at) = (b & 0xfe, b >> 1, d as i8, 0),
            0xf5 => v.held = false,
            0xbf.. => {
                (v.motion.portamento_time, v.motion.portamento_wait) = (b, 1);
                if v.motion.portamento == 0 {
                    v.motion.portamento_at = v.motion.period;
                }
                v.motion.portamento = d.into();
                v.note = a & 0x3f;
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
                (v.effects, v.repeat, v.running, v.held) = (0, 0, true, true);
                desk.hush(n);
            }
        }
    }

    fn silence(&mut self, n: usize, desk: &mut Desk) {
        let v = &mut self.voices[n];
        if v.locked == 0 {
            desk.deaf(n);
            desk.off(n);
            v.running = false;
            v.maker.last = 0;
            (v.arpeggio.begin, v.arpeggio.on) = (false, false);
        }
    }

    // The sounds.

    fn voice(&mut self, n: usize, desk: &mut Desk) {
        let v = &mut self.voices[n];
        if v.lock < 0 {
            v.locked = 0;
        } else {
            v.lock -= 1;
        }
        v.running |= desk.woken(n);
        if v.running {
            if v.wait > 0 {
                v.wait -= 1;
            } else {
                let mut left = PATIENCE;
                loop {
                    match self.command(n, desk) {
                        Next::Go => {}
                        Next::RestOnce if self.voices[n].hurried => self.voices[n].hurried = false,
                        _ => break,
                    }
                    left -= 1;
                    if left == 0 {
                        self.voices[n].running = false;
                        break;
                    }
                }
            }
        }
        self.effects(n, desk);
    }

    fn command(&mut self, n: usize, desk: &mut Desk) -> Next {
        let v = &mut self.voices[n];
        let here = v.sound + 4 * usize::from(v.at);
        let [a, b, c, d] = long(&self.data, here).to_be_bytes();
        let (wide, x) = (i64::from(u32::from_be_bytes([0, b, c, d])), u16::from_be_bytes([c, d]));
        self.figure = 0;
        let mut next = v.at.wrapping_add(1);
        let mut then = Next::Go;
        match a {
            0x00 | 0x13 => {
                if a == 0 {
                    (v.motion.envelope, v.motion.vibrato, v.motion.portamento, v.maker.last) = (0, 0, 0, 0);
                    (v.arpeggio.begin, v.arpeggio.on) = (false, false);
                }
                if !self.seven {
                    desk.off(n);
                } else if n < 4 && b != 0 {
                    v.hurried = true;
                    desk.off_soon(n);
                    then = Next::Rest;
                } else {
                    v.hurried |= n > 3;
                    desk.off(n);
                }
                if x != 0 && !self.seven {
                    v.motion.volume = if c != 0 { d } else { v.loudness.wrapping_mul(3).wrapping_add(d) };
                    let volume = self.sequence.fade.apply(v.motion.volume);
                    desk.volume(n, volume);
                }
            }
            0x01 => {
                desk.hush(n);
                v.effects = b as i8;
                desk.wait();
                desk.on(n);
                desk.wait();
                if n > 3 {
                    then = Next::Rest;
                }
            }
            0x02 => {
                v.slide = 0;
                v.start = wide;
                desk.wait();
                desk.location(n, v.start);
            }
            0x03 => {
                v.length = x;
                desk.length(n, x);
            }
            0x04 => {
                if b & 1 == 0 {
                    v.wait = x;
                    then = Next::RestOnce;
                } else if v.paced {
                    return Next::Rest;
                } else {
                    v.paced = true;
                }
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
                return Next::Rest;
            }
            0x08 | 0x09 | 0x1f => {
                let from = [v.note, 0, v.note_before][usize::from(a).min(10) - 8];
                self.pitch(n, b.wrapping_add(from), x as i16, desk);
                then = Next::RestOnce;
            }
            0x0a => {
                (v.slide, v.motion.envelope, v.motion.vibrato, v.motion.portamento, v.maker.last) = (0, 0, 0, 0, 0);
                (v.arpeggio.begin, v.arpeggio.on) = (false, false);
            }
            0x0b => {
                (v.motion.portamento_time, v.motion.portamento_wait) = (b, 1);
                if v.motion.portamento == 0 {
                    v.motion.portamento_at = v.motion.period;
                }
                v.motion.portamento = x;
            }
            0x0c => {
                (v.motion.vibrato, v.motion.vibrato_wait, v.motion.vibrato_by) = (b, b >> 1, d as i8);
                if v.motion.portamento == 0 {
                    desk.period(n, v.motion.period);
                    v.motion.vibrato_at = 0;
                }
            }
            0x0d | 0x0e => {
                let loudness = v.loudness.wrapping_mul(3);
                // The note as well, all in one.
                let more = if c == 0xfe {
                    let note = v.note;
                    self.pitch(n, b.wrapping_add(note), 0, desk);
                    d.into()
                } else {
                    x
                };
                self.voices[n].motion.volume = if a == 0x0d { loudness.wrapping_add(more as u8) } else { d };
            }
            0x0f => (v.motion.envelope, v.motion.envelope_wait, v.motion.envelope_by, v.motion.envelope_to) = (c, c, b, d),
            0x11 => {
                (v.slide, v.slide_time) = (b, b);
                v.slide_by = (x as i16).into();
                v.start += v.slide_by;
                if v.maker.last == 0 {
                    desk.wait();
                    desk.location(n, v.start);
                } else {
                    v.maker.source = v.start;
                }
            }
            0x12 => {
                v.length = v.length.wrapping_add(x);
                if v.maker.last == 0 {
                    desk.length(n, v.length);
                } else {
                    v.maker.mask = v.length;
                }
            }
            0x14 => {
                if v.held {
                    if v.repeat == 0 {
                        v.repeat = d;
                        return Next::Rest;
                    }
                    v.repeat -= 1;
                    if v.repeat > 0 {
                        return Next::Rest;
                    }
                }
            }
            0x16 => {
                v.sound = v.back.0;
                next = v.back.1.wrapping_add(1);
            }
            0x17 => {
                v.motion.period = x;
                if v.motion.portamento == 0 {
                    desk.period(n, x);
                }
            }
            0x18 => {
                v.start += wide;
                desk.location(n, v.start);
                v.length = v.length.wrapping_sub(x >> 1);
                desk.length(n, v.length);
            }
            0x19 => {
                (v.slide, v.start, v.length) = (0, 0, 1);
                desk.location(n, 0);
                desk.length(n, 1);
            }
            0x1a if !self.seven => {
                v.running = false;
                desk.listen(n, x);
                then = Next::Rest;
            }
            0x1b => {
                v.arpeggio = Arpeggio { sound: b & 0x7f, speed: c, flags: d, wait: 1, begin: true, ..v.arpeggio };
                self.from_arpeggio(n, desk);
                self.voices[n].paced = true;
            }
            0x1c if b < v.note => next = x,
            0x1d if b < v.motion.volume => next = x,
            0x1e => v.mask = b,
            0x21 => {
                let note = [v.note, b, c | v.loudness << 4, d];
                self.note(note, desk);
                // It may have been meant for this voice, which then leaves out the first command.
                next = self.voices[n].at.wrapping_add(1);
            }
            0x22 => {
                (v.slide, v.start, v.maker.source) = (0, wide, wide);
                desk.wait();
                desk.location(n, made(n));
            }
            0x23 => {
                desk.length(n, if b == 0 { 0x80 } else { u16::from(b >> 1) });
                v.maker.last = u16::from(b.wrapping_sub(1));
                (v.maker.mask, v.length) = (x, x);
            }
            0x24 => v.maker.from = (wide as u32) << 8,
            0x25 => v.maker.from_swing = Swing { by: x as i16, wait: b.into(), turn: b.into() },
            0x26 => v.maker.speed = wide as u32,
            0x27 => v.maker.speed_swing = Swing { by: x as i16, wait: b.into(), turn: b.into() },
            0x28 => {
                v.maker.limit = u16::from(d) << 8 | v.maker.limit & 0xff;
                v.maker.limit_swing = Swing { by: i16::from(c as i8) << 4, wait: b.into(), turn: b.into() };
            }
            0x29 => {
                v.maker.last = 0;
                if b != 0 {
                    v.maker = Maker { mirrored: d != 0, before: v.maker.before, source: v.maker.source, mask: v.maker.mask, limit: v.maker.limit & 0xff, ..Maker::default() };
                }
            }
            0x2f => {
                // Changes another sound: the next four bytes go there.
                let to = self.sound(b & 0x7f) + 4 * usize::from(x);
                if let Some(p) = self.data.get_mut(here + 4..here + 8).map(|p| <[u8; 4]>::try_from(p).unwrap_or_default()).and_then(|bytes| Some((self.data.get_mut(to..to + 4)?, bytes))) {
                    p.0.copy_from_slice(&p.1);
                }
                next = next.wrapping_add(1);
            }
            0x30 => {
                if v.once {
                    next = x;
                }
                v.once = true;
            }
            0x31 => self.note([0xf5, b, c, d], desk),
            0x32 | 0x33 => {
                let to = (here as i64 + 2 * i64::from(b)) as usize;
                let old = word(&self.data, to);
                let new = if a == 0x32 { old.wrapping_add(x) } else { old & x };
                if let Some(p) = self.data.get_mut(to..to + 2) {
                    p.copy_from_slice(&new.to_be_bytes());
                }
            }
            // Splits that were not taken, messages for the game, and what was made for one game only.
            0x1a | 0x1c | 0x1d | 0x20 | 0x2a..=0x2e => {}
            _ => then = Next::RestOnce,
        }
        self.voices[n].at = next;
        then
    }

    fn pitch(&mut self, n: usize, note: u8, by: i16, desk: &mut Desk) {
        let v = &mut self.voices[n];
        v.motion.period = tuned(PERIODS[usize::from(note & 0x3f)], v.detune.wrapping_add(by));
        if v.motion.portamento == 0 {
            desk.period(n, v.motion.period);
        }
    }

    fn effects(&mut self, n: usize, desk: &mut Desk) {
        let v = &mut self.voices[n];
        if v.effects == 0 {
            v.effects = 1;
        } else if v.effects > 0 {
            if v.slide > 0 {
                v.start += v.slide_by;
                if v.maker.last == 0 {
                    desk.location(n, v.start);
                } else {
                    v.maker.source = v.start;
                }
                v.slide -= 1;
                if v.slide == 0 {
                    v.slide = v.slide_time;
                    v.slide_by = -v.slide_by;
                }
            }
            if v.maker.last > 0 {
                desk.settle();
                v.maker.make(&mut desk.memory, made(n) as usize);
            }
            for period in [v.motion.vibrate(), v.motion.glide()].into_iter().flatten() {
                desk.period(n, period);
            }
            v.motion.shape();
            return self.from_arpeggio(n, desk);
        }
        self.volume(n, desk);
    }

    fn from_arpeggio(&mut self, n: usize, desk: &mut Desk) {
        if self.voices[n].arpeggio.begin || self.voices[n].arpeggio.on {
            self.arpeggio(n, desk);
        }
        self.volume(n, desk);
    }

    fn volume(&mut self, n: usize, desk: &mut Desk) {
        self.sequence.fade.tick();
        let v = &self.voices[n];
        if n > 3 {
            desk.volume(n, v.motion.volume);
            return desk.sum_volume(self.sequence.fade.volume());
        }
        desk.volume(n, if v.lock >= 0 { v.motion.volume } else { self.sequence.fade.apply(v.motion.volume) });
    }

    /// Any number, made from where the picture is.
    fn throw(&mut self, desk: &Desk) -> [u8; 2] {
        self.chance = (self.chance ^ desk.beam()).wrapping_add(0x4335);
        self.chance.to_be_bytes()
    }

    fn roll(&mut self, n: usize, desk: &Desk) {
        let [_, low] = self.throw(desk);
        let v = &mut self.voices[n];
        v.arpeggio.at = u16::from(low & v.mask);
    }

    fn arpeggio(&mut self, n: usize, desk: &mut Desk) {
        if self.voices[n].arpeggio.begin {
            let notes = self.sound(self.voices[n].arpeggio.sound);
            let a = &mut self.voices[n].arpeggio;
            (a.notes, a.at, a.begin, a.on) = (notes, 0, false, true);
            if a.flags & 1 != 0 {
                self.roll(n, desk);
            }
        }
        let v = &mut self.voices[n];
        let a = &mut v.arpeggio;
        a.wait = a.wait.wrapping_sub(1);
        if a.wait != 0 {
            if a.flags & 2 != 0 && (u16::from(a.speed) * 3 >> 3) as u8 == a.wait {
                self.echo(n, desk);
            }
            return;
        }
        a.wait = a.speed;
        let notes = a.notes;
        let read = |at: u16| self.data.get(notes + usize::from(at)).copied().unwrap_or(0);
        if read(a.at) == 0 {
            if a.at == 0 || read(0) == 0 {
                a.at = 0;
                return;
            }
            a.at = 0;
        }
        let (figure, flags, at) = (read(a.at), a.flags, a.at);
        self.figure = figure;
        let note = figure.wrapping_add(v.note) & 0x3f;
        if note == 0 {
            return self.roll(n, desk);
        }
        let period = tuned(PERIODS[usize::from(note)], v.detune);
        if flags & 1 == 0 {
            v.motion.period = period;
            if v.motion.portamento != 0 {
                return;
            }
            desk.period(n, period);
            v.paced &= figure & 0x80 == 0;
            v.arpeggio.at = at.wrapping_add(1);
            return;
        }
        let [_, low] = self.throw(desk);
        let v = &mut self.voices[n];
        if flags & 4 != 0 || at & 3 != 0 || low > 16 {
            v.paced &= figure & 0x80 == 0;
            v.motion.period = period;
            if v.motion.portamento == 0 {
                desk.period(n, period);
            }
        }
        v.arpeggio.at = at.wrapping_add(1);
        if figure & 0x40 != 0 {
            let [high, _] = self.throw(desk);
            if high > 6 {
                self.roll(n, desk);
            }
        }
    }

    /// The next voice says the same after a while, and softer.
    fn echo(&mut self, n: usize, desk: &mut Desk) {
        let (period, volume) = (self.voices[n].motion.period, self.voices[n].motion.volume);
        let to = n & 4 | (n + 1) % 4;
        let v = &mut self.voices[to];
        v.motion.volume = (u16::from(volume) * 5 >> 3) as u8;
        if v.motion.period != period {
            v.motion.period = period;
            desk.period(to, period);
            v.paced &= self.figure & 0x80 == 0;
        }
    }
}

/// Where a voice puts the waveforms it makes.
fn made(n: usize) -> i64 {
    4 + 0x100 * n as i64
}

impl Maker {
    fn make(&mut self, memory: &mut [i8], to: usize) {
        let limit = (self.limit >> 8) as i8;
        // Fractions in the upper half, as the Amiga keeps them.
        let (mut at, mut from) = (0u32, self.from);
        let mut last = self.before;
        for k in 0..=usize::from(self.last) {
            from = from.wrapping_add(self.speed);
            let (sum, carry) = at.overflowing_add(from);
            at = sum & (u32::from(self.mask) << 16 | 0xffff);
            let byte = usize::try_from(self.source + i64::from((at >> 16) as i16)).ok().and_then(|i| memory.get(i)).copied().unwrap_or(0);
            last = if limit == 0 {
                byte
            } else {
                // Neither faster up nor down than the limit.
                match byte.cmp(&last) {
                    std::cmp::Ordering::Equal => byte,
                    std::cmp::Ordering::Greater => step(last, i16::from(limit) + i16::from(carry)).filter(|&l| byte > l).unwrap_or(byte),
                    std::cmp::Ordering::Less => step(last, -i16::from(limit) - i16::from(carry)).filter(|&l| byte < l).unwrap_or(byte),
                }
            };
            memory[to + k] = last;
            if self.mirrored && to + 256 + k < memory.len() {
                memory[to + 256 + k] = last.wrapping_neg();
            }
        }
        if limit != 0 {
            self.before = last;
            self.limit = self.limit.wrapping_add(self.limit_swing.by as u16);
            self.limit_swing.wait = self.limit_swing.wait.wrapping_sub(1);
            if self.limit_swing.wait == 0 {
                self.limit_swing.wait = self.limit_swing.turn;
                self.limit_swing.by = self.limit_swing.by.wrapping_neg();
            }
        }
        self.from = self.from.wrapping_add(i32::from(self.from_swing.by) as u32);
        if self.from_swing.due() {
            self.from_swing.by = self.from_swing.by.wrapping_neg();
        }
        self.speed = self.speed.wrapping_add(i32::from(self.speed_swing.by) as u32);
        if self.speed_swing.due() {
            self.speed_swing.by = self.speed_swing.by.wrapping_neg();
        }
    }
}

fn step(from: i8, by: i16) -> Option<i8> {
    i8::try_from(i16::from(from) + by).ok()
}
