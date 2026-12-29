//! The file format, after LoadIT in it2play.
use crate::engine::Ready;
use crate::formats::reader::{End, Reader, text};
pub use crate::formats::tracker::Data;
use std::fmt;
use std::sync::Arc;

pub const HOSTS: usize = 64;
/// Numbers in patterns go up to 255, whether there is anything behind them or not.
const SLOTS: usize = 256;
const MIDI: usize = (9 + 16 + 128) * 32;

/// Flags in the head of a song.
pub mod head {
    pub const STEREO: u16 = 1;
    pub const INSTRUMENTS: u16 = 4;
    pub const LINEAR: u16 = 8;
    pub const OLD_EFFECTS: u16 = 16;
    pub const COMPATIBLE_G: u16 = 32;
    /// Not from Impulse Tracker: ModPlug Tracker writes it when the filters were meant to reach higher, and calculated its way.
    pub const WIDE_FILTER: u16 = 0x1000;
}

/// Flags of a sample.
pub mod flag {
    pub const THERE: u8 = 1;
    pub const WIDE: u8 = 2;
    pub const STEREO: u8 = 4;
    pub const PACKED: u8 = 8;
    pub const LOOP: u8 = 16;
    pub const SUSTAIN: u8 = 32;
    pub const PINGPONG: u8 = 64;
    pub const SUSTAIN_PINGPONG: u8 = 128;
}

/// Flags of an envelope.
pub mod env {
    pub const ON: u8 = 1;
    pub const LOOP: u8 = 2;
    pub const SUSTAIN: u8 = 4;
    pub const CARRY: u8 = 8;
    pub const FILTER: u8 = 128;
}

#[derive(Debug, PartialEq, Eq)]
pub enum LoadError {
    NotIt,
    TooShort,
    TooMany,
    NoPatterns,
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Self::NotIt => "not an Impulse Tracker module",
            Self::TooShort => "the file ends too soon",
            Self::TooMany => "more instruments, samples or patterns than Impulse Tracker can hold",
            Self::NoPatterns => "nothing to play in it",
        })
    }
}

impl std::error::Error for LoadError {}

impl From<End> for LoadError {
    fn from(_: End) -> Self {
        Self::TooShort
    }
}

#[derive(Clone, Default)]
pub struct Envelope {
    pub flags: u8,
    pub count: u8,
    /// First and last point of the loop, and of the one that holds until the note is let go.
    pub around: [u8; 2],
    pub sustain: [u8; 2],
    /// Height and tick.
    pub points: [(i8, u16); 25],
}

#[derive(Clone)]
pub struct Instrument {
    pub name: String,
    /// What happens to a note when the next one comes, how doubles are found, and what happens to them.
    pub nna: u8,
    pub dct: u8,
    pub dca: u8,
    pub fade_out: u16,
    pub pitch_pan: i8,
    pub pitch_pan_centre: u8,
    pub volume: u8,
    pub pan: u8,
    pub random_volume: u8,
    pub random_pan: u8,
    pub cutoff: u8,
    pub resonance: u8,
    pub midi_channel: u8,
    pub midi_program: u8,
    pub midi_bank: u16,
    /// Note and sample for each note.
    pub notes: [(u8, u8); 120],
    pub volume_env: Envelope,
    pub pan_env: Envelope,
    pub pitch_env: Envelope,
}

impl Default for Instrument {
    fn default() -> Self {
        Self {
            name: String::new(), nna: 0, dct: 0, dca: 0, fade_out: 0, pitch_pan: 0, pitch_pan_centre: 0, volume: 0, pan: 0, random_volume: 0, random_pan: 0, cutoff: 0, resonance: 0,
            midi_channel: 0, midi_program: 0, midi_bank: 0, notes: [(0, 0); 120], volume_env: Envelope::default(), pan_env: Envelope::default(), pitch_env: Envelope::default(),
        }
    }
}

#[derive(Default)]
pub struct Sample {
    pub name: String,
    pub global: u8,
    pub flags: u8,
    pub volume: u8,
    pub pan: u8,
    pub length: u32,
    pub around: [u32; 2],
    pub sustain: [u32; 2],
    pub c5: u32,
    /// Speed, depth, rate and shape.
    pub vibrato: [u8; 4],
    /// Two bytes longer than `length`, for reading between samples; see `mixer`.
    pub data: Data,
    /// The right side. Impulse Tracker never played it.
    pub right: Data,
}

impl Sample {
    pub fn there(&self) -> bool {
        self.flags & flag::THERE != 0
    }
}

pub struct Pattern {
    pub rows: u16,
    pub packed: Vec<u8>,
}

pub struct Song {
    pub name: String,
    /// The version of the program that wrote it.
    pub made_with: u16,
    pub flags: u16,
    pub global: u8,
    pub mix: u8,
    pub speed: u8,
    pub tempo: u8,
    pub separation: u8,
    pub pan: [u8; HOSTS],
    pub volume: [u8; HOSTS],
    pub orders: [u8; 256],
    pub instruments: Vec<Instrument>,
    pub samples: Vec<Sample>,
    pub patterns: Vec<Pattern>,
    pub midi: Vec<u8>,
    pub message: String,
    /// The same, line by line.
    pub letter: Vec<String>,
    /// How many of each the file has.
    pub counts: [usize; 3],
    /// Channels that have anything to do.
    pub hosts: usize,
    /// Samples made ready for the engine, which stay with the song.
    pub ready: Arc<Ready>,
}

/// How a song tells the sound card about filters, if it does not say otherwise.
fn midi() -> Vec<u8> {
    let mut m = vec![0; MIDI];
    let mut put = |n: usize, s: &str| m[32 * n..][..s.len()].copy_from_slice(s.as_bytes());
    for (n, s) in [(0, "FF"), (1, "FC"), (3, "9c n v"), (4, "9c n 0"), (7, "Bc 0 a 20 b"), (8, "Cc p"), (9, "F0F000z")] {
        put(n, s);
    }
    (0..16).for_each(|n| put(25 + n, &format!("F0F001{:02X}", 8 * n)));
    m
}

pub fn is_song(head: &[u8]) -> bool {
    head.starts_with(b"IMPM")
}

impl Song {
    pub fn load(data: &[u8]) -> Result<Self, LoadError> {
        if !is_song(data) {
            return Err(LoadError::NotIt);
        }
        let mut r = Reader { data, at: 4 };
        let name = r.text(25)?;
        r.seek(32);
        let [orders, instruments, samples, patterns] = [r.word()?, r.word()?, r.word()?, r.word()?].map(usize::from);
        let (made_with, compatible, flags, special) = (r.word()?, r.word()?, r.word()?, r.word()?);
        let [global, mix, speed, tempo, separation, _] = [r.byte()?, r.byte()?, r.byte()?, r.byte()?, r.byte()?, r.byte()?];
        let (message_length, message_at) = (r.word()?, r.long()?);
        r.skip(4);
        let (pan, volume) = (r.take(HOSTS)?.try_into().unwrap(), r.take(HOSTS)?.try_into().unwrap());
        // It wrote no more than this, but others do.
        if orders > 257 || instruments >= SLOTS || samples >= SLOTS || patterns > 200 {
            return Err(LoadError::TooMany);
        }
        let mut order = [255; 256];
        // The last one is the end of the list and not read.
        let list = r.take(orders.saturating_sub(1))?;
        order[..list.len()].copy_from_slice(list);
        let lists = 192 + orders;
        r.seek(lists + 4 * (instruments + samples + patterns));
        if special & 2 != 0 {
            let n = r.word().unwrap_or(0);
            r.skip(8 * usize::from(n));
        }
        let mut macros = midi();
        if special & 8 != 0 {
            let m = r.most(MIDI);
            macros[..m.len()].copy_from_slice(m);
        }
        let written = if special & 1 != 0 { r.seek(message_at as usize).most(message_length.into()) } else { &[] };
        let written = &written[..written.iter().position(|&c| c == 0).unwrap_or(written.len())];
        let letter: Vec<String> = written.split(|&c| c == 13).map(text).collect();
        let message = text(written);
        let mut pointers = |n: usize, from: usize| (0..n).map(|k| r.seek(lists + 4 * (from + k)).long().map(|v| v as usize)).collect::<Result<Vec<_>, _>>();
        let (at_ins, at_smp, at_pat) = (pointers(instruments, 0)?, pointers(samples, instruments)?, pointers(patterns, instruments + samples)?);

        let mut ins: Vec<Instrument> = Vec::with_capacity(SLOTS);
        for at in at_ins {
            ins.push(if at == 0 { Instrument::default() } else if compatible >= 0x200 { instrument(r.seek(at))? } else { old_instrument(r.seek(at))? });
        }
        ins.resize_with(SLOTS, Instrument::default);
        let (mut smp, mut places) = (Vec::with_capacity(SLOTS), Vec::new());
        for at in at_smp {
            let (s, place) = if at == 0 { Default::default() } else { sample(&mut r, at)? };
            smp.push(s);
            places.push(place);
        }
        // Old versions left samples with one side marked as stereo. Then what should be the right side belongs to another, or is not
        // there at all.
        for (n, s) in smp.iter_mut().enumerate().filter(|(_, s)| s.flags & flag::STEREO != 0) {
            let [_, right, end] = places[n];
            if end > data.len() || places.iter().any(|p| (right..end).contains(&p[0])) {
                (s.flags, s.right) = (s.flags & !flag::STEREO, Data::default());
            }
        }
        smp.resize_with(SLOTS, Sample::default);
        let mut pats = Vec::with_capacity(200);
        for at in at_pat {
            let empty = Pattern { rows: 64, packed: Vec::new() };
            if at == 0 || at >= data.len() {
                pats.push(empty);
                continue;
            }
            let (length, rows) = (r.seek(at).word()?, r.word()?);
            r.skip(4);
            pats.push(if length == 0 || rows == 0 { empty } else { Pattern { rows, packed: r.most(length.into()).to_vec() } });
        }
        pats.resize_with(200, || Pattern { rows: 64, packed: Vec::new() });
        // It starts again at the beginning, so without a pattern there it would look for one for ever.
        if !order.iter().find(|&&o| o != 254).is_some_and(|o| *o < 200) || patterns == 0 {
            return Err(LoadError::NoPatterns);
        }
        let hosts = hosts(&pats, &order);
        Ok(Self {
            name, made_with, flags, global: global.min(128), mix: mix.min(128), speed: speed.max(1), tempo: tempo.max(31), separation: separation.min(128), pan, volume, orders: order,
            instruments: ins, samples: smp, patterns: pats, midi: macros, message, letter, counts: [instruments, samples, patterns], hosts, ready: Arc::default(),
        })
    }

    pub fn tracker(&self) -> &'static str {
        match self.made_with >> 12 {
            1 => "Schism Tracker",
            5 => "OpenMPT",
            _ => "Impulse Tracker",
        }
    }

    pub fn positions(&self) -> usize {
        self.orders.iter().take_while(|&&o| o != 255).filter(|&&o| o < 200).count()
    }

    /// Samples that have a sound.
    pub fn sounds(&self) -> usize {
        self.samples.iter().filter(|s| s.there() && s.length > 0).count()
    }

    pub fn has(&self, flag: u16) -> bool {
        self.flags & flag != 0
    }
}

/// One more than the last channel that a pattern of the song uses.
fn hosts(patterns: &[Pattern], orders: &[u8]) -> usize {
    let mut most = 1;
    for p in orders.iter().filter_map(|&o| patterns.get(usize::from(o))) {
        let (mut at, mut masks, mut b) = (0, [0u8; 128], p.packed.iter());
        while let Some(&c) = b.next() {
            if c == 0 {
                at += 1;
                if at >= p.rows { break } else { continue }
            }
            let n = usize::from(c & 127).wrapping_sub(1).min(127);
            if c & 128 != 0 {
                masks[n] = b.next().copied().unwrap_or(0);
            }
            let m = masks[n];
            let skip = usize::from(m & 1 != 0) + usize::from(m & 2 != 0) + usize::from(m & 4 != 0) + 2 * usize::from(m & 8 != 0);
            (0..skip).for_each(|_| { b.next(); });
            if n < HOSTS && m & 0xbb != 0 {
                most = most.max(n + 1);
            }
        }
    }
    most
}

fn notes(r: &mut Reader) -> Result<[(u8, u8); 120], LoadError> {
    let mut notes = [(0, 0); 120];
    for n in &mut notes {
        *n = (r.byte()?, r.byte()?);
    }
    Ok(notes)
}

fn instrument(r: &mut Reader) -> Result<Instrument, LoadError> {
    r.skip(4 + 13);
    let mut i = Instrument { nna: r.byte()?, dct: r.byte()?, dca: r.byte()?, fade_out: r.word()?, pitch_pan: r.byte()? as i8, pitch_pan_centre: r.byte()?, volume: r.byte()?, pan: r.byte()?, random_volume: r.byte()?, random_pan: r.byte()?, ..Instrument::default() };
    r.skip(4);
    i.name = r.text(26)?;
    (i.cutoff, i.resonance, i.midi_channel, i.midi_program, i.midi_bank) = (r.byte()?, r.byte()?, r.byte()?, r.byte()?, r.word()?);
    i.notes = notes(r)?;
    for e in [&mut i.volume_env, &mut i.pan_env, &mut i.pitch_env] {
        (e.flags, e.count, e.around, e.sustain) = (r.byte()?, r.byte()?, [r.byte()?, r.byte()?], [r.byte()?, r.byte()?]);
        for p in &mut e.points {
            *p = (r.byte()? as i8, r.word()?);
        }
        r.skip(1);
    }
    Ok(i)
}

/// Of Impulse Tracker 1.
fn old_instrument(r: &mut Reader) -> Result<Instrument, LoadError> {
    r.skip(4 + 13);
    let mut i = Instrument { pitch_pan_centre: 60, volume: 128, pan: 32 + 128, ..Instrument::default() };
    let e = &mut i.volume_env;
    (e.flags, e.around, e.sustain) = (r.byte()?, [r.byte()?, r.byte()?], [r.byte()?, r.byte()?]);
    r.skip(2);
    (i.fade_out, i.nna, i.dct) = (r.word()?.wrapping_mul(2), r.byte()?, r.byte()?);
    r.skip(4);
    i.name = r.text(26)?;
    r.skip(6);
    i.notes = notes(r)?;
    r.skip(200);
    for p in &mut i.volume_env.points {
        let w = r.word()?;
        if w == 0xffff {
            break;
        }
        *p = ((w >> 8) as i8, w & 0xff);
        i.volume_env.count += 1;
    }
    for e in [&mut i.pan_env, &mut i.pitch_env] {
        (e.count, e.points[1].1) = (2, 99);
    }
    Ok(i)
}

/// A sample, and where in the file it begins, where its right side does if it has one, and where that ends.
fn sample(r: &mut Reader, at: usize) -> Result<(Sample, [usize; 3]), LoadError> {
    r.seek(at + 4 + 13);
    let mut s = Sample { global: r.byte()?, flags: r.byte()?, volume: r.byte()?, name: r.text(26)?, ..Sample::default() };
    let convert = r.byte()?;
    (s.pan, s.length, s.around, s.c5, s.sustain) = (r.byte()?, r.long()?, [r.long()?, r.long()?], r.long()?, [r.long()?, r.long()?]);
    let from = r.long()? as usize;
    s.vibrato = [r.byte()?, r.byte()?, r.byte()?, r.byte()?];
    let packed = s.flags & flag::PACKED != 0;
    // Twice added up only makes sense when it is packed, and a few of the others were never used.
    if from == 0 || !s.there() || s.length == 0 || convert & 0b1111_1010 != 0 || convert & 4 != 0 && !packed {
        s.length = 0;
        return Ok((s, [0; 3]));
    }
    // Damaged files ask for gigabytes. Nothing packs better than eight to one.
    let there = r.data.len().saturating_sub(from);
    let n = (s.length as usize).min(if packed { 9 * there } else { there });
    r.seek(from);
    let wide = s.flags & flag::WIDE != 0;
    let one = |r: &mut Reader| {
        let mut d = match (wide, packed) {
            (false, false) => Data::Narrow(r.most(n).iter().map(|&b| b as i8).collect()),
            (true, false) => Data::Wide(r.most(2 * n).chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect()),
            (false, true) => Data::Narrow(unpack::<8>(r, n, convert & 4 != 0).into_iter().map(|v| v as i8).collect()),
            (true, true) => Data::Wide(unpack::<16>(r, n, convert & 4 != 0)),
        };
        if convert & 1 == 0 {
            match &mut d {
                Data::Narrow(d) => d.iter_mut().for_each(|v| *v ^= -128),
                Data::Wide(d) => d.iter_mut().for_each(|v| *v ^= i16::MIN),
            }
        }
        match &mut d {
            Data::Narrow(d) => d.resize(n, 0),
            Data::Wide(d) => d.resize(n, 0),
        }
        d
    };
    s.data = one(r);
    let mut place = [from, r.at, r.at];
    if s.flags & flag::STEREO != 0 {
        s.right = one(r);
        // One that is cut off ends where it should have ended.
        place[2] = if packed { r.at } else { place[1] + (n << usize::from(wide)) };
    }
    s.length = n as u32;
    // A loop that ends where there is nothing.
    for (l, f) in [(&mut s.around, flag::LOOP), (&mut s.sustain, flag::SUSTAIN)] {
        l[1] = l[1].min(s.length);
        if l[0] >= l[1] {
            s.flags &= !f;
        }
    }
    super::mixer::finish(&mut s);
    Ok((s, place))
}

/// Bits from the lowest up.
struct Bits<'a> {
    data: &'a [u8],
    at: usize,
}

impl Bits<'_> {
    fn take(&mut self, n: u32) -> u32 {
        let word = (0..4).fold(0, |w, k| w | u32::from(self.data.get(self.at / 8 + k).copied().unwrap_or(0)) << (8 * k));
        let v = word >> (self.at % 8) & ((1 << n) - 1);
        self.at += n as usize;
        v
    }

    fn over(&self) -> bool {
        self.at >= 8 * self.data.len()
    }
}

/// Samples as differences of as few bits as they need, in blocks of 32 KB.
fn unpack<const BITS: u32>(r: &mut Reader, n: usize, twice: bool) -> Vec<i16> {
    let mut out = Vec::with_capacity(n);
    let signed = |v: u32, bits: u32| ((v << (32 - bits)) as i32) >> (32 - bits);
    while out.len() < n {
        let Ok(length) = r.word() else { break };
        let mut b = Bits { data: r.most(length.into()), at: 0 };
        let block = (n - out.len()).min(0x8000 / (BITS as usize / 8));
        let (mut width, mut last, mut sum, mut made) = (BITS + 1, 0i32, 0i32, 0);
        while made < block && !b.over() {
            let v = b.take(width);
            // A few values in each width stand for another width.
            let next = if width <= 6 {
                (v == 1 << (width - 1)).then(|| b.take(if BITS == 8 { 3 } else { 4 }) + 1)
            } else if width <= BITS {
                let border = (((1u32 << BITS) - 1) >> (BITS - width) >> 1) - BITS / 2;
                (v > border && v <= border + BITS).then(|| v - border)
            } else {
                (v & 1 << BITS != 0).then(|| (v + 1) & 0xff)
            };
            match next {
                Some(w) => {
                    width = if width <= BITS && w >= width { w + 1 } else { w };
                    if width == 0 || width > BITS + 1 {
                        break;
                    }
                }
                None => {
                    last = signed((last + signed(v, width.min(BITS))) as u32, BITS);
                    sum = signed((sum + last) as u32, BITS);
                    out.push(if twice { sum } else { last } as i16);
                    made += 1;
                }
            }
        }
        out.resize(out.len() + block - made, 0);
    }
    out
}
