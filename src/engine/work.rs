//! Which parts of `Enhanced` have something to do in a song, whether they are on or not.
//!
//! Each of them does nothing where it finds nothing: a song without long notes gets no movement, and one without a clear
//! tone has nothing for a synthesizer to play. Here the notes are gone through as the engine gets them, with the points of
//! the samples as they are, and each part is asked in turn. The tests hold that against what comes out with a part and without.
use super::front::{Front, Note, Sound, Stretch};
use super::movement::{PATIENCE, SLOWEST};
use super::restore::{self, Care};
use super::strand::{dies_away, falls_fast};
use super::struck::Struck;
use super::variation::Hits;
use super::{Mode, Quality, front};
use crate::song::Song;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Work {
    /// Notes that stand still long enough to be moved.
    pub movement: bool,
    pub varied: bool,
    /// Drums that lose their voice before they are over.
    pub ringing: bool,
    /// How many different samples are heard, with what they go on with, and in how many of them these find something to do.
    pub sounds: usize,
    pub loops: usize,
    pub hiss: usize,
    pub flows: usize,
    pub tails: usize,
    pub rebuilt: usize,
}

/// A sample and its loop, for whoever wants to look at them later.
struct Part {
    x: Stretch,
    then: Option<Stretch>,
    care: Care,
    finer: usize,
    /// How long it was heard, louder for more, and whether it got as far as its end.
    loud: f64,
    ended: bool,
}

#[derive(Default)]
struct Voice {
    /// What it plays, how many points of that were heard, and how fast.
    part: Option<usize>,
    at: f64,
    last: Option<Note>,
    /// Seconds that its note has stood still.
    still: f64,
}

#[derive(Default)]
struct Listener {
    found: Work,
    voices: Vec<Voice>,
    hits: Hits,
    parts: Vec<Part>,
    /// By where they lie. They stay, so that no other can come to lie in the same place.
    known: HashMap<[usize; 5], usize>,
    all: f64,
}

/// More different samples than this are not looked at. Some players make a new one with every tick.
const MOST: usize = 400;

fn place(s: &Stretch) -> [usize; 3] {
    [Arc::as_ptr(&s.data).cast::<f32>() as usize, s.start, s.len]
}

/// Whether a note goes on just as it was.
fn stands(old: &Note, new: &Note, at: f64) -> bool {
    let same = |a: f64, b: f64| (a - b).abs() <= b * 1e-4;
    let holds = match (&old.sound, &new.sound) {
        (Sound::Cycle { hz: before, to: last, .. }, Sound::Cycle { hz, from, to, .. }) => Arc::ptr_eq(last, from) && Arc::ptr_eq(from, to) && same(*hz, *before),
        (Sound::Pcm { speed: before, .. }, Sound::Pcm { speed, then: Some(l), .. }) => at <= 0.0 && l.len > 0 && same(*speed, *before) && *speed >= SLOWEST * l.len as f64,
        (Sound::Synth(last), Sound::Synth(shot)) => last.holds() && shot.holds() && same(shot.hz, last.hz),
        _ => false,
    };
    let filter = |n: &Note| n.seat.and_then(|s| s.filter);
    holds && !new.start && filter(old) == filter(new) && new.gain < old.gain + 1e-4
}

impl Listener {
    fn part(&mut self, x: &Stretch, then: Option<&Stretch>, care: Care, finer: usize) -> Option<usize> {
        // A sample that begins further on is the same one.
        let ([a, start, len], [_, from, long]) = (place(x), then.map_or([0; 3], place));
        let key = [a, start + len, from, long, 0];
        if let Some(&k) = self.known.get(&key) {
            if self.parts[k].x.len < x.len {
                self.parts[k].x = x.clone();
            }
            return Some(k);
        }
        if self.parts.len() == MOST {
            return None;
        }
        self.parts.push(Part { x: x.clone(), then: then.cloned(), care, finer, loud: 0.0, ended: false });
        self.known.insert(key, self.parts.len() - 1);
        Some(self.parts.len() - 1)
    }

    fn hear(&mut self, notes: &[Option<Note>], front: &dyn Front, atari: bool, struck: &Struck, time: f64, long: f64) {
        self.voices.resize_with(notes.len().max(self.voices.len()), Voice::default);
        self.hits.next();
        for (i, n) in notes.iter().enumerate() {
            let Some(n) = n else {
                self.voices[i].last = None;
                continue;
            };
            let v = &self.voices[i];
            self.found.varied |= self.hits.of(n, front.place(), time).is_some();
            if let (Some(l), true, false) = (&v.last, n.start && n.gain > 0.0, self.found.ringing) {
                self.found.ringing = l.gain > 0.0 && l.who != n.who && self.rings(v, l, struck);
            }
            let left = v.part.map_or(0.0, |p| self.parts[p].x.len as f64 - v.at);
            let still = v.last.as_ref().is_some_and(|l| stands(l, n, left));
            let loud = f64::from(n.gain.max(0.0)) * long;
            let mut part = v.part;
            let mut at = v.at;
            // What the sound chip of the Atari plays is made of steps, and nobody restores those.
            if let (Sound::Pcm { speed, now, then, .. }, true) = (&n.sound, !atari) {
                if let Some(x) = now {
                    (part, at) = (self.part(x, then.as_ref(), front.care(i), front.finer() as usize), 0.0);
                }
                at += speed * long;
                if let Some(p) = part.map(|p| &mut self.parts[p]) {
                    p.loud += loud;
                    p.ended |= loud > 0.0 && at >= p.x.len as f64;
                }
            } else {
                part = None;
            }
            self.all += loud;
            let still = if still { self.voices[i].still + long } else { 0.0 };
            self.found.movement |= still > f64::from(PATIENCE[0]) && loud > 0.0;
            self.voices[i] = Voice { part, at, last: Some(n.clone()), still };
        }
    }

    /// Whether what a voice still plays would go on dying away if something else took its place.
    fn rings(&self, v: &Voice, last: &Note, struck: &Struck) -> bool {
        let (Sound::Pcm { speed, then, .. }, Some(p)) = (&last.sound, v.part.map(|p| &self.parts[p])) else { return false };
        let at = v.at as usize;
        at < p.x.len && dies_away(&p.x, at, then.as_ref(), *speed) && (last.tone <= 0.0 || struck.has(last.who) && falls_fast(&p.x, *speed))
    }

    /// Looks at the samples, for as long as they are wanted.
    fn read(&self, wanted: &dyn Fn() -> bool) -> Work {
        let mut all = self.found;
        for p in self.parts.iter().filter(|p| p.loud > 0.0).take_while(|_| wanted()) {
            let (x, then) = p.points();
            let [loops, hiss, tails, flows] = restore::works(&x, then.as_deref(), p.care);
            all.sounds += 1;
            all.loops += usize::from(loops && p.ended);
            all.hiss += usize::from(hiss);
            all.flows += usize::from(flows && p.ended);
            all.tails += usize::from(tails && p.ended);
            all.rebuilt += usize::from(restore::playable(&x, then.as_deref()));
        }
        all
    }

    /// Whether a synthesizer can play at least half of all that is heard. Those that are heard most are asked first, until it
    /// is clear.
    fn mostly(&self) -> bool {
        let mut heard: Vec<&Part> = self.parts.iter().filter(|p| p.loud > 0.0).collect();
        heard.sort_by(|a, b| b.loud.total_cmp(&a.loud));
        let (mut wanting, mut left) = (0.5 * self.all, heard.iter().map(|p| p.loud).sum::<f64>());
        for p in heard {
            if left < wanting {
                return false;
            }
            left -= p.loud;
            let (x, then) = p.points();
            wanting -= if restore::playable(&x, then.as_deref()) { p.loud } else { 0.0 };
            if wanting <= 0.0 {
                return true;
            }
        }
        false
    }
}

impl Part {
    /// As the song has them.
    fn points(&self) -> (Vec<f32>, Option<Vec<f32>>) {
        let points = |s: &Stretch| -> Vec<f32> { s.data.get(s.start..s.start + s.len).unwrap_or_default().iter().step_by(self.finer.max(1)).copied().collect() };
        (points(&self.x), self.then.as_ref().map(points))
    }
}

/// Seconds of a song in which notes are looked for that stand still. It takes long to follow some synthesizers.
const PATIENT: f64 = 180.0;

impl Listener {
    /// At most so many seconds of one tune. With `still` it is seen whether notes stand still.
    fn follow(&mut self, song: &Song, tune: usize, seconds: f64, struck: &Struck, still: bool, wanted: &dyn Fn() -> bool) {
        let mut front = front(song, Mode::Enhanced, &Quality::Live.grade(48_000).for_samples(), tune, 0);
        let (mut clocks, mut hurry) = (0, false);
        while (clocks as f64) < seconds * front.clock() && front.loops() == 0 && wanted() {
            let time = clocks as f64 / front.clock();
            // In a hurry one waveform is like the other.
            if !hurry && (!still || self.found.movement || time > PATIENT) {
                hurry = true;
                front.hurry(true);
            }
            let Some(c) = front.advance() else { break };
            clocks += c;
            let before = self.found.movement;
            self.hear(&front.notes(), &*front, song.atari(), struck, time, c as f64 / front.clock());
            self.found.movement = if hurry { before } else { self.found.movement };
        }
    }
}

/// Goes through a tune without playing it, at most so many seconds of it, and only for as long as it is `wanted`. `struck` is
/// what is known about its drums.
pub fn work(song: &Song, tune: usize, seconds: f64, struck: &Struck, wanted: &dyn Fn() -> bool) -> Work {
    if song.recorded() {
        return Work::default();
    }
    let mut all = Listener::default();
    all.follow(song, tune, seconds, struck, true, wanted);
    all.read(wanted)
}

/// Whether a synthesizer can play at least half of what is heard in a tune, instead of samples.
pub fn rebuildable(song: &Song, tune: usize, seconds: f64) -> bool {
    let mut all = Listener::default();
    if !song.recorded() {
        all.follow(song, tune, seconds, &Struck::default(), false, &|| true);
    }
    all.mostly()
}

#[cfg(test)]
mod tests {
    use super::super::{Options, Stage, analyse, chairs::Chairs, render, written::Written};
    use super::*;

    /// What is said about a part, against what comes out with nothing else on: if it is to do something it does, and if not
    /// there is nothing that anybody could hear.
    #[test]
    fn what_is_said_to_work_does() {
        const LONG: f64 = 6.0;
        let one = &|name: &str| {
            let song = Song::open(format!("{}/testdata/{name}", env!("CARGO_MANIFEST_DIR")).as_ref()).map_err(|e| e.to_string()).unwrap();
            let struck = analyse(&song, 0).struck;
            let w = work(&song, 0, LONG, &struck, &|| true);
            let none = Options { max_seconds: LONG, movement: false, variation: false, placed: false, chairs: Chairs::default(), written: Written::default(), ringing: false, clean_loops: false, struck, room: 0.0, body: 0.0, stage: Stage::Off, ..Options::default() };
            // What dies away after them has other notes in it.
            let play = |o: &Options| render(&song, Mode::Enhanced, o).into_iter().take((LONG * 48_000.0) as usize).collect::<Vec<_>>();
            let plain = play(&none);
            let parts = [
                (w.movement, Options { movement: true, ..none }),
                (w.varied, Options { variation: true, ..none }),
                (w.ringing, Options { ringing: true, ..none }),
                (w.loops > 0, Options { clean_loops: true, ..none }),
                (w.hiss > 0, Options { less_hiss: true, ..none }),
                (w.flows > 0, Options { flowing_loops: true, ..none }),
                (w.tails > 0, Options { full_tails: true, ..none }),
                (w.rebuilt > 0, Options { rebuilt: true, ..none }),
            ];
            assert!(w.sounds > 0 || matches!(name, "demo.ahx" | "atari.tfx"), "{name}");
            for (n, (said, o)) in parts.into_iter().enumerate() {
                let x = play(&o);
                let power = |x: &mut dyn Iterator<Item = f32>| x.map(|v| f64::from(v).powi(2)).sum::<f64>();
                let apart = power(&mut x.iter().flatten().zip(plain.iter().flatten()).map(|(a, b)| a - b));
                let share = 10.0 * (apart / power(&mut plain.iter().flatten().copied()) + 1e-30).log10();
                assert!(if said { share > -200.0 } else { share < -45.0 }, "{name}, part {n}: {said}, {share:.0} dB");
            }
            parts.map(|p| p.0)
        };
        let seen: Vec<[bool; 8]> = std::thread::scope(|s| {
            let all = ["demo.mod", "demo.xm", "demo.it", "demo.ahx", "demo4.ml", "demo4.aon", "demo.fc", "demo.tfx"].map(|name| s.spawn(move || one(name)));
            all.into_iter().map(|t| t.join().unwrap()).collect()
        });
        // Most of them were tried both ways.
        assert!((0..8).filter(|&n| [true, false].iter().all(|v| seen.iter().any(|s| s[n] == *v))).count() >= 5, "{seen:?}");
    }

    /// Nobody waits for what is not wanted any more, and a recording has no notes.
    #[test]
    fn gives_up_when_it_is_told_to() {
        let open = |name: &str| Song::open(format!("{}/testdata/{name}", env!("CARGO_MANIFEST_DIR")).as_ref()).map_err(|e| e.to_string()).unwrap();
        assert_eq!(work(&open("demo.mod"), 0, 600.0, &Struck::default(), &|| false), Work::default());
        assert_eq!(work(&open("tone.flac"), 0, 600.0, &Struck::default(), &|| true), Work::default());
        assert!(!rebuildable(&open("tone.flac"), 0, 600.0) && !rebuildable(&open("demo.ahx"), 0, 600.0));
    }
}
