//! The AHX player: turns a song into four voices' registers, one tick at a time.
//!
//! Integer widths and wrap-around follow the 68k code; songs depend on them.
use crate::formats::seen::Seen;
use super::load::{Instrument, Song};
use super::tables::{BEFORE_PERIODS, PERIODS, VIBRATO};
use super::waves::{NOISE_LEN, VOICE_LEN};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Shape {
    Triangle,
    Sawtooth,
    Square,
    Noise,
}

/// Everything that decides a voice's waveform.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WaveSel {
    pub shape: Shape,
    /// 0..=5: a cycle is `4 << wavelength` samples.
    pub wavelength: u8,
    /// 1..=63: below 32 low-pass, 32 open, above high-pass.
    pub filter: u8,
    /// Square only, 0..=31: the high part is `(duty + 1) / 64` of the cycle.
    pub duty: u8,
    /// Noise only: where in the noise the voice's window starts.
    pub noise_at: usize,
}

/// One voice's registers for the coming tick.
#[derive(Debug, Clone, Copy)]
pub struct Voice {
    pub period: u16,
    /// Paula's 0..=64.
    pub volume: u16,
    /// The same volume before AHX rounds it down, 0.0..=1.0.
    pub fine_volume: f32,
    pub wave: WaveSel,
    /// The buffer is rewritten this tick.
    pub new_wave: bool,
    /// The instrument, counted from 1; nought before there is one.
    pub instrument: u32,
    /// It is struck in this tick.
    pub struck: bool,
}

pub type Tick = [Voice; 4];

#[derive(Clone)]
struct Channel {
    track: u8,
    transpose: i8,
    next_track: u8,
    adsr: i16,
    a_frames: u8,
    d_frames: u8,
    s_frames: u8,
    r_frames: u8,
    a_delta: i16,
    d_delta: i16,
    r_delta: i16,
    instrument: Option<usize>,
    waveform: u8,
    wavelength: u8,
    instr_note: i16,
    track_note: i16,
    vibrato_period: i16,
    note_max_volume: u8,
    perf_sub_volume: u8,
    track_master_volume: u8,
    new_waveform: bool,
    plant_square: bool,
    ignore_square: bool,
    plant_period: bool,
    struck: bool,
    fixed_note: bool,
    volume_slide_up: u8,
    volume_slide_down: u8,
    hard_cut: u8,
    hard_cut_release: bool,
    hard_cut_release_frames: u8,
    slide_speed: i16,
    slide_period: i16,
    slide_limit: i16,
    slide_on: bool,
    slide_with_limit: bool,
    perf_slide_speed: i16,
    perf_slide_period: i16,
    perf_slide_on: bool,
    vibrato_delay: u8,
    vibrato_current: u8,
    vibrato_depth: u8,
    vibrato_speed: u8,
    square: Modulator,
    square_pos: u8,
    filter: Modulator,
    filter_pos: u8,
    filter_speed: u8,
    ignore_filter: u8,
    perf_current: u8,
    perf_speed: u8,
    perf_wait: u8,
    /// Byte offset into the instrument.
    perf_at: usize,
    note_delay_wait: u8,
    note_delay_on: bool,
    note_cut_wait: u8,
    note_cut_on: bool,
    audio_period: u16,
    audio_volume: u16,
    fine_volume: f32,
    audio_wave: WaveSel,
    out: Voice,
}

/// The back-and-forth sweep that pulse width and filter share.
#[derive(Clone, Copy, Default)]
struct Modulator {
    on: bool,
    init: bool,
    wait: u8,
    lower: u8,
    upper: u8,
    sign: i8,
    sliding_in: bool,
}

impl Modulator {
    fn set_limits(&mut self, a: u8, b: u8) {
        (self.lower, self.upper) = if a as i8 > b as i8 { (b, a) } else { (a, b) };
    }
    fn toggle(&mut self, nibble: u8) {
        if nibble != 0 {
            self.on = !self.on;
            self.init = self.on;
            self.sign = if nibble == 15 { -1 } else { 1 };
        }
    }
    /// Counts down; true when a step is due.
    fn due(&mut self) -> bool {
        self.wait = self.wait.wrapping_sub(1);
        self.on && self.wait as i8 <= 0
    }
    fn start(&mut self, pos: u8) {
        if std::mem::take(&mut self.init) {
            if pos as i8 <= self.lower as i8 {
                (self.sliding_in, self.sign) = (true, 1);
            } else if pos as i8 >= self.upper as i8 {
                (self.sliding_in, self.sign) = (true, -1);
            }
        }
    }
    fn step(&mut self, pos: &mut u8) {
        if *pos == self.lower || *pos == self.upper {
            if self.sliding_in {
                self.sliding_in = false;
            } else {
                self.sign = -self.sign;
            }
        }
        *pos = pos.wrapping_add_signed(self.sign);
    }
}

const SILENT_WAVE: WaveSel = WaveSel { shape: Shape::Triangle, wavelength: 0, filter: 32, duty: 0, noise_at: 0 };

impl Channel {
    fn new() -> Self {
        Self {
            track: 0,
            transpose: 0,
            next_track: 0,
            adsr: 0,
            a_frames: 0,
            d_frames: 0,
            s_frames: 0,
            r_frames: 0,
            a_delta: 0,
            d_delta: 0,
            r_delta: 0,
            instrument: None,
            waveform: 0,
            wavelength: 0,
            instr_note: 0,
            track_note: 0,
            vibrato_period: 0,
            note_max_volume: 0,
            perf_sub_volume: 0,
            track_master_volume: 64,
            new_waveform: false,
            plant_square: false,
            ignore_square: false,
            plant_period: false,
            struck: false,
            fixed_note: false,
            volume_slide_up: 0,
            volume_slide_down: 0,
            hard_cut: 0,
            hard_cut_release: false,
            hard_cut_release_frames: 0,
            slide_speed: 0,
            slide_period: 0,
            slide_limit: 0,
            slide_on: false,
            slide_with_limit: false,
            perf_slide_speed: 0,
            perf_slide_period: 0,
            perf_slide_on: false,
            vibrato_delay: 0,
            vibrato_current: 0,
            vibrato_depth: 0,
            vibrato_speed: 0,
            square: Modulator { sign: 1, lower: 1, upper: 63, ..Modulator::default() },
            square_pos: 0,
            filter: Modulator::default(),
            filter_pos: 0,
            filter_speed: 0,
            ignore_filter: 0,
            perf_current: 0,
            perf_speed: 0,
            perf_wait: 0,
            perf_at: Instrument::FIRST_ENTRY,
            note_delay_wait: 0,
            note_delay_on: false,
            note_cut_wait: 0,
            note_cut_on: false,
            audio_period: 0,
            audio_volume: 0,
            fine_volume: 0.0,
            audio_wave: SILENT_WAVE,
            out: Voice { period: 0x88, volume: 0, fine_volume: 0.0, wave: SILENT_WAVE, new_wave: false, instrument: 0, struck: false },
        }
    }
}

fn period_of(note: i16) -> i16 {
    match note {
        n if n < 0 => BEFORE_PERIODS[(i32::from(n).max(-129) + 129) as usize] as i16,
        n => PERIODS[n.min(60) as usize],
    }
}

fn envelope_delta(from: u8, to: u8, frames: u8) -> i16 {
    let d = ((i32::from(to as i8) - i32::from(from as i8)) << 8) as i16;
    if frames == 0 { d } else { d / i16::from(frames) }
}

pub struct Replayer<'a> {
    song: &'a Song,
    empty: Instrument,
    channels: [Channel; 4],
    step_wait: u16,
    get_new_position: bool,
    tempo: u8,
    pattern_break: bool,
    pos_jump: u16,
    pos_jump_note: u16,
    noise_seed: u32,
    row: usize,
    position: usize,
    seen: Seen,
    /// Times the song has reached its end, or a place where it has been before.
    pub loops: u32,
    /// The song stopped itself with tempo 0.
    pub stopped: bool,
}

impl<'a> Replayer<'a> {
    /// Subsong 0 is the main song.
    pub fn new(song: &'a Song, subsong: usize) -> Self {
        let start = subsong.checked_sub(1).and_then(|i| song.subsongs.get(i)).map_or(0, |&p| usize::from(p));
        Self {
            song,
            empty: Instrument::empty(),
            channels: std::array::from_fn(|_| Channel::new()),
            step_wait: 0,
            get_new_position: true,
            tempo: 6,
            pattern_break: false,
            pos_jump: 0,
            pos_jump_note: 0,
            noise_seed: 0,
            row: 0,
            position: if start < song.positions.len() { start } else { 0 },
            seen: Seen::default(),
            loops: 0,
            stopped: false,
        }
    }

    pub fn place(&self) -> crate::engine::Place {
        crate::engine::Place { position: self.position, row: self.row }
    }

    /// Returns the registers for the tick that starts now, then computes the next.
    pub fn tick(&mut self) -> Tick {
        for c in &mut self.channels {
            if std::mem::take(&mut c.plant_period) {
                c.out.period = c.audio_period;
            }
            c.out.new_wave = std::mem::take(&mut c.new_waveform);
            if c.out.new_wave {
                c.out.wave = c.audio_wave;
            }
            c.out.volume = c.audio_volume;
            c.out.fine_volume = c.fine_volume;
            c.out.instrument = c.instrument.map_or(0, |n| n as u32 + 1);
            c.out.struck = std::mem::take(&mut c.struck);
        }
        let out = std::array::from_fn(|i| self.channels[i].out);
        if !self.stopped {
            self.advance();
        }
        out
    }

    fn advance(&mut self) {
        if self.step_wait == 0 {
            if std::mem::take(&mut self.get_new_position) {
                let now = self.song.positions[self.position];
                let next = self.song.positions[(self.position + 1) % self.song.positions.len()];
                for (i, c) in self.channels.iter_mut().enumerate() {
                    (c.track, c.transpose) = now[i];
                    c.next_track = next[i].0;
                }
            }
            for i in 0..4 {
                self.process_step(i);
            }
            self.step_wait = u16::from(self.tempo);
        }
        for i in 0..4 {
            self.process_frame(i);
        }
        if self.tempo == 0 {
            self.stopped = true;
            return;
        }
        self.step_wait = self.step_wait.wrapping_sub(1);
        if self.step_wait != 0 {
            return;
        }
        if !self.pattern_break {
            self.row += 1;
            if self.row == self.song.track_length {
                self.pos_jump = self.position as u16 + 1;
                self.pattern_break = true;
            }
        }
        if std::mem::take(&mut self.pattern_break) {
            self.row = usize::from(std::mem::take(&mut self.pos_jump_note));
            self.position = usize::from(std::mem::take(&mut self.pos_jump));
            let over = self.position >= self.song.positions.len();
            if over {
                self.position = if self.position == self.song.positions.len() { self.song.restart } else { 0 };
                self.seen.clear();
            }
            if self.seen.again(self.position, self.row) || over {
                self.loops += 1;
            }
            self.get_new_position = true;
        }
    }

    fn process_step(&mut self, i: usize) {
        let song = self.song;
        let c = &mut self.channels[i];
        (c.volume_slide_up, c.volume_slide_down) = (0, 0);
        let b = song.step(c.track, self.row);
        let mut note = b[0] >> 2;
        let instr = (b[0] & 3) << 4 | b[1] >> 4;
        let (cmd, param) = (b[1] & 15, b[2]);
        let (hi, lo) = (param >> 4, param & 15);

        match (cmd, hi) {
            (0xe, 0xc) if lo < self.tempo => {
                c.note_cut_wait = lo;
                // After none at all it is not cut.
                if lo != 0 {
                    c.note_cut_on = true;
                    c.hard_cut_release = false;
                }
            }
            (0xe, 0xd) => {
                if c.note_delay_on {
                    c.note_delay_on = false;
                } else if lo < self.tempo {
                    c.note_delay_wait = lo;
                    if lo != 0 {
                        c.note_delay_on = true;
                        return;
                    }
                }
            }
            // The hundreds of a jump. ahx2play puts them elsewhere.
            (0x0, _) if param != 0 && lo <= 9 => self.pos_jump = u16::from(lo),
            (0xd, _) => {
                self.pos_jump = self.position as u16 + 1;
                self.pos_jump_note = u16::from(hi) * 10 + u16::from(lo);
                if usize::from(self.pos_jump_note) >= song.track_length {
                    self.pos_jump_note = 0;
                }
                self.pattern_break = true;
            }
            (0xb, _) => {
                self.pos_jump = self.pos_jump.wrapping_mul(100).wrapping_add(u16::from(hi) * 10 + u16::from(lo));
                self.pattern_break = true;
            }
            (0xf, _) => self.tempo = param,
            (0x5 | 0xa, _) => (c.volume_slide_up, c.volume_slide_down) = (hi, lo),
            _ => {}
        }

        if instr > 0 {
            let index = usize::from(instr) - 1;
            c.perf_sub_volume = 64;
            // The speed of slides in the track, that is. ahx2play clears that of the playlist here, but AHX does not.
            (c.slide_speed, c.slide_period, c.slide_limit) = (0, 0, 0);
            c.adsr = 0;
            // One that is not there leaves the rest as it was.
            if let Some(ins) = song.instruments.get(index) {
                c.a_frames = ins.a_frames();
                c.a_delta = envelope_delta(0, ins.a_volume(), c.a_frames);
                c.d_frames = ins.d_frames();
                c.d_delta = envelope_delta(ins.a_volume(), ins.d_volume(), c.d_frames);
                c.s_frames = ins.s_frames();
                c.r_frames = ins.r_frames();
                c.r_delta = envelope_delta(ins.d_volume(), ins.r_volume(), c.r_frames);

                c.wavelength = (ins.filter_speed_wavelength() & 7).min(5);
                c.note_max_volume = ins.volume();
                c.vibrato_current = 0;
                c.vibrato_delay = ins.vibrato_delay();
                c.vibrato_depth = ins.vibrato_depth() & 15;
                c.vibrato_speed = ins.vibrato_speed();
                c.vibrato_period = 0;
                c.hard_cut_release = ins.vibrato_depth() & 128 != 0;
                c.hard_cut = ins.vibrato_depth() >> 4 & 7;

                c.ignore_square = false;
                (c.square.sliding_in, c.square.wait, c.square.on) = (false, 0, false);
                let shift = 5 - c.wavelength;
                c.square.set_limits(ins.square_lower() >> shift, ins.square_upper() >> shift);

                c.ignore_filter = 0;
                (c.filter.sliding_in, c.filter.wait, c.filter.on) = (false, 0, false);
                let (a, b) = (ins.filter_lower(), ins.filter_upper());
                c.filter_speed = ins.filter_speed_wavelength() >> 3 | (a >> 7) << 5 | (b >> 7) << 6;
                c.filter.set_limits(a & 127, b & 127);
                c.filter_pos = 32;

                c.perf_wait = 0;
                c.perf_speed = ins.perf_speed();
                c.perf_current = 0;
                c.perf_at = Instrument::FIRST_ENTRY;
                c.instrument = Some(index);
                c.struck = true;
            }
        }

        if cmd == 0x9 {
            c.square_pos = param >> (5 - c.wavelength);
            c.plant_square = true;
            c.ignore_square = true;
        }
        if cmd == 0x4 {
            // Compared with a sign, so from 0x80 it is kept for the playlist too.
            if (param as i8) < 0x40 { c.ignore_filter = param } else { c.filter_pos = param - 0x40 }
        }

        c.slide_on = false;
        if matches!(cmd, 0x3 | 0x5) {
            if cmd == 0x3 && param != 0 {
                c.slide_speed = i16::from(param);
            }
            let mut slide = true;
            if note != 0 {
                let limit = period_of(c.track_note).wrapping_sub(period_of(i16::from(note)));
                if limit.wrapping_add(c.slide_period) == 0 {
                    slide = false;
                } else {
                    c.slide_limit = limit.wrapping_neg();
                }
            }
            if slide {
                (c.slide_on, c.slide_with_limit) = (true, true);
                note = 0;
            }
        }
        if note != 0 {
            c.track_note = i16::from(note);
            c.plant_period = true;
        }

        match (cmd, hi) {
            (0x1 | 0x2, _) => {
                c.slide_speed = if cmd == 1 { -i16::from(param) } else { i16::from(param) };
                (c.slide_on, c.slide_with_limit) = (true, false);
            }
            (0xe, 0x1 | 0x2) => {
                let d = i16::from(lo);
                c.slide_period = c.slide_period.wrapping_add(if hi == 1 { -d } else { d });
                c.plant_period = true;
            }
            (0xe, 0x4) => c.vibrato_depth = lo,
            (0xe, 0xa) => c.note_max_volume = c.note_max_volume.wrapping_add(lo).min(64),
            (0xe, 0xb) => {
                c.note_max_volume = c.note_max_volume.wrapping_sub(lo);
                if (c.note_max_volume as i8) < 0 {
                    c.note_max_volume = 0;
                }
            }
            (0xc, _) => match param {
                0..=0x40 => c.note_max_volume = param,
                0x50..=0x90 => self.channels.iter_mut().for_each(|c| c.track_master_volume = param - 0x50),
                0xa0..=0xe0 => c.track_master_volume = param - 0xa0,
                _ => {}
            },
            _ => {}
        }
    }

    fn playlist_command(c: &mut Channel, cmd: u8, param: u8) {
        match cmd {
            0 if param == 0 => {}
            0 => {
                c.filter_pos = match std::mem::take(&mut c.ignore_filter) {
                    0 => param,
                    kept => kept,
                };
                c.new_waveform = true;
            }
            1 | 2 => {
                c.perf_slide_speed = if cmd == 1 { i16::from(param) } else { -i16::from(param) };
                c.perf_slide_on = true;
            }
            3 => {
                if !std::mem::take(&mut c.ignore_square) {
                    c.square_pos = param >> (5 - c.wavelength);
                }
            }
            4 if param == 0 => c.square.toggle(1),
            4 => {
                c.square.toggle(param & 15);
                c.filter.toggle(param >> 4);
            }
            5 => {
                // No range check in AHX: "GavinsQuest" jumps past the end and needs the zeros there.
                c.perf_current = param.wrapping_sub(1);
                c.perf_at = Instrument::FIRST_ENTRY - 4 + usize::from(param) * 4;
            }
            6 => match param {
                0..=0x40 => c.note_max_volume = param,
                0x50..=0x90 => c.perf_sub_volume = param - 0x50,
                0xa0..=0xe0 => c.track_master_volume = param - 0xa0,
                _ => {}
            },
            _ => (c.perf_speed, c.perf_wait) = (param, param),
        }
    }

    fn process_frame(&mut self, i: usize) {
        let song = self.song;
        let tempo = self.tempo;
        {
            let c = &mut self.channels[i];
            if c.hard_cut != 0 {
                let next = self.row + 1;
                let (track, row) = if next == song.track_length { (c.next_track, 0) } else { (c.track, next) };
                let b = song.step(track, row);
                if (b[0] & 3) << 4 | b[1] >> 4 != 0 {
                    if !c.note_cut_on {
                        c.note_cut_on = true;
                        c.note_cut_wait = (tempo.wrapping_sub(c.hard_cut) as i8).max(0) as u8;
                        c.hard_cut_release_frames = tempo.wrapping_sub(c.note_cut_wait);
                    }
                    c.hard_cut = 0;
                }
            }
            if c.note_cut_on {
                if c.note_cut_wait == 0 {
                    c.note_cut_on = false;
                    if c.hard_cut_release {
                        let ins = c.instrument.and_then(|n| song.instruments.get(n)).unwrap_or(&self.empty);
                        c.r_frames = c.hard_cut_release_frames;
                        c.r_delta = 0;
                        if c.r_frames > 0 {
                            let gap = i32::from(c.adsr) - (i32::from(ins.r_volume()) << 8);
                            c.r_delta = -(gap / i32::from(c.r_frames)) as i16;
                        }
                        (c.a_frames, c.d_frames, c.s_frames) = (0, 0, 0);
                    } else {
                        c.note_max_volume = 0;
                    }
                }
                c.note_cut_wait = c.note_cut_wait.wrapping_sub(1);
            }
        }
        if self.channels[i].note_delay_on {
            if self.channels[i].note_delay_wait == 0 {
                self.process_step(i);
            } else {
                self.channels[i].note_delay_wait -= 1;
            }
        }

        let c = &mut self.channels[i];
        let ins = c.instrument.and_then(|n| song.instruments.get(n)).unwrap_or(&self.empty);
        let full = |v: u8| (u16::from(v) << 8) as i16;
        if c.a_frames != 0 {
            c.a_frames -= 1;
            c.adsr = if c.a_frames == 0 { full(ins.a_volume()) } else { c.adsr.wrapping_add(c.a_delta) };
        } else if c.d_frames != 0 {
            c.d_frames -= 1;
            c.adsr = if c.d_frames == 0 { full(ins.d_volume()) } else { c.adsr.wrapping_add(c.d_delta) };
        } else if c.s_frames != 0 {
            c.s_frames -= 1;
        } else if c.r_frames != 0 {
            c.r_frames -= 1;
            c.adsr = if c.r_frames == 0 { full(ins.r_volume()) } else { c.adsr.wrapping_add(c.r_delta) };
        }

        let slid = c.note_max_volume.wrapping_sub(c.volume_slide_down).wrapping_add(c.volume_slide_up);
        c.note_max_volume = (slid as i8).clamp(0, 64) as u8;

        if c.slide_on {
            if c.slide_with_limit {
                let gap = c.slide_period.wrapping_sub(c.slide_limit);
                if gap != 0 {
                    let speed = if gap > 0 { c.slide_speed.wrapping_neg() } else { c.slide_speed };
                    c.slide_period = if gap.wrapping_add(speed) ^ gap >= 0 { c.slide_period.wrapping_add(speed) } else { c.slide_limit };
                    c.plant_period = true;
                }
            } else {
                c.slide_period = c.slide_period.wrapping_add(c.slide_speed);
                c.plant_period = true;
            }
        }

        if c.vibrato_depth != 0 {
            if c.vibrato_delay != 0 {
                c.vibrato_delay -= 1;
            } else {
                c.vibrato_period = VIBRATO[usize::from(c.vibrato_current)] * i16::from(c.vibrato_depth) >> 7;
                c.plant_period = true;
                c.vibrato_current = c.vibrato_current.wrapping_add(c.vibrato_speed) & 63;
            }
        }

        if c.instrument.is_some() {
            if c.perf_current == ins.perf_length() {
                if c.perf_wait != 0 {
                    c.perf_wait -= 1;
                } else {
                    c.perf_slide_speed = 0;
                }
            } else {
                // Speed $80 means no delay: the 68k compare overflows ("Enchanted Friday Nights").
                let overflow = c.perf_wait == 128;
                c.perf_wait = c.perf_wait.wrapping_sub(1);
                if overflow || c.perf_wait as i8 <= 0 {
                    let e = ins.entry(c.perf_at);
                    let wave = e[0] << 1 & 6 | e[1] >> 7;
                    if wave != 0 {
                        c.waveform = if wave > 4 { 0 } else { wave - 1 };
                        c.new_waveform = true;
                        (c.perf_slide_speed, c.perf_slide_period) = (0, 0);
                    }
                    c.perf_slide_on = false;
                    Self::playlist_command(c, e[0] >> 2 & 7, e[2]);
                    Self::playlist_command(c, e[0] >> 5, e[3]);
                    if e[1] & 63 != 0 {
                        c.instr_note = i16::from(e[1] & 63);
                        c.plant_period = true;
                        c.fixed_note = e[1] & 64 != 0;
                    }
                    c.perf_at += 4;
                    c.perf_current = c.perf_current.wrapping_add(1);
                    c.perf_wait = c.perf_speed;
                }
            }
        }

        if c.perf_slide_on {
            c.perf_slide_period = c.perf_slide_period.wrapping_sub(c.perf_slide_speed);
            if c.perf_slide_period != 0 {
                c.plant_period = true;
            }
        }

        if c.waveform == 2 && c.square.on && c.square.due() {
            c.square.start(c.square_pos);
            c.square.step(&mut c.square_pos);
            c.plant_square = true;
            c.square.wait = ins.square_speed();
        }
        if c.filter.on && c.filter.due() {
            c.filter.start(c.filter_pos);
            for _ in 0..if c.filter_speed < 4 { 5 - c.filter_speed } else { 1 } {
                c.filter.step(&mut c.filter_pos);
            }
            c.new_waveform = true;
            c.filter.wait = c.filter_speed.wrapping_sub(3);
            if (c.filter.wait as i8) < 1 {
                c.filter.wait = 1;
            }
        }

        if c.waveform == 2 || std::mem::take(&mut c.plant_square) || c.waveform == 3 {
            c.new_waveform = true;
        }
        c.plant_square = false;
        if c.new_waveform {
            let shape = [Shape::Triangle, Shape::Sawtooth, Shape::Square, Shape::Noise][usize::from(c.waveform)];
            // Beyond these AHX reads what lies outside its waves, and that is chance.
            let mut wave = WaveSel { shape, wavelength: c.wavelength, filter: c.filter_pos.clamp(1, 63), duty: 0, noise_at: 0 };
            match shape {
                Shape::Square => {
                    let mut pos = i16::from(c.square_pos << (5 - c.wavelength));
                    if pos > 0x20 {
                        pos = 0x40 - pos;
                    }
                    wave.duty = (pos - 1).max(0) as u8;
                }
                Shape::Noise => {
                    wave.noise_at = self.noise_seed as usize & (NOISE_LEN - VOICE_LEN - 1) & !1;
                    let s = self.noise_seed.wrapping_add(2_239_384).rotate_right(8);
                    self.noise_seed = (s.wrapping_add(782_323) ^ 0b100_1011).wrapping_sub(6735);
                }
                _ => {}
            }
            c.audio_wave = wave;
        }

        let mut note = c.instr_note;
        if !c.fixed_note {
            note += i16::from(c.transpose) + c.track_note - 1;
        }
        let mut period = period_of(note);
        if !c.fixed_note {
            period = period.wrapping_add(c.slide_period);
        }
        period = period.wrapping_add(c.perf_slide_period).wrapping_add(c.vibrato_period);
        c.audio_period = period.clamp(113, 3424) as u16;

        // Below zero it counts as very much. The sums are done in 16 bits, and the Amiga looks at seven of them.
        let mut v = i16::from((c.adsr >> 8) as i8) as u16;
        for scale in [c.note_max_volume, c.perf_sub_volume, c.track_master_volume, 64] {
            v = v.wrapping_mul(u16::from(scale)) >> 6;
        }
        c.audio_volume = (v & 127).min(64);
        c.fine_volume = if c.adsr < 0 {
            f32::from(c.audio_volume) / 64.0
        } else {
            let fine = [c.note_max_volume, c.perf_sub_volume, c.track_master_volume].iter().fold(f32::from(c.adsr) / 256.0, |v, &s| v * f32::from(s) / 64.0);
            (fine / 64.0).min(1.0)
        };
    }
}
