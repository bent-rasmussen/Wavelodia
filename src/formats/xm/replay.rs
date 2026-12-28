//! Plays a song tick by tick, after pmp_main.c in ft2play: FastTracker 2.09 with all its ways.
//!
//! Many of them are mistakes that songs have come to rely on. They are kept, and most have a note here.
use super::load::{Envelope, Instrument, KEY_OFF, Note, SAMPLES, Song, env};
use super::mixer::{LEVEL, Mixer, RATE};
use super::tables::{AMIGA, ARPEGGIO, LINEAR, NOTES, OCTAVE, SINE, SWING};
use crate::Audible;
use crate::formats::tracker::{Ease, Path, Place, Tracker, Voice};
use std::collections::HashSet;
use std::sync::Arc;

const LOWEST: u16 = 31_999;
/// A song that has stopped goes on for as long as this, for its last notes.
const AFTER: u32 = 12 * RATE;

/// What has changed in a channel, and must be told to the mixer.
mod changed {
    pub const VOLUME: u8 = 1;
    pub const PITCH: u8 = 2;
    pub const PAN: u8 = 8;
    pub const QUICK: u8 = 16;
}

#[derive(Debug, Clone, Copy, Default)]
struct EnvState {
    tick: u16,
    at: u8,
    height: u16,
    slope: i16,
}

/// Values that a command uses again if it comes without one.
#[derive(Debug, Clone, Default)]
struct Memory {
    fine_up: u8,
    fine_down: u8,
    extra_up: u8,
    extra_down: u8,
    up: u8,
    down: u8,
    louder: u8,
    softer: u8,
    slide: u8,
    global: u8,
    pan: u8,
    tremor: u8,
    offset: u8,
}

#[derive(Debug, Clone, Default)]
struct Channel {
    changed: u8,
    instrument: usize,
    /// The one it plays, which is only looked up when a note begins.
    ins: usize,
    note: u8,
    relative: i8,
    fine: i8,
    mute: bool,
    column: u8,
    effect: u8,
    value: u8,
    /// Note and instrument as they stand in the row.
    row_note: u8,
    row_instrument: u8,
    memory: Memory,
    /// Volume and place of the sample, and what has been made of them.
    sample_volume: u8,
    sample_pan: u8,
    volume: u8,
    out_volume: u8,
    final_volume: u16,
    pan: u8,
    final_pan: u8,
    period: u16,
    out_period: u16,
    final_period: u16,
    goal: u16,
    direction: u8,
    slide: u16,
    glissando: bool,
    waves: u8,
    vibrato_at: u8,
    vibrato_speed: u8,
    vibrato_depth: u8,
    tremolo_at: u8,
    tremolo_speed: u8,
    tremolo_depth: u8,
    tremor_at: u8,
    retrig_speed: u8,
    retrig_count: u8,
    retrig_volume: u8,
    loop_row: u8,
    loop_count: u8,
    held: bool,
    volume_env: EnvState,
    pan_env: EnvState,
    fade: u16,
    fade_speed: u16,
    own_at: u8,
    own_depth: u16,
    own_sweep: u16,
}

pub struct Replayer {
    song: Arc<Song>,
    channels: Vec<Channel>,
    mixer: Mixer,
    voices: Vec<Option<Voice>>,
    periods: &'static [u16; NOTES],
    /// Points of a sample per frame, for a period of 1 and for the lowest octave.
    per_period: u32,
    per_octave: u32,
    position: i16,
    row: i16,
    pattern: usize,
    rows: i16,
    /// Ticks in a row, and how many are left.
    speed: u16,
    timer: u16,
    tempo: u16,
    global: u16,
    delay: u8,
    delaying: u8,
    break_row: u8,
    looping: bool,
    jumping: bool,
    place: Place,
    /// Frames left once the song has stopped.
    after: Option<u32>,
    loops: u32,
    seen: HashSet<(i16, i16, Vec<[u8; 2]>)>,
}

/// Up to 64, but not below nothing.
fn louder(v: u8, by: u8) -> u8 {
    v.wrapping_add(by).min(64)
}

fn softer(v: u8, by: u8) -> u8 {
    let v = v.wrapping_sub(by);
    if (v as i8) < 0 { 0 } else { v }
}

/// By the upper half of the value, or down by the lower one.
fn slid(v: u8, by: u8) -> u8 {
    if by & 0xf0 == 0 { softer(v, by) } else { louder(v, by >> 4) }
}

/// The value given, or the last one if there is none.
fn recall(memory: &mut u8, value: u8) -> u8 {
    if value != 0 {
        *memory = value;
    }
    *memory
}

impl Channel {
    fn set_volume(&mut self, v: u8) {
        (self.volume, self.out_volume) = (v, v);
        self.changed |= changed::VOLUME;
    }

    fn set_period(&mut self, period: u16) {
        (self.period, self.out_period) = (period, period);
        self.changed |= changed::PITCH;
    }

    fn slide_up(&mut self, by: u16) {
        self.set_period(match self.period.wrapping_sub(by) {
            p if (p as i16) < 1 => 1,
            p => p,
        });
    }

    /// Compared as if it could be below nothing, which it could not.
    fn slide_down(&mut self, by: u16) {
        self.set_period(match self.period.wrapping_add(by) {
            p if p as i16 > LOWEST as i16 => LOWEST,
            p => p,
        });
    }

    fn volume_of_sample(&mut self) {
        (self.volume, self.out_volume, self.pan) = (self.sample_volume, self.sample_volume, self.sample_pan);
        self.changed |= changed::VOLUME | changed::PAN | changed::QUICK;
    }

    fn silence(&mut self) {
        self.set_volume(0);
        self.changed |= changed::QUICK;
    }

    fn restart(&mut self, ins: &Instrument) {
        if self.waves & 0x04 == 0 {
            self.vibrato_at = 0;
        }
        // From here on, FastTracker 2 stood still for ever if a tremolo was to go on.
        if self.waves & 0x40 == 0 {
            self.tremolo_at = 0;
        }
        (self.retrig_count, self.tremor_at, self.held) = (0, 0, true);
        for (e, now) in [(&ins.volume, &mut self.volume_env), (&ins.pan, &mut self.pan_env)] {
            if e.has(env::ON) {
                (now.tick, now.at) = (0xffff, 0);
            }
        }
        (self.fade_speed, self.fade) = (ins.fade_out, 0x8000);
        let own = &ins.vibrato;
        if own.depth > 0 {
            self.own_at = 0;
            let depth = u16::from(own.depth) << 8;
            (self.own_depth, self.own_sweep) = if own.sweep > 0 { (0, depth / u16::from(own.sweep)) } else { (depth, 0) };
        }
    }

    fn key_off(&mut self, ins: &Instrument) {
        let let_go = |e: &Envelope, now: &mut EnvState| {
            let at = e.point(now.at).0 as u16;
            if now.tick >= at {
                now.tick = at.wrapping_sub(1);
            }
        };
        // The wrong way round: only if there is none.
        if !ins.pan.has(env::ON) {
            let_go(&ins.pan, &mut self.pan_env);
        }
        if ins.volume.has(env::ON) {
            let_go(&ins.volume, &mut self.volume_env);
        } else {
            self.silence();
        }
        self.held = false;
    }

    /// The shape of a vibrato or tremolo, 0 to 255. The ramp turns over with the vibrato, also that of a tremolo.
    fn wave(&self, at: u8, kind: u8) -> u8 {
        let at = at >> 2 & 31;
        match kind & 3 {
            0 => SWING[usize::from(at)],
            1 if (self.vibrato_at as i8) < 0 => !(at << 3),
            1 => at << 3,
            _ => 255,
        }
    }

    fn vibrate(&mut self) {
        let by = ((u16::from(self.wave(self.vibrato_at, self.waves)) * u16::from(self.vibrato_depth)) >> 5) as u8;
        self.out_period = if (self.vibrato_at as i8) < 0 { self.period.wrapping_sub(by.into()) } else { self.period.wrapping_add(by.into()) };
        self.changed |= changed::PITCH;
        self.vibrato_at = self.vibrato_at.wrapping_add(self.vibrato_speed);
    }

    fn tremble(&mut self, value: u8) {
        recall(&mut self.tremolo_depth, value & 15);
        recall(&mut self.tremolo_speed, (value & 0xf0) >> 2);
        let by = ((u16::from(self.wave(self.tremolo_at, self.waves >> 4)) * u16::from(self.tremolo_depth)) >> 6) as u8;
        self.out_volume = if (self.tremolo_at as i8) < 0 { self.volume.saturating_sub(by) } else { (u16::from(self.volume) + u16::from(by)).min(64) as u8 };
        self.changed |= changed::VOLUME;
        self.tremolo_at = self.tremolo_at.wrapping_add(self.tremolo_speed);
    }

    /// On for some ticks and off for some.
    fn tremor(&mut self, value: u8) {
        let value = recall(&mut self.memory.tremor, value);
        let (mut on, mut left) = (self.tremor_at & 0x80 != 0, (self.tremor_at & 0x7f).wrapping_sub(1));
        if (left as i8) < 0 {
            on = !on;
            left = if on { value >> 4 } else { value & 15 };
        }
        self.tremor_at = u8::from(on) << 7 | left;
        self.out_volume = if on { self.volume } else { 0 };
        self.changed |= changed::VOLUME | changed::QUICK;
    }

    fn slide_volume(&mut self, value: u8) {
        let by = recall(&mut self.memory.slide, value);
        self.set_volume(slid(self.volume, by));
    }

    fn slide_pan(&mut self, value: u8) {
        let by = recall(&mut self.memory.pan, value);
        self.pan = if by & 0xf0 == 0 { self.pan.saturating_sub(by) } else { self.pan.saturating_add(by >> 4) };
        self.changed |= changed::PAN;
    }

    /// Volume and place from the volume column, for a note that begins late.
    fn column_again(&mut self) {
        match self.column {
            v @ 0x10..=0x50 => (self.volume, self.out_volume) = (v - 0x10, v - 0x10),
            v @ 0xc0..=0xcf => self.pan = v << 4,
            _ => {}
        }
    }

    /// Volume, panning and vibrato of the instrument for the next tick.
    fn envelopes(&mut self, ins: &Instrument, global: u16) {
        if !self.held {
            self.changed |= changed::VOLUME;
            if self.fade_speed > self.fade {
                (self.fade, self.fade_speed) = (0, 0);
            } else {
                self.fade -= self.fade_speed;
            }
        }
        self.final_volume = 0;
        if !self.mute {
            let (volume, fade) = (i32::from(self.out_volume), i32::from(self.fade));
            let volume = if ins.volume.has(env::ON) {
                self.changed |= changed::VOLUME;
                let height = step(&ins.volume, &mut self.volume_env, self.held) >> 8;
                (i32::from(height) * volume * fade) >> 18
            } else {
                ((volume << 4) * fade) >> 16
            };
            self.final_volume = ((volume as u32 * u32::from(global)) >> 7) as u16;
        }
        self.final_pan = self.pan;
        if ins.pan.has(env::ON) {
            let height = i32::from(step(&ins.pan, &mut self.pan_env, self.held)) - 32 * 256;
            let room = (128 - (i32::from(self.pan) - 128).abs()) << 3;
            self.final_pan = self.pan.wrapping_add(((height * room) >> 16) as u8);
            self.changed |= changed::PAN;
        }
        self.final_period = self.out_period;
        let own = &ins.vibrato;
        if own.depth > 0 {
            let mut depth = self.own_depth;
            if self.own_sweep > 0 {
                // Once the key is let go, this is all that is left of it.
                depth = self.own_sweep;
                if self.held {
                    depth = depth.wrapping_add(self.own_depth);
                    if depth >> 8 > own.depth.into() {
                        (depth, self.own_sweep) = (u16::from(own.depth) << 8, 0);
                    }
                    self.own_depth = depth;
                }
            }
            self.own_at = self.own_at.wrapping_add(own.rate);
            let at = i32::from(self.own_at);
            let by = 4 * match own.kind {
                1 => if at > 127 { 64 } else { -64 },
                2 => ((at >> 1) + 64 & 127) - 64,
                3 => (64 - (at >> 1) & 127) - 64,
                _ => i32::from(SINE[at as usize]),
            };
            let period = ((by * i32::from(depth as i16)) >> 16) as u16;
            self.final_period = match period.wrapping_add(self.out_period) {
                // Too low, and it falls silent.
                p if p > LOWEST => 0,
                p => p,
            };
            self.changed |= changed::PITCH;
        }
    }
}

/// How much an envelope rises in a tick. The difference had only 8 bits.
fn slope((x0, y0): (i16, i16), (x1, y1): (i16, i16)) -> Option<i16> {
    let ticks = i32::from(x1.wrapping_sub(x0));
    (ticks > 0).then(|| ((i32::from(y1.wrapping_sub(y0) as i8) << 8) / ticks) as i16)
}

fn high(y: i16) -> u16 {
    ((y as u16) & 0xff) << 8
}

/// The next tick of an envelope, 0 to 64 * 256.
fn step(e: &Envelope, now: &mut EnvState, held: bool) -> i16 {
    now.tick = now.tick.wrapping_add(1);
    let mut next = now.at;
    let here = e.point(next);
    if i32::from(now.tick) == i32::from(here.0) {
        now.height = high(here.1);
        if e.has(env::LOOP) && next == e.around[1] && (!e.has(env::SUSTAIN) || next != e.sustain || held) {
            next = e.around[0];
            let there = e.point(next);
            (now.tick, now.height) = (there.0 as u16, high(there.1));
        }
        next = next.wrapping_add(1);
        if next >= e.count {
            now.slope = 0;
        } else if e.has(env::SUSTAIN) && held && next.wrapping_sub(1) == e.sustain {
            now.slope = 0;
        } else {
            now.at = next;
            let up = slope(e.point(next.wrapping_sub(1)), e.point(next));
            now.slope = up.unwrap_or(0);
            if up.is_some() {
                return now.height as i16;
            }
        }
    }
    now.height = now.height.wrapping_add(now.slope as u16);
    match now.height >> 8 {
        0..=64 => now.height as i16,
        over => {
            now.slope = 0;
            if over <= 160 { 64 * 256 } else { 0 }
        }
    }
}

/// Sets an envelope to a tick.
fn jump(e: &Envelope, now: &mut EnvState, to: u8) {
    now.tick = u16::from(to).wrapping_sub(1);
    let (mut point, mut settle) = (0i8, true);
    if e.count > 1 {
        point = 1;
        for _ in 1..e.count {
            if i16::from(to) < e.point(point as u8).0 {
                point -= 1;
                let (from, goal) = (e.point(point as u8), e.point(point as u8 + 1));
                let ticks = i16::from(to).wrapping_sub(from.0);
                if ticks == 0 {
                    settle = false;
                } else if let Some(slope) = slope(from, goal) {
                    now.slope = slope;
                    now.height = high(from.1).wrapping_add((i32::from(slope) * (i32::from(ticks) - 1)) as u16);
                    point += 1;
                    settle = false;
                }
                break;
            }
            point += 1;
        }
        if settle {
            point -= 1;
        }
    }
    if settle {
        (now.slope, now.height) = (0, high(e.point(point as u8).1));
    }
    if i32::from(point) >= i32::from(e.count) {
        point = (e.count as i8 - 1).max(0);
    }
    now.at = point as u8;
}

impl Replayer {
    pub fn new(song: Arc<Song>) -> Self {
        let channel = Channel { changed: changed::VOLUME, sample_pan: 128, pan: 128, final_pan: 128, ..Channel::default() };
        let mut r = Self {
            channels: vec![channel; song.channels], mixer: Mixer::new(song.channels, song.tempo), voices: vec![None; 2 * song.channels],
            periods: if song.linear { &LINEAR } else { &AMIGA },
            per_period: (65536.0 * 1712.0 / f64::from(RATE) * 8363.0).round() as u32,
            per_octave: (256.0 * 65536.0 / f64::from(RATE) * 8363.0).round() as u32,
            position: 0, row: 0, pattern: 0, rows: 64, speed: song.speed, timer: 1, tempo: song.tempo, global: 64, delay: 0, delaying: 0, break_row: 0,
            looping: false, jumping: false, place: Place::default(), after: None, loops: 0, seen: HashSet::new(), song,
        };
        r.enter();
        r
    }

    /// The pattern at this position.
    fn enter(&mut self) {
        self.pattern = self.song.orders[usize::from(self.position as u8)].into();
        self.rows = self.song.patterns.get(self.pattern).map_or(64, |p| p.rows as i16);
    }

    /// Points of a sample per frame, where 1 is 65536, and exactly in a second.
    fn pitch(&self, period: u16) -> (u32, f64) {
        if period == 0 {
            return (0, 0.0);
        }
        if !self.song.linear {
            return (self.per_period / u32::from(period), 8363.0 * 1712.0 / f64::from(period));
        }
        let up = 9216u16.wrapping_sub(period);
        let one = ((i64::from(OCTAVE[usize::from(up % 768)]) * i64::from(self.per_octave)) >> 24) as u32;
        let shift = 14u32.wrapping_sub(u32::from(up / 768)) & 31;
        let octaves = f64::from(up % 768) / 768.0 + 8.0 - f64::from(shift);
        (one >> shift, 8363.0 * octaves.exp2())
    }

    fn begin_note(&mut self, c: usize, note: u8, effect: u8, value: u8) {
        let song = self.song.clone();
        let ch = &mut self.channels[c];
        if note == KEY_OFF {
            ch.key_off(song.instrument(ch.ins));
            return;
        }
        let note = if note == 0 { ch.note } else { note };
        if note == 0 {
            return;
        }
        ch.note = note;
        ch.ins = ch.instrument;
        let ins = song.instrument(ch.ins);
        ch.mute = ins.mute;
        let n = usize::from(ins.notes[usize::from(note - 1)] & 15);
        let s = &ins.samples[n];
        ch.relative = s.relative;
        let note = note.wrapping_add(s.relative as u8);
        if note >= 120 {
            return;
        }
        (ch.sample_volume, ch.sample_pan) = (s.volume, s.pan);
        ch.fine = if effect == 14 && value & 0xf0 == 0x50 { ((value & 15) << 4).wrapping_sub(128) as i8 } else { s.fine };
        if note != 0 {
            let period = self.periods[(usize::from(note) - 1) * 16 + ch.sixteenth()];
            (ch.period, ch.out_period) = (period, period);
        }
        ch.changed |= changed::PITCH | changed::VOLUME | changed::PAN | changed::QUICK;
        let mut from = 0;
        if effect == 9 {
            from = usize::from(recall(&mut ch.memory.offset, value)) << 8;
        }
        let sample = if song.instruments.get(ch.ins).is_some_and(Option::is_some) { ch.ins * SAMPLES + n } else { n };
        self.mixer.start(c, &song, sample, from);
    }

    /// The nearest note to a period, and as many notes above it. Above B-7 it goes wrong.
    fn near(&self, c: &Channel, notes: u8) -> u16 {
        let fine = c.sixteenth();
        let (mut low, mut high) = (0, 8 * 12 * 16);
        for _ in 0..8 {
            let middle = (low + high) >> 1 & !15;
            if c.period >= self.periods[(middle + fine).saturating_sub(8)] { high = middle } else { low = middle }
        }
        let at = low + fine + 16 * usize::from(notes);
        self.periods[if at >= 8 * 12 * 16 + 14 { 8 * 12 * 16 + 15 } else { at }]
    }

    fn arpeggio(&mut self, c: usize) {
        let ch = &self.channels[c];
        let period = match ARPEGGIO[usize::from(self.timer & 0xff)] {
            0 => ch.period,
            1 => self.near(ch, ch.value >> 4),
            _ => self.near(ch, ch.value & 15),
        };
        let ch = &mut self.channels[c];
        ch.out_period = period;
        ch.changed |= changed::PITCH;
    }

    /// On to the note that was asked for.
    fn porta(&mut self, c: usize) {
        let ch = &mut self.channels[c];
        match ch.direction {
            0 => return,
            1 => {
                ch.period = ch.period.wrapping_add(ch.slide);
                if ch.period >= ch.goal {
                    ch.period = ch.goal;
                }
            }
            _ => {
                ch.period = ch.period.wrapping_sub(ch.slide);
                if ch.period as i16 <= ch.goal as i16 {
                    (ch.direction, ch.period) = (1, ch.goal);
                }
            }
        }
        let ch = &self.channels[c];
        let period = if ch.glissando { self.near(ch, 0) } else { ch.period };
        let ch = &mut self.channels[c];
        ch.out_period = period;
        ch.changed |= changed::PITCH;
    }

    fn aim(&mut self, c: usize, note: u8, instrument: u8) {
        let song = self.song.clone();
        let ch = &mut self.channels[c];
        let ins = song.instrument(ch.ins);
        if note == KEY_OFF {
            ch.key_off(ins);
        } else if note > 0 {
            let at = (i32::from(note) - 1 + i32::from(ch.relative)) * 16 + ch.sixteenth() as i32;
            if let Some(&goal) = self.periods.get(at as u16 as usize) {
                ch.goal = goal;
                ch.direction = match goal.cmp(&ch.period) {
                    std::cmp::Ordering::Equal => 0,
                    std::cmp::Ordering::Greater => 1,
                    std::cmp::Ordering::Less => 2,
                };
            }
        }
        if instrument > 0 {
            ch.volume_of_sample();
            if note != KEY_OFF {
                ch.restart(ins);
            }
        }
    }

    fn read(&mut self, c: usize, [note, instrument, column, effect, value]: Note) {
        let song = self.song.clone();
        let ch = &mut self.channels[c];
        ch.column = column;
        // An arpeggio or a vibrato that is over leaves the pitch where it began.
        if ch.effect == 0 && ch.value != 0 || matches!(ch.effect, 4 | 6) && !matches!(effect, 4 | 6) {
            ch.out_period = ch.period;
            ch.changed |= changed::PITCH;
        }
        (ch.effect, ch.value, ch.row_note, ch.row_instrument) = (effect, value, note, instrument);
        let instrument = if instrument <= 128 { instrument } else { 0 };
        if instrument > 0 {
            ch.instrument = instrument.into();
        }
        match (effect, value) {
            // A note that comes late.
            (14, 0xd1..=0xdf) => return,
            (14, 0x90) => {}
            _ if column & 0xf0 == 0xf0 || matches!(effect, 3 | 5) => {
                if column & 0xf0 == 0xf0 {
                    if column & 15 != 0 {
                        ch.slide = u16::from(column & 15) << 6;
                    }
                } else if effect == 3 && value != 0 {
                    ch.slide = u16::from(value) << 2;
                }
                self.aim(c, note, instrument);
                return self.first_effects(c);
            }
            (20, 0) => {
                ch.key_off(song.instrument(ch.ins));
                if instrument > 0 {
                    ch.volume_of_sample();
                }
                return self.first_effects(c);
            }
            _ if note == 0 => {
                if instrument > 0 {
                    ch.volume_of_sample();
                    ch.restart(song.instrument(ch.ins));
                }
                return self.first_effects(c);
            }
            _ => {}
        }
        self.begin_note(c, note, effect, value);
        if instrument > 0 {
            let ch = &mut self.channels[c];
            ch.volume_of_sample();
            if note != KEY_OFF {
                ch.restart(song.instrument(ch.ins));
            }
        }
        self.first_effects(c);
    }

    fn retrig(&mut self, c: usize) {
        let ch = &mut self.channels[c];
        let count = ch.retrig_count.wrapping_add(1);
        if count < ch.retrig_speed {
            ch.retrig_count = count;
            return;
        }
        ch.retrig_count = 0;
        let v = i32::from(ch.volume);
        let v = match ch.retrig_volume {
            k @ 1..=5 => v - (1 << (k - 1)),
            6 => (v >> 1) + (v >> 3) + (v >> 4),
            7 => v >> 1,
            k @ 9..=13 => v + (1 << (k - 9)),
            14 => (v >> 1) + v,
            15 => v + v,
            _ => v,
        };
        (ch.volume, ch.out_volume) = (v.clamp(0, 64) as u8, v.clamp(0, 64) as u8);
        ch.column_again();
        self.begin_note(c, 0, 0, 0);
    }

    fn all_volumes(&mut self) {
        self.channels.iter_mut().for_each(|c| c.changed |= changed::VOLUME);
    }

    /// Effects of the first tick of a row.
    fn first_effects(&mut self, c: usize) {
        let ch = &mut self.channels[c];
        let (column, low) = (ch.column, ch.column & 15);
        // What the volume column makes of itself. A retrigger looks whether that is nothing.
        let mut left = column;
        match column >> 4 {
            1..=5 => {
                left = (column - 16).min(64);
                ch.set_volume(left);
                ch.changed |= changed::QUICK;
            }
            8 => {
                left = softer(ch.volume, low);
                ch.set_volume(left);
            }
            9 => {
                left = louder(ch.volume, low);
                ch.set_volume(left);
            }
            10 => {
                left = low << 2;
                recall(&mut ch.vibrato_speed, left);
            }
            12 => {
                left = column << 4;
                ch.pan = left;
                ch.changed |= changed::PAN;
            }
            _ => {}
        }
        let value = ch.value;
        match ch.effect {
            8 => {
                ch.pan = value;
                ch.changed |= changed::PAN;
            }
            11 => (self.position, self.break_row, self.jumping) = (i16::from(value) - 1, 0, true),
            12 => {
                ch.set_volume(value.min(64));
                ch.changed |= changed::QUICK;
            }
            13 => {
                let row = u16::from(value >> 4) * 10 + u16::from(value & 15);
                (self.jumping, self.break_row) = (true, if row <= 63 { row as u8 } else { 0 });
            }
            14 => self.first_extra(c, value >> 4, value & 15),
            15 if value >= 32 => {
                self.tempo = value.into();
                self.mixer.tempo(self.tempo);
            }
            15 => {
                (self.speed, self.timer) = (value.into(), value.into());
                if value == 0 && self.after.is_none() {
                    self.after = Some(AFTER);
                    self.loops += 1;
                }
            }
            16 => {
                self.global = value.min(64).into();
                self.all_volumes();
            }
            21 => {
                let ins = self.song.instrument(ch.ins);
                if ins.volume.has(env::ON) {
                    jump(&ins.volume, &mut ch.volume_env, value);
                }
                // It looked at the wrong envelope.
                if ins.volume.has(env::SUSTAIN) {
                    jump(&ins.pan, &mut ch.pan_env, value);
                }
            }
            27 => {
                recall(&mut ch.retrig_speed, value & 15);
                recall(&mut ch.retrig_volume, value >> 4);
                if left == 0 {
                    self.retrig(c);
                }
            }
            33 => match value >> 4 {
                1 => {
                    let by = recall(&mut ch.memory.extra_up, value & 15);
                    ch.slide_up(by.into());
                }
                2 => {
                    let by = recall(&mut ch.memory.extra_down, value & 15);
                    ch.slide_down(by.into());
                }
                _ => {}
            },
            _ => {}
        }
    }

    fn first_extra(&mut self, c: usize, kind: u8, value: u8) {
        let ch = &mut self.channels[c];
        match kind {
            1 => {
                let by = recall(&mut ch.memory.fine_up, value);
                ch.slide_up(u16::from(by) << 2);
            }
            2 => {
                let by = recall(&mut ch.memory.fine_down, value);
                ch.slide_down(u16::from(by) << 2);
            }
            3 => ch.glissando = value != 0,
            4 => ch.waves = ch.waves & 0xf0 | value,
            6 if value == 0 => ch.loop_row = self.row as u8,
            6 => {
                ch.loop_count = if ch.loop_count == 0 { value } else { ch.loop_count - 1 };
                if ch.loop_count > 0 {
                    (self.break_row, self.looping) = (ch.loop_row, true);
                }
            }
            7 => ch.waves = value << 4 | ch.waves & 15,
            10 => {
                let by = recall(&mut ch.memory.louder, value);
                ch.set_volume(louder(ch.volume, by));
            }
            11 => {
                let by = recall(&mut ch.memory.softer, value);
                ch.set_volume(softer(ch.volume, by));
            }
            12 if value == 0 => ch.silence(),
            14 if self.delaying == 0 => self.delay = value + 1,
            _ => {}
        }
    }

    /// Effects of all other ticks.
    fn effects(&mut self, c: usize) {
        let now = self.speed.wrapping_sub(self.timer) as u8;
        let ch = &mut self.channels[c];
        let low = ch.column & 15;
        match ch.column >> 4 {
            6 => ch.set_volume(softer(ch.volume, low)),
            7 => ch.set_volume(louder(ch.volume, low)),
            11 => {
                recall(&mut ch.vibrato_depth, low);
                ch.vibrate();
            }
            13 => {
                // To the left by nothing was all the way to the left.
                ch.pan = if low == 0 { 0 } else { ch.pan.saturating_sub(low) };
                ch.changed |= changed::PAN;
            }
            14 => {
                ch.pan = ch.pan.saturating_add(low);
                ch.changed |= changed::PAN;
            }
            15 => self.porta(c),
            _ => {}
        }
        let ch = &mut self.channels[c];
        let value = ch.value;
        match ch.effect {
            0 if value != 0 => self.arpeggio(c),
            1 => {
                let by = recall(&mut ch.memory.up, value);
                ch.slide_up(u16::from(by) << 2);
            }
            2 => {
                let by = recall(&mut ch.memory.down, value);
                ch.slide_down(u16::from(by) << 2);
            }
            3 => self.porta(c),
            4 => {
                recall(&mut ch.vibrato_depth, value & 15);
                recall(&mut ch.vibrato_speed, (value & 0xf0) >> 2);
                ch.vibrate();
            }
            5 => {
                self.porta(c);
                self.channels[c].slide_volume(value);
            }
            6 => {
                ch.vibrate();
                ch.slide_volume(value);
            }
            7 => ch.tremble(value),
            10 => ch.slide_volume(value),
            14 => match (value >> 4, value & 15) {
                (9, 1..) if (i32::from(self.speed) - i32::from(self.timer)) % i32::from(value & 15) == 0 => {
                    self.begin_note(c, 0, 0, 0);
                    self.restart(c);
                }
                (12, at) if now == at => ch.silence(),
                (13, at) if now == at => {
                    let note = ch.row_note;
                    self.begin_note(c, note, 0, 0);
                    let ch = &mut self.channels[c];
                    if ch.row_instrument > 0 {
                        ch.volume_of_sample();
                    }
                    self.restart(c);
                    self.channels[c].column_again();
                }
                _ => {}
            },
            17 => {
                let by = recall(&mut ch.memory.global, value);
                self.global = slid(self.global as u8, by).into();
                self.all_volumes();
            }
            20 if now == value & 31 => ch.key_off(self.song.instrument(ch.ins)),
            25 => ch.slide_pan(value),
            27 => self.retrig(c),
            29 => ch.tremor(value),
            _ => {}
        }
    }

    fn restart(&mut self, c: usize) {
        let ch = &mut self.channels[c];
        ch.restart(self.song.instrument(ch.ins));
    }

    fn next_row(&mut self) {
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
        if std::mem::take(&mut self.looping) {
            self.row = self.break_row.into();
        }
        if self.row >= self.rows || self.jumping {
            // A loop leaves its first row behind here, and the next pattern begins there.
            self.row = std::mem::take(&mut self.break_row).into();
            self.jumping = false;
            self.position += 1;
            if i32::from(self.position) >= self.song.length.into() {
                self.position = self.song.restart as i16;
            }
            self.enter();
        }
    }

    /// Everything up to the sound of the next tick.
    fn update(&mut self) {
        let song = self.song.clone();
        self.timer = self.timer.wrapping_sub(1);
        let first = self.timer == 0;
        if first {
            self.timer = self.speed;
        }
        if first && self.delaying == 0 {
            self.place = Place { position: usize::from(self.position as u8), row: self.row as usize };
            let counts = self.channels.iter().map(|c| [c.loop_row, c.loop_count]).collect();
            let here = (self.position, self.row, counts);
            if self.seen.contains(&here) {
                self.seen.clear();
                self.loops += 1;
            }
            self.seen.insert(here);
            let (pattern, row) = (song.patterns.get(self.pattern), self.row as usize * song.channels);
            for c in 0..song.channels {
                self.read(c, pattern.and_then(|p| p.notes.get(row + c)).copied().unwrap_or_default());
                self.settle(c);
            }
        } else {
            for c in 0..song.channels {
                self.effects(c);
                self.settle(c);
            }
        }
        if self.timer == 1 {
            self.next_row();
        }
        for c in 0..song.channels {
            let ch = &mut self.channels[c];
            let (changed, volume, pan, period) = (std::mem::take(&mut ch.changed), ch.final_volume, ch.final_pan, ch.final_period);
            let has = |flag: u8| changed & flag != 0;
            let pitch = has(changed::PITCH).then(|| self.pitch(period));
            self.mixer.set(c, has(changed::VOLUME).then_some(volume), has(changed::PAN).then_some(pan), has(changed::QUICK), pitch);
        }
    }

    fn settle(&mut self, c: usize) {
        let ch = &mut self.channels[c];
        ch.envelopes(self.song.instrument(ch.ins), self.global);
    }

    fn heard(&self) -> impl Iterator<Item = Option<Voice>> {
        self.mixer.lanes.iter().enumerate().map(|(i, l)| {
            l.on.then(|| Voice {
                channel: i / 2,
                start: l.start,
                stop: l.fading,
                path: Path { sample: l.sample, around: l.around, begin: l.begin as usize, end: l.end as usize },
                at: l.place(),
                backwards: l.backwards,
                hz: l.hz,
                volume: f32::from(l.loud) / 256.0,
                ease: Some(Ease::Line(l.over as f32 / RATE as f32)),
                sides: [256.0 - f32::from(l.pan), f32::from(l.pan)].map(|v| (v / 128.0).sqrt()),
                filter: None,
            })
        })
    }
}

impl Channel {
    /// Where in a note its finetune puts it.
    fn sixteenth(&self) -> usize {
        ((self.fine >> 3) + 16) as usize
    }
}

impl Tracker for Replayer {
    fn tick(&mut self) -> Option<usize> {
        if let Some(after) = &mut self.after {
            *after = after.saturating_sub(self.mixer.frames as u32);
            if *after == 0 || !self.mixer.lanes.iter().any(|l| l.on) {
                return None;
            }
        }
        self.mixer.begin();
        self.update();
        if self.mixer.mute {
            self.voices = self.heard().collect();
        }
        self.mixer.run(&self.song);
        Some(self.mixer.frames)
    }

    fn rate(&self) -> f64 {
        RATE.into()
    }

    fn mixed(&self) -> &[[i16; 2]] {
        &self.mixer.out
    }

    fn alone(&self) -> &[Vec<f32>] {
        &self.mixer.alone
    }

    fn voices(&self) -> &[Option<Voice>] {
        &self.voices
    }

    fn level(&self) -> f32 {
        LEVEL
    }

    fn place(&self) -> Place {
        self.place
    }

    fn loops(&self) -> u32 {
        self.loops
    }

    fn hear(&mut self, only: Audible) {
        self.mixer.heard = only;
    }

    fn mute(&mut self, on: bool) {
        self.mixer.mute = on;
    }
}
