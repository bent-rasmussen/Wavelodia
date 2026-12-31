//! The trackers of the PC for the engines.
//!
//! `Original` gets what the tracker mixes. For the others, it only says which part of which sample each voice
//! plays, and how. They get samples whose loops are laid out in one direction, and that have been restored.
use super::cycle::{Cycles, Table, soften};
use super::front::{Front, Note, Place, Played, Regs, Seat, Sound, Stretch};
use super::restore::{self, Care, Heard, Kept, Sample, Top, UP};
use super::shelf::CYCLE;
use super::{Grade, Mode, curve};
use crate::Audible;
use crate::formats::tracker::{Bank, Loop, Path, Tracker, Voice};
use std::collections::HashMap;
use std::f32::consts::FRAC_PI_4;
use std::sync::Arc;

/// Samples that are ready to play, by the way through them, what they get above their top, and whether those in stereo have
/// both sides.
pub type Ready = Kept<(Path, Option<Top>, bool)>;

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
    both: bool,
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

fn make(bank: &dyn Bank, (path, top, both): (Path, Option<Top>, bool)) -> Sample {
    let Some(sides) = bank.sides(path) else { return one_side(bank, &bank.points(path), path, top) };
    // Whether both are heard or not, the same is done to them.
    let top = top.map(Top::for_both_sides);
    if !both {
        return one_side(bank, &bank.points(path), path, top);
    }
    let [left, right] = sides.map(|points| one_side(bank, &points, path, top));
    left.beside(&right)
}

fn one_side(bank: &dyn Bank, points: &[f32], path: Path, top: Option<Top>) -> Sample {
    let around = round(points, path);
    // The point where a loop turns around is only played if it does.
    let first = if path.around == Loop::PingPong { points } else { &points[..path.end.min(points.len())] };
    if let Some(top) = top {
        return restore::restore_with(first, around.as_deref(), care(bank, path.sample, top));
    }
    let start = first.len();
    let mut data = first.to_vec();
    let len = around.as_ref().map(Vec::len);
    data.extend(around.into_iter().flatten());
    let data: Arc<[f32]> = data.into();
    Sample { looped: len.map(|len| Stretch { data: data.clone(), start, len }), first: start, data, mended: None, synth: None, side: None }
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
            ready.prepare(paths.map(|p| (p, top, grade.both)).collect(), move |key| make(&*bank, key))
        });
        Self { tracker, bank, ready, cycles: Cycles::new(grade.top_hz, grade.tables_per_octave), ear: HashMap::new(), hands: Vec::new(), top, both: grade.both, original: mode == Mode::Original, clean: false, _wanted: wanted }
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
        let sample = self.ready.get((v.path, self.top, self.both), || make(&*self.bank, (v.path, self.top, self.both))).choose(self.clean);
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
        (Sound::Pcm { speed: v.hz * up as f64, now, then, part, own, side: sample.side.clone() }, [ear.bright * v.hz, ear.tone * v.hz])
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

    fn played(&self, voice: usize) -> Option<Played> {
        let v = self.tracker.voices().get(voice)?.as_ref()?;
        Some(Played { id: v.path.sample as u32 + 1, rate: v.hz, lies: None })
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
    use super::{Bank, Mode, Path};
    use crate::engine::{Block, Options, Player, Stage};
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

    fn play(song: &Song, mode: Mode, o: &Options) -> Vec<[f32; 2]> {
        let (mut p, mut block, mut out) = (Player::new(song, mode, o), Block::default(), Vec::new());
        while p.time() < 15.5 && p.next_block(&mut block) {
            out.extend_from_slice(&block.frames);
        }
        out
    }

    /// How strong a tone is on each side for so many seconds from `from`, in dB.
    fn strong(x: &[[f32; 2]], hz: f64, from: f64, long: f64) -> [f64; 2] {
        let x = &x[(from * 48_000.0) as usize..][..(long * 48_000.0) as usize];
        [0, 1].map(|side| {
            let (mut a, mut b) = (0.0, 0.0);
            for (i, f) in x.iter().enumerate() {
                let (sin, cos) = (std::f64::consts::TAU * hz * i as f64 / 48_000.0).sin_cos();
                let window = (std::f64::consts::PI * i as f64 / x.len() as f64).sin().powi(2);
                (a, b) = (a + f64::from(f[side]) * sin * window, b + f64::from(f[side]) * cos * window);
            }
            10.0 * ((a * a + b * b) / (x.len() as f64).powi(2) + 1e-14).log10()
        })
    }

    fn none() -> Options {
        Options { movement: false, variation: false, placed: false, ringing: false, clean_loops: false, room: 0.0, depth: 0.0, bass: 0.0, body: 0.0, punch: 0.0, stage: Stage::Off, ..Options::default() }
    }

    /// The right side of samples in stereo was read from songs for Impulse Tracker and never played, in any mode, and those of
    /// FastTracker 2 were heard in mono.
    #[test]
    fn samples_in_stereo_have_both_sides() {
        let it = Song::load(include_bytes!("../../testdata/stereo.it")).unwrap();
        // 10 turns in 1000 points on the left and 16 on the right, held, let go, and through a filter; and drums.
        // Enhanced has its bass in the middle, whoever plays it, so there a high overtone of each is asked.
        let hz = |mode: Mode, turns: f64| turns * 22.05 * if mode == Mode::Enhanced { 13.0 } else { 1.0 };
        for (mode, o) in [(Mode::Clean, none()), (Mode::Enhanced, none()), (Mode::Enhanced, Options { movement: true, variation: true, less_hiss: true, flowing_loops: true, full_tails: true, rebuilt: true, fuller: true, ..none() })] {
            let x = play(&it, mode, &o);
            for (from, long, left, right) in [(0.5, 2.0, 10.0, 16.0), (3.1, 1.2, 10.0, 16.0), (5.0, 1.5, 10.0, 16.0), (7.7, 0.25, 22.0, 9.0), (8.6, 0.25, 22.0, 9.0)] {
                let [l, r] = [strong(&x, hz(mode, left), from, long), strong(&x, hz(mode, right), from, long)];
                assert!(l[0] > l[1] + 15.0 && r[1] > r[0] + 15.0 && (l[0] - r[1]).abs() < 10.0, "{mode:?} {from}: {l:.1?} {r:.1?}");
            }
        }
        // Without them only the left one is heard, in the middle, and so does the old tracker. A width of nothing is both at once.
        for (mode, both, width, there) in [(Mode::Original, true, 0.6, -60.0), (Mode::Enhanced, false, 0.6, -60.0), (Mode::Enhanced, true, 0.0, 0.0), (Mode::Clean, true, 0.0, 0.0)] {
            let x = play(&it, mode, &Options { both_sides: both, width, ..none() });
            let [l, r] = [strong(&x, hz(mode, 10.0), 0.5, 2.0), strong(&x, hz(mode, 16.0), 0.5, 2.0)];
            // Enhanced spreads what has only one side a little by itself.
            assert!((l[0] - l[1]).abs() < 6.0 && (r[0] - r[1]).abs() < 6.0, "{mode:?}: {l:.1?} {r:.1?}");
            assert!(if there == 0.0 { (l[0] - r[0]).abs() < 6.0 } else { r[0] < l[0] - 30.0 }, "{mode:?}: {l:.1?} {r:.1?}");
        }
    }

    /// Songs from ModPlug Tracker may ask for filters that reach an octave higher. Clean and Enhanced know them, and Original is
    /// Impulse Tracker, which does not.
    #[test]
    fn wide_filters_let_more_through() {
        let mut b = include_bytes!("../../testdata/stereo.it").to_vec();
        let narrow = Song::load(&b).unwrap();
        b[0x2d] |= 0x10;
        let wide = Song::load(&b).unwrap();
        assert!(play(&narrow, Mode::Original, &none()) == play(&wide, Mode::Original, &none()));
        for mode in [Mode::Clean, Mode::Enhanced] {
            let [n, w] = [&narrow, &wide].map(|s| crate::engine::master::balance(&play(s, mode, &none())[5 * 48_000..13 * 48_000 / 2], 48_000.0));
            println!("{mode:?}: {n:.1?} {w:.1?}");
            assert!(w[4] > n[4] + 3.0, "{mode:?}: {n:.1?} {w:.1?}");
        }
    }

    /// The same for songs of one's own, by their paths in the file SONGS.
    #[test]
    #[ignore = "asks for songs"]
    fn what_wide_filters_do() {
        for name in std::fs::read_to_string(std::env::var("SONGS").unwrap()).unwrap().lines() {
            let mut b = std::fs::read(name).unwrap();
            let of = |b: &[u8]| {
                let song = Song::load(b).unwrap();
                let a = crate::engine::analyse(&song, 0);
                let o = Options { max_seconds: 30.0, quality: crate::engine::Quality::Live, chairs: a.chairs, struck: a.struck, usual: a.usual, level: 1.0, tone: a.tone, ..Options::default() };
                [Mode::Original, Mode::Clean, Mode::Enhanced].map(|mode| crate::engine::master::balance(&crate::engine::render(&song, mode, &o), 48_000.0))
            };
            let wide = of(&b);
            b[0x2d] &= !0x10;
            let narrow = of(&b);
            for i in 0..3 {
                println!("WIDE {} {}: {:+.1?} | before {:.1?}", ["original", "clean   ", "enhanced"][i], name.rsplit(['/', '\\']).next().unwrap(), std::array::from_fn::<f64, 5, _>(|k| wide[i][k] - narrow[i][k]), narrow[i]);
            }
        }
    }

    /// Old versions of Impulse Tracker marked samples as stereo that were not, and what lies behind them belongs to another. One in
    /// "cosmic disturbance" by Nemesis has that sample on its right side.
    #[test]
    fn a_right_side_that_belongs_to_another_sample_is_none() {
        let good = include_bytes!("../../testdata/stereo.it");
        let heads: Vec<usize> = good.windows(4).enumerate().filter(|(_, w)| *w == b"IMPS").map(|(i, _)| i).collect();
        let place = |h: usize| u32::from_le_bytes(good[h + 72..][..4].try_into().unwrap());
        let sides = |b: &[u8]| {
            let song = crate::formats::it::Song::load(b).unwrap();
            [0, 1].map(|n| Bank::sides(&song, Path { sample: n, end: 100, ..Path::default() }).is_some())
        };
        assert_eq!(sides(good), [true, true]);
        // The other one begins in what would be the right side of the first, or its own right side is not all there.
        let mut b = good.to_vec();
        b[heads[1] + 72..][..4].copy_from_slice(&(place(heads[1]) - 2500).to_le_bytes());
        assert_eq!(sides(&b), [false, true]);
        assert_eq!(sides(&good[..place(heads[1]) as usize + 7000]), [true, false]);
    }

    /// Whatever happens to one side happens to the other: a song with its sides changed about sounds the same the other way round,
    /// through loops, filters, and one note after the other.
    #[test]
    fn neither_side_of_a_sample_is_treated_differently() {
        let bytes = include_bytes!("../../testdata/stereo.it");
        let song = Song::load(bytes).unwrap();
        let mut turned = crate::formats::it::Song::load(bytes).unwrap();
        for s in turned.samples.iter_mut().filter(|s| s.length > 0 && s.right.points(s.length as usize, 10).iter().any(|v| *v != 0.0)) {
            std::mem::swap(&mut s.data, &mut s.right);
        }
        let turned = Song::It(std::sync::Arc::new(turned));
        for mode in [Mode::Clean, Mode::Enhanced] {
            // Then comes a sample with one side, which Enhanced spreads by itself.
            let [a, b] = [&song, &turned].map(|s| play(s, mode, &none())[..11 * 48_000].to_vec());
            let apart = a.iter().zip(&b).map(|(a, b)| (a[0] - b[1]).abs().max((a[1] - b[0]).abs())).fold(0.0, f32::max);
            let most = a.iter().flatten().fold(0.0f32, |m, v| m.max(v.abs()));
            assert!(a.len() == b.len() && most > 0.05 && apart < most * 1e-3, "{mode:?}: {apart} of {most}");
        }
    }

    /// Low notes are narrow and high ones wide. In a line that leaps, what was left of a note got the width of the next one at once, or
    /// came out later than it should, and every leap clicked, with all switches off. So did every tick of an arpeggio.
    #[test]
    fn a_line_that_leaps_does_not_click() {
        let tau = std::f64::consts::TAU;
        // 40 turns that are never quite the same, so that it is played as a sample and not as a waveform.
        let sample: Vec<u8> = (0..2000).map(|i| {
            let at = f64::from(i) / 2000.0 * tau;
            (100.0 * (40.0 * at + 0.4 * (3.0 * at).sin()).sin() * (0.75 + 0.25 * at.sin())) as i8 as u8
        }).collect();
        let song = |note: &dyn Fn(usize) -> [u8; 4]| {
            let mut b = module(b"8CHN", 8);
            let from = b.len() - 200;
            b.truncate(from);
            b[42..50].copy_from_slice(&[3, 232, 0, 64, 0, 0, 3, 232]);
            b.extend(&sample);
            (0..64).for_each(|row| b[1084 + row * 32..][..4].copy_from_slice(&note(row)));
            Song::load(&b).unwrap()
        };
        // Low and high by turns and the same note again, and one that goes up by 7 and 12 halftones, tick after tick.
        let leaps = song(&|row| if row % 2 == 1 { [0; 4] } else if [0, 2, 5, 6].contains(&(row / 2 % 8)) { [3, 0x58, 0x10, 0] } else { [0, 0x71, 0x10, 0] });
        let arpeggio = song(&|row| if row % 16 == 0 { [1, 0xac, 0x10, 0x7c] } else { [0, 0, 0, 0x7c] });
        // How sharply the wave turns at its sharpest, on the worse side, against how loud it is.
        let sharp = |song: &Song, mode: Mode, o: &Options| {
            let x = play(song, mode, o);
            (0..2).map(|side| {
                let x: Vec<f32> = x[..48_000 * 5].iter().map(|f| f[side]).collect();
                let loud = (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
                x.windows(4).map(|w| (w[3] - 3.0 * w[2] + 3.0 * w[1] - w[0]).abs()).fold(0.0, f32::max) / loud
            }).fold(0.0, f32::max)
        };
        let mut worse = Vec::new();
        for (what, song) in [("leaps", &leaps), ("arpeggio", &arpeggio)] {
            let clean = sharp(song, Mode::Clean, &none());
            for (name, o) in [
                ("nothing", none()),
                ("room", Options { room: 1.0, depth: 1.0, ..none() }),
                ("placed", Options { room: 1.0, depth: 1.0, placed: true, ..none() }),
                ("varied", Options { variation: true, movement: true, ringing: true, clean_loops: true, ..none() }),
                ("rebuilt", Options { rebuilt: true, ..none() }),
                ("fuller", Options { rebuilt: true, fuller: true, ..none() }),
                ("usual", Options::default()),
            ] {
                let enhanced = sharp(song, Mode::Enhanced, &o);
                println!("{what}, {name}: {enhanced:.4}, clean {clean:.4}");
                if enhanced > clean * 2.0 {
                    worse.push(format!("{what}, {name}: {enhanced:.4}, clean {clean:.4}"));
                }
            }
        }
        assert!(worse.is_empty(), "{worse:?}");
    }

    /// What makes a voice wide rings for a while after the sound. It was cut off with the voice, which clicked, and the rest of it came
    /// out when the next note began, and clicked again. The more voices a song has, the longer that ring is.
    #[test]
    fn a_note_that_ends_leaves_no_click() {
        let mut b = module(b"8CHN", 8);
        let from = b.len() - 200;
        b.truncate(from);
        // Played once: 2400 points that come and go softly, with 25 to a turn. At these pitches they end at other places in a tick.
        b[42..50].copy_from_slice(&[4, 176, 0, 64, 0, 0, 0, 1]);
        b.extend((0..2400).map(|i| {
            let (at, tau) = (f64::from(i), std::f64::consts::TAU);
            (110.0 * (tau * at / 25.0).sin() * (at / 200.0).min((2399.0 - at) / 60.0).clamp(0.0, 1.0)) as i8 as u8
        }));
        b[1084..1084 + 2048].fill(0);
        for (n, period) in (0x71u16..0x81).enumerate() {
            b[1084 + n * 128 + 28..][..3].copy_from_slice(&[0, period as u8, 0x10]);
        }
        let song = Song::load(&b).unwrap();
        let clean = play(&song, Mode::Clean, &none());
        // In the pauses and when the next note begins: how sharply the wave turns against how it does in the note.
        let turn = |x: &[[f32; 2]], side: usize, at: usize| (x[at + 3][side] - 3.0 * x[at + 2][side] + 3.0 * x[at + 1][side] - x[at][side]).abs();
        let quiet = |at: usize| clean[at.saturating_sub(48)..(at + 52).min(clean.len())].iter().all(|f| f[0].abs().max(f[1].abs()) < 0.002);
        let kinds = [("nothing", none()), ("rebuilt", Options { rebuilt: true, ..none() }), ("fuller", Options { rebuilt: true, fuller: true, ..none() })];
        for ((name, o), side) in kinds.iter().flat_map(|k| [(k, 0), (k, 1)]) {
            let enhanced = play(&song, Mode::Enhanced, o);
            let most = (0..48_000 * 7).map(|at| turn(&enhanced, side, at)).fold(0.0, f32::max);
            let (worst, when) = (0..48_000 * 7).filter(|at| quiet(*at)).map(|at| (turn(&enhanced, side, at), at)).fold((0.0, 0), |a, b| if b.0 > a.0 { b } else { a });
            println!("{name}, side {side}: {worst:.6} at {:.3} s, {most:.6} in the notes", when as f64 / 48_000.0);
            assert!(worst < most * 0.5, "{name}, side {side}: {worst:.6} at {:.3} s, {most:.6} in the notes", when as f64 / 48_000.0);
        }
    }

    /// 128 turns of a tone, going round, and what is played with it, by row, period and volume.
    fn line(turn: &dyn Fn(f64, f64) -> f64, notes: &[(usize, u16, u8)]) -> Song {
        let mut b = module(b"8CHN", 8);
        let from = b.len() - 200;
        b.truncate(from);
        const LONG: usize = 8192;
        let half = (LONG as u16 / 2).to_be_bytes();
        b[42..50].copy_from_slice(&[half[0], half[1], 0, 64, 0, 0, half[0], half[1]]);
        b.extend((0..LONG).map(|i| (100.0 * turn(i as f64 / 64.0, i as f64 / LONG as f64)).clamp(-127.0, 127.0) as i8 as u8));
        b[1084..1084 + 2048].fill(0);
        for (row, period, volume) in notes {
            b[1084 + row * 32..][..4].copy_from_slice(&[(period >> 8) as u8, *period as u8, 0x1c, *volume]);
        }
        Song::load(&b).unwrap()
    }

    /// Hz of that tone.
    fn hz(period: u16) -> f64 {
        8363.0 * 428.0 / 64.0 / f64::from(period)
    }

    fn sawtooth(turns: f64) -> f64 {
        (1..=12).map(|k| (std::f64::consts::TAU * turns * f64::from(k)).sin() / f64::from(k)).sum::<f64>() * 0.6
    }

    /// Several voices must not move a note to one side, or out of tune, or make it louder, and much of it must not be gone where
    /// there is only one loudspeaker.
    #[test]
    fn a_fuller_synth_stays_where_it_is() {
        let loud = |x: &mut dyn Iterator<Item = f32>| 10.0 * x.map(|v| f64::from(v).powi(2)).sum::<f64>().max(1e-12).log10();
        // 261 Hz and 523 Hz, for seven seconds.
        for period in [214, 107] {
            let hz = hz(period);
            for (name, turn) in [("sawtooth", &(|t: f64, _: f64| sawtooth(t)) as &dyn Fn(f64, f64) -> f64), ("sine", &|t, _| (std::f64::consts::TAU * t).sin())] {
                let song = line(turn, &[(0, period, 64), (62, 0, 0)]);
                let [one, more] = [false, true].map(|fuller| play(&song, Mode::Enhanced, &Options { rebuilt: true, fuller, ..none() })[4_800..48_000 * 7].to_vec());
                let apart = loud(&mut one.iter().zip(&more).flat_map(|(a, b)| [a[0] - b[0], a[1] - b[1]])) - loud(&mut one.iter().flatten().copied());
                let all = [&one, &more].map(|x| loud(&mut x.iter().flatten().copied()));
                let sides = [&one, &more].map(|x| { let [l, r] = [0, 1].map(|s| loud(&mut x.iter().map(|f| f[s]))); l - r });
                let mono = [&one, &more].map(|x| loud(&mut x.iter().map(|f| f[0] + f[1])));
                // How high its first overtone is on both sides together, where it is loud more than where it is soft.
                let high = |x: &[[f32; 2]]| {
                    const PART: usize = 2_400;
                    let parts: Vec<(f64, f64)> = x.chunks_exact(PART).enumerate().map(|(n, x)| x.iter().enumerate().fold((0.0, 0.0), |(a, b), (i, f)| {
                        let (sin, cos) = (std::f64::consts::TAU * hz * (n * PART + i) as f64 / 48_000.0).sin_cos();
                        let w = (std::f64::consts::PI * i as f64 / PART as f64).sin().powi(2) * f64::from(f[0] + f[1]);
                        (a + w * cos, b - w * sin)
                    })).collect();
                    let (a, b) = parts.windows(2).fold((0.0, 0.0), |(a, b), w| (a + w[0].0 * w[1].0 + w[0].1 * w[1].1, b + w[0].0 * w[1].1 - w[0].1 * w[1].0));
                    b.atan2(a) / std::f64::consts::TAU * 48_000.0 / PART as f64
                };
                let cents = 1200.0 * (1.0 + (high(&more) - high(&one)) / hz).log2();
                println!("{name} {period}: {apart:.1} dB apart, {:.2} dB louder, sides {:.2} dB, mono {:.2} dB, {cents:.2} cents", all[1] - all[0], sides[1] - sides[0], mono[1] - mono[0]);
                assert!(apart > -12.0, "{name} {period}: only {apart:.1} dB is new");
                assert!((all[1] - all[0]).abs() < 0.5 && (sides[1] - sides[0]).abs() < 1.5, "{name} {period}: {all:?}, {sides:?}");
                assert!(mono[1] - mono[0] > -3.0, "{name} {period}: {mono:?}");
                assert!(cents.abs() < 1.0, "{name} {period}: {cents} cents");
            }
        }
    }

    /// What is thick already stays as it is, and so do drums and all that no synthesizer plays.
    #[test]
    fn only_thin_synths_become_fuller() {
        let melody: Vec<_> = (0..16).map(|n| (n * 4, [214, 190, 170, 160, 143][n * 3 % 5], 64)).collect();
        let drum: Vec<_> = (0..16).map(|n| (n * 4, 214, 64)).collect();
        let thin = |t: f64, _: f64| sawtooth(t);
        // One of the two has a turn more in the loop, which is 13 cents, and that beats.
        let two = |t: f64, at: f64| 0.5 * (sawtooth(t) + sawtooth(t + at + 0.3));
        let falls = |t: f64, at: f64| sawtooth(t) * (-at * 12.0).exp();
        // Of three such sounds, in tune with each other and as a piano has them.
        let chord = |t: f64, _: f64| 0.4 * (sawtooth(t) + sawtooth(1.25 * t) + sawtooth(1.5 * t));
        let piano = |t: f64, _: f64| 0.4 * (sawtooth(t) + sawtooth(t * 161.0 / 128.0 + 0.2) + sawtooth(1.5 * t + 0.4));
        for (name, song, changes) in [("thin", line(&thin, &melody), true), ("two oscillators", line(&two, &melody), false), ("chord", line(&chord, &melody), false), ("piano", line(&piano, &melody), false), ("struck", line(&falls, &drum), false), ("hiss", line(&|t, _| ((t * 64.0 + 1.0).round() * 12.9898).sin() * 43_758.547 % 1.0, &melody), false)] {
            let a = crate::engine::analyse(&song, 0);
            let at = |rebuilt, fuller| play(&song, Mode::Enhanced, &Options { rebuilt, fuller, struck: a.struck, usual: a.usual, ..none() });
            let apart = |a: &[[f32; 2]], b: &[[f32; 2]]| {
                let (new, all) = a.iter().flatten().zip(b.iter().flatten()).fold((0.0, 1e-12), |(n, s), (a, b)| (n + f64::from(a - b).powi(2), s + f64::from(*a).powi(2)));
                10.0 * (new / all + 1e-20).log10()
            };
            let (one, more) = (at(true, false), at(true, true));
            println!("{name}: {:?}, {:.1} dB", a.struck.all().collect::<Vec<_>>(), apart(&one, &more));
            assert_eq!(apart(&one, &more) > -12.0, changes, "{name}");
            assert!(changes || apart(&one, &more) < -40.0 || name == "two oscillators" && apart(&one, &more) < -15.0, "{name}");
            assert_eq!(a.struck.all().count() > 0, name == "struck");
            // Without the synthesizer it does nothing at all.
            assert!(at(false, true) == at(false, false), "{name}");
        }
    }

    /// The bottom of a bass is held together by being one, and in the middle.
    #[test]
    fn a_fuller_bass_has_one_bottom() {
        // 65 Hz.
        let song = line(&|t, _| sawtooth(t), &[(0, 856, 64), (62, 0, 0)]);
        let [one, more] = [false, true].map(|fuller| play(&song, Mode::Enhanced, &Options { rebuilt: true, fuller, ..none() }));
        for k in 1..=3 {
            let [a, b] = [&one, &more].map(|x| strong(x, hz(856) * f64::from(k), 0.5, 3.0));
            println!("overtone {k}: {a:.1?} and {b:.1?} dB");
            assert!((a[0] - b[0]).abs() < 0.6 && (b[0] - b[1]).abs() < 1.0, "overtone {k}: {a:?}, {b:?}");
        }
    }

    /// The song says again and again what a note is to go on with, and voices that took it for something new stopped after one round
    /// of their loop.
    #[test]
    fn separate_voices_play_as_long_as_the_note() {
        // Two oscillators, for one has a turn more in the loop.
        let song = line(&|t, at| 0.5 * (sawtooth(t) + sawtooth(t + at + 0.3)), &[(0, 214, 64), (62, 0, 0)]);
        let [one, two] = [false, true].map(|voices| play(&song, Mode::Enhanced, &Options { rebuilt: true, voices, ..none() }));
        let loud = |x: &[[f32; 2]], of: &dyn Fn(&[f32; 2]) -> f32| 10.0 * (x.iter().map(|f| f64::from(of(f)).powi(2)).sum::<f64>() / x.len() as f64 + 1e-12).log10();
        let leap = |x: &[[f32; 2]]| (0..2).flat_map(|s| x.windows(3).map(move |w| (w[0][s] - 2.0 * w[1][s] + w[2][s]).abs())).fold(0.0, f32::max);
        // One round is half a second, and the two are together and against each other once in it.
        const ROUND: usize = 23_520;
        for (n, (a, b)) in one[9_600..].chunks_exact(ROUND).zip(two[9_600..].chunks_exact(ROUND)).take(12).enumerate() {
            let [more, wide] = [loud(b, &|f| f[0].hypot(f[1])) - loud(a, &|f| f[0].hypot(f[1])), loud(b, &|f| f[0] - f[1]) - loud(b, &|f| f[0] + f[1])];
            println!("round {n}: {more:.1} dB louder, sides {wide:.1} dB, leaps {:.4} and {:.4}", leap(a), leap(b));
            assert!(more.abs() < 1.5 && wide > -12.0, "round {n}: {more:.1} dB louder, sides {wide:.1} dB");
            assert!(leap(b) < 1.6 * leap(a), "round {n}: {} against {}", leap(b), leap(a));
        }
    }

    /// They wander a little, each by itself. After a jump they began as if they had not, 3 dB apart from what is heard without one,
    /// and as if no note had been before.
    #[test]
    fn a_jump_finds_separate_voices_where_they_would_be() {
        let song = line(&|t, at| 0.5 * (sawtooth(t) + sawtooth(t + at + 0.3)), &[(0, 240, 64), (8, 214, 64), (62, 0, 0)]);
        let options = Options { rebuilt: true, voices: true, ..none() };
        let whole = play(&song, Mode::Enhanced, &options);
        let (mut p, mut block, mut there) = (Player::new(&song, Mode::Enhanced, &options), Block::default(), Vec::new());
        p.seek(4.0);
        let start = p.frame() as usize;
        while there.len() < 48_000 && p.next_block(&mut block) {
            there.extend(block.frames.iter().map(|f| [f[0], f[1]]));
        }
        let loud = |x: &mut dyn Iterator<Item = f32>| 10.0 * (x.map(|v| f64::from(v).powi(2)).sum::<f64>() + 1e-12).log10();
        // Not at once, for filters begin anew.
        let (a, b) = (&there[9_600..48_000], &whole[start + 9_600..start + 48_000]);
        let off = loud(&mut a.iter().flatten().zip(b.iter().flatten()).map(|(a, b)| a - b)) - loud(&mut b.iter().flatten().copied());
        println!("{off:.1} dB apart after a jump");
        assert!(off < -30.0, "{off:.1} dB apart after a jump");
    }

    /// New hiss lies over the note in the middle, for it is no voice. It has to be there, once, from the beginning of the loop on.
    #[test]
    fn separate_voices_leave_new_hiss_in_the_middle() {
        let dice = std::cell::Cell::new(9u32);
        let song = line(&|t, at| {
            dice.set(dice.get().wrapping_mul(1_664_525).wrapping_add(1_013_904_223));
            0.5 * (sawtooth(t) + sawtooth(t + at + 0.3)) + 0.03 * f64::from(dice.get() as i32) / f64::from(i32::MAX)
        }, &[(0, 214, 64), (62, 0, 0)]);
        let [old, one, two] = [(false, false), (true, false), (true, true)].map(|(fresh_hiss, voices)| play(&song, Mode::Enhanced, &Options { rebuilt: true, fresh_hiss, voices, ..none() }));
        let loud = |x: &mut dyn Iterator<Item = f32>| { let (s, n) = x.fold((1e-12, 0), |(s, n), v| (s + f64::from(v).powi(2), n + 1)); 10.0 * (s / f64::from(n)).log10() };
        // Far above the twelfth overtone there is only hiss.
        let hiss = |x: &[[f32; 2]], side: f32| loud(&mut x.windows(5).map(|w| { let v = |i: usize| w[i][0] + side * w[i][1]; v(0) - 4.0 * v(1) + 6.0 * v(2) - 4.0 * v(3) + v(4) }));
        assert!(old.iter().zip(&one).any(|(a, b)| a != b), "there is no new hiss");
        const ROUND: usize = 23_520;
        for (n, (a, b)) in one[4_800..].chunks_exact(ROUND).zip(two[4_800..].chunks_exact(ROUND)).take(12).enumerate() {
            let more = loud(&mut b.iter().flatten().copied()) - loud(&mut a.iter().flatten().copied());
            let (mid, sides) = (hiss(b, 1.0) - hiss(a, 1.0), hiss(b, -1.0) - hiss(a, 1.0));
            println!("round {n}: {more:.1} dB louder, hiss {mid:.1} dB in the middle, {sides:.1} at the sides");
            assert!(more.abs() < 1.5 && mid.abs() < 1.5, "round {n}: {more:.1} dB louder, hiss {mid:.1} dB");
        }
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
