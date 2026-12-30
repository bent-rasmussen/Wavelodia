//! What a song is made of: samples, how high they sound and how fast it plays them, or sounds that a synthesizer makes.
use super::cycle::TABLE;
use super::dsp::spectrum;
use super::front::{Front, Note, Sound, Stretch};
use super::{Block, Mode, Options, Player, Quality, front};
use crate::song::Song;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, OnceLock};

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Sounds {
    /// Where the treble of its samples ends, in Hz, or that of a recording. Nought if it has none.
    pub top: f32,
    /// The lowest and the highest rate at which its samples begin to play, or that of a recording. Nought if it has none.
    pub rates: [f32; 2],
    /// Whether a synthesizer makes any of its sounds, be it a chip's or the format's own.
    pub synths: bool,
    /// How much of it sounds like a sound chip: what a synthesizer makes, and samples so short that they go round as a tone
    /// does. As a share, with drums and other sounds that are over by themselves counted half.
    pub chip: f32,
    /// How much of the tones jumps about faster than one can follow, as chips do for want of voices for a chord. A share too.
    pub arpeggios: f32,
    /// Whether a synthesizer makes most of what sounds like a chip.
    pub made: bool,
    /// How many of its voices are heard. Nought for a recording.
    pub voices: usize,
}

/// What most of it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Synths,
    Samples,
    Both,
}

/// How much of a chiptune it is. The first is the least.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chip {
    None,
    Some,
    Much,
}

impl Sounds {
    /// Nothing for a recording, and for a song that never makes a sound. Bounds from 600 songs in all formats: nearly all lie
    /// far from them. A synthesizer can do more than a chip did, so there it takes arpeggios too.
    pub fn chippy(&self, recorded: bool) -> Option<Chip> {
        self.kind(recorded).map(|_| match self.chip {
            c if c < 0.25 => Chip::None,
            c if c >= 0.5 && (!self.made || self.arpeggios >= 0.1) => Chip::Much,
            _ => Chip::Some,
        })
    }

    /// Nothing for a recording, and for a song that never makes a sound.
    pub fn kind(&self, recorded: bool) -> Option<Kind> {
        match (self.synths, self.rates[1] > 0.0) {
            _ if recorded => None,
            (true, true) => Some(Kind::Both),
            (true, false) => Some(Kind::Synths),
            (false, true) => Some(Kind::Samples),
            (false, false) => None,
        }
    }
}

/// Points that are looked at together, and how often at most in one stretch.
const POINTS: usize = 2048;
const PLACES: usize = 24;
/// Bands in an octave.
const FINE: f64 = 6.0;
/// Those of a stretch, up to half its rate, and those of a song, from `LOW` Hz on.
const OWN: usize = 80;
const ALL: usize = 54;
const LOW: f64 = 50.0;
/// So much of the sound lies below the end of the treble, when what is an octave higher counts for twice as much. Tried on 37
/// songs in five formats beside a certain distance from the strongest band: that gave 20 kHz for nearly all of them, for
/// there is always a little hiss.
const BELOW: f64 = 0.98;
/// More different stretches than this are not looked at. Some synthesizers make a new one with every tick.
const MOST: usize = 256;

/// The power of a stretch by pitch, for each point of it.
type Bands = [f32; OWN];

fn bands(x: &[f64], weight: f64) -> Bands {
    let mut out = [0.0; OWN];
    for (v, b) in spectrum(x).into_iter().zip(bands_of(x.len())).skip(1) {
        out[*b] += ((v.0 * v.0 + v.1 * v.1) * weight) as f32;
    }
    out
}

/// In which band each frequency of so many points is. Kept, since they take longer to work out than to use.
fn bands_of(n: usize) -> &'static [usize] {
    static BANDS: [OnceLock<Vec<usize>>; 32] = [const { OnceLock::new() }; 32];
    BANDS[n.trailing_zeros() as usize].get_or_init(|| (0..n / 2).map(|k| {
        // The last band ends at half the rate.
        let b = OWN as f64 + FINE * (2.0 * k as f64 / n as f64).log2();
        (b.max(0.0) as usize).min(OWN - 1)
    }).collect())
}

/// Fades a stretch of so many points in and out.
fn hann(n: usize) -> Vec<f64> {
    (0..n).map(|i| 0.5 - 0.5 * (std::f64::consts::TAU * (i as f64 + 0.5) / n as f64).cos()).collect()
}

/// Of one that is played once, or goes round.
fn look(x: &[f32], round: bool) -> Bands {
    /// Most are as long as that.
    static USUAL: LazyLock<Vec<f64>> = LazyLock::new(|| hann(POINTS));
    if x.is_empty() {
        return [0.0; OWN];
    }
    let (short, n) = (x.len() < POINTS, x.len().min(POINTS));
    let places = if short { 1 } else { ((x.len() - POINTS) / (POINTS / 2) + 1).min(PLACES) };
    let long = if short && round { POINTS } else { n };
    let own = (long != POINTS).then(|| hann(long));
    let window = own.as_ref().unwrap_or(&USUAL);
    let mut all = [0.0; OWN];
    for p in 0..places {
        let from = if places > 1 { (x.len() - n) * p / (places - 1) } else { 0 };
        let mut part: Vec<f64> = (0..long).map(|i| f64::from(x[(from + i) % x.len()])).collect();
        // Silence that lies beside nought is not a sound.
        let middle = part.iter().sum::<f64>() / long as f64;
        part.iter_mut().zip(window).for_each(|(v, w)| *v = (*v - middle) * w);
        part.resize(POINTS, 0.0);
        let one = bands(&part, 1.0 / (long as f64 * POINTS as f64 * places as f64));
        all.iter_mut().zip(one).for_each(|(a, b)| *a += b);
    }
    all
}

/// Where the treble ends in the power of all bands.
fn top(all: &[f64; ALL]) -> f32 {
    let weight = |b: usize| all[b] * (b as f64 / FINE).exp2();
    let mut left = BELOW * (0..ALL).map(weight).sum::<f64>();
    for b in (0..ALL).filter(|b| all[*b] > 0.0) {
        if left <= weight(b) {
            return (LOW * ((b as f64 + left / weight(b)) / FINE).exp2()) as f32;
        }
        left -= weight(b);
    }
    0.0
}

#[derive(Default)]
struct Voice {
    /// What it plays, and how many points of that are left. Then what it goes on with.
    now: Option<usize>,
    left: f64,
    then: Option<usize>,
    /// How often in a second that comes again.
    turns: f64,
    /// How high its tone is, and how often it jumped lately.
    tone: f64,
    jumps: f64,
}

/// How long something was heard, louder things for more.
#[derive(Default)]
struct Heard {
    /// Synthesizers, tones made of short samples, longer loops, what comes before a loop, and what has none.
    parts: [f64; 5],
    /// Tones, and those that jump about.
    tones: [f64; 2],
}

/// Slower than this a loop is no tone.
const TONE: f64 = 30.0;

/// Listens to the notes of a song.
#[derive(Default)]
pub(super) struct Counter {
    found: Sounds,
    all: Vec<f64>,
    heard: Heard,
    voices: Vec<Voice>,
    /// Which of the song's own voices were heard.
    used: Vec<bool>,
    looks: Vec<Bands>,
    /// Which look it was. The stretch stays, so that no other can come to lie in the same place.
    known: HashMap<(usize, usize, usize, bool), (usize, Stretch)>,
}

impl Counter {
    fn look(&mut self, s: &Stretch, round: bool) -> Option<usize> {
        let key = (Arc::as_ptr(&s.data).cast::<f32>() as usize, s.start, s.len, round);
        if let Some(k) = self.known.get(&key) {
            return Some(k.0);
        }
        let x = s.data.get(s.start..(s.start + s.len).min(s.data.len())).filter(|_| self.looks.len() < MOST)?;
        self.looks.push(look(x, round));
        self.known.insert(key, (self.looks.len() - 1, s.clone()));
        Some(self.looks.len() - 1)
    }

    /// `rate` is points per second, of which `finer` stand for one of the song's own, and `power` that of what is multiplied
    /// with them. What the points have above the top of the song's own was put there by this program.
    fn add(&mut self, look: usize, [rate, finer]: [f64; 2], power: f64, filter: Option<[f32; 2]>) {
        self.all.resize(ALL, 0.0);
        let shift = (FINE * (rate / 2.0 / LOW).log2()).round() as isize - OWN as isize;
        let own = OWN - ((FINE * finer.max(1.0).log2()).round() as usize).min(OWN);
        for (b, v) in self.looks[look].iter().enumerate().take(own) {
            let Some(at) = b.checked_add_signed(shift).filter(|b| *b < ALL) else { continue };
            let through = filter.map_or(1.0, |f| 1.0 / (1.0 + (LOW * (at as f64 / FINE).exp2() / f64::from(f[0]).max(1.0)).powi(4)));
            self.all[at] += f64::from(*v) * power * through;
        }
    }

    /// Listens to a tick of so many seconds. What the sound chip of the Atari plays is made of steps, and those are not samples.
    pub fn hear(&mut self, notes: &[Option<Note>], front: &dyn Front, atari: bool, long: f64) {
        self.voices.resize_with(notes.len().max(self.voices.len()), Voice::default);
        for (i, n) in notes.iter().enumerate() {
            let Some(n) = n else { continue };
            let filter = n.seat.and_then(|s| s.filter);
            let (heard, power) = (n.gain > 0.0, f64::from(n.gain).powi(2));
            if heard {
                let own = n.seat.map_or(i, |s| s.channel);
                self.used.resize(self.used.len().max(own + 1), false);
                self.used[own] = true;
            }
            self.jump(i, n, long, if atari { Some(0) } else { front.points(i).map(|_| 1) });
            let rate = match &n.sound {
                Sound::Silence => continue,
                _ if atari => None,
                Sound::Pcm { speed, now, then, .. } => {
                    if let Some(s) = now {
                        (self.voices[i].now, self.voices[i].left) = (self.look(s, false), s.len as f64);
                    }
                    self.voices[i].turns = then.as_ref().map_or(0.0, |s| speed / s.len.max(1) as f64);
                    self.voices[i].then = then.as_ref().and_then(|s| self.look(s, true));
                    let Voice { now: first, left, then, turns, .. } = self.voices[i];
                    let once = (left / speed.max(1.0)).min(long);
                    if heard && *speed > 0.0 {
                        let (loud, round) = (f64::from(n.gain), turns > 0.0);
                        self.heard.parts[if round { 3 } else { 4 }] += loud * once;
                        self.heard.parts[if turns >= TONE { 1 } else { 2 }] += if round { loud * (long - once) } else { 0.0 };
                    }
                    self.voices[i].left = (left - speed * long).max(0.0);
                    if heard && *speed > 0.0 {
                        first.filter(|_| once > 0.0).into_iter().for_each(|l| self.add(l, [*speed, front.finer()], power * once, filter));
                        then.filter(|_| once < long).into_iter().for_each(|l| self.add(l, [*speed, front.finer()], power * (long - once), filter));
                    }
                    if now.is_none() {
                        continue;
                    }
                    Some(speed / front.finer())
                }
                // A tracker has no other waveforms than the shortest of its samples.
                Sound::Cycle { hz, to, .. } => match front.points(i) {
                    Some(points) => {
                        let look = Some(()).filter(|_| heard && *hz > 0.0).and_then(|_| self.turn(to));
                        look.into_iter().for_each(|l| self.add(l, [hz * TABLE as f64, TABLE as f64 / points.max(1) as f64], power * long, filter));
                        if !n.start {
                            continue;
                        }
                        Some(hz * points as f64)
                    }
                    None => None,
                },
                Sound::Noise { .. } | Sound::Synth(_) => None,
            };
            let f = &mut self.found;
            match rate.map(|r| r as f32).filter(|r| *r > 0.0 && r.is_finite()) {
                _ if !heard => {}
                Some(r) if f.rates[1] > 0.0 => f.rates = [f.rates[0].min(r), f.rates[1].max(r)],
                Some(r) => f.rates = [r; 2],
                None => f.synths |= rate.is_none(),
            }
        }
    }

    /// Counts what is no longer sample, and how much tones jump about. `part` tells what it is, if that is known.
    fn jump(&mut self, i: usize, n: &Note, long: f64, part: Option<usize>) {
        /// Seconds until a jump is forgotten, more or less, and how many must be remembered.
        const LATELY: f64 = 0.1;
        const OFTEN: f64 = 1.5;
        let loud = f64::from(n.gain.max(0.0)) * long;
        let hz = match &n.sound {
            Sound::Cycle { hz, .. } => *hz,
            Sound::Pcm { speed, .. } => *speed,
            Sound::Silence | Sound::Noise { .. } | Sound::Synth(_) => 0.0,
        };
        let v = &mut self.voices[i];
        if hz > 0.0 && loud > 0.0 {
            v.jumps *= (-long / LATELY).exp();
            // More than a slide makes in a tick. A new note is no jump.
            if v.tone > 0.0 && !n.start && (hz / v.tone).log2().abs() > 1.5 / 12.0 {
                v.jumps += 1.0;
            }
            v.tone = hz;
            self.heard.tones[0] += loud;
            self.heard.tones[1] += if v.jumps > OFTEN { loud } else { 0.0 };
        }
        let part = match n.sound {
            Sound::Silence => None,
            Sound::Pcm { .. } => part,
            Sound::Cycle { .. } => part.or(Some(0)),
            Sound::Noise { .. } | Sound::Synth(_) => Some(0),
        };
        part.into_iter().for_each(|p| self.heard.parts[p] += loud);
    }

    /// A whole turn of a waveform has nothing but overtones, so nothing has to be faded.
    fn turn(&mut self, table: &Arc<[f32]>) -> Option<usize> {
        let key = (Arc::as_ptr(table).cast::<f32>() as usize, 1, TABLE, true);
        if let Some(k) = self.known.get(&key) {
            return Some(k.0);
        }
        let x: Vec<f64> = table.get(1..=TABLE).filter(|_| self.looks.len() < MOST)?.iter().map(|v| f64::from(*v)).collect();
        // What is faded has three eighths of its power left.
        self.looks.push(bands(&x, 0.375 / (TABLE as f64 * TABLE as f64)));
        self.known.insert(key, (self.looks.len() - 1, Stretch { data: table.clone(), start: 1, len: TABLE }));
        Some(self.looks.len() - 1)
    }

    pub fn read(&self) -> Sounds {
        let all = self.all.first_chunk().map_or([0.0; ALL], |a| *a);
        let ([synths, tones, loops, before, once], [any, jumping]) = (self.heard.parts, self.heard.tones);
        let (chip, share) = (synths + tones, |a: f64, b: f64| if b > 0.0 { a / b } else { 0.0 });
        // Between the share with drums and the one without, so that neither a beat nor a single chord decides it.
        let chippy = (share(chip, chip + loops + before + once) * share(chip, chip + loops + before)).sqrt();
        Sounds { top: top(&all), chip: chippy as f32, arpeggios: share(jumping, any) as f32, made: synths > tones, voices: self.used.iter().filter(|u| **u).count(), ..self.found }
    }
}

/// Listens to a recording here and there.
fn recorded(song: &Song, rate: u32) -> Sounds {
    const RATE: u32 = 48_000;
    const SPOTS: usize = 12;
    let seconds = super::length(song, 0, 1800.0);
    let mut all = [0.0; ALL];
    let mut player = Player::new(song, Mode::Original, &Options { rate: RATE, max_seconds: f64::MAX, ..Options::default() });
    let mut block = Block::default();
    for n in 0..SPOTS {
        player.seek(seconds * (n as f64 + 0.5) / SPOTS as f64);
        let mut x: Vec<[f32; 2]> = Vec::new();
        while x.len() < 8 * POINTS && player.next_block(&mut block) {
            x.extend_from_slice(&block.frames);
        }
        for side in 0..2 {
            let one = look(&x.iter().map(|f| f[side]).collect::<Vec<_>>(), false);
            let shift = (FINE * (f64::from(RATE) / 2.0 / LOW).log2()).round() as isize - OWN as isize;
            for (b, v) in one.into_iter().enumerate() {
                if let Some(at) = b.checked_add_signed(shift).filter(|b| *b < ALL) {
                    all[at] += f64::from(v);
                }
            }
        }
    }
    Sounds { top: top(&all).min(rate as f32 / 2.0), rates: [rate as f32; 2], ..Sounds::default() }
}

/// Goes through a tune of a song without playing it, at most so many seconds.
pub fn sounds(song: &Song, tune: usize, seconds: f64) -> Sounds {
    if let Song::Audio(s) = song {
        return recorded(song, s.rate);
    }
    let mut all = Counter::default();
    let mut front = front(song, Mode::Clean, &Quality::Live.grade(48_000).for_notes(), tune, 0);
    front.hurry(true);
    let mut clocks = 0;
    while (clocks as f64) < seconds * front.clock() && front.loops() == 0 {
        let Some(c) = front.advance() else { break };
        clocks += c;
        all.hear(&front.notes(), &*front, song.atari(), c as f64 / front.clock());
    }
    all.read()
}
