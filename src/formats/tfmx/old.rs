//! The first TFMX player. First the patterns, then the voices; each does what is left of its effects before
//! the program of its sound goes on.
use super::load::{Song, Tune, long, word};
use super::replay::{Desk, End, PATIENCE};
use super::tracks::{Fade, PERIODS, State as Patterns, Track, Tracks};
use crate::engine::Place;

/// The octave below `PERIODS`.
const LOW: [u16; 12] = [3420, 3228, 3048, 2876, 2714, 2562, 2418, 2282, 2154, 2034, 1920, 1816];
/// Here every note counts, and what lies around the table counts too.
fn period(note: i8) -> u16 {
    match note {
        0.. => PERIODS.get(note as usize).copied().unwrap_or(0),
        -12..0 => LOW[(note + 12) as usize],
        -14 => 0xf000,
        -16 => 0xf400,
        _ => 0,
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum State {
    #[default]
    Idle,
    New,
    Running,
}

#[derive(Clone, Copy, Default)]
struct Voice {
    state: State,
    note_before: u8,
    note: u8,
    loudness: u8,
    detune: i16,
    sound: usize,
    at: u16,
    back: (usize, u16),
    wait: u16,
    volume: u8,
    /// `FRESH` until it has begun.
    repeat: u8,

    envelope: u8,
    envelope_wait: u8,
    envelope_to: u8,
    envelope_by: u8,

    vibrato: u8,
    vibrato_wait: u8,
    vibrato_by: i8,
    vibrato_at: i16,

    portamento: u16,
    portamento_time: u8,
    portamento_wait: u8,
    portamento_at: u16,

    period: u16,
    start: i64,
    length: u16,
    held: bool,
}

const FRESH: u8 = 0xff;
/// Patterns and sounds are always in the same places.
const SOUNDS: usize = 0x600;

pub(super) struct Player {
    data: Vec<u8>,
    voices: [Voice; 4],
    tracks: Tracks,
    fade: Fade,
    count: u16,
    /// A new step waits for the next tick.
    slow: bool,
    /// Ticks from a note to its sound.
    delay: u16,
    ended: u32,
    stopped: bool,
}

/// The timer for so many beats a minute, as far as the player sets it; the lower half stays as it was.
fn beats(n: u16) -> u32 {
    (0x1c00 / u32::from(n)) & 0xff
}

impl Player {
    pub fn new(song: &Song, tune: Tune, desk: &mut Desk) -> Self {
        let (speed, slow) = match tune.speed {
            s @ ..16 => (s, false),
            s @ 16..32 => (s - 16, true),
            s => {
                desk.timer = beats(s) << 8;
                (5, false)
            }
        };
        let mut p = Self {
            data: song.data.clone(),
            voices: [Voice { repeat: FRESH, ..Voice::default() }; 4],
            tracks: Tracks::new(song, tune, speed).fresh(FRESH),
            fade: Fade::default(),
            count: 0,
            slow,
            delay: if slow { 2 } else { 1 },
            ended: 0,
            stopped: false,
        };
        p.step(desk);
        p.count = 0;
        p
    }

    pub fn end(&self) -> End {
        End { stopped: self.stopped, idle: self.tracks.idle() && self.voices.iter().all(|v| v.state != State::New) }
    }

    pub fn place(&self) -> Place {
        self.tracks.place()
    }

    pub fn tick(&mut self, desk: &mut Desk) -> (u32, Option<Patterns>) {
        self.ended = 0;
        let mut state = None;
        if self.count > 0 {
            self.count -= 1;
        } else {
            self.count = self.tracks.speed;
            self.sequence(desk);
            state = Some(self.tracks.state());
        }
        if self.stopped {
            return (self.ended, state);
        }
        for v in 0..4 {
            self.effects(v, desk);
            self.voice(v, desk);
            desk.now += 2;
        }
        (self.ended, state)
    }

    fn sequence(&mut self, desk: &mut Desk) {
        self.tracks.row += 1;
        let mut t = 0;
        for _ in 0..PATIENCE {
            if t == 8 {
                return;
            }
            if self.track(t, desk) {
                if self.slow {
                    (self.count, self.delay) = (0, 1);
                    return;
                }
                t = 0;
            } else {
                t += 1;
            }
        }
        self.stopped = true;
    }

    /// Returns whether the pattern is over and a new step has begun.
    fn track(&mut self, t: usize, desk: &mut Desk) -> bool {
        let track = &mut self.tracks.all[t];
        if track.pattern >= 0x90 {
            if track.pattern == 0xfe {
                track.pattern = 0xff;
                let v = usize::from(track.transpose & 3);
                desk.off(v);
                self.voices[v].state = State::Idle;
            }
            return false;
        }
        if track.wait > 0 {
            track.wait -= 1;
            return false;
        }
        for _ in 0..PATIENCE {
            let track = &mut self.tracks.all[t];
            let [a, b, c, mut d] = long(&self.data, track.data + 4 * usize::from(track.at)).to_be_bytes();
            let to = u16::from_be_bytes([c, d]);
            match a {
                ..0xf0 => {
                    if (0x7f..0xc0).contains(&a) {
                        track.wait = d;
                        d = 0;
                    }
                    let note = a.wrapping_add(track.transpose);
                    track.at = track.at.wrapping_add(1);
                    self.note([note, b, c, d]);
                    // The sum decides whether that was all.
                    if (0x7f..0xc0).contains(&note) {
                        return false;
                    }
                    continue;
                }
                0xf0 => {
                    if track.pattern == 0x81 {
                        track.pattern = 0xff;
                        return false;
                    }
                    self.ended += u32::from(self.tracks.next());
                    self.step(desk);
                    return true;
                }
                0xf1 => match track.repeat {
                    0 => track.repeat = FRESH,
                    n => {
                        track.repeat = if n == FRESH { b } else { n }.wrapping_sub(1);
                        track.at = to;
                        continue;
                    }
                },
                0xf2 | 0xf8 => {
                    if a == 0xf8 {
                        track.back = (track.data, track.at);
                    }
                    let data = self.tracks.pattern(&self.data, b & 0x7f);
                    let track = &mut self.tracks.all[t];
                    (track.pattern, track.data, track.at) = (b & 0x7f, data, to);
                    continue;
                }
                0xf3 | 0xfc | 0xfd => {
                    if a == 0xf3 {
                        track.wait = b;
                    }
                    track.at = track.at.wrapping_add(1);
                    return false;
                }
                0xf4 | 0xfe => {
                    track.pattern = 0xff;
                    return false;
                }
                0xf5..=0xf7 => self.note([a, b, c, d]),
                0xf9 => {
                    // Whichever track this is, the first one returns.
                    let first = &mut self.tracks.all[0];
                    (first.data, first.at) = first.back;
                }
                0xfa => self.fade.begin(b, d),
                0xfb => {
                    let data = self.tracks.pattern(&self.data, b & 0x7f);
                    let other = &mut self.tracks.all[usize::from(c & 7)];
                    *other = Track { pattern: b, transpose: d, data, at: 0, wait: 0, repeat: FRESH, back: other.back };
                }
                0xff => {}
            }
            let track = &mut self.tracks.all[t];
            track.at = track.at.wrapping_add(1);
        }
        self.stopped = true;
        false
    }

    fn step(&mut self, desk: &mut Desk) {
        self.tracks.row = 0;
        for _ in 0..PATIENCE {
            let at = self.tracks.steps + usize::from(self.tracks.step << 4);
            let first = word(&self.data, at);
            // Two ways to write a command.
            let (command, at) = match first {
                0xfa00..=0xfa02 => (first & 0xff, at + 2),
                0xeffe => (word(&self.data, at + 2), at + 4),
                _ => return self.tracks.begin(&self.data, at),
            };
            let [x, y] = [0, 2].map(|o| word(&self.data, at + o));
            match command {
                1 => {
                    self.ended += 1;
                    self.tracks.step = x;
                    continue;
                }
                2 => {
                    (self.tracks.speed, self.count) = (x, x);
                    if y as i16 >= 0 && y & 0x1ff != 0 {
                        desk.timer = beats(y & 0x1ff) << 8 | desk.timer & 0xff;
                    }
                }
                3 => self.slow = x != 0,
                4 => self.fade.begin(x as u8, y as u8),
                _ => {
                    self.stopped = true;
                    return;
                }
            }
            self.tracks.step = self.tracks.step.wrapping_add(1);
        }
        self.stopped = true;
    }

    fn sound(&self, number: u8) -> usize {
        long(&self.data, SOUNDS + 4 * usize::from(number)) as usize
    }

    fn note(&mut self, [a, b, c, d]: [u8; 4]) {
        let sound = self.sound(b);
        let v = &mut self.voices[usize::from(c & 3)];
        match a {
            0xf7 => (v.envelope, v.envelope_wait, v.envelope_by, v.envelope_to) = (1, 1, b, d),
            0xf6 => (v.vibrato, v.vibrato_wait, v.vibrato_by, v.vibrato_at) = (b & 0xfe, b >> 1, d as i8, 0),
            0xf5 => v.held = false,
            0xbf.. => {
                (v.portamento_time, v.portamento_wait) = (b, 1);
                (v.portamento, v.portamento_at) = (d.into(), v.period);
                v.note = a & 0x3f;
                v.period = PERIODS[usize::from(v.note)];
            }
            _ => {
                (v.detune, v.loudness, v.sound) = ((d as i8).into(), c >> 4, sound);
                (v.note_before, v.note) = (v.note, a & 0x3f);
                (v.state, v.held) = (State::New, true);
            }
        }
    }

    fn voice(&mut self, n: usize, desk: &mut Desk) {
        let v = &mut self.voices[n];
        match v.state {
            State::Idle => return,
            State::New => {
                (v.at, v.wait, v.repeat, v.state) = (0, self.delay, FRESH, State::Running);
                desk.hush(n);
            }
            State::Running => {}
        }
        if v.wait > 0 {
            v.wait -= 1;
            return;
        }
        for _ in 0..PATIENCE {
            if !self.command(n, desk) {
                return;
            }
        }
        self.voices[n].state = State::Idle;
    }

    /// Returns whether there is more to do in this tick.
    fn command(&mut self, n: usize, desk: &mut Desk) -> bool {
        let v = &mut self.voices[n];
        let [a, b, c, d] = long(&self.data, v.sound + 4 * usize::from(v.at)).to_be_bytes();
        let (wide, x) = (i64::from(u32::from_be_bytes([0, b, c, d])), u16::from_be_bytes([c, d]));
        let mut next = v.at.wrapping_add(1);
        let mut more = true;
        match a {
            0x00 | 0x13 => {
                if a == 0 {
                    (v.envelope, v.vibrato, v.portamento) = (0, 0, 0);
                }
                desk.hush(n);
                desk.off(n);
            }
            0x01 => {
                desk.wait();
                desk.on(n);
                desk.wait();
            }
            0x02 | 0x11 | 0x19 => {
                v.start = match a {
                    0x02 => wide,
                    0x11 => v.start + i64::from(x as i16),
                    _ => 0,
                };
                desk.location(n, v.start);
                if a == 0x19 {
                    v.length = 1;
                    desk.length(n, 1);
                }
            }
            0x03 | 0x12 => {
                v.length = if a == 0x03 { x } else { v.length.wrapping_add(x) };
                desk.length(n, v.length);
            }
            0x04 => {
                v.wait = x;
                more = false;
            }
            0x05 | 0x10 => {
                if a == 0x05 || v.held {
                    if v.repeat == 0 {
                        v.repeat = FRESH;
                    } else {
                        v.repeat = if v.repeat == FRESH { b } else { v.repeat }.wrapping_sub(1);
                        next = x;
                    }
                }
            }
            0x06 | 0x15 => {
                if a == 0x15 {
                    v.back = (v.sound, v.at);
                } else {
                    v.repeat = FRESH;
                }
                let sound = self.sound(b & 0x7f);
                let v = &mut self.voices[n];
                (v.sound, v.at) = (sound, x);
                return true;
            }
            0x07 => {
                v.state = State::Idle;
                return false;
            }
            0x08 | 0x09 | 0x1f => {
                let from = [v.note, 0, v.note_before][usize::from(a).min(10) - 8];
                v.pitch(n, b.wrapping_add(from), x, desk);
                more = false;
            }
            0x0a => (v.envelope, v.vibrato, v.portamento) = (0, 0, 0),
            0x0b => {
                (v.portamento_time, v.portamento_wait) = (b, 1);
                (v.portamento, v.portamento_at) = (x, v.period);
            }
            0x0c => {
                (v.vibrato, v.vibrato_wait, v.vibrato_by) = (b, b >> 1, d as i8);
                if v.portamento == 0 {
                    desk.period(n, v.period);
                    v.vibrato_at = 0;
                }
            }
            0x0d | 0x0e => {
                let mut more = x;
                if c == 0xfe {
                    v.pitch(n, b.wrapping_add(v.note), 0, desk);
                    more = d.into();
                }
                v.volume = if a == 0x0d { v.loudness.wrapping_mul(3).wrapping_add(more as u8) } else { d };
            }
            0x0f => (v.envelope, v.envelope_wait, v.envelope_by, v.envelope_to) = (c, c, b, d),
            0x14 => {
                if v.held {
                    if v.repeat == 0 {
                        v.repeat = FRESH;
                    } else {
                        v.repeat = if v.repeat == FRESH { d } else { v.repeat }.wrapping_sub(1);
                        return false;
                    }
                }
            }
            0x16 => (v.sound, next) = (v.back.0, v.back.1.wrapping_add(1)),
            0x17 => {
                v.period = x;
                if v.portamento == 0 {
                    desk.period(n, x);
                }
            }
            0x18 => {
                v.start += i64::from(x);
                desk.location(n, v.start);
                v.length = v.length.wrapping_sub(x >> 1);
                desk.length(n, v.length);
            }
            0x1a => {
                v.state = State::Idle;
                desk.listen(n, 0);
                more = false;
            }
            0x1c if b < v.note => next = x,
            0x1d if b < v.volume => next = x,
            0x1b..=0x22 => {}
            _ => more = false,
        }
        self.voices[n].at = next;
        more
    }

    fn effects(&mut self, n: usize, desk: &mut Desk) {
        let v = &mut self.voices[n];
        if v.state == State::New {
            return;
        }
        if desk.woken(n) {
            v.state = State::Running;
        }
        v.vibrate(n, desk);
        v.glide(n, desk);
        v.shape();
        self.fade.tick();
        desk.volume(n, self.fade.apply(v.volume));
    }
}

impl Voice {
    fn pitch(&mut self, n: usize, note: u8, by: u16, desk: &mut Desk) {
        self.period = period(note as i8).wrapping_add_signed(self.detune).wrapping_add(by);
        if self.portamento == 0 {
            desk.period(n, self.period);
        }
    }

    fn vibrate(&mut self, n: usize, desk: &mut Desk) {
        if self.vibrato == 0 {
            return;
        }
        self.vibrato_at = self.vibrato_at.wrapping_add(self.vibrato_by.into());
        if self.portamento == 0 {
            desk.period(n, self.period.wrapping_add_signed(self.vibrato_at));
        }
        self.vibrato_wait = self.vibrato_wait.wrapping_sub(1);
        if self.vibrato_wait == 0 {
            self.vibrato_wait = self.vibrato;
            self.vibrato_by = self.vibrato_by.wrapping_neg();
        }
    }

    /// Portamento.
    fn glide(&mut self, n: usize, desk: &mut Desk) {
        if self.portamento == 0 {
            return;
        }
        self.portamento_wait = self.portamento_wait.wrapping_sub(1);
        if self.portamento_wait != 0 {
            return;
        }
        self.portamento_wait = self.portamento_time;
        let (to, now) = (self.period, self.portamento_at);
        let on = match now.cmp(&to) {
            std::cmp::Ordering::Equal => return,
            std::cmp::Ordering::Less => Some(now.wrapping_add(self.portamento)).filter(|&p| p < to),
            std::cmp::Ordering::Greater => Some(now.wrapping_sub(self.portamento)).filter(|&p| p > to),
        };
        if on.is_none() {
            self.portamento = 0;
        }
        self.portamento_at = on.unwrap_or(to) & 0x7ff;
        desk.period(n, self.portamento_at);
    }

    fn shape(&mut self) {
        if self.envelope == 0 {
            return;
        }
        if self.envelope_wait > 0 {
            self.envelope_wait -= 1;
            return;
        }
        self.envelope_wait = self.envelope;
        let (to, now, by) = (self.envelope_to as i8, self.volume as i8, self.envelope_by as i8);
        let on = if to > now {
            Some(now.wrapping_add(by)).filter(|&v| v < to)
        } else {
            Some(now.wrapping_sub(by)).filter(|&v| v >= 0 && v > to)
        };
        if on.is_none() {
            self.envelope = 0;
        }
        self.volume = on.unwrap_or(to) as u8;
    }
}
