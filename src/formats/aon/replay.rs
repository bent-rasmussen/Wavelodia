//! The Art of Noise player, one tick at a time.
use crate::formats::seen::Seen;
use super::load::{Cell, Instrument, Kind, ROWS, Song, Synth};
use super::tables::PERIODS;

/// A stretch of the song's waves, in bytes from the start of one of them. It may run on into the next ones,
/// but never past the last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Segment {
    pub wave: usize,
    pub start: usize,
    pub len: usize,
}

/// What a voice plays once its current stretch runs out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Loop {
    Keep,
    Silence,
    To(Segment),
}

#[derive(Debug, Clone, Copy)]
pub struct Voice {
    pub period: u16,
    /// 0..=64
    pub volume: u16,
    /// The same without rounding, 0.0..=1.0.
    pub fine_volume: f32,
    /// Start this now, from its beginning.
    pub trigger: Option<Segment>,
    /// Play this once after the current stretch, before the loop.
    pub queued: Option<Segment>,
    pub repeat: Loop,
    /// The loop is one cycle of a wavetable, which moves on every `wave_ticks` ticks.
    pub synth: bool,
    pub wave_ticks: u8,
    /// The instrument, counted from 1; nought before there is one.
    pub instrument: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Envelope {
    Done,
    Add,
    Sub,
}

/// A place in a wave; lengths are kept in words like Paula's registers.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Place {
    wave: usize,
    offset: i32,
}

#[derive(Clone)]
struct Channel {
    /// Bit 0: new loop, bit 1: start the note.
    flag: u8,
    last_note: u8,
    wave: Option<Place>,
    wave_len: u16,
    old_wave_len: u16,
    repeat: Option<Place>,
    repeat_len: u16,
    instrument: Option<usize>,
    volume: u8,
    step_count: u8,
    synth: bool,
    period: u16,
    slide: i16,
    arp_at: usize,
    /// Places in the period table, then -1.
    arp: [i16; 9],
    arp_speed: u8,
    arp_count: u8,
    act: i32,
    act_end: i32,
    loop_from: i32,
    loop_end: i32,
    act_wave: usize,
    act_step: i32,
    act_count: u8,
    act_speed: u8,
    act_control: u8,
    keep_wave: u8,
    stop_wave: u8,
    env_add: u8,
    env_sub: u8,
    env_end: u8,
    env: Envelope,
    env_volume: u8,
    vib_on: u8,
    vib_done: bool,
    vib_instrument: bool,
    vib_speed: u8,
    vib_depth: u8,
    vib_pos: u8,
    vib_delay: i16,
    fx: u8,
    arg: u8,
    gliding: bool,
    sample_offset: u32,
    glide_speed: u8,
    track_volume: u8,
    /// Last values sent to Paula.
    sent: (u16, u16, f32),
}

impl Channel {
    const NEW: Self = Self {
        flag: 0,
        last_note: 0,
        wave: None,
        wave_len: 0,
        old_wave_len: 0,
        repeat: None,
        repeat_len: 0,
        instrument: None,
        volume: 0,
        step_count: 0,
        synth: false,
        period: 0,
        slide: 0,
        arp_at: 0,
        arp: [0; 9],
        arp_speed: 0,
        arp_count: 0,
        act: 0,
        act_end: 0,
        loop_from: 0,
        loop_end: 0,
        act_wave: 0,
        act_step: 0,
        act_count: 0,
        act_speed: 0,
        act_control: 0,
        keep_wave: 0,
        stop_wave: 0,
        env_add: 0,
        env_sub: 0,
        env_end: 0,
        env: Envelope::Done,
        env_volume: 0,
        vib_on: 0,
        vib_done: false,
        vib_instrument: false,
        vib_speed: 0,
        vib_depth: 0,
        vib_pos: 0,
        vib_delay: 0,
        fx: 0,
        arg: 0,
        gliding: false,
        sample_offset: 0,
        glide_speed: 0,
        track_volume: 64,
        sent: (0, 0, 0.0),
    };

    fn extra(&self) -> Option<u8> {
        (self.fx == 0x0e).then_some(self.arg >> 4)
    }

    fn set_vibrato(&mut self, arg: u8) {
        if arg >> 4 != 0 {
            self.vib_speed = arg >> 4;
        }
        if arg & 15 != 0 {
            self.vib_depth = self.vib_depth & 0xf0 | arg & 15;
        }
    }

    fn set_vibrato_wave(&mut self, wave: u8) {
        self.vib_depth = self.vib_depth & 0x9f | wave.rotate_left(5);
    }

    fn vibrate(&mut self) {
        if std::mem::replace(&mut self.vib_done, true) {
            return;
        }
        const SINE: [u8; 32] = [
            0, 24, 49, 74, 97, 120, 141, 161, 180, 197, 212, 224, 235, 244, 250, 253, 255, 253, 250, 244, 235, 224, 212, 197, 180, 161, 141, 120, 97, 74, 49, 24,
        ];
        let at = self.vib_pos & 31;
        let value = match self.vib_depth & 0x60 {
            0 => SINE[usize::from(at)],
            0x20 => 255 - at.saturating_mul(8).saturating_sub(u8::from(at > 0)),
            _ => 255,
        };
        let add = u16::from(self.vib_depth & 15) * u16::from(value) >> 7;
        self.period = if self.vib_depth & 0x80 != 0 { self.period.wrapping_sub(add) } else { self.period.wrapping_add(add) };
        self.vib_pos = self.vib_pos.wrapping_add(self.vib_speed);
        if self.vib_pos >= 32 {
            self.vib_pos &= 31;
            self.vib_depth ^= 0x80;
        }
    }

    fn portamento(&mut self, by: i16) {
        self.slide = self.slide.wrapping_add(by);
    }

    fn glide(&mut self) {
        if self.gliding {
            let speed = i16::from(self.glide_speed);
            self.slide = if self.slide < 0 { self.slide.saturating_add(speed).min(0) } else { self.slide.saturating_sub(speed).max(0) };
        }
    }

    fn slide_volume(&mut self, arg: u8) {
        if arg >> 4 == 0 {
            self.volume = (self.volume.wrapping_sub(arg & 15) as i8).max(0) as u8;
        }
        self.volume = self.volume.wrapping_add(arg >> 4).min(64);
    }

    fn retrigger(&mut self) {
        if self.step_count == 0 {
            self.flag = 3;
            self.fx = 0xef;
        } else {
            self.step_count -= 1;
        }
    }

    fn start_envelope(&mut self, ins: &Instrument) {
        if self.fx == 0x11 && self.arg & 1 != 0 {
            return;
        }
        if ins.envelope_add != 0 {
            self.env_volume = ins.envelope_start;
            (self.env_add, self.env_sub, self.env_end) = (ins.envelope_add, ins.envelope_sub, ins.envelope_end);
            self.env = Envelope::Add;
        } else {
            self.env_volume = 127;
            self.env = Envelope::Done;
        }
    }

    fn wave_loop_ended(&mut self) {
        match self.act_control {
            0 => (self.act, self.act_end) = (self.loop_from, self.loop_end),
            1 => {
                self.act_step = -self.act_step.abs();
                self.act = self.loop_end + self.act_step;
            }
            _ => {
                self.act_end = self.loop_end;
                self.act -= self.act_step;
                self.act_step = -self.act_step;
            }
        }
    }

    fn run_synth(&mut self) {
        self.vib_done = false;
        if self.flag == 0 {
            if self.synth && self.wave.is_some() && self.stop_wave == 0 {
                self.act_count = self.act_count.wrapping_add(1);
                if self.act_speed as i8 <= self.act_count as i8 {
                    self.act_count = 0;
                    self.act += self.act_step;
                    if if self.act_step < 0 { self.act < self.loop_from } else { self.act >= self.act_end } {
                        self.wave_loop_ended();
                    }
                    self.flag = 1;
                    self.repeat = Some(Place { wave: self.act_wave, offset: self.act });
                }
            }
            if self.wave.is_some() || !self.synth {
                match self.env {
                    Envelope::Add => {
                        self.env_volume = self.env_volume.wrapping_add(self.env_add);
                        if self.env_volume > 127 {
                            self.env_volume = 127;
                            self.env = Envelope::Sub;
                        }
                    }
                    Envelope::Sub => {
                        self.env_volume = self.env_volume.wrapping_sub(self.env_sub);
                        if self.env_volume as i8 <= self.env_end as i8 {
                            self.env_volume = self.env_end;
                            self.env = Envelope::Done;
                        }
                    }
                    Envelope::Done => {}
                }
                if self.vib_on != 0x21 {
                    if self.vib_delay == -1 {
                        self.vib_on = 1;
                    } else {
                        self.vib_delay = self.vib_delay.wrapping_sub(1);
                    }
                }
            }
        }
        if self.vib_on == 1 {
            self.vibrate();
        }
    }
}

pub struct Replayer<'a> {
    song: &'a Song,
    channels: Vec<Channel>,
    bpm: u8,
    speed: u8,
    frame: u8,
    row: u8,
    pattern_break: bool,
    delay: i8,
    loop_now: bool,
    loop_row: u8,
    loop_count: u8,
    position: u8,
    noise_avoid: bool,
    oversize: bool,
    restart: bool,
    /// Whether the song has switched the Amiga's filter on or off.
    pub filter: Option<bool>,
    seen: Seen,
    /// Times the song has reached its end, or a place where it has been before.
    pub loops: u32,
}

impl<'a> Replayer<'a> {
    pub fn new(song: &'a Song) -> Self {
        let mut r = Self {
            song,
            channels: Vec::new(),
            bpm: 125,
            speed: 6,
            frame: 0,
            row: 0,
            pattern_break: false,
            delay: 0,
            loop_now: false,
            loop_row: 0,
            loop_count: 0,
            position: 0,
            noise_avoid: false,
            oversize: false,
            restart: false,
            filter: None,
            seen: Seen::default(),
            loops: 0,
        };
        r.reset(0);
        r
    }

    fn reset(&mut self, position: u8) {
        *self = Self { channels: vec![Channel::NEW; self.song.channels], loops: self.loops, position, seen: Seen::default(), ..Self { channels: Vec::new(), seen: Seen::default(), ..*self } };
        (self.bpm, self.speed, self.frame, self.row, self.delay) = (125, 6, 0, 0, 0);
        (self.pattern_break, self.loop_now, self.noise_avoid, self.oversize, self.restart) = (false, false, false, false, false);
        (self.loop_row, self.loop_count) = (0, 0);
    }

    pub fn place(&self) -> crate::engine::Place {
        crate::engine::Place { position: self.position.into(), row: self.row.into() }
    }

    /// Paula clocks from this tick to the next.
    pub fn tick_clocks(&self) -> u64 {
        // The timer counts to zero and then reloads.
        if self.channels.len() > 4 {
            return (1_773_447 / u64::from(self.bpm.max(32)) + 1) * 5;
        }
        // The 4-voice player needs three interrupts per tick.
        (591_149 / u64::from(self.bpm.max(32)) + 1) * 3 * 5
    }

    pub fn tick(&mut self) -> Vec<Voice> {
        self.frame = self.frame.wrapping_add(1);
        if self.speed != 0 && self.frame >= self.speed {
            self.frame = 0;
            self.new_step();
        }
        for i in 0..self.channels.len() {
            self.run_effects(i);
        }
        let out = (0..self.channels.len()).map(|i| self.output(i)).collect();
        if self.restart {
            self.reset(self.song.restart as u8);
        }
        out
    }

    fn new_step(&mut self) {
        // A pattern break runs straight on into the new pattern; two in a row cannot follow each other.
        loop {
            let breaking = std::mem::take(&mut self.pattern_break);
            if !breaking {
                if self.delay > 0 {
                    self.delay -= 1;
                    return;
                }
                self.delay = -1;
                let pattern = self.song.positions[usize::from(self.position)];
                for i in 0..self.channels.len() {
                    let cell = self.song.cell(pattern, usize::from(self.row), i);
                    self.read_cell(i, cell);
                }
                if std::mem::take(&mut self.loop_now) {
                    self.row = self.loop_row;
                    return;
                }
                self.row = (self.row + 1) % ROWS as u8;
                if self.row != 0 {
                    return;
                }
            }
            self.delay = 0;
            (self.loop_row, self.loop_count) = (0, 0);
            self.position = self.position.wrapping_add(1);
            let over = usize::from(self.position) >= self.song.positions.len();
            if over {
                self.position = self.song.restart as u8;
                self.seen.clear();
            }
            if self.seen.again(self.position.into(), self.row.into()) || over {
                self.loops += 1;
            }
            if !breaking {
                return;
            }
        }
    }

    fn read_cell(&mut self, i: usize, cell: Cell) {
        let song = self.song;
        let c = &mut self.channels[i];
        (c.fx, c.arg) = (cell.effect, cell.arg);
        if c.fx == 0x0d && self.row == 63 {
            self.row = 62;
        }
        let low = c.arg & 15;
        c.step_count = 0;
        match (c.fx, c.arg >> 4) {
            (0x10, _) | (0x0e, 0xc) => c.step_count = low,
            (0x0e, 0xe) if self.delay < 0 => self.delay = low as i8,
            (0x0e, 0x6) if self.loop_count != 0xf0 && low != 0 => {
                if self.loop_count == 0 {
                    self.loop_count = low;
                }
                self.loop_count -= 1;
                if self.loop_count == 0 {
                    self.loop_count = 0xf0;
                }
                self.loop_now = true;
            }
            _ => {}
        }

        let gliding = matches!(c.fx, 0x03 | 0x05 | 0x1b | 0x1c);
        let ins = if cell.instrument == 0 {
            let Some(ins) = c.instrument.map(|n| song.instruments[n]) else { return };
            if cell.note != 0 && !gliding {
                self.start(i, cell.note, &ins);
            }
            ins
        } else {
            let n = usize::from(cell.instrument) - 1;
            let Some(&ins) = song.instruments.get(n) else { return };
            if cell.note == 0 {
                if matches!(ins.kind, Kind::Sample { .. }) && c.instrument != Some(n) {
                    c.instrument = Some(n);
                    c.flag = 1;
                    self.start_sample_data(i, 0, &ins);
                }
            } else {
                c.sample_offset = 0;
                if c.instrument != Some(n) || !gliding {
                    c.instrument = Some(n);
                    self.start(i, cell.note, &ins);
                }
            }
            self.channels[i].volume = ins.volume;
            ins
        };

        let c = &mut self.channels[i];
        let mut note = cell.note;
        if note == 0 {
            note = c.last_note;
        } else {
            c.gliding = false;
            c.last_note = note;
        }
        if note == 0 || note > 60 {
            return;
        }
        let base = i16::from(ins.fine_tune) * 60 + i16::from(note) - 1;
        if gliding && cell.note != 0 {
            c.gliding = true;
            let period = PERIODS[base as usize];
            c.slide = c.period.wrapping_add(c.slide as u16).wrapping_sub(period) as i16;
        }
        if c.arp[1] == -1 {
            (c.arp_at, c.arp_count) = (0, 0);
        }
        if c.fx == 0 && c.arg != 0 {
            c.arp[..4].copy_from_slice(&[base, base + i16::from(c.arg >> 4), base + i16::from(low), -1]);
            return;
        }
        let arp = song.arpeggios[usize::from(cell.arpeggio)];
        let count = usize::from(arp[0] >> 4).min(8);
        if count == 0 {
            c.arp_at = 0;
            c.arp_count = c.arp_speed.wrapping_sub(1);
            c.arp[0] = base;
            c.arp[1] = -1;
            return;
        }
        for (k, slot) in c.arp[..count].iter_mut().enumerate() {
            let b = arp.get(k.div_ceil(2)).copied().unwrap_or(0);
            *slot = base + i16::from(if k % 2 == 1 { b >> 4 } else { b & 15 });
        }
        c.arp[count] = -1;
    }

    fn start(&mut self, i: usize, note: u8, ins: &Instrument) {
        let c = &mut self.channels[i];
        c.vib_instrument = false;
        c.start_envelope(ins);
        let extra = c.extra();
        if let Kind::Synth(synth) = ins.kind {
            self.start_synth(i, ins, &synth);
            return;
        }
        c.vib_on = 0x21;
        c.synth = false;
        if matches!(extra, Some(0xd | 0x9)) {
            c.step_count = c.arg & 15;
        }
        if extra != Some(0xd) {
            c.flag = 3;
        }
        self.start_sample_data(i, note, ins);
    }

    fn start_sample_data(&mut self, i: usize, note: u8, ins: &Instrument) {
        let Kind::Sample { start, length, loop_start, loop_length } = ins.kind else { return };
        let c = &mut self.channels[i];
        if note != 0 {
            c.slide = 0;
        }
        let place = |offset: u32| Some(Place { wave: ins.wave, offset: offset.min(1 << 24) as i32 });
        c.old_wave_len = c.wave_len;
        c.wave_len = length as u16;
        if loop_length != 0 {
            c.repeat = place(loop_start.saturating_mul(2));
            c.repeat_len = loop_length as u16;
            if !self.oversize && loop_start != 0 {
                c.wave_len = loop_length.wrapping_add(loop_start) as u16;
            }
        } else {
            // One silent word. A synth sound that went before may still move the loop to one of its waves.
            (c.repeat, c.repeat_len) = (Some(Place { wave: self.song.waves.len() - 1, offset: 0 }), 1);
        }
        c.wave_len = c.wave_len.wrapping_sub((c.sample_offset / 2) as u16);
        if c.fx == 0x09 {
            let skip = u32::from(c.arg) * 256;
            let left = c.wave_len.wrapping_sub((skip / 2) as u16) as i16;
            if left < 0 {
                c.wave = c.repeat;
                c.wave_len = c.repeat_len;
                return;
            }
            c.wave_len = left as u16;
            c.sample_offset += skip;
        }
        c.wave = place(start.saturating_mul(2).saturating_add(c.sample_offset));
    }

    fn start_synth(&mut self, i: usize, ins: &Instrument, synth: &Synth) {
        let c = &mut self.channels[i];
        c.synth = true;
        let extra = c.extra();
        if extra == Some(0x9) {
            c.step_count = c.arg & 15;
        }
        c.slide = 0;
        if c.fx != 0x11 || c.arg & 0x10 == 0 {
            if extra == Some(0xd) {
                c.step_count = c.arg & 15;
            } else {
                c.flag = 3;
            }
            let start = Place { wave: ins.wave, offset: 0 };
            let mut reset = true;
            if c.wave == Some(start) {
                c.flag = 0;
                reset = c.keep_wave == 0;
            }
            if reset {
                c.wave = Some(start);
                let cycle = i32::from(synth.length) * 2;
                let offset = if c.fx == 0x09 { i32::from(c.arg) * i32::from(synth.length) } else { 0 };
                if c.stop_wave != 0 {
                    if c.fx == 0x09 {
                        (c.act_wave, c.act) = (ins.wave, offset);
                        c.repeat = Some(Place { wave: ins.wave, offset });
                    }
                } else {
                    (c.act_wave, c.act) = (ins.wave, offset);
                    c.old_wave_len = c.wave_len;
                    c.wave_len = u16::from(synth.length);
                    c.repeat_len = u16::from(synth.length);
                    c.act_step = cycle;
                    c.loop_from = i32::from(synth.loop_start) * cycle + offset;
                    c.loop_end = i32::from(synth.loop_start.wrapping_add(synth.loop_length)) * cycle + offset;
                    c.act_end = i32::from(synth.wave_length) * cycle + offset;
                    c.repeat = Some(Place { wave: ins.wave, offset: c.loop_from });
                    (c.act_count, c.act_speed) = (synth.wave_speed, synth.wave_speed);
                    c.act_control = synth.loop_control;
                }
            }
        }
        c.vib_on = 0;
        if synth.vib_wave == 3 {
            c.vib_on = 0x21;
        } else if synth.vib_param != 0 {
            c.vib_delay = i16::from(synth.vib_delay);
            c.set_vibrato(synth.vib_param);
            c.set_vibrato_wave(synth.vib_wave);
            c.vib_instrument = true;
        } else {
            c.vib_delay = -2;
        }
    }

    fn fine_volume(&mut self, i: usize, by: i8) {
        if self.frame == 0 {
            let c = &mut self.channels[i];
            let v = c.volume.wrapping_add(by as u8) as i8;
            c.volume = if by < 0 { v.max(0) } else { v.min(64) } as u8;
        }
    }

    fn fine_volume_slide(&mut self, i: usize, arg: u8) {
        self.fine_volume(i, if arg >> 4 == 0 { -((arg & 15) as i8) } else { (arg >> 4) as i8 });
    }

    fn run_effects(&mut self, i: usize) {
        let later = self.frame != 0;
        let c = &mut self.channels[i];
        if !c.vib_instrument {
            c.vib_on = 0x21;
        }
        c.arp_count = c.arp_count.wrapping_add(1);
        if c.arp_speed as i8 <= c.arp_count as i8 {
            c.arp_count = 0;
            if c.arp[c.arp_at] < 0 {
                c.arp_at = 0;
            }
            // Notes above the top run on into the next fine tune, as on the Amiga.
            c.period = PERIODS[(c.arp[c.arp_at].max(0) as usize).min(PERIODS.len() - 1)];
            c.arp_at = c.arp_at + 1 & 7;
        }

        let (arg, low) = (c.arg, c.arg & 15);
        match c.fx {
            0x01 if later => c.portamento(-i16::from(arg)),
            0x02 if later => c.portamento(i16::from(arg)),
            0x03 if later => {
                if arg != 0 {
                    c.glide_speed = arg;
                }
                c.glide();
            }
            0x04 if later => {
                c.vib_on = 1;
                c.set_vibrato(arg);
            }
            0x05 if later => {
                c.glide();
                c.slide_volume(arg);
            }
            0x06 if later => {
                c.vibrate();
                c.slide_volume(arg);
            }
            0x0a if later => c.slide_volume(arg),
            0x0b => {
                self.position = arg.wrapping_sub(1);
                self.row = 0;
                self.pattern_break = true;
            }
            0x0c => c.volume = arg,
            0x0d => {
                self.row = ((arg >> 4) * 10 + low) % ROWS as u8;
                self.pattern_break = true;
            }
            0x0e => self.extra_effect(i, arg >> 4, low),
            0x0f => match arg {
                0 => {
                    self.loops += 1;
                    self.restart = true;
                }
                1..=32 => self.speed = arg,
                33..=200 => self.bpm = arg,
                _ => {}
            },
            0x10 => {
                if c.step_count == 0 {
                    c.volume = (arg >> 4) * 4 + 4;
                } else {
                    c.step_count -= 1;
                }
            }
            0x12 => c.act_speed = arg >> 4,
            0x13 if low != 0 => c.arp_speed = low,
            0x14 => {
                c.vibrate();
                c.volume = arg;
            }
            0x15 | 0x16 => {
                if later {
                    c.portamento(if c.fx == 0x15 { -i16::from(low) } else { i16::from(low) });
                }
                // UADE's copy of the 4-voice player does nothing for +2 and +6: two bytes of its table are
                // damaged. The author's 8-voice player has them. With them mended the two agree completely.
                self.fine_volume(i, (arg as i8) >> 4);
            }
            0x17 => self.noise_avoid = arg != 0,
            0x18 => self.oversize = arg != 0,
            0x19 => {
                c.vibrate();
                self.fine_volume_slide(i, arg);
            }
            0x1a => {
                c.portamento(i16::from(arg >> 4) * 8);
                c.slide_volume(low);
            }
            0x1b => {
                c.glide();
                c.volume = arg;
            }
            0x1c => {
                c.glide();
                self.fine_volume_slide(i, arg);
            }
            0x1d => c.track_volume = arg,
            0x1e => (c.keep_wave, c.stop_wave) = (low, arg >> 4),
            _ => {}
        }
        self.channels[i].run_synth();
    }

    fn extra_effect(&mut self, i: usize, cmd: u8, low: u8) {
        let first = self.frame == 0;
        let loop_row = self.row.wrapping_sub(1) % ROWS as u8;
        let c = &mut self.channels[i];
        match cmd {
            0x0 => self.filter = Some(low == 0),
            0x1 if first => c.portamento(-i16::from(low)),
            0x2 if first => c.portamento(i16::from(low)),
            0x4 => c.set_vibrato_wave(low & 3),
            0x5 | 0x6 if cmd == 5 || low == 0 => {
                if loop_row != self.loop_row {
                    (self.loop_row, self.loop_count) = (loop_row, 0);
                }
            }
            0x9 | 0xd => c.retrigger(),
            0xa => self.fine_volume(i, low as i8),
            0xb => self.fine_volume(i, -(low as i8)),
            0xc => {
                if c.step_count == 0 {
                    c.volume = 0;
                } else {
                    c.step_count -= 1;
                }
            }
            _ => {}
        }
    }

    fn segment(&self, place: Place, words: u16) -> Option<Segment> {
        let start = usize::try_from(place.offset).ok()?;
        let len = self.song.room.get(place.wave)?.checked_sub(start)?.min(usize::from(words) * 2);
        (len > 0).then_some(Segment { wave: place.wave, start, len })
    }

    fn output(&mut self, i: usize) -> Voice {
        let eight = self.channels.len() > 4;
        let c = &mut self.channels[i];
        let waiting = c.extra() == Some(0xd);
        if !waiting {
            // The 8-voice player does not halve the envelope, so its voices are twice as loud and then held at full volume.
            let envelope = u32::from(if eight { c.env_volume } else { c.env_volume / 2 });
            let volume = u32::from(c.volume) * envelope / 64 * u32::from(c.track_volume) / 64 & if eight { 255 } else { 127 };
            let fine = f32::from(c.volume.min(64)) * f32::from(c.env_volume) / 127.0 * f32::from(c.track_volume.min(64)) / 4096.0 * if eight { 2.0 } else { 1.0 };
            c.sent = (c.period.wrapping_add(c.slide as u16).max(103), volume.min(64) as u16, fine.min(1.0));
        }
        let c = &self.channels[i];
        let mut v = Voice {
            period: c.sent.0,
            volume: c.sent.1,
            fine_volume: c.sent.2,
            trigger: None,
            queued: None,
            repeat: Loop::Keep,
            synth: c.synth,
            wave_ticks: c.act_speed.max(1),
            instrument: c.instrument.map_or(0, |n| n as u32 + 1),
        };
        if waiting {
            return v;
        }
        let repeat = c.repeat.and_then(|p| self.segment(p, c.repeat_len));
        if c.flag & 2 != 0 && c.wave.is_some() {
            // Starting past the end of a sound starts silence, and cuts off what went before.
            let silence = Segment { wave: self.song.waves.len() - 1, start: 0, len: 2 };
            let wave = c.wave.map(|p| self.segment(p, c.wave_len).unwrap_or(silence));
            if self.noise_avoid && !eight && (1..=255).contains(&c.old_wave_len) && c.wave_len <= 255 {
                v.queued = wave;
            } else {
                v.trigger = wave;
            }
        }
        v.repeat = match repeat {
            Some(r) => Loop::To(r),
            None if c.instrument.is_some() => Loop::Silence,
            None => Loop::Keep,
        };
        self.channels[i].flag = 0;
        v
    }
}
