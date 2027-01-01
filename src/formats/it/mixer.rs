//! What Impulse Tracker 2.14 does with its voices: its driver for the Sound Blaster 16 with MMX, set to
//! "MMX, Filtered". After sb16mmx.c in it2play.
use super::load::{Data, Sample, flag};
use super::replay::{Host, Slave, slave};
use super::tables;
use crate::Audible;
use crate::formats::tracker::Loop;

/// The highest rate of a Sound Blaster 16.
pub const RATE: u32 = 45_454;
/// Voices that are heard.
pub const VOICES: usize = 128;
const RAMP: u32 = 7;
/// Seconds until 1/e of the way is left.
pub const SETTLES: f32 = (1 << RAMP) as f32 / RATE as f32;
const ROUND_UP: i32 = 63;
const FILTER_BITS: u32 = 14;
const SURROUND: u8 = super::replay::SURROUND;

/// How a voice is mixed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Way {
    #[default]
    Plain,
    Ramped,
    Filtered,
    /// Only its place is kept.
    Unheard,
}

/// Adds what is read just after the end of a sample while drawing lines between its points.
pub fn finish(s: &mut Sample) {
    let looped = s.flags & flag::LOOP != 0 && s.around[1] - s.around[0] >= 2;
    let from = if s.flags & flag::PINGPONG != 0 { s.around[1].saturating_sub(2) } else { s.around[0] } as usize;
    match &mut s.data {
        Data::Narrow(d) => {
            let next = if looped { [d[from], d[from + 1]] } else { [0; 2] };
            d.extend(next);
        }
        Data::Wide(d) => {
            let next = if looped { d[from] } else { 0 };
            d.push(next);
        }
    }
}

/// The frequency and quality of a filter as the numbers it calculates with, for sound of `RATE`.
struct Filters {
    quality: [f32; 128],
    step: f32,
    scale: f32,
    /// Whether the song was made with the wide filters of ModPlug Tracker. The old player knows nothing of them.
    wide: bool,
}

impl Default for Filters {
    fn default() -> Self {
        Self {
            quality: std::array::from_fn(|i| 10f64.powf(-24.0 * i as f64 / (128.0 * 20.0)) as f32),
            step: (-1.0f64 / (24.0 * 256.0)) as f32,
            scale: (f64::from(RATE) / (std::f64::consts::TAU * 110.0 * 0.25f64.exp2())) as f32,
            wide: false,
        }
    }
}

impl Filters {
    /// Also as Hz and resonance: those of a filter that has not been cut up into frames, but rings alike.
    fn numbers(&self, value: u16, quality: u8) -> ([i32; 3], [f32; 2]) {
        let r = f64::from(f32::from(value) * self.step).exp2() as f32 * self.scale;
        let p = self.quality[usize::from(quality & 127)];
        // In this order, for every step was rounded.
        let less = p - 1.0;
        let d = p * r + less;
        let e = r * r;
        let a = 16384.0 / (1.0 + d + e);
        let numbers = [a, (d + e + e) * a, -(e * a)].map(|v| v.round_ties_even() as i32);
        // The wide ones go up an octave in 20 steps instead of 24, from 131 Hz to 10.7 kHz instead of 5.1, and ring half as much.
        let [d, e] = if self.wide {
            let (r, p) = ((f64::from(value) / (-20.0 * 256.0)).exp2() * f64::from(self.scale), f64::from(p));
            [2.0 * p * (r + 1.0) - 1.0, r * r]
        } else {
            [d, e].map(f64::from)
        };
        let (all, side, inside) = (1.0 + d + e, d + 2.0 * e, d * d - 4.0 * e);
        // The roots of the filter, z, are where one without frames has s = ln z.
        let (square, sum) = if inside < 0.0 {
            let [re, im] = [0.5 * (e / all).ln(), (-inside).sqrt().atan2(side)];
            (re * re + im * im, -2.0 * re)
        } else {
            let [a, b] = [1.0, -1.0].map(|k| ((side + k * inside.sqrt()) / (2.0 * all)).ln());
            (a * b, -a - b)
        };
        let speed = square.sqrt();
        (numbers, [(speed * f64::from(RATE) / std::f64::consts::TAU) as f32, (speed / sum) as f32])
    }
}

impl Mixer {
    pub fn new(wide: bool) -> Self {
        Self { filters: Filters { wide, ..Filters::default() }, ..Self::default() }
    }
}

#[derive(Default)]
pub struct Mixer {
    filters: Filters,
    /// Cutoff of each channel, then quality.
    pub settings: Vec<u8>,
    /// Frames in a tick.
    pub frames: usize,
    pub volume: u8,
    pub stereo: bool,
    /// Keeps the place of every voice, but makes no sound.
    pub mute: bool,
    pub heard: Audible,
    sum: Vec<[i32; 2]>,
    pub out: Vec<[i16; 2]>,
    /// Every channel on its own.
    pub alone: Vec<Vec<f32>>,
}

trait Point: Copy {
    /// As 16 bits.
    fn wide(self) -> i32;
}

impl Point for i8 {
    fn wide(self) -> i32 {
        i32::from(self) << 8 | i32::from(self as u8)
    }
}

impl Point for i16 {
    fn wide(self) -> i32 {
        self.into()
    }
}

/// `n` frames of a voice, moving on by `delta`.
fn mix<P: Point, const RAMPED: bool, const FILTERED: bool>(s: &mut Slave, data: &[P], delta: i32, sum: &mut [[i32; 2]], alone: &mut [f32]) {
    let mut at = s.position;
    let n = sum.len();
    // Two frames share a step of the ramp, but the first one alone if the number is odd.
    let odd = n & 1;
    for (i, (out, alone)) in sum.iter_mut().zip(alone).enumerate() {
        let point = |k: i32| data.get((at + k) as usize).map_or(0, |p| p.wide());
        let part = (s.fraction >> 1) as i32;
        let mut v = (point(0) * (part ^ 0x7fff) + point(1) * part) >> if FILTERED { 16 } else { 15 };
        if FILTERED {
            let [a, b, c] = s.filter.map(i64::from);
            v = ((i64::from(v) * a + i64::from(s.old[0]) * b + i64::from(s.old[1]) * c) >> FILTER_BITS).clamp(-0x8000, 0x7fff) as i32;
            s.old = [v, s.old[0]];
        }
        let volume = if RAMPED { s.current } else { s.volumes };
        for (o, volume) in out.iter_mut().zip(volume) {
            *o = o.wrapping_add(v.wrapping_mul(volume));
        }
        *alone += v as f32 * (volume[0].abs().max(volume[1].abs())) as f32;
        if RAMPED && (i < odd || (i - odd) & 1 == 1) {
            let shift = if i < odd { RAMP } else { RAMP - 1 };
            for (now, to) in s.current.iter_mut().zip(s.wanted) {
                *now += (to - *now) >> shift;
            }
        }
        s.fraction = s.fraction.wrapping_add(delta as u32);
        at += (s.fraction as i32) >> 16;
        s.fraction &= 0xffff;
    }
    s.position = at;
}

impl Slave {
    /// Moves on without a sound; false once the sample is over.
    fn pass(&mut self, n: usize) -> bool {
        let delta = u64::from(self.delta) * n as u64;
        let (whole, part) = ((delta >> 16) as i32, (delta & 0xffff) as u32);
        let length = (self.end - self.begin) as u32;
        let back = self.around == Loop::PingPong && self.backwards;
        if back {
            self.fraction = self.fraction.wrapping_sub(part);
            self.position = self.position.wrapping_add((self.fraction as i32) >> 16).wrapping_sub(whole);
        } else {
            self.fraction += part;
            self.position = self.position.wrapping_add((self.fraction >> 16) as i32).wrapping_add(whole);
        }
        self.fraction &= 0xffff;
        let over = self.position.wrapping_sub(self.end) as u32;
        match self.around {
            Loop::Not if self.position as u32 >= self.end as u32 => return false,
            Loop::Forward if self.position as u32 >= self.end as u32 => self.position = self.begin + (over % length) as i32,
            Loop::PingPong if back && self.position <= self.begin => {
                let new = (self.begin - self.position) as u32 % (length << 1);
                if new >= length {
                    self.position = self.end - 1 - (new - length) as i32;
                } else {
                    (self.backwards, self.position) = (false, self.begin + new as i32);
                    self.fraction = self.fraction.wrapping_neg() & 0xffff;
                }
            }
            Loop::PingPong if !back && self.position as u32 >= self.end as u32 => {
                let new = over % (length << 1);
                if new >= length {
                    self.position = self.begin + (new - length) as i32;
                } else {
                    (self.backwards, self.position) = (true, self.end - 1 - new as i32);
                    self.fraction = self.fraction.wrapping_neg() & 0xffff;
                }
            }
            _ => {}
        }
        true
    }

    /// Goes round if the end of the loop has been reached; false at the end of a sample without one.
    fn turn(&mut self) -> bool {
        let length = (self.end - self.begin) as u32;
        let ended = self.position as u32 >= self.end as u32;
        let over = self.position.wrapping_sub(self.end) as u32;
        match self.around {
            Loop::Not => return !ended,
            Loop::Forward if ended => self.position = self.begin + (over % length) as i32,
            Loop::PingPong if self.backwards && self.position <= self.begin => {
                let new = (self.begin - self.position) as u32 % (length << 1);
                let mut forwards = true;
                if new >= length {
                    self.position = self.end - 1 - (new - length) as i32;
                    forwards = self.position == self.begin;
                } else {
                    self.position = self.begin + new as i32;
                }
                if forwards {
                    self.backwards = false;
                    self.fraction = self.fraction.wrapping_neg() & 0xffff;
                }
            }
            Loop::PingPong if !self.backwards && ended => {
                let new = over % (length << 1);
                if new >= length {
                    self.position = self.begin + (new - length) as i32;
                } else {
                    self.position = self.end - 1 - new as i32;
                    if self.position != self.begin {
                        self.backwards = true;
                        self.fraction = self.fraction.wrapping_neg() & 0xffff;
                    }
                }
            }
            _ => {}
        }
        true
    }

    /// Frames until the end of the loop, and which way.
    fn ahead(&self) -> (u64, i32) {
        let back = self.around == Loop::PingPong && self.backwards;
        let (left, part) = if back { (self.position - (self.begin + 1), self.fraction) } else { (self.end - 1 - self.position, self.fraction ^ 0xffff) };
        let frames = (u64::from(left as u32) << 16 | u64::from(part & 0xffff)) / u64::from(self.delta) + 1;
        (frames, if back { (self.delta as i32).wrapping_neg() } else { self.delta as i32 })
    }
}

impl Mixer {
    pub fn tempo(&mut self, tempo: u8) {
        self.frames = ((RATE << 1) + (RATE >> 1)) as usize / usize::from(tempo.max(31));
    }

    /// The next tick of sound.
    pub fn run(&mut self, hosts: &mut [Host], slaves: &mut [Slave], samples: &[Sample]) {
        let n = self.frames;
        self.sum.clear();
        self.out.clear();
        self.alone.iter_mut().for_each(Vec::clear);
        if !self.mute {
            self.sum.resize(n, [0; 2]);
            self.alone.iter_mut().for_each(|a| a.resize(n, 0.0));
        }
        let mut sum = std::mem::take(&mut self.sum);
        // Where the channels go that are not heard.
        let mut aside = Vec::new();
        for s in slaves.iter_mut().take(VOICES) {
            let on = s.flags & slave::ON != 0;
            let sum = if !on || self.heard.has(s.host) { &mut sum } else {
                aside.clear();
                aside.resize(sum.len(), [0; 2]);
                &mut aside
            };
            if on && !self.voice(s, samples, sum) && !s.disowned {
                hosts[s.host].flags &= !super::replay::host::ON;
            }
        }
        self.sum = sum;
        let shift = if self.stereo { 12 } else { 13 };
        self.out.extend(self.sum.iter().map(|f| f.map(|v| (v >> shift).clamp(-0x8000, 0x7fff) as i16)));
        // As loud as it is in the mix, where 0x8000 is all there is room for.
        let scale = 1.0 / ((1u32 << shift) as f32 * 32768.0);
        self.alone.iter_mut().flatten().for_each(|v| *v *= scale);
    }

    /// False if the voice has ended.
    fn voice(&mut self, s: &mut Slave, samples: &[Sample], sum: &mut [[i32; 2]]) -> bool {
        let (mut again, stopping) = (false, s.flags & slave::STOP != 0);
        if stopping {
            s.flags &= !slave::ON;
            s.volumes = [0; 2];
        } else {
            let mut slip = 0;
            if s.flags & slave::PITCH != 0 {
                let hz = s.frequency as u32;
                if hz >> 16 >= RATE || hz >= i32::MAX as u32 / 2 {
                    s.flags = slave::STOP;
                    return false;
                }
                let rest = (hz % RATE) << 16;
                s.delta = (hz / RATE) << 16 | (rest / RATE) & 0xffff;
                slip = i32::from((rest % RATE) as i16);
            }
            if s.flags & slave::NEW != 0 {
                (s.filter, s.ring) = ([0; 3], [0.0; 2]);
                // The second one was to be cleared too, but a slip of the pen left what the pitch had just been worked out with.
                s.old = [0, slip];
                s.last = [0; 2];
            }
            again = !self.volumes(s);
        }
        if !again {
            s.way = Way::Filtered;
            if s.volumes == [0; 2] && s.last == [0; 2] {
                s.way = Way::Unheard;
            } else if s.filter[1] == 0 && s.filter[2] == 0 {
                s.way = Way::Ramped;
            }
        }
        if s.delta == 0 {
            return true;
        }
        let way = s.way;
        let mut alive = true;
        if way != Way::Unheard && way != Way::Plain {
            let mut wanted = s.volumes;
            if way == Way::Filtered {
                // Filters work with half as loud samples.
                if s.flags & (slave::VOLUME_NEW | slave::NEW | slave::LOOP_NEW | slave::PAN_NEW) != 0 {
                    wanted = wanted.map(|v| v * 2);
                }
                if wanted == [0; 2] {
                    s.way = Way::Unheard;
                }
            } else {
                s.way = Way::Plain;
            }
            s.wanted = [0, 1].map(|i| if wanted[i] >= s.current[i] { wanted[i] + ROUND_UP } else { wanted[i] });
            s.current = s.last;
        }
        if way == Way::Filtered && s.way == Way::Filtered && s.filter[0] == 0 {
            s.filter[0] = 1;
        }
        if s.end > s.begin {
            alive = if way == Way::Unheard { s.pass(self.frames) } else { self.mix(s, samples, way, sum) };
            if self.mute {
                // Where the ramp would have come to.
                s.current = [0, 1].map(|i| if s.wanted[i] - ROUND_UP >= s.current[i] { s.wanted[i] - ROUND_UP } else { s.wanted[i] });
            }
        }
        if way == Way::Ramped || way == Way::Filtered {
            (s.volumes, s.last) = (s.current, s.current);
        }
        if !alive {
            s.flags = 0;
            return false;
        }
        s.flags &= !(slave::PAN_OLD | slave::VOLUME_OLD | slave::PITCH | slave::VOLUME_NEW | slave::NEW | slave::STOP | slave::LOOP_NEW | slave::PAN_NEW);
        s.leaps = false;
        true
    }

    /// Works out how loud a voice is on both sides, and its filter; false if nothing has changed.
    fn volumes(&self, s: &mut Slave) -> bool {
        if s.flags & (slave::VOLUME_NEW | slave::NEW | slave::LOOP_NEW | slave::PAN_NEW) == 0 {
            return false;
        }
        let set = |k: usize| self.settings.get(s.host + k).copied().unwrap_or(0);
        if s.flags & slave::MUTED != 0 {
            s.way = Way::Unheard;
            (s.filter, s.ring, s.old, s.volumes, s.last) = ([0; 3], [0.0; 2], [0; 2], [0; 2], [0; 2]);
            if !s.disowned {
                (s.cutoff, s.quality) = (set(0), set(64));
            }
            return false;
        }
        if !s.disowned {
            let (cutoff, quality) = (set(0), set(64));
            if cutoff != s.cutoff && quality != s.quality {
                s.volumes = [0; 2];
            }
            (s.cutoff, s.quality) = (cutoff, quality);
        }
        let value = u16::from(s.filter_env) * u16::from(s.cutoff);
        if value != 127 * 255 || s.quality != 0 {
            (s.filter, s.ring) = self.filters.numbers(value, s.quality);
            s.volumes = [0; 2];
        }
        let was = s.volumes;
        let (loud, volume) = (i32::from(s.loud), i32::from(self.volume));
        s.volumes = if !self.stereo {
            [(loud * volume) >> 9; 2]
        } else if s.final_pan == SURROUND {
            let v = (loud * volume) >> 10;
            [v, -v]
        } else {
            let pan = i32::from(s.final_pan);
            [64 - pan, pan].map(|side| (side * volume).wrapping_mul(loud) >> 15)
        };
        s.flags & (slave::NEW | slave::STOP | slave::LOOP_NEW) != 0 || s.volumes != was
    }

    fn mix(&mut self, s: &mut Slave, samples: &[Sample], way: Way, sum: &mut [[i32; 2]]) -> bool {
        let mut nobody = Vec::new();
        let mute = self.mute;
        let alone = self.alone.get_mut(s.host).unwrap_or(&mut nobody);
        if !mute {
            alone.resize(self.frames, 0.0);
        }
        let mut done = 0;
        while done < self.frames {
            if !s.turn() {
                return false;
            }
            let (ahead, delta) = s.ahead();
            let n = ahead.min((self.frames - done) as u64) as usize;
            if mute {
                let moved = i64::from(s.fraction) + i64::from(delta) * n as i64;
                s.position += (moved >> 16) as i32;
                s.fraction = (moved & 0xffff) as u32;
                done += n;
                continue;
            }
            let (sum, alone) = (&mut sum[done..done + n], &mut alone[done..done + n]);
            match (&samples[s.sample].data, way) {
                (Data::Narrow(d), Way::Plain) => mix::<_, false, false>(s, d, delta, sum, alone),
                (Data::Narrow(d), Way::Ramped) => mix::<_, true, false>(s, d, delta, sum, alone),
                (Data::Narrow(d), _) => mix::<_, true, true>(s, d, delta, sum, alone),
                (Data::Wide(d), Way::Plain) => mix::<_, false, false>(s, d, delta, sum, alone),
                (Data::Wide(d), Way::Ramped) => mix::<_, true, false>(s, d, delta, sum, alone),
                (Data::Wide(d), _) => mix::<_, true, true>(s, d, delta, sum, alone),
            }
            done += n;
        }
        true
    }
}

/// A shape for vibrato and the like, 256 steps long.
pub fn shape(kind: u8, at: u8) -> i8 {
    tables::SHAPES.get(usize::from(kind) << 8 | usize::from(at)).copied().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How strong a tone comes through ModPlug Tracker's filter, straight from how it calculates, frame by frame at 48 kHz.
    fn modplug(cutoff: f64, resonance: f64, hz: f64) -> f64 {
        let r = std::f64::consts::TAU * 110.0 * (0.25 + cutoff / 20.0).exp2() / 48_000.0;
        let p = 10f64.powf(-resonance * 24.0 / (128.0 * 20.0));
        let (d, e) = ((2.0 * p - (1.0 - 2.0 * p) * r) / r, 1.0 / (r * r));
        let (all, w) = (1.0 + d + e, std::f64::consts::TAU * hz / 48_000.0);
        let [a, b, c] = [1.0 / all, (d + 2.0 * e) / all, -e / all];
        let (re, im) = (1.0 - b * w.cos() - c * (2.0 * w).cos(), b * w.sin() + c * (2.0 * w).sin());
        20.0 * (a / re.hypot(im)).log10()
    }

    /// Six songs by Skaven were made with these. They were played as if they had been made in Impulse Tracker, which rings twice as
    /// much and ends an octave lower.
    #[test]
    fn wide_filters_are_those_of_modplug_tracker() {
        let [narrow, wide] = [false, true].map(|wide| Filters { wide, ..Filters::default() });
        for cutoff in [20u8, 50, 80, 100, 115, 127] {
            for resonance in [0u8, 40, 90, 127] {
                let value = u16::from(cutoff) * 255;
                let (numbers, [speed, q]) = wide.numbers(value, resonance);
                // The old player has no such thing.
                assert_eq!(numbers, narrow.numbers(value, resonance).0);
                for hz in [60.0, 200.0, 500.0, 1000.0, 2000.0, 4000.0] {
                    let x = hz / f64::from(speed);
                    let ours = -10.0 * ((1.0 - x * x).powi(2) + (x / f64::from(q)).powi(2)).log10();
                    let theirs = modplug(f64::from(cutoff) * 255.0 / 256.0, resonance.into(), hz);
                    println!("{cutoff} {resonance} {hz}: {ours:.1} {theirs:.1}");
                    assert!((ours - theirs).abs() < 1.5 || theirs < -40.0, "{cutoff} {resonance} {hz}: {ours:.1} {theirs:.1}");
                }
            }
        }
    }
}
