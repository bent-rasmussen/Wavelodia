//! Several voices for one that is thin.
//!
//! A synthesizer that plays one note with several oscillators, each a little out of tune, sounds larger than with one.
//! Here the same note is read four times more, two of them for each side. The straight one stays in the middle, exactly
//! at its pitch, and all of it is as loud as that one was. See docs/techniques.md for what was tried.
use super::dsp::smoothstep;
use super::front::{Note, Sound, Stretch};
use super::instead::Voices;
use super::many;
use super::strand::{Curve, Strand};
use std::f64::consts::{FRAC_1_SQRT_2, TAU};

/// Which side each copy is on, and how much of `CENTS` it is away.
const PLACES: [(usize, f64); 4] = [(0, 1.0), (1, -1.0), (0, -0.55), (1, 0.55)];
/// For a note of `MIDDLE` Hz. Deep ones are further apart than high ones, or they would hardly move.
const CENTS: f64 = 10.0;
const MIDDLE: f64 = 260.0;
/// How far each wanders by itself, in cents.
const DRIFT: f64 = 2.0;
/// How strong the copies on a side are against the straight sound.
const STRENGTH: f32 = 1.1;
/// Below so many Hz there are none, for the bottom is held together by being one.
const LOW: f64 = 180.0;
/// Seconds after the stroke in which they come in, so that the stroke stays one.
const COMES: [f32; 2] = [0.02, 0.12];
/// They begin up to so many seconds further on, or as much as one turn: together they would make the beginning thin.
const AHEAD: f64 = 0.012;
/// How restless a sound may be, in dB, and still get all of this, and from where on it gets none. Two oscillators have 4,
/// and one with another that is 10 dB softer has 1.5.
const RESTLESS: [f32; 2] = [1.3, 3.0];
/// How strong its other overtones are against the first, in dB. Each beats at a pace of its own, and that is what makes it live. A
/// tone with hardly any only grows louder and softer, so it gets half.
const PURE: [f32; 2] = [-22.0, -14.0];
/// How far a voice wanders that has a pitch of its own, in cents.
const WANDERS: f64 = 0.4;
/// Less than this nobody hears.
const LEAST: f32 = 0.1;
/// A share of it if the composer has another voice play the same.
const DOUBLED: f32 = 0.35;
/// Seconds over which all together are as loud as the straight sound alone.
const EVEN: f64 = 0.12;

/// Any number from 0 to 1, but always the same one for `n`.
fn chance(n: u64) -> f64 {
    let mut x = n.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ x >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ x >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((x ^ x >> 31) >> 11) as f64 / (1u64 << 53) as f64
}

/// How a copy wanders: two slow waves, each with its strength, its Hz and where in its turn it begins.
fn waves(seed: u64) -> [(f64, f64, f64); 2] {
    let own = |k: u64| chance(seed * 8 + k + 977);
    [(0.6, 0.07 + 0.12 * own(0), own(4)), (0.4, 0.23 + 0.31 * own(1), own(5))]
}

/// The sum of that over all seconds from one time to another.
fn drifted(seed: u64, from: f64, to: f64) -> f64 {
    waves(seed).iter().map(|(much, pace, begins)| {
        let at = |time: f64| (TAU * (time * pace + begins)).cos();
        much * (at(from) - at(to)) / (TAU * pace)
    }).sum()
}

/// How thin a sound is that moves so much by itself, 0..=1. One that is not at all stays as it is.
pub fn thin(restless: f64) -> f32 {
    1.0 - smoothstep(RESTLESS[0], RESTLESS[1], restless as f32)
}

/// How much of the copies is for a thin one whose other overtones are so strong.
pub fn share(above_first: f64) -> f32 {
    0.5 + 0.5 * smoothstep(PURE[0], PURE[1], above_first as f32)
}

/// How strong the copies of a voice's note are to be, if its sound has so much `room`.
pub fn strength(voice: usize, notes: &[Option<Note>], room: f32) -> f32 {
    let Some(note) = notes[voice].as_ref().filter(|n| n.tone > 0.0) else { return 0.0 };
    let same = |n: &Note| n.who == note.who && n.gain > 0.0 && n.tone > 0.0 && matches!(n.sound, Sound::Pcm { .. }) && (n.tone / note.tone).log2().abs() < 0.4 / 12.0;
    let doubled = notes.iter().enumerate().any(|(i, n)| i != voice && n.as_ref().is_some_and(same));
    let much = STRENGTH * room * (0.4 + 0.6 * smoothstep(80.0, 260.0, note.tone)) * if doubled { DOUBLED } else { 1.0 };
    if much < LEAST { 0.0 } else { much }
}

struct Copy {
    strand: Strand,
    /// 0 is left and 1 is right. For one of several voices it is anywhere between -1 and 1.
    side: usize,
    aside: f64,
    cents: f64,
    seed: u64,
    /// Points of it that were gone when somebody last listened.
    gone: f64,
    ratio: f64,
}

/// The copies of one note.
pub struct Copies {
    all: Vec<Copy>,
    /// They are the voices of the note, and what they come to is no copy of something else.
    apart: bool,
    /// How strong they are to be against the straight sound, how strong they are now, and what comes with each point.
    much: f32,
    now: f32,
    step: f32,
    /// Seconds since it was struck.
    age: f64,
    /// What lies below `LOW` on each side, by a filter with two poles, and its pace.
    under: [[f64; 2]; 2],
    /// The same of the straight sound.
    bottom: [f64; 2],
    speed: f64,
    /// Power of the straight sound where there are copies, and of all together there, and what makes them alike. Of a whole bass most is
    /// the bottom, and all above it would get louder with the copies, and nobody would notice: the note would have another colour.
    power: [f64; 2],
    even: f32,
    pace: f64,
}

impl Copies {
    /// Of a note of `hz` that has `speed` points in a second and is heard at `rate`. `turn` counts those of this voice.
    pub fn new(now: &Stretch, then: Option<&Stretch>, curve: &Curve, [speed, rate, hz]: [f64; 3], voice: usize, turn: u64, much: f32) -> Self {
        let cents = CENTS * (MIDDLE / hz.clamp(40.0, 4000.0)).powf(0.3).clamp(0.6, 1.6);
        let all = PLACES.iter().enumerate().map(|(i, &(side, part))| {
            let seed = (voice * 16 + i) as u64;
            let gone = chance(seed << 32 | turn) * (speed / hz.max(1.0)).max(AHEAD * speed);
            let mut strand = Strand::new(now.clone(), then.cloned(), curve, speed / rate, 0.0);
            strand.skip(gone);
            Copy { strand, side, aside: 0.0, cents: cents * part, seed, gone, ratio: 1.0 }
        }).collect();
        Self { all, apart: false, much, now: 0.0, step: 0.0, age: 0.0, under: [[0.0; 2]; 2], bottom: [0.0; 2], speed: 1.0 - (-TAU * LOW / rate).exp(), power: [1e-9; 2], even: 1.0, pace: 1.0 / (EVEN * rate) }
    }

    /// The voices that a note is played by at `time`, after `passed` points of it. They bring their own strength.
    pub fn apart(Voices { now, then, places }: &Voices, curve: &Curve, [speed, rate]: [f64; 2], voice: usize, time: f64, passed: f64) -> Self {
        let all = places.iter().enumerate().map(|(i, p)| {
            // They wander on from one note to the next, as the oscillators of a synthesizer do.
            let seed = (voice * 16 + i) as u64;
            let mut strand = Strand::new(now.clone(), then.clone(), curve, speed / rate, 0.0);
            // Who jumps into the middle of a note finds them where they would have wandered to.
            let wandered = WANDERS / 1200.0 * std::f64::consts::LN_2 * drifted(seed, time - passed / speed.max(1.0), time) * speed;
            let gone = p.begins + (passed + wandered) * p.ratio;
            strand.skip(gone);
            Copy { strand, side: 0, aside: f64::from(p.side), cents: 1200.0 * p.ratio.log2(), seed, gone, ratio: p.ratio }
        }).collect();
        Self { all, apart: true, much: 1.0, now: 1.0, step: 0.0, age: COMES[1].into(), under: [[0.0; 2]; 2], bottom: [0.0; 2], speed: 1.0 - (-TAU * many::LOW / rate).exp(), power: [1e-9; 2], even: 1.0, pace: 0.0 }
    }

    pub fn is_apart(&self) -> bool {
        self.apart
    }

    /// The same note goes on with another stretch of sound, and nothing is struck.
    pub fn go_on(self, old: &Self) -> Self {
        Self { age: old.age, now: old.now, even: old.even, under: old.under, bottom: old.bottom, power: old.power, ..self }
    }

    /// What they go on with after this. If it is something `new` that is nothing for the voices of a note, and they stop then.
    pub fn then(&mut self, then: Option<&Stretch>, new: bool) {
        if new || !self.apart {
            let then = then.filter(|_| !self.apart);
            self.all.iter_mut().for_each(|c| c.strand.then = then.cloned());
        }
    }

    /// They have played this all the time that was skipped; see `Instead::arrive`.
    pub fn there(&mut self, now: &Stretch, then: Option<&Stretch>, curve: &Curve, step: f64) {
        for c in &mut self.all {
            c.strand = Strand::new(now.clone(), then.cloned(), curve, step, 0.0);
            c.strand.skip(c.gone);
        }
    }

    /// Before a tick of `n` points at `time`, in seconds, as is `long`.
    pub fn tick(&mut self, time: f64, n: usize, long: f64) {
        for c in &mut self.all {
            let drift: f64 = waves(c.seed).iter().map(|(much, pace, begins)| much * (TAU * (time * pace + begins)).sin()).sum();
            c.ratio = ((c.cents + if self.apart { WANDERS } else { DRIFT } * drift) / 1200.0).exp2();
        }
        if self.apart {
            return;
        }
        self.age += long;
        self.step = (self.much * smoothstep(COMES[0], COMES[1], self.age as f32) - self.now) / n.max(1) as f32;
    }

    /// Nobody listens to so many points, or so many seconds of it.
    pub fn skip(&mut self, points: f64, long: f64) {
        for c in &mut self.all {
            c.strand.skip(points * c.ratio);
            c.gone += points * c.ratio;
        }
        if long > 0.0 && !self.apart {
            self.age += long;
            self.now = self.much * smoothstep(COMES[0], COMES[1], self.age as f32);
        }
    }

    /// The next point of the copies on each side.
    pub fn next(&mut self, curve: &Curve, step: f64) -> [f32; 2] {
        if self.apart {
            let (mut middle, mut aside) = (0.0, 0.0);
            for c in &mut self.all {
                let x = f64::from(c.strand.next(curve, step * c.ratio));
                middle += x;
                aside += x * c.aside;
            }
            for low in &mut self.under[0] {
                *low += (aside - *low) * self.speed;
                aside -= *low;
            }
            return [(middle - aside) as f32, (middle + aside) as f32];
        }
        let mut s = [0.0f64; 2];
        for c in &mut self.all {
            s[c.side] += f64::from(c.strand.next(curve, step * c.ratio));
        }
        std::array::from_fn(|i| {
            let mut x = s[i] * FRAC_1_SQRT_2;
            for low in &mut self.under[i] {
                *low += (x - *low) * self.speed;
                x -= *low;
            }
            x as f32
        })
    }

    /// What of the straight sound lies where the copies are.
    fn above(&mut self, x: f32) -> f32 {
        let mut x = f64::from(x);
        for low in &mut self.bottom {
            *low += (x - *low) * self.speed;
            x -= *low;
        }
        x as f32
    }

    /// What they add to the straight sound `x` on each side, when all together is as loud as that.
    pub fn add(&mut self, x: f32, copies: [f32; 2]) -> [f32; 2] {
        if self.apart {
            return copies;
        }
        self.now += self.step;
        let x = self.above(x);
        let y = copies.map(|c| x + c * self.now);
        self.power[0] += (f64::from(x * x) + 1e-9 - self.power[0]) * self.pace;
        self.power[1] += (f64::from(y[0] * y[0] + y[1] * y[1]) * 0.5 + 1e-9 - self.power[1]) * self.pace;
        self.even = (self.power[0] / self.power[1]).sqrt().clamp(0.5, 1.4) as f32;
        y.map(|y| y * self.even - x)
    }

    /// The same while the note goes, and nothing about it changes any more.
    pub fn leave(&mut self, x: f32, copies: [f32; 2]) -> [f32; 2] {
        if self.apart {
            return copies;
        }
        let x = self.above(x);
        copies.map(|c| (x + c * self.now) * self.even - x)
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Mode, Options, Player, analyse};
    use super::*;
    use std::collections::BTreeMap;

    /// Who gets how much, and why. SONGS is a file with one path in each line, and SECONDS how much of each is read.
    #[test]
    #[ignore]
    fn who_gets_several_voices() {
        let names = std::fs::read_to_string(std::env::var("SONGS").unwrap()).unwrap();
        let seconds: f64 = std::env::var("SECONDS").ok().and_then(|s| s.parse().ok()).unwrap_or(120.0);
        let one = |path: &str| {
            let song = crate::Song::open(std::path::Path::new(path)).ok()?;
            let a = analyse(&song, 0);
            let o = Options { rebuilt: true, fuller: true, struck: a.struck, usual: a.usual, max_seconds: seconds, ..Options::default() };
            let mut p = Player::new(&song, Mode::Enhanced, &o);
            // By instrument and sample: its synthesizer, and of each note how high it is, how loud, and what it gets.
            let mut all: BTreeMap<(u32, usize), (Option<std::sync::Arc<super::super::instead::Synth>>, Vec<[f32; 3]>)> = BTreeMap::new();
            let mut time = 0.0;
            while time < seconds {
                let Some(clocks) = p.front.advance() else { break };
                time += clocks as f64 / p.front.clock();
                let notes = p.front.notes();
                for (c, n) in notes.iter().enumerate() {
                    let Some(n) = n.as_ref().filter(|n| n.gain > 0.0) else { continue };
                    let Sound::Pcm { now: Some(now), own, .. } = &n.sound else { continue };
                    let e = all.entry((n.who, std::sync::Arc::as_ptr(&now.data).cast::<f32>() as usize)).or_default();
                    e.0 = e.0.take().or_else(|| own.clone());
                    let much = e.0.as_ref().map_or(0.0, |s| if a.struck.has(n.who) { 0.0 } else { strength(c, &notes, s.room()) });
                    e.1.push([n.tone, n.gain, much]);
                }
            }
            let mut told = format!("{}\n", path.rsplit('/').next().unwrap());
            for ((who, _), (synth, notes)) in &all {
                let middle = |k: usize| { let mut v: Vec<f32> = notes.iter().map(|n| n[k]).collect(); v.sort_by(f32::total_cmp); v[v.len() / 2] };
                let most = |k: usize| notes.iter().map(|n| n[k]).fold(f32::MIN, f32::max);
                let least = notes.iter().map(|n| n[0]).fold(f32::MAX, f32::min);
                told += &format!("  {who:3} {:28.28} {:4} notes {:6.0}-{:6.0} Hz, gain {:.2}{} {}\n", song.instrument(*who).1, notes.len(), least, most(0), middle(1), if a.struck.has(*who) { ", struck" } else { "" },
                    synth.as_ref().map_or("sample".to_owned(), |s| format!("room {:.2}, {}, strength {:.2}, most {:.2}", s.room(), s.colour(), middle(2), most(2))));
            }
            let started = std::time::Instant::now();
            let w = super::super::work::work(&song, 0, seconds, &a.struck, &|| true);
            let are = all.iter().filter(|((who, _), (synth, _))| !a.struck.has(*who) && synth.as_ref().is_some_and(|s| s.thin())).count();
            told += &format!("  SAID {} of {} are thin, and {are} are, in {:.2} s\n", w.fuller, w.rebuilt, started.elapsed().as_secs_f64());
            Some(told)
        };
        let names: Vec<&str> = names.lines().filter(|l| !l.is_empty()).collect();
        std::thread::scope(|s| for part in [0, 1].map(|n| names.iter().skip(n).step_by(2).collect::<Vec<_>>()) {
            s.spawn(move || part.into_iter().filter_map(|n| one(n)).for_each(|t| println!("{t}")));
        });
    }
}
