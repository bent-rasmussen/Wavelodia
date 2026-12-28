use super::star::Synth;
use crate::engine::Restored;
use std::fmt;
use std::sync::Arc;

#[derive(Debug, PartialEq, Eq)]
pub enum LoadError {
    NotMod,
    Truncated,
    Empty,
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotMod => "not a ProTracker module",
            Self::Truncated => "the file ends before the song does",
            Self::Empty => "the song has no positions",
        })
    }
}
impl std::error::Error for LoadError {}

/// Where a module says what it is.
pub const SIGNATURE: usize = 1080;
pub(super) const ROWS: usize = 64;
const SAMPLES: usize = 31;
/// Bytes of a wave that StarTrekker makes itself.
pub(super) const WAVE: usize = 32;
/// Bytes of a pattern: 64 rows with four notes of four bytes.
const PATTERN: usize = 1024;

/// The programs differ in what some commands mean.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tracker {
    ProTracker,
    NoiseTracker,
    StarTrekker,
    /// A program on a PC.
    Other,
}

fn tracker(head: &[u8]) -> Option<Tracker> {
    Some(match head.get(SIGNATURE..SIGNATURE + 4)? {
        b"M.K." | b"M!K!" | b"NSMS" | b"LARD" | b"PATT" => Tracker::ProTracker,
        b"N.T." | b"M&K!" | b"FEST" => Tracker::NoiseTracker,
        b"FLT4" | b"EXO4" => Tracker::StarTrekker,
        b"4CHN" => Tracker::Other,
        _ => return None,
    })
}

pub fn is_song(head: &[u8]) -> bool {
    tracker(head).is_some()
}

/// One of the 31, placed in `Song::memory`. Lengths are in words.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Sample {
    pub start: usize,
    pub words: u16,
    pub finetune: u8,
    pub volume: u8,
    pub loop_start: u16,
    pub loop_words: u16,
}

pub struct Song {
    pub name: String,
    /// What the samples are called, which is where composers wrote to each other.
    pub words: Vec<String>,
    pub made_with: Tracker,
    /// Which pattern each position plays.
    pub(super) order: Vec<u8>,
    /// Notes as they are in the file: two words each, four to a row.
    pub(super) patterns: Vec<[u16; 2]>,
    /// Where it goes on after its end.
    pub(super) restart: usize,
    pub(super) samples: [Sample; SAMPLES],
    /// The sounds StarTrekker makes itself, in place of a sample. They come from a file of their own.
    pub(super) synths: [Option<Synth>; SAMPLES],
    /// Where the waves for them are in `memory`: sine, saw, square, and room for noise.
    pub(super) waves: usize,
    /// A silent word, then the samples one after another as the replayers have them.
    pub memory: Vec<i8>,
    pub restored: Arc<Restored>,
}

fn word(data: &[u8], at: usize) -> u16 {
    data.get(at..at + 2).map_or(0, |b| u16::from_be_bytes([b[0], b[1]]))
}

/// One of the sounds in the second file, if it is one.
fn synth(data: &[u8], number: usize) -> Option<Synth> {
    let known = [&b"ST1.2 ModuleINFO"[..], b"ST1.3 ModuleINFO", b"AudioSculpture10"].iter().any(|k| data.starts_with(k));
    let s = data.get(144 + 120 * number..)?;
    // The last one may be cut short.
    if !known || s.len() < 36 || !s.starts_with(b"AM") {
        return None;
    }
    let at = |n: usize| word(s, 2 * n) as i16;
    Some(Synth {
        first: at(3),
        levels: [(at(4), at(5)), (at(6), at(7)), (at(8), at(9))],
        hold: at(10),
        release: at(12),
        wave: usize::from(word(s, 26) & 3),
        fall: at(14),
        depth: at(15),
        speed: at(16),
        octaves: word(s, 34),
    })
}

impl Song {
    /// `sounds` is the second file of a song from StarTrekker, which not all of them have.
    pub fn load(data: &[u8], sounds: Option<&[u8]>) -> Result<Self, LoadError> {
        let made_with = tracker(data).ok_or(LoadError::NotMod)?;
        let from = SIGNATURE + 4;
        // One copy of "beatwave" says 129.
        let positions = match data[950] {
            0 => return Err(LoadError::Empty),
            129 => 127,
            n => usize::from(n).min(128),
        };
        let all = &data[952..952 + 128];
        let highest = |o: &[u8]| usize::from(o.iter().copied().max().unwrap_or(0)) + 1;
        // Patterns that no position plays count too, unless what is behind the last position is rubbish.
        let mut count = highest(all);
        if count > 128 || from + count * PATTERN > data.len() {
            count = highest(&all[..positions]);
        }
        if data.len() < from + PATTERN {
            return Err(LoadError::Truncated);
        }
        let order: Vec<u8> = all[..positions].to_vec();
        let patterns = (0..count * ROWS * 4).map(|n| from + 4 * n).map(|at| {
            let mut c = word(data, at + 2);
            let (command, value) = (c >> 8 & 15, c & 0xff);
            let old = made_with == Tracker::NoiseTracker;
            match (command, value >> 4) {
                // Always to the top of the next pattern.
                (0xd, _) if old => c &= 0xff00,
                (0xf, _) if old && value == 0 => c &= 0xf000,
                (0xe, 0xf) if matches!(made_with, Tracker::NoiseTracker | Tracker::Other) => c &= 0xf000,
                _ => {}
            }
            [word(data, at), c]
        }).collect();
        let mut memory = vec![0i8; 2];
        let mut at = from + count * PATTERN;
        let samples = std::array::from_fn(|n| {
            let h = 20 + 30 * n;
            let [words, tuning, mut loop_start, loop_words] = [22, 24, 26, 28].map(|o| word(data, h + o));
            let loop_words = loop_words.max(1);
            // Older programs counted the start in bytes, and not everything that converts from them knew.
            if loop_words > 1 && u32::from(loop_start) + u32::from(loop_words) > words.into() && u32::from(loop_start / 2) + u32::from(loop_words) <= words.into() {
                loop_start /= 2;
            }
            let (start, bytes) = (memory.len(), 2 * usize::from(words));
            let held = data.get(at.min(data.len())..(at + bytes).min(data.len())).unwrap_or_default();
            memory.extend(held.iter().map(|&b| b as i8));
            memory.resize(start + bytes, 0);
            at += bytes;
            // What is not looped goes round in its first word.
            if words > 0 && u32::from(loop_start) + u32::from(loop_words) <= 1 {
                memory[start..start + 2].fill(0);
            }
            // Its player silences more than a word, whether there is room for it or not.
            if made_with == Tracker::StarTrekker {
                memory.resize(memory.len().max(start + 4), 0);
                memory[start..start + 4].fill(0);
                memory.truncate(start + bytes);
            }
            let [finetune, volume] = tuning.to_be_bytes();
            let sample = Sample { start, words, finetune: finetune & 15, volume: volume.min(64), loop_start, loop_words };
            if words == 0 { Sample { start: 0, loop_start: 0, loop_words: 1, ..sample } } else { sample }
        });
        let synths = std::array::from_fn(|n| sounds.filter(|_| made_with == Tracker::StarTrekker).and_then(|s| synth(s, n)));
        let waves = memory.len();
        if synths.iter().any(Option::is_some) {
            memory.extend((0..WAVE).map(|k| (127.0 * (k as f64 * std::f64::consts::TAU / WAVE as f64).sin()).round() as i8));
            memory.extend((0..WAVE).map(|k| (8 * k as i16 - 128) as i8));
            memory.extend((0..WAVE).map(|k| if k < WAVE / 2 { -128 } else { 127 }));
            memory.extend([0; WAVE]);
        }
        let restart = usize::from(data[951]);
        let restart = if made_with == Tracker::StarTrekker && restart < positions { restart } else { 0 };
        let text = |b: &[u8]| b.iter().take_while(|&&b| b != 0).map(|&b| char::from(b)).filter(|c| !c.is_control()).collect::<String>().trim().to_owned();
        let (name, words) = (text(&data[..20]), (0..SAMPLES).map(|n| text(&data[20 + 30 * n..42 + 30 * n])).collect());
        Ok(Self { name, words, made_with, order, patterns, restart, samples, synths, waves, memory, restored: Arc::default() })
    }

    pub fn positions(&self) -> usize {
        self.order.len()
    }

    pub fn patterns(&self) -> usize {
        self.patterns.len() / (ROWS * 4)
    }

    /// How many of its places for samples hold one.
    pub fn samples(&self) -> usize {
        self.samples.iter().filter(|s| s.words > 0).count()
    }

    /// How many sounds the program makes itself.
    pub fn made(&self) -> usize {
        self.synths.iter().flatten().count()
    }

    /// Where each sample lies in `memory` as far as it is played, and its length.
    pub fn sounds(&self) -> impl Iterator<Item = (usize, usize)> {
        self.samples.iter().filter(|s| s.words > 0).map(|s| {
            let words = if s.loop_start > 0 { s.loop_start.wrapping_add(s.loop_words) } else { s.words };
            (s.start, 2 * usize::from(words))
        })
    }

    /// The loops of the same samples.
    pub fn loops(&self) -> impl Iterator<Item = (usize, usize)> {
        self.samples.iter().filter(|s| s.words > 0).map(|s| (s.start + 2 * usize::from(s.loop_start), 2 * usize::from(s.loop_words)))
    }

    /// Where the same samples lie, and how loud each is, 0 to 1, where the song says nothing else.
    pub fn volumes(&self) -> impl Iterator<Item = (usize, f32)> {
        self.samples.iter().filter(|s| s.words > 0).map(|s| (s.start, f32::from(s.volume) / 64.0))
    }

    pub(super) fn note(&self, position: usize, row: usize, voice: usize) -> [u16; 2] {
        let pattern = usize::from(self.order[position]);
        self.patterns.get((pattern * ROWS + row) * 4 + voice).copied().unwrap_or_default()
    }
}
