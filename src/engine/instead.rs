//! Notes that a synthesizer plays instead of a sample, in every format alike.
//!
//! The front hands over the sample and who could play it. Here it is seen how the note differs from what the composer
//! usually did with that instrument, for there the sample is as it was meant, and the synthesizer plays the rest as an
//! instrument would.
use super::front::{Note, Sound, Stretch};
use super::fuller;
use super::many::{self, Many, Place};
use super::poly;
use super::rebuilt;
use super::struck::Struck;
use super::tones::{self, Freely, Fresh, Opens, Tones};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// How much of the way the speed of a note follows its pitch, where a sample goes all of it.
const FOLLOW: f64 = 0.25;
/// How much stronger overtones get for each octave above the first, in dB: for each octave that a note is lower, and from the softest
/// to the usual note. Both together make no note darker than the sample, or what stays behind the others would lie under a blanket.
/// And how a note begins does not tell how strong it gets: many pads begin with nothing and grow.
const DEEPER: f64 = 1.2;
const TOUCH: f64 = 3.0;
/// The same by chance, one note after the other.
const CHANCE: [f64; 4] = [0.0, 0.45, 0.1, 0.2];
/// Seconds until a note is gone after the key was let go.
const RING: f64 = 0.35;
/// How far from the usual a note may be, in half tones and in strength, and the steps in which it gets brighter, in dB.
const REACH: f64 = 24.0;
const STRONG: f32 = 1.25;
const STEP: f64 = 0.1875;
/// Points of all the notes that are kept, more or less.
const KEPT: usize = 6_000_000;

/// Plays notes of its own with a sound, `up` times as fine as the sample.
pub struct Synth {
    up: usize,
    from: From,
    /// The sample it was made from, and what that goes on with.
    sample: Option<(Box<[f32]>, Option<Box<[f32]>>)>,
    /// See `room`.
    room: OnceLock<f32>,
}

enum From {
    /// It is known by the numbers of the chip that made it.
    Numbers(rebuilt::Synth),
    /// It is known from a synthesizer that has two outputs.
    Poly800(poly::Synth),
    /// It was taken apart into its overtones. The second tells how it gets more of them, for those who want that, if it is thin, and
    /// the third who plays it, if that is several voices.
    Tones(Box<Tones>, OnceLock<Option<Opens>>, OnceLock<Option<Many>>, Mutex<Notes>),
}

/// By half tones above the usual, strength and turn, by its half tone if it has more overtones, and whether several voices play it.
type Notes = HashMap<(i8, u8, u8, Option<i16>, bool), Kept>;

/// A note, where its loop begins, and the same for what each of its voices plays.
#[derive(Clone)]
struct Kept(Arc<[f32]>, usize, Option<(Arc<[f32]>, Arc<[Place]>)>);

/// What is to be done to the sounds of a synthesizer.
#[derive(Debug, Clone, Copy, Default)]
struct Wish {
    /// Thin ones get more voices and more overtones.
    fuller: bool,
    /// Those that have several voices get each of them by itself.
    voices: bool,
}

/// Half of what the right output lacks of the left one, and the loop it goes on with.
pub type Half = (Stretch, Option<Stretch>);

/// The voices of a note, that come when its stroke is over: what each of them plays, the loop that goes on with, and who they are.
#[derive(Clone)]
pub struct Voices {
    pub now: Stretch,
    pub then: Option<Stretch>,
    pub places: Arc<[Place]>,
}

/// What is played instead of a sample.
struct Made {
    note: Stretch,
    looped: Option<Stretch>,
    /// If the synthesizer has two outputs. Then `note` is the left one.
    half: Option<Half>,
    /// If several voices play it. Then `note` is only its stroke, and what is no tone in it.
    voices: Option<Voices>,
}

impl Synth {
    /// For a sample with `up` times as many points in `made`, see `tones::take_apart`. If those have no hiss in the loop, `fresh` is
    /// what to lay over it.
    pub fn of(x: &[f32], looped: Option<&[f32]>, made: &[f32], up: usize, fresh: impl FnOnce(&Tones) -> Option<Fresh>) -> Option<Self> {
        tones::take_apart(x, looped, made, up).map(|t| (fresh(&t), t)).map(|(fresh, t)| Self::by(up, From::Tones(Box::new(t.with(fresh)), OnceLock::new(), OnceLock::new(), Mutex::default())))
    }

    /// A note and its loop, as `play` would have them.
    #[cfg(test)]
    pub fn whole(&self, speed: f64, higher: f64, touch: f32, turn: u32) -> (Stretch, Option<Stretch>) {
        let m = self.note(speed, higher, touch, turn, Wish::default());
        (m.note, m.looped)
    }

    /// The points of a note.
    #[cfg(test)]
    pub fn usually(&self, speed: f64, higher: f64, touch: f32) -> Arc<[f32]> {
        self.note(speed, higher, touch, 0, Wish::default()).note.data
    }

    /// Whether it changes at all where thin sounds are made fuller.
    #[cfg(test)]
    pub fn thin(&self) -> bool {
        self.room() > 0.0
    }

    /// What it is played by, for whoever looks.
    #[cfg(test)]
    pub fn colour(&self) -> String {
        match &self.from {
            From::Numbers(_) => "by numbers".to_owned(),
            From::Poly800(_) => "Poly-800".to_owned(),
            From::Tones(t, ..) => format!("restless {:.2}, {}, then {}", t.restless(), t.colour(), self.opens().map_or("the same".to_owned(), |o| t.fuller(o, 440.0).colour())),
        }
    }

    #[cfg(test)]
    pub fn known(&self) -> bool {
        matches!(self.from, From::Numbers(_))
    }

    fn by(up: usize, from: From) -> Self {
        Self { up, from, sample: None, room: OnceLock::new() }
    }

    /// Tells what the sample was before anything was made of it.
    pub fn from_sample(self, x: &[f32], looped: Option<&[f32]>) -> Self {
        Self { sample: Some((x.into(), looped.map(Into::into))), ..self }
    }

    pub fn numbers(synth: rebuilt::Synth, up: usize) -> Self {
        Self::by(up, From::Numbers(synth))
    }

    pub fn poly_800(synth: poly::Synth, up: usize) -> Self {
        Self::by(up, From::Poly800(synth))
    }

    /// How it gets more overtones, if it is thin.
    fn opens(&self) -> Option<&Opens> {
        let From::Tones(tones, opens, ..) = &self.from else { return None };
        opens.get_or_init(|| tones.opens()).as_ref()
    }

    /// Who plays it, if that is several voices.
    pub fn many(&self) -> Option<&Many> {
        let From::Tones(tones, _, many, _) = &self.from else { return None };
        let (x, looped) = self.sample.as_ref()?;
        many.get_or_init(|| many::several(x, looped.as_deref()).map(|s| tones.many(s))).as_ref()
    }

    /// How much room there is for more voices that play the same, 0..=1.
    pub fn room(&self) -> f32 {
        *self.room.get_or_init(|| match &self.from {
            From::Numbers(_) => 1.0,
            // It has two oscillators and a chorus.
            From::Poly800(_) => 0.0,
            From::Tones(t, ..) => self.opens().map_or(0.0, |_| t.thin() * fuller::share(t.above_first())),
        })
    }

    /// A note and the loop it goes on with. `speed` is points of the sample per second, `higher` how many times higher it is
    /// than usual, `touch` how strong against the usual, and `turn` counts them.
    fn note(&self, speed: f64, higher: f64, touch: f32, turn: u32, wish: Wish) -> Made {
        let many = self.many().filter(|_| wish.voices);
        let opens = self.opens().filter(|_| wish.fuller && many.is_none());
        let (tones, made) = match &self.from {
            From::Numbers(s) => return Made { note: s.note(speed, touch.min(1.0), turn), looped: None, half: None, voices: None },
            // It does not feel how hard a key is struck. Its notes are as loud as the song plays them, and no darker.
            From::Poly800(s) => {
                let (one, half, first) = s.note(speed, higher, turn);
                let parts = |data: Arc<[f32]>| {
                    let looped = (first < data.len()).then(|| Stretch { data: data.clone(), start: first, len: data.len() - first });
                    (Stretch { start: 0, len: first, data }, looped)
                };
                let (note, looped) = parts(one);
                return Made { note, looped, half: Some(parts(half)), voices: None };
            }
            From::Tones(tones, .., made) => (tones, made),
        };
        let tone = (12.0 * higher.log2()).round().clamp(-REACH, REACH) as i8;
        // A soft note that is low as well is as bright as the sample: the one takes what the other gives.
        let octaves = f64::from(tone) / 12.0;
        let bright = ((TOUCH * f64::from(touch.clamp(0.0, STRONG) - 1.0) - DEEPER * octaves).max(0.0) / STEP).round() as u8;
        let turn = turn as usize % CHANCE.len();
        let made = || made.lock().unwrap_or_else(|e| e.into_inner());
        // To the next half tone, so that a note is the same whoever plays it first.
        let high = (opens.is_some() || many.is_some()).then(|| (12.0 * (speed * self.up as f64 / tones.period() / 440.0).log2()).round() as i16);
        let key = (tone, bright, turn as u8, high, many.is_some());
        let known = made().get(&key).cloned();
        // Somebody else may want another one meanwhile.
        let Kept(data, first, voices) = known.unwrap_or_else(|| {
            let how = Freely {
                // What is struck once more on its way does that when the sample does, whatever its pitch.
                hurry: if tones.again { 1.0 } else { ((FOLLOW - 1.0) * octaves).exp2() },
                tilt: STEP * f64::from(bright) + CHANCE[turn],
                ring: RING * speed.clamp(1000.0, 60_000.0) * self.up as f64,
            };
            let rate = speed * self.up as f64;
            let new = if let Some(many) = many {
                let s = tones.several(many, &how, rate, turn as u64);
                Kept(s.note.into(), s.first, Some((s.one.into(), s.places.into())))
            } else {
                let more = opens.zip(high).map(|(o, h)| tones.fuller(o, 440.0 * (f64::from(h) / 12.0).exp2()));
                let (note, first) = more.as_ref().unwrap_or(tones).note(&how);
                Kept(note.into(), first, None)
            };
            let mut made = made();
            if made.values().map(|n| n.0.len() + n.2.as_ref().map_or(0, |v| v.0.len())).sum::<usize>() > KEPT {
                made.clear();
            }
            made.entry(key).or_insert(new).clone()
        });
        let parts = |data: &Arc<[f32]>| {
            let looped = (first < data.len() && tones.loops()).then(|| Stretch { data: data.clone(), start: first, len: data.len() - first });
            (Stretch { start: 0, len: if tones.loops() { first } else { data.len() }, data: data.clone() }, looped)
        };
        let (note, mut looped) = parts(&data);
        // New hiss takes seconds to come round, and all notes have the same. So it is not kept with each of them. Of several voices none
        // has it, for it is not theirs.
        if let Some(long) = looped.as_ref().and_then(|_| tones.freshened(&data[first..])) {
            looped = Some(Stretch { start: 0, len: long.len(), data: long.into() });
        }
        let voices = voices.map(|(one, places)| { let (now, then) = parts(&one); Voices { now, then, places } });
        Made { note, looped, half: None, voices }
    }
}

/// More than most songs have.
const MOST: usize = 48;

/// How high and how loud the instruments of a song usually are, those that play most first.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Usual([(u32, f32, f32); MOST]);

impl Default for Usual {
    fn default() -> Self {
        Self([(0, 0.0, 0.0); MOST])
    }
}

impl Usual {
    /// How much higher and stronger than usual a note is, both as factors. Nothing is unusual for one that is not known.
    fn of(&self, who: u32, speed: f64, gain: f32) -> (f64, f32) {
        let known = self.0.iter().take_while(|u| u.0 != 0).find(|u| u.0 == who);
        known.map_or((1.0, 1.0), |u| (speed / f64::from(u.1), gain / u.2))
    }
}

/// Listens to all notes before the song is heard.
#[derive(Default)]
pub struct Counter(HashMap<u32, [Vec<f32>; 2]>);

impl Counter {
    /// `finer` is how many points there are for each of a sample's.
    pub fn hear(&mut self, notes: &[Option<Note>], finer: f64) {
        for n in notes.iter().flatten().filter(|n| n.gain > 0.0 && n.who != 0) {
            if let Sound::Pcm { speed, now: Some(_), .. } = &n.sound && *speed > 0.0 {
                let [speeds, gains] = self.0.entry(n.who).or_default();
                speeds.push((speed / finer) as f32);
                gains.push(n.gain);
            }
        }
    }

    pub fn read(self) -> Usual {
        let middle = |mut v: Vec<f32>| {
            v.sort_by(f32::total_cmp);
            v[v.len() / 2]
        };
        let mut all: Vec<_> = self.0.into_iter().map(|(who, [speeds, gains])| (speeds.len(), (who, middle(speeds), middle(gains)))).collect();
        // Always in the same order.
        all.sort_by_key(|(n, u)| (std::cmp::Reverse(*n), u.0));
        let mut usual = Usual::default();
        usual.0.iter_mut().zip(all).for_each(|(u, (_, a))| *u = a);
        usual
    }
}

#[derive(Default, Clone)]
struct Hand {
    /// Notes that it has played.
    turn: u32,
    /// The loop of the sample, and that of the note which is played instead.
    looped: Option<(Stretch, Stretch)>,
    late: Option<Late>,
    /// The other output of the synthesizer, for a note that has just begun.
    half: Option<Half>,
    /// The same for its voices.
    voices: Option<Voices>,
    /// Its last note was one of these, and no sample.
    plays: bool,
    /// See `Instead::room`.
    room: f32,
}

/// A note that began while the song was being skipped. It takes a while to make one, and most of them are over before
/// anybody listens again. Until then the sample stands in for it.
#[derive(Clone)]
struct Late {
    synth: Arc<Synth>,
    speed: f64,
    higher: f64,
    touch: f32,
    turn: u32,
    wish: Wish,
    /// The loop of the sample, for as long as the song wants no other.
    then: Option<Stretch>,
    /// Points that have gone by.
    passed: f64,
}

fn same(a: &Stretch, b: &Stretch) -> bool {
    Arc::ptr_eq(&a.data, &b.data) && (a.start, a.len) == (b.start, b.len)
}

/// Plays them.
#[derive(Default)]
pub struct Instead {
    usual: Usual,
    hands: Vec<Hand>,
    /// What is to be done to its sounds, but not to those of these.
    wish: Wish,
    struck: Struck,
    /// The room of the samples that a synthesizer has played, by where they lie. One that is played from the middle is still a
    /// sample, and it has to be treated like the others.
    known: HashMap<usize, f32>,
}

impl Instead {
    pub fn new(usual: Usual, struck: Struck, fuller: bool, voices: bool) -> Self {
        Self { usual, hands: Vec::new(), wish: Wish { fuller, voices }, struck, known: HashMap::new() }
    }

    /// `skips` if nobody hears them; then `pass` has to follow, and in the end `arrive`.
    pub fn play(&mut self, notes: &mut [Option<Note>], skips: bool) {
        self.hands.resize(self.hands.len().max(notes.len()), Hand::default());
        for (hand, note) in self.hands.iter_mut().zip(notes) {
            (hand.half, hand.voices) = (None, None);
            let Some(Note { who, gain, sound: Sound::Pcm { speed, now, then, own, part, side }, .. }) = note else {
                (hand.looped, hand.late, hand.plays) = (None, None, false);
                continue;
            };
            if let Some(l) = &mut hand.late {
                l.then = l.then.take().filter(|t| then.as_ref().is_some_and(|n| same(n, t)));
            }
            if let Some(now) = now {
                (hand.looped, hand.late, hand.plays) = (None, None, own.is_some());
                let wish = if self.struck.has(*who) { Wish::default() } else { self.wish };
                let place = Arc::as_ptr(&now.data).cast::<f32>() as usize;
                hand.room = if !wish.fuller || wish.voices && own.as_ref().is_some_and(|s| s.many().is_some()) { 0.0 } else if let Some(synth) = own { *self.known.entry(place).or_insert_with(|| synth.room()) } else { self.known.get(&place).copied().unwrap_or_default() };
                let Some(synth) = own else { continue };
                let speed = *speed / synth.up as f64;
                let (higher, touch) = self.usual.of(*who, speed, *gain);
                let turn = hand.turn;
                hand.turn = turn.wrapping_add(1);
                if skips {
                    hand.late = Some(Late { synth: synth.clone(), speed, higher, touch, turn, wish, then: then.clone(), passed: *part });
                    continue;
                }
                let Made { note, looped, half, voices } = synth.note(speed, higher, touch, turn, wish);
                (*now, hand.half, hand.voices) = (note, half, voices);
                hand.looped = then.clone().zip(looped);
            }
            if hand.plays {
                *side = None;
            }
            if let Some((plain, new)) = &hand.looped {
                // Until the song gives it something else to go on with.
                match then {
                    Some(t) if same(t, plain) => *then = Some(new.clone()),
                    _ => hand.looped = None,
                }
            }
        }
    }

    /// Whether what a voice plays now comes from here.
    pub fn plays(&self, voice: usize) -> bool {
        self.hands.get(voice).is_some_and(|h| h.plays)
    }

    /// How much room the sound of a voice has for more voices that play the same, 0..=1.
    pub fn room(&self, voice: usize) -> f32 {
        self.hands.get(voice).map_or(0.0, |h| h.room)
    }

    /// The other output of the note that has just begun, or was arrived at, if it has one.
    pub fn half(&mut self, voice: usize) -> Option<Half> {
        self.hands.get_mut(voice)?.half.take()
    }

    /// The voices of that note, if it has several.
    pub fn voices(&mut self, voice: usize) -> Option<Voices> {
        self.hands.get_mut(voice)?.voices.take()
    }

    /// So many points of this voice's sample are skipped.
    pub fn pass(&mut self, voice: usize, points: f64) {
        if let Some(l) = self.hands.get_mut(voice).and_then(|h| h.late.as_mut()) {
            l.passed += points;
        }
    }

    /// Somebody listens again: the note that this voice should be in the middle of, the loop it goes on with if the song
    /// gave it no other, and how far it has got.
    pub fn arrive(&mut self, voice: usize) -> Option<(Stretch, Option<Stretch>, f64)> {
        let hand = self.hands.get_mut(voice)?;
        let l = hand.late.take()?;
        let Made { note, looped, half, voices } = l.synth.note(l.speed, l.higher, l.touch, l.turn, l.wish);
        (hand.half, hand.voices) = (half, voices);
        hand.looped = l.then.zip(looped);
        Some((note, hand.looped.as_ref().map(|l| l.1.clone()), l.passed))
    }
}

#[cfg(test)]
pub mod tests {
    use super::super::restore::{More, Top, restore};
    use super::*;

    fn note(who: u32, gain: f32, speed: f64, now: Option<Stretch>, then: Option<Stretch>, own: Option<Arc<Synth>>) -> Option<Note> {
        Some(Note { heard: 200.0, tone: 200.0, gain, start: now.is_some(), sound: Sound::Pcm { speed, now, then, part: 0.0, own, side: None }, seat: None, who, struck: false })
    }

    fn sounds(n: &Option<Note>) -> (Option<&Stretch>, Option<&Stretch>) {
        let Some(Note { sound: Sound::Pcm { now, then, .. }, .. }) = n else { panic!() };
        (now.as_ref(), then.as_ref())
    }

    /// Where a sound has, for half a thousandth of a second, far more of what is highest than even the sharpest of what is around
    /// it, and how many times as much: clicks. A deep and bright tone has a sharp point in each turn, and that is none. `step` is
    /// how many of its points go by in one of 48,000 a second, and less than `far` times is no click. What it begins and ends with
    /// is its own business.
    pub fn clicks(y: &[f32], step: f64, far: f32) -> Vec<(usize, f32)> {
        const PART: usize = 24;
        const AROUND: usize = 100;
        /// So much of what is around it is less sharp.
        const MOST: f32 = 0.95;
        const EDGE: usize = 4;
        // The middle of all that goes by meanwhile, also of parts of points.
        let sums: Vec<f64> = std::iter::once(0.0).chain(y.iter().scan(0.0, |all, v| { *all += f64::from(*v); Some(*all) })).collect();
        let until = |t: f64| sums[t as usize] + (sums[t as usize + 1] - sums[t as usize]) * t.fract();
        let heard: Vec<f32> = (0..((y.len() as f64 - 2.0) / step).max(0.0) as usize).map(|i| ((until((i + 1) as f64 * step) - until(i as f64 * step)) / step) as f32).collect();
        let loud = (heard.iter().map(|v| v * v).sum::<f32>() / heard.len().max(1) as f32).sqrt();
        let high: Vec<f32> = heard.windows(4).map(|w| (w[3] - 3.0 * w[2] + 3.0 * w[1] - w[0]).powi(2)).collect();
        let parts: Vec<f32> = high.chunks(PART).map(|p| (p.iter().sum::<f32>() / PART as f32).sqrt()).collect();
        let mut all: Vec<(usize, f32)> = Vec::new();
        for (i, p) in parts.iter().enumerate().take(parts.len().saturating_sub(EDGE)).skip(EDGE) {
            let mut near = parts[i.saturating_sub(AROUND)..(i + AROUND + 1).min(parts.len())].to_vec();
            near.sort_by(f32::total_cmp);
            let more = p / (near[(near.len() as f32 * MOST) as usize] + loud * 6e-4);
            // The parts beside it are the same one.
            if more > far && all.last().is_none_or(|l| (i * PART) as f64 * step > l.0 as f64 + 100.0 * step) {
                all.push((((i * PART) as f64 * step) as usize, more));
            }
        }
        all
    }

    /// Clicks in a sample that goes round its loop a few times, and in a note that a synthesizer plays instead: higher and lower
    /// than usual, softer and stronger, and one that differs by chance. Told is how far the sample itself goes.
    pub fn clicks_of(s: &super::super::restore::Sample, synth: &Synth, rate: f64) -> Vec<(f64, f32, f32, Vec<(usize, f32)>)> {
        const FAR: f32 = 4.0;
        let round = |l: Option<&Stretch>| l.map_or(Vec::new(), |l| l.data[l.start..l.start + l.len].repeat((20_000 / l.len.max(1)).clamp(2, 10)));
        let plain = [&s.data[..s.first], &round(s.looped.as_ref())[..]].concat();
        [(1.0, 1.0, 0), (0.6, 1.0, 1), (1.05, 1.0, 2), (2.0, 1.0, 0), (1.3, 0.4, 3)].into_iter().map(|(higher, touch, turn)| {
            let (note, looped) = synth.whole(rate * higher, higher, touch, turn);
            let y = [&note.data[note.start..note.start + note.len], &round(looped.as_ref())[..]].concat();
            let step = rate * higher * synth.up as f64 / 48_000.0;
            let was = clicks(&plain, step, 0.0).iter().fold(0.0, |a: f32, b| a.max(b.1));
            (higher, touch, was, clicks(&y, step, FAR.max(1.5 * was)))
        }).collect()
    }

    /// How much more of the highest there is in a note than in its sample, in dB, where that is most in steps of 4 ms of the first
    /// 0.1 s. A step counts against all that the sample has near it, and against what the note has all along.
    pub fn strokes_of(s: &super::super::restore::Sample, synth: &Synth, rate: f64) -> Vec<(f64, f32, f64)> {
        let high = |y: &[f32], step: usize| -> Vec<f64> {
            let part = |p: &[f32]| p.windows(4).map(|w| f64::from(w[3] - 3.0 * w[2] + 3.0 * w[1] - w[0]).powi(2)).sum::<f64>() / p.len() as f64;
            y.chunks_exact(step).take(50).map(part).collect()
        };
        [(1.0, 1.0), (0.6, 1.0), (1.05, 1.0), (2.0, 1.0), (1.3, 0.4)].into_iter().map(|(higher, touch)| {
            let note = synth.whole(rate * higher, higher, touch, 0).0;
            let step = (rate * higher * synth.up as f64 * 0.004) as usize;
            let (is, was) = (high(&note.data[note.start..note.start + note.len], step), high(&s.data[..s.first], step));
            let mut later = is[is.len() / 2..].to_vec();
            later.sort_by(f64::total_cmp);
            let usual = later.get(later.len() / 2).copied().unwrap_or(0.0);
            let most = is.iter().take(25).enumerate().map(|(i, v)| {
                let near = was[i.saturating_sub(2).min(was.len())..(i + 3).min(was.len())].iter().copied().fold(usual, f64::max);
                // Below this it is softer than the rounding of a sample with 8 bits.
                10.0 * (v / near.max(1e-7)).log10()
            }).fold(f64::MIN, f64::max);
            (higher, touch, most)
        }).collect()
    }

    /// The bass of "sonarbreaks" began with a soft hiss that the sample has not. A search for clicks does not find that, for it
    /// lasted for a whole turn.
    #[test]
    fn a_note_begins_with_no_stroke_of_its_own() {
        const TURN: f64 = 244.0;
        let mut worst = 0.0_f64;
        for rises in [30.0, 100.0, 400.0] {
            let x: Vec<f32> = (0..30 * TURN as usize).map(|i| {
                let i = i as f64;
                let tone: f64 = (1..14).map(|k| (std::f64::consts::TAU * f64::from(k) * i / TURN - 1.0 / f64::from(k)).cos() * 0.6 / f64::from(k).powf(1.7)).sum();
                ((tone * (1.0 - (-i / rises).exp()) * 128.0).round() / 128.0) as f32
            }).collect();
            let more = More { rebuilt: true, ..Default::default() };
            for top in [Top::Heard(more), Top::Drawn(more)] {
                let s = restore(&x, None, top);
                for (higher, touch, more) in strokes_of(&s, s.synth.as_ref().expect("a clear tone"), 13_000.0) {
                    println!("rises in {rises}, {top:?}, {higher} as high, {touch} as strong: {more:.1} dB more");
                    worst = worst.max(more);
                }
            }
        }
        assert!(worst < 6.0, "{worst:.1} dB more");
    }

    /// How sharp a sound is in each part of a turn, in dB: `parts` to a turn of `turn` points.
    fn sharp(y: &[f32], turn: f64, parts: usize) -> Vec<f64> {
        let at = |i: usize| (i as f64 * turn / parts as f64) as usize;
        (0..(y.len() as f64 / turn) as usize * parts).map(|i| {
            let part = &y[at(i)..(at(i + 1) + 3).min(y.len())];
            10.0 * (part.windows(4).map(|w| f64::from(w[3] - 3.0 * w[2] + 3.0 * w[1] - w[0]).powi(2)).sum::<f64>() / part.len() as f64).max(1e-14).log10()
        }).collect()
    }

    /// The bass of "west history" by Scorpik has a drum in it, near the end of its first turn and once more later. It became a hiss
    /// that began half a turn before the stroke and went on for one after it.
    #[test]
    fn a_stroke_in_a_sample_stays_a_stroke() {
        const TURN: f64 = 169.4;
        const PARTS: usize = 5;
        const LATER: f64 = 13.7;
        let hit = |at: f64| if at < 0.0 { 0.0 } else { (at * 2.1).sin() * (-at / 6.0).exp() };
        let x: Vec<f32> = (0..30 * TURN as usize).map(|i| {
            let i = i as f64;
            let tone: f64 = (1..20).map(|k| (std::f64::consts::TAU * f64::from(k) * i / TURN + f64::from(k * k)).cos() * 0.3 / f64::from(k).powf(1.3)).sum();
            ((tone + 0.5 * (hit(i - 0.7 * TURN) + hit(i - LATER * TURN))) * 128.0).round() as f32 / 128.0
        }).collect();
        let more = More { rebuilt: true, ..Default::default() };
        for (top, looped) in [(Top::Heard(more), None), (Top::Drawn(more), None), (Top::Heard(more), Some(&x[x.len() - (4.0 * TURN) as usize..]))] {
            let s = restore(&x, looped, top);
            let synth = s.synth.as_ref().expect("a clear tone");
            let turn = TURN * synth.up as f64;
            let was = sharp(&s.data[..s.first], turn, PARTS);
            for (higher, touch) in [(1.0, 1.0), (0.5, 1.0), (0.6, 1.0), (1.05, 1.0), (2.0, 1.0), (1.3, 0.4)] {
                let note = synth.whole(13_000.0 * higher, higher, touch, 0).0;
                let is = sharp(&note.data[note.start..note.start + note.len], turn, PARTS);
                let most = |v: &[f64]| v.iter().copied().fold(f64::MIN, f64::max);
                // The later one is a drum, and comes when the composer heard it.
                let later = |v: &[f64]| (5 * PARTS..v.len() - 5 * PARTS).max_by(|a, b| v[*a].total_cmp(&v[*b])).unwrap();
                for (name, a, b) in [("first", PARTS * 7 / 10, PARTS * 7 / 10), ("later", later(&was), later(&is))] {
                    let beside = |v: &[f64], at: usize| most(&v[at + 2..at + 5]).max(if at > 4 { most(&v[at - 3..at]) } else { v[at - 1] });
                    let (stroke, around, near) = (is[b] - was[a], beside(&is, b) - was[a], beside(&was, a) - was[a]);
                    println!("{top:?}, loop {}, {higher} as high, {name}: the stroke {stroke:+.1} dB, beside it {around:+.1} dB, in the sample {near:+.1}", looped.is_some());
                    assert!(a.abs_diff(b) <= 1, "{name}: {:.1} turns late", (b as f64 - a as f64) / PARTS as f64);
                    assert!(stroke > -2.0 && around < f64::max(near + 3.0, -8.0), "{name}: {stroke:+.1} dB, beside it {around:+.1} dB");
                }
            }
        }
    }

    /// The bass of "the dark half" by Mosez has two voices, a little out of tune with each other, so its overtones sway, and faster
    /// the higher they are. Above the sample's own top the edge of the stronger one was sharp in some turns and dull in others,
    /// and the sharp ones ticked.
    #[test]
    fn no_turn_is_far_sharper_than_those_around_it() {
        const TURN: f64 = 126.7;
        let saw = |t: f64| (1..=60).map(|k| (std::f64::consts::TAU * f64::from(k) * t).sin() * 0.25 / f64::from(k)).sum::<f64>();
        let mut worst = f64::MIN;
        for (second, off, from) in [(0.8, 0.01, 0.55), (0.8, 0.013, 0.65), (0.8, 0.017, 0.65), (0.6, 0.03, 0.85)] {
            let x: Vec<f32> = (0..(24.0 * TURN) as usize).map(|i| {
                let t = i as f64 / TURN;
                (((saw(t) + second * saw(t * (1.0 - off) + from)) * 128.0).round() / 128.0) as f32
            }).collect();
            let alone = More { rebuilt: true, ..Default::default() };
            let all = More { rebuilt: true, flow: true, calm: true, fresh: true, tail: true, peaks: true };
            for top in [Top::Heard(alone), Top::Drawn(alone), Top::Heard(all)] {
                let s = restore(&x, None, top);
                let synth = s.synth.as_ref().expect("a clear tone");
                // By how much the sharpest point of a turn is sharper than those of all but one of the two turns before it and after it.
                let uneven = |y: &[f32]| {
                    let turns: Vec<f64> = sharp(y, TURN * synth.up as f64, 10).chunks(10).map(|t| t.iter().copied().fold(f64::MIN, f64::max)).collect();
                    turns.windows(5).map(|w| {
                        let mut near = [w[0], w[1], w[3], w[4]];
                        near.sort_by(f64::total_cmp);
                        w[2] - near[2]
                    }).fold(f64::MIN, f64::max)
                };
                let was = uneven(&s.data[..s.first]);
                for (higher, touch) in [(1.0, 1.0), (0.6, 1.0), (1.05, 1.0), (2.0, 1.0), (1.3, 0.4)] {
                    let note = synth.whole(13_000.0 * higher, higher, touch, 0).0;
                    let is = uneven(&note.data[note.start..note.start + note.len]);
                    println!("{top:?}, {off} out of tune, {higher} as high, {touch} as strong: a turn is up to {is:.1} dB sharper than others, in the sample {was:.1}");
                    worst = worst.max(is - was);
                }
            }
        }
        assert!(worst < 1.2, "{worst:.1} dB more than in the sample");
    }

    /// All kinds of synthesizers and of notes. Whatever plays a sound anew can leap where the sample does not.
    #[test]
    fn no_synthesizer_clicks() {
        // It rises from silence and is high up after one turn.
        let soft = |len: usize| -> Vec<f32> {
            (0..len).map(|i| i as f32).map(|i| {
                let tone = (1..6).map(|k| (std::f32::consts::TAU * k as f32 * i / 64.0 - 1.0 / k as f32).cos() * 0.4 / (k * k) as f32).sum::<f32>();
                (tone * (1.0 - (-i / 20.0).exp()) * (0.3 + 0.7 * (-i / 4000.0).exp()) * 128.0).round() / 128.0
            }).collect()
        };
        let poly = super::super::poly::tests::famous();
        let half = poly.len() / 2;
        let sounds = [
            ("clear", string(6000), None), ("clear, with a loop", string(6000), Some(6000 - 1280)),
            ("rises", soft(6000), None), ("rises, with a loop", soft(6000), Some(6000 - 1280)), ("rises, with a short loop", soft(3906), Some(3906 - 64)),
            ("swirls", strings(9000), None), ("a Yamaha", super::super::rebuilt::tests::famous(), None), ("a Korg", poly.clone(), None), ("a Korg, with a loop", poly, Some(half)),
        ];
        for (name, x, from) in sounds {
            let s = restore(&x, from.map(|f| &x[f..]), Top::Heard(More { rebuilt: true, ..Default::default() }));
            let synth = s.synth.as_ref().unwrap_or_else(|| panic!("{name}: no synthesizer"));
            for (higher, touch, was, mut is) in clicks_of(&s, synth, 11_025.0) {
                // This one is struck: its first few turns bite, and more in a deep note.
                is.retain(|c| name != "a Yamaha" || c.0 > 4 * 128 * synth.up);
                println!("{name}, {higher} times as high, touch {touch}: {was:.1} in the sample, {is:?}");
                assert!(is.is_empty(), "{name} {higher} {touch}");
            }
        }
    }

    fn string(len: usize) -> Vec<f32> {
        (0..len).map(|i| (1..6).map(|k| (std::f32::consts::TAU * (k * i) as f32 / 64.0).sin() * 0.4 / k as f32).sum::<f32>() * (0.3 + 0.7 * (-(i as f32) / 2000.0).exp())).map(|v| (v * 128.0).round() / 128.0).collect()
    }

    /// Strings in chorus: two tones a little apart, so that each overtone swells and fades at its own speed.
    fn strings(len: usize) -> Vec<f32> {
        let tone = |i: usize, turn: f64, from: f64| (1..24).map(|k| (std::f64::consts::TAU * (k as f64 * i as f64 / turn + from * (k * k) as f64)).sin() * 0.25 / (k as f64).powf(0.8)).sum::<f64>();
        (0..len).map(|i| ((tone(i, 60.0, 0.21) + tone(i, 60.35, 0.37)) * 100.0).round() as f32 / 128.0).collect()
    }

    /// The strings of "antimatter" lost up to 6 dB of their treble, and all of them some of their strength: soft and high notes
    /// were made much darker, and the overtones in loops were looked for at a slightly wrong pitch.
    #[test]
    fn strings_keep_their_treble() {
        use super::super::tones::bands_against;
        // A loop that does not end after whole turns, as few do, and one that does.
        for around in [2684, 4800] {
            let x = strings(12_000);
            let mut x = x[..12_000 - around].to_vec();
            let looped = x[x.len() - around..].to_vec();
            x.extend(&looped);
            let s = restore(&x, Some(&looped), Top::Heard(More { rebuilt: true, ..Default::default() }));
            let up = s.first / x.len();
            let l = s.looped.as_ref().map(|l| l.data[l.start..l.start + l.len].to_vec()).unwrap();
            let synth = s.synth.as_ref().expect("a clear tone");
            for (higher, touch, turn) in [(1.0, 1.0, 0), (1.0, 1.0, 1), (1.0, 1.0, 2), (1.0, 0.25, 0), (1.0, 0.5, 2), (0.6, 1.0, 0), (1.6, 1.0, 0), (1.6, 0.5, 2)] {
                let (note, on) = synth.whole(16_000.0, higher, touch, turn);
                let on = on.map(|l| l.data[l.start..l.start + l.len].to_vec()).unwrap();
                let off = bands_against([&s.data[..s.first], &l], [&note.data[note.start..note.start + note.len], &on], up);
                println!("loop of {around}, {higher} as high, {touch} as strong, note {turn}: {off:.1?} dB");
                assert!(off.iter().all(|d| *d > -2.0), "{around} {higher} {touch} {turn}: {off:?}");
            }
        }
    }

    /// Half of the synthesizers in twenty songs lost 2 dB and more at the top. What goes on above a sample was only as strong as the
    /// weaker overtones, and the uppermost ones of the sample itself had to fall as those below did, also where they do not.
    #[test]
    fn whatever_its_overtones_are_like_a_sound_keeps_its_top() {
        use super::super::tones::bands_finer;
        // How strong the overtones are, each against those of a sawtooth.
        let every = |n: usize, weak: f64| move |k: usize| if k % n == 1 { 1.0 } else { weak };
        let by_chance = |k: usize| 10f64.powf(-1.5 * (k as f64 * 0.618_034 * k as f64).fract());
        let bright = |k: usize| if k > 26 { 4.0 } else { 1.0 };
        let kinds: [(&str, &dyn Fn(usize) -> f64); 5] = [("saw", &|_| 1.0), ("every second", &every(2, 0.03)), ("every third", &every(3, 0.05)), ("by chance", &by_chance), ("bright at the top", &bright)];
        for (name, strong) in kinds {
            // Two voices that beat, each overtone at a pace of its own, as in most sounds that were sampled from a synthesizer.
            let x: Vec<f32> = (0..12_000).map(|i| (1..=32).map(|k| {
                let (turn, k2) = (std::f64::consts::TAU * (k * i) as f64 / 65.3, (k * k) as f64);
                0.12 * strong(k) / k as f64 * ((turn + k2).sin() + 0.6 * (turn * 1.003 + 2.3 * k2).sin())
            }).sum::<f64>() as f32).collect();
            let s = restore(&x, None, Top::Heard(More { rebuilt: true, ..Default::default() }));
            let synth = s.synth.as_ref().expect("a clear tone");
            let (note, _) = synth.whole(16_000.0, 1.0, 1.0, 0);
            let off = bands_finer([&s.data[..s.first], &[]], [&note.data[note.start..note.start + note.len], &[]], s.first / x.len());
            println!("{name}: {off:.1?} dB");
            assert!(off.iter().all(|d| *d > -2.2), "{name}: {off:?}");
        }
    }

    /// The bass of "ascent of the cloud eagle" lost all of its treble, up to 26 dB, for its sample ends dark, and what the players put
    /// above it was left out. The measure saw nothing, for it stopped at the top of the sample.
    #[test]
    fn a_dark_bass_stays_as_open_as_it_was_heard() {
        use super::super::tones::bands_against;
        // As strong as in that sample, in dB.
        const BASS: [f64; 9] = [-7.0, -2.0, 0.0, -8.0, -15.0, -20.0, -22.0, -29.0, -40.0];
        let x: Vec<f32> = (0..12_000).map(|i| {
            let tone: f64 = BASS.iter().zip(1..).map(|(db, k)| (std::f64::consts::TAU * f64::from(k * i) / 31.05 + f64::from(k * k)).sin() * 10f64.powf(db / 20.0)).sum();
            ((tone * 0.3 * (-f64::from(i) / 9000.0).exp() * 128.0).round() / 128.0) as f32
        }).collect();
        let more = More { rebuilt: true, ..Default::default() };
        for top in [Top::Heard(more), Top::Drawn(more)] {
            let s = restore(&x, None, top);
            let synth = s.synth.as_ref().expect("a clear tone");
            for (higher, touch, turn) in [(1.0, 1.0, 0), (1.0, 1.0, 2), (1.0, 0.5, 0), (0.6, 1.0, 0), (1.6, 1.0, 0)] {
                let (note, _) = synth.whole(16_000.0, higher, touch, turn);
                let off = bands_against([&s.data[..s.first], &[]], [&note.data[note.start..note.start + note.len], &[]], s.first / x.len());
                println!("{top:?}, {higher} as high, {touch} as strong, note {turn}: {off:.1?} dB");
                assert!(off[5..].iter().all(|d| (-2.0..3.0).contains(d)), "{top:?} {higher} {touch} {turn}: {off:?}");
            }
        }
    }

    /// The treble that a dark bass had in the old player was everywhere in its turn. Given back as overtones it came all at
    /// once, and the bass of "sonarbreaks" ticked.
    #[test]
    fn a_dark_bass_does_not_tick() {
        const TURN: usize = 244;
        let mut seed = 7u32;
        let x: Vec<f32> = (0..30 * TURN).map(|i| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let tone: f64 = (1..14).map(|k| (std::f64::consts::TAU * f64::from(k) * i as f64 / TURN as f64 + 0.3 * f64::from(k * k)).sin() * 0.5 / f64::from(k).powf(1.7)).sum();
            ((tone * 128.0 + f64::from(seed as i32) / f64::from(i32::MAX) * 0.5).round() / 128.0) as f32
        }).collect();
        let more = More { rebuilt: true, ..Default::default() };
        for top in [Top::Heard(more), Top::Drawn(more)] {
            let s = restore(&x, None, top);
            let synth = s.synth.as_ref().expect("a clear tone");
            for (higher, touch) in [(1.0, 1.0), (0.6, 1.0), (1.6, 1.0), (1.0, 0.5)] {
                let y = synth.whole(16_000.0, higher, touch, 0).0;
                let high: Vec<f32> = y.data[y.start..y.start + y.len].windows(4).map(|w| (w[3] - 3.0 * w[2] + 3.0 * w[1] - w[0]).powi(2)).collect();
                // The strongest thirtieth of each turn, against the whole of it.
                let turns: Vec<f32> = high.chunks_exact(TURN * synth.up).skip(3).take(20).map(|t| {
                    let part = t.len() / 30;
                    t.chunks_exact(part).map(|p| p.iter().sum::<f32>()).fold(0.0, f32::max) / t.iter().sum::<f32>()
                }).collect();
                let most = turns.iter().fold(0.0, |a: f32, b| a.max(*b));
                println!("{top:?}, {higher} as high, {touch} as strong: {:.0} % at once", 100.0 * most);
                assert!(most < 0.2, "{top:?} {higher} {touch}: {most}");
            }
        }
    }

    /// A string that was sampled with the noise of its synthesizer, and goes round in a loop that is cut in the middle of a turn. The
    /// hiss is so many dB below the tones. In 8 bits it can lie below the rounding noise.
    fn breathy(below: f32, bits: i32) -> (Vec<f32>, usize) {
        const AROUND: usize = 8000;
        let mut seed = 9u32;
        let hiss = 0.4 * (1..12).map(|k| 0.5 / (k * k) as f32).sum::<f32>().sqrt() * 3f32.sqrt() * 10f32.powf(-below / 20.0);
        let step = 2f32.powi(1 - bits);
        let x: Vec<f32> = (0..3000 + AROUND).map(|i| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let tone: f64 = (1..12).map(|k| (std::f64::consts::TAU * f64::from(k) * i as f64 / 61.3 + f64::from(k * k)).sin() * 0.4 / f64::from(k)).sum();
            ((tone as f32 * (1.0 - (-(i as f32) / 30.0).exp()) + hiss * (seed as i32 as f32 / i32::MAX as f32)) / step).round() * step
        }).collect();
        (x, AROUND)
    }

    /// With Steady hiss a loop is many times as long, and the first part of the sample too. No synthesizer played it any more, though
    /// the list said so: the strings of "antimatter" were the sample again. Now it plays the same notes as without, and over their
    /// loops lies the new hiss: once, as strong as the old one was, and never the same. At first soft hiss was taken for rounding
    /// noise when it was alone, and "one fine day" lost 10 dB in one band.
    #[test]
    fn a_synthesizer_plays_what_has_new_hiss() {
        use super::super::restore::{Care, restore_with};
        use super::super::tones::bands_against;
        const RATE: f64 = 11_025.0;
        const HEARD: fn(More) -> Top = Top::Heard;
        for (below, bits, top) in [(18.0, 16, HEARD), (24.0, 16, Top::Drawn), (26.0, 8, HEARD), (30.0, 16, HEARD)] {
            let (x, around) = breathy(below, bits as i32);
            let made = |fresh| restore_with(&x, Some(&x[x.len() - around..]), Care { bits, up: 8, top: top(More { rebuilt: true, fresh, ..Default::default() }), rate: RATE });
            let (plain, fresh) = (made(false), made(true));
            assert!(fresh.first > plain.first, "it has no new hiss");
            let (was, is) = (plain.synth.as_ref().expect("a clear tone"), fresh.synth.as_ref().expect("a clear tone, with new hiss"));
            let l = plain.looped.as_ref().map(|l| l.data[l.start..l.start + l.len].to_vec()).unwrap();
            for (higher, touch, turn) in [(1.0, 1.0, 0), (1.0, 1.0, 1), (0.6, 1.0, 0), (1.6, 1.0, 2), (1.0, 0.5, 0)] {
                let name = format!("{below} below in {bits} bits, {higher} as high, {touch} as strong, note {turn}");
                let part = |s: &Stretch| s.data[s.start..s.start + s.len].to_vec();
                let [(a, a_round), (b, b_round)] = [was, is].map(|s| { let (n, l) = s.whole(RATE, higher, touch, turn); (part(&n), part(&l.unwrap())) });
                // How strong each band is, from bass to treble. Both go on for as long.
                let on = |l: &[f32]| l.iter().copied().cycle().take(b_round.len()).collect::<Vec<f32>>();
                let begins = bands_against([&a[..24_000 * a.len() / plain.first], &[]], [&b[..24_000 * a.len() / plain.first], &[]], 8);
                let off = bands_against([&a, &on(&a_round)], [&b, &b_round], 8);
                let sample = bands_against([&plain.data[..plain.first], &on(&l)], [&b, &b_round], 8);
                // The tone comes round as before, and what differs from one time to the next is the hiss. The same is asked of the
                // sample. Only up to its own top, for the treble above that is not the same each time either.
                let times = (b_round.len() as f64 / a_round.len() as f64).round() as usize;
                let n = b_round.len() / times;
                let changes = |x: &[f32], n: usize| {
                    let low: Vec<f32> = x.windows(8).map(|w| w.iter().sum()).collect();
                    let power = |x: &mut dyn Iterator<Item = f32>| x.map(|v| f64::from(v).powi(2)).sum::<f64>();
                    10.0 * (power(&mut low.iter().zip(&low[n..]).map(|(a, b)| a - b)) / 2.0 / (low.len() - n) as f64 * low.len() as f64 / power(&mut low.iter().copied())).log10()
                };
                let l = fresh.looped.as_ref().map(|l| &l.data[l.start..l.start + l.len]).unwrap();
                let hiss = [changes(&b_round, n), changes(l, around * 8)];
                println!("{name}: {off:.1?} dB, of the sample {sample:.1?}, beginning {begins:.1?}, {times} times {n} for {}, new hiss {hiss:.1?}", a_round.len());
                assert!(begins.iter().all(|d| d.abs() < 1.0), "{name}, before the loop: {begins:?}");
                assert!(off[..4].iter().all(|d| d.abs() < 0.5), "{name}, tones: {off:?}");
                // The new hiss makes nothing stronger than in the sample, where the synthesizer was not stronger still without it, and
                // takes nothing from the synthesizer that the sample has.
                assert!(off[4..].iter().zip(&sample[4..]).all(|(d, s)| (*s < 1.5 || *d < 0.0) && (*d > -1.2 || *s > 0.0)), "{name}, hiss and treble: {sample:?} {off:?}");
                assert!((hiss[0] - hiss[1]).abs() < 1.5, "{name}, new hiss: {hiss:?}");
                assert!(b_round.len() as f64 > 4.0 * 8.0 * RATE, "{name}: it comes round after {} points", b_round.len());
            }
            for (higher, touch, was, is) in clicks_of(&fresh, is, RATE) {
                println!("{below} below, {higher} as high, {touch} as strong: {was:.1} in the sample, clicks {is:?}");
                assert!(is.is_empty(), "{below} below, {higher} as high, {touch} as strong: {is:?}");
            }
        }
    }

    /// A string that was plucked and cut off to save memory, 22 dB below its loudest. The hiss is as strong as the hundredth part of
    /// it or so. Some were faded out over the last few points, so that they would not click.
    fn plucked(bits: i32, hiss: f64, fades: usize) -> Vec<f32> {
        const LEN: usize = 4000;
        let mut seed = 5u32;
        let step = 2f64.powi(1 - bits);
        (0..LEN).map(|i| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let t = i as f64 / 11_025.0;
            // The higher an overtone, the sooner it is gone.
            let tone: f64 = (1..12).map(|k| (std::f64::consts::TAU * f64::from(k) * i as f64 / 61.3 + f64::from(k * k)).sin() * 0.35 / f64::from(k) * 10f64.powf(-t * (60.0 + 4.0 * f64::from(k)) / 20.0)).sum();
            let all = (tone + hiss * f64::from(seed as i32) / f64::from(i32::MAX) * 10f64.powf(-t * 3.0)) * (1.0 - (-(i as f64) / 30.0).exp()) * ((LEN - i) as f64 / fades.max(1) as f64).min(1.0);
            ((all / step).round() * step) as f32
        }).collect()
    }

    /// With Full tails a hit that was cut short is longer than its sample, and no synthesizer played it any more, though the list said
    /// so. Now it plays the same note as without, and lets it ring out as the sample does.
    #[test]
    fn a_synthesizer_lets_what_was_cut_short_ring_out() {
        use super::super::restore::{Care, restore_with};
        use super::super::tones::bands_against;
        const RATE: f64 = 11_025.0;
        const HEARD: fn(More) -> Top = Top::Heard;
        for (bits, hiss, fades, top) in [(16, 0.0, 0, HEARD), (16, 0.02, 0, Top::Drawn), (8, 0.004, 0, HEARD), (8, 0.02, 100, HEARD)] {
            let x = plucked(bits as i32, hiss, fades);
            let made = |tail| restore_with(&x, None, Care { bits, up: 8, top: top(More { rebuilt: true, tail, ..Default::default() }), rate: RATE });
            let (plain, rings) = (made(false), made(true));
            assert!(rings.first > plain.first + 20_000, "it has no tail");
            let (was, is) = (plain.synth.as_ref().expect("a clear tone"), rings.synth.as_ref().expect("a clear tone that rings out"));
            // The list tells by the sample itself whether it is thin.
            assert!((was.room() - is.room()).abs() < 0.05, "room {} and {}", was.room(), is.room());
            for (higher, touch, turn) in [(1.0, 1.0, 0), (1.0, 1.0, 1), (0.6, 1.0, 0), (1.6, 1.0, 2), (1.0, 0.5, 0)] {
                let name = format!("{bits} bits, hiss {hiss}, faded over {fades}, {higher} as high, {touch} as strong, note {turn}");
                let [a, b] = [was, is].map(|s| s.whole(RATE, higher, touch, turn).0.data);
                // A higher note is not over so much sooner as a sample would be. Two turns before the cut, and one after it.
                let slower = higher.powf(0.75);
                let [before, after] = [-120.0, 60.0].map(|d| ((x.len() - fades) as f64 + d) * 8.0);
                let own = (before * slower) as usize;
                let begins = bands_against([&a[..own], &[]], [&b[..own], &[]], 8);
                let (sample, note) = (&rings.data[after as usize..rings.first], &b[(after * slower) as usize..(rings.first as f64 * slower) as usize]);
                let longer = 10.0 * (note.len() as f64 / sample.len() as f64).log10();
                let tail = bands_against([sample, &[]], [note, &[]], 8).map(|d| d - longer);
                println!("{name}: {begins:.1?} dB before the cut, and after it {tail:.1?} of the sample");
                assert!(begins.iter().all(|d| d.abs() < 0.5), "{name}, before the cut: {begins:?}");
                assert!(tail[..6].iter().all(|d| d.abs() < 3.0), "{name}, after it: {tail:?}");
            }
            for (higher, touch, was, is) in clicks_of(&rings, is, RATE) {
                println!("{bits} bits, {higher} as high, {touch} as strong: {was:.1} in the sample, clicks {is:?}");
                assert!(is.is_empty(), "{bits} bits, {higher} as high, {touch} as strong: {is:?}");
            }
        }
    }

    /// A stab of seven oscillators that was cut off.
    fn stab() -> Vec<f32> {
        (0..4400).map(|i| {
            let tone: f64 = (0..7).map(|v| {
                let at = (f64::from(v - 3) * 14.0 / 1200.0).exp2() * i as f64 / 61.3 + f64::from(v * v) * 0.377;
                (1..14).map(|k| (std::f64::consts::TAU * f64::from(k) * at).sin() / f64::from(k)).sum::<f64>()
            }).sum();
            (0.12 * tone * 10f64.powf(-3.0 * i as f64 / 11_025.0) * (1.0 - (-(i as f64) / 30.0).exp())) as f32
        }).collect()
    }

    /// The same for one that has several voices, each played by itself. The list goes by the sample alone, and the tail must not hide the
    /// voices from who plays it.
    #[test]
    fn separate_voices_let_what_was_cut_short_ring_out() {
        use super::super::restore::{Care, Recipe, restore_with, voices};
        use super::super::tones::bands_against;
        const RATE: f64 = 11_025.0;
        let x = stab();
        let made = |tail| restore_with(&x, None, Care { bits: 16, up: 8, top: Top::Heard(More { rebuilt: true, tail, ..Default::default() }), rate: RATE });
        let (plain, rings) = (made(false), made(true));
        assert!(rings.first > plain.first + 10_000, "it has no tail");
        assert!(voices(&x, None, Recipe::Overtones)[1], "the list does not know that there are several voices");
        for (higher, touch, turn) in [(1.0, 1.0, 0), (0.7, 1.0, 1), (1.4, 1.0, 2), (1.0, 0.5, 0)] {
            let name = format!("{higher} as high, {touch} as strong, note {turn}");
            let [a, b] = [&plain, &rings].map(|s| {
                let n = s.synth.as_ref().expect("a clear tone").note(RATE * higher, higher, touch, turn, Wish { fuller: false, voices: true });
                let v = n.voices.expect("several voices");
                assert_eq!((v.places.len(), v.now.data.len()), (7, n.note.data.len()), "{name}");
                (n.note.data, v.now.data)
            });
            let slower = higher.powf(0.75);
            let at = |i: f64| (i * 8.0 * slower) as usize;
            let (from, cut) = (2200.0, x.len() as f64);
            // Until two turns before the cut they are the same as without the tail.
            let off = [(&a.0, &b.0), (&a.1, &b.1)].map(|(a, b)| bands_against([&a[..at(cut - 120.0)], &[]], [&b[..at(cut - 120.0)], &[]], 8));
            // And then a voice goes on as the sample does.
            let falls = |x: &[f32], at: &dyn Fn(f64) -> usize| {
                let [before, after] = [&x[at(from)..at(cut - 120.0)], &x[at(cut + 60.0)..at(rings.first as f64 / 8.0)]];
                bands_against([before, &[]], [after, &[]], 8).map(|d| d - 10.0 * (after.len() as f64 / before.len() as f64).log10())
            };
            let [sample, voice] = [falls(&rings.data, &|i| (i * 8.0) as usize), falls(&b.1, &at)];
            println!("{name}: before the cut {:.1?} and a voice {:.1?} dB, after it the sample {sample:.1?} and a voice {voice:.1?}", off[0], off[1]);
            assert!(off[1][..5].iter().all(|d| d.abs() < 0.7), "{name}, a voice before the cut: {:?}", off[1]);
            assert!(sample[1..5].iter().zip(&voice[1..5]).all(|(a, b)| (a - b).abs() < 3.0), "{name}, a voice after it: {voice:?}, not {sample:?}");
        }
    }

    /// Of each octave from the top down: how strong it is, in dB, and how much it comes in strokes, which is 2 for hiss and more for what
    /// has an edge in each turn. Then how strong what lies between the tones is, if there are some `turn` points apart.
    fn octaves(x: &[f32], turn: f64) -> (Vec<[f64; 2]>, f64) {
        const N: usize = 1 << 16;
        const COUNT: usize = 6;
        let window: Vec<f64> = (0..N).map(|i| 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / N as f64).cos()).collect();
        let mut a: Vec<(f64, f64)> = x.iter().cycle().zip(&window).map(|(v, w)| (f64::from(*v) * w, 0.0)).collect();
        super::super::dsp::fft(&mut a, false);
        let power = |v: &(f64, f64)| v.0 * v.0 + v.1 * v.1;
        let all: f64 = a[1..N / 2].iter().map(power).sum();
        let bands = (0..COUNT).map(|o| {
            let (from, to) = ((N / 2) >> (o + 1), (N / 2) >> o);
            let mut b = vec![(0.0, 0.0); N];
            b[from..to].copy_from_slice(&a[from..to]);
            let strong = b[from..to].iter().map(power).sum::<f64>() / all;
            super::super::dsp::fft(&mut b, true);
            let (mean, square) = b[N / 4..3 * N / 4].iter().zip(&window[N / 4..]).map(|(v, w)| power(v) / (w * w)).fold((1e-30, 0.0), |(m, s), p| (m + p, s + p * p));
            [10.0 * (strong + 1e-12).log10(), square * (N / 2) as f64 / (mean * mean)]
        }).collect();
        let between: f64 = a[1..N / 2].iter().enumerate().filter(|(k, _)| {
            let at = (*k + 1) as f64 * turn / N as f64;
            (at - at.round()).abs() > 0.25
        }).map(|(_, v)| power(v)).sum();
        (bands, 10.0 * (between / all + 1e-12).log10())
    }

    /// Somebody went through "contrast" and "dazzling visions" voice by voice. A bass had lost its edge, for its new overtones did not meet
    /// where those of the sample do, or went for hiss. Steady hiss laid the treble over a synthesizer that had made its own already. And a
    /// sound like glass, with four tones far apart, got something everywhere between them. Each of these worked by itself. So here
    /// everything is on with everything else, and a synthesizer may neither be duller nor louder than the sample, in no octave.
    #[test]
    fn nothing_spoils_what_a_synthesizer_plays() {
        use super::super::restore::{Care, restore_with};
        const RATE: f64 = 5000.0;
        const AROUND: usize = 9000;
        let round = |v: f64| (v * 127.0).round() as f32 / 127.0;
        // Saws a little apart, that were filtered softly: how long each one's turn is, how strong it is and where it begins.
        let saws = |all: &[(f64, f64, f64)]| -> Vec<f32> {
            (0..12_000).map(|i| round((1..43).map(|k| {
                let k = f64::from(k);
                0.3 / k.powf(1.3) * all.iter().map(|(turn, loud, from)| loud * (std::f64::consts::TAU * k * (i as f64 / turn + from)).sin()).sum::<f64>()
            }).sum())).collect()
        };
        let bass = saws(&[(86.2, 1.0, 0.0), (86.25, 0.5, 0.0)]);
        // The bass of "contrast" has more voices, and they drift faster.
        let drifting = saws(&[(86.2, 0.9, 0.0), (86.32, 0.35, 0.1), (86.09, 0.25, 0.93)]);
        // Glass: a tone and the fourth above it, and hardly anything of the third.
        let glass: Vec<f32> = (0..12_000).map(|i| round([(1.0, 0.5), (3.0, 0.008), (4.0, 0.2)].iter().map(|(k, loud)| loud * (std::f64::consts::TAU * k * i as f64 / 14.22).sin()).sum())).collect();
        let (pad, around) = breathy(24.0, 8);
        for (name, x, around, turn) in [("bass", bass, AROUND, 86.2), ("drifting bass", drifting, AROUND, 86.2), ("glass", glass, AROUND, 14.22), ("pad", pad, around, 61.3)] {
            let made = |more| restore_with(&x, Some(&x[x.len() - around..]), Care { bits: 8, up: 8, top: Top::Heard(more), rate: RATE });
            let part = |s: &Stretch| s.data[s.start..s.start + s.len].to_vec();
            let (was, between) = octaves(&part(made(More::NONE).looped.as_ref().unwrap()), turn * 8.0);
            let mut wrong = Vec::new();
            // These three look for the same things in a loop, so each of them goes with each other one.
            for on in [0, 1, 2, 3, 4, 5, 6, 7, 31] {
                let is = |n: usize| on >> n & 1 == 1;
                let more = More { rebuilt: true, flow: is(0), calm: is(1), fresh: is(2), tail: is(3), peaks: is(4) };
                let (_, looped) = made(more).synth.as_ref().expect("a clear tone").whole(RATE, 1.0, 1.0, 0);
                let (is, now_between) = octaves(&part(&looped.unwrap()), turn * 8.0);
                let louder: Vec<f64> = is.iter().zip(&was).map(|(a, b)| a[0].max(-60.0) - b[0].max(-60.0)).collect();
                let edge: Vec<f64> = is.iter().zip(&was).map(|(a, b)| if b[0] < -50.0 { 1.0 } else { a[1] / b[1] }).collect();
                // That one takes hiss away, and is asked for that.
                let least = if more.calm && name == "pad" { -4.0 } else { -2.5 };
                if on < 8 { println!("{name}, {more:?}: {louder:.1?} dB, edge {edge:.2?}, between {:+.1}", now_between - between) }
                if louder.iter().any(|d| !(least..=2.5).contains(d)) || name.ends_with("bass") && edge.iter().any(|e| *e < 0.8) || now_between.max(-50.0) > between.max(-50.0) + 2.0 {
                    wrong.push(format!("{more:?}: {louder:.1?} dB, edge {edge:.2?}, between {:+.1}", now_between - between));
                }
            }
            println!("{name} was {was:.1?}, between {between:.1}");
            assert!(wrong.is_empty(), "{name}: {wrong:#?}");
        }
    }

    /// The list tells how many sounds a synthesizer plays, and asks `playable` for that. Whatever else is on, it has to be true.
    #[test]
    fn whatever_else_is_on_a_sound_is_played_as_the_list_says() {
        use super::super::restore::{Care, Recipe, playable, restore_with, voices};
        // Whether it is played, and whether by several voices.
        let who = |s: &Arc<super::super::restore::Sample>| [false, true].map(|clean| s.choose(clean).synth.as_ref().map(|s| s.many().is_some()));
        let mut several = 0;
        let (hissing, around) = breathy(20.0, 16);
        let whole = strings(12_000);
        let clicks: Vec<f32> = hissing.iter().enumerate().map(|(i, v)| if i + 1 == hissing.len() { v + 0.4 } else { *v }).collect();
        for (name, x, around) in [("hisses", hissing, around), ("hisses and clicks", clicks, around), ("swirls", whole.clone(), 4800), ("swirls and stutters", whole, 2684)] {
            // What goes round is the end of the sample, or a piece from the middle of it.
            let mid = x[1000..1000 + around].to_vec();
            for looped in [&x[x.len() - around..], &mid] {
                assert!(playable(&x, Some(looped)).is_some(), "{name}");
                let told = Some(voices(&x, Some(looped), Recipe::Overtones)[1]);
                several += usize::from(told == Some(true));
                // None of them, each alone, new hiss with one more, and all.
                for on in [0, 1, 2, 4, 8, 16, 5, 6, 20, 31] {
                    let is = |n: usize| on >> n & 1 == 1;
                    let more = More { flow: is(0), calm: is(1), fresh: is(2), tail: is(3), peaks: is(4), rebuilt: true };
                    let s = Arc::new(restore_with(&x, Some(looped), Care { bits: 16, up: 4, top: Top::Heard(more), rate: 11_025.0 }));
                    // With clean loops and without.
                    assert_eq!(who(&s), [told; 2], "{name}, {more:?}");
                }
            }
        }
        for (name, x) in [("a pluck", plucked(16, 0.01, 0)), ("a faded pluck", plucked(8, 0.01, 100)), ("half of one", plucked(16, 0.01, 0)[..2000].to_vec()), ("a string", string(9000)), ("a stab", stab())] {
            assert!(playable(&x, None).is_some(), "{name}");
            let told = Some(voices(&x, None, Recipe::Overtones)[1]);
            several += usize::from(told == Some(true));
            for on in 0..32 {
                let is = |n: usize| on >> n & 1 == 1;
                let more = More { flow: is(0), calm: is(1), fresh: is(2), tail: is(3), peaks: is(4), rebuilt: true };
                let s = Arc::new(restore_with(&x, None, Care { bits: 16, up: 4, top: Top::Heard(more), rate: 11_025.0 }));
                assert_eq!(who(&s), [told; 2], "{name}, {more:?}");
            }
        }
        assert!(several > 0, "none of them has several voices");
    }

    #[test]
    fn what_is_usual_is_in_the_middle_of_what_was_played() {
        let mut c = Counter::default();
        let x = Stretch { data: vec![0.1; 9].into(), start: 0, len: 9 };
        for (who, speed, gain) in [(7, 8000.0, 0.5), (7, 16000.0, 1.0), (7, 9000.0, 0.6), (3, 4000.0, 0.0), (0, 1.0, 1.0), (9, 0.0, 1.0), (4, 5000.0, 0.25)] {
            c.hear(&[None, note(who, gain, 4.0 * speed, Some(x.clone()), None, None), note(who, gain, 1.0, None, None, None)], 4.0);
        }
        let u = c.read();
        assert_eq!((u.0[0], u.0[1], u.0[2].0), ((7, 9000.0, 0.6), (4, 5000.0, 0.25), 0));
        assert_eq!((u.of(7, 18_000.0, 0.3), u.of(3, 1.0, 1.0), Usual::default().of(7, 5.0, 0.1)), ((2.0, 0.5), (1.0, 1.0), (1.0, 1.0)));
    }

    #[test]
    fn a_loop_goes_with_its_note_until_the_song_wants_another() {
        let x = string(4096);
        let top = Top::Heard(More { rebuilt: true, ..Default::default() });
        let s = restore(&x, Some(&x[2048..]), top);
        let (all, looped) = (Stretch { data: s.data.clone(), start: 0, len: s.first }, s.looped.clone());
        let mut i = Instead::default();
        let mut n = [note(1, 1.0, 32_000.0, Some(all.clone()), looped.clone(), s.synth.clone())];
        i.play(&mut n, false);
        let (now, then) = sounds(&n[0]);
        let (now, own) = (now.unwrap().clone(), then.unwrap().clone());
        assert!(!Arc::ptr_eq(&now.data, &all.data) && Arc::ptr_eq(&now.data, &own.data) && now.len == own.start);
        // It goes on, then gets a loop of another kind, and does not come back to the old one.
        let mut play = |then: Option<Stretch>| {
            let mut n = [note(1, 1.0, 32_000.0, None, then, None)];
            i.play(&mut n, false);
            sounds(&n[0]).1.map(|t| (Arc::as_ptr(&t.data).cast::<f32>(), t.start, t.len))
        };
        let is = |s: &Stretch| Some((Arc::as_ptr(&s.data).cast::<f32>(), s.start, s.len));
        assert_eq!([play(looped.clone()), play(looped.clone())], [is(&own), is(&own)]);
        let other = Stretch { len: 512, ..looped.clone().unwrap() };
        assert_eq!([play(Some(other.clone())), play(looped.clone())], [is(&other), is(looped.as_ref().unwrap())]);
    }

    #[test]
    fn who_skips_makes_only_the_note_that_still_sounds() {
        let x = string(4096);
        let s = restore(&x, Some(&x[2048..]), Top::Heard(More { rebuilt: true, ..Default::default() }));
        let (all, looped) = (Stretch { data: s.data.clone(), start: 0, len: s.first }, s.looped.clone());
        let synth = s.synth.clone().unwrap();
        let made = || match &synth.from { From::Tones(.., made) => made.lock().unwrap().len(), _ => panic!() };
        // The same with somebody listening, and without.
        let [heard, skipped] = [false, true].map(|skips| {
            let mut i = Instead::new(Usual(std::array::from_fn(|n| if n == 0 { (1, 8000.0, 1.0) } else { (0, 0.0, 0.0) })), Struck::default(), false, false);
            let mut last = None;
            for k in 0..40 {
                let mut n = [note(1, 1.0, 32_000.0 * (1.0 + f64::from(k) / 80.0), Some(all.clone()), looped.clone(), Some(synth.clone()))];
                i.play(&mut n, skips);
                i.pass(0, 100.0);
                let mut goes_on = [note(1, 1.0, 32_000.0, None, looped.clone(), None)];
                i.play(&mut goes_on, skips);
                i.pass(0, 11.0);
                last = sounds(&n[0]).0.cloned().zip(sounds(&goes_on[0]).1.cloned());
            }
            if skips { i.arrive(0).map(|(note, looped, passed)| (note, looped.unwrap(), passed)) } else { last.map(|(a, b)| (a, b, 111.0)) }.unwrap()
        });
        assert!(same(&heard.0, &skipped.0) && same(&heard.1, &skipped.1) && heard.2 == skipped.2);
        // Once more without anything made before.
        let before = made();
        match &synth.from { From::Tones(.., made) => made.lock().unwrap().clear(), _ => panic!() }
        let mut i = Instead::default();
        for _ in 0..40 {
            i.play(&mut [note(1, 1.0, 32_000.0, Some(all.clone()), looped.clone(), Some(synth.clone()))], true);
        }
        assert_eq!((before > 5, made()), (true, 0));
        assert!(i.arrive(0).is_some() && i.arrive(0).is_none());
        assert_eq!(made(), 1);
    }

    #[test]
    fn nobody_plays_where_it_is_not_wanted() {
        let x = string(4096);
        for rebuilt in [true, false] {
            assert_eq!(restore(&x, None, Top::Heard(More { rebuilt, ..Default::default() })).synth.is_some(), rebuilt);
        }
        let s = Synth::of(&x, None, &x, 1, |_| None).unwrap();
        // Whatever the song asks for.
        for speed in [0.0, -1.0, 1e-300, 1e300, f64::NAN] {
            for higher in [1.0, 0.0, 1e9, f64::NAN] {
                for touch in [-1.0, 1.0, 1e9, f32::NAN] {
                    let (n, l) = s.whole(speed, higher, touch, u32::MAX);
                    assert!(l.is_none() && n.len == n.data.len() && (1000..40_000).contains(&n.len) && n.data.iter().all(|v| v.abs() < 2.0), "{speed} {higher} {touch} {}", n.len);
                }
            }
        }
    }
}
