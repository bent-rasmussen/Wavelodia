//! The file format, after load.c in st3play. Songs from later trackers may hold more than Scream Tracker 3 could
//! play, and that is read as well.
use crate::engine::Ready;
use crate::chips::opl;
use crate::formats::reader::{End, Reader, text};
use std::fmt;
use std::sync::Arc;

const SIGNATURE: usize = 44;
/// Channels of a pattern.
pub const COLUMNS: usize = 32;
/// Channels of the program: 16 for samples, 9 for the synthesizer, and some that never made a sound.
pub const CHANNELS: usize = 48;
/// The first channel of the synthesizer.
pub const FM: usize = 16;
/// With room for those that Scream Tracker would have put into one.
pub const SLOTS: usize = CHANNELS + COLUMNS;
pub const ROWS: usize = 64;
/// The longest sample.
const LONGEST: usize = 64_000;
/// So many points are laid behind a loop, or let a sample without one fade out.
const BEHIND: usize = 512;
/// So much longer is a sample without a loop, to fade out in.
pub const FADE: usize = 32;
pub const NO_LOOP: u32 = u32::MAX;
/// Neither an order nor a note can name more of them.
const MOST: [usize; 3] = [256, 255, 254];

pub mod flag {
    /// Vibrato as deep as in Scream Tracker 2.
    pub const DEEP: u16 = 1;
    /// Channels without a volume are switched off after a while.
    pub const SAVING: u16 = 8;
    /// Not further up or down than an Amiga goes.
    pub const AMIGA: u16 = 16;
    /// Volumes slide in the first tick of a row, too.
    pub const FAST: u16 = 64;
}

#[derive(Debug, PartialEq, Eq)]
pub enum LoadError {
    NotS3m,
    TooShort,
    Nothing,
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Self::NotS3m => "not a Scream Tracker 3 module",
            Self::TooShort => "the file ends too soon",
            Self::Nothing => "there is nothing to play in this song",
        })
    }
}

impl std::error::Error for LoadError {}

impl From<End> for LoadError {
    fn from(_: End) -> Self {
        Self::TooShort
    }
}

/// The sound card a song was made with. Each had a way of its own to play it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Card {
    /// The processor mixes, to 8 bits.
    SoundBlaster,
    /// A chip mixes, and draws lines between the points.
    Ultrasound,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    #[default]
    Nothing,
    Sample,
    /// The registers of the synthesizer.
    Fm([u8; 12]),
    /// Something that no version could play.
    Other,
}

#[derive(Default)]
pub struct Instrument {
    pub kind: Kind,
    pub name: String,
    pub volume: u8,
    /// The rate it plays at in the middle C.
    pub c2: u32,
    /// As it is in the file.
    pub length: usize,
    pub around: Option<[usize; 2]>,
    points: Vec<i16>,
    /// More than 8 bits.
    pub fine: bool,
    /// What the cards get of it: 8 bits, no more than `LONGEST` of them, and the loop laid out behind its end.
    pub laid: Vec<i8>,
    /// Where they play to and where they go back to, and the same for all of it.
    pub ends: [[u32; 2]; 2],
}

/// Where to play to and where to go back to. Once around a short loop takes too long to do it often.
fn ends(length: usize, around: Option<[usize; 2]>) -> [u32; 2] {
    let Some([begin, mut end]) = around else { return [(length + FADE) as u32, NO_LOOP] };
    if end < 500 && begin < end {
        end += (499 - end) / (end - begin) * (end - begin);
    }
    [end as u32, begin as u32]
}

impl Instrument {
    /// The first `end` points and one more, in all the bits there are. Behind the last one it fades out as it does
    /// for the cards.
    pub fn points(&self, end: usize) -> Vec<f32> {
        let mut all: Vec<f32> = self.points.iter().take(end + 1).map(|&v| f32::from(v) / 32_768.0).collect();
        let mut last = all.last().copied().unwrap_or(0.0);
        while all.len() <= end {
            all.push(last);
            last = (last.abs() - 1.0 / 32.0).max(0.0).copysign(last);
        }
        all
    }
}

pub struct Song {
    pub name: String,
    /// Which program made it, and which version.
    pub made_with: u16,
    pub flags: u16,
    pub card: Card,
    pub stereo: bool,
    /// How loud a Sound Blaster mixes.
    pub loudness: u8,
    pub global: u8,
    pub speed: u8,
    pub tempo: u8,
    /// Voices of the Ultrasound: the more, the lower its rate.
    pub voices: usize,
    /// Channel for each column of the patterns; more than 127 is off.
    pub columns: [u8; COLUMNS],
    /// The same, but none shares a channel with another: Scream Tracker could not do that, and others did not know.
    pub apart: [u8; COLUMNS],
    /// Which columns were switched off.
    pub muted: [bool; COLUMNS],
    /// It is from another tracker.
    pub others: bool,
    /// The place of each column, 0 to 15, if the song has one for it.
    pub pans: [Option<u8>; COLUMNS],
    pub orders: Vec<u8>,
    /// Packed as they were.
    pub patterns: Vec<Vec<u8>>,
    pub instruments: Vec<Instrument>,
    /// Which of those that are seen each channel is.
    pub hosts: [Option<usize>; SLOTS],
    /// Whether it plays the synthesizer.
    pub fm: bool,
    /// Samples made ready for the engine, which stay with the song.
    pub ready: Arc<Ready>,
}

pub fn is_song(head: &[u8]) -> bool {
    head.get(SIGNATURE..SIGNATURE + 4) == Some(b"SCRM")
}

/// Each half of a byte says how far on the next point is.
fn unpack(b: &[u8], length: usize) -> Vec<u8> {
    let Some((steps, b)) = b.split_at_checked(16) else { return Vec::new() };
    let mut at = 0u8;
    b.iter().flat_map(|v| [v & 15, v >> 4]).take(length).map(|n| {
        at = at.wrapping_add(steps[usize::from(n)]);
        at
    }).collect()
}

/// Lays out what the cards need. `cut` is where the program says it has already laid something in between.
fn lay(points: &[i16], length: usize, around: Option<[usize; 2]>, cut: usize) -> Vec<i8> {
    // What was too long to be played is still there.
    let mut p: Vec<i8> = points.iter().take(length + BEHIND + 1).map(|v| (v >> 8) as i8).collect();
    p.resize(length + BEHIND + 1, 0);
    if let Some([begin, end]) = around {
        if cut > 0 {
            p.copy_within(cut + BEHIND..length + BEHIND, cut);
        }
        p.copy_within(end..length, end + BEHIND);
        for i in 0..BEHIND {
            p[end + i] = p[begin + i];
        }
    } else {
        let mut last = p[length - 1];
        for v in &mut p[length..length + BEHIND] {
            *v = last;
            last = if last > 0 { (last - 4).max(0) } else { (last + 4).min(0) };
        }
    }
    p
}

fn instrument(r: &mut Reader, at: usize, signed: bool) -> Option<(Instrument, u16)> {
    let h: [u8; 80] = r.seek(at).take(80).ok()?.try_into().unwrap();
    let word = |i: usize| u16::from_le_bytes([h[i], h[i + 1]]);
    let long = |i: usize| u32::from_le_bytes(h[i..i + 4].try_into().unwrap());
    let mut ins = Instrument { name: text(&h[48..76]), volume: h[28], c2: long(32), ..Instrument::default() };
    match h[0] {
        0 => return Some((ins, 0)),
        1 => ins.kind = Kind::Sample,
        2 => ins.kind = Kind::Fm(h[16..28].try_into().unwrap()),
        _ => ins.kind = Kind::Other,
    }
    if ins.kind != Kind::Sample {
        return Some((ins, 0));
    }
    let (from, flags) = (usize::from(word(14)) << 4 | usize::from(h[13]) << 20, h[31]);
    let (wide, twice, packed) = (flags & 4 != 0, flags & 2 != 0, h[30] == 4);
    let length = if from == 0 { 0 } else { long(16) as usize };
    r.seek(from);
    // A file that has been cut off has less of it.
    let mut side = || -> Vec<i16> {
        if packed {
            let b = r.most(16 + length.div_ceil(2));
            return unpack(b, length).into_iter().map(|v| i16::from(v as i8) << 8).collect();
        }
        let turn = if signed { 0 } else { 0x8000 };
        if wide {
            r.most(length.saturating_mul(2)).chunks_exact(2).map(|b| (u16::from_le_bytes([b[0], b[1]]) ^ turn) as i16).collect()
        } else {
            r.most(length).iter().map(|&b| (u16::from(b) << 8 ^ turn) as i16).collect()
        }
    };
    let mut points = side();
    if twice {
        // All of the left side, and then all of the right one.
        let right = side();
        points.iter_mut().zip(right).for_each(|(l, r)| *l = ((i32::from(*l) + i32::from(r)) / 2) as i16);
    }
    ins.length = points.len();
    if points.is_empty() {
        ins.ends = [ends(0, None); 2];
        // It is silent, but in its place, if it has one.
        ins.laid.resize(if from > 0 { BEHIND + 1 } else { 0 }, 0);
        return Some((ins, word(40)));
    }
    ins.volume = ins.volume.min(64);
    let (begin, end) = (long(20) as usize, long(24) as usize);
    let around = |length: usize| (flags & 1 != 0 && begin != end).then(|| [begin.min(length), if end < begin { begin + 1 } else { end }.min(length)]);
    let short = ins.length.min(LONGEST);
    // A loop that is all behind the end of what could be played stays where it is, if that is far enough.
    let looped = around(short).filter(|[begin, end]| begin < end || *end > 500);
    ins.around = around(ins.length).filter(|[begin, end]| begin < end);
    ins.laid = lay(&points, short, looped, usize::from(word(42)).min(short));
    ins.ends = [ends(short, looped), ends(ins.length, ins.around)];
    ins.fine = wide || twice;
    ins.points = points;
    Some((ins, word(40)))
}

/// Scream Tracker noted where a sample was in the Ultrasound. With a Sound Blaster, that was always 1, and 0 at first.
fn card(others: bool, samples: &[u16]) -> Card {
    if !others && samples.len() >= 2 && samples.iter().all(|a| *a <= 1) { Card::SoundBlaster } else { Card::Ultrasound }
}

/// The same for every column, where those that share a channel or have a wrong one get one of their own. Those that
/// are `muted` get one that nobody hears, for what they tell the whole song.
fn apart(columns: [u8; COLUMNS], muted: [bool; COLUMNS], fm: bool) -> [u8; COLUMNS] {
    let mut taken = [false; CHANNELS];
    let mut n = 0;
    std::array::from_fn(|i| {
        let c = usize::from(columns[i]);
        let synth = (FM..FM + opl::CHANNELS).contains(&c) && fm;
        if (c < FM || synth) && !std::mem::replace(&mut taken[c], true) {
            return c as u8;
        }
        if synth {
            // There are only so many, and somebody else may want one later.
            let free = (FM..FM + opl::CHANNELS).find(|&f| !taken[f] && !columns.contains(&(f as u8)));
            taken[free.unwrap_or(c)] = true;
            return free.unwrap_or(c) as u8;
        }
        if c > 31 && !muted[i] {
            return 255;
        }
        n += 1;
        (CHANNELS + n - 1) as u8
    })
}

/// Whether it is one of samples.
pub fn is_sample(channel: usize) -> bool {
    channel < FM || channel >= CHANNELS
}

/// The columns in which something happens.
fn channels(pattern: &[u8]) -> impl Iterator<Item = usize> {
    let mut at = 0;
    std::iter::from_fn(move || {
        let b = *pattern.get(at)?;
        at += 1 + usize::from(b >> 5 & 1) * 2 + usize::from(b >> 6 & 1) + usize::from(b >> 7) * 2;
        Some(b)
    }).filter(|b| *b != 0).map(|b| usize::from(b & 31))
}

impl Song {
    pub fn load(data: &[u8]) -> Result<Self, LoadError> {
        if !is_song(data) {
            return Err(LoadError::NotS3m);
        }
        let mut r = Reader { data, at: 0 };
        let name = r.text(28)?;
        r.seek(32);
        let [orders, instruments, patterns, mut flags, made_with, format] = std::array::from_fn(|_| r.word().unwrap_or(0));
        r.skip(4);
        let [global, speed, tempo, mut loudness, voices, pans] = std::array::from_fn(|_| r.byte().unwrap_or(0));
        r.seek(64);
        let mut columns: [u8; COLUMNS] = r.take(COLUMNS)?.try_into().unwrap();
        let muted = columns.map(|c| (128..255).contains(&c));
        columns.iter_mut().filter(|c| usize::from(**c) >= CHANNELS).for_each(|c| *c = 255);
        if made_with == 0x1300 {
            flags |= flag::FAST;
        }
        if format == 1 && loudness < 8 {
            loudness = [0x10, 0x20, 0x30, 0x40, 0x50, 0x60, 0x70, 0x7f][usize::from(loudness)];
        }
        loudness = match loudness {
            2 => 0x20,
            0x12 => 0xa0,
            other => other,
        };
        let mut orders = r.take(orders.into())?.to_vec();
        let mut places = |n: u16| (0..n).map(|_| Ok(usize::from(r.word()?) << 4)).collect::<Result<Vec<_>, End>>();
        let (mut instruments, mut patterns) = (places(instruments)?, places(patterns)?);
        orders.truncate(MOST[0]);
        instruments.truncate(MOST[1]);
        patterns.truncate(MOST[2]);
        let mut given = [None; COLUMNS];
        if pans == 252 {
            r.most(COLUMNS).iter().zip(&mut given).for_each(|(b, p)| *p = (b & 32 != 0).then_some(b & 15));
        }
        let mut addresses = Vec::new();
        let instruments: Vec<Instrument> = instruments.into_iter().map(|at| {
            let (ins, address) = instrument(&mut r, at, format == 1).unwrap_or_default();
            if ins.kind == Kind::Sample {
                addresses.push(address);
            }
            ins
        }).collect();
        let patterns: Vec<Vec<u8>> = patterns.into_iter().map(|at| {
            let length = if at == 0 { 0 } else { r.seek(at).word().unwrap_or(0) };
            r.most(usize::from(length).saturating_sub(2)).to_vec()
        }).collect();
        if orders.iter().take_while(|o| **o != 255).all(|o| *o == 254) {
            return Err(LoadError::Nothing);
        }
        // In the order of the columns.
        let synth = |c: u8| (FM..FM + opl::CHANNELS).contains(&usize::from(c));
        let fm = instruments.iter().any(|i| matches!(i.kind, Kind::Fm(_))) && patterns.iter().any(|p| channels(p).any(|c| synth(columns[c])));
        let others = made_with >> 12 != 1 || made_with == 0x1320 && !addresses.is_empty() && addresses.iter().all(|a| *a == 0);
        let apart = if others { apart(columns, muted, fm) } else { columns };
        let mut hosts = [None; SLOTS];
        let mut count = 0;
        for c in columns.iter().zip(&apart).zip(muted).filter(|(_, m)| !m).flat_map(|((a, b), _)| [*a, *b]) {
            if let Some(h @ None) = hosts.get_mut(usize::from(c)).filter(|_| is_sample(c.into()) || synth(c) && (fm || !others)) {
                *h = Some(count);
                count += 1;
            }
        }
        Ok(Self {
            name,
            made_with,
            flags: if flags == 255 { flag::DEEP } else { flags },
            card: card(others, &addresses),
            others,
            stereo: loudness & 128 != 0,
            loudness: loudness & 127,
            global: if global == 255 { 64 } else { global },
            speed: if speed == 255 { 6 } else { speed },
            tempo: if tempo == 0 { 125 } else { tempo },
            voices: if made_with >> 12 == 1 && made_with >= 0x1310 && matches!(voices, 24 | 32) { voices.into() } else { 16 },
            columns,
            apart,
            muted,
            pans: given,
            orders,
            patterns,
            instruments,
            hosts,
            fm,
            ready: Arc::default(),
        })
    }

    /// Whether its commands each have a memory of their own. Scream Tracker has one for nearly all of them, and OpenMPT,
    /// BeRoTracker and CreamTracker play these songs as it did.
    pub fn remembers_apart(&self) -> bool {
        self.others && !matches!(self.made_with >> 12, 5..=7)
    }

    /// The program that made it.
    pub fn tracker(&self) -> &'static str {
        match self.made_with >> 12 {
            1 => "Scream Tracker 3",
            2 => "S3M, Imago Orpheus",
            3 => "S3M, Impulse Tracker",
            4 => "S3M, Schism Tracker",
            5 => "S3M, OpenMPT",
            6 => "S3M, BeRoTracker",
            7 => "S3M, CreamTracker",
            _ => "S3M",
        }
    }

    /// What it was made with, and is played as.
    pub fn card(&self) -> &'static str {
        match self.card {
            Card::SoundBlaster => "Sound Blaster",
            Card::Ultrasound => "Gravis Ultrasound",
        }
    }

    pub fn positions(&self) -> usize {
        self.orders.iter().take_while(|o| **o != 255).filter(|o| **o != 254).count()
    }

    /// How many samples there are with any sound in them.
    pub fn sounds(&self) -> usize {
        self.instruments.iter().filter(|i| i.kind == Kind::Sample && i.length > 0).count()
    }

    pub fn count(&self, kind: impl Fn(&Kind) -> bool) -> usize {
        self.instruments.iter().filter(|i| kind(&i.kind)).count()
    }

    pub fn channels(&self) -> usize {
        self.hosts.iter().flatten().count().max(1)
    }
}
