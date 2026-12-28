//! Notes that a synthesizer plays instead of a sample, in every format alike.
//!
//! The front hands over the sample and who could play it. Here it is seen how the note differs from what the composer
//! usually did with that instrument, for there the sample is as it was meant, and the synthesizer plays the rest as an
//! instrument would.
use super::front::{Note, Sound, Stretch};
use super::rebuilt;
use super::tones::{self, Freely, Tones};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// How much of the way the speed of a note follows its pitch, where a sample goes all of it.
const FOLLOW: f64 = 0.25;
/// How much stronger overtones get for each octave above the first, in dB: for each octave that a note is lower, and from
/// the softest to the usual note.
const DEEPER: f64 = 1.2;
const TOUCH: f64 = 3.0;
/// The same by chance, one note after the other.
const CHANCE: [f64; 4] = [0.0, 0.45, -0.3, 0.2];
/// Seconds until a note is gone after the key was let go.
const RING: f64 = 0.35;
/// How far from the usual a note may be, in half tones and in strength, and steps of strength.
const REACH: f64 = 24.0;
const STRONG: f32 = 1.25;
const STEPS: f32 = 16.0;
/// Points of all the notes that are kept, more or less.
const KEPT: usize = 2_000_000;

/// Plays notes of its own with a sound, `up` times as fine as the sample.
pub struct Synth {
    up: usize,
    from: From,
}

enum From {
    /// It is known by the numbers of the chip that made it.
    Numbers(rebuilt::Synth),
    /// It was taken apart into its overtones.
    Tones(Box<Tones>, Mutex<Notes>),
}

/// By half tones above the usual, strength and turn: the note, and where its loop begins.
type Notes = HashMap<(i8, u8, u8), (Arc<[f32]>, usize)>;

impl Synth {
    /// For a sample with `up` times as many points in `made`, see `tones::take_apart`.
    pub fn of(x: &[f32], looped: Option<&[f32]>, made: &[f32], up: usize) -> Option<Self> {
        tones::take_apart(x, looped, made, up).map(|t| Self { up, from: From::Tones(Box::new(t), Mutex::default()) })
    }

    /// The points of a note.
    #[cfg(test)]
    pub fn usually(&self, speed: f64, higher: f64, touch: f32) -> Arc<[f32]> {
        self.note(speed, higher, touch, 0).0.data
    }

    #[cfg(test)]
    pub fn known(&self) -> bool {
        matches!(self.from, From::Numbers(_))
    }

    pub fn numbers(synth: rebuilt::Synth, up: usize) -> Self {
        Self { up, from: From::Numbers(synth) }
    }

    /// A note and the loop it goes on with. `speed` is points of the sample per second, `higher` how many times higher it is
    /// than usual, `touch` how strong against the usual, and `turn` counts them.
    fn note(&self, speed: f64, higher: f64, touch: f32, turn: u32) -> (Stretch, Option<Stretch>) {
        let (tones, made) = match &self.from {
            From::Numbers(s) => return (s.note(speed, touch.min(1.0), turn), None),
            From::Tones(tones, made) => (tones, made),
        };
        let tone = (12.0 * higher.log2()).round().clamp(-REACH, REACH) as i8;
        let strong = (touch.clamp(0.0, STRONG) * STEPS).round() as u8;
        let turn = turn as usize % CHANCE.len();
        let mut made = made.lock().unwrap_or_else(|e| e.into_inner());
        if made.values().map(|n| n.0.len()).sum::<usize>() > KEPT {
            made.clear();
        }
        let (data, first) = made.entry((tone, strong, turn as u8)).or_insert_with(|| {
            let octaves = f64::from(tone) / 12.0;
            let how = Freely {
                hurry: ((FOLLOW - 1.0) * octaves).exp2(),
                tilt: TOUCH * (f64::from(strong) / f64::from(STEPS) - 1.0) - DEEPER * octaves + CHANCE[turn],
                ring: RING * speed.clamp(1000.0, 60_000.0) * self.up as f64,
            };
            let (note, first) = tones.note(&how);
            (note.into(), first)
        }).clone();
        let looped = (first < data.len() && tones.loops()).then(|| Stretch { data: data.clone(), start: first, len: data.len() - first });
        (Stretch { start: 0, len: if tones.loops() { first } else { data.len() }, data }, looped)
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
}

/// Plays them.
#[derive(Default)]
pub struct Instead {
    usual: Usual,
    hands: Vec<Hand>,
}

impl Instead {
    pub fn new(usual: Usual) -> Self {
        Self { usual, hands: Vec::new() }
    }

    pub fn play(&mut self, notes: &mut [Option<Note>]) {
        self.hands.resize(self.hands.len().max(notes.len()), Hand::default());
        for (hand, note) in self.hands.iter_mut().zip(notes) {
            let Some(Note { who, gain, sound: Sound::Pcm { speed, now, then, own, .. }, .. }) = note else {
                hand.looped = None;
                continue;
            };
            if now.is_some() {
                hand.looped = None;
                let Some(synth) = own else { continue };
                let speed = *speed / synth.up as f64;
                let (higher, touch) = self.usual.of(*who, speed, *gain);
                let (note, looped) = synth.note(speed, higher, touch, hand.turn);
                hand.turn = hand.turn.wrapping_add(1);
                *now = Some(note);
                hand.looped = then.clone().zip(looped);
            }
            if let Some((plain, new)) = &hand.looped {
                // Until the song gives it something else to go on with.
                match then {
                    Some(t) if Arc::ptr_eq(&t.data, &plain.data) && (t.start, t.len) == (plain.start, plain.len) => *then = Some(new.clone()),
                    _ => hand.looped = None,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::restore::{More, Top, restore};
    use super::*;

    fn note(who: u32, gain: f32, speed: f64, now: Option<Stretch>, then: Option<Stretch>, own: Option<Arc<Synth>>) -> Option<Note> {
        Some(Note { heard: 200.0, tone: 200.0, gain, start: now.is_some(), sound: Sound::Pcm { speed, now, then, part: 0.0, own }, seat: None, who, struck: false })
    }

    fn sounds(n: &Option<Note>) -> (Option<&Stretch>, Option<&Stretch>) {
        let Some(Note { sound: Sound::Pcm { now, then, .. }, .. }) = n else { panic!() };
        (now.as_ref(), then.as_ref())
    }

    fn string(len: usize) -> Vec<f32> {
        (0..len).map(|i| (1..6).map(|k| (std::f32::consts::TAU * (k * i) as f32 / 64.0).sin() * 0.4 / k as f32).sum::<f32>() * (0.3 + 0.7 * (-(i as f32) / 2000.0).exp())).map(|v| (v * 128.0).round() / 128.0).collect()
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
        i.play(&mut n);
        let (now, then) = sounds(&n[0]);
        let (now, own) = (now.unwrap().clone(), then.unwrap().clone());
        assert!(!Arc::ptr_eq(&now.data, &all.data) && Arc::ptr_eq(&now.data, &own.data) && now.len == own.start);
        // It goes on, then gets a loop of another kind, and does not come back to the old one.
        let mut play = |then: Option<Stretch>| {
            let mut n = [note(1, 1.0, 32_000.0, None, then, None)];
            i.play(&mut n);
            sounds(&n[0]).1.map(|t| (Arc::as_ptr(&t.data).cast::<f32>(), t.start, t.len))
        };
        let is = |s: &Stretch| Some((Arc::as_ptr(&s.data).cast::<f32>(), s.start, s.len));
        assert_eq!([play(looped.clone()), play(looped.clone())], [is(&own), is(&own)]);
        let other = Stretch { len: 512, ..looped.clone().unwrap() };
        assert_eq!([play(Some(other.clone())), play(looped.clone())], [is(&other), is(looped.as_ref().unwrap())]);
    }

    #[test]
    fn nobody_plays_where_it_is_not_wanted() {
        let x = string(4096);
        for rebuilt in [true, false] {
            assert_eq!(restore(&x, None, Top::Heard(More { rebuilt, ..Default::default() })).synth.is_some(), rebuilt);
        }
        let s = Synth::of(&x, None, &x, 1).unwrap();
        // Whatever the song asks for.
        for speed in [0.0, -1.0, 1e-300, 1e300, f64::NAN] {
            for higher in [1.0, 0.0, 1e9, f64::NAN] {
                for touch in [-1.0, 1.0, 1e9, f32::NAN] {
                    let (n, l) = s.note(speed, higher, touch, u32::MAX);
                    assert!(l.is_none() && n.len == n.data.len() && (1000..40_000).contains(&n.len) && n.data.iter().all(|v| v.abs() < 2.0), "{speed} {higher} {touch} {}", n.len);
                }
            }
        }
    }
}
