//! The Atari's sound chip for the engines.
//!
//! `Original` gets what the chip puts out, all three voices through its one pin. For the others, each voice is
//! taken apart into the tone and the noise it consists of: a voice that lets both through is a tone half as loud
//! and noise 3 dB softer, for only half of each gets past the other.
//!
//! When the envelope goes round so fast that it is a sound itself, its beating against the tone is what the
//! composer wanted. Such a voice is played as the chip makes it, 250,000 values a second.
use super::cycle::{Cycles, FINE};
use super::front::{Front, Note, Place, Regs, Seat, Sound, Stretch};
use super::shelf::{Part, Shelf};
use super::{Grade, Mode};
use crate::chips::ym::{self, Noise, PICTURE, STEPS, Ym};
use crate::formats::tfmx::{ATARI_VOICES, Song, atari::Replayer};
use std::collections::HashMap;
use std::sync::Arc;

/// The Atari itself has only one side.
const PANS: [f32; 3] = [-0.6, 0.0, 0.6];
/// An envelope that goes round faster than this, in Hz, is a sound.
const FAST: f64 = 16.0;
/// Nobody hears tones above this.
const TOP: f64 = 20_000.0;
/// Steps of the chip for one value of our noise, which has so many of them.
const NOISE: usize = 2;
const NOISES: usize = 1 << 17;

/// What a voice is made of in a tick.
#[derive(Clone, Default)]
struct Parts {
    /// Hz and how loud.
    tone: Option<(f64, f32)>,
    /// Which noise and how loud.
    noise: Option<(u8, f32)>,
    /// Hz of the envelope, and everything the voice does.
    whole: Option<f64>,
    made: Arc<[f32]>,
    /// Where a recording begins, how fast it is, whether it begins now, and how loud it is.
    speech: Option<(usize, f64, bool, f32)>,
}

impl Parts {
    fn new(chip: &Ym, voice: usize) -> Self {
        let mut p = Self { made: chip.alone.as_ref().map_or_else(Arc::default, |a| a[voice].as_slice().into()), ..Self::default() };
        if let Some(s) = chip.speech.as_ref().filter(|s| s.voice == voice) {
            // The player leaves the tone on, too high to hear. It lets half of everything through.
            let gain = if chip.open(voice).contains(&true) { 0.5 } else { 1.0 };
            p.speech = Some((s.from, STEPS / s.every, s.fresh, gain));
            return p;
        }
        let volume = chip.registers()[8 + voice];
        let mut gain = ym::loudness(ym::step(volume));
        if volume & 16 != 0 {
            let (round, turns) = chip.envelope.round();
            let hz = STEPS / f64::from(chip.slope().max(1)) / if turns { 64.0 } else { 32.0 };
            if round && hz > FAST {
                p.whole = Some(hz);
                return p;
            }
            gain = ym::loudness(chip.envelope.level());
        }
        let [mut tone, noise] = chip.open(voice);
        let hz = STEPS / f64::from(2 * chip.tone(voice).max(1));
        if tone && hz > TOP {
            // Too high to hear, but it still lets the noise through only half of the time.
            (tone, gain) = (false, gain / 2.0);
        }
        p.tone = tone.then_some((hz, gain * if noise { 0.5 } else { 1.0 }));
        p.noise = noise.then_some((chip.noise().max(1), gain * if tone { std::f32::consts::FRAC_1_SQRT_2 } else { 1.0 })).filter(|n| n.1 > 0.0);
        p
    }
}

struct Tick {
    voices: [Parts; 3],
    place: Place,
    loops: u32,
}

/// What a voice plays besides its tone.
#[derive(Default)]
struct Hand {
    noise: Option<u8>,
    whole: bool,
}

pub struct YmFront {
    replayer: Replayer,
    mode: Mode,
    /// The replayer is a tick ahead, so that what a voice does can go on without a seam.
    now: Option<Tick>,
    next: Option<Tick>,
    cycles: Cycles<()>,
    noises: HashMap<u8, Arc<[f32]>>,
    hands: [Hand; 3],
    shelf: Shelf,
    speeches: Vec<Part>,
    begun: bool,
    levels: Vec<Vec<(u64, f32)>>,
}

impl YmFront {
    pub fn new(song: &Song, tune: usize, mode: Mode, grade: &Grade) -> Self {
        let mut replayer = Replayer::new(song, tune);
        replayer.chip.alone = (mode != Mode::Original).then(Default::default);
        // The volumes of a recording as what they sound like, at rest in the middle.
        let speech: Vec<i8> = song.samples.iter().map(|&v| ((2.0 * ym::loudness(ym::step(v as u8)) - 1.0) * 127.0).round() as i8).collect();
        let speeches: Vec<Part> = song.speeches().into_iter().map(|(start, len)| Part { start, len }).collect();
        let mut shelf = Shelf::new(&speech, speech.len(), grade, grade.top(mode)).with_restored(song.restored.clone());
        shelf.prepare(speeches.iter().map(|&p| (p, None)).collect());
        let mut f = Self { replayer, mode, now: None, next: None, cycles: Cycles::new(grade.top_hz, grade.tables_per_octave), noises: HashMap::new(), hands: Default::default(), shelf, speeches, begun: false, levels: Vec::new() };
        if mode != Mode::Original {
            f.next = f.tick();
        }
        f
    }

    fn tick(&mut self) -> Option<Tick> {
        self.replayer.tick()?;
        let chip = &self.replayer.chip;
        Some(Tick { voices: [0, 1, 2].map(|v| Parts::new(chip, v)), place: self.replayer.place(), loops: self.replayer.loops() })
    }

    /// The noise with this period, from another place for each voice, so that two of them are not twice as loud.
    fn noise(&mut self, period: u8, voice: usize) -> Stretch {
        let data = self.noises.entry(period).or_insert_with(|| {
            let all = Noise::default().flat_map(|b| std::iter::repeat_n(if b { 1.0 } else { -1.0 }, period.into()));
            all.take(NOISES).collect()
        });
        let start = NOISES / 7 * (1 + voice);
        Stretch { data: data.clone(), start, len: NOISES - start }
    }

    fn speech(&mut self, (from, speed, fresh, _): (usize, f64, bool, f32)) -> Option<Sound> {
        let part = *self.speeches.iter().find(|p| p.start == from)?;
        let (now, _, finer) = self.shelf.sample(part, None);
        Some(Sound::Pcm { speed: speed * finer, now: fresh.then_some(now), then: None, part: 0.0, own: None, side: None })
    }
}

/// All that a voice does, from the middle of one tick (or from its beginning) to the middle of the next.
fn whole(now: &[f32], next: &[f32], from: usize) -> Stretch {
    // Half of it is up, or less. What stands still is not heard, but would drive the stage to one side.
    let all = || now[from.min(now.len())..].iter().chain(&next[..next.len() / 2]);
    let mean = now.iter().sum::<f32>() / now.len().max(1) as f32;
    let data: Arc<[f32]> = all().map(|v| 2.0 * (v - mean)).collect();
    Stretch { start: 0, len: data.len(), data }
}

impl Front for YmFront {
    fn advance(&mut self) -> Option<u64> {
        if self.mode == Mode::Original {
            self.replayer.tick()?;
            self.levels = self.replayer.chip.levels();
            return Some(PICTURE);
        }
        self.now = self.next.take();
        if self.now.is_some() {
            self.next = self.tick();
        }
        self.now.as_ref().map(|_| PICTURE)
    }

    fn clock(&self) -> f64 {
        STEPS
    }

    fn loops(&self) -> u32 {
        self.now.as_ref().map_or_else(|| self.replayer.loops(), |t| t.loops)
    }

    fn place(&self) -> Place {
        self.now.as_ref().map_or_else(|| self.replayer.place(), |t| t.place)
    }

    fn regs(&mut self) -> Vec<Regs> {
        Vec::new()
    }

    fn exact(&self) -> bool {
        self.mode == Mode::Original
    }

    fn levels(&mut self) -> Vec<Vec<(u64, f32)>> {
        std::mem::take(&mut self.levels)
    }

    fn hurry(&mut self, on: bool) {
        self.replayer.chip.mute = on;
    }

    fn clean_loops(&mut self, on: bool) {
        self.shelf.clean = on;
    }

    fn notes(&mut self) -> Vec<Option<Note>> {
        let Some(tick) = &self.now else { return Vec::new() };
        let voices = tick.voices.clone();
        let start = !std::mem::replace(&mut self.begun, true);
        // Tones, noises, and voices as they are.
        let mut notes: Vec<Option<Note>> = (0..ATARI_VOICES).map(|_| None).collect();
        for (v, p) in voices.into_iter().enumerate() {
            let seat = Some(Seat { channel: v, pan: PANS[v], behind: false, after: 1.0, filter: None, ease: None });
            let old = std::mem::replace(&mut self.hands[v], Hand { noise: p.noise.map(|n| n.0), whole: p.whole.is_some() });
            if let Some(s) = p.speech {
                notes[v] = self.speech(s).map(|sound| Note { heard: 1000.0, tone: 0.0, gain: s.3, start: s.2, sound, seat, who: 0, struck: false });
                continue;
            }
            notes[v] = p.tone.map(|(hz, gain)| {
                let t = self.cycles.table(&(), hz, 0, || (0..FINE).map(|i| if i < FINE / 2 { 1.0 } else { -1.0 }).collect());
                Note { heard: hz as f32, tone: hz as f32, gain, start, sound: Sound::Cycle { hz, from: t.clone(), to: t, span: [1.0; 2] }, seat, who: 0, struck: false }
            });
            notes[3 + v] = p.noise.map(|(period, gain)| {
                let stretch = self.noise(period, v);
                let now = (old.noise != Some(period)).then(|| stretch.clone());
                Note { heard: 1000.0, tone: 0.0, gain, start: old.noise.is_none(), sound: Sound::Pcm { speed: STEPS / NOISE as f64, now, then: Some(stretch), part: 0.0, own: None, side: None }, seat, who: 0, struck: false }
            });
            notes[6 + v] = p.whole.map(|hz| {
                let next = self.next.as_ref().map_or_else(|| p.made.clone(), |t| t.voices[v].made.clone());
                let half = p.made.len() / 2;
                let (now, then) = if old.whole { (None, whole(&p.made, &next, half)) } else {
                    // Until the middle of the next tick, when what comes after that is known.
                    let all = whole(&p.made, &next, 0);
                    (Some(all.clone()), Stretch { start: half, len: all.len - half, data: all.data })
                };
                Note { heard: hz as f32, tone: hz as f32, gain: 1.0, start: !old.whole, sound: Sound::Pcm { speed: STEPS, now, then: Some(then), part: 0.0, own: None, side: None }, seat, who: 0, struck: false }
            });
        }
        notes
    }
}

#[cfg(test)]
mod tests {
    use super::super::Quality;
    use super::super::strand::{Curve, Strand};
    use super::*;

    /// A voice that is played as it is must come out of its pieces without a seam.
    #[test]
    fn a_voice_goes_on_from_tick_to_tick() {
        let wave = |i: usize| (i as f32 * 0.02).sin() * 0.5 + 0.5;
        let ticks: Vec<Vec<f32>> = (0..12).map(|t| (0..5008).map(|i| wave(t * 5008 + i)).collect()).collect();
        let curve = Curve::shared(&Quality::Live.grade(48_000));
        let step = STEPS / 48_000.0;
        let first = whole(&ticks[0], &ticks[1], 0);
        let mut s = Strand::new(first, None, &curve, step, 0.0);
        let (mut made, mut out) = (0, Vec::new());
        for t in 0..11 {
            if t > 0 {
                s.then = Some(whole(&ticks[t], &ticks[t + 1], 2504));
            }
            let until = ((t + 1) as f64 * 5008.0 / step) as usize;
            out.extend((made..until).map(|_| s.next(&curve, step)));
            made = until;
        }
        let worst = out.iter().enumerate().skip(100).map(|(i, v)| (f64::from(*v) - (i as f64 * step * 0.02).sin()).abs()).fold(0.0, f64::max);
        // The mean of each tick is taken away, and it is not always the same.
        assert!(worst < 0.02, "{worst}");
    }
}
