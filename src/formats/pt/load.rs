use super::star::Synth;
use super::tables::{NOTES, PERIODS};
use super::{old, pc, replay};
use crate::engine::Restored;
use crate::score::{Cell, Command, Note};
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
pub const ROWS: usize = 64;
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
    /// A program on a PC, which one is not known. It has more notes, and no sound chip that lags behind.
    Other,
    /// Those with 15 samples: Karsten Obarski's Ultimate SoundTracker, which was the first of all, SoundTracker II to VI,
    /// SoundTracker IX, Master SoundTracker, and SoundTracker 2.0 to 2.2.
    Ultimate,
    Early,
    Ninth,
    Master,
    Second,
}

impl Tracker {
    pub(super) fn old(self) -> bool {
        matches!(self, Self::Ultimate | Self::Early | Self::Ninth | Self::Master | Self::Second)
    }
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

/// One that has a sign.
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
    /// The second word of each as it is in the file. Above, the commands of other programs are what ProTracker would write.
    written: Vec<u16>,
    /// Where it goes on after its end.
    pub(super) restart: usize,
    /// Steps of the timer from one tick to the next, until the song says otherwise.
    pub(super) timer: u32,
    pub(super) samples: [Sample; SAMPLES],
    /// The sounds StarTrekker makes itself, in place of a sample. They come from a file of their own.
    pub(super) synths: [Option<Synth>; SAMPLES],
    /// Where the waves for them are in `memory`: sine, saw, square, and room for noise.
    pub(super) waves: usize,
    /// A silent word, then the samples one after another as the replayers have them.
    pub memory: Vec<i8>,
    pub restored: Arc<Restored>,
}

pub(super) fn word(data: &[u8], at: usize) -> u16 {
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
        let sign = tracker(data);
        if sign.is_none() && !old::is_old(data) {
            return Err(LoadError::NotMod);
        }
        let (kept, length, from) = if sign.is_some() { (SAMPLES, SIGNATURE - 130, SIGNATURE + 4) } else { (old::SAMPLES, old::LENGTH, old::PATTERNS) };
        // One copy of "beatwave" says 129.
        let positions = match data[length] {
            0 => return Err(LoadError::Empty),
            129 => 127,
            n => usize::from(n).min(128),
        };
        let all = &data[length + 2..][..128];
        let highest = |o: &[u8]| usize::from(o.iter().copied().max().unwrap_or(0)) + 1;
        // Patterns that no position plays count too, unless what is behind the last position is rubbish.
        let mut count = highest(all);
        if count > 128 || from + count * PATTERN > data.len() {
            count = highest(&all[..positions]);
        }
        // Some of the old ones hold patterns that nothing speaks of. Then their samples begin later.
        let sounds_of_it = (0..kept).map(|n| 2 * usize::from(word(data, 42 + 30 * n))).sum::<usize>();
        if let (None, Some(room)) = (sign, data.len().checked_sub(from + sounds_of_it)) {
            if room % PATTERN == 0 && (count..=128).contains(&(room / PATTERN)) {
                count = room / PATTERN;
            }
        }
        if data.len() < from + PATTERN {
            return Err(LoadError::Truncated);
        }
        let order: Vec<u8> = all[..positions].to_vec();
        let mut played = order.clone();
        played.sort_unstable();
        played.dedup();
        let played: Vec<&[u8]> = played.into_iter().map(|p| data.get(from + usize::from(p) * PATTERN..).map_or(&[][..], |d| &d[..d.len().min(PATTERN)])).collect();
        let made_with = match sign {
            // Many trackers on a PC used its sign.
            Some(Tracker::ProTracker) if pc::made(&played) => Tracker::Other,
            Some(sign) => sign,
            None => old::version(data, &played.concat()),
        };
        let timer = sign.is_none().then(|| old::timer(data, made_with)).flatten().unwrap_or(replay::TEMPO / 125);
        let patterns = (0..count * ROWS * 4).map(|n| from + 4 * n).map(|at| {
            let mut c = word(data, at + 2);
            let (command, value) = (c >> 8 & 15, c & 0xff);
            if made_with.old() {
                return [word(data, at), old::command(made_with, c)];
            }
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
        let written = (0..count * ROWS * 4).map(|n| word(data, from + 4 * n + 2)).collect();
        let mut memory = vec![0i8; 2];
        let mut at = from + count * PATTERN;
        let samples = std::array::from_fn(|n| {
            if n >= kept {
                return Sample { loop_words: 1, ..Sample::default() };
            }
            let h = 20 + 30 * n;
            let [words, tuning, mut loop_start, loop_words] = [22, 24, 26, 28].map(|o| word(data, h + o));
            let mut loop_words = loop_words.max(1);
            if made_with.old() {
                loop_start /= 2;
                if loop_start > words {
                    (loop_start, loop_words) = (0, 1);
                }
                loop_words = loop_words.min(words - loop_start).max(1);
            }
            // Older programs counted the start in bytes, and not everything that converts from them knew.
            if loop_words > 1 && u32::from(loop_start) + u32::from(loop_words) > words.into() && u32::from(loop_start / 2) + u32::from(loop_words) <= words.into() {
                loop_start /= 2;
            }
            // ProTracker plays all of a sample once before it goes round in the beginning of it. No other program does.
            let heard = if made_with == Tracker::Other && loop_start == 0 && loop_words > 1 { words.min(loop_words) } else { words };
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
            // Of a sample with a loop the old programs play the loop alone; some only if it does not start with the sample.
            let alone = loop_start > 0 || matches!(made_with, Tracker::Ultimate | Tracker::Master);
            if made_with.old() && loop_words > 1 && alone {
                return Sample { start: start + 2 * usize::from(loop_start), words: loop_words, finetune: 0, volume: volume.min(64), loop_start: 0, loop_words };
            }
            let finetune = if made_with.old() { 0 } else { finetune & 15 };
            let sample = Sample { start, words: heard, finetune, volume: volume.min(64), loop_start, loop_words };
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
        let restart = usize::from(data[length + 1]);
        let restart = if matches!(made_with, Tracker::StarTrekker | Tracker::Other) && restart < positions { restart } else { 0 };
        let text = |b: &[u8]| b.iter().take_while(|&&b| b != 0).map(|&b| char::from(b)).filter(|c| !c.is_control()).collect::<String>().trim().to_owned();
        let (name, words) = (text(&data[..20]), (0..kept).map(|n| text(&data[20 + 30 * n..42 + 30 * n])).collect());
        Ok(Self { name, words, made_with, order, patterns, written, restart, timer, samples, synths, waves, memory, restored: Arc::default() })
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

    /// Where the points of a sample begin in `memory`, how many there are, and which of them it goes round in.
    pub fn lies(&self, n: usize) -> Option<(usize, usize, Option<[usize; 2]>)> {
        let s = self.samples.get(n).filter(|s| s.words > 0)?;
        let (len, from, round) = (2 * usize::from(s.words), 2 * usize::from(s.loop_start), 2 * usize::from(s.loop_words));
        Some((s.start, len, (s.loop_words > 1 && from < len).then_some([from, (from + round).min(len)])))
    }

    /// Whether StarTrekker makes a sound itself, and of which wave: a sine, a sawtooth, a square or noise.
    pub fn makes(&self, n: usize) -> Option<usize> {
        self.synths.get(n)?.as_ref().map(|s| s.wave)
    }

    /// How many sounds the program makes itself.
    pub fn made(&self) -> usize {
        self.synths.iter().flatten().count()
    }

    /// Which sample begins there, counted from nought.
    pub fn number(&self, start: usize) -> Option<usize> {
        self.samples.iter().position(|s| s.words > 0 && s.start == start)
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

    pub fn pattern(&self, position: usize) -> Option<usize> {
        self.order.get(position).map(|&p| p.into())
    }

    /// What is written there. A note is called what the player takes it for.
    pub fn cell(&self, position: usize, row: usize, voice: usize) -> Cell {
        let at = self.pattern(position).filter(|_| row < ROWS && voice < 4).map(|p| (p * ROWS + row) * 4 + voice);
        let Some((&[first, second], &written)) = at.and_then(|at| self.patterns.get(at).zip(self.written.get(at))) else { return Cell::default() };
        // C-1 is the lowest in the table.
        const LOWEST: u8 = 12;
        let period = first & 0xfff;
        // Some play any pitch, and the others only those that are in the table.
        let any = self.made_with.old() || matches!(self.made_with, Tracker::StarTrekker | Tracker::Other);
        let note = match PERIODS[..NOTES - 1].iter().position(|&p| period >= p as u16) {
            _ if period == 0 => Note::None,
            // Below C-0 they have no name.
            _ if any => match (f32::from(LOWEST) + 12.0 * (f32::from(PERIODS[0]) / f32::from(period)).log2()).round() {
                key @ 0.0.. => Note::Key(key as u8),
                _ => Note::Unknown,
            },
            Some(n) => Note::Key(LOWEST + n as u8),
            None => Note::Unknown,
        };
        let star = self.made_with == Tracker::StarTrekker;
        let two = |c: u16| Some(((c >> 8 & 15) as u8, c as u8)).filter(|c| *c != (0, 0));
        // There is room for more than 31 numbers, and all but StarTrekker look at the lowest bits only.
        let sample = (first >> 8 & if star { 0xf0 } else { 0x10 } | second >> 12) as u8;
        let does = |c: (u8, u8)| match c {
            // StarTrekker knows fewer than the others, goes to the top of the next pattern and has no tempo.
            (7..=9 | 0xe, _) if star => None,
            (0xd, _) if star => Some((0xd, 0)),
            (0xf, speed) if star => Some((0xf, speed.clamp(1, 31))),
            (8, _) => None,
            // On a PC, only a note can begin further in.
            (9, _) if self.made_with == Tracker::Other && period == 0 => None,
            (0xe, value) if value >> 4 == 8 && self.made_with != Tracker::Early => None,
            (0xd, row) if usize::from(row >> 4) * 10 + usize::from(row & 15) >= ROWS => Some((0xd, 0)),
            _ => Some(c),
        };
        Cell { note, sample: (sample > 0).then_some(sample), command: two(written).map(|written| Command { written, does: two(second).and_then(does) }) }
    }

    pub(super) fn note(&self, position: usize, row: usize, voice: usize) -> [u16; 2] {
        let pattern = usize::from(self.order[position]);
        self.patterns.get((pattern * ROWS + row) * 4 + voice).copied().unwrap_or_default()
    }
}
