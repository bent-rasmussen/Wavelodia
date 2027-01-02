//! Voices without the Amiga's limits, for `Clean` and `Enhanced`.
use super::amiga::Socket;
use super::body::{Attack, Bass, Body, Pace, Wide};
use super::chairs::Chairs;
use super::cycle::{TABLE, Table, read, read_finely, silence};
use super::dsp::{Care, Halver, smoothstep};
use super::master::Eq;
use super::front::{Note, Place, Sound, Stretch};
use crate::Audible;
use crate::formats::tracker::Ease;
use super::hands::Hands;
use super::movement::{Movement, SLOWEST};
use super::past::PIECE;
use super::paula::Paula;
use super::reverb::Reverb;
use super::space::Spot;
use super::stage::{self, Iron};
use super::strand::{Curve, Strand};
use super::strings::Strings;
use super::fuller::{self, Copies};
use super::instead::{Half, Instead, Voices};
use super::struck::Struck;
use super::variation::{Hits, Stroke, Variation, beginning};
use super::walls::{Walls, reach};
use super::written::{self, Echoes};
use super::{Grade, Mode, Options};
use crate::chips::opl::Fm;
use std::sync::Arc;

/// Detuning of the two side copies, as a frequency ratio (about 4 cents).
const DETUNE: f64 = 1.0023;
const REVERB: f32 = 0.2;
/// How far back each voice stands, 0 near to 1 far; neighbours differ.
pub const DEPTHS: [f32; 8] = [0.15, 0.7, 0.3, 0.55, 0.65, 0.2, 0.8, 0.4];
/// The middle of them.
fn usually(depths: &[f32]) -> f32 {
    depths.iter().sum::<f32>() / depths.len() as f32
}
/// So many voices are not worth sharing among cores while they only have to keep up with the ear.
const FEW: usize = 8;
/// And so many share them otherwise.
const HANDS: usize = 6;
/// Lift of the highest treble. It was twice as much while depth and the stages took treble away.
const AIR: f32 = 0.22;

#[derive(Clone)]
struct Tone {
    from: Table,
    to: Table,
    phases: [f64; 3],
    hz: f64,
}

/// The low-pass filter of a synthesizer (after Andrew Simper), one state for each copy of the voice. In 64 bits, since
/// it may close at a thousandth of the rate or less.
#[derive(Clone, Copy)]
struct Ladder {
    /// How far it opens, and how little it rings.
    now: [f64; 2],
    state: [[f64; 2]; 4],
}

impl Ladder {
    /// `hz` and how much it rings, for sound of `rate`.
    fn numbers(filter: [f32; 2], rate: f64) -> [f64; 2] {
        let [hz, ring] = filter.map(f64::from);
        [(std::f64::consts::PI * (hz / rate).min(0.45)).tan(), 1.0 / ring.max(0.05)]
    }

    fn run(&mut self, x: f32, copy: usize, [g, k]: [f64; 2]) -> f32 {
        let [a, b] = self.state[copy];
        let open = 1.0 / (1.0 + g * (g + k));
        let rest = f64::from(x) - b;
        let band = open * (a + g * rest);
        let low = b + g * band;
        self.state[copy] = [2.0 * band - a, 2.0 * low - b];
        low as f32
    }
}

/// Where a filter has the other side, behind the copies.
const BESIDE: usize = 3;

/// The colour of a note for a sound in up to three copies, and for what its right side lacks, if it has another. That is done to
/// the first `n` points.
fn colour(c: &mut Variation, [a, b, d]: &mut [Piece; 3], lacks: &mut Piece, n: usize) {
    match c.copies() {
        1 => c.run([&mut a[..n]]),
        2 => c.run([&mut a[..n], &mut lacks[..n]]),
        _ => c.run([&mut a[..n], &mut b[..n], &mut d[..n]]),
    }
}

/// Some points of a voice, worked out together.
type Piece = [f32; PIECE];

/// A place in a turn, which is never below nought. Most are still in the same turn, and `fract` alone would take longer than
/// the rest.
fn in_turn(phase: f64) -> f64 {
    if phase < 1.0 { phase } else { phase.fract() }
}

/// What a note brings with it besides its sound: how wide samples and waveforms are, how much goes to the room and to its
/// first echoes, how far away and how dull it is, both sides (one may be turned round), and how much a body and strings hear.
/// What is left of the note before must not change at once, for that is a click, so all of it glides from one note to the next.
type Manner = [f32; 10];

struct Voice {
    tone: Tone,
    /// How far from `from` to `to` the last tick ended.
    morph: f32,
    /// Where in their turns the copies are to begin, if somebody else plays the same already.
    along: Option<[f64; 3]>,
    strand: Option<Strand>,
    /// Half of what the right side lacks, if a sample in stereo or a synthesizer with two outputs plays, and that of the
    /// synthesizer's note which is about to begin.
    half: Option<Strand>,
    /// It is a sample. With no width at all, one hears both of its sides, and only the left output of a synthesizer.
    stereo: bool,
    other: Option<Half>,
    /// What makes a thin sound fuller, how strong that is to be in the next note, and how many notes there were.
    copies: Option<Copies>,
    /// Those that play the note which has just begun, if it has several voices.
    apart: Option<Voices>,
    fuller: f32,
    turn: u64,
    speed: f64,
    synth: Option<Box<Fm>>,
    noise: [Paula; 2],
    noise_on: f32,
    gain: f32,
    pan: f32,
    /// See `Manner`, of the last note.
    manner: Option<Manner>,
    spot: Spot,
    /// Who plays it, and where that puts it between left and right. It may have just moved there.
    who: u32,
    side: f32,
    moved: bool,
    attack: Attack,
    /// The bass of one that has a side turned round.
    together: Together,
    track: [stage::Memory; 2],
    beside: Wide,
    /// The sound is over, and only what made it wide still rings.
    over: bool,
    last: Option<Note>,
    ladder: Option<Ladder>,
    movement: Option<Movement>,
    /// The colour of this very note, if the same has been heard before, and what the next is to have.
    variation: Option<Variation>,
    hit: Option<Stroke>,
    walls: Option<Walls>,
}

/// A drum that something else took the voice from, and that dies away beside it.
struct Tail {
    /// The voice it was played in.
    at: usize,
    voice: Voice,
    /// The same drum is struck again, and it has only one skin.
    over: bool,
}

/// So many drums may die away at the same time.
const TAILS: usize = 6;
/// With more voices than this the composer could have let a drum ring, and cut it off on purpose.
const FEW_VOICES: usize = 8;

/// What is the same for all voices, whoever makes them.
struct Desk {
    curve: Arc<Curve>,
    care: Care,
    silence: Table,
    enhanced: bool,
    /// Whether voices are placed one by one, or simply mixed left and right.
    placed: bool,
    detune: f64,
    rate: f64,
    width: f32,
    depth: f32,
    sides: &'static [f32],
    /// How loud a voice at full volume is.
    loud: f32,
    /// Lift at the start of notes.
    punch: f32,
    /// How fast the filters for the bass in the middle follow.
    bottom: f32,
    stage: stage::Curve,
    pace: Pace,
    /// Whether voices have first echoes of their own.
    walls: bool,
    /// Whether anything rings along with them.
    wood: bool,
    /// Where each instrument has its place, if it has one.
    chairs: Chairs,
    /// Those that are drums though they have a pitch.
    struck: Struck,
    heard: Audible,
}

/// Below so many Hz nothing is at the sides.
const BOTTOM: f64 = 140.0;

/// The bass of a voice that has one side turned round, as surround in Impulse Tracker. In the middle the two are silence, so when its
/// bass had left the sides, none was left at all. It gets so much of it in the middle that both together are as strong as before.
#[derive(Default)]
struct Together([f32; 2]);

impl Together {
    fn sounds(&self) -> bool {
        self.0 != [0.0; 2]
    }

    fn run(&mut self, x: f32, speed: f32) -> f32 {
        let Self([one, two]) = self;
        *one += (x - *one) * speed;
        *two += (*one - *two) * speed;
        // The sides lose all but s^2 / (1 + s)^2. This is (1 + sqrt(2) s) / (1 + s)^2, and the squares of the two are 1.
        let y = std::f32::consts::SQRT_2 * (*one - *two) + *two;
        if x == 0.0 && y.abs() < 1e-12 {
            self.0 = [0.0; 2];
        }
        y
    }
}

/// What some of the voices add to the sound.
struct Buses {
    sum: Vec<[f32; 2]>,
    /// What goes to the reverb.
    send: Vec<[f32; 2]>,
    /// One side is for the body of an instrument, and the other for strings that ring along. Empty if there is neither.
    wood: Vec<[f32; 2]>,
    /// First echoes, and those that will be heard after this tick, for voices that have their own.
    walls: [Vec<f32>; 2],
}

impl Buses {
    fn new(made: usize, desk: &Desk) -> Self {
        let more = if desk.enhanced { made } else { 0 };
        let late = if desk.walls { reach(made, desk.rate) } else { 0 };
        Self { sum: vec![[0.0; 2]; made], send: vec![[0.0; 2]; more], wood: vec![[0.0; 2]; if desk.wood { more } else { 0 }], walls: [vec![0.0; late], vec![0.0; late]] }
    }

    fn add(&mut self, other: Self) {
        for (all, part) in [(&mut self.sum, other.sum), (&mut self.send, other.send), (&mut self.wood, other.wood)] {
            for (a, p) in all.iter_mut().zip(part) {
                *a = [a[0] + p[0], a[1] + p[1]];
            }
        }
        for (all, part) in self.walls.iter_mut().zip(other.walls) {
            all.iter_mut().zip(part).for_each(|(a, p)| *a += p);
        }
    }
}

pub struct Modern {
    voices: Vec<Voice>,
    tails: Vec<Tail>,
    /// Plays notes on a synthesizer.
    instead: Instead,
    /// Which voices of the song it plays a note for.
    pub synths: Audible,
    /// Nobody is listening.
    skips: bool,
    /// Makes the voice that takes over from a drum, if they may die away.
    another: Option<Box<dyn Fn(usize) -> Voice + Send>>,
    desk: Arc<Desk>,
    hands: Option<Hands>,
    hits: Option<Hits>,
    /// Who knows the echoes that the composer wrote, if there are any.
    echoes: Option<Echoes>,
    /// Where the song is, for those who listen to what is repeated.
    pub place: Place,
    /// Output samples are made this many at a time; `halvers` bring them back to one.
    over: usize,
    halvers: Vec<[Halver; 4]>,
    /// First echoes that are still on their way.
    late: [Vec<f32>; 2],
    reverb: Reverb,
    body: Body,
    strings: Strings,
    /// Level of the body.
    ring: f32,
    iron: Iron,
    bass: Bass,
    eq: Eq,
    room: f32,
    socket: Socket,
    /// Bass in the difference between left and right, which is taken out.
    apart: [f32; 2],
    /// Everything but the top octave, which gets a lift.
    dull: [f32; 2],
    /// Seconds played, for the slow drift of the side copies.
    time: f64,
}

fn ramp(from: f32, to: f32, i: usize, len: f32) -> f32 {
    from + (to - from) * ((i + 1) as f32 / len).min(1.0)
}

/// Where a sound begins whose volume counts in octaves, which never come to nothing.
const SOFT: f32 = 1.0 / 64.0;

/// Finds those that begin to play what somebody else is playing already, so that they can do it together. On the Amiga
/// one of them was on the left and the other on the right. Here deep notes come from the middle, and there two waves that
/// are half a turn apart are silence.
fn fall_in(voices: &mut [Voice], notes: &[Option<Note>]) {
    let tone = |n: &Option<Note>| n.as_ref().and_then(|n| if let Sound::Cycle { hz, .. } = n.sound { Some((n.who, hz, n.start)) } else { None });
    for c in 0..voices.len().min(notes.len()) {
        let Some((who, hz, true)) = tone(&notes[c]).filter(|t| t.0 != 0) else { continue };
        let same = |o: usize| tone(&notes[o]).is_some_and(|t| !t.2 && t.0 == who && (t.1 / hz - 1.0).abs() < 1e-4) && voices[o].gain > 0.0;
        voices[c].along = (0..voices.len().min(notes.len())).find(|&o| o != c && same(o)).map(|o| voices[o].tone.phases);
    }
}

/// How the volume moves in one tick. At the end of it, it is there.
struct Glide {
    from: f32,
    to: f32,
    ease: Option<Ease>,
    /// In frames.
    len: f32,
    /// What is left of a curve at the end, and is spread over all of it.
    rest: f32,
}

impl Glide {
    fn new(from: f32, to: f32, ease: Option<Ease>, usual: f32, n: usize, rate: f32) -> Self {
        let len = match ease {
            None => usual,
            Some(Ease::Line(s)) => (s * rate).min(n as f32),
            Some(Ease::Curve(s) | Ease::Double(s)) => s * rate,
        };
        Self { from, to, ease, len, rest: (-(n as f32) / len).exp() }
    }

    fn at(&self, i: usize) -> f32 {
        let now = (i + 1) as f32 / self.len;
        match self.ease {
            _ if self.from == self.to => self.to,
            None | Some(Ease::Line(_)) => ramp(self.from, self.to, i, self.len),
            Some(Ease::Curve(_)) => self.to + (self.from - self.to) * (((-now).exp() - self.rest) / (1.0 - self.rest)).max(0.0),
            Some(Ease::Double(_)) if self.to > self.from => (self.from.max(SOFT) * now.exp2()).min(self.to),
            Some(Ease::Double(_)) => (self.from * (-now).exp2()).max(self.to),
        }
    }
}

impl Modern {
    /// `level` is how loud the song wants its voices, if it says so. Then they have no places of their own either.
    pub fn new(mode: Mode, grade: &Grade, o: &Options, sides: &'static [f32], level: Option<f32>) -> Self {
        let enhanced = mode == Mode::Enhanced;
        let makeup = super::makeup(mode, o);
        // Many quiet voices are together about as loud as four of the Amiga's.
        let full = super::voice_gain(if level.is_some() { 4 } else { sides.len() }) * makeup;
        // A headset that is also listening may take no more than 16,000 a second. The synthesizer needs more to work with.
        let over = if enhanced { grade.oversample } else { 44_100u32.div_ceil(o.rate).next_power_of_two() as usize };
        let rate = f64::from(o.rate) * over as f64;
        let silence = silence();
        let ringing = enhanced && o.ringing && (1..=FEW_VOICES).contains(&sides.len());
        let (o, kind, quiet) = (*o, grade.clone(), silence.clone());
        let make = move |c: usize| {
            let (side, depth) = (sides[c % sides.len()], DEPTHS[c % DEPTHS.len()]);
            Voice {
                tone: Tone { from: quiet.clone(), to: quiet.clone(), phases: [0.0, 0.33, 0.67], hz: 0.0 },
                morph: 1.0,
                along: None,
                strand: None,
                half: None,
                stereo: false,
                other: None,
                copies: None,
                apart: None,
                fuller: 0.0,
                turn: 0,
                speed: 0.0,
                synth: None,
                noise: std::array::from_fn(|_| Paula::new(rate, &kind)),
                noise_on: 0.0,
                gain: 0.0,
                pan: side * o.width,
                manner: None,
                spot: Spot::new(rate as f32, o.headphones, if enhanced { depth * o.depth } else { 0.0 }, if enhanced { usually(&DEPTHS) * o.depth } else { 0.0 }),
                who: 0,
                side,
                moved: false,
                attack: Attack::default(),
                together: Together::default(),
                track: Default::default(),
                beside: Wide::new(rate as f32, c),
                over: false,
                last: None,
                ladder: None,
                movement: (enhanced && o.movement).then(|| Movement::new(rate, c)),
                variation: None,
                hit: None,
                walls: (enhanced && o.placed && o.room > 0.0).then(|| Walls::new(rate, o.headphones, side * o.width, depth * o.depth)),
            }
        };
        let strings = Strings::new(&o.tuned, o.strings, f64::from(o.rate));
        Self {
            voices: (0..sides.len()).map(&make).collect(),
            tails: Vec::new(),
            instead: Instead::new(o.usual, o.struck, enhanced && o.fuller, enhanced && o.voices),
            synths: Audible::NONE,
            skips: false,
            another: ringing.then(|| Box::new(make) as _),
            desk: Arc::new(Desk {
                curve: Curve::shared(grade),
                care: grade.care,
                silence,
                enhanced,
                placed: enhanced || o.headphones || level.is_some(),
                detune: DETUNE,
                rate,
                width: o.width,
                depth: if enhanced { o.depth } else { 0.0 },
                sides,
                loud: level.unwrap_or(super::voice_gain(sides.len())) * makeup,
                punch: o.punch,
                bottom: (std::f64::consts::TAU * BOTTOM / rate) as f32,
                stage: stage::Curve::new(o.stage, o.warmth, rate).as_open(),
                pace: Pace::new(rate as f32),
                walls: enhanced && o.placed && o.room > 0.0,
                wood: o.body != 0.0 || !strings.silent(),
                chairs: if enhanced { o.chairs } else { Chairs::default() },
                struck: o.struck,
                heard: o.heard,
            }),
            late: Default::default(),
            hands: None,
            hits: (enhanced && o.variation).then(Hits::default),
            echoes: (enhanced && !o.written.none()).then(|| Echoes::new(o.written)),
            place: Place::default(),
            over,
            halvers: (0..over.trailing_zeros()).rev().map(|k| std::array::from_fn(|_| Halver::new(grade.care, 1 << k))).collect(),
            reverb: Reverb::new(o.rate as f32, 1.4),
            body: Body::new(o.rate as f32),
            strings,
            ring: o.body,
            iron: Iron::new(o.stage, o.warmth, full, f64::from(o.rate)),
            bass: Bass::new(o.rate as f32, o.bass, full, grade.care),
            eq: Eq::new(f64::from(o.rate), &o.tone, if o.stage == stage::Stage::Tape { 2.0 * o.warmth } else { 0.0 }),
            room: o.room * REVERB,
            socket: Socket::new(f64::from(o.rate)),
            apart: [0.0; 2],
            dull: [0.0; 2],
            time: 0.0,
        }
    }

    /// Without detuning and reverb, which would read as strays when measuring aliasing.
    pub fn plain(mut self) -> Self {
        Arc::get_mut(&mut self.desk).expect("nobody else has it yet").detune = 1.0;
        (self.room, self.ring) = (0.0, 0.0);
        self
    }

    /// Drums whose voice is taken by something else move over, and die away there.
    fn let_ring(&mut self, voices: &mut [Voice], notes: &[Option<Note>]) {
        let Some(another) = &self.another else { return };
        for (c, (v, note)) in voices.iter_mut().zip(notes).enumerate() {
            let Some(note) = note.as_ref().filter(|n| n.start) else { continue };
            self.tails.iter_mut().filter(|t| t.at == c && t.voice.who == note.who).for_each(|t| t.over = true);
            // A note without a sound is how a composer stops one.
            let taken = note.gain > 0.0 && v.gain > 0.0 && v.last.as_ref().is_some_and(|l| l.who != note.who && matches!(l.sound, Sound::Pcm { .. }));
            let pitched = v.last.as_ref().is_some_and(|l| l.tone > 0.0);
            let drum = |s: &Strand| s.dies_away(v.speed) && (!pitched || self.desk.struck.has(v.last.as_ref().map_or(0, |l| l.who)) && s.falls_fast(v.speed));
            // One that only rings out takes nobody's place.
            let many = self.tails.iter().filter(|t| t.voice.gain > 0.0 && t.voice.strand.as_ref().is_some_and(|s| !s.is_over())).count();
            if !taken || many >= TAILS || !v.strand.as_ref().is_some_and(drum) {
                continue;
            }
            // What is still on its way in the echoes of the old one goes with the drum. The new one spreads its sound
            // and moves the way this voice always does.
            let mut new = another(c);
            new.stands_like(v);
            self.tails.push(Tail { at: c, voice: std::mem::replace(v, new), over: false });
        }
    }

    /// One tick of `n` frames; no notes is silence.
    pub fn tick(&mut self, mut notes: Vec<Option<Note>>, n: usize, out: &mut Vec<[f32; 2]>, scopes: &mut [Vec<f32>]) {
        self.instead.play(&mut notes, self.skips);
        self.synths = notes.iter().enumerate().filter(|(i, _)| self.instead.plays(*i)).filter_map(|(i, n)| Some(n.as_ref()?.seat.map_or(i, |s| s.channel))).fold(Audible::NONE, Audible::with);
        let made = n * self.over;
        let desk = self.desk.clone();
        let mut all = Buses::new(made, &desk);
        let mut voices = std::mem::take(&mut self.voices);
        let mut notes = notes.into_iter();
        // A voice without a note fades out as what it was.
        let notes: Vec<Option<Note>> = voices.iter_mut().map(|v| notes.next().flatten().inspect(|_| if v.over { v.forget() }).or_else(|| {
            let mut last = v.last.clone()?;
            if v.gain == 0.0 && v.noise_on == 0.0 {
                // It has.
                if v.beside.is_silent() {
                    v.forget();
                    return None;
                }
                v.over = true;
            }
            (last.gain, last.start) = (0.0, false);
            match &mut last.sound {
                Sound::Pcm { now, .. } => *now = None,
                Sound::Noise { buffers, .. } => *buffers = None,
                Sound::Cycle { from, to, span, .. } => (*from, *span) = (to.clone(), [1.0; 2]),
                Sound::Synth(shot) => shot.start = false,
                Sound::Silence => {}
            }
            Some(last)
        })).collect();
        self.let_ring(&mut voices, &notes);
        voices.iter_mut().enumerate().for_each(|(c, v)| (v.other, v.apart) = (self.instead.half(c), self.instead.voices(c)));
        for (c, v) in voices.iter_mut().enumerate() {
            v.fuller = fuller::strength(c, &notes, self.instead.room(c));
        }
        let echoes = self.echoes.as_mut().map(|e| e.hear(&notes, self.place));
        desk.seat(&mut voices, &notes, echoes.as_deref());
        if let Some(hits) = &mut self.hits {
            hits.next();
            for (v, note) in voices.iter_mut().zip(&notes) {
                v.hit = note.as_ref().and_then(|n| hits.of(n, self.place, self.time));
            }
        }
        if desk.enhanced {
            fall_in(&mut voices, &notes);
        }
        let whose = |c: usize, n: &Note| n.seat.map_or(c, |s| s.channel);
        let played: Vec<f32> = notes.iter().enumerate().filter_map(|(c, n)| Some((c, n.as_ref()?))).filter(|(c, n)| n.gain > 0.05 && n.tone > 0.0 && desk.heard.has(whose(*c, n))).map(|(_, n)| n.tone).collect();
        // Who plays each voice that has something to play.
        let mut who: Vec<usize> = notes.iter().enumerate().filter_map(|(c, n)| Some(whose(c, n.as_ref()?))).collect();
        // Those that only die away come after the others.
        let (mut notes, own) = (notes, voices.len());
        let mut left = Vec::with_capacity(self.tails.len());
        for t in self.tails.drain(..) {
            let Some(mut note) = t.voice.last.clone() else { continue };
            note.start = false;
            if t.over {
                note.gain = 0.0;
            }
            if let Sound::Pcm { now, then, .. } = &mut note.sound {
                (*now, *then) = (None, None);
            }
            who.push(whose(t.at, &note));
            left.push(t.at);
            voices.push(t.voice);
            notes.push(Some(note));
        }
        let mut plain = Vec::with_capacity(who.len());
        let time = self.time;
        // Where there is little to do, it takes longer to wake somebody up.
        if made == 0 || !desk.enhanced || self.over <= 2 && who.len() <= FEW {
            for (c, (v, note)) in voices.iter_mut().zip(notes).enumerate() {
                let Some(note) = note else { continue };
                plain.push(desk.voice(c, v, note, time, made, Some(&mut all).filter(|_| desk.heard.has(who[plain.len()]))));
            }
            self.voices = voices;
        } else {
            // The best quality is worth several cores, and so are many voices. Who shares with whom is always the same,
            // so that the sums come out the same to the last bit.
            let share = who.len().div_ceil(if who.len() <= FEW { 4 } else { HANDS }).max(1);
            let mut jobs: Vec<Vec<(usize, Voice, Note, bool)>> = Vec::new();
            let mut seats: Vec<Option<Voice>> = voices.into_iter().map(Some).collect();
            for (n, (c, note)) in notes.into_iter().enumerate().filter_map(|(c, n)| Some((c, n?))).enumerate() {
                if n % share == 0 {
                    jobs.push(Vec::with_capacity(share));
                }
                if let (Some(job), Some(v)) = (jobs.last_mut(), seats[c].take()) {
                    job.push((c, v, note, desk.heard.has(who[n])));
                }
            }
            let hands = self.hands.get_or_insert_with(|| Hands::new(HANDS - 1));
            for (part, mine) in hands.share(jobs.into_iter().map(|job| {
                let desk = desk.clone();
                move || {
                    let mut part = Buses::new(made, &desk);
                    let mine: Vec<_> = job.into_iter().map(|(c, mut v, note, heard)| {
                        let plain = desk.voice(c, &mut v, note, time, made, Some(&mut part).filter(|_| heard));
                        (c, v, plain)
                    }).collect();
                    (part, mine)
                }
            }).collect()) {
                all.add(part);
                for (c, v, p) in mine {
                    seats[c] = Some(v);
                    plain.push(p);
                }
            }
            self.voices = seats.into_iter().flatten().collect();
        }
        for (mut voice, at) in self.voices.split_off(own).into_iter().zip(left) {
            if voice.gain > 0.0 && voice.strand.as_ref().is_some_and(|s| !s.is_over()) {
                self.tails.push(Tail { at, voice, over: false });
            } else if !voice.beside.is_silent() {
                (voice.gain, voice.over) = (0.0, true);
                self.tails.push(Tail { at, voice, over: true });
            }
        }
        let Buses { mut sum, mut send, mut wood, mut walls } = all;
        for (now, late) in walls.iter_mut().zip(&mut self.late) {
            now.iter_mut().zip(late.iter()).for_each(|(n, l)| *n += l);
            *late = now.split_off(if desk.walls { made } else { 0 });
        }
        let mut own: Vec<[f32; 2]> = walls[0].iter().zip(&walls[1]).map(|(l, r)| [*l, *r]).collect();
        self.time += made as f64 / desk.rate;
        for scope in scopes.iter_mut() {
            scope.resize(scope.len() + n, 0.0);
        }
        for (channel, v) in who.iter().zip(&plain) {
            if let Some(scope) = scopes.get_mut(*channel) {
                let from = scope.len() - n;
                scope[from..].iter_mut().zip(v.iter().step_by(self.over)).for_each(|(s, v)| *s += v);
            }
        }
        let from = out.len();
        if desk.enhanced {
            for h in &mut self.halvers {
                for (h, bus) in h.iter_mut().zip([&mut sum, &mut send, &mut wood, &mut own]) {
                    let mut half = Vec::with_capacity(bus.len() / 2);
                    h.run(bus, &mut half);
                    *bus = half;
                }
            }
            let mut along = vec![[0.0f32; 2]; if self.strings.silent() { 0 } else { n }];
            self.strings.run(wood.iter().map(|w| w[1]), &played, &mut along);
            // They stand in the same room.
            for (a, (b, s)) in along.iter().zip(sum.iter_mut().zip(&mut send)) {
                *b = [b[0] + a[0], b[1] + a[1]];
                *s = [s[0] + a[0] * 0.5, s[1] + a[1] * 0.5];
            }
            let mut own = own.into_iter();
            for (i, (b, s)) in sum.iter_mut().zip(&send).enumerate() {
                let ring = if self.ring == 0.0 { [0.0; 2] } else { self.body.run(wood[i][0]).map(|r| r * self.ring) };
                // Strings and bodies are everywhere.
                let a = along.get(i).copied().unwrap_or_default();
                let placed = own.next().map(|own| [[(a[0] + ring[0]) * 0.5, (a[1] + ring[1]) * 0.5], own]);
                let wet = self.reverb.run_placed([s[0] + ring[0] * 0.5, s[1] + ring[1] * 0.5], placed);
                b[0] += ring[0] + wet[0] * self.room;
                b[1] += ring[1] + wet[1] * self.room;
            }
            // Bass belongs in the middle, whoever plays it. Here it only leaves the sides, so see `Together` for what has nothing in the middle.
            let speed = (std::f64::consts::TAU * BOTTOM * self.over as f64 / desk.rate) as f32;
            let air = 1.0 - (-std::f64::consts::TAU * 9000.0 * self.over as f64 / desk.rate).exp() as f32;
            for f in &mut sum {
                let (mid, mut side) = ((f[0] + f[1]) * 0.5, (f[0] - f[1]) * 0.5);
                for low in &mut self.apart {
                    *low += (side - *low) * speed;
                    side -= *low;
                }
                *f = [mid + side, mid - side];
                for (s, dull) in f.iter_mut().zip(&mut self.dull) {
                    *dull += (*s - *dull) * air;
                    *s += (*s - *dull) * AIR;
                }
            }
            self.bass.run(&mut sum);
            self.iron.run(&mut sum);
            self.eq.run(&mut sum);
            out.append(&mut sum);
        } else if desk.placed {
            out.append(&mut sum);
        } else {
            out.extend((0..n).map(|i| {
                let mut f = [0.0; 2];
                for (v, c) in plain.iter().zip(&who).filter(|(_, c)| desk.heard.has(**c)) {
                    let side = desk.sides[*c] * desk.width;
                    f[0] += v[i] * (1.0 - side);
                    f[1] += v[i] * (1.0 + side);
                }
                f.map(|s| s * desk.loud)
            }));
        }
        self.socket.run(&mut out[from..]);
    }

    /// Goes on by one tick of `n` frames unheard, so that everything is where it would have been.
    pub fn skip(&mut self, notes: Vec<Option<Note>>, n: usize) {
        self.skips = true;
        self.tick(notes, 0, &mut Vec::new(), &mut []);
        self.skips = false;
        let desk = &self.desk;
        let made = n * self.over;
        self.time += made as f64 / desk.rate;
        for (c, v) in self.voices.iter().enumerate() {
            self.instead.pass(c, v.speed / desk.rate * made as f64);
        }
        for v in self.voices.iter_mut().chain(self.tails.iter_mut().map(|t| &mut t.voice)) {
            let turns = v.tone.hz / desk.rate * made as f64;
            for (phase, ratio) in v.tone.phases.iter_mut().zip([1.0, desk.detune, 1.0 / desk.detune]) {
                *phase = (*phase + turns * ratio).fract();
            }
            for s in v.strand.iter_mut().chain(&mut v.half) {
                s.skip(v.speed / desk.rate * made as f64);
            }
            if let Some(c) = &mut v.copies {
                c.skip(v.speed / desk.rate * made as f64, made as f64 / desk.rate);
            }
            if v.noise_on > 0.0 {
                v.noise.iter_mut().for_each(|p| p.skip_on(made));
            }
            if let Some(m) = &mut v.movement {
                m.pass(made as f64 / desk.rate);
            }
            if let Some(c) = &mut v.variation {
                c.pass(made as f64 / desk.rate);
            }
        }
    }

    /// The end of skipping.
    pub fn arrive(&mut self) {
        for (c, v) in self.voices.iter_mut().enumerate() {
            let Some((note, looped, passed)) = self.instead.arrive(c) else { continue };
            let Some(old) = &mut v.strand else { continue };
            let then = looped.or(old.then.take());
            let there = |now, then| {
                let mut s = Strand::new(now, then, &self.desk.curve, v.speed / self.desk.rate, 0.0);
                s.skip(passed);
                s
            };
            if let Some(voices) = self.instead.voices(c) {
                v.copies = Some(Copies::apart(&voices, &self.desk.curve, [v.speed, self.desk.rate], c, self.time, passed));
            } else if let Some(c) = &mut v.copies {
                c.there(&note, then.as_ref(), &self.desk.curve, v.speed / self.desk.rate);
            }
            *old = there(note, then);
            v.half = self.instead.half(c).map(|(now, then)| there(now, then));
        }
    }
}

impl Voice {
    /// The next note begins as if there had been none.
    fn forget(&mut self) {
        (self.last, self.strand, self.half, self.copies, self.ladder, self.synth, self.over) = (None, None, None, None, None, None, false);
    }

    /// In the place where `old` is.
    fn stands_like(&mut self, old: &Self) {
        (self.who, self.side, self.pan, self.moved) = (old.who, old.side, old.pan, old.moved);
        (self.spot.depth, self.spot.dull) = (old.spot.depth, old.spot.dull);
    }
}

impl Desk {
    /// Finds out where the notes that begin are to be. `echoes` tells which of them are echoes, if anybody knows.
    fn seat(&self, voices: &mut [Voice], notes: &[Option<Note>], echoes: Option<&[u8]>) {
        for c in 0..voices.len() {
            let Some(note) = &notes[c] else { continue };
            let other = (note.struck || note.who != voices[c].who) && (!self.chairs.none() || echoes.is_some());
            if !note.start && !other {
                continue;
            }
            voices[c].who = note.who;
            let chair = self.chairs.of(note.who);
            if note.seat.is_none() && !self.chairs.none() {
                // One that is heard in two voices at the same time plays a chord, or its own echo. The composer spread
                // those between left and right, and there they stay.
                let alone = |c: usize| !voices.iter().zip(notes).enumerate().any(|(i, (v, n))| {
                    i != c && n.as_ref().is_some_and(|n| n.who == note.who && n.gain > 0.0 && (n.start || v.strand.as_ref().is_none_or(|s| !s.is_over())))
                });
                let side = chair.filter(|_| alone(c)).map_or(self.sides[c], |c| c.side);
                (voices[c].moved, voices[c].side) = (side != voices[c].side, side);
            }
            let voice = note.seat.map_or(c, |s| s.channel);
            if note.seat.is_some() || !self.chairs.none() || echoes.is_some() {
                let depth = chair.map_or(DEPTHS[voice % DEPTHS.len()], |c| c.depth);
                let times = echoes.map_or(0, |e| e[c]);
                (voices[c].spot.depth, voices[c].spot.dull) = (written::further(depth, times) * self.depth, written::duller(times) * self.depth);
            }
        }
    }

    /// Adds a voice to the sound for `n` samples from `time`, if it is heard, and returns it as it is alone.
    fn voice(&self, c: usize, v: &mut Voice, note: Note, time: f64, n: usize, mut to: Option<&mut Buses>) -> Vec<f32> {
        let mut plain = vec![0.0f32; n];
        let mut echoed = vec![0.0f32; if v.walls.is_some() { n } else { 0 }];
        // Never glide longer than a tick; the tail is one long block.
        let whole = (n as f32).min(self.rate as f32 * 0.021);
        let quick = self.rate as f32 * 0.0015;
        let old_tone = v.tone.clone();
        let old_morph = std::mem::replace(&mut v.morph, 1.0);
        let mut old_strand = None;
        let mut old_half = if matches!(note.sound, Sound::Pcm { .. }) { None } else { v.half.take() };
        // A sample begins, and not just goes on.
        let mut fresh = false;
        // Several voices have no straight sound that would go on.
        let apart = v.apart.is_some() || v.copies.as_ref().is_some_and(Copies::is_apart) && matches!(note.sound, Sound::Pcm { now: Some(_), .. });
        let mut old_copies = if note.start || apart || !matches!(note.sound, Sound::Pcm { .. }) { v.copies.take() } else { None };
        // It has nothing in common with what the voice played before.
        let anew = note.start || old_copies.is_some();
        // The filter that the old note goes out through, and the one of this.
        let mut old_ladder = v.ladder.filter(|_| anew);
        let own = note.seat.and_then(|s| s.filter).map(|f| Ladder::numbers(f, self.rate));
        // One that comes or goes in the middle of a note does so little by little.
        let had = v.ladder.filter(|_| !anew);
        let filter = own.or(had.map(|l| l.now));
        let comes = had.is_none() && !anew && v.last.is_some();
        let through = [if comes { 0.0f32 } else { 1.0 }, if own.is_some() { 1.0 } else { 0.0 }];
        v.ladder = filter.map(|now| had.unwrap_or(Ladder { now, state: [[0.0; 2]; 4] }));
        let (mut span, mut noise_on, mut speed) = ([1.0; 2], 0.0, v.speed);
        let (mut from_hz, mut hz) = (v.tone.hz, v.tone.hz);
        let was_silent = v.gain == 0.0;
        match &note.sound {
            Sound::Silence => {
                old_strand = v.strand.take();
                (v.tone.from, v.tone.to) = (self.silence.clone(), self.silence.clone());
            }
            Sound::Cycle { hz: new, from, to, span: s } => {
                old_strand = v.strand.take();
                (v.tone.from, v.tone.to, span, hz) = (from.clone(), to.clone(), *s, *new);
                v.morph = s[1];
                if note.start {
                    v.tone.phases = v.along.take().unwrap_or([0.0, 0.33, 0.67]);
                }
                let bend = self.enhanced && !note.start && from_hz > 0.0 && (hz / from_hz).log2().abs() < 0.9 / 12.0;
                if !bend {
                    from_hz = hz;
                }
                v.tone.hz = hz;
            }
            Sound::Noise { period, buffers } => {
                old_strand = v.strand.take();
                (v.tone.from, v.tone.to) = (self.silence.clone(), self.silence.clone());
                noise_on = 1.0;
                for (side, p) in v.noise.iter_mut().enumerate() {
                    p.period = *period;
                    if let Some(b) = buffers {
                        p.swap(b[side].clone());
                    }
                }
            }
            Sound::Pcm { speed: new, now, then, part, side, .. } => {
                let beside = |s: &Stretch| side.as_ref().map(|data| Stretch { data: data.clone(), ..*s });
                (v.tone.from, v.tone.to) = (self.silence.clone(), self.silence.clone());
                speed = *new;
                fresh = now.is_some();
                if let Some(now) = now {
                    let begin = |now: &Stretch, then: Option<Stretch>| Strand::new(now.clone(), then, &self.curve, speed / self.rate, *part);
                    old_strand = v.strand.replace(begin(now, then.clone()));
                    let old = old_copies.take().or_else(|| v.copies.take());
                    let much = if side.is_some() || v.other.is_some() { 0.0 } else { v.fuller };
                    if let Some(voices) = v.apart.take() {
                        v.copies = Some(Copies::apart(&voices, &self.curve, [speed, self.rate], c, time, *part));
                    } else if much > 0.02 || !anew && old.is_some() {
                        v.turn += 1;
                        let new = Copies::new(now, then.as_ref(), &self.curve, [speed, self.rate, f64::from(note.tone)], c, v.turn, much);
                        v.copies = Some(if let Some(old) = old.as_ref().filter(|_| !anew) { new.go_on(old) } else { new });
                    }
                    old_copies = old;
                    let other = v.other.take();
                    if other.is_some() || side.is_some() {
                        v.stereo = other.is_none();
                    }
                    let other = other.or_else(|| Some((beside(now)?, then.as_ref().and_then(beside))));
                    old_half = std::mem::replace(&mut v.half, other.map(|(now, then)| begin(&now, then)));
                } else if let Some(s) = &mut v.strand {
                    let place = |s: &Option<Stretch>| s.as_ref().map(|s| (Arc::as_ptr(&s.data).cast::<f32>(), s.start));
                    let new = place(&s.then) != place(then);
                    if new {
                        match &mut v.half {
                            // The key was let go, and both sides go on to another loop.
                            Some(half) if v.stereo && side.is_some() => half.then = then.as_ref().and_then(beside),
                            // The song goes on with something that the synthesizer does not play.
                            _ => old_half = v.half.take(),
                        }
                    }
                    s.then = then.clone();
                    if let Some(c) = &mut v.copies {
                        c.then(then.as_ref(), new);
                    }
                }
            }
            Sound::Synth(_) => {
                old_strand = v.strand.take();
                (v.tone.from, v.tone.to) = (self.silence.clone(), self.silence.clone());
            }
        }
        // A bent sample glides too, unless it has just begun.
        let bend = self.enhanced && !note.start && v.speed > 0.0 && (speed / v.speed).log2().abs() < 0.9 / 12.0;
        let from_speed = if bend { v.speed } else { speed };
        let old_speed = std::mem::replace(&mut v.speed, speed);
        let changed = note.start || old_morph < span[0] || !Arc::ptr_eq(&old_tone.to, &v.tone.from) || !Arc::ptr_eq(&old_tone.to, &v.tone.to);

        if let Some(m) = &mut v.movement {
            let same = |a: f64, b: f64| (a - b).abs() <= b * 1e-4;
            let holds = match &note.sound {
                Sound::Cycle { hz, from, to, .. } => !changed && Arc::ptr_eq(from, to) && same(*hz, old_tone.hz),
                Sound::Pcm { .. } => !fresh && same(speed, old_speed) && v.strand.as_ref().and_then(Strand::turns).is_some_and(|n| speed >= SLOWEST * n as f64),
                Sound::Synth(shot) => shot.holds() && matches!(&v.last, Some(Note { sound: Sound::Synth(last), .. }) if last.holds() && same(shot.hz, last.hz)),
                Sound::Noise { .. } | Sound::Silence => false,
            };
            // One that only dies away, as a string does, has the same colour all the way.
            let alike = v.last.as_ref().is_some_and(|l| l.seat.and_then(|s| s.filter) == note.seat.and_then(|s| s.filter) && note.gain < l.gain + 1e-4);
            m.tick(holds && alike && !note.start, time, n, if note.start || changed || fresh { quick } else { whole });
        }
        let hissing = v.noise_on > 0.0 || noise_on > 0.0;
        let copies = if self.enhanced { 2 } else { 1 };
        let mut hiss = vec![[0.0f32; 2]; if hissing { n } else { 0 }];
        for (side, p) in v.noise.iter_mut().enumerate().take(if hissing { copies } else { 0 }) {
            p.volume = 1.0;
            p.run(0.0, n as f64);
            p.read(n, |i, s| hiss[i][side] = s);
        }
        let mut synth = Vec::new();
        if let Sound::Synth(shot) = &note.sound {
            synth.resize(n, 0.0);
            v.synth.get_or_insert_with(|| Box::new(Fm::new(self.rate))).run(shot, &mut synth);
        }
        let mut old_variation = None;
        if note.start {
            old_variation = v.variation.take();
            v.variation = v.hit.take().map(|stroke| {
                let copies = if matches!(note.sound, Sound::Cycle { .. }) || v.copies.is_some() { 3 } else if v.half.is_some() { 2 } else { 1 };
                let made = |t: f64| synth.get((t * self.rate) as usize).copied().unwrap_or(0.0);
                let sound = beginning(&note.sound, |table, phase| read(table, phase));
                Variation::new(&stroke, copies, self.rate, |t| sound(t) + made(t))
            });
        }
        v.variation = v.variation.take().filter(|c| !c.is_over());
        let toned = [&old_tone.from, &old_tone.to, &v.tone.from, &v.tone.to].iter().any(|t| !Arc::ptr_eq(t, &self.silence));

        // Low notes stay near the middle and single; higher ones spread, each pitch in its own spot.
        let spread = smoothstep(90.0, 350.0, note.heard);
        let spot = if matches!(note.sound, Sound::Cycle { .. }) { 0.22 * ((12.0 * (note.heard.max(20.0) / 440.0).log2()).round() * 2.4).sin() } else { 0.0 };
        let near = if matches!(note.sound, Sound::Cycle { .. }) { 0.45 } else { 0.1 };
        let pan = if let Some(seat) = note.seat {
            // Where the composer wanted it. Width 0.6 is the usual one, and changes nothing.
            let width = self.width / 0.6;
            ((seat.pan + if self.enhanced { spot * 0.5 } else { 0.0 }) * width).clamp(-1.0, 1.0)
        } else if self.enhanced { ((v.side * 1.25 + spot) * self.width * (near + (1.0 - near) * spread)).clamp(-1.0, 1.0) } else { self.sides[c] * self.width };
        // What is far away is heard more by its echoes. Bass stays close.
        let sent = 0.55 + (1.3 * v.spot.depth + 1.2 * v.spot.dull) * spread;
        let wide = if self.enhanced { 0.5 * spread } else { 0.0 };
        let recorded = matches!(note.sound, Sound::Pcm { .. } | Sound::Synth(_));
        // Drums and speech are not instruments with a body.
        let ring = if matches!(note.sound, Sound::Cycle { .. }) { 1.0 } else { 0.0 };
        let along = if note.tone > 0.0 { note.seat.map_or(1.0, |s| s.after) } else { 0.0 };
        // Trackers use it as an effect too, and that may come as fast as they meant it.
        // An instrument that has its own place is there when it begins.
        let turn = if std::mem::take(&mut v.moved) { 1.0 } else if note.seat.is_some() && !self.enhanced { 2.0 } else { 4.0 };
        let louder = self.loud * note.seat.map_or(1.0, |s| s.after);
        let loud = [louder, if note.seat.is_some_and(|s| s.behind) { -louder } else { louder }];
        let outer = sent * note.seat.map_or(1.0, |s| s.after);
        let sharing = old_strand.is_some() && !note.start;
        // The usual width is that of the instrument, and with none at all both sides hear its left output.
        let apart = 2.0 * (self.width / 0.6).clamp(0.0, 1.0);
        let outputs = v.half.is_some();
        let [over, apart] = if v.stereo { [1.0 - apart * 0.5, 1.0 + apart * 0.5] } else { [0.0, apart] };

        // Composers have heard their songs with the glides of their tracker, and it hides the clicks of samples that do
        // not begin in silence.
        let ease = note.seat.and_then(|s| s.ease);
        // Trackers that mix themselves glide from tick to tick as well.
        let gain_len = if (self.enhanced || note.seat.is_some()) && !note.start && (note.gain - v.gain).abs() < 0.25 { whole } else { quick };
        // Otherwise a new note is there at once, while the old one fades underneath it.
        let begins = note.start || was_silent && fresh;
        let gain_from = if !begins { v.gain } else if ease.is_some() { 0.0 } else { note.gain };
        let glide = Glide::new(gain_from, note.gain, ease, gain_len, n, self.rate as f32);
        if to.is_none() {
            v.beside.hush();
        }
        let mut ghost = old_tone.phases;
        let several = v.copies.as_ref().is_some_and(Copies::is_apart);
        let manner: Manner = [if self.enhanced && recorded && !outputs && !several { 0.4 * spread } else { 0.0 }, wide, sent, outer, v.spot.depth, v.spot.dull, loud[0], loud[1], ring, along];
        // One that is silent has nothing left that could change.
        let before = v.manner.replace(manner).filter(|b| self.enhanced && !(was_silent && v.beside.is_silent()) && *b != manner);
        // On the way from the one to the other, for so many points, and where that ends.
        let way = (quick * 4.0).min(n as f32);
        let there: Manner = before.map_or(manner, |b| std::array::from_fn(|k| ramp(b[k], manner[k], n, way)));
        let widens = manner[0] > 0.0 || before.is_some_and(|b| b[0] > 0.0) || !v.beside.is_silent();
        if let Some(c) = &mut v.copies {
            c.tick(time, n, n as f64 / self.rate);
        }
        // The copies wander like the oscillators of an analogue synth, each voice at its own pace.
        let wander = |k: f64| (self.detune - 1.0) * 0.45 * (std::f64::consts::TAU * (time * (0.23 + 0.05 * c as f64) * k + 0.37 * c as f64)).sin();
        let ratios = [1.0, self.detune + wander(1.0), 1.0 / self.detune + wander(1.37)];
        let count = if self.enhanced { 3 } else { 1 };
        let read = |table: &[f32], phase: f64| match self.care {
            Care::Usual => read(table, phase),
            Care::Utmost => read_finely(table, phase),
        };
        // The old sound is heard for so many points.
        let goes = (0..n).take_while(|i| ((i + 1) as f32 / quick) < 1.0).count();
        for from in (0..n).step_by(PIECE) {
            let m = PIECE.min(n - from);
            let old = goes.saturating_sub(from).min(m);
            let t: Piece = std::array::from_fn(|j| ((from + j + 1) as f32 / quick).min(1.0));
            let gain: Piece = std::array::from_fn(|j| glide.at(from + j));
            // The sound itself and its copies on both sides, and the same of what goes.
            let (mut s, mut under) = ([[0.0; PIECE]; 3], [[0.0; PIECE]; 3]);
            // Half of what the right side lacks, and that of what fades. Whatever is done to the left one is done to it too.
            let (mut lacks, mut lacked): (Piece, Piece) = ([0.0; PIECE], [0.0; PIECE]);
            if toned {
                for j in 0..m {
                    let i = from + j;
                    let part = span[0] + (span[1] - span[0]) * ((i + 1) as f32 / n as f32);
                    for k in 0..count {
                        let phase = v.tone.phases[k];
                        let mut x = read(&v.tone.to, phase);
                        if part < 1.0 {
                            let o = read(&v.tone.from, phase);
                            x = o + (x - o) * part;
                        }
                        if changed && j < old {
                            let o = read(&old_tone.to, ghost[k]);
                            let f = if old_morph < 1.0 { read(&old_tone.from, ghost[k]) } else { o };
                            under[k][j] = f + (o - f) * old_morph;
                            x *= t[j];
                            ghost[k] = in_turn(ghost[k] + old_tone.hz / self.rate * ratios[k]);
                        }
                        s[k][j] = x;
                    }
                    let step = (from_hz + (hz - from_hz) * f64::from(((i + 1) as f32 / whole).min(1.0))) / self.rate;
                    for k in 0..3 {
                        v.tone.phases[k] = in_turn(v.tone.phases[k] + step * ratios[k]);
                    }
                }
            }
            if let Some(strand) = &mut v.strand {
                let steady = speed / self.rate;
                for j in 0..m {
                    let step = if from_speed == speed { steady } else { (from_speed + (speed - from_speed) * f64::from(((from + j + 1) as f32 / whole).min(1.0))) / self.rate };
                    if gain[j] == 0.0 {
                        strand.skip(step);
                        if let Some(half) = &mut v.half {
                            half.skip(step);
                        }
                        if let Some(c) = &mut v.copies {
                            c.skip(step, 0.0);
                        }
                        continue;
                    }
                    // The same note from somewhere else comes in as the old one goes.
                    let t = if sharing { t[j] } else { 1.0 };
                    if let Some(c) = &mut v.copies {
                        let both = c.next(&self.curve, step);
                        (s[1][j], s[2][j]) = (s[1][j] + both[0] * t, s[2][j] + both[1] * t);
                    }
                    if let Some(half) = &mut v.half {
                        lacks[j] = half.next(&self.curve, step) * t;
                    }
                    s[0][j] += strand.next(&self.curve, step) * t;
                }
            }
            if !synth.is_empty() {
                s[0].iter_mut().zip(&synth[from..from + m]).for_each(|(s, v)| *s += v);
            }
            let step = old_speed / self.rate;
            if let Some(strand) = &mut old_strand {
                under[0][..old].iter_mut().for_each(|u| *u += strand.next(&self.curve, step));
            }
            if let Some(c) = &mut old_copies {
                for j in 0..old {
                    let both = c.next(&self.curve, step);
                    (under[1][j], under[2][j]) = (under[1][j] + both[0], under[2][j] + both[1]);
                }
            }
            if let Some(half) = &mut old_half {
                lacked[..old].iter_mut().for_each(|l| *l += half.next(&self.curve, step));
            }
            // What is still the same note has only one filter to go through, which rings only once.
            if !anew {
                for (s, u) in s.iter_mut().chain([&mut lacks]).zip(under.iter_mut().chain([&mut lacked])) {
                    for j in 0..old {
                        s[j] += std::mem::take(&mut u[j]) * (1.0 - t[j]);
                    }
                }
            }
            if let (Some(ladder), Some(to)) = (&mut v.ladder, filter) {
                let copies = if toned || v.copies.is_some() { count } else { 1 };
                for j in 0..m {
                    let first = comes && from + j == 0;
                    let t = ((from + j + 1) as f64 / f64::from(if self.enhanced { whole } else { quick })).min(1.0);
                    let now = [0, 1].map(|k| ladder.now[k] + (to[k] - ladder.now[k]) * t);
                    let much = through[0] + (through[1] - through[0]) * smoothstep(0.0, 1.0, t as f32);
                    for (copy, s) in s.iter_mut().enumerate().take(copies) {
                        if first {
                            // As if it had been there, or it would swing first.
                            ladder.state[copy][1] = f64::from(s[j]);
                        }
                        let out = ladder.run(s[j], copy, now);
                        s[j] = if much < 1.0 { s[j] + (out - s[j]) * much } else { out };
                    }
                    if outputs {
                        if first {
                            ladder.state[BESIDE][1] = f64::from(lacks[j]);
                        }
                        lacks[j] += (ladder.run(lacks[j], BESIDE, now) - lacks[j]) * much;
                    }
                }
            }
            if let Some(c) = &mut v.variation {
                colour(c, &mut s, &mut lacks, m);
            }
            if let Some(c) = &mut old_variation {
                colour(c, &mut under, &mut lacked, old);
            }
            if let Some(moves) = v.movement.as_mut().filter(|_| !v.over) {
                moves.run(&mut s[0][..m], outputs.then_some(&mut lacks[..m]));
                if !outputs {
                    lacks = [0.0; PIECE];
                }
            }
            if let Some(ladder) = &mut old_ladder {
                for j in 0..old {
                    for (copy, s) in under.iter_mut().enumerate().take(if toned || old_copies.is_some() { count } else { 1 }) {
                        s[j] = ladder.run(s[j], copy, ladder.now);
                    }
                    if old_half.is_some() {
                        lacked[j] = ladder.run(lacked[j], BESIDE, ladder.now);
                    }
                }
            }
            // The old sound keeps its old volume while it goes.
            let old_gain = t.map(|t| v.gain * (1.0 - t));
            let mut noise = [[0.0; PIECE]; 2];
            if hissing {
                for (j, h) in hiss[from..from + m].iter().enumerate() {
                    let on = v.noise_on + (noise_on - v.noise_on) * t[j];
                    (noise[0][j], noise[1][j]) = (h[0] * on, h[if self.enhanced { 1 } else { 0 }] * on);
                }
            }
            for j in 0..PIECE {
                lacks[j] = lacks[j] * gain[j] + lacked[j] * old_gain[j];
            }
            // Alone it is heard in the middle.
            let middle = |is: bool, s: &[[f32; PIECE]; 3], j: usize| s[0][j] + if is { (s[1][j] + s[2][j]) * 0.5 } else { 0.0 };
            let went = old_copies.as_ref().is_some_and(Copies::is_apart);
            for (j, plain) in plain[from..from + m].iter_mut().enumerate() {
                *plain = (middle(several, &s, j) + noise[0][j]) * gain[j] + middle(went, &under, j) * old_gain[j] - if v.stereo { lacks[j] } else { 0.0 };
            }
            let Some(Buses { sum, send, wood, .. }) = to.as_deref_mut().filter(|_| self.placed) else { continue };
            // What the note brings with it.
            let mut brings = there.map(|b| [b; PIECE]);
            if let Some(b) = before {
                for (k, brings) in brings.iter_mut().enumerate() {
                    for (j, b_) in brings.iter_mut().enumerate().filter(|(j, _)| (from + j + 1) as f32 / way < 1.0) {
                        *b_ = ramp(b[k], manner[k], from + j, way);
                    }
                }
            }
            let [aside, wide, sent, outer, far, dull, left, right, ring, along] = &brings;
            let mut beside = [0.0; PIECE];
            if widens && v.over {
                (0..m).for_each(|j| beside[j] = aside[j] * v.beside.run_out());
            } else if widens {
                (0..m).for_each(|j| beside[j] = if aside[j] > 0.0 { plain[from + j] } else { 0.0 });
                v.beside.run(&mut beside[..m]);
                (0..m).for_each(|j| beside[j] *= aside[j]);
            }
            // The copies of a sample come with what the straight sound gives way by.
            for j in 0..m {
                let more = v.copies.as_mut().map_or([wide[j] * s[1][j], wide[j] * s[2][j]], |c| c.add(s[0][j], [s[1][j], s[2][j]]));
                let gone = old_copies.as_mut().map_or([wide[j] * under[1][j], wide[j] * under[2][j]], |c| c.leave(under[0][j], [under[1][j], under[2][j]]));
                let [a, b] = [0, 1].map(|side| (s[0][j] + more[side] + noise[side][j]) * gain[j] + (under[0][j] + gone[side]) * old_gain[j]);
                (s[1][j], s[2][j]) = (a + beside[j] - over * lacks[j], b - beside[j] - apart * lacks[j]);
            }
            if self.enhanced && self.punch != 0.0 {
                for j in 0..m {
                    let hit = 1.0 + self.punch * v.attack.run(plain[from + j], &self.pace);
                    (s[1][j], s[2][j]) = (s[1][j] * hit, s[2][j] * hit);
                }
            }
            for j in 0..m {
                let i = from + j;
                v.spot.turn(ramp(v.pan, pan, i, quick * turn));
                (v.spot.depth, v.spot.dull) = (far[j], dull[j]);
                let mut dry = [s[1][j], s[2][j]];
                if self.enhanced {
                    dry = [self.stage.run(dry[0], &mut v.track[0]), self.stage.run(dry[1], &mut v.track[1])];
                    let middle = (dry[0] + dry[1]) * 0.5 * self.loud;
                    if let Some(w) = wood.get_mut(i) {
                        *w = [w[0] + middle * ring[j], w[1] + middle * along[j]];
                    }
                    if let Some(e) = echoed.get_mut(i) {
                        *e = middle * outer[j];
                    }
                }
                let y = v.spot.run(dry);
                let round = (left[j] - right[j]) * 0.5;
                let low = if self.enhanced && (round != 0.0 || v.together.sounds()) { v.together.run((y[0] + y[1]) * 0.5, self.bottom) * round } else { 0.0 };
                let y = [y[0] * left[j] + low, y[1] * right[j] + low];
                sum[i] = [sum[i][0] + y[0], sum[i][1] + y[1]];
                if self.enhanced {
                    send[i] = [send[i][0] + y[0] * sent[j], send[i][1] + y[1] * sent[j]];
                }
            }
        }
        if let (Some(w), Some(Buses { walls, .. })) = (&mut v.walls, to) {
            w.send(&echoed, pan, v.spot.depth, walls);
        }
        v.ladder = v.ladder.zip(own).map(|(l, now)| Ladder { now, ..l });
        v.noise_on = noise_on;
        v.gain = note.gain;
        v.pan = pan;
        v.last = Some(note);
        plain
    }
}

const _: () = assert!(TABLE.is_power_of_two());

#[cfg(test)]
mod tests {
    use super::super::front::Seat;
    use super::*;

    /// Its ringing was once heard twice at the beginning of every tick, which clicked.
    #[test]
    fn a_filter_that_moves_does_not_click() {
        let table: Table = (0..silence().len()).map(|i| (std::f64::consts::TAU * i as f64 / TABLE as f64).sin() as f32).collect();
        let grade = super::super::Quality::Live.grade(48_000);
        let mut m = Modern::new(Mode::Clean, &grade, &Options::default(), &[0.0], None);
        let (mut out, mut ends) = (Vec::new(), Vec::new());
        for i in 0..60 {
            // It opens and closes again, and is gone and comes back.
            let filter = (i % 20 < 14).then_some([400.0 * 1.12f32.powi(if i % 20 < 7 { i % 20 } else { 14 - i % 20 }), 4.0]);
            let seat = Seat { channel: 0, pan: 0.0, behind: false, after: 1.0, filter, ease: None };
            let sound = Sound::Cycle { hz: 110.0, from: table.clone(), to: table.clone(), span: [1.0; 2] };
            m.tick(vec![Some(Note { heard: 110.0, tone: 110.0, gain: 1.0, start: i == 0, sound, seat: Some(seat), who: 1, struck: false })], 960, &mut out, &mut []);
            ends.push(out.len());
        }
        let bends: Vec<f32> = out.windows(3).map(|w| (w[2][0] - 2.0 * w[1][0] + w[0][0]).abs()).collect();
        let most = |r: std::ops::Range<usize>| bends[r].iter().copied().fold(0.0, f32::max);
        let quiet = most(700..950);
        let worst = ends[1..59].iter().map(|e| most(e - 20..e + 200)).fold(0.0, f32::max);
        assert!(quiet > 0.0 && worst < 4.0 * quiet, "{worst} against {quiet}");
    }

    /// Wherever a composer put it. Impulse Tracker has surround, where one side is turned round, and the bass of "DuClare Chateau" was
    /// played like that: in Enhanced all bass goes to the middle, and there the two sides were silence. 17 dB were missing.
    #[test]
    fn bass_is_as_strong_from_everywhere() {
        let table: Table = (0..silence().len()).map(|i| (std::f64::consts::TAU * i as f64 / TABLE as f64).sin() as f32).collect();
        let grade = super::super::Quality::Live.grade(48_000);
        // `round` tells for each tick whether one side is turned round.
        let play = |hz: f64, pan: f32, o: &Options, round: &dyn Fn(usize) -> bool| {
            let (mut m, mut out) = (Modern::new(Mode::Enhanced, &grade, o, &[0.0], None), Vec::new());
            for i in 0..50 {
                let seat = Seat { channel: 0, pan, behind: round(i), after: 1.0, filter: None, ease: None };
                let sound = Sound::Cycle { hz, from: table.clone(), to: table.clone(), span: [1.0; 2] };
                m.tick(vec![Some(Note { heard: hz as f32, tone: hz as f32, gain: 0.5, start: i == 0, sound, seat: Some(seat), who: 1, struck: false })], 960, &mut out, &mut []);
            }
            out
        };
        let dry = Options { room: 0.0, depth: 0.0, variation: false, placed: false, movement: false, ..Options::default() };
        for (name, o) in [("dry", dry), ("as it is at first", Options::default()), ("with all of it", Options { room: 1.0, depth: 0.7, punch: 0.4, bass: 0.3, body: 0.3, stage: super::super::Stage::Tape, ..Options::default() })] {
            for hz in [41.0, 62.0, 98.0, 139.0, 196.0, 311.0] {
                let power = |x: Vec<[f32; 2]>| 10.0 * (x[9600..].iter().map(|f| f64::from(f[0] * f[0] + f[1] * f[1])).sum::<f64>() / (x.len() - 9600) as f64).log10();
                let middle = power(play(hz, 0.0, &o, &|_| false));
                let (side, round) = (power(play(hz, 1.0, &o, &|_| false)) - middle, power(play(hz, 0.0, &o, &|_| true)) - middle);
                println!("{name}, {hz} Hz: {side:+.1} dB from one side, {round:+.1} dB from all around");
                // One that stood at one side has half of its power in the middle. The copies are a little out of tune, so it is never the
                // same twice.
                assert!(side > -4.0 && round.abs() < 2.5, "{name}, {hz} Hz: {side:+.1} dB from one side, {round:+.1} dB from all around");
            }
        }
        // And it may come and go in the middle of a note. The side that turns round bends by that, which lies 65 dB below the tone. What is
        // added in the middle has to be softer.
        let moves = play(98.0, 0.0, &dry, &|i| i / 10 % 2 == 0);
        let [still, turns] = [0, 1].map(|side| moves[9600..].windows(3).map(|w| (w[2][side] - 2.0 * w[1][side] + w[0][side]).abs()).fold(0.0, f32::max));
        assert!(still < turns, "{still} against {turns}");
    }

    /// Deep notes come from the middle, where one could take away the other.
    #[test]
    fn who_joins_in_does_not_take_the_bass_away() {
        let table: Table = (0..silence().len()).map(|i| (std::f64::consts::TAU * i as f64 / TABLE as f64).sin() as f32).collect();
        let grade = super::super::Quality::Live.grade(48_000);
        for hz in [81.3, 83.9, 85.3, 88.1] {
            let level = |who: u32| {
                let o = Options { room: 0.0, variation: false, placed: false, movement: false, ..Options::default() };
                let mut m = Modern::new(Mode::Enhanced, &grade, &o, &[-1.0, 1.0], None);
                let mut out = Vec::new();
                let mut begins = 0;
                for i in 0..40 {
                    let note = |who, start, gain| Some(Note { heard: hz as f32, tone: hz as f32, gain, start, sound: Sound::Cycle { hz, from: table.clone(), to: table.clone(), span: [1.0; 2] }, seat: None, who, struck: false });
                    begins = if i == 20 { out.len() } else { begins };
                    m.tick(vec![note(1, i == 0, 0.5), if i < 20 { note(5, i == 0, 0.0) } else { note(who, i == 20, 0.5) }], 960, &mut out, &mut []);
                }
                let power = |x: &[[f32; 2]]| x.iter().map(|x| f64::from((x[0] + x[1]).powi(2))).sum::<f64>() / x.len() as f64;
                10.0 * (power(&out[begins + 4800..]) / power(&out[4800..begins])).log10()
            };
            let (same, other) = (level(1), level(2));
            println!("{hz} Hz: {same:+.1} dB when another joins in, {other:+.1} by chance");
            assert!((5.0..6.5).contains(&same) && (hz != 81.3 || other < -3.0));
        }
    }

    #[test]
    fn a_glide_arrives_the_way_its_tracker_does() {
        for (ease, half) in [(Some(Ease::Line(0.005)), Some(120)), (Some(Ease::Curve(0.0028)), Some(93)), (Some(Ease::Double(0.0004)), None), (None, Some(36))] {
            for (from, to) in [(0.0f32, 0.8f32), (0.8, 0.0), (0.5, 0.5), (0.2, 0.6)] {
                let g = Glide::new(from, to, ease, 72.0, 960, 48_000.0);
                let all: Vec<f32> = (0..960).map(|i| g.at(i)).collect();
                assert!((all[959] - to).abs() < 1e-5 && all.iter().all(|v| (0.0..=0.8).contains(v)));
                assert!(all.windows(2).all(|w| (w[1] - w[0]) * (to - from) >= 0.0));
                assert!(half.is_none_or(|h| (all[h] - (from + to) / 2.0).abs() < 0.02), "{ease:?} {from} {to}");
            }
        }
        // A tick that is shorter than the glide.
        assert_eq!(Glide::new(0.0, 1.0, Some(Ease::Line(0.005)), 72.0, 100, 48_000.0).at(99), 1.0);
    }

    #[test]
    fn filters_add_no_noise() {
        for hz in [130.0, 1000.0, 8000.0] {
            let rate = 384_000.0;
            let off = super::super::dsp::tests::rounding(rate, |x| {
                let now = Ladder::numbers([hz, 4.0], rate);
                let mut l = Ladder { now, state: [[0.0; 2]; 4] };
                x.iter().map(|&x| l.run(x, 0, now)).collect()
            });
            assert!(off < -135.0, "{hz} Hz: {off}");
        }
    }
}
