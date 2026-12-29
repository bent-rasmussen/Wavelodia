use super::tables::{WAVE_WORDS, WAVES};
use std::fmt;

#[derive(Debug, PartialEq, Eq)]
pub enum LoadError {
    NotFc,
    Truncated,
    Empty,
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotFc => "not a Future Composer song",
            Self::Truncated => "the file ends before the song does",
            Self::Empty => "the song has no positions",
        })
    }
}
impl std::error::Error for LoadError {}

/// A stretch of `Song::memory`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Segment {
    pub start: usize,
    pub len: usize,
}

/// Where a sound lies, counted from the start of `Song::memory`. Lengths are in words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Entry {
    pub start: i64,
    pub words: u16,
    pub loop_start: u16,
    pub loop_words: u16,
}

/// Bytes in a position: a pattern, a transposition and a transposition of sounds for each voice, and a speed.
pub(super) const POSITION: i64 = 13;
/// As many samples can be in a song; waveforms are numbered from here on.
pub(super) const SAMPLES: usize = 10;
/// What a length of zero means to the sound chip, in bytes.
const LONGEST: usize = 0x20000;
/// What a voice runs over before its first note: no volume, no change.
const QUIET: [u8; 8] = [1, 0, 0, 0, 0, 0, 0, 0xe1];

pub struct Song {
    /// Made with 1.3 or before.
    pub old: bool,
    /// The players walk through the song by address and check little, so a list may run on into the next
    /// one, and so may a sound. This is the memory as they see it: what they bring along themselves, the
    /// file, and silence.
    pub memory: Vec<i8>,
    /// Where the file ends in it.
    pub end: usize,
    pub positions: usize,
    pub(super) sequence: i64,
    pub(super) patterns: i64,
    pub(super) pitches: i64,
    pub(super) volumes: i64,
    pub(super) entries: Vec<Entry>,
}

impl Song {
    /// Which of its instruments a voice follows, by `Voice::instrument`.
    pub fn number(&self, instrument: u32) -> i64 {
        (i64::from(instrument) - 1 - self.volumes).div_euclid(64)
    }

    pub fn load(data: &[u8]) -> Result<Self, LoadError> {
        let old = match data.get(..4) {
            Some(b"FC14") => false,
            Some(b"SMOD" | b"FC13") => true,
            _ => return Err(LoadError::NotFc),
        };
        let first = if old { 0x64 } else { 0xb4 };
        if data.len() < first + POSITION as usize {
            return Err(LoadError::Truncated);
        }
        let long = |at: usize| i64::from(u32::from_be_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]]));
        let word = |at: usize| u16::from_be_bytes([data[at], data[at + 1]]);

        let waves: &[i8] = if old { &WAVES } else { &[] };
        let mut memory: Vec<i8> = QUIET.iter().map(|&b| b as i8).chain(waves.iter().copied()).collect();
        let file = memory.len() as i64;
        memory.extend(data.iter().map(|&b| b as i8));
        // Even, so that silence is where the sound chip looks for it.
        memory.resize(memory.len().next_multiple_of(2), 0);
        let end = memory.len();
        memory.resize(end + LONGEST, 0);

        // Some songs leave their length out. The patterns begin where the positions end.
        let length = Some(long(4)).filter(|&l| l > 0).unwrap_or(long(8) - first as i64).min(data.len() as i64 - first as i64);
        let positions = (length / POSITION).max(0) as usize;
        if positions == 0 {
            return Err(LoadError::Empty);
        }

        let mut entries = Vec::new();
        let mut at = file + long(32);
        for k in 0..SAMPLES {
            let [words, loop_start, loop_words] = [0, 2, 4].map(|o| word(40 + 6 * k + o));
            entries.push(Entry { start: at, words, loop_start, loop_words });
            at += 2 * i64::from(words) + if old { 0 } else { 2 };
        }
        let mut wave = |at: &mut i64, words: u8| {
            let words = u16::from(words);
            entries.push(Entry { start: *at, words, loop_start: 0, loop_words: words });
            *at += 2 * i64::from(words);
        };
        if old {
            let mut at = QUIET.len() as i64;
            WAVE_WORDS.iter().for_each(|&w| wave(&mut at, w));
        } else {
            let mut at = file + long(36);
            data[100..180].iter().for_each(|&w| wave(&mut at, w));
        }

        Ok(Self {
            old,
            memory,
            end,
            positions,
            sequence: file + first as i64,
            patterns: file + long(8),
            pitches: file + long(16),
            volumes: file + long(24),
            entries,
        })
    }

    pub(super) fn byte(&self, at: i64) -> u8 {
        usize::try_from(at).ok().and_then(|at| self.memory.get(at)).map_or(0, |&b| b as u8)
    }

    /// The four bytes from there on.
    pub(super) fn long(&self, at: i64) -> u32 {
        u32::from_be_bytes([0, 1, 2, 3].map(|k| self.byte(at + k)))
    }

    pub(super) fn word(&self, at: i64) -> u16 {
        u16::from_be_bytes([self.byte(at), self.byte(at + 1)])
    }

    /// What the sound chip plays when told so. Outside the song there is nothing to hear.
    pub(super) fn segment(&self, start: i64, words: u16) -> Segment {
        let len = if words == 0 { LONGEST } else { 2 * usize::from(words) };
        let start = usize::try_from(start).ok().filter(|&s| s <= self.end).unwrap_or(self.end);
        Segment { start, len }
    }

    /// In 1.3 the table of periods is shorter, and higher notes read on into the list of sounds behind it.
    pub(super) fn beyond_periods(&self, n: usize) -> u16 {
        self.entries.get(n / 5).map_or(0x8000, |e| match n % 5 {
            // An address, which depends on where in memory the song was. Its high half is close to nothing, and
            // its low half hardly ever is.
            0 => 0,
            1 => 0x8000,
            2 => e.words,
            3 => e.loop_start,
            _ => e.loop_words,
        })
    }

    /// How many samples and waveforms there may be, one after the other.
    pub fn sounds(&self) -> usize {
        self.entries.len()
    }

    /// Whether one of them is a waveform.
    pub fn waves(&self, n: usize) -> bool {
        n >= SAMPLES
    }

    /// Where one of them begins in `memory`, how many points it has, and which of them it goes round in. `None` if it is empty.
    pub fn lies(&self, n: usize) -> Option<(usize, usize, Option<[usize; 2]>)> {
        let e = self.entries.get(n).filter(|e| e.words > if self.waves(n) { 0 } else { 1 })?;
        let s = self.segment(e.start, e.words);
        let len = s.len.min(self.end.saturating_sub(s.start));
        let from = usize::from(e.loop_start);
        (len > 0).then_some((s.start, len, (e.loop_words > 1 && from < len).then(|| [from, (from + 2 * usize::from(e.loop_words)).min(len)])))
    }

    /// Which of them it is that has a sound that begins there.
    pub fn at(&self, start: usize) -> Option<usize> {
        (0..self.sounds()).find(|&n| self.lies(n).is_some_and(|(from, len, _)| (from..from + len).contains(&start)))
    }

    pub fn samples(&self) -> usize {
        self.entries[..SAMPLES].iter().filter(|e| e.words > 1).count()
    }
}
