//! The file format, after pmplay.c in ft2play. FastTracker 2 also read modules for the Amiga with other than four
//! voices, and so does this.
use super::tables::PERIODS;
use crate::engine::Ready;
use crate::formats::reader::{End, Reader, text};
use crate::formats::tracker::{Data, Loop};
use std::fmt;
use std::sync::Arc;

const XM: &[u8] = b"Extended Module: ";
/// It had 32, others go further.
const CHANNELS: usize = 64;
const INSTRUMENTS: usize = 128;
/// Samples of an instrument.
pub const SAMPLES: usize = 16;
const INSTRUMENT_HEAD: usize = 263;
const NOTE: usize = 5;
/// So many bytes may be missing at the end of a file.
const MISSING: usize = 1 << 21;
pub const KEY_OFF: u8 = 97;

/// Flags of an envelope.
pub mod env {
    pub const ON: u8 = 1;
    pub const SUSTAIN: u8 = 2;
    pub const LOOP: u8 = 4;
}

#[derive(Debug, PartialEq, Eq)]
pub enum LoadError {
    NotXm,
    TooShort,
    Version,
    TooMany,
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Self::NotXm => "not a FastTracker 2 module",
            Self::TooShort => "the file ends too soon",
            Self::Version => "made by a version of FastTracker that nobody has seen",
            Self::TooMany => "more channels, patterns or instruments than fit in a module",
        })
    }
}

impl std::error::Error for LoadError {}

impl From<End> for LoadError {
    fn from(_: End) -> Self {
        Self::TooShort
    }
}

#[derive(Debug, Clone, Default)]
pub struct Envelope {
    pub flags: u8,
    pub count: u8,
    pub sustain: u8,
    /// First and last point of the loop.
    pub around: [u8; 2],
    /// Tick and height.
    points: [(i16, i16); 12],
}

impl Envelope {
    pub fn point(&self, n: u8) -> (i16, i16) {
        self.points.get(usize::from(n)).copied().unwrap_or_default()
    }

    pub fn has(&self, flag: u8) -> bool {
        self.flags & flag != 0
    }
}

/// The vibrato that an instrument has of its own.
#[derive(Debug, Clone, Copy, Default)]
pub struct Vibrato {
    pub kind: u8,
    pub sweep: u8,
    pub depth: u8,
    pub rate: u8,
}

#[derive(Default)]
pub struct Sample {
    pub name: String,
    pub volume: u8,
    pub pan: u8,
    pub fine: i8,
    pub relative: i8,
    /// All of it in points, without the one behind the end that lines are drawn to.
    pub length: usize,
    pub around: Loop,
    pub begin: usize,
    /// Where the loop ends, or the sample if it has none.
    pub end: usize,
    pub data: Data,
    /// Left and right, if it is in stereo. Then `data` is both at once.
    pub sides: Option<Box<[Data; 2]>>,
}

pub struct Instrument {
    pub name: String,
    /// Sample for each note.
    pub notes: [u8; 96],
    pub volume: Envelope,
    pub pan: Envelope,
    pub vibrato: Vibrato,
    pub fade_out: u16,
    pub mute: bool,
    /// Always `SAMPLES` of them.
    pub samples: Vec<Sample>,
}

impl Default for Instrument {
    fn default() -> Self {
        let samples = (0..SAMPLES).map(|_| Sample { volume: 64, pan: 128, ..Sample::default() }).collect();
        Self { name: String::new(), notes: [0; 96], volume: Envelope::default(), pan: Envelope::default(), vibrato: Vibrato::default(), fade_out: 0, mute: false, samples }
    }
}

/// Note, instrument, volume column, effect and its value.
pub type Note = [u8; NOTE];

#[derive(Default)]
pub struct Pattern {
    pub rows: u16,
    /// Empty if nothing happens in it.
    pub notes: Vec<Note>,
}

pub struct Song {
    pub name: String,
    pub made_with: String,
    pub channels: usize,
    pub orders: [u8; 256],
    pub length: u16,
    pub restart: u16,
    pub speed: u16,
    pub tempo: u16,
    /// Whether a slide covers as much of an octave at all pitches.
    pub linear: bool,
    pub patterns: Vec<Pattern>,
    /// The first one stands in for all that are not there.
    pub instruments: Vec<Option<Instrument>>,
    /// Samples made ready for the engine, which stay with the song.
    pub ready: Arc<Ready>,
}

/// How many voices a module for the Amiga has, if it is one with other than four.
fn voices(head: &[u8]) -> Option<usize> {
    let digit = |b: u8| b.is_ascii_digit().then(|| usize::from(b - b'0'));
    let n = match head.get(1080..1084)? {
        b"OCTA" | b"CD81" => 8,
        // Octalyser and Digital Tracker for the Atari, and TakeTracker for the PC.
        b"CD61" => 6,
        [b'F', b'A', b'0', n @ (b'4' | b'6' | b'8')] => usize::from(n - b'0'),
        [b'T', b'D', b'Z', n @ b'1'..=b'9'] => usize::from(n - b'0'),
        &[a, b'C', b'H', b'N'] => digit(a)?,
        &[a, b, b'C', b'H'] => digit(a)? * 10 + digit(b)?,
        _ => return None,
    };
    (1..=32).contains(&n).then_some(n)
}

pub fn is_song(head: &[u8]) -> bool {
    head.starts_with(XM)
}

pub fn is_mod(head: &[u8]) -> bool {
    voices(head).is_some()
}

/// Every point as the difference to the one before it.
fn sum<T: Copy + Default>(d: &mut [T], add: impl Fn(T, T) -> T) {
    let mut last = T::default();
    for v in d {
        last = add(last, *v);
        *v = last;
    }
}

/// From bytes, lengths in bytes and the flags to a sample ready to be mixed. Its loop is kept inside it.
fn sample(data: &[u8], length: usize, [begin, around]: [i32; 2], kind: u8, packed: bool) -> Sample {
    if kind & 32 != 0 {
        // Stereo, all of the left side first. FastTracker had no such samples: other programs made these songs, and it
        // would play one side after the other. Both at once is what they mean.
        let even = |v: usize| if kind & 16 != 0 { v / 2 & !1 } else { v / 2 };
        let side = |data| sample(data, even(length), [begin, around].map(|v| even(v.max(0) as usize) as i32), kind & !32, packed);
        let (left, right) = data.split_at(even(length).min(data.len()));
        let (mut both, right) = (side(left), side(right));
        let one = both.data.clone();
        match (&mut both.data, &right.data) {
            (Data::Narrow(l), Data::Narrow(r)) if right.length > 0 => l.iter_mut().zip(r).for_each(|(l, r)| *l = ((i16::from(*l) + i16::from(*r)) / 2) as i8),
            (Data::Wide(l), Data::Wide(r)) if right.length > 0 => l.iter_mut().zip(r).for_each(|(l, r)| *l = ((i32::from(*l) + i32::from(*r)) / 2) as i16),
            _ => return both,
        }
        both.sides = Some(Box::new([one, right.data]));
        return both;
    }
    // A file that has been cut off: the sample stays where it was, but not if hardly any of it is there.
    let length = if data.is_empty() { 0 } else if length > data.len() + MISSING { data.len() } else { length };
    let (wide, all) = (kind & 16 != 0, length as i32);
    let begin = begin.clamp(0, all);
    let around = around.max(0).min(all - begin);
    let data = if wide {
        let mut d: Vec<i16> = data.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
        d.resize(length / 2, 0);
        if packed {
            sum(&mut d, i16::wrapping_add);
        }
        d.push(0);
        Data::Wide(d)
    } else {
        let mut d: Vec<i8> = data.iter().map(|&b| b as i8).collect();
        d.resize(length, 0);
        if packed {
            sum(&mut d, i8::wrapping_add);
        }
        d.push(0);
        Data::Narrow(d)
    };
    let half = usize::from(wide);
    let [begin, around, turn, length] = [begin, around, begin + around, all].map(|v| v as usize >> half);
    let (looped, end) = match kind & 3 {
        _ if around == 0 => (Loop::Not, length),
        0 => (Loop::Not, length),
        1 => (Loop::Forward, begin + around),
        _ => (Loop::Mirror, begin + around),
    };
    let mut s = Sample { length, around: looped, begin: if looped == Loop::Not { 0 } else { begin }, end, data, ..Sample::default() };
    // What a line is drawn to at the end. With both kinds of loop at once, this one is of the wrong kind.
    if looped != Loop::Not {
        let from = if kind & 1 != 0 { begin } else { turn - 1 };
        match &mut s.data {
            Data::Narrow(d) => d[turn] = d[from],
            Data::Wide(d) => d[turn] = d[from],
        }
    }
    s
}

fn envelope(b: &[u8], count: u8, [sustain, begin, end]: [u8; 3], flags: u8) -> Envelope {
    let word = |i: usize| i16::from_le_bytes([b[i], b[i + 1]]);
    Envelope { flags, count: count.min(12), sustain, around: [begin, end], points: std::array::from_fn(|i| (word(4 * i), word(4 * i + 2))) }
}

/// The head of an instrument, and what is told about each of its samples.
struct Head {
    instrument: Instrument,
    samples: Vec<[u8; 40]>,
}

fn instrument_head(r: &mut Reader) -> Result<Head, LoadError> {
    let size = r.long()? as usize;
    // Longer ones are read as if they were not.
    let size = if (4..=INSTRUMENT_HEAD).contains(&size) { size } else { INSTRUMENT_HEAD };
    let mut b = [0; INSTRUMENT_HEAD];
    b[4..size].copy_from_slice(r.take(size - 4)?);
    let count = usize::from(u16::from_le_bytes([b[27], b[28]]));
    if count > 255 {
        return Err(LoadError::TooMany);
    }
    let instrument = Instrument {
        name: text(&b[4..26]),
        notes: b[33..129].try_into().unwrap(),
        volume: envelope(&b[129..177], b[225], [b[227], b[228], b[229]], b[233]),
        pan: envelope(&b[177..225], b[226], [b[230], b[231], b[232]], b[234]),
        vibrato: Vibrato { kind: b[235], sweep: b[236], depth: b[237], rate: b[238] },
        fade_out: u16::from_le_bytes([b[239], b[240]]),
        mute: b[247] == 1,
        ..Instrument::default()
    };
    let samples = (0..count).map(|_| Ok(r.take(40)?.try_into().unwrap())).collect::<Result<_, End>>()?;
    Ok(Head { instrument, samples })
}

/// `None` for an instrument without samples.
fn instrument(r: &mut Reader, head: Head) -> Option<Instrument> {
    let Head { mut instrument, samples } = head;
    for (n, h) in samples.iter().enumerate() {
        let long = |i: usize| i32::from_le_bytes(h[i..i + 4].try_into().unwrap());
        let length = long(0).max(0) as usize;
        let data = r.most(length);
        // It only holds so many, but all have to be read.
        if let Some(s) = instrument.samples.get_mut(n) {
            *s = Sample { name: text(&h[18..40]), volume: h[12].min(64), fine: h[13] as i8, pan: h[15], relative: h[16] as i8, ..sample(data, length, [long(4), long(8)], h[14], true) };
        }
    }
    (!samples.is_empty()).then_some(instrument)
}

fn patterns(r: &mut Reader, count: usize, channels: usize, old: bool) -> Result<Vec<Pattern>, LoadError> {
    (0..count).map(|_| {
        let from = r.at;
        let size = r.long()? as usize;
        r.skip(1);
        let rows = if old { u16::from(r.byte()?) + 1 } else { r.word()? };
        let length = usize::from(r.word()?);
        if rows > 256 {
            return Err(LoadError::TooMany);
        }
        let at = r.at;
        r.seek(from.saturating_add(size).max(at));
        let mut packed = r.most(length).iter().copied();
        let mut next = || packed.next().unwrap_or(0);
        let mut notes: Vec<Note> = Vec::new();
        for _ in 0..if length > 0 { usize::from(rows) * channels } else { 0 } {
            let first = next();
            let mut note = [first, 0, 0, 0, 0];
            if first & 0x80 != 0 {
                note = std::array::from_fn(|i| if first & 1 << i != 0 { next() } else { 0 });
            } else {
                note[1..].iter_mut().for_each(|v| *v = next());
            }
            if note[0] > KEY_OFF {
                note[0] = 0;
            }
            notes.push(note);
        }
        // An empty one becomes 64 rows long, however many it had.
        Ok(if notes.iter().all(|n| *n == [0; NOTE]) { Pattern { rows: 64, notes: Vec::new() } } else { Pattern { rows, notes } })
    }).collect()
}

impl Song {
    pub fn load(data: &[u8]) -> Result<Self, LoadError> {
        if let Some(channels) = voices(data) {
            return Self::load_mod(data, channels);
        }
        if !is_song(data) {
            return Err(LoadError::NotXm);
        }
        let mut r = Reader { data, at: XM.len() };
        let (name, _, made_with) = (r.text(20)?, r.byte()?, r.text(20)?);
        let (version, size) = (r.word()?, r.long()? as usize);
        let [length, restart, channels, count, instruments, flags, speed, tempo] = std::array::from_fn(|_| r.word().unwrap_or(0));
        let orders = r.take(256)?.try_into().unwrap();
        if !(0x102..=0x104).contains(&version) {
            return Err(LoadError::Version);
        }
        let (channels, count, instruments) = (usize::from(channels), usize::from(count), usize::from(instruments));
        if !(1..=CHANNELS).contains(&channels) || count > 256 || instruments > 256 {
            return Err(LoadError::TooMany);
        }
        r.seek(size.saturating_add(60));
        // Instruments may be missing at the end of a file that has been cut off. What is there can be played.
        let mut all = vec![Some(Instrument::default())];
        let patterns = if version < 0x104 {
            let heads: Vec<Head> = (0..instruments).map(|_| instrument_head(&mut r)).collect::<Result<_, _>>()?;
            let patterns = patterns(&mut r, count, channels, version == 0x102)?;
            all.extend(heads.into_iter().map(|h| instrument(&mut r, h)));
            patterns
        } else {
            let patterns = patterns(&mut r, count, channels, false)?;
            all.extend((0..instruments).map_while(|_| instrument_head(&mut r).ok().map(|h| instrument(&mut r, h))));
            patterns
        };
        all.truncate(INSTRUMENTS + 1);
        Ok(Self::new(name, made_with, channels, orders, length, restart, speed, if tempo == 0 { 125 } else { tempo }, flags & 1 != 0, patterns, all))
    }

    #[allow(clippy::too_many_arguments)]
    fn new(name: String, made_with: String, channels: usize, orders: [u8; 256], length: u16, restart: u16, speed: u16, tempo: u16, linear: bool, patterns: Vec<Pattern>, mut instruments: Vec<Option<Instrument>>) -> Self {
        if let Some(Some(none)) = instruments.first_mut() {
            none.samples[0].volume = 0;
        }
        let length = length.min(256);
        Self { name, made_with, channels, orders, length, restart: if restart > length { 0 } else { restart }, speed: speed.max(1), tempo, linear, patterns, instruments, ready: Arc::default() }
    }

    /// 31 samples and patterns of 64 rows. Everything becomes what it would be in a module of its own.
    fn load_mod(data: &[u8], channels: usize) -> Result<Self, LoadError> {
        let mut r = Reader { data, at: 0 };
        let name = r.text(20)?;
        let heads: Vec<[u8; 30]> = (0..31).map(|_| Ok(r.take(30)?.try_into().unwrap())).collect::<Result<_, End>>()?;
        let (length, restart) = (r.byte()?, r.byte()?);
        let mut orders = [0; 256];
        orders[..128].copy_from_slice(r.take(128)?);
        // Digital Tracker says how many rows there are, too: always 64.
        r.skip(if data[1080..].starts_with(b"FA0") { 8 } else { 4 });
        let count = usize::from(orders.iter().copied().max().unwrap_or(0)) + 1;
        let patterns = (0..count).map(|_| {
            let notes: Vec<Note> = r.take(64 * 4 * channels)?.chunks_exact(4).map(|b| {
                let period = u16::from_be_bytes([b[0] & 15, b[1]]);
                let note = PERIODS.iter().position(|p| period >= *p).map_or(0, |n| n as u8 + 1);
                // An Amiga has no memory for these.
                let (effect, value) = match (b[2] & 15, b[3]) {
                    (12, v) => (12, v.min(64)),
                    (1 | 2 | 10, 0) => (0, 0),
                    (5, 0) => (3, 0),
                    (6, 0) => (4, 0),
                    other => other,
                };
                [note, b[0] & 0xf0 | b[2] >> 4, 0, effect, value]
            }).collect();
            Ok(if notes.iter().all(|n| *n == [0; NOTE]) { Pattern { rows: 64, notes: Vec::new() } } else { Pattern { rows: 64, notes } })
        }).collect::<Result<_, End>>()?;
        let mut instruments = vec![Some(Instrument::default())];
        for h in &heads {
            let word = |i: usize| 2 * i32::from(u16::from_be_bytes([h[i], h[i + 1]]));
            let (length, mut begin, mut around) = (word(22), word(26), word(28));
            if length == 0 {
                instruments.push(None);
                continue;
            }
            if around <= 2 || begin >= length {
                (begin, around) = (0, 0);
            }
            let fine = 8 * ((2 * (i16::from(h[24] & 15) ^ 8)) - 16);
            let mut i = Instrument::default();
            let data = r.most(length as usize);
            i.samples[0] = Sample { name: text(&h[..22]), volume: h[25].min(64), pan: 128, fine: fine as i8, ..sample(data, length as usize, [begin, around], u8::from(around > 2), false) };
            instruments.push(Some(i));
        }
        Ok(Self::new(name, String::new(), channels, orders, length.into(), restart.into(), 6, 125, false, patterns, instruments))
    }

    /// The program that made it, as far as it says so.
    pub fn tracker(&self) -> &'static str {
        const KNOWN: [(&str, &str); 5] = [("FastTracker v2", "FastTracker 2"), ("MilkyTracker", "MilkyTracker"), ("OpenMPT", "OpenMPT"), ("MOD2XM", "FastTracker 2, from a MOD"), ("DigiBooster", "DigiBooster")];
        match (self.made_with.as_str(), self.channels) {
            ("", 6) if !self.linear => "MOD, 6 voices",
            ("", 8) if !self.linear => "MOD, 8 voices",
            ("", _) if !self.linear => "MOD, many voices",
            (by, _) => KNOWN.iter().find(|k| by.starts_with(k.0)).map_or("XM", |k| k.1),
        }
    }

    pub fn sounds(&self) -> impl Iterator<Item = (usize, &Sample)> {
        self.instruments.iter().enumerate().flat_map(|(i, one)| one.iter().flat_map(move |one| one.samples.iter().enumerate().map(move |(n, s)| (i * SAMPLES + n, s)))).filter(|(_, s)| s.end > 0)
    }

    /// The instrument that a note with this number gets.
    pub fn instrument(&self, n: usize) -> &Instrument {
        self.instruments.get(n).and_then(Option::as_ref).unwrap_or_else(|| self.instruments[0].as_ref().expect("the first one is always there"))
    }

    pub fn sample(&self, n: usize) -> &Sample {
        &self.instrument(n / SAMPLES).samples[n % SAMPLES]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_sides_of_a_sample_in_stereo_are_heard_at_once() {
        // Eight steps of 10 on the left and of 20 on the right, each side counted from nothing. Behind the loop is its beginning.
        let bytes: Vec<u8> = [[10u8; 8], [20; 8]].concat();
        let s = sample(&bytes, 16, [4, 8], 32 | 1, true);
        let Data::Narrow(d) = &s.data else { panic!() };
        assert_eq!((s.length, s.begin, s.end, &d[..8]), (8, 2, 6, &[15i8, 30, 45, 60, 75, 90, 45, -8][..]));
        let wide: Vec<u8> = [1000i16; 4].iter().chain(&[3000; 4]).flat_map(|v| v.to_le_bytes()).collect();
        let s = sample(&wide, 16, [0, 0], 32 | 16, false);
        let Data::Wide(d) = &s.data else { panic!() };
        assert_eq!((s.length, &d[..4]), (4, &[2000i16; 4][..]));
        // Cut off in the middle, and with nothing at all.
        for n in [0, 3, 9, 15] {
            sample(&bytes[..n], 16, [4, 8], 32 | 1, true);
            sample(&wide[..n], 16, [4, 8], 32 | 16 | 2, true);
        }
    }
}
