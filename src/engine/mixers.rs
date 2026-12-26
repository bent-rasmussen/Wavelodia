//! The software mixers that Art of Noise and MusicLine used to get eight voices out of a chip with
//! four, sample for sample. `Original` sounds through them; the other modes do without.
//!
//! Two voices share a channel. The mixer adds them up, so here each voice keeps to itself.
use crate::formats::{aon, ml};

/// The chip plays the mix at half the size, to leave room for the sum of two voices.
const SCALE: f32 = 1.0 / 64.0;

fn finish(out: Vec<Vec<i8>>) -> Vec<Vec<f32>> {
    out.into_iter().map(|v| v.into_iter().map(|s| f32::from(s) * SCALE).collect()).collect()
}

/// A stretch of the song's memory: where it starts and how long it is.
type Span = (usize, usize);

#[derive(Clone, Default)]
struct AonVoice {
    on: bool,
    now: Span,
    then: Span,
    at: usize,
    fraction: u16,
    /// Samples for each one that comes out, whole and in 65536ths.
    step: (usize, u16),
    volume: i32,
}

impl AonVoice {
    fn take(&mut self, memory: &[i8]) -> i8 {
        // The mixer may read a little past the end, into the wave that comes after.
        let s = memory.get(self.now.0 + self.at).copied().unwrap_or(0);
        let (f, carry) = self.fraction.overflowing_add(self.step.1);
        self.fraction = f;
        self.at += self.step.0 + usize::from(carry);
        s
    }

    /// Goes on to the loop at the end. False if that was the end of the voice too.
    fn go_on(&mut self) -> bool {
        if self.at >= self.now.1 {
            (self.now, self.at) = (self.then, 0);
            self.on = self.now.1 > 2;
        }
        self.on
    }

    fn loud(&self, s: i8) -> i8 {
        (i32::from(s) * self.volume >> 7) as i8
    }
}

/// Art of Noise's: 14.2 kHz, in buffers that do not follow the song's ticks.
#[derive(Clone)]
pub struct AonMixer {
    memory: Vec<i8>,
    starts: Vec<usize>,
    voices: Vec<AonVoice>,
    /// Paula clocks to the next buffer.
    pub wait: u64,
}

impl AonMixer {
    pub const PERIOD: u32 = 250;
    pub const BUFFER: usize = 128;

    pub fn new(song: &aon::Song) -> Self {
        let memory = song.waves.concat();
        let starts = song.room.iter().map(|r| memory.len() - r).collect();
        Self { memory, starts, voices: vec![AonVoice::default(); song.channels], wait: 0 }
    }

    pub fn tick(&mut self, voices: &[aon::Voice], clocks: u64) -> Vec<Vec<f32>> {
        self.set(voices);
        let mut out = vec![Vec::new(); self.voices.len()];
        while self.wait < clocks {
            for (pair, out) in out.chunks_exact_mut(2).enumerate() {
                self.buffer(pair).into_iter().zip(out).for_each(|(b, out)| out.extend(b));
            }
            self.wait += Self::BUFFER as u64 * u64::from(Self::PERIOD);
        }
        self.wait -= clocks;
        finish(out)
    }

    /// What a tick of the song changes.
    pub fn set(&mut self, voices: &[aon::Voice]) {
        for (v, h) in voices.iter().zip(&mut self.voices) {
            let span = |s: aon::Segment| (self.starts[s.wave] + s.start, s.len);
            if let Some(t) = v.trigger {
                (h.on, h.now, h.at, h.fraction) = (true, span(t), 0, 0);
            }
            match v.repeat {
                aon::Loop::To(s) => h.then = span(s),
                aon::Loop::Silence => h.then = (0, 0),
                aon::Loop::Keep => {}
            }
            h.volume = i32::from(v.volume.min(64));
            let step = (Self::PERIOD << 16) / u32::from(v.period.max(1));
            // It has no way to add nothing, so a whole number of samples is taken as a little less.
            h.step = if step as u16 == 0 { ((step >> 16).saturating_sub(1) as usize, 0xffff) } else { ((step >> 16) as usize, step as u16) };
        }
    }

    /// The next buffer of one of the four channels, for each of its two voices.
    pub fn buffer(&mut self, pair: usize) -> [Vec<i8>; 2] {
        let mut out = [Vec::new(), Vec::new()];
        if let ([a, b], [x, y]) = (&mut self.voices[pair * 2..pair * 2 + 2], &mut out) {
            Self::mix(&self.memory, a, b, x, y);
        }
        out.iter_mut().for_each(|o| o.resize(Self::BUFFER, 0));
        out
    }

    /// One buffer for a pair, with the quirks of the original: it looks for the end of a sample after
    /// every two, takes two more when a voice stops, and loses its place between two samples when
    /// the first voice plays alone.
    fn mix(memory: &[i8], a: &mut AonVoice, b: &mut AonVoice, x: &mut Vec<i8>, y: &mut Vec<i8>) {
        let mut left = Self::BUFFER / 2;
        let mut kept = 0;
        while a.on && b.on {
            for _ in 0..2 {
                let s = a.take(memory);
                x.push(a.loud(s));
                let s = b.take(memory);
                y.push(b.loud(s));
                kept = u16::from(s as u8);
            }
            if a.go_on() && b.go_on() {
                left -= 1;
                if left == 0 {
                    return;
                }
            }
        }
        let first = a.on;
        let (v, out, other) = if first { (a, x, y) } else { (b, y, x) };
        while v.on && v.now.1 > 2 && left > 0 {
            for _ in 0..2 {
                let s = v.take(memory);
                out.push(v.loud(s));
                other.push(0);
            }
            if v.go_on() {
                left -= 1;
            }
        }
        if first {
            v.fraction = kept;
        }
    }
}

#[derive(Clone, Copy)]
enum From {
    Song(ml::Segment),
    /// The voice's own waveform.
    Own(usize),
}

impl From {
    fn len(self) -> usize {
        match self {
            Self::Song(s) => s.len,
            Self::Own(n) => n,
        }
    }
}

#[derive(Clone)]
struct MlVoice {
    from: Option<From>,
    then: ml::Loop,
    at: usize,
    fraction: u32,
    /// Samples to come out before the end, with 8 more bits kept from loop to loop.
    left: u32,
    kept: u32,
}

impl MlVoice {
    fn count(&mut self, rest: usize, slow: u32) {
        let x = rest as u32 * slow + self.kept;
        (self.left, self.kept) = (x >> 8, x & 255);
    }
}

/// MusicLine's: 28.2 kHz, one buffer for each tick.
pub struct MlMixer {
    voices: Vec<MlVoice>,
}

impl MlMixer {
    pub const PERIOD: u32 = 126;

    pub fn new(voices: usize) -> Self {
        Self { voices: vec![MlVoice { from: None, then: ml::Loop::Silence, at: 0, fraction: 0, left: 0, kept: 0 }; voices] }
    }

    pub fn tick(&mut self, song: &ml::Song, voices: &[ml::Voice], clocks: u64) -> Vec<Vec<f32>> {
        let n = (clocks / u64::from(Self::PERIOD)) as usize;
        finish(voices.iter().zip(&mut self.voices).map(|(v, h)| Self::mix(song, v, h, n)).collect())
    }

    fn mix(song: &ml::Song, v: &ml::Voice, h: &mut MlVoice, n: usize) -> Vec<i8> {
        let period = u32::from(v.period.max(1));
        let (step, slow) = (Self::PERIOD * 32_768 / period * 2, (period << 8) / Self::PERIOD);
        if v.repeat != ml::Loop::Keep {
            h.then = v.repeat;
        }
        if let Some(t) = v.trigger {
            let from = match t {
                ml::Trigger::Sample(s) => From::Song(s),
                ml::Trigger::Shaped { len } => From::Own(len),
            };
            (h.from, h.at, h.fraction, h.kept) = (Some(from), 0, 0, 0);
        }
        if let Some(f) = h.from {
            h.count(f.len().saturating_sub(h.at), slow);
        }
        let mut out = vec![0; n];
        for o in &mut out {
            let Some(mut from) = h.from else { break };
            if h.left == 0 || h.at >= from.len() {
                from = match h.then {
                    ml::Loop::To(s) => From::Song(s),
                    ml::Loop::Shaped { len } => From::Own(len),
                    _ => {
                        h.from = None;
                        break;
                    }
                };
                (h.from, h.at, h.fraction) = (Some(from), 0, 0);
                h.count(from.len(), slow);
            }
            let s = match from {
                From::Song(s) => song.samples[s.sample].data[s.start + h.at],
                From::Own(_) => v.wave[h.at],
            };
            *o = (i32::from(s) * i32::from(v.volume) / 128) as i8;
            h.fraction += step & 0xffff;
            h.at += (step >> 16) as usize + (h.fraction >> 16) as usize;
            h.fraction &= 0xffff;
            h.left = h.left.saturating_sub(1);
        }
        out
    }
}
