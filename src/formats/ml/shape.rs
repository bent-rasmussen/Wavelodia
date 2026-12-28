//! What MusicLine does to a waveform while it plays: one pass per tick over 16 to 256 bytes.
//! Each step works on the bytes exactly as the Amiga does, and writes down what it did, so
//! that others can do the same to a finer curve.
use super::replay::Segment;
use super::tables::{FILTER, LOSS, RESONANCE, SHARP_FILTER};

pub type Wave = [i8; 256];

/// From one waveform towards another.
#[derive(Clone, Copy, PartialEq)]
pub struct Blend {
    /// `None` is the voice's own.
    pub from: Option<Segment>,
    pub to: Segment,
    pub amount: f32,
}

/// The waveform squeezed into the first part of its cycle.
#[derive(Clone, Copy, PartialEq)]
pub struct Warp {
    /// How long that part is.
    pub part: f32,
    /// The same as the Amiga had it, in bytes.
    pub bytes: u16,
    /// How much of the plain waveform is heard along with it.
    pub plain: f32,
    /// Whether the rest is filled with more of the same, or holds the last value.
    pub fill: bool,
    /// By how much each repeat after the second is longer than the one before.
    pub drift: f32,
}

#[derive(Clone, Copy, PartialEq)]
pub enum With {
    /// Another copy of the voice's own waveform.
    Itself,
    Other(Segment),
    /// What this mixer put out last tick.
    Before,
}

#[derive(Clone, Copy, PartialEq)]
pub struct Mix {
    pub with: With,
    /// How far ahead the other one is, in cycles.
    pub shift: f32,
    /// The same as the Amiga had it, in bytes.
    pub bytes: u16,
    pub gain: f32,
    /// How many times each point went over the top and came back in at the bottom.
    pub wraps: Wave,
}

#[derive(Clone, Copy, PartialEq)]
pub struct Filter {
    /// Starts over from the end of the waveform instead of where it was last tick.
    pub fresh: bool,
    /// Pull towards the waveform, and speed kept, per point.
    pub pull: f32,
    pub keep: f32,
    /// Level going in and coming out.
    pub before: f32,
    pub after: f32,
    pub wraps: Wave,
    /// What the Amiga made of it when its numbers ran over, which nothing else can tell.
    pub broken: Option<Wave>,
}

/// How a voice's waveform of this tick was made.
#[derive(Clone, Copy, PartialEq)]
pub struct Shape {
    pub base: Segment,
    pub blend: Option<Blend>,
    pub warp: Option<Warp>,
    pub mix: Option<Mix>,
    pub resonance: Option<Filter>,
    pub filter: Option<Filter>,
}

impl Shape {
    pub fn plain(base: Segment) -> Self {
        Self { base, blend: None, warp: None, mix: None, resonance: None, filter: None }
    }
}

pub fn blend(from: &Wave, to: &Wave, factor: i32, n: usize) -> Wave {
    let mut out = [0; 256];
    for i in 0..n {
        let (a, b) = (i32::from(from[i]), i32::from(to[i]));
        out[i] = (((b - a) * factor >> 8) + a) as i8;
    }
    out
}

/// Squeezes `n` points into `part`. `kind`: 0 only that, 1 mostly, 2 half, 3 a quarter.
pub fn warp(x: &Wave, part: usize, n: usize, kind: u16, fill: bool) -> Wave {
    let mut out = *x;
    if part >= n || part == 0 {
        return out;
    }
    let add = |i: usize, w: i8| {
        let (w, x) = (i32::from(w), i32::from(x[i]));
        (match kind {
            1 => 3 * w + x >> 2,
            2 => w + x >> 1,
            3 => w + 3 * x >> 2,
            _ => w,
        }) as i8
    };
    for (i, &from) in places(part, n, kind % 2 == 1, fill)[..n].iter().enumerate() {
        out[i] = add(i, x[usize::from(from)]);
    }
    out
}

/// Which of the points each of them becomes, for a `part` that is less than all of them.
pub fn places(part: usize, n: usize, drift: bool, fill: bool) -> [u8; 256] {
    let mut out = [0; 256];
    // The Amiga reads its places from a table with a row for every length.
    let (mut row, mut k) = (part, 0);
    let mut last = 0;
    for (i, out) in out[..n].iter_mut().enumerate() {
        if i < part || fill {
            last = ((k + 1) * n / row).clamp(1, n) - 1;
            k += 1;
            if k == row {
                (row, k) = (row + 1, 0);
            }
            // Two of its loops go back to the start of the row only once, and then read on into the next.
            if (i + 1) % part == 0 && (i + 1 == part || !drift) {
                (row, k) = (part, 0);
            }
        }
        *out = last as u8;
    }
    out
}

/// Adds `other`, `shift` points ahead, to `x`. `None` adds `out` to itself, in place.
pub fn mix(x: &Wave, other: Option<&Wave>, out: &mut Wave, shift: usize, n: usize, loud: bool) -> Wave {
    let mut wraps = [0; 256];
    for i in 0..n {
        let at = (i + shift) % n;
        let sum = i32::from(x[i]) + i32::from(other.map_or(out[at], |o| o[at])) >> i32::from(!loud);
        out[i] = sum as i8;
        wraps[i] = (sum - i32::from(sum as i8) >> 8) as i8;
    }
    wraps
}

/// A weight on a spring that follows the waveform. Returns the waveform, how often each point
/// wrapped around, and whether the numbers ran over on the way.
fn spring(x: &Wave, n: usize, last: &mut i8, before: u32, after: u32, pull: impl Fn(i32) -> i32, keep: i16) -> (Wave, Wave, bool) {
    let (mut out, mut wraps, mut over) = ([0; 256], [0; 256], false);
    let mut state = i16::from(*last) << 7;
    let mut speed = 0i16;
    for i in 0..n {
        let wanted = i32::from(speed) + pull((i32::from(x[i]) << before) - i32::from(state));
        speed = wanted as i16;
        let moved = i32::from(state) + i32::from(speed);
        state = moved as i16;
        over |= i32::from(speed) != wanted || i32::from(state) != moved;
        let v = state >> after;
        out[i] = v as i8;
        wraps[i] = (v - i16::from(v as i8) >> 8) as i8;
        speed = (i32::from(speed) * i32::from(keep) >> 15) as i16;
    }
    *last = out[n - 1];
    (out, wraps, over)
}

fn note(fresh: bool, pull: f32, keep: i16, before: u32, loud: bool, (out, wraps, over): (Wave, Wave, bool)) -> Filter {
    let broken = over.then_some(out);
    Filter { broken, fresh, pull, keep: f32::from(keep) / 32_768.0, before: 2f32.powi(before as i32 - 7), after: if loud { 2.0 } else { 1.0 }, wraps }
}

pub fn resonance(x: &mut Wave, n: usize, at: u16, amp: u8, last: &mut i8, fresh: bool, loud: bool) -> Filter {
    if fresh {
        *last = x[n - 1] >> 2;
    }
    let lazy = i32::from(RESONANCE[usize::from(at / 2).min(255)]);
    let keep = (u32::from(0x8000 - LOSS[usize::from(amp)]) * 0xe666 >> 16) as i16;
    let made = spring(x, n, last, 5, if loud { 6 } else { 7 }, |d| (d << 7) / lazy, keep);
    *x = made.0;
    note(fresh, 128.0 / lazy as f32, keep, 5, loud, made)
}

pub fn filter(x: &mut Wave, n: usize, at: u16, sharp: bool, last: &mut i8, fresh: bool, loud: bool) -> Filter {
    let open = if sharp { &SHARP_FILTER } else { &FILTER }[usize::from(at / 2).min(255)];
    if fresh {
        *last = if sharp { x[n - 1] >> 1 } else { x[n - 1] };
    }
    let rest = 0x8000 - i32::from(open);
    // The plain one was meant to be 15/16, but the Amiga takes the number as negative.
    let keep = if sharp { rest * 0xe666 >> 16 } else { rest * -0x1000 >> 16 } as i16;
    let pull = i32::from(open >> 1);
    let before = if sharp { 6 } else { 7 };
    let made = spring(x, n, last, before, if loud { 6 } else { 7 }, |d| d * pull >> 14, keep);
    *x = made.0;
    note(fresh, pull as f32 / 16_384.0, keep, before, loud, made)
}
