//! The trackers of the PC for the engines.
//!
//! `Original` gets what the tracker mixes. For the others, it only says which part of which sample each voice
//! plays, and how. They get samples whose loops are laid out in one direction, and that have been restored.
use super::cycle::{Cycles, Table, soften};
use super::front::{Front, Note, Place, Regs, Seat, Sound, Stretch};
use super::restore::{self, Care, Heard, Kept, Sample, Top, UP};
use super::shelf::CYCLE;
use super::{Grade, Mode, curve};
use crate::Audible;
use crate::formats::tracker::{Bank, Loop, Path, Tracker, Voice};
use std::collections::HashMap;
use std::f32::consts::FRAC_PI_4;
use std::sync::Arc;

/// Samples that are ready to play, by the way through them and what they get above their top.
pub type Ready = Kept<(Path, Option<Top>)>;

/// Samples made at more than this many points per second need not become as much finer as the others.
const FAST: f64 = 30_000.0;
/// Nor quite as much from here on.
const BRISK: f64 = 12_000.0;

/// How loud the synthesizer goes into a stage: as loud as it would in a song with samples of the usual volume.
const DRIVE: f32 = 3.0;

struct Hand {
    path: Path,
    /// The waveform, if it is one.
    table: Option<Table>,
}

pub struct TrackerFront {
    tracker: Box<dyn Tracker>,
    bank: Arc<dyn Bank>,
    ready: Arc<Ready>,
    cycles: Cycles<Path>,
    ear: HashMap<usize, Heard>,
    hands: Vec<Option<Hand>>,
    top: Option<Top>,
    /// Whether the tracker makes the sound itself.
    original: bool,
    clean: bool,
    /// Held for as long as what is restored in the background is wanted.
    _wanted: Option<Arc<()>>,
}

/// One time around the loop, in one direction.
fn round(points: &[f32], path: Path) -> Option<Vec<f32>> {
    let (begin, end) = (path.begin, path.end.min(points.len()));
    match path.around {
        Loop::Not => None,
        Loop::Forward => Some(points[begin..end].to_vec()),
        // Back from the last one, and forwards again to where it turns around.
        Loop::PingPong => Some(points[begin + 1..end].iter().rev().chain(&points[begin + 1..]).copied().collect()),
        Loop::Mirror => Some(points[begin..end].iter().rev().chain(&points[begin..end]).copied().collect()),
    }
    .filter(|l| !l.is_empty())
}

fn care(bank: &dyn Bank, sample: usize, top: Top) -> Care {
    let rate = bank.rate(sample);
    let up = if rate > FAST { UP / 4 } else if rate > BRISK { UP / 2 } else { UP };
    Care { bits: if bank.fine(sample) { 16 } else { 8 }, up, top, rate }
}

fn make(bank: &dyn Bank, path: Path, top: Option<Top>) -> Sample {
    let points = bank.points(path);
    let around = round(&points, path);
    // The point where a loop turns around is only played if it does.
    let first = if path.around == Loop::PingPong { &points[..] } else { &points[..path.end.min(points.len())] };
    if let Some(top) = top {
        return restore::restore_with(first, around.as_deref(), care(bank, path.sample, top));
    }
    let start = first.len();
    let mut data = first.to_vec();
    let len = around.as_ref().map(Vec::len);
    data.extend(around.into_iter().flatten());
    let data: Arc<[f32]> = data.into();
    Sample { looped: len.map(|len| Stretch { data: data.clone(), start, len }), first: start, data, mended: None, synth: None }
}

/// How many points a waveform has once around.
fn turn(p: Path) -> usize {
    match p.around {
        Loop::Mirror => 2 * p.end,
        Loop::PingPong => 2 * p.end - 1,
        _ => p.end,
    }
}

/// A short loop from the very beginning is a waveform and not a recording.
fn is_cycle(p: Path) -> bool {
    p.begin == 0 && p.end > 1 && match p.around {
        Loop::Not => false,
        Loop::Forward => p.end <= CYCLE,
        Loop::PingPong | Loop::Mirror => p.end * 2 <= CYCLE,
    }
}

/// From how much goes left and right to a place between them, and how loud it is there.
fn place([left, right]: [f32; 2]) -> (f32, f32) {
    let loud = left.hypot(right) * std::f32::consts::FRAC_1_SQRT_2;
    (if loud > 0.0 { right.abs().atan2(left.abs()) / FRAC_PI_4 - 1.0 } else { 0.0 }, loud)
}

impl TrackerFront {
    pub fn new(mut tracker: Box<dyn Tracker>, bank: Arc<dyn Bank>, ready: Arc<Ready>, mode: Mode, grade: &Grade) -> Self {
        tracker.mute(mode != Mode::Original);
        let top = grade.top(mode).map(|t| match t {
            Top::Steps if bank.lines() => Top::Lines,
            Top::Heard(more) if bank.lines() => Top::Drawn(more),
            _ => t,
        });
        let wanted = top.map(|_| {
            let (paths, bank) = (bank.paths().into_iter().filter(|p| !is_cycle(*p)), bank.clone());
            ready.prepare(paths.map(|p| (p, top)).collect(), move |(p, top)| make(&*bank, p, top))
        });
        Self { tracker, bank, ready, cycles: Cycles::new(grade.top_hz, grade.tables_per_octave), ear: HashMap::new(), hands: Vec::new(), top, original: mode == Mode::Original, clean: false, _wanted: wanted }
    }

    fn sound(&mut self, i: usize, v: &Voice) -> (Sound, [f64; 2]) {
        let begins = v.start || self.hands[i].as_ref().is_none_or(|h| h.path != v.path);
        if is_cycle(v.path) {
            let bank = &self.bank;
            let len = turn(v.path);
            let hz = v.hz / len as f64;
            let to = self.cycles.table(&v.path, hz, 0, || {
                let drawn = curve::redraw_fine(&round(&bank.points(v.path), v.path).unwrap_or_default(), if bank.fine(v.path.sample) { 16 } else { 8 });
                if bank.lines() { soften(&drawn, len) } else { drawn }
            });
            let from = self.hands[i].take().and_then(|h| h.table).filter(|_| !begins).unwrap_or_else(|| to.clone());
            self.hands[i] = Some(Hand { path: v.path, table: Some(to.clone()) });
            return (Sound::Cycle { hz, from, to, span: [1.0; 2] }, [hz; 2]);
        }
        self.hands[i] = Some(Hand { path: v.path, table: None });
        let sample = self.ready.get((v.path, self.top), || make(&*self.bank, v.path, self.top)).choose(self.clean);
        let up = self.top.map_or(1, |top| care(&*self.bank, v.path.sample, top).up);
        let (then, mut part) = (sample.looped.clone(), 0.0);
        // From its first point and forwards.
        let own = sample.synth.clone().filter(|_| begins && !v.backwards && v.at == 0.0);
        let now = begins.then(|| {
            let at = if v.backwards { (v.path.end - 1) as f64 - v.at } else { v.at }.max(0.0) * up as f64;
            // On its way back it is in the loop already.
            let all = then.clone().filter(|_| v.backwards).unwrap_or_else(|| Stretch { data: sample.data.clone(), start: 0, len: sample.first });
            let skip = (at as usize).min(all.len);
            part = at.fract();
            Stretch { start: all.start + skip, len: all.len - skip, ..all }
        });
        let bank = &self.bank;
        let ear = *self.ear.entry(v.path.sample).or_insert_with(|| restore::listen(&bank.points(v.path)));
        (Sound::Pcm { speed: v.hz * up as f64, now, then, part, own }, [ear.bright * v.hz, ear.tone * v.hz])
    }
}

impl Front for TrackerFront {
    fn advance(&mut self) -> Option<u64> {
        self.tracker.tick().map(|n| n as u64)
    }

    fn clock(&self) -> f64 {
        self.tracker.rate()
    }

    fn loops(&self) -> u32 {
        self.tracker.loops()
    }

    fn place(&self) -> Place {
        self.tracker.place()
    }

    fn regs(&mut self) -> Vec<Regs> {
        Vec::new()
    }

    fn finished(&self) -> Option<(&[[i16; 2]], &[Vec<f32>])> {
        Some((self.tracker.mixed(), self.tracker.alone()))
    }

    fn synth(&self) -> Option<&[i16]> {
        self.tracker.synth()
    }

    fn hear(&mut self, only: Audible) {
        self.tracker.hear(only);
    }

    fn hurry(&mut self, on: bool) {
        self.tracker.mute(on || !self.original);
    }

    fn points(&self, voice: usize) -> Option<usize> {
        let path = self.tracker.voices().get(voice)?.as_ref()?.path;
        is_cycle(path).then(|| turn(path))
    }

    fn care(&self, voice: usize) -> Care {
        let path = self.tracker.voices().get(voice).and_then(|v| Some(v.as_ref()?.path));
        path.map_or(Care::amiga(Top::Held), |p| care(&*self.bank, p.sample, Top::Held))
    }

    fn clean_loops(&mut self, on: bool) {
        self.clean = on;
    }

    fn notes(&mut self) -> Vec<Option<Note>> {
        let voices = self.tracker.voices().to_vec();
        self.hands.resize_with(voices.len(), || None);
        let mut notes: Vec<_> = voices.iter().enumerate().map(|(i, v)| {
            let Some(v) = v else {
                self.hands[i] = None;
                return None;
            };
            let (sound, [heard, tone]) = self.sound(i, v);
            let (pan, loud) = place(v.sides);
            let behind = v.sides[0] * v.sides[1] < 0.0;
            Some(Note { heard: heard as f32, tone: tone as f32, gain: v.volume * loud, start: v.start, sound, seat: Some(Seat { channel: v.channel, pan, behind, after: 1.0, filter: v.filter, ease: v.ease }), who: self.bank.player(v.path.sample), struck: false })
        }).collect();
        // The synthesizer is as loud as it is, whatever the song wants of its samples.
        let gain = DRIVE;
        let after = 1.0 / (self.tracker.level() * gain);
        notes.extend(self.tracker.shots().iter().map(|s| {
            let (channel, shot) = s.as_ref()?;
            Some(Note { heard: shot.hz as f32, tone: shot.hz as f32, gain, start: shot.start, sound: Sound::Synth(Box::new(shot.clone())), seat: Some(Seat { channel: *channel, pan: 0.0, behind: false, after, filter: None, ease: None }), who: 0, struck: false })
        }));
        notes
    }
}

#[cfg(test)]
mod tests {
    use crate::engine::{Block, Options, Player};
    use crate::song::Song;

    /// A module with one sound that begins at its loudest, held in the first voice.
    fn module(mark: &[u8; 4], voices: usize) -> Vec<u8> {
        let mut b = vec![0; 1084 + 256 * voices];
        // 200 bytes as loud as can be, over and over.
        b[42..50].copy_from_slice(&[0, 100, 0, 64, 0, 0, 0, 100]);
        b[950] = 1;
        b[1080..1084].copy_from_slice(mark);
        b[1084..1087].copy_from_slice(&[1, 0xac, 0x10]);
        b.extend((0..200).map(|i| (100.0 * (std::f64::consts::TAU * f64::from(i) / 200.0).cos()) as i8 as u8));
        b
    }

    /// Clean once began every sound at once, and those that do not begin in silence clicked where FastTracker 2 had none.
    #[test]
    fn a_new_sound_comes_in_as_its_tracker_let_it() {
        for (mark, voices, soft) in [(b"M.K.", 4, false), (b"8CHN", 8, true)] {
            let song = Song::load(&module(mark, voices)).unwrap();
            let (mut p, mut block, mut out) = (Player::new(&song, super::Mode::Clean, &Options::default()), Block::default(), Vec::new());
            while p.time() < 0.05 && p.next_block(&mut block) {
                out.extend(block.frames.iter().map(|f| f[0].abs().max(f[1].abs())));
            }
            let most = |ms: usize| out[..ms * 48].iter().copied().fold(0.0, f32::max);
            let early = most(1) / most(20);
            assert!(if soft { early < 0.3 && most(6) / most(20) > 0.35 } else { early > 0.6 }, "{mark:?}: {early} {}", most(6) / most(20));
        }
    }
}
