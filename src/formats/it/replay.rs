//! Plays a song tick by tick, after it_music.c and it_m_eff.c in it2play: Impulse Tracker 2.14 with all its
//! ways, and with the order in which it does things.
use super::bank::path;
use super::load::{HOSTS, Song, env, head};
use super::mixer::{Mixer, RATE, SETTLES, VOICES, Way, shape};
use super::tables::{DOWN, FINE_DOWN, FINE_UP, PITCH, UP};
use crate::Audible;
use crate::formats::tracker::{Ease, Loop, Path, Place, Tracker, Voice};
use std::collections::HashSet;
use std::sync::Arc;

pub const SURROUND: u8 = 100;
const SLAVES: usize = 256;
/// In place of a sample: the note belongs to a synthesizer somewhere else, and we never hear it.
const OUTSIDE: u16 = 256;
/// The first macros for filters that a song can choose between, and those that are always there.
const MACRO: usize = 9 * 32;
const FIXED: usize = 25 * 32;

/// Flags of a channel. The lowest eight are kept apart while a note begins.
pub mod host {
    pub const EFFECT: u16 = 1;
    pub const EFFECT_ALWAYS: u16 = 2;
    pub const ON: u16 = 4;
    pub const SLIDING: u16 = 16;
    pub const NEW_ROW: u16 = 64;
    pub const RANDOM: u16 = 128;
    pub const VOLUME: u16 = 256;
}

/// Flags of a voice. `OLD` is to be worked out again, `NEW` has been and is waiting for the mixer.
pub mod slave {
    pub const ON: u16 = 1;
    pub const PAN_OLD: u16 = 2;
    pub const OFF: u16 = 4;
    pub const FADE: u16 = 8;
    pub const VOLUME_OLD: u16 = 16;
    pub const PITCH: u16 = 32;
    pub const VOLUME_NEW: u16 = 64;
    pub const NEW: u16 = 256;
    pub const STOP: u16 = 512;
    pub const LOOP_NEW: u16 = 1024;
    pub const MUTED: u16 = 2048;
    pub const VOLUME_ENV: u16 = 4096;
    pub const PAN_ENV: u16 = 8192;
    pub const PITCH_ENV: u16 = 16384;
    pub const PAN_NEW: u16 = 32768;
}

/// What a note does with the one before it.
const CUT: u8 = 0;
const NOTE_OFF: u8 = 2;
const NOTE_FADE: u8 = 3;

/// A channel of the pattern.
#[derive(Debug, Clone, Default)]
pub struct Host {
    pub flags: u16,
    number: usize,
    /// Its voice, or the last one it had.
    slave: Option<usize>,
    mask: u8,
    raw_note: u8,
    note: u8,
    instrument: u8,
    sample: u16,
    volume_column: u8,
    command: u8,
    value: u8,
    old: [u8; 2],
    volume_command: u8,
    volume_value: u8,
    midi_channel: u8,
    /// Last values of D, K and L; of E, F and G; and so on.
    dkl: u8,
    efg: u8,
    g: u8,
    o: u8,
    i: u8,
    j: u8,
    n: u8,
    p: u8,
    q: u8,
    t: u8,
    s: u8,
    w: u8,
    chosen_macro: u8,
    high_offset: u8,
    volume_set: u8,
    loop_row: u8,
    loop_count: u8,
    panbrello: Wave,
    vibrato: Wave,
    tremolo: Wave,
    pan: u8,
    volume: u8,
    slide: i8,
    tremor_count: u8,
    tremor_on: u8,
    retrig: u8,
    goal: i32,
    /// Shared by all commands, and some of them find what another one left there.
    misc: [u8; 16],
}

#[derive(Debug, Clone, Default)]
struct Wave {
    kind: u8,
    at: u8,
    depth: u8,
    speed: u8,
    last: i8,
}

impl Host {
    fn on(&self) -> bool {
        self.flags & host::ON != 0
    }

    fn word(&self, at: usize) -> u16 {
        u16::from_le_bytes([self.misc[at], self.misc[at + 1]])
    }

    fn set_word(&mut self, at: usize, v: u16) {
        self.misc[at..at + 2].copy_from_slice(&v.to_le_bytes());
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct EnvState {
    value: i32,
    delta: i32,
    tick: i16,
    next: i16,
    node: u8,
}

/// A voice. A channel has one at a time, and leaves others behind to sound on.
#[derive(Debug, Clone, Default)]
pub struct Slave {
    pub flags: u16,
    pub way: Way,
    pub around: Loop,
    pub backwards: bool,
    /// It goes on at another place in its sample without a new note: an instrument and O are enough for that.
    pub leaps: bool,
    pub volumes: [i32; 2],
    pub frequency: i32,
    frequency_set: i32,
    vibrato_at: u8,
    vibrato_depth: u16,
    pub last: [i32; 2],
    soft: u8,
    volume: u8,
    volume_set: u8,
    channel_volume: u8,
    sample_volume: u8,
    pub final_pan: u8,
    fade: u16,
    dct: u8,
    dca: u8,
    pan: u8,
    pan_set: u8,
    ins: usize,
    note: u8,
    instrument: u8,
    pub sample: usize,
    pub host: usize,
    pub disowned: bool,
    nna: u8,
    midi_channel: u8,
    midi_program: u8,
    pub begin: i32,
    pub end: i32,
    pub fraction: u32,
    pub loud: u16,
    pub position: i32,
    pub filter: [i32; 3],
    /// The same as Hz and resonance; 0 without one.
    pub ring: [f32; 2],
    pub cutoff: u8,
    pub quality: u8,
    pub filter_env: u8,
    volume_env: EnvState,
    pan_env: EnvState,
    pitch_env: EnvState,
    pub delta: u32,
    pub old: [i32; 2],
    pub wanted: [i32; 2],
    pub current: [i32; 2],
}

pub struct Replayer {
    song: Arc<Song>,
    hosts: Vec<Host>,
    slaves: Vec<Slave>,
    mixer: Mixer,
    voices: Vec<Option<Voice>>,
    last_byte: u8,
    /// Where in a message to the filters we are, and which kind it is.
    message: [u8; 2],
    seeds: [u16; 2],
    pattern_at: usize,
    pattern: usize,
    order: u16,
    row: u16,
    /// Where it goes on from when this row is over.
    next_order: u16,
    next_row: u16,
    break_row: u16,
    row_delay: u8,
    row_delayed: bool,
    looping: bool,
    rows: u16,
    tick: u16,
    speed: u16,
    tempo: u8,
    global: u16,
    expected: (usize, u16),
    /// The voice that envelopes are handed on from. Whoever asks next gets it, whichever channel that is.
    carry: Option<usize>,
    loops: u32,
    seen: HashSet<(u16, u16, Vec<[u8; 2]>)>,
}

impl Replayer {
    pub fn new(song: Arc<Song>) -> Self {
        let mut hosts = vec![Host::default(); 128];
        for (n, h) in hosts.iter_mut().enumerate() {
            h.number = n;
            if n < HOSTS {
                (h.pan, h.volume) = (song.pan[n] & 127, song.volume[n]);
            }
        }
        let slaves = vec![Slave { flags: slave::STOP, ins: usize::MAX, ..Slave::default() }; SLAVES];
        let mut mixer = Mixer::new(song.has(head::WIDE_FILTER));
        (mixer.settings, mixer.volume, mixer.stereo, mixer.alone) = (vec![0; 128], song.mix, song.has(head::STEREO), vec![Vec::new(); song.hosts]);
        let mut r = Self {
            hosts, slaves, mixer, voices: vec![None; VOICES], last_byte: 0, message: [0; 2], seeds: [0x1234, 0x5678], pattern_at: 0, pattern: 0,
            order: 0, row: 0, next_order: 0xffff, next_row: 0xfffe, break_row: 0, row_delay: 1, row_delayed: false, looping: false, rows: 64, tick: 1,
            speed: song.speed.into(), tempo: song.tempo, global: song.global.into(), expected: (usize::MAX, 0xfffe), carry: None, loops: 0, seen: HashSet::new(), song,
        };
        r.mixer.tempo(r.tempo);
        // Stopping and starting send messages of their own, and this clears the filters.
        r.translate(None, Some(0), 32);
        r.translate(None, Some(0), 0);
        r.message = [0; 2];
        r
    }

    fn has(&self, flag: u16) -> bool {
        self.song.has(flag)
    }

    /// The voice of a channel that has had one.
    fn of(&self, h: usize) -> usize {
        self.hosts[h].slave.unwrap_or(h)
    }

    fn random(&mut self) -> u8 {
        let [mut r1, r] = self.seeds;
        r1 = r1.wrapping_add(r).rotate_left(u32::from(r & 15)) ^ r;
        let r2 = r.wrapping_add(r.rotate_left(8));
        let r4 = r.wrapping_add(r2);
        r1 = r1.wrapping_sub(r4.wrapping_add(r2 & 1));
        self.seeds = [r1, r4];
        r1 as u8
    }

    // Filters: they are set by messages meant for a synthesizer.

    fn send(&mut self, h: Option<usize>, s: Option<usize>, byte: u8) {
        if (0x80..0xf0).contains(&byte) {
            if byte == self.last_byte {
                return;
            }
            self.last_byte = byte;
        }
        match self.message[0] {
            0 | 1 => {
                if byte == 0xf0 {
                    self.message[0] += 1;
                } else {
                    if matches!(byte, 0xfa | 0xfc | 0xff) {
                        self.mixer.settings[..HOSTS].fill(127);
                        self.mixer.settings[HOSTS..].fill(0);
                    }
                    self.message[0] = 0;
                }
            }
            2 => self.message = if byte < 2 { [3, byte] } else { [0, self.message[1]] },
            _ => {
                if let (0..=0x7f, Some(h)) = (byte, h) {
                    self.mixer.settings[usize::from(self.message[1]) * HOSTS + h % HOSTS] = byte;
                    if let Some(s) = s {
                        self.slaves[s].flags |= slave::VOLUME_NEW;
                    }
                }
                self.message[0] = 0;
            }
        }
    }

    fn filter(&mut self, h: usize, s: usize, kind: u8, value: u8) {
        [0xf0, 0xf0, kind, value].into_iter().for_each(|b| self.send(Some(h), Some(s), b));
    }

    fn translate(&mut self, h: Option<usize>, s: Option<usize>, mut at: usize) {
        let (mut data, mut digits) = (0u8, 0);
        loop {
            let c = self.song.midi.get(at).copied().unwrap_or(0);
            at += 1;
            if c == 0 || c == b' ' {
                if digits > 0 {
                    self.send(h, s, data);
                }
                if c == 0 {
                    return;
                }
                continue;
            }
            let digit = match c {
                b'0'..=b'9' => Some(c - b'0'),
                b'A'..=b'F' => Some(c - b'A' + 10),
                b'c' => match s {
                    Some(s) => Some(self.slaves[s].midi_channel.wrapping_sub(1)),
                    None => continue,
                },
                b'a'..=b'z' => None,
                _ => continue,
            };
            if let Some(d) = digit {
                data = data << 4 | d;
                digits += 1;
                if digits >= 2 {
                    self.send(h, s, data);
                    (data, digits) = (0, 0);
                }
                continue;
            }
            if digits > 0 {
                self.send(h, s, data);
            }
            let not_full = |v: u8| match v {
                0 => 1,
                128.. => v - 1,
                _ => v,
            };
            let voice = s.map(|s| &self.slaves[s]);
            let value = match (c, voice) {
                (b'z', _) => h.map(|h| self.hosts[h].value),
                (b'o', _) => h.map(|h| self.hosts[h].o),
                (_, None) => None,
                (b'n', Some(v)) => Some(v.note),
                (b'm', Some(v)) => Some(v.backwards.into()),
                (b'v' | b'u', Some(v)) if v.flags & slave::MUTED != 0 => Some(0),
                (b'v', Some(v)) => {
                    let volume = ((u32::from(v.volume_set) * u32::from(self.global) * u32::from(v.channel_volume)) >> 4) as u16;
                    Some(not_full(((u32::from(volume) * u32::from(v.sample_volume)) >> 15) as u8))
                }
                (b'u', Some(v)) => Some(not_full(v.soft)),
                (b'h', Some(v)) => Some(v.host as u8),
                (b'x', Some(v)) => Some(match v.pan.wrapping_mul(2) {
                    129.. => 64,
                    128 => 127,
                    p => p,
                }),
                (b'p', Some(v)) => Some(v.midi_program),
                (b'b', Some(v)) => Some(v.filter_env),
                (b'a', Some(v)) => Some(v.quality),
                _ => None,
            };
            if let Some(v) = value {
                self.send(h, s, v);
            }
            (data, digits) = (0, 0);
        }
    }

    // Voices for notes.

    fn init_instrument(&mut self, h: usize, s: usize, ins: usize) {
        let song = self.song.clone();
        let i = &song.instruments[ins];
        let host = &self.hosts[h];
        let v = &mut self.slaves[s];
        (v.ins, v.nna, v.dct, v.dca) = (ins, i.nna, i.dct, i.dca);
        if host.midi_channel != 0 {
            (v.midi_channel, v.midi_program) = (i.midi_channel, i.midi_program);
            [v.filter_env, v.quality] = i.midi_bank.to_le_bytes();
            v.backwards = host.raw_note == 1;
        }
        v.channel_volume = host.volume;
        let mut pan = if i.pan & 0x80 != 0 { host.pan } else { i.pan };
        if host.sample != 0 && let Some(s) = song.samples.get(usize::from(host.sample) - 1) && s.pan & 0x80 != 0 {
            pan = s.pan & 127;
        }
        if pan != SURROUND {
            let away = host.raw_note.wrapping_sub(i.pitch_pan_centre) as i8;
            pan = (i32::from(pan) + ((i32::from(away) * i32::from(i.pitch_pan)) >> 3)).clamp(0, 64) as u8;
        }
        (v.pan, v.pan_set) = (pan, pan);
        let keep = |e: EnvState, value| EnvState { value, tick: 0, next: 0, node: 0, ..e };
        v.volume_env = keep(v.volume_env, 64 << 16);
        v.pan_env = keep(v.pan_env, 0);
        v.pitch_env = keep(v.pitch_env, 0);
        // The highest half of a word that the first of them has to itself.
        v.cutoff = 0;
        v.flags = slave::ON | slave::PAN_OLD | slave::VOLUME_OLD | slave::PITCH | slave::NEW;
        let envelopes = [(&i.volume_env, slave::VOLUME_ENV), (&i.pan_env, slave::PAN_ENV), (&i.pitch_env, slave::PITCH_ENV)];
        for (e, flag) in &envelopes {
            if e.flags & env::ON != 0 {
                v.flags |= flag;
            }
        }
        if let Some(from) = self.carry {
            let from = self.slaves[from].clone();
            let v = &mut self.slaves[s];
            let old = [from.volume_env, from.pan_env, from.pitch_env];
            for (((e, _), now), old) in envelopes.iter().zip([&mut v.volume_env, &mut v.pan_env, &mut v.pitch_env]).zip(old) {
                if e.flags & (env::ON | env::CARRY) == env::ON | env::CARRY {
                    *now = old;
                }
            }
            if i.volume_env.flags & (env::ON | env::CARRY) == env::ON | env::CARRY {
                v.cutoff = from.cutoff;
            }
        }
        self.hosts[h].flags |= host::RANDOM;
        if self.hosts[h].midi_channel == 0 {
            (self.slaves[s].filter_env, self.slaves[s].quality) = (255, 0);
            if i.cutoff & 0x80 != 0 {
                self.filter(h, s, 0, i.cutoff & 127);
            }
            if i.resonance & 0x80 != 0 {
                self.slaves[s].quality = i.resonance & 127;
                self.filter(h, s, 1, i.resonance & 127);
            }
        }
    }
    /// Without instruments every channel has its own voice, and one more for what it was cut off from.
    fn allocate_plain(&mut self, h: usize, flags: &mut u16) -> Option<usize> {
        let n = self.hosts[h].number;
        if self.slaves[n].flags & slave::ON != 0 {
            self.slaves[n].flags |= slave::STOP;
            self.slaves[n].disowned = true;
            self.slaves[n + HOSTS] = self.slaves[n].clone();
        }
        let (host, v) = (&mut self.hosts[h], &mut self.slaves[n]);
        host.slave = Some(n);
        (v.host, v.disowned, v.channel_volume, v.pan, v.pan_set, v.fade) = (n, false, host.volume, host.pan, host.pan, 1024);
        v.volume_env.value = 64 << 16 | v.volume_env.value & 0xffff;
        (v.filter_env, v.quality, v.note, v.instrument) = (255, 0, host.raw_note, host.instrument);
        v.flags = slave::ON | slave::PAN_OLD | slave::VOLUME_OLD | slave::PITCH | slave::NEW;
        if host.sample > 0 && host.sample < OUTSIDE {
            v.sample = usize::from(host.sample) - 1;
            (v.vibrato_depth, v.vibrato_at, v.backwards) = (0, 0, false);
            v.pan_env.value &= 0xffff;
            v.pitch_env.value &= 0xffff;
            let s = &self.song.samples[v.sample];
            if s.length > 0 && s.there() {
                v.sample_volume = s.global.wrapping_mul(2);
                return Some(n);
            }
        }
        v.flags = slave::STOP;
        *flags &= !host::ON;
        None
    }

    fn allocate_at(&mut self, h: usize, s: usize, ins: usize, flags: &mut u16) -> Option<usize> {
        self.hosts[h].slave = Some(s);
        let v = &mut self.slaves[s];
        (v.host, v.disowned, v.vibrato_depth, v.vibrato_at, v.backwards) = (self.hosts[h].number, false, 0, 0, false);
        self.init_instrument(h, s, ins);
        let (host, v) = (&self.hosts[h], &mut self.slaves[s]);
        (v.sample_volume, v.fade, v.note, v.instrument) = (self.song.instruments[ins].volume, 1024, host.raw_note, host.instrument);
        if host.sample > 0 && host.sample < OUTSIDE {
            v.sample = usize::from(host.sample) - 1;
            let s = &self.song.samples[v.sample];
            if s.length > 0 && s.there() {
                v.sample_volume = ((u32::from(s.global) * u32::from(v.sample_volume)) >> 6) as u8;
                return self.hosts[h].slave;
            }
        }
        v.flags = slave::STOP;
        *flags &= !host::ON;
        None
    }

    /// Whether this voice, left behind by the same channel, is the same note, sample or instrument.
    fn duplicate(&self, h: usize, ins: usize) -> Option<usize> {
        let (host, i) = (&self.hosts[h], &self.song.instruments[ins]);
        self.slaves[..VOICES].iter().position(|v| {
            v.flags & slave::ON != 0 && v.disowned && v.host == host.number && v.instrument == host.instrument && v.dca == i.dca
                && match i.dct {
                    1 => v.note == host.raw_note,
                    2 => v.sample + 1 == usize::from(host.sample),
                    // Whatever that is, it does not keep a voice from being taken for the same.
                    _ => true,
                }
        })
    }

    fn allocate(&mut self, h: usize, flags: &mut u16) -> Option<usize> {
        self.carry = None;
        if !self.has(head::INSTRUMENTS) || self.hosts[h].instrument == 255 {
            return self.allocate_plain(h, flags);
        }
        if self.hosts[h].instrument == 0 {
            return None;
        }
        let ins = usize::from(self.hosts[h].instrument) - 1;
        let outside = self.hosts[h].sample == OUTSIDE;
        let (dct, dca) = (self.song.instruments[ins].dct, self.song.instruments[ins].dca);
        let mut then = CUT;
        let mut found = None;
        if *flags & host::ON != 0 {
            let s = self.of(h);
            if self.slaves[s].ins == ins {
                self.carry = Some(s);
            }
            then = self.slaves[s].nna;
            if then != CUT {
                self.slaves[s].disowned = true;
            }
            found = Some(s);
        }
        // What becomes of the last note, and then of those that are the same as the new one.
        loop {
            if let Some(s) = found {
                let v = &mut self.slaves[s];
                if then != CUT && v.volume_set > 0 && v.channel_volume > 0 && v.sample_volume > 0 {
                    if then == NOTE_OFF {
                        v.flags |= slave::OFF;
                        self.loop_info(s);
                    } else if then >= NOTE_FADE {
                        v.flags |= slave::FADE;
                    }
                } else {
                    v.flags |= slave::STOP;
                    v.disowned = true;
                    break;
                }
            }
            if outside || dct == 0 || dct != 1 && dct != 3 && self.hosts[h].sample == 0 {
                break;
            }
            let Some(s) = self.duplicate(h, ins) else { break };
            found = Some(s);
            if dca == 0 {
                then = CUT;
            } else {
                // So that it is not found again.
                (self.slaves[s].dct, self.slaves[s].dca) = (0, 0);
                then = dca.wrapping_add(1);
            }
        }
        if outside {
            // Nobody hears it, but lots are drawn for it, and what the notes after it get depends on that.
            if self.hosts[h].mask & 0x11 != 0 {
                self.random();
                self.random();
            }
            *flags &= !host::ON;
            return None;
        }
        let s = self.free(h);
        if s.is_none() {
            *flags &= !host::ON;
        }
        self.allocate_at(h, s?, ins, flags)
    }

    /// A voice for a new note: one that is silent, or else the one that will be missed the least.
    fn free(&mut self, h: usize) -> Option<usize> {
        let all = 0..VOICES;
        if let Some(s) = all.clone().find(|&s| self.slaves[s].flags & slave::ON == 0) {
            return Some(s);
        }
        // The softest of the sample that sounds most often, if that is more than twice.
        let (mut counts, mut softest) = ([0u8; 256], [(255u8, None); 256]);
        for s in all.clone() {
            let v = &self.slaves[s];
            counts[v.sample & 255] += 1;
            let place = &mut softest[v.sample & 255];
            if v.disowned && v.soft < place.0 {
                *place = (v.soft, Some(s));
            }
        }
        let (mut most, mut found) = (2, None);
        for (n, place) in counts.iter().zip(softest) {
            if *n > most {
                (most, found) = (*n, place.1);
            }
        }
        if found.is_some() {
            return found;
        }
        // The softest of the channel that has most voices, but not the last one of its sample.
        let mut counts = [0u8; HOSTS];
        all.clone().for_each(|s| counts[self.slaves[s].host % HOSTS] += 1);
        let wanted = usize::from(self.hosts[h].sample).wrapping_sub(1);
        let mut found = loop {
            let (mut most, mut channel) = (1, 0);
            for (c, n) in counts.iter().enumerate() {
                if *n > most {
                    (most, channel) = (*n, c);
                }
            }
            if most <= 1 {
                let (mut lowest, mut found) = (255, None);
                for s in all.clone() {
                    let v = &self.slaves[s];
                    if v.disowned && v.soft <= lowest {
                        (lowest, found) = (v.soft, Some(s));
                    }
                }
                return found;
            }
            let (mut lowest, mut found) = (255, None);
            for s in all.clone() {
                let v = &self.slaves[s];
                if v.disowned && v.host == channel && v.soft < lowest
                    && (v.sample == wanted || all.clone().any(|o| o != s && (self.slaves[o].sample == wanted || self.slaves[o].sample == v.sample)))
                {
                    (lowest, found) = (v.soft, Some(s));
                }
            }
            if let Some(s) = found {
                break s;
            }
            counts[channel] = 0;
        };
        let mut lowest = 255;
        for s in all {
            let v = &self.slaves[s];
            if v.sample == self.slaves[found].sample && v.disowned && v.soft < lowest {
                (lowest, found) = (v.soft, s);
            }
        }
        Some(found)
    }

    /// Which loop a voice goes round in, now that it may have been let go.
    fn loop_info(&mut self, s: usize) {
        let v = &mut self.slaves[s];
        let Path { around, begin, end, .. } = path(v.sample, &self.song.samples[v.sample], v.flags & slave::OFF != 0);
        let (begin, end) = (begin as i32, end as i32);
        if (v.around, v.begin, v.end) != (around, begin, end) {
            (v.around, v.begin, v.end) = (around, begin, end);
            v.flags |= slave::LOOP_NEW;
        }
    }

    fn randomize(&mut self, h: usize) {
        let s = self.of(h);
        self.hosts[h].flags &= !host::RANDOM;
        let (volume, pan) = self.song.instruments.get(self.slaves[s].ins).map_or((0, 0), |i| (i.random_volume, i.random_pan));
        let by = i32::from(self.random() as i8);
        if volume != 0 {
            let v = &mut self.slaves[s];
            let now = i32::from(v.sample_volume);
            v.sample_volume = (now + (((i32::from(volume as i8) * by) >> 6) + 1) * now / 199).clamp(0, 128) as u8;
        }
        let by = i32::from(self.random() as i8);
        let v = &mut self.slaves[s];
        if pan != 0 && v.pan != SURROUND {
            v.pan = (i32::from(v.pan) + ((i32::from(pan as i8) * by) >> 7)).clamp(0, 64) as u8;
            v.pan_set = v.pan;
        }
    }

    // Pitch.

    fn silence(&mut self, h: usize, s: usize) {
        self.slaves[s].flags |= slave::STOP;
        self.hosts[h].flags &= !host::ON;
    }

    fn bend(&mut self, h: usize, s: usize, by: i32) {
        const BASE: u64 = 1712 * 8363;
        if self.has(head::LINEAR) {
            return self.bend_linear(s, by);
        }
        let v = &mut self.slaves[s];
        v.flags |= slave::PITCH;
        let hz = i64::from(v.frequency) as u64;
        let slide = hz.wrapping_mul(by.unsigned_abs().into());
        if slide > u32::MAX.into() {
            return self.silence(h, s);
        }
        let (mut above, mut below) = (hz.wrapping_mul(BASE), slide + BASE);
        if by < 0 {
            while below > u32::MAX.into() {
                (above, below) = (above >> 1, below >> 1);
            }
        } else {
            let left = (BASE as u32).wrapping_sub(slide as u32);
            if left as i32 <= 0 {
                return self.silence(h, s);
            }
            below = left.into();
        }
        if below <= above >> 32 {
            return self.silence(h, s);
        }
        self.slaves[s].frequency = (above / below) as u32 as i32;
    }

    fn bend_linear(&mut self, s: usize, by: i32) {
        self.slaves[s].flags |= slave::PITCH;
        let hz = i64::from(self.slaves[s].frequency) as u64;
        let n = by.unsigned_abs() as usize;
        let ratio = match (by < 0, n <= 15) {
            (true, true) => FINE_DOWN[n].into(),
            (true, false) => DOWN[(n >> 2).min(DOWN.len() - 1)].into(),
            (false, true) => FINE_UP[n],
            (false, false) => UP[(n >> 2).min(UP.len() - 1)],
        };
        let new = hz.wrapping_mul(ratio.into()) >> 16;
        if by >= 0 && new >> 48 != 0 {
            return self.silence(self.slaves[s].host, s);
        }
        self.slaves[s].frequency = new as u32 as i32;
    }

    fn pitch(&self, sample: usize, note: u8) -> i32 {
        ((u64::from(self.song.samples[sample].c5) * u64::from(PITCH[usize::from(note).min(PITCH.len() - 1)])) >> 16) as u32 as i32
    }

    // Volume column.

    fn set_volume(&mut self, h: usize, s: usize, volume: i32) {
        let volume = volume.clamp(0, 64) as u8;
        let v = &mut self.slaves[s];
        (v.volume, v.volume_set, self.hosts[h].volume_set) = (volume, volume, volume);
        v.flags |= slave::VOLUME_OLD;
    }

    fn init_vibrato(&mut self, h: usize) {
        if self.has(head::OLD_EFFECTS) {
            let s = self.of(h);
            self.slaves[s].flags |= slave::PITCH;
            self.vibrate(h, s, self.hosts[h].vibrato.last);
        } else {
            self.vibrato(h);
        }
    }

    fn init_volume_column(&mut self, h: usize) {
        let host = &mut self.hosts[h];
        let column = host.volume_column;
        if host.mask & 0x44 == 0 || column & 127 < 65 {
            return;
        }
        let n = (column & 127) - 65 + if column & 128 != 0 { 60 } else { 0 };
        let (command, value) = (n / 10, n % 10);
        host.volume_command = command;
        if value > 0 {
            match command {
                0..=3 => host.volume_value = value,
                4 | 5 => host.efg = value << 2,
                6 => {
                    let speed = [1, 4, 8, 16, 32, 64, 96, 128, 255][usize::from(value) - 1];
                    if self.song.has(head::COMPATIBLE_G) { host.g = speed } else { host.efg = speed }
                }
                _ => {}
            }
        }
        if !host.on() {
            if command == 7 && value != 0 {
                host.vibrato.depth = value << 2;
            }
            return;
        }
        let s = self.of(h);
        match command {
            0 | 1 => {
                let by = i32::from(self.hosts[h].volume_value);
                self.set_volume(h, s, i32::from(self.slaves[s].volume_set) + if command == 0 { by } else { -by });
            }
            2..=5 => self.hosts[h].flags |= host::VOLUME,
            6 => {
                self.hosts[h].flags |= host::VOLUME;
                self.init_porta(h);
            }
            _ => {
                let host = &mut self.hosts[h];
                host.flags |= host::VOLUME;
                if value != 0 {
                    host.vibrato.depth = value << 2;
                }
                self.init_vibrato(h);
            }
        }
    }

    /// What the volume column does between rows.
    fn volume_column(&mut self, h: usize) {
        let s = self.of(h);
        let host = &self.hosts[h];
        let (by, slide) = (i32::from(host.volume_value), i32::from(host.efg) << 2);
        match host.volume_command & 7 {
            command @ (2 | 3) => {
                let volume = i32::from(self.slaves[s].volume_set) + if command == 2 { by } else { -by };
                if !(0..=64).contains(&volume) {
                    self.hosts[h].flags &= !host::VOLUME;
                }
                self.set_volume(h, s, volume);
            }
            4 => self.slide(h, -slide),
            5 => self.slide(h, slide),
            6 => {
                let slide = if self.has(head::COMPATIBLE_G) { i32::from(host.g) << 2 } else { slide };
                if host.flags & host::SLIDING == 0 || slide == 0 {
                    return;
                }
                let (up, goal) = (host.misc[2] == 1, host.goal);
                self.bend(h, s, if up { slide } else { -slide });
                let v = &mut self.slaves[s];
                if up && (v.flags & slave::STOP != 0 || v.frequency >= goal) {
                    v.flags &= !slave::STOP;
                    self.hosts[h].flags |= host::ON;
                    v.frequency = goal;
                    self.hosts[h].flags &= !(host::SLIDING | host::VOLUME);
                } else if !up && v.frequency <= goal {
                    v.frequency = goal;
                    self.hosts[h].flags &= !(host::SLIDING | host::VOLUME);
                }
                v.frequency_set = v.frequency;
            }
            7 => self.vibrato(h),
            _ => {}
        }
    }

    // The beginning of a note.

    fn finish_init(&mut self, h: usize, flags: u16) {
        let random = self.hosts[h].flags & host::RANDOM != 0;
        self.hosts[h].flags = self.hosts[h].flags & 0xff00 | flags;
        if random {
            self.randomize(h);
        }
        self.init_volume_column(h);
    }

    /// Volume or panning from the volume column, or else the volume of the sample.
    fn init_volume(&mut self, h: usize, flags: u16) {
        let host = &self.hosts[h];
        let (column, mask) = (host.volume_column, host.mask);
        let volume = if mask & 0x44 != 0 && column <= 64 {
            column
        } else {
            let sample = host.sample;
            if mask & 0x44 != 0 && column & 127 < 65 {
                self.hosts[h].flags = host.flags & 0xff00 | flags;
                self.set_pan(h, column - 128);
            }
            match self.song.samples.get(usize::from(sample).wrapping_sub(1)) {
                Some(s) if mask & 0x22 != 0 => s.volume,
                _ => return self.finish_init(h, flags),
            }
        };
        self.hosts[h].volume_set = volume;
        if flags & host::ON != 0 {
            let s = self.of(h);
            let v = &mut self.slaves[s];
            (v.volume, v.volume_set) = (volume, volume);
            v.flags |= slave::VOLUME_OLD;
        }
        self.finish_init(h, flags);
    }

    fn init_voice(&mut self, h: usize, s: usize, flags: u16) {
        self.loop_info(s);
        let (mask, ins) = (self.hosts[h].mask, self.hosts[h].instrument);
        if mask & 0x66 == 0 {
            return self.finish_init(h, flags);
        }
        if self.has(head::INSTRUMENTS) && self.has(head::OLD_EFFECTS) && mask & 0x22 != 0 && ins != 255 {
            self.slaves[s].fade = 1024;
            self.init_instrument(h, s, usize::from(ins.wrapping_sub(1)));
        }
        self.init_volume(h, flags);
    }

    fn init_note(&mut self, h: usize) {
        let host = &self.hosts[h];
        let mut flags = host.flags & 0xff;
        let on = flags & host::ON != 0;
        if host.mask & 0x33 == 0 {
            return self.init_volume(h, flags);
        }
        let (note, s) = (host.note, self.of(h));
        if note >= 120 {
            if on {
                let v = &mut self.slaves[s];
                match note {
                    255 => {
                        v.flags |= slave::OFF;
                        return self.init_voice(h, s, flags);
                    }
                    254 => {
                        flags &= !host::ON;
                        v.flags |= slave::STOP;
                    }
                    _ => v.flags |= slave::FADE,
                }
            }
            return self.init_volume(h, flags);
        }
        if on && host.mask & 0x11 == 0 && self.slaves[s].note == host.raw_note && self.slaves[s].instrument == host.instrument {
            return self.init_volume(h, flags);
        }
        if on && host.mask & 0x44 != 0 && (193..=202).contains(&host.volume_column) {
            return self.init_volume_column(h);
        }
        let Some(s) = self.allocate(h, &mut flags) else { return self.init_volume(h, flags) };
        let hz = self.pitch(self.slaves[s].sample, note);
        let (host, v) = (&mut self.hosts[h], &mut self.slaves[s]);
        (v.volume, v.volume_set) = (host.volume_set, host.volume_set);
        let pan = self.song.samples[v.sample].pan;
        if !self.song.has(head::INSTRUMENTS) && pan & 0x80 != 0 {
            (host.pan, v.pan) = (pan & 127, pan & 127);
        }
        (v.position, v.fraction, v.frequency, v.frequency_set) = (0, 0, hz, hz);
        flags = (flags | host::ON) & !host::SLIDING;
        self.init_voice(h, s, flags);
    }

    // Commands, at the row they stand on.

    fn set_pan(&mut self, h: usize, pan: u8) {
        if self.hosts[h].on() {
            let s = self.of(h);
            let v = &mut self.slaves[s];
            (v.pan, v.pan_set) = (pan, pan);
            v.flags |= slave::PAN_OLD | slave::VOLUME_NEW;
        }
        self.hosts[h].pan = pan;
    }

    fn set_channel_volume(&mut self, h: usize, volume: i32) {
        let volume = volume.clamp(0, 64) as u8;
        if self.hosts[h].on() {
            let s = self.of(h);
            self.slaves[s].channel_volume = volume;
            self.slaves[s].flags |= slave::VOLUME_OLD;
        }
        self.hosts[h].volume = volume;
    }

    fn set_global(&mut self, volume: i32) {
        self.global = volume.clamp(0, 128) as u16;
        self.slaves[..VOICES].iter_mut().for_each(|v| v.flags |= slave::PAN_OLD | slave::VOLUME_OLD);
    }

    fn set_tempo(&mut self, tempo: u8) {
        self.tempo = tempo;
        self.mixer.tempo(tempo);
    }

    /// Volume slides of D, K and L.
    fn init_volume_slide(&mut self, h: usize) {
        let s = self.of(h);
        self.slaves[s].flags |= slave::VOLUME_OLD;
        let host = &mut self.hosts[h];
        let (up, down) = (host.dkl >> 4, host.dkl & 15);
        let now = i32::from(self.slaves[s].volume_set);
        match (up, down) {
            (_, 0) | (0, _) => {
                host.slide = if down == 0 { up as i8 } else { -(down as i8) };
                host.flags |= host::EFFECT;
                if host.slide.abs() == 15 {
                    self.volume_slide(h);
                }
            }
            (_, 15) | (15, _) => {
                host.slide = 0;
                let new = now + if down == 15 { i32::from(up) } else { -i32::from(down) };
                self.set_volume(h, s, new);
            }
            _ => {}
        }
    }

    fn init_pitch_slide(&mut self, h: usize, way: i32) {
        self.init_note(h);
        let host = &mut self.hosts[h];
        if host.value != 0 {
            host.efg = host.value;
        }
        let by = i32::from(host.efg);
        if !host.on() || by == 0 {
            return;
        }
        if by < 0xe0 {
            host.set_word(0, (by << 2) as u16);
            host.flags |= host::EFFECT;
        } else if by & 15 != 0 {
            self.slide(h, way * if by < 0xf0 { by & 15 } else { (by & 15) << 2 });
        }
    }

    /// The next note is on another sample; false if that one has no sound.
    fn change_sample(&mut self, h: usize, s: usize, sample: usize) -> bool {
        let v = &mut self.slaves[s];
        v.flags &= !(slave::STOP | slave::LOOP_NEW | slave::MUTED | slave::VOLUME_ENV | slave::PAN_ENV | slave::PITCH_ENV | slave::PAN_NEW);
        v.flags |= slave::NEW;
        let data = &self.song.samples[sample];
        (v.sample, v.vibrato_depth, v.backwards, v.fraction, v.position, v.sample_volume) = (sample, 0, false, 0, 0, data.global.wrapping_mul(2));
        if !data.there() {
            v.flags = slave::STOP;
            self.hosts[h].flags &= !host::ON;
            return false;
        }
        self.loop_info(s);
        true
    }

    /// Gliding to a note, for G and L and the volume column.
    fn init_porta(&mut self, h: usize) {
        let s = self.of(h);
        let compatible = self.has(head::COMPATIBLE_G);
        if self.hosts[h].mask & 0x22 != 0 && self.hosts[h].sample > 0 {
            let mut changed = false;
            if compatible {
                let v = &mut self.slaves[s];
                self.hosts[h].sample = v.sample as u16 + 1;
                v.sample_volume = self.song.samples[v.sample].global.wrapping_mul(2);
                changed = true;
            } else if self.hosts[h].sample != OUTSIDE {
                let sample = usize::from(self.hosts[h].sample) - 1;
                let v = &mut self.slaves[s];
                let old = std::mem::replace(&mut v.instrument, self.hosts[h].instrument);
                v.note = self.hosts[h].raw_note;
                changed = v.instrument != old || v.sample != sample;
                if v.sample != sample && !self.change_sample(h, s, sample) {
                    return;
                }
            }
            if changed && self.has(head::INSTRUMENTS) {
                let ins = usize::from(self.hosts[h].instrument.wrapping_sub(1));
                self.slaves[s].fade = 1024;
                let old = self.slaves[s].flags;
                self.init_instrument(h, s, ins);
                let v = &mut self.slaves[s];
                if old & slave::ON != 0 {
                    v.flags &= !slave::NEW;
                }
                v.sample_volume = ((u32::from(self.song.instruments[ins].volume) * u32::from(v.sample_volume)) >> 7) as u8;
            }
        }
        if self.has(head::INSTRUMENTS) || self.hosts[h].mask & 0x11 != 0 {
            let note = self.hosts[h].note;
            if note < 120 {
                if self.hosts[h].sample != OUTSIDE {
                    self.slaves[s].note = note;
                }
                self.hosts[h].goal = self.pitch(self.slaves[s].sample, note);
                self.hosts[h].flags |= host::SLIDING;
            } else if self.hosts[h].on() {
                match note {
                    255 => {
                        self.slaves[s].flags |= slave::OFF;
                        self.loop_info(s);
                    }
                    254 => {
                        self.hosts[h].flags &= !host::ON;
                        self.slaves[s].flags = slave::STOP;
                    }
                    _ => self.slaves[s].flags |= slave::FADE,
                }
            }
        }
        let (mask, column) = (self.hosts[h].mask, self.hosts[h].volume_column);
        let mut volume = (mask & 0x22 != 0).then(|| self.song.samples[self.slaves[s].sample].volume);
        if mask & 0x44 != 0 {
            if column <= 64 {
                volume = Some(column);
            } else if column & 127 < 65 {
                self.set_pan(h, column - 128);
            }
        }
        if let Some(volume) = volume {
            let v = &mut self.slaves[s];
            v.flags |= slave::VOLUME_OLD;
            (v.volume, v.volume_set, self.hosts[h].volume_set) = (volume, volume, volume);
        }
        let host = &mut self.hosts[h];
        if host.flags & host::SLIDING != 0 {
            let speed = u16::from(if compatible { host.g } else { host.efg }) << 2;
            if speed > 0 {
                host.set_word(0, speed);
                let now = self.slaves[s].frequency_set;
                if now != host.goal {
                    host.misc[2] = u8::from(now <= host.goal);
                    if host.flags & host::VOLUME == 0 {
                        host.flags |= host::EFFECT;
                    }
                }
            }
        }
        if host.flags & host::VOLUME == 0 {
            self.init_volume_column(h);
        }
    }

    fn init_command(&mut self, h: usize) {
        let host = &mut self.hosts[h];
        let value = host.value;
        let (hi, lo) = (value >> 4, value & 15);
        // Most do something with the note first and then their own work, but some the other way around.
        match host.command & 31 {
            // A: speed
            1 => {
                if value != 0 {
                    self.tick = self.tick.wrapping_sub(self.speed).wrapping_add(value.into());
                    self.speed = value.into();
                }
                self.init_note(h);
            }
            // B: go to another position
            2 => {
                self.next_order = u16::from(value).wrapping_sub(1);
                self.next_row = 0xfffe;
                self.init_note(h);
            }
            // C: go to the next one
            3 => {
                if !self.looping {
                    (self.break_row, self.next_row) = (value.into(), 0xfffe);
                }
                self.init_note(h);
            }
            // D: slide of volume
            4 => {
                self.init_note(h);
                let host = &mut self.hosts[h];
                if value != 0 {
                    host.dkl = value;
                }
                if host.on() {
                    self.init_volume_slide(h);
                }
            }
            5 => self.init_pitch_slide(h, -1),
            6 => self.init_pitch_slide(h, 1),
            // G: glide to the note
            7 => {
                if value != 0 {
                    if self.song.has(head::COMPATIBLE_G) { host.g = value } else { host.efg = value }
                }
                if host.on() { self.init_porta(h) } else { self.init_note(h) }
            }
            // H and U: vibrato, four times finer in U
            command @ (8 | 21) => {
                if host.mask & 0x11 != 0 && (command == 21 || host.raw_note < 120) {
                    (host.vibrato.at, host.vibrato.last) = (0, 0);
                }
                if hi > 0 {
                    host.vibrato.speed = hi << 2;
                }
                if lo > 0 {
                    let depth = if command == 8 { lo << 2 } else { lo };
                    host.vibrato.depth = if self.song.has(head::OLD_EFFECTS) { depth << 1 } else { depth };
                }
                self.init_note(h);
                if self.hosts[h].on() {
                    self.hosts[h].flags |= host::EFFECT;
                    self.init_vibrato(h);
                }
            }
            // I: on and off
            9 => {
                self.init_note(h);
                let old = u8::from(self.has(head::OLD_EFFECTS));
                let host = &mut self.hosts[h];
                if value > 0 {
                    host.i = value;
                }
                if host.on() {
                    host.flags |= host::EFFECT;
                    (host.misc[0], host.misc[1]) = ((host.i & 15) + old, (host.i >> 4) + old);
                    self.tremor(h);
                }
            }
            // J: arpeggio
            10 => {
                self.init_note(h);
                let host = &mut self.hosts[h];
                host.set_word(0, 0);
                if value != 0 {
                    host.j = value;
                }
                if host.on() {
                    host.flags |= host::EFFECT;
                    host.set_word(2, 60 + u16::from(host.j >> 4));
                    host.set_word(4, 60 + u16::from(host.j & 15));
                }
            }
            // K: vibrato and slide of volume
            11 => {
                if value > 0 {
                    host.dkl = value;
                }
                self.init_note(h);
                if self.hosts[h].on() {
                    self.init_vibrato(h);
                    self.init_volume_slide(h);
                    self.hosts[h].flags |= host::EFFECT_ALWAYS;
                }
            }
            // L: glide and slide of volume
            12 => {
                if value > 0 {
                    host.dkl = value;
                }
                if host.on() {
                    self.init_porta(h);
                    self.init_volume_slide(h);
                }
            }
            // M and N: volume of the channel
            13 => {
                self.init_note(h);
                if value <= 64 {
                    self.set_channel_volume(h, value.into());
                }
            }
            14 => {
                if value > 0 {
                    host.n = value;
                }
                self.init_note(h);
                let host = &mut self.hosts[h];
                let now = i32::from(host.volume);
                match (host.n >> 4, host.n & 15) {
                    (up, 0) => (host.misc[0], host.flags) = (up, host.flags | host::EFFECT_ALWAYS),
                    (0, down) => (host.misc[0], host.flags) = (down.wrapping_neg(), host.flags | host::EFFECT_ALWAYS),
                    (up, 15) => self.set_channel_volume(h, now + i32::from(up)),
                    (15, down) => self.set_channel_volume(h, now - i32::from(down)),
                    _ => {}
                }
            }
            // O: begin inside the sample
            15 => {
                if value != 0 {
                    host.o = value;
                }
                self.init_note(h);
                let (host, s) = (&self.hosts[h], self.of(h));
                if host.mask & 0x33 != 0 && host.note < 120 && host.on() {
                    let mut at = i32::from(host.high_offset) << 16 | i32::from(host.o) << 8;
                    let old = self.has(head::OLD_EFFECTS);
                    let v = &mut self.slaves[s];
                    if at >= v.end {
                        if !old {
                            return;
                        }
                        at = v.end - 1;
                    }
                    (v.position, v.fraction, v.leaps) = (at, 0, true);
                }
            }
            // P: slide of panning
            16 => {
                if value > 0 {
                    host.p = value;
                }
                self.init_note(h);
                let s = self.of(h);
                let host = &mut self.hosts[h];
                let pan = if host.on() { self.slaves[s].pan_set } else { host.pan };
                if pan == SURROUND {
                    return;
                }
                let slide = |by: i32| (i32::from(pan) + by).clamp(0, 64) as u8;
                match (host.p >> 4, host.p & 15) {
                    (left, 0) => (host.misc[0], host.flags) = (left.wrapping_neg(), host.flags | host::EFFECT_ALWAYS),
                    (0, right) => (host.misc[0], host.flags) = (right, host.flags | host::EFFECT_ALWAYS),
                    (left, 15) => self.set_pan(h, slide(-i32::from(left))),
                    (15, right) => self.set_pan(h, slide(right.into())),
                    _ => {}
                }
            }
            // Q: begin again and again
            17 => {
                self.init_note(h);
                let host = &mut self.hosts[h];
                if value > 0 {
                    host.q = value;
                }
                if host.on() {
                    host.flags |= host::EFFECT;
                    if host.mask & 0x11 != 0 { host.retrig = host.q & 15 } else { self.retrigger(h) }
                }
            }
            // R: tremolo
            18 => {
                if hi > 0 {
                    host.tremolo.speed = hi << 2;
                }
                if lo > 0 {
                    host.tremolo.depth = lo << 1;
                }
                self.init_note(h);
                if self.hosts[h].on() {
                    self.hosts[h].flags |= host::EFFECT;
                    if self.has(head::OLD_EFFECTS) {
                        let s = self.of(h);
                        self.slaves[s].flags |= slave::VOLUME_NEW;
                        self.tremble(h, s, self.hosts[h].tremolo.last);
                    } else {
                        self.tremolo(h);
                    }
                }
            }
            19 => self.init_special(h),
            // T: tempo
            20 => {
                if value != 0 {
                    host.t = value;
                }
                let tempo = host.t;
                if tempo >= 32 {
                    self.set_tempo(tempo);
                    self.init_note(h);
                } else {
                    self.init_note(h);
                    self.hosts[h].flags |= host::EFFECT_ALWAYS;
                }
            }
            // V and W: volume of everything
            22 => {
                if value <= 128 {
                    self.set_global(value.into());
                }
                self.init_note(h);
            }
            23 => {
                self.init_note(h);
                let host = &mut self.hosts[h];
                if value > 0 {
                    host.w = value;
                }
                if host.w == 0 {
                    return;
                }
                let now = i32::from(self.global);
                match (host.w >> 4, host.w & 15) {
                    (up, 0) => (host.misc[0], host.flags) = (up, host.flags | host::EFFECT_ALWAYS),
                    (0, down) => (host.misc[0], host.flags) = (down.wrapping_neg(), host.flags | host::EFFECT_ALWAYS),
                    (up, 15) => self.set_global(now + i32::from(up)),
                    (15, down) => self.set_global(now - i32::from(down)),
                    _ => {}
                }
            }
            // X: panning
            24 => {
                self.init_note(h);
                self.set_pan(h, ((u16::from(value) + 2) >> 2) as u8);
            }
            // Y: panning to and fro
            25 => {
                if hi > 0 {
                    host.panbrello.speed = hi;
                }
                if lo > 0 {
                    host.panbrello.depth = lo << 1;
                }
                self.init_note(h);
                if self.hosts[h].on() {
                    self.hosts[h].flags |= host::EFFECT;
                    self.sway(h);
                }
            }
            // Z: messages, which are how filters are set
            26 => {
                self.init_note(h);
                let at = if value >= 128 { FIXED + 32 * usize::from(value & 127) } else { MACRO + 32 * usize::from(self.hosts[h].chosen_macro) };
                self.translate(Some(h), self.hosts[h].slave, at);
            }
            _ => self.init_note(h),
        }
    }

    fn init_special(&mut self, h: usize) {
        let row = self.row;
        let host = &mut self.hosts[h];
        if host.value != 0 {
            host.s = host.value;
        }
        let (kind, value) = (host.s >> 4, host.s & 15);
        (host.misc[0], host.misc[1]) = (host.s & 0xf0, value);
        match kind {
            3 if value <= 3 => host.vibrato.kind = value,
            4 if value <= 3 => host.tremolo.kind = value,
            5 if value <= 3 => (host.panbrello.kind, host.panbrello.at) = (value, 0),
            // A few ticks more
            6 => self.tick = self.tick.wrapping_add(value.into()),
            10 => host.high_offset = value,
            12 => host.flags |= host::EFFECT,
            // Later: nothing happens now
            13 => return host.flags |= host::EFFECT_ALWAYS,
            // The row over again
            14 if !self.row_delayed => (self.row_delay, self.row_delayed) = (value + 1, true),
            15 => host.chosen_macro = value,
            _ => {}
        }
        self.init_note(h);
        let s = self.of(h);
        let host = &mut self.hosts[h];
        match kind {
            7 => {
                let number = host.number;
                let past = |v: &&mut Slave| v.disowned && v.host == number;
                let past = |flag: u16, all: &mut [Slave]| all.iter_mut().filter(past).for_each(|v| v.flags |= flag);
                let on = host.on();
                let v = &mut self.slaves[s];
                match value {
                    0 => past(slave::STOP, &mut self.slaves),
                    1 => past(slave::OFF, &mut self.slaves),
                    2 => past(slave::FADE, &mut self.slaves),
                    3..=6 if on => v.nna = value - 3,
                    7..=12 if on => {
                        let flag = [slave::VOLUME_ENV, slave::PAN_ENV, slave::PITCH_ENV][usize::from(value - 7) / 2];
                        if value % 2 == 0 { v.flags |= flag } else { v.flags &= !flag }
                    }
                    _ => {}
                }
            }
            8 => self.set_pan(h, (((value << 4) | value) as u16 + 2 >> 2) as u8),
            9 if value == 1 => self.set_pan(h, SURROUND),
            // Repeats part of a pattern
            11 => {
                if value == 0 {
                    host.loop_row = row as u8;
                    return;
                }
                host.loop_count = if host.loop_count == 0 { value } else { host.loop_count - 1 };
                if host.loop_count != 0 {
                    self.next_row = u16::from(host.loop_row).wrapping_sub(1);
                    self.looping = true;
                } else {
                    host.loop_row = (row as u8).wrapping_add(1);
                }
            }
            _ => {}
        }
    }

    // Commands, in the ticks between rows.

    fn command(&mut self, h: usize) {
        let host = &self.hosts[h];
        let slide = i32::from(host.word(0));
        match host.command & 31 {
            4 => self.volume_slide(h),
            5 => self.slide(h, -i32::from(slide as i16)),
            6 => self.slide(h, i32::from(slide as i16)),
            7 => self.porta(h),
            8 | 21 => self.vibrato(h),
            9 => self.tremor(h),
            10 => self.arpeggio(h),
            11 => {
                self.vibrato(h);
                self.volume_slide(h);
            }
            12 => {
                if host.flags & host::SLIDING != 0 {
                    self.porta(h);
                    self.hosts[h].flags |= host::EFFECT;
                }
                self.volume_slide(h);
            }
            14 => self.set_channel_volume(h, i32::from(host.volume.wrapping_add(host.misc[0]) as i8)),
            16 => {
                let pan = if host.on() { self.slaves[self.of(h)].pan_set } else { host.pan };
                let pan = pan.wrapping_add(host.misc[0]);
                self.set_pan(h, if (pan as i8) < 0 { 0 } else { pan.min(64) });
            }
            17 => self.retrigger(h),
            18 => self.tremolo(h),
            19 => self.special(h),
            20 => {
                let by = i32::from(host.t);
                let tempo = i32::from(self.tempo);
                let new = if by & 0xf0 != 0 { (tempo + by - 16).min(255) } else { (tempo - by).max(32) };
                self.set_tempo(new as u8);
            }
            23 => self.set_global(i32::from(self.global) + i32::from(host.misc[0] as i8)),
            25 => self.sway(h),
            _ => {}
        }
    }

    fn volume_slide(&mut self, h: usize) {
        let s = self.of(h);
        let volume = self.slaves[s].volume_set.wrapping_add(self.hosts[h].slide as u8);
        let volume = i32::from(volume as i8);
        if !(0..=64).contains(&volume) {
            self.hosts[h].flags &= !host::EFFECT;
        }
        self.set_volume(h, s, volume);
    }

    fn slide(&mut self, h: usize, by: i32) {
        let s = self.of(h);
        self.bend(h, s, by);
        self.slaves[s].frequency_set = self.slaves[s].frequency;
    }

    fn porta(&mut self, h: usize) {
        let host = &self.hosts[h];
        if host.flags & host::SLIDING == 0 {
            return;
        }
        let (s, by, up, goal) = (self.of(h), i32::from(host.word(0) as i16), host.misc[2] == 1, host.goal);
        self.bend(h, s, if up { by } else { -by });
        let (host, v) = (&mut self.hosts[h], &mut self.slaves[s]);
        let there = if up { v.flags & slave::STOP != 0 || v.frequency >= goal } else { v.frequency <= goal };
        if there {
            if up {
                v.flags &= !slave::STOP;
                host.flags |= host::ON;
            }
            v.frequency = goal;
            host.flags &= !(host::EFFECT | host::EFFECT_ALWAYS | host::SLIDING);
        }
        v.frequency_set = v.frequency;
    }

    fn wave(&mut self, kind: u8, at: u8) -> i8 {
        if kind == 3 { ((self.random() & 127) as i8) - 64 } else { shape(kind, at) }
    }

    fn vibrato(&mut self, h: usize) {
        let s = self.of(h);
        self.slaves[s].flags |= slave::PITCH;
        let w = &mut self.hosts[h].vibrato;
        w.at = w.at.wrapping_add(w.speed);
        let (kind, at) = (w.kind, w.at);
        let by = self.wave(kind, at);
        self.hosts[h].vibrato.last = by;
        self.vibrate(h, s, by);
    }

    fn vibrate(&mut self, h: usize, s: usize, by: i8) {
        let by = swing(by, self.hosts[h].vibrato.depth);
        let by = if self.has(head::OLD_EFFECTS) { by.wrapping_neg() } else { by };
        self.bend(h, s, by.into());
    }

    fn tremolo(&mut self, h: usize) {
        let s = self.of(h);
        self.slaves[s].flags |= slave::VOLUME_OLD;
        let w = &mut self.hosts[h].tremolo;
        w.at = w.at.wrapping_add(w.speed);
        let (kind, at) = (w.kind, w.at);
        let by = self.wave(kind, at);
        self.hosts[h].tremolo.last = by;
        self.tremble(h, s, by);
    }

    fn tremble(&mut self, h: usize, s: usize, by: i8) {
        let by = swing(by, self.hosts[h].tremolo.depth);
        let v = &mut self.slaves[s];
        v.volume = (i32::from(v.volume) + i32::from(by)).clamp(0, 64) as u8;
    }

    fn sway(&mut self, h: usize) {
        if !self.hosts[h].on() {
            return;
        }
        let s = self.of(h);
        let w = &mut self.hosts[h].panbrello;
        let by = if w.kind >= 3 {
            w.at = w.at.wrapping_sub(1);
            if w.at as i8 <= 0 {
                w.at = w.speed;
                let by = self.wave(3, 0);
                self.hosts[h].panbrello.last = by;
            }
            self.hosts[h].panbrello.last
        } else {
            w.at = w.at.wrapping_add(w.speed);
            shape(w.kind, w.at)
        };
        let by = swing(by, self.hosts[h].panbrello.depth);
        let v = &mut self.slaves[s];
        if v.pan_set != SURROUND {
            v.pan = by.wrapping_add(v.pan_set as i8).clamp(0, 64) as u8;
            v.flags |= slave::PAN_OLD;
        }
    }

    fn tremor(&mut self, h: usize) {
        let s = self.of(h);
        let (host, v) = (&mut self.hosts[h], &mut self.slaves[s]);
        v.flags |= slave::VOLUME_OLD;
        host.tremor_count = host.tremor_count.wrapping_sub(1);
        if host.tremor_count as i8 <= 0 {
            host.tremor_on ^= 1;
            host.tremor_count = host.misc[usize::from(host.tremor_on)];
        }
        if host.tremor_on != 1 {
            v.volume = 0;
        }
    }

    fn arpeggio(&mut self, h: usize) {
        let s = self.of(h);
        let (host, v) = (&mut self.hosts[h], &mut self.slaves[s]);
        v.flags |= slave::PITCH;
        let at = host.word(0).wrapping_add(2);
        if at >= 6 {
            return host.set_word(0, 0);
        }
        host.set_word(0, at);
        let note = host.word(at.into());
        let hz = (i64::from(v.frequency) as u64).wrapping_mul(PITCH.get(usize::from(note)).copied().unwrap_or(0).into());
        v.frequency = if hz >> 48 != 0 { 0 } else { (hz >> 16) as u32 as i32 };
    }

    fn retrigger(&mut self, h: usize) {
        let host = &mut self.hosts[h];
        host.retrig = host.retrig.wrapping_sub(1);
        if host.retrig as i8 > 0 {
            return;
        }
        host.retrig = host.q & 15;
        let kind = host.q >> 4;
        let mut s = self.of(h);
        // The old one fades out in another place.
        if self.has(head::INSTRUMENTS) {
            if let Some(free) = self.slaves.iter().position(|v| v.flags & slave::ON == 0) {
                self.slaves[free] = self.slaves[s].clone();
                self.slaves[s].flags |= slave::STOP;
                self.slaves[s].disowned = true;
                s = free;
                self.hosts[h].slave = Some(s);
            }
        } else if s + HOSTS < SLAVES {
            let mut old = self.slaves[s].clone();
            old.flags |= slave::STOP;
            old.disowned = true;
            self.slaves[s + HOSTS] = old;
        }
        let v = &mut self.slaves[s];
        (v.fraction, v.position) = (0, 0);
        v.flags |= slave::VOLUME_NEW | slave::NEW | slave::LOOP_NEW;
        let now = v.volume_set;
        let new = match kind {
            0 | 8 => return,
            1..=5 => now.wrapping_sub(1 << (kind - 1)),
            6 => ((u16::from(now) << 1) / 3) as u8,
            7 => now >> 1,
            9..=13 => now.wrapping_add(1 << (kind - 9)),
            14 => ((u16::from(now) * 3) >> 1) as u8,
            _ => now << 1,
        };
        self.set_volume(h, s, if (new as i8) < 0 { 0 } else { new.into() });
    }

    fn special(&mut self, h: usize) {
        let s = self.of(h);
        let host = &mut self.hosts[h];
        let kind = host.misc[0];
        if kind != 0xd0 && (kind != 0xc0 || !host.on()) {
            return;
        }
        host.misc[1] = host.misc[1].wrapping_sub(1);
        if host.misc[1] as i8 > 0 {
            return;
        }
        if kind == 0xd0 {
            host.flags &= !(host::EFFECT | host::EFFECT_ALWAYS);
            self.init_note(h);
            self.after_init(h);
        } else {
            host.flags &= !host::ON;
            self.slaves[s].flags |= slave::STOP;
        }
    }

    // Rows.

    fn after_init(&mut self, h: usize) {
        self.hosts[h].flags |= host::NEW_ROW;
        if self.song.pan[self.hosts[h].number % HOSTS] & 128 != 0 && self.hosts[h].on() {
            let s = self.of(h);
            self.slaves[s].flags |= slave::MUTED;
        }
    }

    fn init_row(&mut self, h: usize) {
        let instruments = self.has(head::INSTRUMENTS);
        let host = &mut self.hosts[h];
        if host.mask & 0x33 != 0 {
            if !instruments || host.raw_note >= 120 || host.instrument == 0 {
                (host.note, host.sample) = (host.raw_note, host.instrument.into());
            } else {
                let i = &self.song.instruments[usize::from(host.instrument) - 1];
                let (note, sample) = i.notes[usize::from(host.raw_note)];
                (host.note, host.sample) = (note, sample.into());
                if (1..=128).contains(&i.midi_channel) {
                    host.midi_channel = if i.midi_channel == 17 { (host.number as u8 & 15) + 1 } else { i.midi_channel };
                    host.sample = OUTSIDE;
                }
                if host.sample == 0 {
                    return;
                }
            }
        }
        self.init_command(h);
        self.after_init(h);
    }

    fn byte(&mut self) -> u8 {
        self.pattern_at += 1;
        self.song.patterns[self.pattern].packed.get(self.pattern_at - 1).copied().unwrap_or(0)
    }

    /// The next channel in this row, with what it remembers changed; `None` at the end of the row.
    fn read(&mut self) -> Option<usize> {
        let n = self.byte();
        if n == 0 {
            return None;
        }
        let h = usize::from((n & 127).wrapping_sub(1) & 127);
        if n & 128 != 0 {
            self.hosts[h].mask = self.byte();
        }
        let mask = self.hosts[h].mask;
        if mask & 1 != 0 {
            self.hosts[h].raw_note = self.byte();
        }
        if mask & 2 != 0 {
            self.hosts[h].instrument = self.byte();
        }
        if mask & 4 != 0 {
            self.hosts[h].volume_column = self.byte();
        }
        if mask & 8 != 0 {
            self.hosts[h].old = [self.byte(), self.byte()];
        }
        Some(h)
    }

    fn read_row(&mut self) {
        self.looping = false;
        self.expected.1 = self.expected.1.wrapping_add(1);
        if self.expected != (self.pattern, self.row) {
            self.rows = self.song.patterns[self.pattern].rows;
            if self.next_row >= self.rows {
                self.next_row = 0;
            }
            self.row = self.next_row;
            self.expected = (self.pattern, self.row);
            self.pattern_at = 0;
            for _ in 0..self.row {
                while self.read().is_some() {}
            }
        }
        self.hosts[..HOSTS].iter_mut().for_each(|h| h.flags &= !(host::EFFECT | host::EFFECT_ALWAYS | host::NEW_ROW | host::VOLUME));
        while let Some(h) = self.read() {
            let host = &mut self.hosts[h];
            [host.command, host.value] = if host.mask & 0x88 != 0 { host.old } else { [0; 2] };
            if h < HOSTS {
                self.init_row(h);
            }
        }
    }

    fn next_row(&mut self) {
        let mut row = self.next_row.wrapping_add(1);
        if row >= self.rows {
            let mut order = self.next_order.wrapping_add(1);
            loop {
                let pattern = self.song.orders.get(usize::from(order)).copied();
                match pattern {
                    None => order = 0,
                    Some(254) => order += 1,
                    Some(200..) => {
                        order = 0;
                        self.loops += 1;
                        self.seen.clear();
                    }
                    Some(p) => {
                        self.pattern = p.into();
                        break;
                    }
                }
            }
            (self.order, self.next_order) = (order, order);
            row = std::mem::take(&mut self.break_row);
        }
        (self.row, self.next_row) = (row, row);
        self.read_row();
        let counts = self.hosts[..self.song.hosts].iter().map(|h| [h.loop_row, h.loop_count]).collect();
        let place = (self.order, self.row, counts);
        if self.seen.contains(&place) {
            self.seen.clear();
            self.loops += 1;
        }
        self.seen.insert(place);
    }

    fn update_song(&mut self) {
        self.tick = self.tick.wrapping_sub(1);
        if self.tick != 0 {
            for h in 0..HOSTS {
                if self.hosts[h].on() && self.hosts[h].flags & host::VOLUME != 0 {
                    self.volume_column(h);
                }
                let flags = self.hosts[h].flags;
                if flags & host::EFFECT_ALWAYS != 0 || flags & host::EFFECT != 0 && flags & host::ON != 0 {
                    self.command(h);
                }
            }
            return;
        }
        self.tick = self.speed;
        self.row_delay = self.row_delay.wrapping_sub(1);
        if self.row_delay == 0 {
            (self.row_delay, self.row_delayed) = (1, false);
            return self.next_row();
        }
        for h in 0..HOSTS {
            let mask = self.hosts[h].mask;
            if self.hosts[h].flags & host::NEW_ROW != 0 && mask & 0x88 != 0 {
                self.hosts[h].mask = mask & 0x88;
                self.init_command(h);
                self.hosts[h].mask = mask;
            }
        }
    }

    // Voices, every tick.

    fn vibrate_sample(&mut self, s: usize) {
        let [speed, depth, rate, kind] = self.song.samples[self.slaves[s].sample].vibrato;
        if depth == 0 {
            return;
        }
        let v = &mut self.slaves[s];
        v.vibrato_depth = v.vibrato_depth.wrapping_add(rate.into());
        if v.vibrato_depth >> 8 > depth.into() {
            v.vibrato_depth = u16::from(depth) << 8 | v.vibrato_depth & 255;
        }
        if speed == 0 {
            return;
        }
        if kind != 3 {
            v.vibrato_at = v.vibrato_at.wrapping_add(speed);
        }
        let at = v.vibrato_at;
        // Impulse Tracker looks for other shapes behind its tables, in whatever is there. A sine is the usual one.
        let by = i32::from(self.wave(if kind > 3 { 0 } else { kind }, at));
        let by = (by * i32::from(self.slaves[s].vibrato_depth >> 8)) >> 6;
        if by != 0 {
            self.bend_linear(s, by);
        }
    }

    fn update_instrument(&mut self, s: usize) {
        let song = self.song.clone();
        let v = &mut self.slaves[s];
        // Whoever jumped here by an effect may never have had one.
        let Some(i) = song.instruments.get(v.ins) else { return };
        let off = v.flags & slave::OFF != 0;
        if v.flags & slave::PITCH_ENV != 0 && step(&i.pitch_env, &mut v.pitch_env, off) {
            v.flags &= !slave::PITCH_ENV;
        }
        let bend = i32::from((v.pitch_env.value >> 8) as i16);
        if i.pitch_env.flags & env::FILTER != 0 {
            let open = (bend >> 6) + 128;
            v.filter_env = if open & 0xff00 != 0 { open - 1 } else { open } as u8;
            v.flags |= slave::VOLUME_NEW;
        } else if bend >> 3 != 0 {
            self.bend_linear(s, bend >> 3);
        }
        let v = &mut self.slaves[s];
        if v.flags & slave::PAN_ENV != 0 {
            v.flags |= slave::PAN_OLD;
            if step(&i.pan_env, &mut v.pan_env, off) {
                v.flags &= !slave::PAN_ENV;
            }
        }
        let mut stop = false;
        if v.flags & slave::VOLUME_ENV != 0 {
            v.flags |= slave::VOLUME_OLD;
            if step(&i.volume_env, &mut v.volume_env, off) {
                v.flags &= !slave::VOLUME_ENV;
                if v.volume_env.value & 0xff_0000 == 0 { stop = true } else { v.flags |= slave::FADE }
            } else if off && i.volume_env.flags & env::LOOP != 0 {
                v.flags |= slave::FADE;
            }
        } else if off {
            v.flags |= slave::FADE;
        }
        if v.flags & slave::FADE != 0 && !stop {
            v.fade = v.fade.wrapping_sub(i.fade_out);
            if v.fade as i16 <= 0 {
                v.fade = 0;
                stop = true;
            }
            v.flags |= slave::VOLUME_OLD;
        }
        if stop {
            if !v.disowned {
                v.disowned = true;
                self.hosts[v.host].flags &= !host::ON;
            }
            v.flags |= slave::VOLUME_OLD | slave::STOP;
        }
    }

    fn update_voice(&mut self, s: usize) {
        let instruments = self.has(head::INSTRUMENTS);
        if instruments && self.slaves[s].instrument != 255 {
            self.update_instrument(s);
        }
        let (global, apart) = (u32::from(self.global), i32::from(self.song.separation >> 1));
        let v = &mut self.slaves[s];
        if v.flags & slave::VOLUME_OLD != 0 {
            v.flags = v.flags & !slave::VOLUME_OLD | slave::VOLUME_NEW;
            let [volume, channel, sample] = [v.volume, v.channel_volume, v.sample_volume].map(u32::from);
            // Cut to 16 bits at every step.
            let cut = |v: u32| v & 0xffff;
            v.loud = if instruments {
                let mut all = cut((volume * channel * u32::from(v.fade)) >> 7);
                all = cut((all * sample) >> 7);
                all = cut(all.wrapping_mul(cut(v.volume_env.value as u32 >> 8)) >> 14);
                (all * global) >> 7
            } else {
                (((volume * channel * sample) >> 4) * global) >> 7
            } as u16;
            v.soft = (v.loud >> 8) as u8;
        }
        if v.flags & slave::PAN_OLD != 0 {
            v.flags = v.flags & !slave::PAN_OLD | slave::PAN_NEW;
            v.final_pan = if v.pan == SURROUND {
                v.pan
            } else {
                let mut pan = i32::from(v.pan as i8);
                if instruments {
                    let room = i32::from((32 - i32::from((32i8.wrapping_sub(v.pan as i8)).unsigned_abs())) as i8);
                    pan += (room * i32::from((v.pan_env.value >> 16) as i8)) >> 5;
                }
                ((i32::from((pan - 32) as i8) * apart) >> 6) as u8
            }
            .wrapping_add(if v.pan == SURROUND { 0 } else { 32 });
        }
        self.vibrate_sample(s);
    }

    fn update(&mut self) {
        for v in self.slaves.iter_mut().filter(|v| v.flags & slave::ON != 0) {
            if v.volume != v.volume_set {
                v.volume = v.volume_set;
                v.flags |= slave::VOLUME_OLD;
            }
            if v.frequency != v.frequency_set {
                v.frequency = v.frequency_set;
                v.flags |= slave::PITCH;
            }
        }
        self.update_song();
        for s in 0..if self.has(head::INSTRUMENTS) { SLAVES } else { VOICES } {
            if self.slaves[s].flags & slave::ON != 0 {
                self.update_voice(s);
            }
        }
    }

    /// What the mixer is about to play.
    fn heard(&self, v: &Slave) -> Option<Voice> {
        if v.flags & slave::ON == 0 || v.end <= v.begin {
            return None;
        }
        let sides = match v.final_pan {
            _ if !self.has(head::STEREO) => [1.0; 2],
            SURROUND => [1.0, -1.0],
            pan => [2.0 - f32::from(pan) / 32.0, f32::from(pan) / 32.0],
        };
        let stop = v.flags & slave::STOP != 0;
        Some(Voice {
            channel: v.host,
            start: v.flags & slave::NEW != 0 || v.leaps,
            stop,
            path: Path { sample: v.sample, around: v.around, begin: v.begin as usize, end: v.end as usize },
            at: f64::from(v.position.max(0)) + f64::from(v.fraction) / 65536.0,
            backwards: v.backwards && v.around == Loop::PingPong,
            hz: f64::from(v.frequency as u32),
            volume: if stop || v.flags & slave::MUTED != 0 { 0.0 } else { f32::from(v.loud) / 32768.0 },
            ease: Some(Ease::Curve(SETTLES)),
            sides,
            filter: None,
        })
    }
}

/// How far something swings at `by`, of 64, with this depth.
fn swing(by: i8, depth: u8) -> i8 {
    ((((i32::from(by) * i32::from(depth as i8)) << 2) + 128) >> 8) as i8
}

/// Moves an envelope on by a tick; true when it has come to its end.
fn step(e: &super::load::Envelope, now: &mut EnvState, off: bool) -> bool {
    if now.tick < now.next {
        now.tick += 1;
        now.value = now.value.wrapping_add(now.delta);
        return false;
    }
    let point = |n: u8| e.points.get(usize::from(n)).map_or((0, 0), |p| (i32::from(p.0), p.1 as i16));
    let (height, at) = point(now.node);
    now.value = height << 16;
    let next = i16::from(now.node) + 1;
    let (looped, held) = (e.flags & env::LOOP != 0, e.flags & env::SUSTAIN != 0 && !off);
    if looped || held {
        let [begin, end] = if held { e.sustain } else { e.around };
        if next > end.into() {
            now.node = begin;
            now.next = point(begin).1;
            now.tick = now.next;
            return false;
        }
    }
    if next >= e.count.into() {
        return true;
    }
    let (goal, then) = point(next as u8);
    now.next = then;
    now.tick = at.wrapping_add(1);
    let ticks = match then.wrapping_sub(at) {
        0 => 1,
        t => i32::from(t),
    };
    now.delta = ((goal - height) << 16) / ticks;
    now.node = next as u8;
    false
}

impl Tracker for Replayer {
    fn tick(&mut self) -> Option<usize> {
        self.update();
        if self.mixer.mute {
            self.voices = self.slaves[..VOICES].iter().map(|v| self.heard(v)).collect();
        }
        self.mixer.run(&mut self.hosts, &mut self.slaves, &self.song.samples);
        for (voice, v) in self.voices.iter_mut().zip(&self.slaves) {
            if let Some(voice) = voice {
                voice.filter = (v.ring[0] > 0.0).then_some(v.ring);
            }
        }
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

    fn place(&self) -> Place {
        Place { position: self.order.into(), row: self.row.into() }
    }

    fn loops(&self) -> u32 {
        self.loops
    }

    fn level(&self) -> f32 {
        f32::from(self.song.mix) / 128.0
    }

    fn hear(&mut self, only: Audible) {
        self.mixer.heard = only;
    }

    fn mute(&mut self, on: bool) {
        self.mixer.mute = on;
    }
}
