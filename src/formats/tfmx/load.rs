use crate::engine::Restored;
use std::fmt;
use std::sync::Arc;

#[derive(Debug, PartialEq, Eq)]
pub enum LoadError {
    NotTfmx,
    Truncated,
    Empty,
    NoSamples,
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotTfmx => "not a TFMX song",
            Self::Truncated => "the file ends before the song does",
            Self::Empty => "the song has no tunes",
            Self::NoSamples => "its sounds are missing: the file that begins with \"smpl\" instead of \"mdat\"",
        })
    }
}
impl std::error::Error for LoadError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The first player, 1.5 and before.
    Old,
    Pro,
    /// Three voices of the chip's and four more mixed into the last.
    Seven,
    /// Pro for the Atari ST, which has three voices of quite another kind.
    Atari,
}

/// Where a tune begins and ends in the list of steps, and its speed or tempo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tune {
    /// Its place in the song's own list.
    pub number: usize,
    pub first: u16,
    pub last: u16,
    pub speed: u16,
}

pub struct Song {
    pub kind: Kind,
    /// The song itself. Some sounds change themselves while they play, so players work on a copy.
    pub(super) data: Vec<u8>,
    pub samples: Vec<i8>,
    pub(super) steps: usize,
    pub(super) patterns: usize,
    pub(super) sounds: usize,
    pub tunes: Vec<Tune>,
    /// Meant for an Amiga with 60 pictures a second.
    pub(super) sixty: bool,
    /// Which tracks are not to be heard.
    pub(super) muted: [bool; 8],
    pub text: String,
    pub restored: Arc<Restored>,
}

pub(super) fn word(data: &[u8], at: usize) -> u16 {
    data.get(at..at + 2).map_or(0, |b| u16::from_be_bytes([b[0], b[1]]))
}

pub(super) fn long(data: &[u8], at: usize) -> u32 {
    data.get(at..at + 4).map_or(0, |b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
}

/// The three ways a song may begin.
pub fn is_song(head: &[u8]) -> bool {
    [&b"TFMX-SONG"[..], b"TFMX_SONG", b"tfmxsong", b"TFMX "].iter().any(|m| head.starts_with(m))
}

/// The two halves of a song in one file: the song and its sounds.
fn halves(data: &[u8]) -> Option<(&[u8], &[u8])> {
    if !data.starts_with(b"TFHD") {
        return None;
    }
    let [head, song, samples] = [4, 10, 14].map(|at| long(data, at) as usize);
    let song = data.get(head..head.checked_add(song)?)?;
    let rest = &data[head + song.len()..];
    Some((song, &rest[..samples.min(rest.len())]))
}

impl Song {
    /// `samples` is the other file of the two that make up a song, unless both are in `data`.
    pub fn load(data: &[u8], samples: Option<&[u8]>) -> Result<Self, LoadError> {
        let (data, samples) = match halves(data) {
            Some((d, s)) => (d, Some(s)),
            None => (data, samples),
        };
        if !is_song(data) {
            return Err(LoadError::NotTfmx);
        }
        if data.len() < 0x208 {
            return Err(LoadError::Truncated);
        }
        let [steps, patterns, sounds] = match [464, 468, 472].map(|at| long(data, at)) {
            [0, ..] => [0x800, 0x400, 0x600],
            // From a computer that writes its numbers the other way round.
            p if p[0] & 0xffff == 0 => p.map(|v| v.swap_bytes() as usize),
            p => p.map(|v| v as usize),
        };
        if steps >= data.len() || patterns >= data.len() || sounds > data.len() {
            return Err(LoadError::Truncated);
        }
        // The one for the opening of a game holds a recording and no notes.
        if sounds == data.len() {
            return Err(LoadError::Empty);
        }
        let mut song = Self {
            kind: Kind::Pro,
            data: data.to_vec(),
            samples: samples.unwrap_or_default().iter().map(|&b| b as i8).collect(),
            steps,
            patterns,
            sounds,
            tunes: Vec::new(),
            sixty: false,
            muted: [false; 8],
            restored: Arc::default(),
            text: data[16..256].chunks(40).map(|l| l.iter().map(|&b| char::from(b)).collect::<String>().trim_matches(|c: char| c.is_whitespace() || c.is_control()).to_owned()).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n"),
        };
        song.kind = song.find_kind();
        song.sixty = song.kind != Kind::Old && data[11] & 2 != 0;
        song.muted = song.find_muted();
        if song.for_atari() {
            song.kind = Kind::Atari;
        }
        // On the Atari few songs have any.
        if samples.is_none() && (song.kind != Kind::Atari || !song.speeches().is_empty()) {
            return Err(LoadError::NoSamples);
        }
        song.tunes = song.find_tunes();
        if song.tunes.is_empty() {
            return Err(LoadError::Empty);
        }
        Ok(song)
    }

    /// The song does not say which player it is for. How to tell is from tfmxtest() in
    /// amifilemagic.c of UADE, by Heikki Orsila and Michael Doering: GPL or public domain, here as public domain.
    fn find_kind(&self) -> Kind {
        let d = &self.data;
        const OLD: [&[u8]; 6] = [b"(Empty)         ", b"0/SB Absolute! (", b"0=endgegner     ", b"                ", b"Date : 17.10.90 ", b"Date : 14.10.90 "];
        let speaks_old = d[4] == b' ' || OLD.iter().any(|t| d[16..].starts_with(t));
        let known_pro = match word(d, 14) {
            0x0e60 => true,
            0x0860 => word(d, 4644) == 0x090c,
            0x0b20 => word(d, 5120) == 0x8c26,
            0x0920 => word(d, 3876) == 0x9305,
            _ => false,
        };
        // The loader of X-Out is laid out in the new way, but it is of a piece with the rest of the game: with the same numbers
        // for its vibrato, which is five times as deep in the old player.
        let known_old = word(d, 14) == 0x0870 && [464, 468, 472].map(|at| long(d, at)) == [0x200, 0x4c8, 0x4dc];
        if speaks_old {
            return if known_old || long(d, 464) == 0 && !known_pro { Kind::Old } else { Kind::Pro };
        }
        let known_seven = word(d, 0x1d2) == 0x200 && match (word(d, 14), word(d, 0x140)) {
            (0x08b0, 0x000b) => (long(d, 0x200), long(d, 0x204)) == (0xff00_0000, 0x01f4_ff00),
            (0x0ab0, 0x0015) | (0x0b00, 0x0016) => (long(d, 0x200), long(d, 0x204)) == (0xeffe_0003, 0x000d_0000),
            _ => false,
        };
        // Only seven voices need to be told how fast to mix.
        let mixes = (0..31).any(|k| {
            let (first, last) = (usize::from(word(d, 0x100 + 2 * k)), usize::from(word(d, 0x140 + 2 * k)));
            last != 0 && (first..last).any(|s| d.get(self.steps + 16 * s..).is_some_and(|s| s.starts_with(&[0xef, 0xfe, 0, 3, 0xff, 0, 0])))
        });
        if known_seven || mixes { Kind::Seven } else { Kind::Pro }
    }

    /// The composer could turn tracks off while he worked, and the file remembers which.
    ///
    /// Logical needs that. Its last track would play over the others. But the players in Software Manager and BiFi Adventure 2
    /// did not look, and there a song was saved with tracks turned off that belong to the music.
    fn find_muted(&self) -> [bool; 8] {
        let off = std::array::from_fn(|t| word(&self.data, 448 + 2 * t) != 0);
        let at = |tracks: &[usize]| std::array::from_fn(|t| tracks.contains(&t));
        let forgotten = off == at(&[0, 1, 4]) || off == at(&[2]);
        if self.kind == Kind::Seven || forgotten { [false; 8] } else { off }
    }

    /// Where the programs of the sounds begin and end.
    fn programs(&self) -> (usize, usize) {
        let d = &self.data;
        (long(d, self.sounds) as usize, if long(d, 464) == 0 { long(d, 0x7fc) } else { long(d, 468) } as usize)
    }

    /// Where each recording for the Atari begins, and how long it is.
    pub fn speeches(&self) -> Vec<(usize, usize)> {
        let (first, end) = self.programs();
        let mut all: Vec<usize> = (first..end.min(self.data.len())).step_by(4).filter(|&at| self.data[at] == 0x48).map(|at| long(&self.data, at) as usize & 0xf_ffff).collect();
        all.push(self.samples.len());
        all.sort_unstable();
        all.dedup();
        all.windows(2).filter(|w| w[1] <= self.samples.len()).map(|w| (w[0], w[1] - w[0])).collect()
    }

    /// Commands from 64 up belong to the other machine.
    fn for_atari(&self) -> bool {
        let d = &self.data;
        let (first, end) = self.programs();
        !(d[16..].starts_with(b"(Empty)") || self.kind == Kind::Old) && (first..end.min(d.len())).step_by(4).any(|at| d[at] > 63) && first < end && self.only_here(first, end)
    }

    /// A few Amiga songs have a stray byte there. Those for the Atari are full of them.
    fn only_here(&self, first: usize, end: usize) -> bool {
        let all = (first..end.min(self.data.len())).step_by(4);
        let many = all.clone().filter(|&at| (0x40..=0x4f).contains(&self.data[at])).count();
        many * 20 > all.count()
    }

    fn find_tunes(&self) -> Vec<Tune> {
        let mut found: Vec<Tune> = Vec::new();
        for number in 0..32 {
            let [first, last, speed] = [0x100, 0x140, 0x180].map(|at| word(&self.data, at + 2 * number));
            let there = self.steps + 16 * usize::from(first) + 16 <= self.data.len();
            // Two songs by Erno have no end to their only tune.
            let unused = first == 0x1ff || (number > 0 && (last == 0x1ff || last == 0)) || last < first;
            if there && !unused && !found.iter().any(|t| (t.first, t.last) == (first, last)) {
                found.push(Tune { number, first, last, speed });
            }
        }
        found
    }
}
