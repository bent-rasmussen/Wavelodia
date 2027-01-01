//! Plays a song tick by tick, after dig.c, digread.c, digamg.c, digadl.c and digcmd.c in st3play: Scream Tracker 3.21
//! with all its ways.
//!
//! Many of them are mistakes that songs have come to rely on. They are kept, and most have a note here.
use super::fm::{self, Driver, Key, Tone};
use super::gus::{self, Ultrasound};
use super::load::{CHANNELS, COLUMNS, Card, FM, Kind, NO_LOOP, ROWS, SLOTS, Song, flag, is_sample};
use super::sb::{self, SoundBlaster};
use super::slot::{AGAIN, Out, Slot};
use super::tables::{C2, FINE, OCTAVES, PERIODS, TIMES, wave};
use super::{bank, tables};
use crate::Audible;
use crate::chips::opl;
use crate::formats::tracker::{BESIDE_SYNTH, Place, Tracker, Voice};
use std::collections::HashSet;
use std::sync::Arc;

/// A second in the periods of an Amiga, as it was thought to be.
const CLOCK: u32 = 14_317_056;
const NONE: u8 = 255;
const OFF: u8 = 254;
const LOUDEST: i8 = 63;
/// The shortest period for those that do not end at 64. With less, the card could not keep up.
const SHORTEST: i16 = 16;
/// Voices more than a card had, for those who may have them.
const SPARE: usize = 64;
/// Orders that are not patterns.
const SKIP: u8 = 254;
const END: u8 = 255;
/// Instruments up to here were known to the program, there or not.
const KNOWN: u8 = 99;
/// Hz of the timer in a PC, and what the program thought it was.
const TIMER: f64 = 157_500_000.0 / 132.0;
const TIMER_THOUGHT: i32 = 1_193_180;

/// A command is a letter.
const fn cmd(letter: u8) -> u8 {
    letter - 64
}
const D: u8 = cmd(b'D');
const E: u8 = cmd(b'E');
const F: u8 = cmd(b'F');
const G: u8 = cmd(b'G');
const H: u8 = cmd(b'H');
const I: u8 = cmd(b'I');
const J: u8 = cmd(b'J');
const K: u8 = cmd(b'K');
const L: u8 = cmd(b'L');
const Q: u8 = cmd(b'Q');
const N: u8 = cmd(b'N');
const O: u8 = cmd(b'O');
const P: u8 = cmd(b'P');
const R: u8 = cmd(b'R');
const S: u8 = cmd(b'S');
const U: u8 = cmd(b'U');
const W: u8 = cmd(b'W');

/// What a slide of the volume comes together with.
#[derive(Clone, Copy, PartialEq, Eq)]
enum With {
    Nothing,
    Tone,
    Vibrato,
}

#[derive(Debug, Clone, Default)]
struct Channel {
    /// Lowest bit: has had a note in the last row. Highest: something has changed.
    used: u8,
    note: u8,
    ins: u8,
    vol: u8,
    cmd: u8,
    info: u8,
    last_ins: u8,
    last_note: u8,
    /// Most commands share one memory: the first one. In other trackers they have some of their own.
    last_info: [u8; 12],
    /// Which of them the command of this row has.
    memory: usize,
    last_vibrato: u8,
    last_slide: u8,
    /// Now, and what it goes back to.
    volume: i8,
    own_volume: i8,
    period: i16,
    own_period: i16,
    goal: i16,
    c2: u32,
    offset: u16,
    last_offset: u16,
    glissando: bool,
    waves: u8,
    wave_at: i16,
    tremor: u8,
    tremor_on: bool,
    again: u8,
    cut: u8,
    delay: u8,
    saving: u8,
    /// A volume and a place that Scream Tracker did not have.
    loud: u8,
    place: Option<u8>,
    /// How many times 65536 points further on a sample begins.
    high: u32,
}

enum Cards {
    SoundBlaster(SoundBlaster),
    Ultrasound(Ultrasound),
}

pub struct Replayer {
    song: Arc<Song>,
    channels: Vec<Channel>,
    slots: Vec<Slot>,
    card: Cards,
    fm: Driver,
    tones: Vec<Tone>,
    shots: Vec<Option<(usize, opl::Shot)>>,
    voices: Vec<Option<Voice>>,
    out: Out,
    synth: Vec<i16>,
    /// Each channel of the synthesizer on its own.
    solo: Vec<Vec<f32>>,
    mute: bool,
    /// Plays what was meant, and not only what Scream Tracker could.
    free: bool,
    columns: [u8; COLUMNS],
    /// The rate the program counted with.
    thought: u32,
    /// Lengths of a tick in frames of the card and of the synthesizer, in 2^32 parts, and what is left of the last ones.
    length: [u64; 2],
    rest: [u64; 2],
    /// Highest and lowest pitch.
    limits: [i16; 2],
    order: i16,
    pattern: usize,
    row: i16,
    /// Where in the pattern it reads on.
    at: Option<usize>,
    count: u8,
    speed: u8,
    global: u16,
    random: u16,
    delay: i8,
    loop_row: i16,
    loop_count: i8,
    loop_to: Option<i16>,
    /// 1 to go on with the next pattern, 255 to stop.
    leave: u8,
    leave_to: Option<i16>,
    start_row: u8,
    /// The last channel that is looked at for commands.
    last: usize,
    place: Place,
    loops: u32,
    seen: HashSet<(i16, i16, i16, i8)>,
}

fn period(note: u8) -> u16 {
    if note == OFF { 0 } else { (u32::from(PERIODS[usize::from(note & 15)]) >> (OCTAVES[usize::from(note >> 4)] & 31)) as u16 }
}

/// Where it was asked for one rate, it becomes the pitch for another.
fn scaled(c2: u32, period: u16) -> u16 {
    let v = u32::from(period) * C2;
    if v >> 16 >= c2 { 32_767 } else { (v / c2).min(32_767) as u16 }
}

/// The nearest half tone. B was forgotten.
fn half_tone(c2: u32, period: u16) -> u16 {
    let v = u64::from(period) * u64::from(c2) & if c2 > 0xffff { u64::MAX } else { 0xffff_ffff };
    if v >> 16 >= C2.into() {
        return period;
    }
    let v = (v / u64::from(C2)) as u32;
    let mut octave = 0u32;
    while octave < 15 && ((u32::from(PERIODS[12]) + u32::from(PERIODS[11])) >> 1) >> octave >= v {
        octave += 1;
    }
    let far = |i: &usize| ((PERIODS[*i] as i16) >> octave).wrapping_sub(v as i16).wrapping_abs();
    let note = (0..11).filter(|i| far(i) < 32_767).min_by_key(far).unwrap_or(0);
    let v = u32::from(self::period((octave << 4) as u8 | note as u8)) * C2;
    if v >> 16 >= c2 { period } else { (v / c2) as u16 }
}

impl Channel {
    fn recall(&mut self) {
        if self.info == 0 {
            self.info = self.last_info[self.memory];
        }
    }

    /// The value of a vibrato: each half that is missing is what it was.
    fn recall_vibrato(&mut self) {
        if self.info == 0 {
            self.info = self.last_vibrato;
        }
        if self.info & 0xf0 == 0 {
            self.info |= self.last_vibrato & 0xf0;
        }
        self.last_vibrato = self.info;
    }

    /// How far a wave of this kind is out, and moves it on.
    fn swing(&mut self, kind: u8, speed: u8, random: u16) -> i32 {
        let mut at = self.wave_at;
        if kind >= 4 {
            at &= 127;
        } else if at & 128 != 0 {
            at = 0;
        }
        let v = wave(kind & 3, at as usize >> 1);
        if kind & 3 == 3 {
            at += (random & 30) as i16;
        }
        self.wave_at = at + (i16::from(speed) << 1) & 126;
        v.into()
    }
}

/// Which memory a command has in trackers that do not share one among all of them.
fn memory(cmd: u8) -> usize {
    match cmd {
        D | K | L => 1,
        E | F => 2,
        I => 3,
        Q => 4,
        S => 5,
        J => 6,
        N => 7,
        P => 8,
        R => 9,
        W => 10,
        // Nothing comes back from here.
        _ => 11,
    }
}

/// What can happen to a channel outside of the row it is in.
fn faded(v: i8) -> i8 {
    v.clamp(0, LOUDEST)
}

impl Replayer {
    /// As it was on the card it was made for.
    pub fn new(song: Arc<Song>) -> Self {
        Self::make(song, false)
    }

    /// As it was meant: everything that a program and a card of the time had no room for, or no mind for, is there too.
    /// Only for voices, not for what is mixed.
    pub fn free(song: Arc<Song>) -> Self {
        Self::make(song, true)
    }

    fn make(song: Arc<Song>, free: bool) -> Self {
        let (card, thought) = match song.card {
            Card::SoundBlaster => (Cards::SoundBlaster(SoundBlaster::new(&song)), sb::thought(song.stereo)),
            Card::Ultrasound => (Cards::Ultrasound(Ultrasound::new(&song, if free { SPARE } else { 0 })), gus::THOUGHT),
        };
        let columns = if free { song.apart } else { song.columns };
        // Each of them counts when the Ultrasound looks for a voice.
        let count = if free { SLOTS } else { CHANNELS };
        let mut slots = vec![Slot::default(); count];
        for (c, slot) in slots.iter_mut().enumerate().take(FM) {
            // Everyone who writes this table has a column in mind, but the program takes it for a channel.
            slot.pan = song.pans[c];
        }
        if free {
            for (i, c) in columns.iter().enumerate().filter(|(_, c)| is_sample(usize::from(**c))) {
                let Some(slot) = slots.get_mut(usize::from(*c)) else { continue };
                let kind = usize::from(song.columns[i]);
                let pan = song.pans[i];
                slot.pan = pan;
                slot.place = Some(pan.map_or(gus::usual(kind & 15, song.stereo) as f32, f32::from));
            }
        }
        let out = Out { mixed: Vec::new(), alone: vec![Vec::new(); song.channels()], heard: Audible::ALL };
        let mut r = Self {
            channels: vec![Channel { loud: 64, ..Channel::default() }; count],
            slots,
            card,
            fm: Driver::new(),
            tones: vec![Tone { moved: true, ..Tone::default() }; opl::CHANNELS],
            shots: Vec::new(),
            voices: Vec::new(),
            out,
            synth: Vec::new(),
            solo: vec![Vec::new(); opl::CHANNELS],
            mute: false,
            free,
            columns,
            thought,
            length: [0; 2],
            rest: [0; 2],
            limits: if song.flags & flag::AMIGA != 0 { [453, 3424] } else { [if free && song.others { SHORTEST } else { 64 }, 32_767] },
            order: 0,
            pattern: 0,
            row: 0,
            at: None,
            count: 0,
            speed: song.speed.max(1),
            global: 0,
            random: 0,
            delay: 0,
            loop_row: 0,
            loop_count: 0,
            loop_to: None,
            leave: 0,
            leave_to: None,
            start_row: 0,
            last: 1,
            place: Place::default(),
            loops: 0,
            seen: HashSet::new(),
            song,
        };
        if r.song.speed == 0 {
            // It began with this.
            r.speed = 6;
        }
        r.set_tempo(125);
        if !(r.others() && r.song.tempo < 32) {
            r.set_tempo(r.song.tempo);
        }
        // The first versions wrote nothing there, and played it all the same.
        r.set_global(if free && r.song.global == 0 && r.song.made_with < 0x1320 { 64 } else { r.song.global });
        r.next_order();
        r
    }

    /// Whether it plays what somebody else has written, as they would.
    fn others(&self) -> bool {
        self.free && self.song.others
    }

    fn set_tempo(&mut self, tempo: u8) {
        let tempo = i32::from(tempo.max(1));
        let hz = match self.song.card {
            Card::SoundBlaster if tempo <= 32 => return,
            // It counted frames, and they were longer than it thought.
            Card::SoundBlaster => (if self.free { self.thought.into() } else { self.rate() }) / f64::from(self.thought as i32 * 125 / (tempo * 50)),
            // Slower than this, the timer could not go.
            Card::Ultrasound => TIMER / f64::from(TIMER_THOUGHT / (tempo * 50 / 125).max(19)),
        };
        self.length = [self.rate(), opl::RATE].map(|rate| (rate / hz * 2f64.powi(32) + 0.5) as u64);
    }

    fn set_global(&mut self, v: u8) {
        self.global = u16::from(v.min(64)) << 2;
    }

    /// For all that is heard, or only for what comes: Scream Tracker did not come back to the others.
    fn change_global(&mut self, v: u16) {
        self.global = v.min(256);
        if self.others() {
            (0..self.channels.len()).for_each(|c| self.set_volume(c));
        }
    }

    fn set_volume(&mut self, c: usize) {
        let ch = &mut self.channels[c];
        ch.used |= 128;
        let slot = &mut self.slots[c];
        slot.volume = (u16::from(ch.volume as u8) * self.global >> 8) as u8;
        slot.loud = f32::from(ch.volume.min(LOUDEST)) / f32::from(LOUDEST) * f32::from(self.global) / 256.0 * f32::from(ch.loud) / 64.0;
    }

    fn set_pitch(&mut self, c: usize) {
        // The Ultrasound works out its own step from what the program thought its rate was.
        let rate = match self.song.card {
            Card::SoundBlaster => self.rate(),
            Card::Ultrasound => self.thought.into(),
        };
        let (ch, slot) = (&mut self.channels[c], &mut self.slots[c]);
        let (amiga, [low, high]) = (self.song.flags & flag::AMIGA != 0, self.limits);
        ch.used |= 128;
        if amiga {
            if ch.own_period as u16 > high as u16 {
                ch.own_period = high;
            }
            ch.own_period = ch.own_period.max(low);
        }
        let mut period = ch.period;
        if period as u16 > high as u16 {
            period = high;
        }
        let tone = fm::channel(c).map(|n| &mut self.tones[n]);
        if period == 0 {
            (slot.speed, slot.hz) = (0, 0.0);
            if let Some(t) = tone {
                (t.key, t.moved) = (Key::Off, true);
            }
            return;
        }
        period = period.max(low);
        if amiga {
            ch.period = period;
        }
        let hz = CLOCK / u32::from(period as u16);
        slot.hz = f64::from(CLOCK) / f64::from(period);
        slot.speed = if self.free { (slot.hz / rate * 65_536.0) as u32 } else { ((u64::from(hz) << 16) / u64::from(self.thought)) as u32 };
        if let Some(t) = tone {
            (t.hz, t.moved) = (hz, true);
        }
    }

    // What digread.c does: from patterns to notes.

    fn next_order(&mut self) {
        // There is at least one pattern to be played.
        loop {
            let order = self.song.orders.get(self.order as usize).copied().unwrap_or(END);
            self.order += 1;
            match order {
                SKIP => {}
                END => self.order = 0,
                pattern => {
                    self.pattern = pattern.into();
                    break;
                }
            }
        }
        self.at = None;
        self.row = i16::from(std::mem::take(&mut self.start_row));
        (self.random, self.loop_row, self.loop_to) = (0, -1, None);
    }

    fn seek(&self, pattern: &[u8]) -> usize {
        let mut at = 0;
        for _ in 0..self.row {
            while let Some(&b) = pattern.get(at) {
                at += 1;
                if b == 0 {
                    break;
                }
                at += usize::from(b >> 5 & 1) * 2 + usize::from(b >> 6 & 1) + usize::from(b >> 7) * 2;
            }
        }
        at
    }

    fn read_row(&mut self) {
        for ch in &mut self.channels {
            (ch.note, ch.vol, ch.ins, ch.cmd, ch.info) = (NONE, NONE, 0, 0, 0);
        }
        let song = self.song.clone();
        let Some(pattern) = song.patterns.get(self.pattern) else { return };
        let mut at = self.at.unwrap_or_else(|| self.seek(pattern));
        let mut next = || {
            let b = pattern.get(at).copied().unwrap_or(0);
            at += 1;
            b
        };
        loop {
            let what = next();
            if what == 0 {
                break;
            }
            let [mut note, mut ins, mut vol, mut cmd, mut info] = [0; 5];
            if what & 32 != 0 {
                (note, ins) = (next(), next());
            }
            if what & 64 != 0 {
                vol = next();
            }
            if what & 128 != 0 {
                (cmd, info) = (next(), next());
            }
            let c = usize::from(self.columns[usize::from(what & 31)]);
            if self.free && song.muted[usize::from(what & 31)] {
                // It is not heard, but the song still listens to it.
                (note, ins, vol) = (NONE, 0, NONE);
                let all = matches!(cmd + 64, b'A' | b'B' | b'C' | b'T' | b'V' | b'W') || cmd == S && matches!(info >> 4, 11 | 14);
                if !all {
                    (cmd, info) = (0, 0);
                }
            }
            let Some(ch) = self.channels.get_mut(c) else { continue };
            if what & 32 != 0 {
                (ch.note, ch.ins) = (note, ins);
                if note != NONE {
                    ch.last_note = note;
                }
                if ins > 0 {
                    ch.last_ins = ins;
                }
            }
            if what & 64 != 0 {
                ch.vol = vol;
            }
            if what & 128 != 0 {
                (ch.cmd, ch.info) = (cmd, info);
            }
            self.begin(c, false);
        }
        self.at = Some(at);
    }

    fn begin(&mut self, c: usize, late: bool) {
        let ch = &mut self.channels[c];
        ch.used = 1;
        if late {
            ch.used |= 128;
        } else {
            if c > self.last {
                self.last = (c + 1).min(if c < CHANNELS { CHANNELS } else { SLOTS } - 1);
            }
            if ch.cmd == S && ch.info & 0xf0 == 0xd0 {
                return;
            }
        }
        if ch.ins > KNOWN.saturating_add(2).max(self.song.instruments.len().min(255) as u8) {
            ch.ins = 0;
        }
        if ch.vol != NONE {
            if self.free && self.song.others && (128..=192).contains(&ch.vol) {
                (ch.place, ch.vol) = (Some((u16::from(ch.vol - 128) * 255 / 64) as u8), NONE);
            } else {
                ch.vol = ch.vol.min(LOUDEST as u8);
            }
        }
        if is_sample(c) {
            self.begin_sample(c);
        } else if let Some(n) = fm::channel(c) {
            self.begin_tone(c, n);
        }
    }

    // What digamg.c does.

    fn begin_sample(&mut self, c: usize) {
        let song = self.song.clone();
        let (ch, slot) = (&mut self.channels[c], &mut self.slots[c]);
        if ch.ins > 0 {
            ch.offset = 0;
            let n = usize::from(ch.ins) - 1;
            match song.instruments.get(n).map_or(Kind::Nothing, |i| i.kind) {
                Kind::Nothing => {}
                Kind::Sample => {
                    let ins = &song.instruments[n];
                    ch.c2 = if self.free && song.others { ins.c2.min(1 << 20) } else { ins.c2.min(0xffff) };
                    ch.volume = faded(ins.volume as i8);
                    ch.own_volume = ch.volume;
                    slot.sample = Some(n).filter(|_| !ins.laid.is_empty());
                    [slot.end, slot.back] = ins.ends[usize::from(self.free)];
                    self.set_volume(c);
                }
                Kind::Fm(_) | Kind::Other => ch.last_ins = 0,
            }
        }
        let (ch, slot) = (&mut self.channels[c], &mut self.slots[c]);
        if ch.last_ins == 0 {
            return;
        }
        if ch.cmd == O {
            if ch.info != 0 {
                ch.last_offset = u16::from(ch.info) << 8;
            }
            ch.offset = ch.last_offset;
        }
        if ch.note == OFF {
            (slot.at, slot.part, slot.end, slot.back) = (1, 0, 0, NO_LOOP);
            (ch.period, ch.volume) = (0, 0);
            self.set_pitch(c);
            self.set_volume(c);
            // By mistake.
            self.channels[c].goal = -1;
        } else if ch.note != NONE {
            let slides = ch.cmd == G || ch.cmd == L;
            if !slides {
                let high = if ch.cmd == O { ch.high << 16 } else { 0 };
                (slot.at, slot.part, slot.known, slot.start) = (u32::from(ch.offset) + high, 0, 0x1234_5678, true);
            }
            ch.last_note = ch.note;
            let period = scaled(ch.c2, period(ch.note)) as i16;
            ch.goal = period;
            if ch.own_period == 0 || !slides {
                ch.period = period;
                self.set_pitch(c);
                let ch = &mut self.channels[c];
                (ch.wave_at, ch.own_period) = (0, period);
            }
        }
        let ch = &mut self.channels[c];
        if ch.vol != NONE {
            (ch.volume, ch.own_volume) = (ch.vol as i8, ch.vol as i8);
            self.set_volume(c);
        }
    }

    // What digadl.c does.

    fn begin_tone(&mut self, c: usize, n: usize) {
        self.fm.used = true;
        let song = self.song.clone();
        let (ch, tone) = (&mut self.channels[c], &mut self.tones[n]);
        if ch.ins != 0 {
            tone.loud = true;
            let i = usize::from(ch.ins) - 1;
            if ch.ins < KNOWN || i < song.instruments.len() {
                let fresh = ch.ins != tone.instrument;
                tone.instrument = ch.ins;
                let Some((ins, Kind::Fm(registers))) = song.instruments.get(i).map(|i| (i, i.kind)) else {
                    tone.instrument = 0;
                    return;
                };
                ch.c2 = fm::c2(ins.c2).into();
                ch.volume = ins.volume as i8;
                self.set_volume(c);
                if fresh {
                    self.fm.load(n, &registers);
                }
            }
        }
        let ch = &mut self.channels[c];
        if ch.note != NONE {
            let slides = ch.cmd == G;
            if !slides && ch.note != OFF {
                self.tones[n].key = Key::Again;
            }
            ch.last_note = ch.note;
            let period = scaled(ch.c2, period(ch.note)) as i16;
            // Slides to a note went wrong here in the versions after 3.01, and OpenMPT has them do so as well.
            let broken = matches!(song.made_with, 0x1302..=0x1320 | 0x5131..=0x5fff);
            if !slides {
                ch.period = period;
                self.set_pitch(c);
            }
            let ch = &mut self.channels[c];
            if broken || !slides {
                ch.own_period = period;
            }
            ch.goal = period;
        }
        let ch = &mut self.channels[c];
        if ch.vol != NONE {
            (ch.volume, ch.own_volume) = (ch.vol as i8, ch.vol as i8);
            self.tones[n].loud = true;
            self.set_volume(c);
        }
    }

    // What digcmd.c does.

    /// Commands in the first tick of a row.
    fn commands(&mut self) {
        for c in 0..=self.last {
            let ch = &mut self.channels[c];
            if ch.used == 0 {
                continue;
            }
            if self.song.flags & flag::SAVING != 0 {
                if ch.cmd != 0 || ch.volume != 0 || ch.vol != NONE || ch.ins != 0 || ch.note != NONE {
                    ch.saving = 3;
                } else {
                    ch.saving = ch.saving.wrapping_sub(1);
                    if ch.saving == 0 {
                        (self.slots[c].end, self.slots[c].at, ch.used) = (0, 65_535, 0);
                        continue;
                    }
                }
            }
            ch.memory = if self.free && self.song.remembers_apart() { memory(ch.cmd) } else { 0 };
            if ch.info > 0 {
                ch.last_info[ch.memory] = ch.info;
            }
            if ch.cmd > 0 {
                ch.used |= 128;
            }
            if ch.cmd == 0 || ch.cmd == D {
                ch.again = 0;
                // Back from wherever a vibrato or an arpeggio has left it.
                if ch.period != ch.own_period {
                    ch.period = ch.own_period;
                    self.set_pitch(c);
                }
            } else {
                if ch.cmd != I {
                    (ch.tremor, ch.tremor_on) = (0, true);
                }
                if !matches!(ch.cmd, H | U | K | R) {
                    ch.wave_at |= 128;
                }
            }
            self.command_first(c);
        }
    }

    fn command_first(&mut self, c: usize) {
        let ch = &mut self.channels[c];
        let info = ch.info;
        match ch.cmd.saturating_add(64) {
            b'A' if info > 0 => self.speed = info,
            b'B' => (self.leave, self.leave_to) = if info == 255 { (255, self.leave_to) } else { (1, Some(info.into())) },
            b'C' if info >> 4 <= 9 && info & 15 <= 9 => (self.start_row, self.leave) = ((info >> 4) * 10 + (info & 15), 1),
            b'D' => self.slide_volume(c, With::Nothing),
            b'E' => self.slide_pitch(c, 1),
            b'F' => self.slide_pitch(c, -1),
            b'I' => self.tremor(c),
            b'J' => self.arpeggio(c),
            b'Q' => self.again(c),
            b'S' => {
                ch.recall();
                self.special(c);
            }
            // Slower than 32 is something else in all other trackers.
            b'T' if info >= 32 || !self.others() => self.set_tempo(info),
            b'M' | b'N' | b'P' | b'W' | b'X' if self.free => self.unknown(c),
            _ => {}
        }
    }

    fn special(&mut self, c: usize) {
        let others = self.others();
        let ch = &mut self.channels[c];
        let v = ch.info & 15;
        match ch.info >> 4 {
            1 => ch.glissando = v != 0,
            // Does not change the note, only what comes after it.
            2 => ch.c2 = FINE[usize::from(v)].into(),
            3 => ch.waves = ch.waves & 0xf0 | v << 1 & 15,
            4 => ch.waves = v << 5 | ch.waves & 15,
            8 if self.free => ch.place = Some(v * 17),
            8 => {
                // Audible as a click: the note begins again from where it is.
                (self.slots[c].pan, self.slots[c].known) = (Some(v), AGAIN);
            }
            // The other card did nothing of it, and other trackers something else.
            10 if others => ch.high = v.into(),
            10 if v <= 7 && !(self.free && self.song.card == Card::Ultrasound) => self.slots[c].mix = v,
            11 => self.repeat(v),
            12 => ch.cut = v,
            13 => ch.delay = v,
            14 if self.delay == 0 => self.delay = v as i8,
            _ => {}
        }
    }

    /// What other trackers write into their files, and people for other players. Scream Tracker does nothing of it.
    fn unknown(&mut self, c: usize) {
        let first = self.count == 0;
        let ch = &mut self.channels[c];
        if ch.cmd == cmd(b'X') {
            // From 0 to 128. 164 is all around, which is not done here.
            if ch.info <= 128 {
                ch.place = Some((u16::from(ch.info) * 255 / 128) as u8);
            }
            return;
        }
        if ch.cmd == cmd(b'M') {
            if ch.info <= 64 {
                ch.loud = ch.info;
                self.set_volume(c);
            }
            return;
        }
        ch.recall();
        let by = match (i16::from(ch.info >> 4), i16::from(ch.info & 15)) {
            (0, down) => if first { 0 } else { -down },
            (up, 0) => if first { 0 } else { up },
            (15, down) => if first { -down } else { 0 },
            (up, 15) => if first { up } else { 0 },
            _ => 0,
        };
        if by == 0 {
            return;
        }
        if ch.cmd == W {
            self.change_global((self.global as i16 + by * 4).max(0) as u16);
        } else if ch.cmd == N {
            ch.loud = (i16::from(ch.loud) + by).clamp(0, 64) as u8;
            self.set_volume(c);
        } else {
            // A step up is one to the left.
            let from = ch.place.map_or(self.slots[c].place.unwrap_or(7.5) * 17.0, f32::from) as i16;
            ch.place = Some((from - by * 4).clamp(0, 255) as u8);
        }
    }

    fn repeat(&mut self, times: u8) {
        if times == 0 {
            self.loop_row = self.row;
            return;
        }
        if self.loop_count == 0 {
            self.loop_count = times as i8 + 1;
            self.loop_row = self.loop_row.max(0);
        }
        if self.loop_count > 1 {
            self.loop_count -= 1;
            (self.loop_to, self.at) = (Some(self.loop_row), None);
        } else {
            (self.loop_count, self.loop_row) = (0, self.row + 1);
        }
    }

    /// Commands in all other ticks.
    fn commands_again(&mut self) {
        for c in 0..=self.last {
            let ch = &mut self.channels[c];
            if ch.used == 0 || ch.cmd == 0 {
                continue;
            }
            ch.used |= 128;
            let info = ch.info;
            match ch.cmd.saturating_add(64) {
                b'D' => self.slide_volume(c, With::Nothing),
                b'E' => self.slide_pitch(c, 1),
                b'F' => self.slide_pitch(c, -1),
                b'G' => self.slide_tone(c, false),
                b'H' => self.vibrato(c, false),
                b'I' => self.tremor(c),
                b'J' => self.arpeggio(c),
                b'K' => self.slide_volume(c, With::Vibrato),
                b'L' => self.slide_volume(c, With::Tone),
                b'Q' => self.again(c),
                b'R' => self.tremolo(c),
                b'S' => {
                    ch.recall();
                    match ch.info >> 4 {
                        12 if ch.cut > 0 => {
                            ch.cut -= 1;
                            if ch.cut == 0 {
                                // A slide brings it back.
                                (self.slots[c].speed, self.slots[c].hz) = (0, 0.0);
                            }
                        }
                        13 if ch.delay > 0 => {
                            ch.delay -= 1;
                            if ch.delay == 0 {
                                self.begin(c, true);
                            }
                        }
                        _ => {}
                    }
                }
                b'U' => {
                    ch.recall_vibrato();
                    let info = ch.info;
                    self.sway(c, info, 2);
                }
                b'V' if info <= 64 => self.change_global(u16::from(info) << 2),
                b'N' | b'P' | b'W' if self.free => self.unknown(c),
                _ => {}
            }
        }
    }

    /// `way` is 1 down and -1 up.
    fn slide_pitch(&mut self, c: usize, way: i16) {
        let ch = &mut self.channels[c];
        if ch.own_period == 0 {
            return;
        }
        ch.recall();
        let by = match (self.count, ch.info) {
            (1.., ..=0xdf) => i16::from(ch.info) << 2,
            (0, 0xe1..=0xf0) => i16::from(ch.info & 15),
            (0, 0xf1..) => i16::from(ch.info & 15) << 2,
            _ => return,
        };
        let to = ch.period.wrapping_add(by * way);
        ch.period = if to >= 0 { to } else if way > 0 { 32_767 } else { 0 };
        ch.own_period = ch.period;
        self.set_pitch(c);
    }

    fn slide_volume(&mut self, c: usize, with: With) {
        if let Some(n) = fm::channel(c) {
            self.tones[n].loud = true;
        }
        let first = self.count == 0;
        let ch = &mut self.channels[c];
        ch.recall();
        let (up, down) = ((ch.info >> 4) as i8, (ch.info & 15) as i8);
        let by = match (up, down) {
            (0, 15) => -15,
            (_, 15) => if first { up } else { 0 },
            (15, 0) => 15,
            (15, _) => if first { -down } else { 0 },
            _ if first && self.song.flags & flag::FAST == 0 => return,
            (_, 0) => up,
            _ => -down,
        };
        ch.volume = faded(ch.volume.wrapping_add(by));
        self.set_volume(c);
        match with {
            With::Nothing => {}
            With::Tone => self.slide_tone(c, true),
            With::Vibrato => self.vibrato(c, true),
        }
    }

    fn slide_tone(&mut self, c: usize, with_volume: bool) {
        let ch = &mut self.channels[c];
        if !with_volume {
            if ch.own_period == 0 {
                if ch.goal == 0 {
                    return;
                }
                (ch.own_period, ch.period) = (ch.goal, ch.goal);
            }
            if ch.info == 0 {
                ch.info = ch.last_slide;
            } else {
                ch.last_slide = ch.info;
            }
        }
        let by = i16::from(if with_volume { ch.last_slide } else { ch.info }) << 2;
        if ch.own_period == ch.goal {
            return;
        }
        if ch.own_period < ch.goal {
            ch.own_period = ch.own_period.wrapping_add(by);
            if ch.own_period as u16 > ch.goal as u16 {
                ch.own_period = ch.goal;
            }
        } else {
            ch.own_period = ch.own_period.wrapping_sub(by).max(ch.goal);
        }
        ch.period = if ch.glissando { half_tone(ch.c2, ch.own_period as u16) as i16 } else { ch.own_period };
        self.set_pitch(c);
    }

    fn vibrato(&mut self, c: usize, with_volume: bool) {
        let ch = &mut self.channels[c];
        if !with_volume {
            ch.recall_vibrato();
        }
        let info = ch.last_vibrato;
        self.sway(c, info, 0);
    }

    /// `finer` is by how many halves less than usual.
    fn sway(&mut self, c: usize, info: u8, finer: u32) {
        let ch = &mut self.channels[c];
        if ch.own_period == 0 {
            return;
        }
        let v = ch.swing(ch.waves >> 1 & 7, info >> 4, self.random) * i32::from(info & 15);
        let less = finer + if self.song.flags & flag::DEEP != 0 { 4 } else { 5 };
        ch.period = ch.own_period.wrapping_add((v >> less) as i16);
        self.set_pitch(c);
    }

    fn tremolo(&mut self, c: usize) {
        let ch = &mut self.channels[c];
        ch.recall();
        if ch.info & 0xf0 == 0 {
            ch.info |= ch.last_info[ch.memory] & 0xf0;
        }
        ch.last_info[ch.memory] = ch.info;
        if ch.own_volume <= 0 {
            return;
        }
        let v = ch.swing(ch.waves >> 5, ch.info >> 4, self.random) * i32::from(ch.info & 15);
        ch.volume = (i32::from(ch.own_volume) + i32::from((v >> 7) as i8)).clamp(0, LOUDEST.into()) as i8;
        self.set_volume(c);
    }

    fn tremor(&mut self, c: usize) {
        let ch = &mut self.channels[c];
        ch.recall();
        if ch.tremor > 0 {
            ch.tremor -= 1;
            return;
        }
        ch.tremor_on = !ch.tremor_on;
        (ch.volume, ch.tremor) = if ch.tremor_on { (ch.own_volume, ch.info >> 4) } else { (0, ch.info & 15) };
        self.set_volume(c);
    }

    fn arpeggio(&mut self, c: usize) {
        let ch = &mut self.channels[c];
        ch.recall();
        let up = [0, ch.info >> 4, ch.info & 15][usize::from(self.count % 3)];
        let note = (ch.last_note & 15) + up;
        let note = (ch.last_note & 0xf0).wrapping_add(note / 12 * 16) | note % 12;
        ch.period = scaled(ch.c2, period(note)) as i16;
        self.set_pitch(c);
    }

    fn again(&mut self, c: usize) {
        let ch = &mut self.channels[c];
        ch.recall();
        let (kind, every) = (usize::from(ch.info >> 4), ch.info & 15);
        if every == 0 || every > ch.again {
            ch.again = ch.again.wrapping_add(1);
            return;
        }
        ch.again = 1;
        let slot = &mut self.slots[c];
        (slot.at, slot.known, slot.start) = (0, AGAIN, true);
        ch.volume = faded(match TIMES[kind] {
            0 => ch.volume.wrapping_add(tables::AGAIN[kind]),
            times => (i32::from(ch.volume) * i32::from(times) >> 4) as i8,
        });
        self.set_volume(c);
    }

    fn next_row(&mut self) {
        self.row = self.loop_to.take().unwrap_or(self.row + 1);
        if self.row >= ROWS as i16 || self.loop_count == 0 && self.leave > 0 {
            if std::mem::take(&mut self.leave) == 255 {
                // The commands of this row go on for as many ticks as there are rows left, and then so does the song.
                return;
            }
            if let Some(order) = self.leave_to.take() {
                self.order = order;
            }
            self.next_order();
        }
        self.count = 0;
    }

    fn update(&mut self) {
        self.random = ((u32::from(self.random) * 0xcdef >> 16) as u16).wrapping_add(0x1727);
        if self.count > 0 {
            self.commands_again();
        } else if self.delay > 0 {
            self.row -= 1;
            self.commands();
            self.delay -= 1;
        } else {
            self.place = Place { position: self.order as usize - 1, row: self.row as usize };
            if !self.seen.insert((self.order, self.row, self.loop_row, self.loop_count)) {
                self.seen.clear();
                self.seen.insert((self.order, self.row, self.loop_row, self.loop_count));
                self.loops += 1;
            }
            self.read_row();
            self.commands();
        }
        self.count = self.count.wrapping_add(1);
        if self.count >= self.speed {
            self.next_row();
        }
        for ch in &mut self.channels {
            ch.used &= 127;
        }
        if let Cards::Ultrasound(card) = &mut self.card {
            card.update(&mut self.slots);
        }
        if self.fm.used {
            let channels = &self.channels;
            self.fm.update(&self.song, &mut self.tones, |n| channels[FM + n].volume as u8);
        }
    }

    /// Where a channel is, from 0 to 15.
    fn seat(&self, c: usize) -> f32 {
        let (ch, slot) = (&self.channels[c], &self.slots[c]);
        let v = ch.place.map_or_else(|| slot.place.unwrap_or(7.5), |v| f32::from(v) / 17.0);
        match slot.mix {
            0 | 2 => v,
            1 | 3 => 15.0 - v,
            _ => 7.5,
        }
    }

    fn heard(&mut self) {
        let mut voices = std::mem::take(&mut self.voices);
        voices.clear();
        let (song, slots) = (&self.song, &self.slots);
        match &self.card {
            Cards::SoundBlaster(_) => voices.extend((0..slots.len()).filter(|c| is_sample(*c)).map(|c| {
                let s = &slots[c];
                sb::heard(s).then(|| Voice {
                    channel: song.hosts[c].unwrap_or(0),
                    start: s.start,
                    stop: false,
                    path: bank::path(song, s.sample.unwrap_or(0)),
                    at: bank::place(song, s.sample.unwrap_or(0), f64::from(s.at) + f64::from(s.part) / 65_536.0),
                    backwards: false,
                    hz: s.hz,
                    volume: s.loud,
                    ease: None,
                    // Two sides without a middle are hard on the ears. This is as far as they are apart on the other card.
                    sides: if song.stereo { gus::sides(true, self.seat(c)).map(|v| v * std::f32::consts::FRAC_1_SQRT_2) } else { [1.0; 2] },
                    filter: None,
                })
            })),
            Cards::Ultrasound(card) => voices.extend(card.heard().map(|v| {
                let v = v?;
                let s = &slots[v.channel];
                // Without a pitch it stands still, which is not heard.
                let hz = Some(if v.stop { v.hz } else { s.hz }).filter(|hz| *hz > 0.0)?;
                Some(Voice {
                    channel: song.hosts[v.channel].unwrap_or(0),
                    start: v.start,
                    stop: v.stop,
                    path: bank::path(song, v.sample),
                    at: bank::place(song, v.sample, v.at),
                    backwards: false,
                    hz,
                    volume: if v.stop { 0.0 } else { s.loud },
                    ease: Some(gus::ease(song.voices)),
                    sides: gus::sides(song.stereo, self.seat(v.channel)),
                    filter: None,
                })
            })),
        }
        self.voices = voices;
        self.shots.clear();
        if self.fm.used {
            self.shots.extend((0..opl::CHANNELS).map(|n| Some((song.hosts[FM + n]?, self.fm.chip.shot(n)?))));
        }
    }
}

impl Tracker for Replayer {
    fn tick(&mut self) -> Option<usize> {
        self.slots.iter_mut().for_each(|s| s.start = false);
        self.update();
        let [frames, synth] = [0, 1].map(|i| {
            self.rest[i] += self.length[i];
            let n = (self.rest[i] >> 32) as usize;
            self.rest[i] &= 0xffff_ffff;
            n
        });
        self.out.mixed.clear();
        self.synth.clear();
        self.out.alone.iter_mut().for_each(Vec::clear);
        if self.mute {
            self.heard();
            match &mut self.card {
                Cards::SoundBlaster(card) => card.pass(&mut self.slots, frames),
                Cards::Ultrasound(card) => card.pass(frames),
            }
            if self.fm.used {
                self.fm.chip.skip(synth);
            }
            if self.song.fm {
                self.synth.resize(synth, 0);
            }
            return Some(frames);
        }
        for (c, host) in self.song.hosts.iter().enumerate().filter_map(|(c, h)| Some((c, (*h)?))) {
            if is_sample(c) {
                self.out.alone[host].resize(frames, 0.0);
            }
        }
        match &mut self.card {
            Cards::SoundBlaster(card) => card.mix(&mut self.slots, &self.song, frames, &mut self.out),
            Cards::Ultrasound(card) => card.mix(&self.song, frames, &mut self.out),
        }
        if self.song.fm && !self.fm.used {
            // The chip stands still until something is played on it.
            self.synth.resize(synth, 0);
        } else if self.song.fm {
            self.fm.chip.run(synth, &mut self.synth, &mut self.solo);
            for (n, alone) in self.solo.iter_mut().enumerate() {
                if let Some(host) = self.song.hosts[FM + n] {
                    std::mem::swap(&mut self.out.alone[host], alone);
                }
                alone.clear();
            }
        }
        Some(frames)
    }

    fn rate(&self) -> f64 {
        match self.song.card {
            Card::SoundBlaster => sb::rate(self.song.stereo),
            Card::Ultrasound => gus::rate(self.song.voices),
        }
    }

    fn hear(&mut self, only: Audible) {
        self.out.heard = only;
        let hosts = &self.song.hosts;
        self.fm.chip.heard = Audible::only(|n| hosts.get(FM + n).copied().flatten().is_none_or(|h| only.has(h)));
    }

    fn mixed(&self) -> &[[i16; 2]] {
        &self.out.mixed
    }

    fn alone(&self) -> &[Vec<f32>] {
        &self.out.alone
    }

    fn synth(&self) -> Option<&[i16]> {
        self.song.fm.then_some(&self.synth)
    }

    fn voices(&self) -> &[Option<Voice>] {
        &self.voices
    }

    fn shots(&self) -> &[Option<(usize, opl::Shot)>] {
        &self.shots
    }

    fn level(&self) -> f32 {
        level(&self.song)
    }

    fn place(&self) -> Place {
        self.place
    }

    fn loops(&self) -> u32 {
        self.loops
    }

    fn mute(&mut self, on: bool) {
        self.mute = on;
    }
}

/// How many times slower the card was than the program believed, which only `Original` is.
pub fn slower(song: &Song) -> f64 {
    match song.card {
        Card::SoundBlaster => f64::from(sb::thought(song.stereo)) / sb::rate(song.stereo),
        Card::Ultrasound => 1.0,
    }
}

/// How loud a voice at full volume in the middle is.
pub fn level(song: &Song) -> f32 {
    let level = match song.card {
        Card::SoundBlaster => sb::level(song),
        Card::Ultrasound => gus::LEVEL,
    };
    if song.fm { level * BESIDE_SYNTH } else { level }
}
