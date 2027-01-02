//! Which parts of `Enhanced` have something to do in a song, whether they are on or not.
//!
//! Each of them does nothing where it finds nothing: a song without long notes gets no movement, and one without a clear
//! tone has nothing for a synthesizer to play. Here the notes are gone through as the engine gets them, with the points of
//! the samples as they are, and each part is asked in turn. The tests hold that against what comes out with a part and without.
use super::front::{Front, Lies, Note, Sound, Stretch};
use super::movement::{PATIENCE, SLOWEST};
use super::patch::{patch, Patch};
use super::restore::{self, Care, Recipe};
use super::strand::{dies_away, falls_fast};
use super::struck::Struck;
use super::variation::Hits;
use super::{Mode, Quality, front};
use crate::Audible;
use crate::formats::pt::Tracker;
use crate::song::Song;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Work {
    /// Whether its notes are the Amiga's and nearly right.
    pub untrue: bool,
    /// Notes that stand still long enough to be moved.
    pub movement: bool,
    pub varied: bool,
    /// Drums that lose their voice before they are over.
    pub ringing: bool,
    /// How many different samples are heard, with what they go on with, and in how many of them these find something to do.
    pub sounds: usize,
    pub loops: usize,
    pub hiss: usize,
    pub fresh: usize,
    pub flows: usize,
    pub tails: usize,
    pub peaks: usize,
    pub rebuilt: usize,
    /// How many of those are made fuller, for they are thin and no drums.
    pub fuller: usize,
    /// And how many are played by several voices.
    pub several: usize,
    /// How many of them are in stereo.
    pub stereo: usize,
    /// Of loops, hiss, fresh, flows, tails and peaks: those in samples that a synthesizer makes from numbers alone, if it is on. Nothing of
    /// the sample is heard then.
    pub gone: [usize; 6],
    /// Those last ones, by the instrument they belong to.
    pub synths: Vec<Rebuilt>,
    /// All that is heard of what the song has brought along, one by one.
    pub heard: Vec<Heard>,
}

/// Something of the song's own that is heard, and what there is to do in it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Heard {
    /// See `Listed::id`.
    pub id: u32,
    /// Points in a second, the fewest and the most. Nought if it has none.
    pub rates: [f64; 2],
    /// Where it lies, for songs that have no list of their samples.
    pub lies: Option<Lies>,
    /// Loops, hiss, fresh, flows, tails, both sides and peaks, as they are counted in `Work`.
    pub finds: [bool; 7],
    pub synth: Option<(Recipe, Option<Patch>)>,
    /// If the synthesizer is on, nothing is heard of the sample itself, and none of the others has anything to do.
    pub alone: bool,
    /// How much was heard of what `synth` is about.
    pub loud: f64,
}

/// An instrument that a synthesizer can play.
#[derive(Debug, Clone, PartialEq)]
pub struct Rebuilt {
    /// `Note::who`; `Song::instrument` knows its number and its name.
    pub who: u32,
    pub known: Recipe,
    /// What it became, or what the sample of it became that is heard most.
    pub patch: Option<Patch>,
    loud: f64,
    /// So many of the samples that are heard are its.
    pub samples: usize,
    /// Which voices play it from its beginning, for only then the synthesizer does.
    pub voices: Audible,
}

/// A sample and its loop, for whoever wants to look at them later.
struct Part {
    who: u32,
    /// In the list of `Heard`.
    id: u32,
    voices: Audible,
    x: Stretch,
    then: Option<Stretch>,
    care: Care,
    finer: usize,
    stereo: bool,
    /// How long it was heard, louder for more, and whether it got as far as its end.
    loud: f64,
    ended: bool,
}

#[derive(Default)]
struct Voice {
    /// What it plays, how many points of that were heard, and how fast.
    part: Option<usize>,
    /// It began at its beginning.
    whole: bool,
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
    heard: HashMap<u32, Heard>,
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
    fn part(&mut self, x: &Stretch, then: Option<&Stretch>, care: Care, finer: usize, stereo: bool) -> Option<usize> {
        // A sample that begins further on is the same one.
        let ([a, start, len], [_, from, long]) = (place(x), then.map_or([0; 3], place));
        let key = [a, start + len, from, long, 0];
        if let Some(&k) = self.known.get(&key) {
            if self.parts[k].x.len < x.len {
                // Until now it was never heard from its beginning.
                (self.parts[k].x, self.parts[k].voices) = (x.clone(), Audible::NONE);
            }
            return Some(k);
        }
        if self.parts.len() == MOST {
            return None;
        }
        self.parts.push(Part { who: 0, id: 0, voices: Audible::NONE, x: x.clone(), then: then.cloned(), care, finer, stereo, loud: 0.0, ended: false });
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
            let (mut at, mut whole) = (v.at, v.whole);
            let mut turns = true;
            // What the sound chip of the Atari plays is made of steps, and nobody restores those.
            if let (Sound::Pcm { speed, now, then, side, .. }, true) = (&n.sound, !atari) {
                if let Some(x) = now {
                    (part, at) = (self.part(x, then.as_ref(), front.care(i), front.finer() as usize, side.is_some()), 0.0);
                    whole = part.is_some_and(|p| self.parts[p].x.len == x.len);
                }
                turns = part.is_none_or(|p| at >= self.parts[p].x.len as f64);
                at += speed * long;
                if let Some(p) = part.map(|p| &mut self.parts[p]) {
                    p.loud += loud;
                    if whole && loud > 0.0 {
                        (p.who, p.voices) = (n.who, p.voices.with(n.seat.map_or(i, |s| s.channel)));
                    }
                    p.ended |= loud > 0.0 && at >= p.x.len as f64;
                }
            } else {
                (part, whole) = (None, false);
            }
            if let Some(mut p) = front.played(i).filter(|p| loud > 0.0 && p.id > 0) {
                // The chip begins again at the end of whatever it plays, unless it is told something else in time. That is only a
                // loop where somebody lets it.
                p.lies = p.lies.map(|(whole, around)| (whole, around.filter(|_| turns)));
                let h = self.heard.entry(p.id).or_insert_with(|| Heard { id: p.id, rates: [p.rate; 2], lies: p.lies, ..Heard::default() });
                h.rates = [h.rates[0].min(p.rate), h.rates[1].max(p.rate)];
                // The longest that is heard of it. Its loop may be known only later.
                let long = |l: &Option<Lies>| l.map_or((0, false), |l| (l.0[1], l.1.is_some()));
                if long(&p.lies) > long(&h.lies) {
                    h.lies = p.lies;
                }
                if let (Some(part), Sound::Pcm { .. }) = (part, &n.sound) {
                    self.parts[part].id = p.id;
                }
            }
            self.all += loud;
            let still = if still { self.voices[i].still + long } else { 0.0 };
            self.found.movement |= still > f64::from(PATIENCE[0]) && loud > 0.0;
            self.voices[i] = Voice { part, whole, at, last: Some(n.clone()), still };
        }
    }

    /// Whether what a voice still plays would go on dying away if something else took its place.
    fn rings(&self, v: &Voice, last: &Note, struck: &Struck) -> bool {
        let (Sound::Pcm { speed, then, .. }, Some(p)) = (&last.sound, v.part.map(|p| &self.parts[p])) else { return false };
        let at = v.at as usize;
        at < p.x.len && dies_away(&p.x, at, then.as_ref(), *speed) && (last.tone <= 0.0 || struck.has(last.who) && falls_fast(&p.x, *speed))
    }

    /// Looks at the samples, for as long as they are wanted.
    fn read(&self, struck: &Struck, wanted: &dyn Fn() -> bool) -> Work {
        let mut all = self.found.clone();
        let mut heard = self.heard.clone();
        for p in self.parts.iter().filter(|p| p.loud > 0.0).take_while(|_| wanted()) {
            let (x, then) = p.points();
            let [loops, hiss, tails, flows, fresh, peaks] = restore::works(&x, then.as_deref(), p.care);
            all.sounds += 1;
            if p.stereo {
                // Nothing is done to them that could make one side longer than the other, and a synthesizer has only learnt to
                // play samples with one.
                all.stereo += 1;
            }
            all.loops += usize::from(loops && p.ended);
            all.hiss += usize::from(hiss);
            all.fresh += usize::from(fresh && p.ended && !p.stereo);
            all.flows += usize::from(flows && p.ended && !p.stereo);
            all.tails += usize::from(tails && p.ended && !p.stereo);
            all.peaks += usize::from(peaks && !p.stereo);
            let mut one = heard.get_mut(&p.id);
            if let Some(h) = &mut one {
                let finds = [loops && p.ended, hiss, fresh && p.ended && !p.stereo, flows && p.ended && !p.stereo, tails && p.ended && !p.stereo, p.stereo, peaks && !p.stereo];
                h.finds.iter_mut().zip(finds).for_each(|(old, new)| *old |= new);
            }
            let Some(known) = restore::playable(&x, then.as_deref()).filter(|_| !p.stereo) else { continue };
            all.rebuilt += 1;
            let [thin, several] = if struck.has(p.who) { [false; 2] } else { restore::voices(&x, then.as_deref(), known) };
            all.fuller += usize::from(thin);
            all.several += usize::from(several);
            let set = patch(&x, then.as_deref());
            let alone = matches!(known, Recipe::Oscillators(..)) || matches!(known, Recipe::Numbers(..)) && then.is_none();
            if let Some(h) = one.filter(|h| p.loud > h.loud) {
                (h.synth, h.alone, h.loud) = (Some((known, set)), alone, p.loud);
            }
            if alone {
                let found = [loops && p.ended, hiss, fresh && p.ended, flows && p.ended, tails && p.ended, peaks];
                all.gone.iter_mut().zip(found).for_each(|(n, is)| *n += usize::from(is));
            }
            match all.synths.iter_mut().find(|s| (s.who, s.known) == (p.who, known)) {
                Some(s) => {
                    (s.samples, s.voices) = (s.samples + 1, s.voices.or(p.voices));
                    if p.loud > s.loud {
                        (s.patch, s.loud) = (set, p.loud);
                    }
                }
                None => all.synths.push(Rebuilt { who: p.who, known, patch: set, loud: p.loud, samples: 1, voices: p.voices }),
            }
        }
        all.synths.sort_by_key(|s| s.who);
        all.heard = heard.into_values().collect();
        all.heard.sort_by_key(|h| h.id);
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
            wanting -= if !p.stereo && restore::playable(&x, then.as_deref()).is_some() { p.loud } else { 0.0 };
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
    let amiga = matches!(song, Song::Pt(s) if s.made_with != Tracker::Other) || matches!(song, Song::Ahx(_) | Song::Aon(_) | Song::Fc(_)) || matches!(song, Song::Tfmx(_)) && !song.atari();
    all.found.untrue = amiga && wanted();
    all.read(struck, wanted)
}

/// Whether a synthesizer can play at least half of what is heard in a tune, instead of samples.
pub fn rebuildable(song: &Song, tune: usize, seconds: f64) -> bool {
    let mut all = Listener::default();
    if !song.recorded() {
        all.follow(song, tune, seconds, &Struck::default(), false, &|| true);
    }
    all.mostly()
}

/// What is heard of so many ticks.
#[cfg(test)]
pub(super) fn heard_in(front: &mut dyn Front, ticks: usize) -> Vec<Heard> {
    let mut l = Listener::default();
    for t in 0..ticks {
        let Some(clocks) = front.advance() else { break };
        l.hear(&front.notes(), front, false, &Struck::default(), t as f64 * 0.02, clocks as f64 / front.clock());
    }
    l.heard.into_values().collect()
}

#[cfg(test)]
mod tests {
    use super::super::{Options, Stage, analyse, chairs::Chairs, render, tones, written::Written};
    use super::*;

    /// What Steady hiss does to every loop it changes: how alike two times around are above 2 kHz before and after, how much each of
    /// six bands changes, and how long it takes. SONGS is a file with one path in each line.
    #[test]
    #[ignore = "asks for songs"]
    fn what_fresh_hiss_does_to_loops() {
        let names = std::fs::read_to_string(std::env::var("SONGS").unwrap()).unwrap();
        for name in names.lines() {
            let Ok(song) = Song::open(name.as_ref()) else { continue };
            let mut l = Listener::default();
            l.follow(&song, 0, 120.0, &Struck::default(), false, &|| true);
            for p in l.parts.iter().filter(|p| p.loud > 0.0 && p.ended && !p.stereo) {
                let (x, Some(l)) = p.points() else { continue };
                let begun = std::time::Instant::now();
                let Some(h) = super::super::hiss::listen(&l, p.care.up).filter(|h| h.comes_round()) else { continue };
                let new = h.renew(&x, &l, p.care.rate).1;
                let took = begun.elapsed().as_secs_f64();
                // The difference to the point before is a simple way to hear mostly what is high.
                let high = |k: usize| (0..l.len()).map(|i| f64::from(new[(k * l.len() + i + 1) % new.len()] - new[k * l.len() + i])).collect::<Vec<_>>();
                let (a, b) = (high(0), high(1));
                let power = |x: &[f64]| x.iter().map(|v| v * v).sum::<f64>();
                let alike = a.iter().zip(&b).map(|(a, b)| a * b).sum::<f64>() / (power(&a) * power(&b)).sqrt();
                // Both as long, or a click where they are joined is not counted as often in one.
                let by = super::super::tones::bands_against([&[], &l.repeat(new.len() / l.len())], [&[], &new], 1);
                println!("FRESH alike {alike:5.2} against {:5.1} loop {:4.2} s by {by:5.1?} took {took:4.2} {} {}", h.against, l.len() as f64 / p.care.rate, p.who, name.rsplit('/').next().unwrap());
            }
        }
    }

    /// How strong each band of every sample is when a synthesizer plays it, against the sample itself. SONGS is a file with
    /// one path in each line. The last lines are for those that lost most. HOW tells of each sound at its own pitch how strong each
    /// band is in the sample, against all of it, and how much the beginning and the loop differ by themselves. With DUMP set to a
    /// folder, both are written there as numbers of 32 bits, to be looked at.
    #[test]
    #[ignore = "asks for songs"]
    fn what_a_synthesizer_does_to_the_bands() {
        use super::super::tones::{bands_finer, strong_finer};
        let names = std::fs::read_to_string(std::env::var("SONGS").unwrap()).unwrap();
        let mut all = Vec::new();
        for name in names.lines() {
            let Ok(song) = Song::open(name.as_ref()) else { continue };
            let mut l = Listener::default();
            l.follow(&song, 0, 60.0, &Struck::default(), false, &|| true);
            for p in l.parts.iter().filter(|p| p.loud > 0.0) {
                let (x, then) = p.points();
                let s = restore::rebuilt_for_a_test(&x, then.as_deref(), p.care);
                let Some(synth) = s.synth.as_ref() else { continue };
                let loop_ = |l: &Option<Stretch>| l.as_ref().map_or(Vec::new(), |l| l.data[l.start..l.start + l.len].to_vec());
                let (note, on) = synth.whole(p.care.rate, 1.0, 1.0, 0);
                let (was, is, round, goes) = (&s.data[..s.first], &note.data[note.start..note.start + note.len], loop_(&s.looped), loop_(&on));
                if let Ok(folder) = std::env::var("DUMP") {
                    let title = std::path::Path::new(name).file_stem().unwrap_or_default().to_string_lossy().into_owned();
                    for (what, x) in [("sample", was), ("note", is), ("sample-loop", &round), ("note-loop", &goes)] {
                        let bytes: Vec<u8> = x.iter().step_by(p.care.up / 2).flat_map(|v| v.to_le_bytes()).collect();
                        std::fs::write(format!("{folder}/{title} {}+{} {what}.f32", s.first / p.care.up, round.len() / p.care.up), bytes).unwrap();
                    }
                }
                println!("HOW {}+{} loud {:.1} by {} | {:>5.1?} | {:>5.1?} | {:>5.1?} | {}", x.len(), then.as_ref().map_or(0, Vec::len), p.loud, synth.colour(), strong_finer([was, &round], p.care.up),
                    bands_finer([was, &[]], [is, &[]], p.care.up), if round.is_empty() { [0.0; 10] } else { bands_finer([&round, &round], [&goes, &goes], p.care.up) }, name.rsplit('/').next().unwrap());
                for (higher, touch, turn) in [(1.0, 1.0, 0), (1.0, 1.0, 2), (0.6, 1.0, 0), (1.6, 1.0, 0), (1.0, 0.5, 0)] {
                    let (note, on) = synth.whole(p.care.rate, higher, touch, turn);
                    let d = bands_finer([&s.data[..s.first], &loop_(&s.looped)], [&note.data[note.start..note.start + note.len], &loop_(&on)], p.care.up);
                    all.push((d.iter().copied().fold(0.0, f64::min), format!("{higher:<3} {touch:<3} {turn} {d:>5.1?} {:>6}+{:<6} {:>6.1} {}", x.len(), then.as_ref().map_or(0, Vec::len), p.loud, name.rsplit('/').next().unwrap())));
                }
            }
        }
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        all.iter().for_each(|a| println!("BAND {}", a.1));
        for under in [1.0, 2.0, 3.0, 5.0] {
            println!("BAND more than {under} dB lost in {} of {}", all.iter().filter(|a| a.0 < -under).count(), all.len());
        }
    }

    /// The notes of a synthesizer over whose loops lies new hiss, against the same without Steady hiss: how much each band changes,
    /// and how it lies against the sample itself, how thin the sound is said to be, and how long it takes to make the sample ready
    /// with either and with both. SONGS is a file with one path in each line.
    #[test]
    #[ignore = "asks for songs"]
    fn what_new_hiss_does_to_a_synthesizer() {
        use super::super::restore::{More, Top, restore_with};
        use super::super::tones::bands_against;
        let names = std::fs::read_to_string(std::env::var("SONGS").unwrap()).unwrap();
        for name in names.lines() {
            let Ok(song) = Song::open(name.as_ref()) else { continue };
            let mut l = Listener::default();
            l.follow(&song, 0, 60.0, &Struck::default(), false, &|| true);
            let all = l.all;
            for p in l.parts.iter().filter(|p| p.loud > 0.0 && p.ended && !p.stereo) {
                let (x, Some(l)) = p.points() else { continue };
                let Some(h) = super::super::hiss::listen(&l, p.care.up).filter(|h| h.comes_round()) else { continue };
                if tones::turn(&x, l.len()).is_none() { continue }
                let made = |rebuilt, fresh| {
                    let begun = std::time::Instant::now();
                    let s = restore_with(&x, Some(&l), Care { top: match p.care.top { Top::Drawn(_) => Top::Drawn, _ => Top::Heard }(More { rebuilt, fresh, ..More::NONE }), ..p.care });
                    (s, begun.elapsed().as_millis())
                };
                let ((plain, before), (_, hiss), (new, after)) = (made(true, false), made(false, true), made(true, true));
                let song = name.rsplit('/').next().unwrap();
                println!("BOTH {:5.1} dB, {}+{} points, {} times finer, {before} ms, {hiss} and {after} ms with both, {:4.1} % of all, {} {song}", h.against, x.len(), l.len(), p.care.up, 100.0 * p.loud / all, p.who);
                let (Some(was), Some(is)) = (&plain.synth, &new.synth) else { println!("BOTH no synthesizer: {} {}", plain.synth.is_some(), new.synth.is_some()); continue };
                println!("BOTH room {:.2} and {:.2}: {} | {}", was.room(), is.room(), was.colour(), is.colour());
                for (higher, touch, turn) in [(1.0, 1.0, 0), (0.6, 1.0, 1), (1.6, 1.0, 2), (1.0, 0.5, 0)] {
                    let begun = std::time::Instant::now();
                    let part = |s: &Stretch| s.data[s.start..s.start + s.len].to_vec();
                    let [(a, b), (c, d)] = [was, is].map(|s| { let (n, l) = s.whole(p.care.rate, higher, touch, turn); (part(&n), l.map_or(Vec::new(), |l| part(&l))) });
                    let took = begun.elapsed().as_millis();
                    // Both for as long, or what comes before the loop would count for more in one of them.
                    let on = |l: &[f32]| l.iter().copied().cycle().take(b.len().max(d.len())).collect::<Vec<f32>>();
                    let own = plain.looped.as_ref().map_or(Vec::new(), part);
                    let [new, sample] = [(&a[..], &b), (&plain.data[..plain.first], &own)].map(|(x, l)| bands_against([x, &on(l)], [&c, &on(&d)], p.care.up));
                    println!("BOTH {higher:<3} {touch:<3} {turn} {new:>5.1?} sample {sample:>5.1?} loop {} and {} points, {took} ms", b.len(), d.len());
                }
            }
        }
    }

    /// The same for hits that ring out with Full tails. Before the cut the note is held against that without it, and after it against
    /// the sample.
    #[test]
    #[ignore = "asks for songs"]
    fn what_a_tail_does_to_a_synthesizer() {
        use super::super::restore::{More, Top, restore_with};
        use super::super::tones::bands_against;
        let names = std::fs::read_to_string(std::env::var("SONGS").unwrap()).unwrap();
        for name in names.lines() {
            let Ok(song) = Song::open(name.as_ref()) else { continue };
            let mut l = Listener::default();
            l.follow(&song, 0, 60.0, &Struck::default(), false, &|| true);
            for p in l.parts.iter().filter(|p| p.loud > 0.0 && p.ended && !p.stereo) {
                let (x, None) = p.points() else { continue };
                let Some((n, tail)) = super::super::tail::after(&x, p.care.rate) else { continue };
                if restore::playable(&x, None) != Some(Recipe::Overtones) { continue }
                let made = |tail| {
                    let begun = std::time::Instant::now();
                    let s = restore_with(&x, None, Care { top: match p.care.top { Top::Drawn(_) => Top::Drawn, _ => Top::Heard }(More { rebuilt: true, tail, ..More::NONE }), ..p.care });
                    (s, begun.elapsed().as_millis())
                };
                let ((plain, before), (rings, after)) = (made(false), made(true));
                let song = name.rsplit('/').next().unwrap();
                println!("TAIL {}+{} points, {} times finer, {before} and {after} ms, {:4.1} % of all, {} {song}", x.len(), tail.len(), p.care.up, 100.0 * p.loud / l.all, p.who);
                let (Some(was), Some(is)) = (&plain.synth, &rings.synth) else { println!("TAIL no synthesizer: {} {}", plain.synth.is_some(), rings.synth.is_some()); continue };
                let turn = 4.0 * tones::turn(&x, 0).map_or(0.0, |t| t.0);
                println!("TAIL room {:.2} and {:.2}", was.room(), is.room());
                // As it was sampled it is the sample itself. Where is it furthest from that after the cut, against the loudest of it?
                let power = |x: &[f32]| x.chunks(40 * p.care.up).map(|x| x.iter().map(|v| f64::from(v * v)).sum::<f64>()).collect::<Vec<_>>();
                let (sample, note) = (&rings.data[..rings.first], is.whole(p.care.rate, 1.0, 1.0, 0).0.data);
                let (all, off) = (power(sample), power(&note[n * p.care.up..rings.first].iter().zip(&sample[n * p.care.up..]).map(|(a, b)| a - b).collect::<Vec<_>>()));
                let (top, most) = (all.iter().copied().fold(1e-15, f64::max), off.iter().copied().enumerate().fold((0, 1e-15), |a, b| if b.1 > a.1 { b } else { a }));
                let rings_on = power(&note[rings.first..]).into_iter().fold(1e-15, f64::max);
                println!("TAIL off {:.0} dB at {} of {}, after its end {:.0} dB", 10.0 * (most.1 / top).log10(), n + 40 * most.0, n + tail.len(), 10.0 * (rings_on / top).log10());
                for (higher, touch, turns) in [(1.0f64, 1.0, 0), (0.6, 1.0, 1), (1.6, 1.0, 2), (1.0, 0.5, 0)] {
                    let [a, b] = [was, is].map(|s| s.whole(p.care.rate, higher, touch, turns).0.data);
                    let (slower, up) = (higher.powf(0.75), p.care.up as f64);
                    let own = (((n as f64 - turn) * up * slower) as usize).min(a.len());
                    let from = (n as f64 + turn / 4.0) * up;
                    let (sample, note) = (&rings.data[(from as usize).min(rings.first)..rings.first], &b[(from * slower) as usize..(rings.first as f64 * slower) as usize]);
                    let longer = 10.0 * (note.len() as f64 / sample.len() as f64).log10();
                    // The measure looks at 1024 points at a time.
                    if note.len() < 2048 * p.care.up { continue }
                    println!("TAIL {higher:<3} {touch:<3} before {:>5.1?} after {:>5.1?}", bands_against([&a[..own], &[]], [&b[..own], &[]], p.care.up), bands_against([sample, &[]], [note, &[]], p.care.up).map(|d| d - longer));
                }
            }
        }
    }

    /// Clicks in what a synthesizer plays that the sample has not: SONGS is a file with one path in each line. Every sound that
    /// it can play is heard higher, lower, softer and stronger. With FRESH set those alone whose loops get new hiss, and with that,
    /// and with TAILS=1 those that ring out for longer. TAILS=0 plays the same ones without that.
    #[test]
    #[ignore = "asks for songs"]
    fn where_a_synthesizer_clicks() {
        use super::super::instead::tests::{clicks_of, strokes_of};
        use super::super::restore::{More, Top};
        let names = std::fs::read_to_string(std::env::var("SONGS").unwrap()).unwrap();
        let (fresh, tails) = (std::env::var("FRESH").is_ok(), std::env::var("TAILS").ok());
        let (mut sounds, mut notes, mut bad) = (0, 0, 0);
        for name in names.lines() {
            let Ok(song) = Song::open(name.as_ref()) else { continue };
            let mut l = Listener::default();
            l.follow(&song, 0, 40.0, &Struck::default(), false, &|| true);
            println!("SONG {name}");
            for p in l.parts.iter().filter(|p| p.loud > 0.0) {
                let (x, then) = p.points();
                if fresh && !(p.ended && !p.stereo && restore::works(&x, then.as_deref(), p.care)[4]) { continue }
                if tails.is_some() && !(p.ended && !p.stereo && then.is_none() && super::super::tail::after(&x, p.care.rate).is_some()) { continue }
                let top = match p.care.top { Top::Drawn(_) => Top::Drawn, _ => Top::Heard };
                let care = if fresh || tails.is_some() { Care { top: top(More { rebuilt: true, fresh, tail: tails.as_deref() == Some("1"), ..More::NONE }), ..p.care } } else { p.care };
                let s = restore::rebuilt_for_a_test(&x, then.as_deref(), care);
                let Some(synth) = s.synth.as_ref() else { continue };
                sounds += 1;
                for (higher, touch, more) in strokes_of(&s, synth, p.care.rate).into_iter().filter(|s| s.2 > 6.0) {
                    println!("STROKE {higher:<4} {touch:<3} {more:>5.1} dB more at the beginning of {}+{} {}", x.len(), then.as_ref().map_or(0, Vec::len), name.rsplit('/').next().unwrap());
                }
                for (higher, touch, was, is) in clicks_of(&s, synth, p.care.rate) {
                    notes += 1;
                    if !is.is_empty() {
                        bad += 1;
                        let most = is.iter().fold((0, 0.0), |a, b| if b.1 > a.1 { *b } else { a });
                        println!("CLICK {higher:<4} {touch:<3} {was:>5.1} in the sample; {:>3}, {:>5.0} times at {:>7} of {}+{} {}", is.len(), most.1, most.0 / p.care.up, x.len(), then.as_ref().map_or(0, Vec::len), name.rsplit('/').next().unwrap());
                    }
                }
            }
        }
        println!("CLICKS in {bad} of {notes} notes, {sounds} sounds");
    }

    /// What is said about a part, against what comes out with nothing else on: if it is to do something it does, and if not
    /// there is nothing that anybody could hear.
    #[test]
    fn what_is_said_to_work_does() {
        const LONG: f64 = 6.0;
        let one = &|name: &str| {
            let song = Song::open(format!("{}/testdata/{name}", env!("CARGO_MANIFEST_DIR")).as_ref()).map_err(|e| e.to_string()).unwrap();
            let struck = analyse(&song, 0).struck;
            let w = work(&song, 0, LONG, &struck, &|| true);
            let none = Options { max_seconds: LONG, movement: false, variation: false, placed: false, chairs: Chairs::default(), written: Written::default(), ringing: false, clean_loops: false, both_sides: false, struck, room: 0.0, body: 0.0, stage: Stage::Off, ..Options::default() };
            // What dies away after them has other notes in it.
            let play = |o: &Options| render(&song, Mode::Enhanced, o).into_iter().take((LONG * 48_000.0) as usize).collect::<Vec<_>>();
            let plain = play(&none);
            let parts = [
                (w.movement, Options { movement: true, ..none }),
                (w.varied, Options { variation: true, ..none }),
                (w.ringing, Options { ringing: true, ..none }),
                (w.loops > 0, Options { clean_loops: true, ..none }),
                (w.hiss > 0, Options { less_hiss: true, ..none }),
                (w.fresh > 0, Options { fresh_hiss: true, ..none }),
                (w.flows > 0, Options { flowing_loops: true, ..none }),
                (w.tails > 0, Options { full_tails: true, ..none }),
                (w.peaks > 0, Options { full_peaks: true, ..none }),
                (w.rebuilt > 0, Options { rebuilt: true, ..none }),
                (w.stereo > 0, Options { both_sides: true, ..none }),
                (w.fuller > 0, Options { rebuilt: true, fuller: true, ..none }),
                (w.several > 0, Options { rebuilt: true, voices: true, ..none }),
            ];
            assert!(w.sounds > 0 || matches!(name, "demo.ahx" | "atari.tfx"), "{name}");
            for (n, (said, o)) in parts.into_iter().enumerate() {
                let x = play(&o);
                // This one belongs to another.
                let plain = &if o.fuller || o.voices { play(&Options { fuller: false, voices: false, ..o }) } else { plain.clone() };
                let power = |x: &mut dyn Iterator<Item = f32>| x.map(|v| f64::from(v).powi(2)).sum::<f64>();
                let apart = power(&mut x.iter().flatten().zip(plain.iter().flatten()).map(|(a, b)| a - b));
                let share = 10.0 * (apart / power(&mut plain.iter().flatten().copied()) + 1e-30).log10();
                assert!(if said { share > -200.0 } else { share < -45.0 }, "{name}, part {n}: {said}, {share:.0} dB");
            }
            parts.map(|p| p.0)
        };
        let seen: Vec<[bool; 13]> = std::thread::scope(|s| {
            let all = ["demo.mod", "demo.xm", "demo.it", "demo.ahx", "demo4.ml", "demo4.aon", "demo.fc", "demo.tfx", "stereo.it"].map(|name| s.spawn(move || one(name)));
            all.into_iter().map(|t| t.join().unwrap()).collect()
        });
        // Most of them were tried both ways.
        assert!((0..13).filter(|&n| [true, false].iter().all(|v| seen.iter().any(|s| s[n] == *v))).count() >= 6, "{seen:?}");
    }

    /// The voices in which a synthesizer is said to play are those in which it does. PLACE is a folder with more songs.
    #[test]
    fn synthesizers_play_in_the_voices_that_are_told() {
        const LONG: f64 = 20.0;
        let own = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata");
        let more = std::env::var("PLACE").ok();
        let demos = |p: &std::path::PathBuf| more.is_some() || ["demo.mod", "demo.xm", "demo.it", "demo.s3m", "demo4.ml", "demo4.aon", "demo.fc", "demo.tfx"].iter().any(|d| p.ends_with(d));
        let files: Vec<_> = std::fs::read_dir(more.as_ref().map_or(own, Into::into)).unwrap().map(|f| f.unwrap().path()).filter(demos).collect();
        let one = |file: &std::path::PathBuf| {
            let song = Song::open(file).ok()?;
            let w = work(&song, 0, LONG, &Struck::default(), &|| true);
            assert_eq!(w.synths.iter().map(|s| s.samples).sum::<usize>(), w.rebuilt);
            let told = w.synths.iter().fold(Audible::NONE, |all, s| all.or(s.voices));
            let seen = |rebuilt: bool| {
                let o = Options { max_seconds: LONG, rebuilt, stage: Stage::Off, room: 0.0, ..Options::default() };
                let (mut p, mut block, mut all) = (super::super::Player::new(&song, Mode::Enhanced, &o), super::super::Block::default(), Audible::NONE);
                while p.time() < LONG - 0.1 && p.next_block(&mut block) {
                    // Those that cannot be heard are not counted.
                    all = (0..block.voices.len()).filter(|v| block.synths.has(*v) && block.voices[*v].iter().any(|s| s.abs() > 1e-3)).fold(all, Audible::with);
                }
                all
            };
            assert_eq!(seen(false), Audible::NONE);
            let named = w.synths.iter().filter(|s| !song.instrument(s.who).0.is_empty()).count();
            assert_eq!(named, w.synths.len());
            let (seen, list) = (seen(true), |a: Audible| (0..64).filter(|v| a.has(*v)).collect::<Vec<_>>());
            println!("{}: {} told {:?}, seen {:?}; {:?}", file.file_name()?.to_string_lossy(), w.rebuilt, list(told), list(seen), w.synths.iter().map(|s| song.instrument(s.who)).collect::<Vec<_>>());
            Some((told == seen, w.rebuilt > 0))
        };
        let seen: Vec<_> = std::thread::scope(|s| {
            let all: Vec<_> = files.chunks(files.len().div_ceil(4).max(1)).map(|f| s.spawn(move || f.iter().filter_map(one).collect::<Vec<_>>())).collect();
            all.into_iter().flat_map(|t| t.join().unwrap()).collect()
        });
        assert!(seen.iter().any(|s| s.1));
        assert!(more.is_some() || seen.iter().all(|s| s.0));
    }

    /// Every sample that is heard in the songs of LIST, a path in each line, and what can play it. OUT gets a line for each of them,
    /// OUT.raw the points of those with a clear tone or a loop of few points, and OUT.songs a line for every song, also when nothing was found in it or it
    /// cannot be read. Of each sound the first 16384 points are kept, and after them the first 4096 of its loop; with WHOLE set, all of both. For the
    /// survey in docs/research-recreating-sounds.md.
    #[test]
    #[ignore = "needs a list of songs"]
    fn catalogue() {
        use std::{fs::File, io::Write, panic::AssertUnwindSafe, sync::Mutex, sync::atomic::{AtomicUsize, Ordering}};
        const SECONDS: f64 = 150.0;
        let list = std::fs::read_to_string(std::env::var("LIST").unwrap()).unwrap();
        let files: Vec<&str> = list.lines().collect();
        let to = std::env::var("OUT").unwrap();
        let out = Mutex::new((File::create(&to).unwrap(), File::create(to.clone() + ".raw").unwrap(), File::create(to + ".songs").unwrap(), 0usize));
        let next = AtomicUsize::new(0);
        let whole = std::env::var_os("WHOLE").is_some();
        std::thread::scope(|s| for _ in 0..4 { s.spawn(|| while let Some(f) = files.get(next.fetch_add(1, Ordering::Relaxed)) {
            let found = std::panic::catch_unwind(AssertUnwindSafe(|| {
                let song = Song::open(f.as_ref()).map_err(|e| e.to_string())?;
                let mut l = Listener::default();
                l.follow(&song, song.tunes().first().map_or(0, |t| t.0), SECONDS, &Struck::default(), false, &|| true);
                Ok::<_, String>(l.parts.iter().filter(|p| p.loud > 0.0).map(|p| {
                    let (x, turns) = p.points();
                    let how = match restore::playable(&x, turns.as_deref()) {
                        // One turn of a waveform or some, too little to follow a tone in, but often from a synthesizer.
                        None if x.len() < 2048 && turns.as_ref().is_some_and(|t| t.len() > 7) => "short",
                        None => "-",
                        Some(restore::Recipe::Overtones) => "tone",
                        Some(restore::Recipe::Numbers(n, _) | restore::Recipe::Oscillators(n, _)) => n,
                    };
                    let (n, name) = song.instrument(p.who);
                    (n, name.replace(['\t', '\r', '\n'], " "), p.loud / l.all, p.care.rate, how, x, turns.unwrap_or_default())
                }).collect::<Vec<_>>())
            })).unwrap_or_else(|_| Err("panicked".into()));
            let mut o = out.lock().unwrap();
            let told = match &found {
                Ok(all) => format!("{}\t{}\t", all.len(), all.iter().filter(|a| !["-", "short"].contains(&a.4)).count()),
                Err(e) => format!("0\t0\t{}", e.replace(['\t', '\r', '\n'], " ")),
            };
            writeln!(o.2, "{f}\t{told}").unwrap();
            for (n, name, loud, rate, how, x, turns) in found.unwrap_or_default() {
                let kept = if how == "-" { (0, 0) } else if whole { (usize::MAX, usize::MAX) } else { (16384, 4096) };
                let raw: Vec<u8> = x.iter().take(kept.0).chain(turns.iter().take(kept.1)).flat_map(|v| ((v * 32767.0) as i16).to_le_bytes()).collect();
                let at = o.3;
                o.1.write_all(&raw).unwrap();
                o.3 += raw.len() / 2;
                writeln!(o.0, "{f}\t{n}\t{name}\t{loud:.5}\t{rate:.0}\t{how}\t{at}\t{}\t{}", x.len(), turns.len()).unwrap();
            }
        }); });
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
