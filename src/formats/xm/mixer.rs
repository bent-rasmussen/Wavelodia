//! What FastTracker 2.09 does with its voices, number for number: lines between the points of a sample, and volumes
//! that slide to where they are going. After pmp_mix.c and snd_masm.c in ft2play.
use super::load::Song;
use super::tables::SIDE;
use crate::Audible;
use crate::formats::tracker::{Data, Loop};

/// The highest rate it offered.
pub const RATE: u32 = 44_100;
/// Everybody could set how loud it was, from 1 to 32. At 4, where it began, most songs are far softer than those of
/// other trackers, and hardly any is too loud at 10.
const AMP: u32 = 10;
/// A voice at full volume in the middle.
pub const LEVEL: f32 = AMP as f32 / 32.0 * std::f32::consts::FRAC_1_SQRT_2;
/// Frames for volumes that must change at once: 5 milliseconds.
pub const QUICK: i32 = RATE as i32 / 200;
/// The lowest bits of the place between two points held where in the mix it was, and that was heard as well.
const STRAY: u32 = 32768 + 96 - 8;

/// A channel has two: the last note fades out in one while the next begins in the other.
#[derive(Debug, Clone, Default)]
pub struct Lane {
    pub on: bool,
    /// Has begun in this tick.
    pub start: bool,
    /// Gone after this tick.
    pub fading: bool,
    pub backwards: bool,
    pub sample: usize,
    pub around: Loop,
    pub begin: i32,
    pub end: i32,
    pub at: i32,
    /// Between two points, in 65536 steps.
    pub part: u32,
    pub delta: u32,
    pub volume: u8,
    pub pan: u8,
    /// Where both sides are, where they are going, how fast, and for how many frames more.
    now: [i32; 2],
    goal: [i32; 2],
    slide: [i32; 2],
    left: i32,
    /// In how many frames it was to get there.
    pub over: i32,
    /// For the engine: 0 to 256, and exact.
    pub loud: u16,
    pub hz: f64,
}

pub struct Mixer {
    pub lanes: Vec<Lane>,
    /// Which of its two lanes a channel is in.
    side: Vec<usize>,
    /// Frames in a tick.
    pub frames: usize,
    pub mute: bool,
    pub heard: Audible,
    sum: Vec<[i32; 2]>,
    /// Where the channels go that are not heard.
    aside: Vec<[i32; 2]>,
    pub out: Vec<[i16; 2]>,
    pub alone: Vec<Vec<f32>>,
}

trait Point: Copy {
    fn wide(self) -> i32;
}

impl Point for i8 {
    fn wide(self) -> i32 {
        i32::from(self) << 8
    }
}

impl Point for i16 {
    fn wide(self) -> i32 {
        self.into()
    }
}

impl Lane {
    /// Where it is on its way through the sample.
    pub fn place(&self) -> f64 {
        let at = f64::from(self.at) + f64::from(self.part) / 65536.0;
        if self.backwards { f64::from(self.begin + self.end - 1) - at } else { at }
    }

    fn set_volume(&mut self, frames: i32) {
        let volume = u32::from(self.volume) * AMP * 8;
        let pan = usize::from(self.pan);
        self.goal = [SIDE[256 - pan], SIDE[pan]].map(|side| (volume.wrapping_mul(side) >> 4) as i32);
        self.slide = [0, 1].map(|i| (self.goal[i] - self.now[i]) / frames);
        (self.left, self.over) = (frames, frames);
    }

    /// Goes round if it has come to the end; without a loop, that was all.
    fn turn(&mut self) {
        if self.at < self.end {
            return;
        }
        if self.around == Loop::Not {
            self.on = false;
            return;
        }
        let length = self.end - self.begin;
        let times = (self.at - self.end) / length + 1;
        self.at -= times * length;
        if self.around == Loop::Mirror && times & 1 == 1 {
            self.backwards = !self.backwards;
        }
    }

    /// Moves on without a sound.
    fn pass(&mut self, frames: usize) {
        let moved = u64::from(self.delta) * frames as u64 + u64::from(self.part);
        self.at += (moved >> 16) as i32;
        self.part = (moved & 0xffff) as u32;
        self.turn();
    }

    fn mix<P: Point>(&mut self, data: &[P], sum: &mut [[i32; 2]], alone: &mut [f32]) {
        let (mut done, mut stray) = (0, STRAY);
        while done < sum.len() {
            let ahead = (self.end - 1 - self.at).min(0xffff) as u32;
            let mut n = if self.delta == 0 { 0xffff } else { ((ahead << 16 | (0xffff - self.part)) / self.delta + 1) as usize }.min(sum.len() - done);
            if self.left == 0 {
                self.slide = [0; 2];
            } else {
                n = n.min(self.left as usize);
                self.left -= n as i32;
            }
            // On its way back it counts from the other end.
            let turned = |at: i32| self.begin + self.end + !at;
            let (mut at, mut part, delta) = if self.backwards { (turned(self.at), 0xffff - self.part, (self.delta as i32).wrapping_neg()) } else { (self.at, self.part, self.delta as i32) };
            part = part << 16 | stray;
            // Every frame takes two numbers of four bytes in the mix.
            let (whole, rest) = (delta >> 16, ((delta as u32) << 16) + 8);
            for (out, alone) in sum[done..done + n].iter_mut().zip(&mut alone[done..done + n]) {
                let [a, b] = [at, at + 1].map(|i| data.get(i as usize).map_or(0, |p| p.wide()));
                let v = ((i64::from(b - a) * i64::from(part >> 1)) >> 32) as i32 * 2 + a;
                for (o, volume) in out.iter_mut().zip(self.now) {
                    *o += ((i64::from(v << 12) * i64::from(volume)) >> 32) as i32;
                }
                *alone += (v << 12) as f32 * self.now[0].max(self.now[1]) as f32;
                self.now = [self.now[0] + self.slide[0], self.now[1] + self.slide[1]];
                let (next, over) = part.overflowing_add(rest);
                part = next;
                at += whole + i32::from(over);
            }
            stray = part & 0xffff;
            part >>= 16;
            (self.at, self.part) = if self.backwards { (!(at - self.begin - self.end), 0xffff - part) } else { (at, part) };
            self.turn();
            if !self.on {
                return;
            }
            done += n;
        }
    }
}

impl Mixer {
    pub fn new(channels: usize, tempo: u16) -> Self {
        let lane = Lane { pan: 128, ..Lane::default() };
        let mut m = Self { lanes: vec![lane; 2 * channels], side: vec![0; channels], frames: 0, mute: false, heard: Audible::ALL, sum: Vec::new(), aside: Vec::new(), out: Vec::new(), alone: vec![Vec::new(); channels] };
        m.tempo(tempo);
        m
    }

    pub fn tempo(&mut self, tempo: u16) {
        self.frames = (RATE * 5 / 2) as usize / usize::from(tempo.max(1));
    }

    /// The lane a channel is in.
    pub fn lane(&mut self, channel: usize) -> &mut Lane {
        &mut self.lanes[2 * channel + self.side[channel]]
    }

    /// A new tick: all volumes have come to where they were going.
    pub fn begin(&mut self) {
        for l in &mut self.lanes {
            if l.fading {
                (l.on, l.fading) = (false, false);
            }
            (l.now, l.left, l.start) = (l.goal, 0, false);
        }
    }

    /// Lets the last note of a channel go, and begins the next one if there is anything of it from `from` on.
    pub fn start(&mut self, channel: usize, song: &Song, sample: usize, from: usize) {
        let l = self.lane(channel);
        (l.fading, l.volume, l.loud) = (true, 0, 0);
        l.set_volume(QUICK);
        self.side[channel] ^= 1;
        let l = self.lane(channel);
        let s = song.sample(sample);
        (l.on, l.fading) = (from < s.end, false);
        if l.on {
            (l.start, l.backwards, l.sample, l.around) = (true, false, sample, s.around);
            (l.begin, l.end, l.at, l.part) = (s.begin as i32, s.end as i32, from as i32, 0);
        }
    }

    /// What a channel is now, where it has changed.
    pub fn set(&mut self, channel: usize, volume: Option<u16>, pan: Option<u8>, quick: bool, pitch: Option<(u32, f64)>) {
        let frames = if quick { QUICK } else { self.frames as i32 };
        let l = self.lane(channel);
        if let Some(pan) = pan {
            l.pan = pan;
        }
        if let Some(v) = volume {
            // 256 did not fit.
            (l.volume, l.loud) = (v.saturating_sub(1) as u8, v);
        }
        if volume.is_some() || pan.is_some() {
            l.set_volume(frames);
        }
        if let Some((delta, hz)) = pitch {
            (l.delta, l.hz) = (delta, hz);
        }
    }

    /// The next tick of sound.
    pub fn run(&mut self, song: &Song) {
        let n = self.frames;
        self.sum.clear();
        self.out.clear();
        self.alone.iter_mut().for_each(Vec::clear);
        if !self.mute {
            self.sum.resize(n, [0; 2]);
            self.aside.resize(n, [0; 2]);
            self.alone.iter_mut().for_each(|a| a.resize(n, 0.0));
        }
        for (i, l) in self.lanes.iter_mut().enumerate().filter(|(_, l)| l.on) {
            if self.mute || l.goal == [0; 2] && l.now == [0; 2] {
                l.pass(n);
                continue;
            }
            let alone = &mut self.alone[i / 2];
            let sum = if self.heard.has(i / 2) { &mut self.sum } else {
                self.aside.fill([0; 2]);
                &mut self.aside
            };
            match &song.sample(l.sample).data {
                Data::Narrow(d) => l.mix(d, sum, alone),
                Data::Wide(d) => l.mix(d, sum, alone),
            }
        }
        self.out.extend(self.sum.iter().map(|f| f.map(|v| (v >> 8).clamp(-0x8000, 0x7fff) as i16)));
        let scale = (-(32.0 + 8.0 + 15.0f32)).exp2();
        self.alone.iter_mut().flatten().for_each(|v| *v *= scale);
    }
}
