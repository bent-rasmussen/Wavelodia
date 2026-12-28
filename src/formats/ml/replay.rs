//! The MusicLine player, one tick at a time.
use super::load::{Instrument, ROWS, Song, Step, Sweep, Swing};
use super::shape::{self, Blend, Mix, Shape, Warp, Wave, With};
use super::tables::{PERIODS, PT_SINE, swing};

/// A stretch of one of the song's samples, in bytes. Always inside the sample.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Segment {
    pub sample: usize,
    pub start: usize,
    pub len: usize,
}

/// What a voice plays once its current stretch runs out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Loop {
    Keep,
    Silence,
    To(Segment),
    /// The voice's own waveform, `len` bytes of it, which is new every tick.
    Shaped { len: usize },
}

#[derive(Debug, Clone, Copy)]
pub enum Trigger {
    Sample(Segment),
    /// The voice's own waveform.
    Shaped { len: usize },
}

#[derive(Clone)]
pub struct Voice {
    pub period: u16,
    /// 0..=64
    pub volume: u16,
    /// The same without rounding, 0.0..=1.0.
    pub fine_volume: f32,
    /// Start this now, from its beginning.
    pub trigger: Option<Trigger>,
    pub repeat: Loop,
    /// The bytes of `Loop::Shaped`.
    pub wave: Wave,
    /// How the waveform came to be, if the voice plays one.
    pub shape: Option<Shape>,
    /// A window that is moving through a sample.
    pub moving: bool,
    /// The instrument, counted from 1; nought before there is one.
    pub instrument: u32,
}

/// Most volume, in 16ths.
const FULL: i32 = 1024;
const TOP_NOTE: i16 = 60 * 32;

/// `arp_on`: runs by itself, has set the note, uses the track's table, brought its own sample,
/// lasts one row, note is not transposed.
const ARP_ON: u8 = 1;
const ARP_NOTE: u8 = 2;
const ARP_TABLE: u8 = 4;
const ARP_SAMPLE: u8 = 8;
const ARP_ONE_ROW: u8 = 16;
const ARP_FIXED: u8 = 32;

/// `play`: start the note, first tick of a row, a command has set the fine tune.
const START: u8 = 1;
const FIRST: u8 = 2;
const TUNED: u8 = 4;

/// `restart`: asked for by a command, by the arpeggio; the arpeggio has set the volume.
const BY_TRACK: u8 = 1;
const BY_ARP: u8 = 2;
const ARP_VOLUME: u8 = 4;

/// `Instrument::effects1`.
const ENVELOPE: u8 = 1;
const VIBRATO: u8 = 2;
const TREMOLO: u8 = 4;
const ARPEGGIO: u8 = 8;
const WINDOW: u8 = 16;
const WINDOW_STOP: u8 = 32;
const HOLD: u8 = 64;
const LOOPED: u8 = 128;

/// `Instrument::effects2`.
const TRANSFORM: u8 = 1;
const PHASE: u8 = 2;
const MIX: u8 = 4;
const RESONANCE: u8 = 8;
const FILTER: u8 = 16;

/// `Instrument::flags1` and `flags2`: go on where the last note left off; move once per note.
const HOLD_SUSTAIN: u8 = 1;
const TRANSFORM_KEEP: u8 = 2;
const TRANSFORM_STEP: u8 = 4;
const PHASE_KEEP: u8 = 8;
const PHASE_STEP: u8 = 16;
const PHASE_FILL: u8 = 32;
const FILTER_KEEP: u8 = 64;
const FILTER_STEP: u8 = 128;
const MIX_KEEP: u8 = 1;
const MIX_STEP: u8 = 2;
const MIX_BEFORE: u8 = 4;
const MIX_ONE_WAY: u8 = 8;
const RESONANCE_KEEP: u8 = 16;
const RESONANCE_STEP: u8 = 32;
const WINDOW_KEEP: u8 = 64;
const WINDOW_STEP: u8 = 128;

/// `Instrument::boost`.
const FILTER_LOUD: u8 = 1;
const RESONANCE_LOUD: u8 = 2;
const MIX_LOUD: u8 = 4;

/// Track commands that are looked at again later.
const PORTAMENTO: u8 = 0x03;
const PT_PORTAMENTO: u8 = 0xe3;
const PT_TREMOLO: u8 = 0xe8;
const PT_VIBRATO: u8 = 0xea;

/// A sweep on its way.
#[derive(Clone, Copy, Default)]
struct Counter {
    value: u16,
    speed: i16,
    repeat: u16,
    repeat_end: u16,
    /// Turns left; 0 is for ever, below 0 is done.
    turns: i16,
    delay: u16,
    step: bool,
    saved: u16,
    /// What the last tick got.
    last: Option<u16>,
    /// How much more or less this tick got.
    moves: u16,
    /// How far each note moves it, when it moves by the note.
    rate: i8,
    /// Which instrument set it going.
    owner: u8,
}

impl Counter {
    /// A note begins. True if the sweep starts over.
    fn begin(&mut self, s: &Sweep, step: bool, keep: bool, instrument: u8) -> bool {
        self.step = step;
        if step {
            self.rate = s.turns as i8;
            self.turns = 0;
        } else {
            self.turns = s.turns as i16;
        }
        if step || keep {
            if std::mem::replace(&mut self.owner, instrument) == instrument {
                self.delay = s.delay;
                return false;
            }
        } else {
            self.owner = 0;
        }
        self.last = None;
        self.value = s.start;
        self.speed = s.speed as i16;
        self.repeat = s.repeat;
        self.repeat_end = s.repeat_end;
        self.delay = s.delay;
        if s.start > s.repeat {
            self.speed = self.speed.wrapping_neg();
        }
        true
    }

    fn advance(&mut self) {
        if !self.step && self.delay != 0 {
            self.delay -= 1;
            return;
        }
        if self.turns < 0 {
            return;
        }
        let (lo, hi) = (self.repeat.min(self.repeat_end), self.repeat.max(self.repeat_end));
        let next = (self.value as i16).wrapping_add(self.speed);
        if if self.speed < 0 { i32::from(next) >= i32::from(lo) } else { i32::from(next) <= i32::from(hi) } {
            self.value = next as u16;
            return;
        }
        if self.turns != 0 {
            self.turns -= 1;
            if self.turns == 0 {
                self.turns = -1;
            }
        }
        self.speed = self.speed.wrapping_neg();
    }

    fn round(&mut self) {
        if self.step || self.delay == 0 {
            self.value = self.value.wrapping_add_signed(self.speed) & 0x1ff;
        } else {
            self.delay -= 1;
        }
    }

    /// Where the sweep is this tick, and on to the next.
    fn next(&mut self, step: bool, keep: bool, note: bool, one_way: bool, down: bool, lo: i16, hi: u16) -> u16 {
        if !step || note {
            self.saved = self.value;
        }
        if !step || keep || note {
            if one_way { self.round() } else { self.advance() }
        }
        let now = self.saved;
        self.moves = self.last.replace(now).map_or(0, |l| l.abs_diff(now));
        if step {
            if self.delay != 0 {
                self.delay -= 1;
            } else {
                let by = if down { -i16::from(self.rate) } else { i16::from(self.rate) };
                self.saved = self.saved.wrapping_add_signed(by);
                if by < 0 || down && by == 0 {
                    if (self.saved as i16) < lo {
                        self.saved = lo as u16;
                    }
                } else if self.saved > hi {
                    self.saved = hi;
                }
            }
        }
        now
    }
}

/// The same for the window that moves through a sample.
#[derive(Clone, Copy, Default)]
struct Moving {
    sample: usize,
    value: u16,
    saved: u16,
    most: u16,
    length: u16,
    repeat: u16,
    repeat_end: u16,
    step: i32,
    wait: u16,
    waited: i16,
    delay: i16,
    turns: i16,
    rate: i8,
    owner: u8,
}

impl Moving {
    fn advance(&mut self) {
        if self.turns < 0 {
            return;
        }
        let (lo, hi) = (self.repeat.min(self.repeat_end), self.repeat.max(self.repeat_end));
        let next = i32::from(self.value) + self.step;
        if if self.step < 0 { next >= i32::from(lo) } else { next <= i32::from(hi) } {
            self.value = next as u16;
            return;
        }
        if self.turns != 0 {
            self.turns -= 1;
            if self.turns == 0 {
                self.turns = -1;
            }
        }
        self.step = -self.step;
    }
}

/// A volume slide of the voice, the channel or the whole song.
#[derive(Clone, Copy, Default)]
struct Slide {
    /// The command, 0 is none.
    on: u8,
    speed: u16,
    target: u16,
    down: bool,
    done: bool,
    add: i16,
}

impl Slide {
    /// `first` is the first command of its family: up, down, target, towards.
    fn command(&mut self, first: u8, fx: u8, arg: u8, volume: u16) {
        if fx == first + 2 {
            self.target = u16::from(arg) << 4;
            return;
        }
        self.on = fx;
        if arg != 0 {
            self.speed = u16::from(arg);
        }
        if fx == first + 3 {
            self.done = self.target == volume;
            self.down = self.target < volume;
        }
    }

    fn run(&mut self, first: u8, volume: u16) -> Option<u16> {
        let (v, by) = (i32::from(volume), i32::from(self.speed));
        if self.on == first {
            Some((v + by).min(FULL) as u16)
        } else if self.on == first + 1 {
            Some((v - by).max(0) as u16)
        } else if self.on == first + 3 && !self.done {
            let to = i32::from(self.target);
            let next = if self.down { v - by } else { v + by };
            self.done = if self.down { next < to } else { next > to };
            Some(if self.done { to } else { next } as u16)
        } else {
            None
        }
    }
}

/// Vibrato or tremolo at work.
#[derive(Clone, Copy, Default)]
struct Sway {
    /// The command, 0 is none.
    on: u8,
    down: bool,
    shape: u8,
    track_shape: u8,
    at: u16,
    speed: u16,
    /// 256ths.
    now: u16,
    depth: u16,
    delay: u16,
    attack_speed: u16,
    attack: u16,
    pt_at: i8,
    pt: u8,
    pt_shape: u8,
}

impl Sway {
    fn command(&mut self, fx: u8, arg: u8, down: bool, note: bool) {
        self.on = fx;
        if note {
            (self.down, self.at, self.now, self.delay, self.attack_speed, self.attack) = (down, 0, 0, 0, 0, 0);
        }
        if arg != 0 {
            self.depth = u16::from(arg) << 8;
        }
        self.shape = self.track_shape;
    }

    fn pt_command(&mut self, fx: u8, arg: u8) {
        self.on = fx;
        for half in [0x0f, 0xf0] {
            if arg & half != 0 {
                self.pt = self.pt & !half | arg & half;
            }
        }
    }

    fn begin(&mut self, s: &Swing) {
        (self.at, self.now, self.speed, self.delay) = (0, 0, s.speed, s.delay);
        (self.attack_speed, self.attack, self.depth, self.shape, self.down) = (s.attack_speed, s.attack, s.depth, s.shape, s.down);
    }

    /// Depth times shape.
    fn pt_run(&mut self) -> i32 {
        let at = (self.pt_at >> 2 & 31) as u8;
        let v = match self.pt_shape & 3 {
            0 => PT_SINE[usize::from(at)],
            1 => if self.pt_at < 0 { 255 - at * 8 } else { at * 8 },
            _ => 255,
        };
        let v = i32::from(self.pt & 15) * i32::from(v);
        let v = if self.pt_at < 0 { -v } else { v };
        self.pt_at = self.pt_at.wrapping_add((self.pt >> 2 & 0x3c) as i8);
        v
    }

    fn run(&mut self, instrument: bool) -> Option<i32> {
        if self.on == 0 {
            if !instrument {
                return None;
            }
            if self.delay != 0 {
                self.delay -= 1;
                return None;
            }
        }
        if self.attack != 0 {
            self.now = self.now.wrapping_add(self.attack_speed);
            self.attack -= 1;
        }
        if self.attack == 0 {
            self.now = self.depth;
        }
        let v = i32::from(swing(self.shape, usize::from(self.at >> 2)));
        self.at = self.at.wrapping_add(self.speed) & 0x1ff;
        Some(if self.down { -v } else { v } * i32::from(self.now >> 8))
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Place {
    sample: usize,
    at: usize,
}

#[derive(Clone)]
struct Channel {
    off: bool,
    ended: bool,
    speed: u8,
    groove: u8,
    own_speed: bool,
    own_groove: bool,
    grooving: bool,
    count: u8,

    note: u8,
    instrument: u8,
    effects: [(u8, u8); 5],
    position: u8,
    row: u8,
    /// The row that is playing.
    shown: u8,
    track_loop: u8,
    track_loop_at: Option<u8>,
    part_loop: u8,
    wait: u8,
    transposed: i8,

    playing: u8,
    old_instrument: u8,
    sample: u8,
    last_sample: u8,
    /// Set by a command or an arpeggio, for `ARP_SAMPLE`.
    own_sample: u8,

    arp_on: u8,
    arp_at: u8,
    arp_table: u8,
    arp_wait: bool,
    arp_note: u8,
    arp_count: u8,
    arp_groove: bool,
    arp_base: u16,
    /// 1 up, 2 down.
    arp_pitch: u8,
    arp_pitch_speed: u16,
    arp_pitch_to: i16,
    arp_pitch_by: u16,
    /// 4 up, 5 down.
    arp_volume: u8,
    arp_volume_speed: u16,

    pitch: u16,
    period: u16,
    transpose: i16,
    semi_tone: i16,
    fine_tune: i16,
    slide: u8,
    slide_down: bool,
    slide_speed: u16,
    slide_by: u16,
    slide_to: i16,
    slide_instrument: bool,
    pitch_add: i16,
    pt_slide: u8,
    pt_down: bool,
    pt_speed: u16,
    pt_porta_speed: u16,
    pt_by: u16,
    pt_to: i16,
    pt_add: i16,

    /// As set, with tremolo, with envelope.
    volume: [u16; 3],
    /// The last without rounding.
    fine: f32,
    set_volume: Option<u16>,
    /// A command adds `volume_slide.add` to the volume of this row.
    adds: bool,
    channel_volume: u16,
    volume_slide: Slide,
    channel_slide: Slide,
    master_slide: Slide,

    restart: u8,
    offset: u8,
    /// A command asks to start at `offset`.
    offsets: bool,
    play: u8,
    effects1: u8,
    effects2: u8,
    flags1: u8,
    flags2: u8,
    boost: u8,
    envelope: [u16; 12],
    envelope_at: u16,
    vibrato: Sway,
    vibrato_note: u16,
    pt_vibrato_note: u16,
    tremolo: Sway,

    /// 0 is a recording.
    kind: u8,
    wave: Option<Place>,
    wave_words: u16,
    repeat: Option<Place>,
    repeat_words: u16,
    shaped: Option<Wave>,
    /// The memory that made waveforms are played from.
    own: Wave,
    /// Bytes of it that the hardware loops, 0 if it plays something else.
    on_own: usize,
    /// Whether the hardware has been told to play at all.
    started: bool,
    /// Whether the mixer for eight voices repeats the note.
    repeats: bool,
    shape: Option<Shape>,

    transform: Counter,
    transform_waves: [u8; 6],
    phase: Counter,
    phase_kind: u16,
    mix: Counter,
    mix_wave: u8,
    mixed: Wave,
    resonance: Counter,
    resonance_amp: u8,
    resonance_last: i8,
    resonance_fresh: bool,
    filter: Counter,
    sharp: bool,
    filter_last: i8,
    filter_fresh: bool,
    window: Moving,
    window_ends: bool,
}

impl Channel {
    fn new(speed: u8, groove: u8) -> Self {
        Self {
            off: false, ended: false, speed, groove, own_speed: false, own_groove: false, grooving: groove != 0, count: 1,
            note: 0, instrument: 0, effects: [(0, 0); 5], position: 0, row: 0, shown: 0,
            track_loop: 0, track_loop_at: None, part_loop: 0, wait: 0, transposed: 0,
            playing: 0, old_instrument: 0, sample: 0, last_sample: 0, own_sample: 0,
            arp_on: 0, arp_at: 0, arp_table: 0, arp_wait: false, arp_note: 0, arp_count: 0, arp_groove: false, arp_base: 0,
            arp_pitch: 0, arp_pitch_speed: 0, arp_pitch_to: 0, arp_pitch_by: 0, arp_volume: 0, arp_volume_speed: 0,
            pitch: 0, period: 0, transpose: 0, semi_tone: 0, fine_tune: 0,
            slide: 0, slide_down: false, slide_speed: 0, slide_by: 0, slide_to: -1, slide_instrument: false, pitch_add: 0,
            pt_slide: 0, pt_down: false, pt_speed: 0, pt_porta_speed: 0, pt_by: 0, pt_to: 0, pt_add: 0,
            volume: [0; 3], fine: 0.0, set_volume: None, adds: false, channel_volume: FULL as u16,
            volume_slide: Slide::default(), channel_slide: Slide::default(), master_slide: Slide::default(),
            restart: 0, offset: 0, offsets: false, play: 0, effects1: 0, effects2: 0, flags1: 0, flags2: 0, boost: 0,
            envelope: [0; 12], envelope_at: 0,
            vibrato: Sway { down: true, ..Sway::default() }, vibrato_note: 0, pt_vibrato_note: 0, tremolo: Sway { down: true, ..Sway::default() },
            kind: 0, wave: None, wave_words: 0, repeat: None, repeat_words: 0, shaped: None, own: [0; 256], on_own: 0, started: false, repeats: false, shape: None,
            transform: Counter::default(), transform_waves: [0; 6], phase: Counter::default(), phase_kind: 0,
            mix: Counter::default(), mix_wave: 0, mixed: [0; 256],
            resonance: Counter::default(), resonance_amp: 0, resonance_last: 0, resonance_fresh: false,
            filter: Counter::default(), sharp: false, filter_last: 0, filter_fresh: false,
            window: Moving::default(), window_ends: false,
        }
    }

    fn has(&self, flag: u8) -> bool {
        self.effects1 & flag != 0
    }

    fn set_all(&mut self, volume: u16) {
        self.volume = [volume; 3];
        self.fine = f32::from(volume);
    }

    /// Period of a note with everything that bends it, before ProTracker's bends.
    fn period_of(&self, note: u16, transpose: i16) -> u16 {
        let bends = [self.vibrato_note as i16, self.slide_by as i16, self.arp_pitch_by as i16, self.semi_tone, self.fine_tune, self.pitch_add, transpose];
        let n = bends.iter().fold(note as i16, |n, b| n.wrapping_add(*b)).min(TOP_NOTE);
        // Below the lowest note the Amiga reads rubbish, always this.
        usize::try_from(n).map_or(0x4040, |n| PERIODS[n])
    }

    fn set_period(&mut self) {
        let transpose = if self.arp_on & ARP_FIXED == 0 { self.transpose } else { 0 };
        let p = self.period_of(self.pitch, transpose);
        let p = p.wrapping_add(self.pt_by).wrapping_add(self.pt_vibrato_note).wrapping_add_signed(self.pt_add);
        // A slide may go below 0.
        self.period = (p as i16).clamp(106, 3591) as u16;
    }

    /// Lengths other than a waveform's leave no room for effects.
    fn only_waveforms(&mut self) {
        if !matches!(self.repeat_words, 8 | 16 | 32 | 64 | 128) {
            self.effects2 = 0;
        }
    }

    fn slide_volumes(&mut self, master: &mut u16) {
        // ProTracker's slides rest on the first tick.
        let mut s = self.volume_slide;
        if matches!(s.on, 0xe6 | 0xe7) {
            s.on = if self.play & FIRST != 0 { 0 } else { s.on - 0xe6 + 0x11 };
        }
        if let Some(v) = s.run(0x11, self.volume[0]) {
            self.set_all(v);
        }
        self.volume_slide.done = s.done;
        if let Some(v) = self.channel_slide.run(0x21, self.channel_volume) {
            self.channel_volume = v;
        }
        if let Some(v) = self.master_slide.run(0x31, *master) {
            *master = v;
        }
        let by = i32::from(self.arp_volume_speed);
        match self.arp_volume {
            4 => self.set_all((i32::from(self.volume[0]) + by).min(FULL) as u16),
            5 => self.set_all((i32::from(self.volume[0]) - by).max(0) as u16),
            _ => {}
        }
    }

    fn slide_note(&mut self) {
        if self.pt_slide == 0 {
            if (self.slide != 0 || self.slide_instrument) && self.slide_to >= 0 {
                glide(self.pitch, &mut self.slide_by, self.slide_speed, &mut self.slide_to, self.slide_down);
            }
        } else if self.play & FIRST == 0 && self.pt_to >= 0 {
            let speed = if self.pt_slide == PT_PORTAMENTO { self.pt_porta_speed } else { self.pt_speed };
            // Down in pitch is up in period.
            glide(self.period_of(self.pitch, self.transpose), &mut self.pt_by, speed, &mut self.pt_to, !self.pt_down);
        }
        if self.arp_pitch != 0 && self.arp_pitch_to >= 0 {
            glide(self.arp_base, &mut self.arp_pitch_by, self.arp_pitch_speed, &mut self.arp_pitch_to, self.arp_pitch == 2);
        }
    }

    fn run_envelope(&mut self) {
        if !self.has(ENVELOPE) {
            return;
        }
        let e = &mut self.envelope;
        let stage = (0..4).find(|&k| e[k] != 0 || k == 3).unwrap_or(3);
        let resting = if stage == 3 && self.flags1 & HOLD_SUSTAIN != 0 { Some(e[10]) } else if e[stage] == 0 { Some(e[11]) } else { None };
        let (rough, fine) = match resting {
            Some(v) => (v, f32::from(v)),
            None => {
                self.envelope_at = self.envelope_at.wrapping_add(e[4 + stage]);
                e[stage] -= 1;
                if e[stage] == 0 { (e[8 + stage], f32::from(e[8 + stage])) } else { (self.envelope_at >> 8, f32::from(self.envelope_at) / 256.0) }
            }
        };
        let v = u32::from(rough) * u32::from(self.volume[1]) >> 6;
        self.volume[2] = (v as u16).min(FULL as u16);
        self.fine = (fine * f32::from(self.volume[1]) / 64.0).min(FULL as f32);
    }

    fn run_tremolo(&mut self) {
        let by = if self.tremolo.on == PT_TREMOLO {
            if self.play & FIRST != 0 {
                return;
            }
            let v = self.tremolo.pt_run();
            (v.abs() >> 2) * v.signum()
        } else {
            match self.tremolo.run(self.has(TREMOLO)) {
                Some(v) => (v >> 1) + if v < 0 { 16 } else { 0 },
                None => return,
            }
        };
        let v = i32::from(self.volume[0]);
        let v = if v == 0 { 0 } else { (v + by).clamp(0, FULL) } as u16;
        self.volume = [self.volume[0], v, v];
        self.fine = f32::from(v);
    }

    fn run_vibrato(&mut self) {
        if self.vibrato.on == PT_VIBRATO {
            if self.play & FIRST == 0 {
                let v = self.vibrato.pt_run();
                self.pt_vibrato_note = (v.abs() >> 7) as u16;
                if v < 0 {
                    self.pt_vibrato_note = self.pt_vibrato_note.wrapping_neg();
                }
            }
        } else if let Some(v) = self.vibrato.run(self.has(VIBRATO)) {
            self.vibrato_note = ((v >> 4) + i32::from(v < 0)) as u16;
        }
    }
}

/// Moves `by` until `from + by` reaches `to`, which is then gone.
fn glide(from: u16, by: &mut u16, speed: u16, to: &mut i16, down: bool) {
    *by = if down { by.wrapping_sub(speed) } else { by.wrapping_add(speed) };
    let now = from.wrapping_add(*by) as i16;
    if if down { now <= *to } else { now >= *to } {
        *by = (*to as u16).wrapping_sub(from);
        *to = -1;
    }
}

pub struct Replayer<'a> {
    song: &'a Song,
    tune: usize,
    channels: Vec<Channel>,
    tempo: u16,
    speed: u8,
    groove: u8,
    master: u16,
    /// Times through the song.
    pub loops: u32,
    pub stopped: bool,
    /// Whether the song has switched the Amiga's filter on or off.
    pub filter: Option<bool>,
    /// Paula clocks that notes of this tick wait for the old ones to let go.
    pub wait: u64,
}

/// A tick is 2.5 seconds divided by the tempo; in clocks of the timer, for PAL.
const TIMER: u32 = 1_773_448;

impl<'a> Replayer<'a> {
    pub fn new(song: &'a Song, tune: usize) -> Self {
        let tune = tune.min(song.tunes.len() - 1);
        let t = &song.tunes[tune];
        let voices = t.tracks.len().min(if t.eight { 8 } else { 4 });
        Self { song, tune, channels: vec![Channel::new(t.speed, t.groove); voices], tempo: t.tempo, speed: t.speed, groove: t.groove, master: FULL as u16, loops: 0, stopped: false, filter: None, wait: 0 }
    }

    /// Paula clocks until the next tick.
    pub fn tick_clocks(&self) -> u64 {
        // The top is only there for damaged files: beyond it a tick would be as short as nothing.
        let sane = |tempo: u16| u32::from(tempo.clamp(28, 1000));
        let tempo = sane(self.tempo);
        if self.channels.len() > 4 {
            // Eight voices are mixed at period 126, an even number of samples each tick. The tune sets
            // how many; the tempo command only sets a timer, which this mode does not listen to.
            let tempo = sane(self.song.tunes[self.tune].tempo);
            return u64::from(3_546_895 / 126 * 125 / (tempo * 50) & !1) * 126;
        }
        // The timer has 16 bits and counts every fifth of Paula's clocks.
        u64::from((TIMER / tempo).min(65_535)) * 5
    }

    /// Position and row of the first voice.
    pub fn place(&self) -> (usize, usize) {
        self.channels.first().map_or((0, 0), |c| (usize::from(c.position), usize::from(c.shown)))
    }

    pub fn voices(&self) -> usize {
        self.channels.len()
    }

    /// What a voice's mixer, resonance and filter remember from the last tick.
    pub fn memory(&self, voice: usize) -> (&Wave, i8, i8) {
        let c = &self.channels[voice];
        (&c.mixed, c.resonance_last, c.filter_last)
    }

    pub fn tick(&mut self) -> Vec<Voice> {
        for i in 0..self.channels.len() {
            self.track(i);
        }
        if self.channels.iter().all(|c| c.ended) {
            self.loops += 1;
            self.stopped |= self.channels.iter().all(|c| c.off);
            self.channels.iter_mut().for_each(|c| c.ended = c.off);
        }
        for i in 0..self.channels.len() {
            self.effects(i);
        }
        let master = self.master;
        let old: Vec<u16> = self.channels.iter().map(|c| c.period).collect();
        self.channels.iter_mut().for_each(Channel::set_period);
        let voices: Vec<Voice> = (0..self.channels.len()).map(|i| self.output(i, master)).collect();
        // The timer that waits counts five times slower than Paula. Mixed voices need no waiting.
        let slowest = voices.iter().zip(old).filter(|(v, _)| v.trigger.is_some()).map(|(_, old)| old.max(100)).max();
        self.wait = if voices.len() == 4 { u64::from(slowest.unwrap_or(0)) * 5 } else { 0 };
        voices
    }

    fn track(&mut self, i: usize) {
        let c = &mut self.channels[i];
        if c.off {
            return;
        }
        c.count = c.count.wrapping_sub(1);
        if c.count > 0 {
            return;
        }
        c.shown = c.row;
        c.grooving = !c.grooving;
        c.count = if c.grooving && c.groove != 0 { c.groove } else { c.speed };
        (c.own_speed, c.own_groove) = (false, false);
        for _ in 0..255 {
            let entry = self.song.tunes[self.tune].tracks[i][usize::from(self.channels[i].position)];
            let done = if entry & 0x20 != 0 && entry >> 6 & 3 != 0 { self.control(i, entry) } else { self.part(i, entry) };
            if done {
                break;
            }
        }
    }

    /// A step that is not a part. True when the row is settled.
    fn control(&mut self, i: usize, entry: u16) -> bool {
        let c = &mut self.channels[i];
        let (arg, high) = ((entry & 31) as u8, (entry >> 8) as u8);
        match entry >> 6 & 3 {
            1 => {
                (c.off, c.ended) = (true, true);
                true
            }
            2 => {
                if c.track_loop != 0 {
                    if c.track_loop_at.is_some_and(|at| at != c.position) {
                        c.position = c.position.wrapping_add(1);
                        return false;
                    }
                    c.track_loop -= 1;
                    c.position = if c.track_loop != 0 { high } else { c.position.wrapping_add(1) };
                } else if c.position > high {
                    c.track_loop_at = Some(c.position);
                    c.track_loop = arg;
                    c.position = high;
                    c.ended |= arg == 0;
                } else {
                    c.position = c.position.wrapping_add(1);
                    c.track_loop_at = None;
                }
                false
            }
            _ => {
                if c.wait != 0 {
                    c.wait -= 1;
                    if c.wait != 0 {
                        return true;
                    }
                    c.position = c.position.wrapping_add(1);
                    return false;
                }
                c.wait = high;
                if high == 0 {
                    c.position = c.position.wrapping_add(1);
                    return false;
                }
                (c.pt_slide, c.slide, c.volume_slide.on, c.note, c.instrument) = (0, 0, 0, 0, 0);
                if arg != 0 {
                    (c.speed, c.count) = (arg, arg);
                }
                true
            }
        }
    }

    fn part(&mut self, i: usize, entry: u16) -> bool {
        let number = entry << 2 & 0x300 | entry >> 8;
        let (speed, groove) = (self.speed, self.groove);
        self.channels[i].transposed = (entry & 31) as i8 - 16;
        // More rows than there are can only be a loop without end.
        for _ in 0..ROWS * 256 {
            let c = &mut self.channels[i];
            let row = c.row;
            c.row = (row + 1) & 127;
            if c.row == 0 {
                c.position = c.position.wrapping_add(1);
                (c.speed, c.groove) = (speed, groove);
            }
            let line = self.song.row(number, usize::from(row));
            (c.note, c.instrument, c.effects) = (line.note, line.instrument, line.effects);
            if c.note == 61 {
                if row == 0 {
                    self.stopped = true;
                    self.channels.iter_mut().for_each(|c| c.ended = true);
                    return true;
                }
                (c.row, c.shown) = (0, 0);
                (c.speed, c.groove, c.count) = (speed, groove, speed);
                c.position = c.position.wrapping_add(1);
                return false;
            }
            let to = c.note & 127;
            if c.note & 128 == 0 {
                if to != 0 {
                    c.transpose = i16::from(c.transposed) << 5;
                }
                self.begin_row(i);
                return true;
            }
            if c.part_loop != 0 {
                c.part_loop -= 1;
                if c.part_loop != 0 {
                    (c.row, c.shown) = (to, to);
                }
            } else if row > to {
                c.part_loop = c.instrument;
                (c.row, c.shown) = (to, to);
                c.ended |= c.part_loop == 0;
            }
        }
        true
    }

    fn begin_row(&mut self, i: usize) {
        let c = &mut self.channels[i];
        if c.instrument != 0 {
            c.playing = c.instrument;
            if c.instrument != c.old_instrument {
                c.arp_on = 0;
                c.slide_instrument = false;
                c.old_instrument = c.instrument;
            }
        }
        self.commands(i);
        self.begin_arp(i);
        self.begin_note(i);
    }

    fn instrument(&self, i: usize) -> Option<&'a Instrument> {
        let n = usize::from(self.channels[i].playing);
        self.song.instruments.get(n).filter(|_| n != 0)
    }

    fn commands(&mut self, i: usize) {
        let c = &mut self.channels[i];
        c.play |= FIRST;
        c.effects1 &= !HOLD;
        (c.vibrato.on, c.tremolo.on, c.vibrato_note, c.pt_vibrato_note) = (0, 0, 0, 0);
        (c.set_volume, c.adds) = (None, false);
        (c.volume_slide.on, c.channel_slide.on, c.master_slide.on, c.slide, c.pt_slide) = (0, 0, 0, 0, 0);
        (c.offsets, c.restart) = (false, 0);
        c.arp_on &= !(ARP_NOTE | ARP_SAMPLE);
        if c.arp_on & ARP_ONE_ROW != 0 {
            (c.arp_on, c.arp_volume, c.arp_pitch, c.arp_pitch_by) = (0, 0, 0, 0);
        }
        if c.note != 0 {
            (c.slide_to, c.pt_to) = (-1, -1);
        }
        for (fx, arg) in c.effects {
            self.command(i, fx, arg);
        }
    }

    fn command(&mut self, i: usize, fx: u8, arg: u8) {
        let master = self.master;
        let all = self.channels.len();
        let c = &mut self.channels[i];
        let wide = u16::from(arg) << 4;
        match fx {
            0x01 | 0x02 => {
                (c.slide, c.slide_down) = (fx, fx == 2);
                if arg != 0 {
                    c.slide_speed = u16::from(arg);
                }
                c.slide_to = if fx == 1 { TOP_NOTE } else { 0 };
            }
            0x03 => {
                c.slide = fx;
                if arg != 0 {
                    c.slide_speed = u16::from(arg);
                }
                if c.note != 0 {
                    let (from, to) = (c.pitch.wrapping_add(c.slide_by), u16::from(std::mem::take(&mut c.note)) << 5);
                    c.slide_to = if to == from { -1 } else { to as i16 };
                    c.slide_down = (to.wrapping_sub(from) as i16) < 0;
                }
                if c.slide_to == -1 {
                    c.slide = 0;
                }
            }
            0x04 => c.slide_instrument = false,
            0x05 => c.pitch_add = c.pitch_add.wrapping_add(i16::from(arg)),
            0x06 => c.pitch_add = c.pitch_add.wrapping_sub(i16::from(arg)),
            0x07 if arg != 0 => c.vibrato.speed = u16::from(arg),
            0x08 | 0x09 => c.vibrato.command(fx, arg, fx == 9, c.note != 0),
            0x0a if arg <= 3 => (c.vibrato.shape, c.vibrato.track_shape) = (arg, arg),
            0x0b => {
                c.fine_tune = i16::from((arg as i8).clamp(-31, 31));
                c.play |= TUNED;
            }
            0x10 => c.set_volume = Some(wide),
            0x11..=0x14 | 0xe6 | 0xe7 => c.volume_slide.command(0x11, fx, arg, c.volume[0]),
            0x15 | 0x16 => {
                c.adds = true;
                if arg != 0 {
                    c.volume_slide.add = if fx == 0x15 { wide as i16 } else { -(wide as i16) };
                }
            }
            0x17 if arg != 0 => c.tremolo.speed = u16::from(arg),
            0x18 | 0x19 => c.tremolo.command(fx, arg, fx == 0x19, c.note != 0),
            0x1a if arg <= 3 => (c.tremolo.shape, c.tremolo.track_shape) = (arg, arg),
            0x20 => c.channel_volume = wide,
            0x21..=0x24 => c.channel_slide.command(0x21, fx, arg, c.channel_volume),
            0x25 | 0x26 => c.channel_volume = nudge(&mut c.channel_slide, c.channel_volume, wide, fx == 0x26),
            0x27 => self.channels.iter_mut().for_each(|c| c.channel_volume = wide),
            0x30 => self.master = wide,
            // The Amiga forgets to look up the volume, and gets four times the command instead.
            0x31..=0x34 => c.master_slide.command(0x31, fx, arg, 4 * 0x34),
            0x35 | 0x36 => self.master = nudge(&mut c.master_slide, master, wide, fx == 0x36),
            0x40 if arg != 0 => {
                (c.own_speed, c.speed) = (true, arg.min(31));
                if c.groove == 0 || !c.grooving {
                    c.count = c.speed;
                }
            }
            0x41 if arg != 0 => {
                (c.own_groove, c.groove) = (true, arg.min(31));
                if c.grooving {
                    c.count = c.groove;
                }
            }
            0x42 if arg >= 32 => self.tempo = u16::from(arg),
            0x42 if arg != 0 => {
                self.speed = arg;
                for k in 0..all {
                    let c = &mut self.channels[k];
                    // Voices after this one have not begun their row yet.
                    if k > i {
                        c.speed = arg;
                    } else if !c.own_speed {
                        c.speed = arg;
                        if c.groove == 0 || !c.grooving {
                            c.count = arg;
                        }
                    }
                }
            }
            0x43 if arg != 0 => {
                let arg = arg & 31;
                self.groove = arg;
                for k in 0..all {
                    let c = &mut self.channels[k];
                    if k > i {
                        c.groove = arg;
                    } else if !c.own_groove {
                        c.groove = arg;
                        if arg != 0 && !c.grooving {
                            c.count = arg;
                        }
                    }
                }
            }
            0x44 | 0x45 => {
                c.arp_on |= if fx == 0x44 { ARP_TABLE } else { ARP_TABLE | ARP_ONE_ROW };
                c.arp_table = arg;
            }
            0x46 => {
                c.effects1 |= HOLD;
                c.flags1 = c.flags1 & !HOLD_SUSTAIN | if arg != 0 { HOLD_SUSTAIN } else { 0 };
            }
            0x47 => self.filter = Some(arg != 0),
            0x48 => {
                c.offsets = true;
                if arg != 0 {
                    c.offset = arg;
                }
            }
            0x49 if c.instrument == 0 => c.restart = BY_TRACK,
            0x4a if arg != 0 && self.song.samples.len() > usize::from(arg) => {
                c.own_sample = arg;
                c.arp_on |= ARP_SAMPLE;
            }
            0x4b => {
                for s in [&mut c.phase, &mut c.resonance, &mut c.filter, &mut c.transform, &mut c.mix] {
                    s.owner = 0;
                }
                c.window.owner = 0;
            }
            0xe1 | 0xe2 => {
                (c.pt_slide, c.pt_down) = (fx, fx == 0xe2);
                if arg != 0 {
                    c.pt_speed = u16::from(arg);
                }
                c.pt_to = if fx == 0xe1 { 106 } else { 3591 };
            }
            PT_PORTAMENTO => {
                (c.slide, c.pt_slide) = (PORTAMENTO, fx);
                if arg != 0 {
                    c.pt_porta_speed = u16::from(arg);
                }
                if c.note != 0 {
                    let from = c.period_of(c.pitch, c.transpose).wrapping_add(c.pt_by);
                    let to = c.period_of(u16::from(c.note) << 5, c.transpose);
                    c.note = 0;
                    c.pt_to = if from == to { -1 } else { to as i16 };
                    c.pt_down = (from.wrapping_sub(to) as i16) < 0;
                }
                if c.pt_to == -1 {
                    (c.pt_slide, c.slide) = (0, 0);
                }
            }
            0xe4 => c.pt_add = c.pt_add.wrapping_sub(i16::from(arg & 15)),
            0xe5 => c.pt_add = c.pt_add.wrapping_add(i16::from(arg & 15)),
            PT_TREMOLO => c.tremolo.pt_command(fx, arg),
            0xe9 => c.tremolo.pt_shape = arg & 15,
            PT_VIBRATO => c.vibrato.pt_command(fx, arg),
            0xeb => c.vibrato.pt_shape = arg & 15,
            _ => {}
        }
    }

    fn begin_arp(&mut self, i: usize) {
        let Some(inst) = self.instrument(i) else { return };
        let c = &mut self.channels[i];
        if c.note == 0 {
            return;
        }
        c.arp_wait = false;
        if c.arp_on & (ARP_TABLE | ARP_ON) == 0 {
            if inst.effects1 & ARPEGGIO == 0 {
                return;
            }
            c.arp_on |= ARP_ON;
        }
        if c.restart == 0 && c.instrument == 0 {
            return;
        }
        c.arp_on |= ARP_NOTE;
        let table = if c.arp_on & ARP_TABLE != 0 { u16::from(c.arp_table) } else { inst.arp };
        (c.arp_at, c.arp_volume, c.arp_pitch, c.arp_pitch_by, c.arp_count) = (0, 0, 0, 0, inst.arp_speed);
        for _ in 0..ROWS {
            let c = &mut self.channels[i];
            let step = self.song.arp(table, c.arp_at);
            c.arp_at = (c.arp_at + 1) & 127;
            c.arp_note = c.note;
            match step.note {
                0 => {
                    c.arp_wait = true;
                    return;
                }
                61 => {
                    c.effects1 &= !ARPEGGIO;
                    return;
                }
                62 => continue,
                _ => {}
            }
            c.sample = if step.sample == 0 { inst.sample } else { step.sample };
            step.effects.iter().for_each(|&(fx, arg)| arp_command(c, fx, arg));
            arp_note(c, step);
            if step.sample != 0 {
                (c.own_sample, c.arp_on) = (step.sample, c.arp_on | ARP_SAMPLE);
            }
            return;
        }
    }

    fn run_arp(&mut self, i: usize) {
        if self.channels[i].arp_on & (ARP_TABLE | ARP_ON) == 0 {
            return;
        }
        let c = &mut self.channels[i];
        c.arp_count = c.arp_count.wrapping_sub(1);
        if c.arp_count != 0 {
            return;
        }
        let Some(inst) = self.instrument(i) else { return };
        let c = &mut self.channels[i];
        c.arp_groove = !c.arp_groove;
        c.arp_count = if c.arp_groove && inst.arp_groove != 0 { inst.arp_groove } else { inst.arp_speed };
        let table = if c.arp_on & ARP_TABLE != 0 { u16::from(c.arp_table) } else { inst.arp };
        for _ in 0..ROWS {
            let c = &mut self.channels[i];
            let at = c.arp_at;
            c.arp_at = (at + 1) & 127;
            let step = self.song.arp(table, at);
            if c.arp_wait && step.note == 0 {
                return;
            }
            if step.note == 61 {
                c.arp_on = 0;
                c.pitch = c.arp_base;
                return;
            }
            if step.note == 62 {
                if step.sample != at {
                    c.arp_at = step.sample & 127;
                }
                continue;
            }
            c.sample = if step.sample == 0 { inst.sample } else { step.sample };
            (c.restart, c.arp_pitch, c.arp_volume) = (0, 0, 0);
            for (fx, arg) in step.effects {
                if fx == 6 { arp_restart(c) } else { arp_command(c, fx, arg) }
            }
            c.arp_on &= !ARP_FIXED;
            if step.note == 0 {
                return;
            }
            arp_note(c, step);
            c.arp_pitch_by = 0;
            if std::mem::take(&mut c.arp_wait) {
                if step.sample != 0 {
                    (c.own_sample, c.arp_on) = (step.sample, c.arp_on | ARP_SAMPLE);
                }
                self.begin_note(i);
                return;
            }
            if c.restart & BY_ARP != 0 {
                c.arp_on |= ARP_NOTE;
                if step.sample != 0 {
                    (c.own_sample, c.arp_on) = (step.sample, c.arp_on | ARP_SAMPLE);
                }
                self.begin_note(i);
                return;
            }
            let (semi_tone, fine_tune);
            if step.sample == 0 {
                (semi_tone, fine_tune) = (inst.semi_tone, inst.fine_tune);
            } else {
                c.play |= START;
                let n = usize::from(step.sample);
                let Some(s) = self.song.samples.get(n) else { return };
                (semi_tone, fine_tune) = (s.semi_tone, s.fine_tune);
                if s.kind != 0 {
                    c.kind = if inst.kind == 0 { 3 } else { inst.kind };
                    wave_places(c, inst.length, Place { sample: n, at: 0 });
                } else {
                    c.kind = 0;
                    (c.wave, c.wave_words) = (Some(Place { sample: n, at: 0 }), s.length);
                    (c.repeat, c.repeat_words) = (Some(Place { sample: n, at: s.repeat_start }).filter(|_| s.repeat_length != 0), s.repeat_length);
                }
                c.effects2 = inst.effects2;
                c.only_waveforms();
            }
            c.semi_tone = semi_tone << 5;
            if c.play & TUNED == 0 {
                c.fine_tune = fine_tune;
            }
            return;
        }
    }

    fn begin_note(&mut self, i: usize) {
        let Some(inst) = self.instrument(i) else { return };
        let c = &mut self.channels[i];
        if c.arp_wait {
            return;
        }
        let song = self.song;
        let own = song.samples.get(usize::from(c.own_sample)).filter(|_| c.own_sample != 0);
        let mut borrowed = None;
        let forced = c.restart & (BY_TRACK | BY_ARP) != 0;
        let sounds = forced || c.instrument != 0 && c.slide != PORTAMENTO && c.note != 0;
        if forced {
            c.sample = inst.sample;
        } else if c.instrument != 0 && !sounds {
            c.volume[0] = inst.volume.wrapping_mul(16);
        } else if sounds {
            if c.arp_on & ARP_SAMPLE != 0 {
                let Some(s) = own else { return };
                borrowed = Some(s);
            } else {
                c.sample = inst.sample;
            }
        }
        let (semi_tone, fine_tune) = borrowed.map_or((inst.semi_tone, inst.fine_tune), |s| (s.semi_tone, s.fine_tune));
        if sounds {
            let n = usize::from(if borrowed.is_some() { c.own_sample } else { inst.sample });
            if n == 0 || n >= song.samples.len() {
                return;
            }
            let place = Place { sample: n, at: if borrowed.is_some() { 0 } else { usize::from(inst.start) * 2 } };
            if !inst.transposes {
                c.transpose = 0;
            }
            let held = c.has(HOLD).then_some(c.flags1 & HOLD_SUSTAIN);
            c.flags1 = held.map_or(inst.flags1, |h| inst.flags1 & !HOLD_SUSTAIN | h);
            (c.flags2, c.effects1, c.effects2) = (inst.flags2, inst.effects1, inst.effects2);
            c.kind = if borrowed.is_some_and(|s| s.kind == 0) { 0 } else { inst.kind };
            if c.kind != 0 {
                wave_places(c, inst.length, place);
            } else {
                let length = borrowed.map_or(inst.length, |s| s.length);
                let offset = if c.offsets { u16::from(c.offset) << 7 } else { 0 };
                let skip = if offset < length { offset } else { 0 };
                c.wave = Some(Place { at: place.at + usize::from(skip) * 2, ..place });
                c.wave_words = if offset < length { length - offset } else { 1 };
                let (at, words) = borrowed.map_or((usize::from(inst.repeat_start) * 2, inst.repeat_length), |s| (s.repeat_start, s.repeat_length));
                let looped = borrowed.is_some() || inst.effects1 & LOOPED != 0;
                (c.repeat, c.repeat_words) = if looped { (Some(Place { at, ..place }), words) } else { (None, 0) };
            }
            if c.restart == 0 {
                c.volume[0] = inst.volume.wrapping_mul(16);
            }
        }

        let mut volume = i32::from(c.set_volume.unwrap_or(c.volume[0]));
        if c.adds {
            volume = (volume + i32::from(c.volume_slide.add)).clamp(0, FULL);
        }
        c.set_all(volume as u16);
        if c.slide == PORTAMENTO {
            return;
        }
        if inst.slide != 0 && c.note != 0 {
            c.slide_speed = u16::from(inst.slide);
            c.slide_to = i16::from(c.note) << 5;
            // The pitch may be below 0 already.
            c.slide_down = c.slide_to.wrapping_sub(c.pitch.wrapping_add(c.slide_by) as i16) < 0;
            if std::mem::replace(&mut c.slide_instrument, true) {
                self.start(i, inst);
                return;
            }
        }
        if c.arp_on & ARP_NOTE != 0 {
            c.arp_on &= !ARP_NOTE;
        } else {
            if c.note == 0 {
                return;
            }
            c.pitch = u16::from(c.note) << 5;
            (c.arp_volume, c.arp_pitch, c.arp_pitch_by) = (0, 0, 0);
        }
        c.semi_tone = semi_tone << 5;
        if c.play & TUNED == 0 {
            c.fine_tune = fine_tune;
        }
        (c.pt_by, c.slide_by, c.pt_vibrato_note, c.vibrato_note) = (0, 0, 0, 0);
        (c.tremolo.pt_at, c.vibrato.pt_at, c.pt_add, c.pitch_add) = (0, 0, 0, 0);
        if c.instrument != 0 || c.restart & (BY_TRACK | BY_ARP) != 0 {
            self.start(i, inst);
        }
    }

    /// Sets everything going that moves by itself.
    fn start(&mut self, i: usize, inst: &Instrument) {
        let c = &mut self.channels[i];
        if c.slide != PORTAMENTO && !c.arp_wait {
            c.play |= START;
            if c.vibrato.on == 0 && c.has(VIBRATO) {
                c.vibrato.begin(&inst.vibrato);
            }
            if c.tremolo.on == 0 && c.has(TREMOLO) {
                c.tremolo.begin(&inst.tremolo);
            }
            if c.has(ENVELOPE) {
                (c.envelope_at, c.envelope) = (0, inst.envelope);
            }
            let (f1, f2, who) = (c.flags1, c.flags2, c.instrument);
            if c.effects2 & PHASE != 0 {
                c.phase_kind = inst.phase_kind;
                c.phase.begin(&inst.phase, f1 & PHASE_STEP != 0, f1 & PHASE_KEEP != 0, who);
            }
            c.boost = inst.boost;
            if c.effects2 & RESONANCE != 0 {
                c.resonance_amp = inst.resonance_amp;
                c.resonance_fresh |= c.resonance.begin(&inst.resonance, f2 & RESONANCE_STEP != 0, f2 & RESONANCE_KEEP != 0, who);
            }
            if c.effects2 & FILTER != 0 {
                c.sharp = inst.sharp;
                c.filter_fresh |= c.filter.begin(&inst.filter, f1 & FILTER_STEP != 0, f1 & FILTER_KEEP != 0, who);
            }
            if c.effects2 & MIX != 0 {
                c.mix_wave = inst.mix_wave;
                c.mix.begin(&inst.mix, f2 & MIX_STEP != 0, f2 & MIX_KEEP != 0, who);
            }
            if c.effects2 & TRANSFORM != 0 {
                c.transform_waves[0] = inst.sample;
                c.transform_waves[1..].copy_from_slice(&inst.transform_waves);
                c.transform.begin(&inst.transform, f1 & TRANSFORM_STEP != 0, f1 & TRANSFORM_KEEP != 0, who);
            }
            if c.has(WINDOW) {
                if inst.kind != 0 || inst.window.length == 0 {
                    c.effects1 &= !WINDOW;
                } else {
                    self.start_window(i, inst);
                }
            }
        }
        self.channels[i].only_waveforms();
    }

    fn start_window(&mut self, i: usize, inst: &Instrument) {
        let c = &mut self.channels[i];
        let (w, m) = (&inst.window, &mut c.window);
        let (step, keep) = (c.flags2 & WINDOW_STEP != 0, c.flags2 & WINDOW_KEEP != 0);
        if step {
            (m.rate, m.turns) = (w.turns as i8, 0);
        } else {
            m.turns = w.turns as i16;
        }
        let mut fresh = true;
        if step || keep {
            fresh = std::mem::replace(&mut m.owner, c.instrument) != c.instrument;
            if !fresh {
                c.play &= !START;
            }
        } else {
            m.owner = 0;
        }
        if fresh {
            m.sample = usize::from(inst.sample);
            (m.value, m.saved) = (w.start, w.start);
            m.most = self.song.samples.get(m.sample).map_or(0, |s| s.length.wrapping_sub(w.length));
            (m.length, m.repeat, m.repeat_end, m.wait) = (w.length, w.repeat, w.repeat_end, w.wait);
            m.step = if w.start > w.repeat { -i32::from(w.step) } else { i32::from(w.step) };
        }
        (m.delay, m.waited) = (w.delay as i16, 0);
        let at = Some(Place { sample: m.sample, at: usize::from(m.saved) * 2 });
        (c.wave, c.repeat, c.wave_words, c.repeat_words) = (at, at, m.length, m.length);
    }

    fn effects(&mut self, i: usize) {
        self.channels[i].shaped = None;
        self.channels[i].window_ends = false;
        if self.channels[i].play & START == 0 {
            let c = &mut self.channels[i];
            c.slide_volumes(&mut self.master);
            c.slide_note();
            self.run_arp(i);
            let c = &mut self.channels[i];
            c.run_vibrato();
            c.run_tremolo();
        }
        let c = &mut self.channels[i];
        c.run_envelope();
        run_window(c);
        self.shape(i);
        let c = &mut self.channels[i];
        if !c.arp_wait {
            c.note = 0;
        }
        c.play &= START;
    }

    /// Bytes of a waveform, silence where there are none.
    fn wave(&self, p: Place, n: usize) -> Wave {
        let data = self.song.samples.get(p.sample).map_or(&[][..], |s| &s.data);
        let mut out = [0; 256];
        for (to, from) in out[..n].iter_mut().zip(data.get(p.at..).unwrap_or_default()) {
            *to = *from;
        }
        out
    }

    fn segment(&self, p: Place, bytes: usize) -> Option<Segment> {
        let have = self.song.samples.get(p.sample)?.data.len().checked_sub(p.at)?;
        let len = have.min(bytes);
        (len > 0).then_some(Segment { sample: p.sample, start: p.at, len })
    }

    /// The five effects that make a new waveform each tick.
    fn shape(&mut self, i: usize) {
        let c = &self.channels[i];
        let n = usize::from(c.repeat_words) * 2;
        let Some(base) = c.repeat.and_then(|p| self.segment(p, n)) else {
            self.channels[i].shape = None;
            return;
        };
        let mut made = Shape::plain(base);
        if c.effects2 != 0 && n <= 256 && n >= 16 {
            // Every waveform is followed by its octaves.
            let octave = match n { 256 => 0, 128 => 256, 64 => 384, 32 => 448, _ => 480 };
            let mut x = self.wave(Place { sample: base.sample, at: base.start }, n);
            let song = self.song;
            let other = |k: u8| song.samples.get(usize::from(k)).filter(|_| k != 0).map(|s| Place { sample: usize::from(k), at: s.repeat_start + octave });
            let c = &mut self.channels[i];
            let (f1, f2, note) = (c.flags1, c.flags2, c.note != 0);
            let mut blend = None;
            if c.effects2 & TRANSFORM != 0 {
                let v = c.transform.next(f1 & TRANSFORM_STEP != 0, f1 & TRANSFORM_KEEP != 0, note, false, false, 0, 510);
                let v2 = i32::from(v >> 1);
                let k = ((v2 - 1).max(0) / 256).min(5) as usize;
                let waves = c.transform_waves;
                if let (Some(from), Some(to)) = (other(waves[k]), other(waves.get(k + 1).copied().unwrap_or(0))) {
                    blend = Some(((k > 0).then_some(from), to, v2 - k as i32 * 256, f32::from(v) / 512.0 - k as f32));
                }
            }
            if let Some((from, to, factor, amount)) = blend {
                if let Some(to_part) = self.segment(to, n) {
                    let a = from.map_or(x, |p| self.wave(p, n));
                    x = shape::blend(&a, &self.wave(to, n), factor, n);
                    made.blend = Some(Blend { from: from.and_then(|p| self.segment(p, n)), to: to_part, amount });
                }
            }
            let c = &mut self.channels[i];
            if c.effects2 & PHASE != 0 {
                let v = c.phase.next(f1 & PHASE_STEP != 0, f1 & PHASE_KEEP != 0, note, false, true, 2, 512);
                let part = (usize::from(v) * n).div_ceil(512);
                let fill = f1 & PHASE_FILL != 0;
                x = shape::warp(&x, part, n, c.phase_kind, fill);
                if part < n && part > 0 {
                    let plain = [0.0, 0.25, 0.5, 0.75][usize::from(c.phase_kind) % 4];
                    let drift = if c.phase_kind % 2 == 1 { 1.0 / n as f32 } else { 0.0 };
                    made.warp = Some(Warp { part: glided(v, part, n, c.phase.moves, 0.5), bytes: part as u16, plain, fill, drift });
                }
            }
            if c.effects2 & MIX != 0 {
                let v = c.mix.next(f2 & MIX_STEP != 0, f2 & MIX_KEEP != 0, note, f2 & MIX_ONE_WAY != 0, false, 0, 510);
                let shift = usize::from(v) * n / 512;
                let loud = c.boost & MIX_LOUD != 0;
                let place = other(c.mix_wave);
                let with = if f2 & MIX_BEFORE != 0 { With::Before } else { place.and_then(|p| self.segment(p, n)).map_or(With::Itself, With::Other) };
                let source = match with {
                    With::Before => None,
                    With::Itself => Some(x),
                    With::Other(_) => place.map(|p| self.wave(p, n)),
                };
                let c = &mut self.channels[i];
                let wraps = shape::mix(&x, source.as_ref(), &mut c.mixed, shift, n, loud);
                x = c.mixed;
                made.mix = Some(Mix { with, shift: glided(v, shift, n, c.mix.moves, -0.5), bytes: shift as u16, gain: if loud { 1.0 } else { 0.5 }, wraps });
            }
            let c = &mut self.channels[i];
            if c.effects2 & RESONANCE != 0 {
                let v = c.resonance.next(f2 & RESONANCE_STEP != 0, f2 & RESONANCE_KEEP != 0, note, false, false, 0, 510);
                let fresh = std::mem::take(&mut c.resonance_fresh);
                made.resonance = Some(shape::resonance(&mut x, n, v, c.resonance_amp, &mut c.resonance_last, fresh, c.boost & RESONANCE_LOUD != 0));
            }
            if c.effects2 & FILTER != 0 {
                let v = c.filter.next(f1 & FILTER_STEP != 0, f1 & FILTER_KEEP != 0, note, false, false, 0, 510);
                let fresh = std::mem::take(&mut c.filter_fresh);
                made.filter = Some(shape::filter(&mut x, n, v, c.sharp, &mut c.filter_last, fresh, c.boost & FILTER_LOUD != 0));
            }
            if made != Shape::plain(base) || c.effects2 & PHASE != 0 {
                c.shaped = Some(x);
            }
        }
        self.channels[i].shape = Some(made);
    }

    fn output(&mut self, i: usize, master: u16) -> Voice {
        // Eight voices are mixed by the processor, by slightly different rules.
        let mixed = self.channels.len() > 4;
        let c = &mut self.channels[i];
        let level = |v: u32| (v * u32::from(c.channel_volume) / 1024 * u32::from(master) / 16_384).min(64) as u16;
        let fine = c.fine / 1024.0 * f32::from(c.channel_volume) / 1024.0 * f32::from(master) / 1024.0;
        let mut v = Voice {
            period: c.period,
            volume: level(u32::from(c.volume[2])),
            fine_volume: fine.min(1.0),
            trigger: None,
            repeat: Loop::Keep,
            wave: [0; 256],
            shape: None,
            moving: c.has(WINDOW),
            instrument: u32::from(c.playing),
        };
        let waveform = c.kind != 0 || c.has(WINDOW);
        let starts = c.play & START != 0;
        if v.moving && !starts {
            // A window has its own length, also when only the instrument has changed.
            c.repeat_words = c.window.length;
        }
        let len = usize::from(c.repeat_words) * 2;
        let changed = starts && std::mem::replace(&mut c.last_sample, c.sample) != c.sample;
        c.play &= !START;
        if c.shaped.is_some() {
            v.shape = c.shape;
        }
        let (wave, words, repeat, shaped, kind, ends) = (c.wave, c.wave_words, c.repeat, c.shaped.is_some(), c.kind, c.window_ends);
        if starts && (kind == 0 || changed || mixed) {
            v.trigger = if waveform && shaped { Some(Trigger::Shaped { len: len.min(256) }) } else { wave.and_then(|p| self.segment(p, usize::from(words) * 2)).map(Trigger::Sample) };
        }
        let c = &mut self.channels[i];
        if let Some(x) = c.shaped.filter(|_| len <= 256) {
            c.own[..len].copy_from_slice(&x[..len]);
        }
        v.wave = c.own;
        c.started |= v.trigger.is_some();
        // The hardware is only told what to loop when a note starts or a window moves. A new
        // waveform is heard without that if the voice's own one is playing already. The mixer
        // looks every time it gets to the end.
        let told = starts || v.moving || mixed;
        if told || ends {
            c.on_own = if shaped && !ends { len } else { 0 };
        }
        if !c.started {
            v.trigger = None;
        } else if ends {
            v.repeat = Loop::Silence;
        } else if shaped && c.on_own != 0 {
            v.repeat = Loop::Shaped { len: c.on_own };
            if c.on_own != len {
                // The Amiga writes a waveform of another length into the one that it is playing.
                // Only the bytes show it.
                v.shape = None;
            }
        } else if told {
            v.repeat = match repeat.filter(|_| len > 0).and_then(|p| self.segment(p, len)) {
                Some(s) => Loop::To(s),
                None if v.trigger.is_some() => Loop::Silence,
                None => Loop::Keep,
            };
        }
        if mixed {
            let c = &mut self.channels[i];
            if v.trigger.is_some() {
                c.repeats = c.effects1 & (LOOPED | WINDOW) != 0;
            }
            c.repeats &= !ends;
            if !c.repeats {
                v.repeat = Loop::Silence;
            }
        }
        v
    }
}

/// Adds to or takes from a volume at once.
fn nudge(s: &mut Slide, volume: u16, by: u16, down: bool) -> u16 {
    if by != 0 {
        s.add = by as i16;
    }
    let (v, by) = (i32::from(volume), i32::from(s.add));
    if down { (v - by).max(0) as u16 } else { (v + by).min(FULL) as u16 }
}

fn arp_command(c: &mut Channel, fx: u8, arg: u8) {
    match fx {
        1 | 2 => {
            c.arp_pitch = fx;
            if arg != 0 {
                c.arp_pitch_speed = u16::from(arg);
                c.arp_pitch_to = if fx == 1 { TOP_NOTE } else { 0 };
            }
        }
        3 => {
            c.restart |= ARP_VOLUME;
            c.set_all((u16::from(arg) << 4).min(FULL as u16));
        }
        4 | 5 => {
            c.arp_volume = fx;
            if arg != 0 {
                c.arp_volume_speed = u16::from(arg);
            }
        }
        _ => {}
    }
}

fn arp_note(c: &mut Channel, step: Step) {
    let note = if step.note < 0 { step.note.wrapping_add(61).wrapping_add(c.arp_note as i8) } else { step.note };
    if step.note > 0 {
        c.arp_on |= ARP_FIXED;
    }
    c.arp_base = (i16::from(note) << 5) as u16;
    c.pitch = c.arp_base;
}

fn arp_restart(c: &mut Channel) {
    c.restart |= BY_ARP;
    if c.flags1 & PHASE_KEEP != 0 {
        c.phase.owner = 0;
    }
    // The Amiga looks at the wrong flags for these two.
    if c.flags1 & PHASE_STEP != 0 {
        c.resonance.owner = 0;
    }
    if c.flags1 & HOLD_SUSTAIN != 0 {
        c.mix.owner = 0;
    }
    if c.flags1 & FILTER_KEEP != 0 {
        c.filter.owner = 0;
    }
    if c.flags1 & TRANSFORM_KEEP != 0 {
        c.transform.owner = 0;
    }
    if c.flags2 & WINDOW_KEEP != 0 {
        c.window.owner = 0;
    }
}

/// Where in the waveform a sweep at `v` of 512 is. The Amiga rounds to whole bytes, always the
/// same way, by half a byte `off` on average. A sweep that stands still or moves by whole bytes is
/// as the Amiga has it; any other glides, along the middle of the Amiga's steps.
fn glided(v: u16, byte: usize, n: usize, moves: u16, off: f32) -> f32 {
    let whole = usize::from(moves) * n % 512 == 0;
    if whole { byte as f32 / n as f32 } else { (f32::from(v) / 512.0 + off / n as f32).clamp(0.0, 1.0) }
}

fn wave_places(c: &mut Channel, words: u16, start: Place) {
    // Kinds 1 to 5 are 16 to 256 bytes.
    let (skip, shift) = [(0, 0), (480, 4), (448, 3), (384, 2), (256, 1), (0, 0)][usize::from(c.kind.min(5))];
    let at = Some(Place { at: start.at + skip, ..start });
    let words = words >> shift;
    (c.wave, c.repeat, c.wave_words, c.repeat_words) = (at, at, words, words);
}

fn run_window(c: &mut Channel) {
    if !c.has(WINDOW) {
        return;
    }
    let (step, keep, note) = (c.flags2 & WINDOW_STEP != 0, c.flags2 & WINDOW_KEEP != 0, c.note != 0);
    let m = &mut c.window;
    let sample = m.sample;
    let place = |at: u16| Some(Place { sample, at: usize::from(at) * 2 });
    if !step {
        m.delay = m.delay.wrapping_sub(1);
        if m.delay >= 0 {
            c.repeat = place(m.saved);
            return;
        }
        m.delay = 0;
        if m.wait != 0 {
            m.waited -= 1;
            if m.waited >= 0 {
                return;
            }
            m.waited = m.wait as i16;
        }
        m.saved = m.value;
        m.advance();
    } else {
        if note {
            m.saved = m.value;
        }
        if keep || note {
            m.advance();
        }
    }
    let shown = m.saved;
    if step {
        m.delay = m.delay.wrapping_sub(1);
        if m.delay < 0 {
            m.delay = 0;
            let mut go = true;
            if m.wait != 0 {
                m.waited -= 1;
                go = m.waited < 0;
                if go {
                    m.waited = m.wait as i16;
                }
            }
            if go {
                let to = i32::from(m.saved) + i32::from(m.rate) * m.step.abs();
                m.saved = if m.rate < 0 { to.max(0) } else { to.min(i32::from(m.most)) } as u16;
            }
        }
    }
    c.repeat = place(shown);
    if m.turns < 0 && c.effects1 & WINDOW_STOP != 0 {
        c.effects1 &= !WINDOW;
        c.window_ends = true;
    }
}
