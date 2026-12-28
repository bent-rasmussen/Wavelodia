//! What a channel wants to be heard, for whichever card there is.

use crate::Audible;

/// Begin again, wherever that is.
pub const AGAIN: u32 = 0xffff_ffff;

#[derive(Debug, Clone)]
pub struct Slot {
    /// The instrument whose sample it plays.
    pub sample: Option<usize>,
    pub at: u32,
    /// Between two points, in 65536 steps.
    pub part: u32,
    /// Where it was when the Ultrasound was last told; if that is somewhere else, a new note begins.
    pub known: u32,
    pub end: u32,
    /// Where it goes back to from the end, or `NO_LOOP`.
    pub back: u32,
    /// Points per frame, in 65536 steps.
    pub speed: u32,
    /// The same as it was meant: points per second.
    pub hz: f64,
    pub volume: u8,
    /// The same as it was meant, up to 1.
    pub loud: f32,
    pub known_volume: u8,
    /// How a Sound Blaster places it: 0 as usual, 1 on the other side, 4 in the middle.
    pub mix: u8,
    /// Its place from 0 to 15, if the song has one for it.
    pub pan: Option<u8>,
    /// Where it is now, from 0 to 15, if the engine may put it anywhere.
    pub place: Option<f32>,
    /// The voice of the Ultrasound that plays it.
    pub voice: Option<usize>,
    /// Has begun in this tick.
    pub start: bool,
}

impl Default for Slot {
    fn default() -> Self {
        Self { sample: None, at: 0, part: 0, known: AGAIN, end: 0, back: 0, speed: 0, hz: 0.0, volume: 0, loud: 0.0, known_volume: 255, mix: 0, pan: None, place: None, voice: None, start: false }
    }
}

/// Where the sound of a tick goes: everything at once, and each channel on its own.
#[derive(Default)]
pub struct Out {
    pub mixed: Vec<[i16; 2]>,
    pub alone: Vec<Vec<f32>>,
    /// Which of the latter go into the former.
    pub heard: Audible,
}
