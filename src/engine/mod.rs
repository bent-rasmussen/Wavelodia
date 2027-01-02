//! Turns replayer ticks into sound.
//!
//! * `Original` is the old machine and nothing added by us: the Amiga with its 8-bit data, its mixer for
//!   eight voices and its filters, or the mixer of the PC tracker. A recording is left as it is.
//! * `Clean` redraws the waveforms with every harmonic up to 20 kHz and reads samples along their curve.
//! * `Enhanced` builds on `Clean`: glides, restored samples, width, warmth and room.
mod ahx_front;
mod amiga;
mod aon_front;
mod body;
pub mod chairs;
mod chip_front;
mod crown;
pub mod curve;
pub mod cycle;
pub mod dsp;
#[cfg(test)]
mod exact;
mod fc_front;
mod finished;
pub mod flow;
mod front;
mod fuller;
mod hands;
pub mod hiss;
pub mod instead;
pub mod loudness;
mod many;
pub mod master;
pub mod mixers;
mod ml_front;
mod modern;
mod movement;
mod past;
pub mod patch;
mod paula;
pub mod peaks;
mod polish;
mod poly;
pub mod portrait;
pub mod rebuilt;
mod recording;
pub mod restore;
mod reverb;
mod shelf;
pub mod sections;
pub mod sounds;
mod space;
pub mod stage;
mod strand;
mod strings;
mod tail;
mod tones;
mod tracker_front;
mod variation;
pub mod work;
mod tuning;
mod walls;
pub mod struck;
pub mod written;
mod ym_front;

pub use amiga::Amiga;
pub use front::Place;
pub use shelf::Restored;
pub use sounds::Sounds;
pub use stage::Stage;
use chairs::Chairs;
use restore::Top;
use strings::STRINGS;
pub use tracker_front::Ready;

use crate::chips::opl::{self, HighPass};
use crate::formats::tracker::BESIDE_SYNTH;
use crate::{Audible, Song, formats::ahx};
use amiga::{Circuit, Led, Stream};
use dsp::Care;
use finished::Finished;
use front::{Front, Regs};
use instead::Usual;
use loudness::Meter;
use sections::Sections;
use modern::Modern;
use paula::{Exact, Paula};
use recording::Recording;
use struck::Struck;
use written::Written;

pub const PAULA_HZ: f64 = ahx::PAULA_HZ;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Original,
    Clean,
    Enhanced,
}

impl Mode {
    pub const ALL: [Self; 3] = [Self::Original, Self::Clean, Self::Enhanced];

    pub fn title(self) -> &'static str {
        match self {
            Self::Original => "Original",
            Self::Clean => "Clean",
            Self::Enhanced => "Enhanced",
        }
    }

    /// For file names and the command line.
    pub fn name(self) -> &'static str {
        match self {
            Self::Original => "original",
            Self::Clean => "clean",
            Self::Enhanced => "enhanced",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quality {
    /// For a computer that is too busy for more while it plays: `Enhanced` works at the rate that comes out, as `Clean`
    /// does. Never for files, so nobody outside can ask for it.
    #[non_exhaustive]
    Light,
    /// Keeps up with a sound card on an ordinary computer.
    Live,
    /// Better than anybody can hear, and still fast enough for most songs while they play.
    Best,
    /// Hardly worse than a file of 24 bits can hold, however long it takes. For files, not for playing.
    Utmost,
}

/// The numbers behind a quality.
#[derive(Clone)]
pub struct Grade {
    step_taps: usize,
    curve_taps: usize,
    oversample: usize,
    /// Highest harmonic.
    top_hz: f64,
    tables_per_octave: f64,
    care: Care,
    /// What else is done to samples.
    more: restore::More,
    /// Whether those in stereo have both sides.
    both: bool,
    /// Only the notes are wanted and nobody will hear them, so samples may stay as they are.
    notes_only: bool,
    /// They have to.
    held: bool,
}

impl Grade {
    fn for_notes(self) -> Self {
        Self { notes_only: true, ..self }
    }

    /// For whoever wants to look at the samples besides.
    fn for_samples(self) -> Self {
        Self { held: true, ..self.for_notes() }
    }

    /// What a player gives its samples that always makes them finer.
    fn plain(&self) -> Top {
        if self.held { Top::Held } else { Top::Steps }
    }

    /// What `mode` gives samples whose points the old player held.
    fn top(&self, mode: Mode) -> Option<Top> {
        match mode {
            _ if self.notes_only => None,
            Mode::Original => None,
            Mode::Clean => Some(Top::Steps),
            Mode::Enhanced => Some(Top::Heard(self.more)),
        }
    }
}

impl Quality {
    fn grade(self, rate: u32) -> Grade {
        // Work at about this rate inside, whatever comes out.
        let over = |inside: u32| inside.div_ceil(rate).next_power_of_two();
        let (light, live, best) = (over(44_100) as usize, over(88_000) as usize, over(352_000) as usize);
        let rate = f64::from(rate);
        match self {
            Self::Light => Grade { oversample: light, ..Self::Live.grade(rate as u32) },
            Self::Live => Grade { step_taps: 64, curve_taps: 32, oversample: live, top_hz: (rate * 0.417).min(20_000.0), tables_per_octave: 6.0, care: Care::Usual, more: restore::More::NONE, both: true, notes_only: false, held: false },
            Self::Best => Grade { step_taps: 256, curve_taps: 128, oversample: best, top_hz: (rate * 0.45).min(22_000.0), tables_per_octave: 24.0, care: Care::Usual, more: restore::More::NONE, both: true, notes_only: false, held: false },
            Self::Utmost => Grade { step_taps: 512, curve_taps: 512, oversample: 2 * best, top_hz: (rate * 0.455).min(22_000.0), tables_per_octave: 24.0, care: Care::Utmost, more: restore::More::NONE, both: true, notes_only: false, held: false },
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Options {
    pub rate: u32,
    pub quality: Quality,
    pub subsong: usize,
    /// Extra passes after the first.
    pub loops: u32,
    pub max_seconds: f64,
    /// 0 is mono, 1 the Amiga's hard left and right.
    pub width: f32,
    /// Reverb in `Enhanced`; 1 is the usual amount.
    pub room: f32,
    /// How far apart in depth `Enhanced` places the voices, 0..=1.
    pub depth: f32,
    /// What `Enhanced` sends the voices through, and how hard it is driven, 0..=1.
    pub stage: Stage,
    pub warmth: f32,
    /// Deeper bass in `Enhanced`, 0..=1.
    pub bass: f32,
    /// How much of an instrument's body rings along in `Enhanced`, 0..=1.
    pub body: f32,
    /// How loud strings that nobody plays ring along in `Enhanced`, 0..=1, and their notes in Hz; see `analyse`.
    pub strings: f32,
    pub tuned: [f32; STRINGS],
    /// Lift of the beginning of each note in `Enhanced`, 0..=1.
    pub punch: f32,
    /// Long notes that stand still slowly change their colour in `Enhanced`.
    pub movement: bool,
    /// Notes that are repeated exactly get a slightly different colour each time in `Enhanced`.
    pub variation: bool,
    /// Each voice has the first echoes that belong to its place in the room, in `Enhanced`.
    pub placed: bool,
    /// Each instrument has its own place in the room in `Enhanced`, whichever voice plays it; see `analyse`. Nobody has
    /// one at first.
    pub chairs: Chairs,
    /// Echoes that the composer wrote note by note stand further back in `Enhanced`; see `analyse`.
    pub written: Written,
    /// Drums die away by themselves in `Enhanced` when something else takes their voice.
    pub ringing: bool,
    /// Who is a drum though it has a pitch, as `analyse` found. Those ring on too.
    pub struck: Struck,
    /// Samples that click where their loops are joined are mended in `Enhanced`.
    pub clean_loops: bool,
    /// Whether long loops that stutter where they are joined go on without beginning again in `Enhanced`.
    pub flowing_loops: bool,
    /// Whether hiss that goes round in the loops of samples is turned down in `Enhanced`. Not unless it is asked for, since breath goes with it.
    pub less_hiss: bool,
    /// Whether notes that the Amiga could only play nearly right are right in `Enhanced`.
    pub true_tuning: bool,
    /// Whether hiss in the loops of samples stays as strong as it is in `Enhanced`, but does not come round with them.
    pub fresh_hiss: bool,
    /// Whether hits that were cut short go on dying away in `Enhanced`.
    pub full_tails: bool,
    /// Whether tops that were cut off flat when a sample was recorded are mended in `Enhanced`, where the sample proves that it works.
    pub full_peaks: bool,
    /// Whether a synthesizer plays the sounds that it can in `Enhanced`, instead of their samples.
    pub rebuilt: bool,
    /// Whether those that are thin get several voices and more overtones in `Enhanced`.
    pub fuller: bool,
    /// Whether those that have several voices get each of them by itself, in its own place, in `Enhanced`.
    pub voices: bool,
    /// Whether samples in stereo have both sides in `Enhanced`. In `Clean` they always do.
    pub both_sides: bool,
    /// How high and how loud each instrument usually is, as `analyse` found. That synthesizer plays such a note as the
    /// sample has it.
    pub usual: Usual,
    /// Correction of the song's balance in `Enhanced`, in dB from bass to treble; see `analyse`.
    pub tone: [f32; master::BANDS.len()],
    /// What brings a recording to the usual loudness, so that the stage and the rest know how loud it is; see `analyse`.
    pub level: f32,
    /// The frequency where the treble of a recording was cut off, and how many decibels it falls by for each octave
    /// before that; nought if it was not. See `analyse`.
    pub edge: [f32; 2],
    /// Which Amiga `Original` is, and its own width: 1 is the real thing.
    pub amiga: Amiga,
    pub amiga_width: f32,
    /// Places voices around a head instead of between speakers; not in `Original`.
    pub headphones: bool,
    /// Which voices are heard; of a recording, which of the two sides.
    pub heard: Audible,
}

impl Default for Options {
    fn default() -> Self {
        Self { rate: 48_000, quality: Quality::Live, subsong: 0, loops: 0, max_seconds: 3600.0, width: 0.6, room: 1.0, depth: 0.7, stage: Stage::Tape, warmth: 0.5, bass: 0.3, body: 0.3, strings: 0.0, tuned: [0.0; STRINGS], punch: 0.4, movement: true, variation: true, placed: true, chairs: Chairs::default(), written: Written::default(), ringing: true, struck: Struck::default(), clean_loops: true, flowing_loops: false, less_hiss: false, fresh_hiss: false, true_tuning: false, full_tails: false, full_peaks: false, rebuilt: false, fuller: false, voices: false, both_sides: true, usual: Usual::default(), tone: [0.0; 5], level: 1.0, edge: [0.0; 2], amiga: Amiga::A1200, amiga_width: 1.0, headphones: false, heard: Audible::ALL }
    }
}

/// Seconds a looping song plays on while it fades out.
const FADE: f64 = 5.0;
/// Room for the reverb to die away.
const TAIL: f64 = 2.5;

/// Brings every mode to the same loudness, so that only the sound differs. Measured with tools/src/bin/level.rs.
fn makeup(mode: Mode, o: &Options) -> f32 {
    let db = match (mode, o.headphones) {
        // Voices on one side are louder than voices in the middle.
        (Mode::Original, _) => 10.0 * ((1.0 + 0.6 * 0.6) / (1.0 + o.amiga_width * o.amiga_width)).log10(),
        (Mode::Clean, false) => 0.0,
        (Mode::Clean, true) => 1.0,
        (Mode::Enhanced, on) => {
            // Measured one knob at a time with tools/src/bin/presets.rs, so that presets differ in sound alone.
            let stage = match o.stage {
                Stage::Off => -0.5,
                Stage::Tape => 0.4 * o.warmth - 0.3,
                Stage::Triode => 0.5 * o.warmth - 0.5,
                // The pair of valves holds loud notes back.
                Stage::PushPull => o.warmth * (4.0 - 3.0 * o.warmth) - 0.5,
                Stage::Transformer => -0.3 * o.warmth - 0.5,
            };
            let knobs = 0.5 * (o.width - 0.6) + 0.7 * (o.depth - 0.7) - 0.7 * (o.bass - 0.3) - 0.4 * (o.body - 0.3) - 0.8 * o.strings - 1.3 * (o.punch - 0.4);
            stage + knobs + if on { 0.3 } else { 0.8 }
        }
    };
    10f32.powf(db / 20.0)
}

/// The same for finished recordings. Measured one knob at a time with tools/src/bin/level_recorded.rs.
fn makeup_recorded(mode: Mode, o: &Options) -> f32 {
    let head = if o.headphones && mode != Mode::Original { 1.0 } else { 0.0 };
    if mode != Mode::Enhanced {
        return 10f32.powf(head / 20.0);
    }
    let w = o.warmth;
    let stage = match o.stage {
        Stage::Off => 0.0,
        Stage::Tape => w * (1.3 + 0.6 * w),
        Stage::Triode => 0.1 * w,
        Stage::PushPull => w * (5.0 * w - 1.85),
        Stage::Transformer => 0.0,
    };
    let louder = stage + 0.36 * (o.bass - 0.3) + (o.punch - 0.4) + 0.9 * (o.width - 0.6);
    10f32.powf((head - louder) / 20.0)
}

/// Keeps all voices at full volume below full scale.
fn voice_gain(voices: usize) -> f32 {
    if voices > 4 { 0.2 } else { 0.3 }
}

fn mix(voices: impl Iterator<Item = f32>, sides: &[f32], width: f32) -> [f32; 2] {
    let mut out = [0.0; 2];
    for (v, side) in voices.zip(sides) {
        out[0] += v * (1.0 - side * width);
        out[1] += v * (1.0 + side * width);
    }
    out.map(|s| s * voice_gain(sides.len()))
}

struct Original {
    voices: Vec<Paula>,
    /// In place of `voices` when the replayer runs the sound chip itself.
    exact: Vec<Exact>,
    /// In place of `voices` when the Amiga had to mix them itself.
    mixed: Vec<Stream>,
    sides: &'static [f32],
    width: f32,
    makeup: f32,
    circuit: Circuit,
    /// What the filter does until the song says otherwise.
    filter: bool,
    heard: Audible,
}

impl Original {
    fn new(song: &Song, grade: &Grade, o: &Options, front: &dyn Front) -> Self {
        let (sides, rate, mixer) = (&song.sides(o.subsong)[..song.channels(o.subsong)], f64::from(o.rate), front.mixer());
        // Then everything comes from the middle, however wide.
        let atari = song.atari();
        let width = if atari { 0.0 } else { o.amiga_width };
        Self {
            voices: sides.iter().map(|_| Paula::new(rate, grade)).collect(),
            exact: if front.exact() { sides.iter().map(|_| Exact::new(rate, grade, front.clock())).collect() } else { Vec::new() },
            mixed: mixer.map_or_else(Vec::new, |period| sides.iter().map(|_| Stream::new(rate, grade, period)).collect()),
            sides,
            width,
            makeup: makeup(Mode::Original, &Options { amiga_width: width, ..*o }),
            circuit: if atari { Circuit::bare(rate) } else { Circuit::new(o.amiga, rate) },
            // The 8-voice player of Art of Noise switches it on, the others leave it alone.
            filter: matches!(song, Song::Aon(s) if s.channels > 4),
            heard: o.heard,
        }
    }

    /// Every voice on its own. The tick begins `start` samples into them.
    fn voices(&mut self, front: Option<&mut dyn Front>, start: f64, n: usize) -> Vec<Vec<f32>> {
        if !self.exact.is_empty() {
            let levels = front.map_or_else(|| vec![vec![(0, 0.0)]; self.exact.len()], |f| f.levels());
            return self.exact.iter_mut().zip(levels).map(|(e, levels)| {
                let mut out = vec![0.0; n];
                e.tick(&levels, start, n, |i, s| out[i] = s);
                out
            }).collect();
        }
        if !self.mixed.is_empty() {
            self.feed(front);
            return self.mixed.iter_mut().map(|s| {
                let mut out = vec![0.0; n];
                s.run(n, true, |i, v| out[i] = v);
                out
            }).collect();
        }
        let regs = front.map_or_else(Vec::new, |f| f.regs());
        self.voices.iter_mut().enumerate().map(|(c, p)| {
            let mut out = vec![0.0; n];
            let idle = Regs { period: p.period, volume: 0.0, action: front::Action::Keep, late: [0.0; 3] };
            p.tick(regs.get(c).unwrap_or(&idle), n, |i, s| out[i] = s);
            out
        }).collect()
    }

    fn feed(&mut self, front: Option<&mut dyn Front>) {
        match front {
            Some(f) => self.mixed.iter_mut().zip(f.mixed()).for_each(|(s, v)| s.feed(&v)),
            None => self.mixed.iter_mut().for_each(Stream::stop),
        }
    }

    /// The tick passes unheard.
    fn skip(&mut self, front: &mut dyn Front, n: usize) {
        if !self.exact.is_empty() {
            // The replayer keeps its place, and tells the level again when somebody listens.
            front.levels();
        } else if self.mixed.is_empty() {
            self.voices.iter_mut().zip(front.regs()).for_each(|(p, r)| p.skip(&r, n));
        } else {
            self.feed(Some(front));
            self.mixed.iter_mut().for_each(|s| s.run(n, false, |_, _| {}));
        }
    }

    fn tick(&mut self, front: Option<&mut dyn Front>, start: f64, n: usize, out: &mut Vec<[f32; 2]>, scopes: &mut [Vec<f32>]) {
        if let Some(f) = &front {
            self.circuit.led.on = f.filter().unwrap_or(self.filter);
        }
        let voices = self.voices(front, start, n);
        let from = out.len();
        out.extend((0..n).map(|i| mix(voices.iter().enumerate().map(|(c, v)| if self.heard.has(c) { v[i] } else { 0.0 }), self.sides, self.width).map(|s| s * self.makeup)));
        self.circuit.run(&mut out[from..]);
        for (scope, v) in scopes.iter_mut().zip(&voices) {
            scope.extend_from_slice(v);
        }
    }
}

/// What a tracker mixes, at its own rate.
struct Tracked {
    sound: Finished,
    synth: Option<Synth>,
}

/// The sound of a synthesizer that plays beside it.
struct Synth {
    sound: Finished,
    /// The card lets nothing through that stands still.
    blocked: HighPass,
    /// Where the next of its frames is, in frames from the beginning of the next tick.
    at: f64,
    per_frame: f64,
}

impl Synth {
    fn new(clock: f64, rate: f64, taps: usize, care: Care) -> Self {
        // Both have to come equally late.
        let taps = (((taps / 2 + 1) as f64 * opl::RATE / clock).round() as usize - 1) * 2;
        Self { sound: Finished::beside(opl::RATE, rate, taps, care, 1.0), blocked: HighPass::new(rate), at: 0.0, per_frame: rate / opl::RATE }
    }

    fn add(&mut self, frames: &[i16], out: &mut [[f32; 2]]) {
        let frames: Vec<_> = frames.iter().map(|&v| [v; 2]).collect();
        let blocked = &mut self.blocked;
        self.sound.run(&frames, self.at, out.len(), |i, [v, _]| {
            let v = blocked.next(v);
            out[i] = out[i].map(|s| s * BESIDE_SYNTH + v);
        });
        self.pass(frames.len(), out.len());
    }

    fn pass(&mut self, frames: usize, n: usize) {
        self.at += frames as f64 * self.per_frame - n as f64;
    }
}

impl Tracked {
    fn new(front: &dyn Front, grade: &Grade, o: &Options) -> Self {
        let (clock, rate, taps) = (front.clock(), f64::from(o.rate), (grade.curve_taps * 4).min(1024));
        Self { sound: Finished::new(clock, rate, taps, grade.care, o.amiga_width), synth: front.synth().map(|_| Synth::new(clock, rate, taps, grade.care)) }
    }

    /// Goes on by a tick without a sound. Both keep their places in time.
    fn skip(&mut self, front: &dyn Front, n: usize) {
        if let Some(s) = &mut self.synth {
            s.pass(front.synth().unwrap_or_default().len(), n);
        }
    }

    fn tick(&mut self, front: Option<&mut dyn Front>, start: f64, n: usize, out: &mut Vec<[f32; 2]>, scopes: &mut [Vec<f32>]) {
        let (frames, alone) = front.as_ref().and_then(|f| f.finished()).unwrap_or_default();
        let from = out.len();
        self.sound.run(frames, start, n, |_, f| out.push(f));
        if let Some(s) = &mut self.synth {
            s.add(front.as_ref().and_then(|f| f.synth()).unwrap_or_default(), &mut out[from..]);
        }
        for (i, scope) in scopes.iter_mut().enumerate() {
            let v = alone.get(i).map_or(&[][..], |v| v);
            // Good enough to look at.
            scope.extend((0..n).map(|i| v.get(i * v.len() / n).copied().unwrap_or(0.0)));
        }
    }
}

enum Engine<'a> {
    Original(Original),
    Tracked(Tracked),
    Modern(Box<Modern>),
    Recording(Box<Recording<'a>>),
}

/// One tick of finished sound.
#[derive(Default)]
pub struct Block {
    pub frames: Vec<[f32; 2]>,
    /// Each voice alone, before panning and effects.
    pub voices: Vec<Vec<f32>>,
    /// Those that a synthesizer plays in place of a sample.
    pub synths: Audible,
    pub place: Place,
    /// Whether the filter that the Amiga has beside its lamp was on.
    pub filter: bool,
}

/// Plays a song block by block; fast enough to feed a sound card directly.
pub struct Player<'a> {
    song: &'a Song,
    options: Options,
    front: Box<dyn Front + 'a>,
    engine: Engine<'a>,
    /// For the modes without a whole `Circuit`: a song that asks for the filter gets it.
    led: Led,
    clocks: u64,
    made: usize,
    fade_from: Option<usize>,
    done: bool,
}

/// The player of a song by itself, if it is one that runs the sound chip.
pub fn on_chip(song: &Song, subsong: usize) -> Option<Box<dyn crate::chips::amiga::Replay>> {
    match song {
        Song::Tfmx(s) if !song.atari() => Some(Box::new(crate::formats::tfmx::Replayer::new(s, subsong))),
        Song::Pt(s) => Some(crate::formats::pt::replay(s.clone())),
        _ => None,
    }
}

fn front<'a>(song: &'a Song, mode: Mode, grade: &Grade, subsong: usize, loops: u32) -> Box<dyn Front + 'a> {
    match song {
        Song::Audio(s) => Box::new(recording::Clock::new(s, loops)),
        Song::Ahx(s) => Box::new(ahx_front::AhxFront::new(s, subsong, mode, grade)),
        Song::Aon(s) => Box::new(aon_front::AonFront::new(s, mode, grade)),
        Song::Ml(s) => Box::new(ml_front::MlFront::new(s, subsong, mode, grade)),
        Song::Fc(s) => Box::new(fc_front::FcFront::new(s, mode, grade)),
        Song::Tfmx(s) if song.atari() => Box::new(ym_front::YmFront::new(s, subsong, mode, grade)),
        Song::Tfmx(s) => Box::new(chip_front::ChipFront::tfmx(s, subsong, mode, grade)),
        Song::Pt(s) => Box::new(chip_front::ChipFront::pt(s, mode, grade)),
        Song::Xm(s) => Box::new(tracker_front::TrackerFront::new(Box::new(crate::formats::xm::Replayer::new(s.clone())), s.clone(), s.ready.clone(), mode, grade)),
        Song::S3m(s) => Box::new(tracker_front::TrackerFront::new(Box::new(if mode == Mode::Original { crate::formats::s3m::Replayer::new(s.clone()) } else { crate::formats::s3m::Replayer::free(s.clone()) }), s.clone(), s.ready.clone(), mode, grade)),
        Song::It(s) => Box::new(tracker_front::TrackerFront::new(Box::new(crate::formats::it::Replayer::new(s.clone())), s.clone(), s.ready.clone(), mode, grade)),
    }
}

impl<'a> Player<'a> {
    pub fn new(song: &'a Song, mode: Mode, o: &Options) -> Self {
        let grade = Grade { more: restore::More { flow: o.flowing_loops, calm: o.less_hiss, fresh: o.fresh_hiss, tail: o.full_tails, peaks: o.full_peaks, rebuilt: o.rebuilt }, both: mode == Mode::Clean || o.both_sides, ..o.quality.grade(o.rate) };
        let mut front = front(song, mode, &grade, o.subsong, o.loops);
        front.clean_loops(mode == Mode::Enhanced && o.clean_loops);
        front.true_tuning(mode == Mode::Enhanced && o.true_tuning);
        front.hear(o.heard);
        let engine = match mode {
            _ if let Song::Audio(s) = song => Engine::Recording(Box::new(Recording::new(s, mode, &grade, o))),
            Mode::Original if front.finished().is_some() => Engine::Tracked(Tracked::new(&*front, &grade, o)),
            Mode::Original => Engine::Original(Original::new(song, &grade, o, &*front)),
            _ => Engine::Modern(Box::new(Modern::new(mode, &grade, o, song.sides(o.subsong), song.level()))),
        };
        Self { song, options: *o, front, engine, led: Led::new(f64::from(o.rate)), clocks: 0, made: 0, fade_from: None, done: false }
    }

    /// Skips ahead without making sound.
    pub fn seek(&mut self, seconds: f64) {
        self.front.hurry(true);
        while self.made as f64 / f64::from(self.options.rate) < seconds {
            let Some(clocks) = self.front.advance() else { break };
            self.clocks += clocks;
            let n = self.until() - self.made;
            match &mut self.engine {
                Engine::Original(o) => o.skip(&mut *self.front, n),
                Engine::Tracked(t) => t.skip(&*self.front, n),
                Engine::Modern(m) => {
                    m.place = self.front.place();
                    m.skip(self.front.notes(), n);
                }
                // It goes wherever it is asked to.
                Engine::Recording(_) => {}
            }
            self.made += n;
            if self.fade_from.is_none() && self.over() {
                self.fade_from = Some(self.made);
            }
        }
        self.front.hurry(false);
        if let Engine::Modern(m) = &mut self.engine {
            m.arrive();
        }
    }

    /// It has been round as often as it should, or played for as long as it may.
    fn over(&self) -> bool {
        self.front.loops() > self.options.loops || self.made as f64 >= self.options.max_seconds * f64::from(self.options.rate)
    }

    fn until(&self) -> usize {
        (self.clocks as f64 * f64::from(self.options.rate) / self.front.clock()) as usize
    }

    /// Makes the frames that come next softer, if the end is being faded.
    fn fade(&self, frames: &mut [[f32; 2]]) {
        let Some(from) = self.fade_from else { return };
        let len = FADE * f64::from(self.options.rate);
        for (i, f) in frames.iter_mut().enumerate() {
            let g = (1.0 - (self.made + i - from) as f64 / len).max(0.0).powi(2) as f32;
            *f = f.map(|s| s * g);
        }
    }

    /// Replaces `out` with the next tick; false once the song is over.
    pub fn next_block(&mut self, out: &mut Block) -> bool {
        out.frames.clear();
        out.voices.resize(self.song.channels(self.options.subsong), Vec::new());
        out.voices.iter_mut().for_each(Vec::clear);
        out.synths = Audible::NONE;
        if self.done {
            return false;
        }
        let rate = f64::from(self.options.rate);
        let Some(clocks) = self.front.advance() else {
            // A song that ends by itself gets to ring out.
            self.done = true;
            let n = (TAIL * rate) as usize;
            // Untouched, a recording ends where it ends.
            if matches!(&self.engine, Engine::Recording(r) if !r.rings()) {
                return false;
            }
            match &mut self.engine {
                Engine::Original(o) => o.tick(None, 0.0, n, &mut out.frames, &mut out.voices),
                Engine::Tracked(t) => t.tick(None, 0.0, n, &mut out.frames, &mut out.voices),
                Engine::Modern(m) => {
                    m.tick(Vec::new(), n, &mut out.frames, &mut out.voices);
                    self.led.run(&mut out.frames);
                }
                Engine::Recording(r) => r.tick(self.made as u64, n, &mut out.frames, &mut out.voices),
            }
            self.fade(&mut out.frames);
            return true;
        };
        let start = self.clocks as f64 * rate / self.front.clock() - self.made as f64;
        self.clocks += clocks;
        let until = self.until();
        let n = until - self.made;
        match &mut self.engine {
            Engine::Original(o) => o.tick(Some(&mut *self.front), start, n, &mut out.frames, &mut out.voices),
            Engine::Tracked(t) => t.tick(Some(&mut *self.front), start, n, &mut out.frames, &mut out.voices),
            Engine::Modern(m) => {
                self.led.on = self.front.filter() == Some(true);
                m.place = self.front.place();
                m.tick(self.front.notes(), n, &mut out.frames, &mut out.voices);
                out.synths = m.synths;
                self.led.run(&mut out.frames);
            }
            Engine::Recording(r) => r.tick(self.made as u64, n, &mut out.frames, &mut out.voices),
        }
        out.place = self.front.place();
        out.filter = match &self.engine {
            Engine::Original(o) => o.circuit.led.on,
            Engine::Modern(_) => self.led.on,
            _ => false,
        };
        if let Some(from) = self.fade_from {
            self.fade(&mut out.frames);
            self.done = (until - from) as f64 >= FADE * rate;
        }
        self.made = until;
        if self.fade_from.is_none() && self.over() {
            self.fade_from = Some(until);
        }
        true
    }

    /// Frames made so far, counted from the start of the song.
    pub fn frame(&self) -> usize {
        self.made
    }

    /// Seconds played so far.
    pub fn time(&self) -> f64 {
        self.made as f64 / f64::from(self.options.rate)
    }
}

pub fn render(song: &Song, mode: Mode, o: &Options) -> Vec<[f32; 2]> {
    let mut player = Player::new(song, mode, o);
    let (mut all, mut block) = (Vec::new(), Block::default());
    while player.next_block(&mut block) {
        all.extend_from_slice(&block.frames);
    }
    all
}

/// What a render is multiplied by before it goes into a file: about -1 dBFS at the highest. A recording that is to
/// stay as it is does so, unless that would clip.
pub fn file_gain(song: &Song, mode: Mode, x: &[[f32; 2]]) -> f32 {
    if song.recorded() && mode == Mode::Original {
        1.0 / x.iter().flatten().fold(1.0f32, |m, s| m.max(s.abs()))
    } else {
        0.89 / master::true_peak(x).max(1e-9)
    }
}

/// Loudness that live playing aims for, in LUFS.
const LIVE_LOUDNESS: f64 = -15.0;

/// What a whole song is like, found by playing it through in `Original`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Analysis {
    /// Gain that brings it to the usual loudness; the same one serves every mode.
    pub gain: f32,
    /// For `Options::level`: the same, but in a recording never so high that its loud moments are crushed.
    pub level: f32,
    /// For `Options::edge`.
    pub edge: [f32; 2],
    /// For `Options::tone`.
    pub tone: [f32; master::BANDS.len()],
    /// For `Options::tuned`.
    pub tuned: [f32; STRINGS],
    /// For `Options::chairs`.
    pub chairs: Chairs,
    /// For `Options::written`.
    pub written: Written,
    /// For `Options::struck`.
    pub struck: Struck,
    /// For `Options::usual`.
    pub usual: Usual,
    /// What it is made of.
    pub sounds: Sounds,
    /// Which of its voices ever play anything.
    pub used: Audible,
    /// Where its parts begin.
    pub sections: Sections,
}

/// How much of a song is listened to for that, and in how many parts at the same time.
const HEARD: f64 = 90.0;
const PARTS: usize = 8;

pub fn analyse(song: &Song, subsong: usize) -> Analysis {
    measure(song, subsong).1
}

/// How long a song is, at most half an hour, and what it is like.
pub fn measure(song: &Song, subsong: usize) -> (f64, Analysis) {
    const RATE: u32 = 44_100;
    let seconds = length(song, subsong, 1800.0);
    let part = seconds.min(HEARD) / PARTS as f64;
    // Many songs begin softly, so the parts are taken from all of it.
    let apart = seconds / PARTS as f64;
    let one = &|n: usize| {
        let mut player = Player::new(song, Mode::Original, &Options { rate: RATE, subsong, max_seconds: f64::MAX, ..Options::default() });
        player.seek(apart * n as f64);
        let (mut all, mut block, mut used) = (Vec::new(), Block::default(), Audible::only(|_| false));
        let end = ((apart * n as f64 + part) * f64::from(RATE)) as usize;
        while player.frame() < end && player.next_block(&mut block) {
            all.extend_from_slice(&block.frames);
            used = (0..block.voices.len()).filter(|v| block.voices[*v].iter().any(|s| *s != 0.0)).fold(used, Audible::with);
        }
        (all, used)
    };
    let ((parts, played), notes): ((Vec<Vec<[f32; 2]>>, Vec<Audible>), _) = std::thread::scope(|s| {
        // Somebody waits for this to hear the song, so its notes are gone through at the same time.
        let notes = (!song.recorded()).then(|| s.spawn(|| listen(song, subsong, seconds.min(600.0))));
        let parts: Vec<_> = (0..PARTS).map(|n| s.spawn(move || one(n))).collect();
        let parts = parts.into_iter().map(|p| p.join().unwrap_or_else(|e| std::panic::resume_unwind(e))).unzip();
        (parts, notes.map_or_else(Analysis::default, |n| n.join().unwrap_or_else(|e| std::panic::resume_unwind(e))))
    });
    let x = parts.concat();
    let rate = f64::from(RATE);
    let (loud, tone) = std::thread::scope(|s| {
        let loud = s.spawn(|| Meter::of_all(parts.iter().map(|p| {
            let mut m = Meter::new(rate);
            m.hear(p);
            m
        })).unwrap_or(LIVE_LOUDNESS));
        let tone = master::correction(&x, rate);
        (loud.join().unwrap_or(LIVE_LOUDNESS), tone)
    });
    let mut gain = 10f64.powf((LIVE_LOUDNESS - loud).clamp(-12.0, 12.0) / 20.0) as f32;
    let mut level = gain;
    if song.recorded() {
        // A recording that is soft but has loud moments is meant to be so. Those must not be held down.
        let peak = x.iter().flatten().fold(1e-3f32, |m, s| m.max(s.abs()));
        level = level.min(0.5 / peak);
        if gain > 1.0 {
            gain = gain.min(0.9 / peak).max(1.0);
        }
    }
    // Of a longer one nobody knows what is still to come.
    let used = if seconds > 600.0 { Audible::ALL } else { played.into_iter().fold(notes.used, Audible::or) };
    let sounds = if song.recorded() { sounds::sounds(song, subsong, 0.0) } else { notes.sounds };
    let edge = match song {
        Song::Audio(s) => crown::edge(&parts, rate).filter(|e| crown::made_by_machine(e[0], s.rate as f32)).unwrap_or_default(),
        _ => [0.0; 2],
    };
    (seconds, Analysis { gain, level, edge, tone, sounds, used, ..notes })
}

/// Goes through the notes of a song: which strings suit it, where its instruments should sit, which notes are
/// echoes, who is a drum, and how fast its samples are played.
fn listen(song: &Song, subsong: usize, seconds: f64) -> Analysis {
    let mut front = front(song, Mode::Clean, &Quality::Live.grade(48_000).for_notes(), subsong, 0);
    let (mut tuner, mut usher, mut reader) = (strings::Tuner::default(), chairs::Usher::default(), written::Reader::default());
    let (mut counter, mut usual, mut sounds) = (struck::Counter::default(), instead::Counter::default(), sounds::Counter::default());
    let (mut clocks, sides) = (0, song.sides(subsong));
    let (mut used, mut sections) = (Audible::only(|_| false), sections::Counter::default());
    front.hurry(true);
    while (clocks as f64) < seconds * front.clock() && front.loops() == 0 {
        let Some(c) = front.advance() else { break };
        clocks += c;
        let (long, notes) = (c as f64 / front.clock(), front.notes());
        used = notes.iter().enumerate().filter_map(|(v, n)| Some((v, n.as_ref().filter(|n| n.gain > 0.0)?))).fold(used, |all, (v, n)| all.with(n.seat.map_or(v, |s| s.channel)));
        tuner.hear(&notes, long);
        usher.hear(&notes, long, sides, &modern::DEPTHS);
        reader.hear(&notes, front.place());
        counter.hear(&notes);
        usual.hear(&notes, front.finer());
        sections.hear(&notes, front.place(), long);
        sounds.hear(&notes, &*front, song.atari(), long);
    }
    Analysis { tuned: tuner.tune(), chairs: usher.seat(), written: reader.read(), struck: counter.read(), usual: usual.read(), sounds: sounds.read(), used, sections: sections.read(), ..Analysis::default() }
}

/// Seconds until the song is over or starts again, at most `most` for one that might never. A recording knows.
pub fn length(song: &Song, subsong: usize, most: f64) -> f64 {
    if let Song::Audio(s) = song {
        return s.seconds();
    }
    let mut front = front(song, Mode::Original, &Quality::Live.grade(48_000), subsong, 0);
    let mut clocks = 0;
    front.hurry(true);
    while front.loops() == 0 && (clocks as f64) < most * front.clock() {
        let Some(c) = front.advance() else { break };
        clocks += c;
    }
    clocks as f64 / front.clock()
}

/// The voices of the `Original` engine on their own, for measuring.
pub fn original_voices(song: &Song, rate: f64, seconds: f64, start_at: &[usize]) -> Vec<Vec<f32>> {
    let grade = Quality::Live.grade(rate as u32);
    let mut front = front(song, Mode::Original, &grade, 0, 0);
    let mut o = Original::new(song, &grade, &Options { rate: rate as u32, ..Options::default() }, &*front);
    for (p, at) in o.voices.iter_mut().zip(start_at) {
        p.start_at(*at);
    }
    let mut out = vec![Vec::new(); song.channels(0)];
    let mut clocks = 0;
    while out[0].len() < (seconds * rate) as usize {
        let Some(c) = front.advance() else { break };
        let start = clocks as f64 * rate / front.clock() - out[0].len() as f64;
        clocks += c;
        let n = (clocks as f64 * rate / front.clock()) as usize - out[0].len();
        for (out, v) in out.iter_mut().zip(o.voices(Some(&mut *front), start, n)) {
            out.extend(v);
        }
    }
    out
}

/// One voice holding one AHX note, left channel, after it has settled. For measuring.
pub fn steady_tone(wave: ahx::WaveSel, period: u16, mode: Mode, o: &Options, n: usize) -> Vec<f32> {
    use front::{Action, Note, Sound, Stretch};
    let rate = o.rate;
    let grade = o.quality.grade(rate);
    let mut out = Vec::new();
    let settle = rate as usize;
    if mode == Mode::Original {
        let mut p = Paula::new(f64::from(rate), &grade);
        let mut bytes = [0i8; ahx::waves::VOICE_LEN];
        ahx::waves::Waves::new().fill(&wave, &mut bytes);
        let data = bytes.iter().map(|&b| f32::from(b) / 128.0).collect();
        let regs = Regs { period, volume: 1.0, action: Action::Swap(Stretch { data, start: 0, len: bytes.len() }), late: [0.0; 3] };
        let mut x = vec![0.0; settle + n];
        p.tick(&regs, settle + n, |i, s| x[i] = s);
        return x[settle..].to_vec();
    }
    const SIDES: &[f32] = &[-1.0, 1.0, 1.0, -1.0];
    let mut m = Modern::new(mode, &grade, o, SIDES, None).plain();
    let hz = ahx_front::frequency(&wave, f64::from(period));
    let table = ahx_front::table(&mut cycle::Cycles::new(grade.top_hz, grade.tables_per_octave), &wave, hz);
    let note = Note { heard: hz as f32, tone: 0.0, gain: 1.0, start: false, sound: Sound::Cycle { hz, from: table.clone(), to: table, span: [1.0; 2] }, seat: None, who: 0, struck: false };
    for len in [settle, settle, n] {
        m.tick(vec![Some(note.clone())], len, &mut out, &mut []);
    }
    out[out.len() - n..].iter().map(|f| f[0]).collect()
}

#[cfg(test)]
mod tests {
    /// Notes of the Amiga move by a few cents where it is asked for, in all formats that have them, and nowhere else.
    #[test]
    fn true_tuning_moves_the_notes_of_the_amiga() {
        let pitches = |song: &Song, on: bool| {
            let mut front = front(song, Mode::Enhanced, &Quality::Live.grade(48_000).for_notes(), 0, 0);
            front.true_tuning(on);
            (0..300).map_while(|_| front.advance()).for_each(drop);
            (0..200).filter_map(|_| front.advance().map(|_| front.notes())).flatten().flatten().map(|n| match n.sound {
                front::Sound::Cycle { hz, .. } => hz,
                front::Sound::Pcm { speed, .. } => speed,
                _ => 1.0,
            }).collect::<Vec<f64>>()
        };
        for (name, moves) in [("demo.ahx", true), ("demo4.aon", true), ("demo.mod", true), ("demo.fc", true), ("demo.tfx", true), ("star.mod", true), ("demo4.ml", false), ("atari.tfx", false), ("demo.xm", false), ("demo.it", false), ("demo.s3m", false)] {
            let song = Song::open(format!("testdata/{name}").as_ref()).map_err(|e| format!("{name}: {e}")).unwrap();
            let (was, is) = (pitches(&song, false), pitches(&song, true));
            assert!(!was.is_empty() && was.len() == is.len(), "{name}");
            let most = was.iter().zip(&is).map(|(a, b)| (1200.0 * (a / b).log2()).abs()).fold(0.0, f64::max);
            assert!(if moves { most > 1.0 && most < 10.0 } else { most == 0.0 }, "{name}: {most}");
        }
    }

    /// Measuring in parts at the same time gives what listening from one end to the other gives.
    #[test]
    fn a_song_is_measured_in_parts() {
        for name in ["demo.ahx", "demo8.aon", "demo8.ml", "demo.it", "demo.xm"] {
            let song = Song::load(&std::fs::read(format!("{}/testdata/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()).map_err(|e| e.to_string()).unwrap();
            let (seconds, a) = measure(&song, 0);
            // Longer than what is heard, for the end of a render fades out.
            let mut whole = render(&song, Mode::Original, &Options { rate: 44_100, max_seconds: seconds + 10.0, ..Options::default() });
            whole.truncate((seconds.min(HEARD) * 44_100.0) as usize);
            let loud = LIVE_LOUDNESS - 20.0 * f64::from(a.gain).log10();
            assert!((loud - dsp::loudness(&whole, 44_100.0)).abs() < 0.1, "{name}: {loud} {}", dsp::loudness(&whole, 44_100.0));
            for (a, b) in a.tone.iter().zip(master::correction(&whole, 44_100.0)) {
                assert!((a - b).abs() < 0.1, "{name}: {a} {b}");
            }
        }
    }

    use super::*;

    /// What lands where no overtone belongs, against all of it, in dB.
    fn stray(x: &[f32], hz: f64) -> f64 {
        const WINDOW: [f64; 7] = [0.271_051_400_693_42, -0.433_297_939_234_48, 0.218_122_999_543_11, -0.065_925_446_388_03, 0.010_811_742_098_37, -0.000_776_584_825_22, 0.000_013_887_217_35];
        let turn = std::f64::consts::TAU / x.len() as f64;
        let x: Vec<f64> = x.iter().enumerate().map(|(i, v)| f64::from(*v) * WINDOW.iter().enumerate().map(|(k, a)| a * (turn * (k * i) as f64).cos()).sum::<f64>()).collect();
        let bin = 48_000.0 / x.len() as f64;
        let (mut all, mut off) = (0.0, 0.0);
        for (k, (re, im)) in dsp::spectrum(&x).into_iter().enumerate().take((20_000.0 / bin) as usize).skip(12) {
            let (p, f) = (re * re + im * im, k as f64 * bin);
            all += p;
            if (f - (f / hz).round() * hz).abs() > 9.0 * bin {
                off += p;
            }
        }
        10.0 * (off / all).log10()
    }

    /// Each quality has to be worth its time.
    #[test]
    fn maximum_is_cleaner_than_best() {
        for (wavelength, period, most) in [(3, 135, [-140.0, -135.0, -115.0]), (5, 226, [-140.0, -135.0, -110.0])] {
            let wave = ahx::WaveSel { shape: ahx::Shape::Sawtooth, wavelength, filter: 32, duty: 0, noise_at: 0 };
            let hz = PAULA_HZ / f64::from(period) / f64::from(4u32 << wavelength);
            for (mode, most) in Mode::ALL.into_iter().zip(most) {
                let [best, utmost] = [Quality::Best, Quality::Utmost].map(|quality| stray(&steady_tone(wave, period, mode, &Options { quality, ..Options::default() }, 1 << 15), hz));
                println!("{} {hz:.0} Hz: best {best:.1} dB, maximum {utmost:.1} dB", mode.name());
                assert!(utmost < most && utmost < best, "{mode:?} {hz}: {best} {utmost}");
            }
        }
    }

    /// And it is the same sound.
    #[test]
    fn every_song_is_the_same_in_every_quality() {
        const NAMES: [&str; 14] = ["demo.ahx", "demo4.aon", "demo8.ml", "demo.fc", "demo.tfx", "seven.tfx", "atari.tfx", "demo.mod", "star.mod", "demo.xm", "demo.s3m", "fm.s3m", "demo.it", "tone.mp3"];
        for name in NAMES {
            let song = Song::open(format!("{}/testdata/{name}", env!("CARGO_MANIFEST_DIR")).as_ref()).map_err(|e| e.to_string()).unwrap();
            for mode in Mode::ALL {
                let [live, best, utmost] = [Quality::Live, Quality::Best, Quality::Utmost].map(|quality| {
                    let mut p = Player::new(&song, mode, &Options { quality, max_seconds: f64::MAX, ..Options::default() });
                    let (mut all, mut block) = (Vec::new(), Block::default());
                    while all.len() < 60_000 && p.next_block(&mut block) {
                        all.extend_from_slice(&block.frames);
                    }
                    assert!(all.iter().flatten().all(|v| v.is_finite()), "{name} {mode:?} {quality:?}");
                    dsp::loudness(&all, 48_000.0)
                });
                assert!((live - best).abs() < 0.3 && (utmost - best).abs() < 0.1, "{name} {mode:?}: {live} {best} {utmost}");
            }
        }
    }

    /// Clean once lost everything above the top of the samples, and sounded shut in beside Original.
    #[test]
    fn clean_is_no_duller_than_original() {
        const N: usize = 4096;
        for name in ["demo.mod", "demo4.aon", "demo8.ml", "demo.fc", "demo.tfx", "demo.xm", "demo.it"] {
            let song = Song::open(format!("{}/testdata/{name}", env!("CARGO_MANIFEST_DIR")).as_ref()).map_err(|e| e.to_string()).unwrap();
            // How strong the treble is against the rest, in dB, where samples have little or nothing of their own.
            let [original, clean] = [Mode::Original, Mode::Clean].map(|mode| {
                let all = render(&song, mode, &Options { quality: Quality::Live, max_seconds: 12.0, ..Options::default() });
                let (mut low, mut high) = (1e-9, 1e-9);
                for w in all.chunks_exact(N) {
                    let x: Vec<f64> = w.iter().enumerate().map(|(i, f)| f64::from(f[0] + f[1]) * (std::f64::consts::PI * i as f64 / N as f64).sin().powi(2)).collect();
                    for (k, (re, im)) in dsp::spectrum(&x).into_iter().enumerate().take(N / 2) {
                        match k as f64 * 48_000.0 / N as f64 {
                            100.0..2_000.0 => low += re * re + im * im,
                            8_000.0..18_000.0 => high += re * re + im * im,
                            _ => {}
                        }
                    }
                }
                10.0 * (high / low).log10()
            });
            println!("{name}: treble {original:.1} dB in Original, {clean:.1} dB in Clean");
            assert!(clean > original - 5.0, "{name}: {clean} against {original}");
        }
    }

    /// By how many dB each band is stronger in Enhanced than in Clean, both as they come from the program and equally loud.
    fn against_clean(song: &Song, seconds: f64, change: impl Fn(Options) -> Options + Sync) -> [f64; 5] {
        let a = analyse(song, 0);
        let usual = Options { quality: Quality::Live, max_seconds: seconds, ..Options::default() };
        let better = change(Options { tone: a.tone, chairs: a.chairs, written: a.written, struck: a.struck, usual: a.usual, level: a.level, ..usual });
        let [clean, enhanced] = std::thread::scope(|s| {
            [(Mode::Clean, &usual), (Mode::Enhanced, &better)].map(|(mode, o)| s.spawn(move || {
                let all = render(song, mode, o);
                (master::balance(&all, 48_000.0), dsp::loudness(&all, 48_000.0))
            })).map(|h| h.join().unwrap())
        });
        std::array::from_fn(|i| enhanced.0[i] - clean.0[i] - (enhanced.1 - clean.1))
    }

    /// Twice Balance took something away that the composer had put there: first the treble, then the bass. Whatever does it,
    /// no part of a song may lose its strength in Enhanced.
    #[test]
    fn enhanced_takes_nothing_from_any_band() {
        for name in ["demo.mod", "demo.xm", "demo.it", "demo.s3m", "demo.ahx", "demo8.ml"] {
            let song = Song::open(format!("{}/testdata/{name}", env!("CARGO_MANIFEST_DIR")).as_ref()).map_err(|e| e.to_string()).unwrap();
            let off = against_clean(&song, 8.0, |o| o);
            println!("{name}: {off:.1?} dB from bass to treble");
            assert!(off.iter().all(|d| *d > -2.5), "{name}: {off:?}");
        }
    }

    /// Everything in Enhanced that has a switch, alone and all at once, with nothing else on.
    const SWITCHES: [(&str, fn(Options) -> Options); 18] = [
        ("nothing", |o| Options { movement: false, variation: false, placed: false, chairs: Chairs::default(), written: Written::default(), ringing: false, clean_loops: false, flowing_loops: false, less_hiss: false, fresh_hiss: false, true_tuning: false, full_tails: false, full_peaks: false, rebuilt: false, fuller: false, voices: false, both_sides: false, tone: [0.0; 5], room: 0.0, depth: 0.0, bass: 0.0, body: 0.0, punch: 0.0, stage: Stage::Off, ..o }),
        ("movement", |o| Options { movement: true, ..SWITCHES[0].1(o) }),
        ("varied hits", |o| Options { variation: true, ..SWITCHES[0].1(o) }),
        ("early reflections", |o| Options { placed: true, room: 1.0, ..SWITCHES[0].1(o) }),
        ("distant echoes", |o| Options { written: o.written, depth: o.depth, ..SWITCHES[0].1(o) }),
        ("ringing drums", |o| Options { ringing: true, ..SWITCHES[0].1(o) }),
        ("click-free loops", |o| Options { clean_loops: true, ..SWITCHES[0].1(o) }),
        ("flowing loops", |o| Options { flowing_loops: true, ..SWITCHES[0].1(o) }),
        ("less hiss", |o| Options { less_hiss: true, ..SWITCHES[0].1(o) }),
        ("steady hiss", |o| Options { fresh_hiss: true, ..SWITCHES[0].1(o) }),
        ("true tuning", |o| Options { true_tuning: true, ..SWITCHES[0].1(o) }),
        ("full tails", |o| Options { full_tails: true, ..SWITCHES[0].1(o) }),
        ("full peaks", |o| Options { full_peaks: true, ..SWITCHES[0].1(o) }),
        ("rebuilt synths", |o| Options { rebuilt: true, ..SWITCHES[0].1(o) }),
        ("fuller synths", |o| Options { rebuilt: true, fuller: true, ..SWITCHES[0].1(o) }),
        ("stereo synths", |o| Options { rebuilt: true, voices: true, ..SWITCHES[0].1(o) }),
        ("stereo samples", |o| Options { both_sides: true, ..SWITCHES[0].1(o) }),
        ("all", |o| Options { movement: true, variation: true, placed: true, ringing: true, clean_loops: true, flowing_loops: true, less_hiss: true, fresh_hiss: true, true_tuning: true, full_tails: true, full_peaks: true, rebuilt: true, fuller: true, voices: true, both_sides: true, ..o }),
    ];

    /// By how many dB each band is stronger with each of `SWITCHES` than with none of them, as it comes, and not made
    /// equally loud: what is lost everywhere is lost too.
    fn each_switch(song: &Song, seconds: f64, heard: Audible, only: &str) -> Vec<(&'static str, [f64; 5])> {
        let a = analyse(song, 0);
        let o = Options { quality: Quality::Live, max_seconds: seconds, heard, tone: a.tone, chairs: a.chairs, written: a.written, struck: a.struck, usual: a.usual, level: a.level, ..Options::default() };
        let of = |change: fn(Options) -> Options| master::balance(&render(song, Mode::Enhanced, &change(o)), 48_000.0);
        let mut all: Vec<(&str, [f64; 5])> = Vec::new();
        let wanted: Vec<_> = SWITCHES.into_iter().filter(|s| only.is_empty() || s.0 == "nothing" || only.split(',').any(|o| o == s.0)).collect();
        for some in wanted.chunks(4) {
            all.extend(std::thread::scope(|s| some.iter().map(|(name, change)| s.spawn(move || (*name, of(*change)))).collect::<Vec<_>>().into_iter().map(|h| h.join().unwrap()).collect::<Vec<_>>()));
        }
        let none = all[0].1;
        all.into_iter().skip(1).map(|(name, b)| (name, std::array::from_fn(|i| b[i] - none[i]))).collect()
    }

    /// Rebuilt synths once took up to 6 dB of treble from strings, and no test saw it, for it is off at first and the tests
    /// had only what is on. So each is asked alone, and all together.
    #[test]
    fn no_switch_takes_a_band_away() {
        for name in ["demo.mod", "demo.xm", "demo.it", "demo.s3m"] {
            let song = Song::open(format!("{}/testdata/{name}", env!("CARGO_MANIFEST_DIR")).as_ref()).map_err(|e| e.to_string()).unwrap();
            for (switch, off) in each_switch(&song, 6.0, Audible::ALL, "") {
                println!("{name}: {switch}: {off:.1?} dB from bass to treble");
                // With all of them Balance has its word as well.
                let most = if switch == "all" { -2.0 } else { -1.5 };
                assert!(off.iter().all(|d| *d > most), "{name}: {switch}: {off:?}");
            }
        }
    }

    /// A note that glides up by four octaves, to where nobody can hear it, leaves silence, in every mode and with every switch. The
    /// strands have a test of their own, `a_note_that_glides_far_up_does_not_fold`.
    #[test]
    fn nothing_comes_back_of_a_note_that_glides_out_of_hearing() {
        use front::{Note, Sound, Stretch};
        // 5.4 kHz at first and 86 kHz up there. That would come back at 10 kHz, both from 48 kHz and from twice that inside.
        let (low, high) = (24_000.0f64, 384_000.0f64);
        let round: std::sync::Arc<[f32]> = (0..960).map(|i| (std::f64::consts::TAU * 215.0 * f64::from(i) / 960.0).sin() as f32).collect();
        let round = Stretch { data: round, start: 0, len: 960 };
        let o = Options::default();
        let ways = [Quality::Light, Quality::Live, Quality::Best].map(|quality| ("as it is", Mode::Clean, Options { quality, ..o })).into_iter()
            .chain([Quality::Light, Quality::Best].map(|quality| ("as it is", Mode::Enhanced, Options { quality, ..o })))
            .chain([("without a stage", Mode::Enhanced, Options { quality: Quality::Best, stage: Stage::Off, ..o })])
            .chain(SWITCHES.map(|(name, change)| (name, Mode::Enhanced, change(o))));
        for (name, mode, o) in ways {
            let mut m = Modern::new(mode, &o.quality.grade(48_000), &o, &[0.0], None);
            let (mut out, mut heard) = (Vec::new(), Vec::new());
            for tick in 0..150 {
                let speed = low * (high / low).powf((f64::from(tick - 10) / 20.0).clamp(0.0, 1.0));
                let now = (tick == 0).then(|| round.clone());
                let sound = Sound::Pcm { speed, now, then: Some(round.clone()), part: 0.0, own: None, side: None };
                out.clear();
                m.tick(vec![Some(Note { heard: 400.0, tone: 400.0, gain: 1.0, start: tick == 0, sound, seat: None, who: 1, struck: false })], 960, &mut out, &mut []);
                heard.push(out.iter().flatten().map(|s| f64::from(*s).powi(2)).sum::<f64>());
            }
            let left = 10.0 * (heard[140..].iter().sum::<f64>() / heard[..10].iter().sum::<f64>() + 1e-20).log10();
            println!("{mode:?}, {:?}, {name}: {left:.0} dB is left", o.quality);
            assert!(heard[5] > 1.0 && left < -60.0, "{mode:?}, {:?}, {name}: {left} dB", o.quality);
        }
    }

    /// A module with two pads that begin with nothing and grow, as those in "contrast" by Clawz, and a drum on every fourth row. The one
    /// in the first voice is a chord of a synthesizer with its voices a little out of tune, and that in the third is one note of two
    /// voices, which the fourth plays at full strength. They are in 8 bits, with hiss, and a loop over all of it.
    fn pads_and_drums() -> Vec<u8> {
        const LEN: usize = 24_000;
        let mut b = vec![0u8; 20 + 31 * 30];
        for (at, len, looped) in [(42, LEN, LEN), (72, 1200, 2), (102, LEN, LEN)] {
            b[at..at + 2].copy_from_slice(&(len as u16 / 2).to_be_bytes());
            b[at + 3] = 64;
            b[at + 6..at + 8].copy_from_slice(&(looped as u16 / 2).to_be_bytes());
        }
        b.extend([1, 127]);
        b.extend([0; 128]);
        b.extend(b"M.K.");
        let mut notes = [0u8; 1024];
        for row in 0..64 {
            // Volume 1, and from there up by one in each tick but the first.
            let pad = match row % 32 { 0 => [1, 0xac, 0x1c, 1], 1..8 => [0, 0, 0x0a, 0x10], _ => [0; 4] };
            notes[row * 16..][..4].copy_from_slice(&pad);
            notes[row * 16 + 8..][..4].copy_from_slice(&if pad[0] == 1 { [1, 0xac, 0x3c, 1] } else { pad });
            if row % 8 == 4 {
                notes[row * 16 + 12..][..4].copy_from_slice(&[1, 0xac, 0x3c, 64]);
            }
            if row % 4 == 0 {
                notes[row * 16 + 4..][..4].copy_from_slice(&[1, 0xac, 0x20, 0]);
            }
        }
        b.extend(notes);
        let mut lot = 12_345u32;
        let mut noise = || {
            lot = lot.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            f64::from(lot as i32) / f64::from(i32::MAX)
        };
        let mut pad = |notes: &[i32], voices: i32, loud: f64, falls: f64| {
            let mut pad = vec![0.0; LEN];
            for &f in notes {
                for voice in 0..voices {
                    for h in 1..32 {
                        let at = (f64::from(f * h) * (1.0 + 0.0021 * (f64::from(voice - voices / 2) + 0.37 * noise()))).round();
                        if at < 0.48 * LEN as f64 {
                            let (strong, from) = (loud / f64::from(h).powf(falls), 9.0 * noise());
                            pad.iter_mut().enumerate().for_each(|(i, v)| *v += strong * (std::f64::consts::TAU * (at * i as f64 / LEN as f64) + from).sin());
                        }
                    }
                }
            }
            pad.iter().map(|v| (v + 0.8 * noise()).round().clamp(-127.0, 127.0) as i8 as u8).collect::<Vec<u8>>()
        };
        let (chord, one) = (pad(&[376, 563, 710, 893], 9, 2.5, 2.2), pad(&[376], 2, 25.0, 1.2));
        b.extend(chord);
        b.extend((0..1200).map(|i| (110.0 * noise() * (-f64::from(i) / 300.0).exp()) as i8 as u8));
        b.extend(one);
        b
    }

    /// The pads in "contrast" lost 3 to 7 dB of their treble in Enhanced, and no measure of the whole song told, for the drums had got
    /// more at the same time. So here is the pad alone, with everything on and the knobs up as a listener had them. Less hiss took its
    /// upper voices for hiss, and Rebuilt synths played it as the softest of strokes, for it begins with next to nothing.
    #[test]
    fn a_pad_keeps_its_treble_with_everything_on() {
        let song = Song::load(&pads_and_drums()).map_err(|e| e.to_string()).unwrap();
        let a = analyse(&song, 0);
        let bands = |x: &[[f32; 2]]| master::balance(x, 48_000.0);
        for voice in [0, 2] {
            let usual = Options { quality: Quality::Live, max_seconds: 7.5, heard: Audible::only(|v| v == voice), ..Options::default() };
            let knobs = Options { chairs: a.chairs, written: a.written, struck: a.struck, usual: a.usual, level: a.level, depth: 0.7, room: 1.0, bass: 0.3, body: 0.3, punch: 0.4, stage: Stage::Tape, ..usual };
            let clean = bands(&render(&song, Mode::Clean, &usual));
            let mut nothing = None;
            for (name, change) in SWITCHES.into_iter().filter(|s| ["nothing", "less hiss", "steady hiss", "rebuilt synths", "all"].contains(&s.0)) {
                let own = bands(&render(&song, Mode::Enhanced, &change(knobs)));
                let off: [f64; 5] = std::array::from_fn(|i| own[i] - clean[i]);
                println!("voice {voice}, {name}: {off:.1?} dB over Clean, from bass to treble; Clean has {clean:.0?}");
                // Neither less than in Clean nor than with nothing on.
                let nothing = nothing.get_or_insert(off);
                assert!((2..5).all(|i| off[i] > -1.5 && off[i] > nothing[i] - 0.8), "voice {voice}, {name}: {off:?}");
            }
        }
    }

    /// The same for songs of one's own: SONGS is a file with one path in each line, and before that, if not all voices are
    /// wanted, their numbers and a bar. SECONDS is how much of each, and ONLY has the names of some switches with commas between, for
    /// all of them take long.
    #[test]
    #[ignore = "asks for songs"]
    fn what_each_switch_does_to_the_bands() {
        let names = std::fs::read_to_string(std::env::var("SONGS").unwrap()).unwrap();
        let seconds = std::env::var("SECONDS").ok().and_then(|s| s.parse().ok()).unwrap_or(20.0);
        let only = std::env::var("ONLY").unwrap_or_default();
        for line in names.lines() {
            let (voices, name) = line.split_once('|').unwrap_or(("", line));
            let Ok(song) = Song::open(name.as_ref()) else { continue };
            let heard = voices.split(',').filter_map(|v| v.trim().parse::<usize>().ok()).fold(Audible::NONE, |all, v| all.with(v - 1));
            for (switch, off) in each_switch(&song, seconds, if voices.is_empty() { Audible::ALL } else { heard }, &only) {
                println!("SWITCH {:>5.1}  {off:>5.1?} {switch:<14} {} {}", off.iter().copied().fold(f64::MAX, f64::min), voices, name.rsplit('/').next().unwrap());
            }
        }
    }

    /// How two that are on at once change each band, and what they do alone, for all that do something in a song.
    struct Pair {
        names: [&'static str; 2],
        alone: [[f64; 5]; 2],
        both: [f64; 5],
    }

    /// Two of them at a time, for one may spoil what the other did. Tape goes with each of them, for whatever is bent mixes with
    /// all that is new.
    fn each_pair(song: &Song, seconds: f64) -> Vec<Pair> {
        type Change = fn(Options) -> Options;
        const ON: [(&str, Change); 17] = [
            ("movement", |o| Options { movement: true, ..o }),
            ("varied hits", |o| Options { variation: true, ..o }),
            ("early reflections", |o| Options { placed: true, room: 1.0, ..o }),
            ("ringing drums", |o| Options { ringing: true, ..o }),
            ("click-free loops", |o| Options { clean_loops: true, ..o }),
            ("flowing loops", |o| Options { flowing_loops: true, ..o }),
            ("less hiss", |o| Options { less_hiss: true, ..o }),
            ("steady hiss", |o| Options { fresh_hiss: true, ..o }),
            ("true tuning", |o| Options { true_tuning: true, ..o }),
            ("full tails", |o| Options { full_tails: true, ..o }),
            ("full peaks", |o| Options { full_peaks: true, ..o }),
            ("rebuilt synths", |o| Options { rebuilt: true, ..o }),
            ("fuller synths", |o| Options { rebuilt: true, fuller: true, ..o }),
            ("stereo synths", |o| Options { rebuilt: true, voices: true, ..o }),
            ("stereo samples", |o| Options { both_sides: true, ..o }),
            ("punch", |o| Options { punch: 0.4, ..o }),
            ("tape", |o| Options { stage: Stage::Tape, warmth: 0.5, ..o }),
        ];
        let a = analyse(song, 0);
        let o = SWITCHES[0].1(Options { quality: Quality::Live, max_seconds: seconds, chairs: a.chairs, struck: a.struck, usual: a.usual, level: a.level, ..Options::default() });
        let made = |o: &Options| render(song, Mode::Enhanced, o);
        let none = made(&o);
        let plain = master::balance(&none, 48_000.0);
        let more = |x: &[[f32; 2]]| -> [f64; 5] { let b = master::balance(x, 48_000.0); std::array::from_fn(|i| b[i] - plain[i]) };
        // Some do nothing here, alone or with another.
        let alone: Vec<_> = ON.iter().map(|(name, on)| (*name, *on, made(&on(o)))).filter(|(_, _, x)| *x != none).map(|(name, on, x)| (name, on, more(&x))).collect();
        let alone = &alone;
        let pairs: Vec<_> = (0..alone.len()).flat_map(|i| (i + 1..alone.len()).map(move |j| (alone[i], alone[j]))).collect();
        let pair = |&((one, on, first), (other, also, second)): &((&'static str, Change, [f64; 5]), (&'static str, Change, [f64; 5]))| Pair { names: [one, other], alone: [first, second], both: more(&made(&also(on(o)))) };
        std::thread::scope(|s| pairs.chunks(pairs.len().div_ceil(4).max(1)).map(|c| s.spawn(move || c.iter().map(pair).collect::<Vec<_>>())).collect::<Vec<_>>().into_iter().flat_map(|h| h.join().unwrap()).collect())
    }

    /// The same for songs of others. SONGS and SECONDS as above.
    #[test]
    #[ignore = "asks for songs"]
    fn what_each_pair_does_to_the_bands() {
        let names = std::fs::read_to_string(std::env::var("SONGS").unwrap()).unwrap();
        let seconds = std::env::var("SECONDS").ok().and_then(|s| s.parse().ok()).unwrap_or(10.0);
        for name in names.lines() {
            let Ok(song) = Song::open(name.as_ref()) else { continue };
            for Pair { names: [one, other], alone: [a, b], both } in each_pair(&song, seconds) {
                let off: [f64; 5] = std::array::from_fn(|i| both[i] - a[i] - b[i]);
                println!("PAIR {:>4.1} {off:>5.1?} both {both:>5.1?} {one} + {other} | {}", off.iter().fold(0.0f64, |m, d| m.max(d.abs())), name.rsplit('/').next().unwrap());
            }
        }
    }

    #[test]
    fn no_two_of_them_take_what_neither_takes_alone() {
        for name in ["demo.mod", "demo.it"] {
            let song = Song::open(format!("{}/testdata/{name}", env!("CARGO_MANIFEST_DIR")).as_ref()).map_err(|e| e.to_string()).unwrap();
            let pairs = each_pair(&song, 3.0);
            println!("{name}: {} pairs", pairs.len());
            assert!(pairs.len() >= 6, "{name}: {}", pairs.len());
            for p in pairs {
                for i in 0..5 {
                    let least = [p.alone[0][i], p.alone[1][i], p.alone[0][i] + p.alone[1][i]].into_iter().fold(0.0, f64::min);
                    assert!(p.both[i] > least - 1.0, "{name}, {:?}: {:.1?} and {:.1?} give {:.1?} dB", p.names, p.alone[0], p.alone[1], p.both);
                }
            }
        }
    }

    /// The same for all that is on at first, against Clean: SONGS is a file with one path in each line.
    #[test]
    #[ignore = "asks for songs"]
    fn what_enhanced_does_to_the_bands() {
        let names = std::fs::read_to_string(std::env::var("SONGS").unwrap()).unwrap();
        for name in names.lines() {
            let Ok(song) = Song::open(name.as_ref()) else { continue };
            let a = analyse(&song, 0);
            println!("{:.1?}\t{:.1?}\t{:.1?}\t{name}", against_clean(&song, 45.0, |o| o), against_clean(&song, 45.0, |o| Options { tone: [0.0; 5], ..o }), a.tone);
        }
    }

    #[test]
    fn the_inner_rate_hardly_depends_on_the_outer_one() {
        let over = |q: Quality| [44_100, 48_000, 96_000, 192_000].map(|r| q.grade(r).oversample);
        assert_eq!(over(Quality::Live), [2, 2, 1, 1]);
        assert_eq!(over(Quality::Best), [8, 8, 4, 2]);
        assert_eq!(over(Quality::Utmost), [16, 16, 8, 4]);
    }
}
