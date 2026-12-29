//! What a replayer tells the engines, whatever the format.
use super::instead::Synth;
use super::PAULA_HZ;
use super::cycle::Table;
use super::restore::{Care, Top};
use crate::Audible;
use crate::chips::opl::Shot;
use crate::formats::tracker::Ease;
use std::sync::Arc;

/// Part of a buffer of samples in -1..=1.
#[derive(Clone)]
pub struct Stretch {
    pub data: Arc<[f32]>,
    pub start: usize,
    pub len: usize,
}

pub enum Action {
    Keep,
    /// New contents for a loop that keeps running.
    Swap(Stretch),
    Play { now: Option<Stretch>, queued: Option<Stretch>, then: Option<Stretch> },
    /// Switched off in the middle of whatever it plays. It stays at its last sample.
    Stop,
}

/// A voice as the Amiga hears it.
pub struct Regs {
    pub period: u16,
    pub volume: f32,
    pub action: Action,
    /// When in the tick, 0..1, a note starts, when its loop is set, and when period and volume are.
    pub late: [f64; 3],
}

/// For voices that may be anywhere.
#[derive(Clone, Copy)]
pub struct Seat {
    /// Who plays it.
    pub channel: usize,
    /// -1 left, 1 right.
    pub pan: f32,
    /// Turned over on the right side.
    pub behind: bool,
    /// Louder by this after everything that sounds different when it is louder.
    pub after: f32,
    /// Hz and how much it rings.
    pub filter: Option<[f32; 2]>,
    /// How its tracker gets from one volume to the next, if that takes time.
    pub ease: Option<Ease>,
}

/// A voice as a musician would write it down.
#[derive(Clone)]
pub struct Note {
    /// Pitch by ear; decides place and width.
    pub heard: f32,
    /// The note in Hz; 0 for drums and noise.
    pub tone: f32,
    pub gain: f32,
    /// Begin from the start, even if the same sound is already playing.
    pub start: bool,
    pub sound: Sound,
    /// `None` is where the Amiga has that voice.
    pub seat: Option<Seat>,
    /// Which of the song's instruments it is, by any number but nought; nought if it cannot be told.
    pub who: u32,
    /// A note is struck though the sound does not start anew, as in AHX, where it never stops.
    pub struck: bool,
}

#[derive(Clone)]
pub enum Sound {
    Silence,
    /// Moves from one table to another; `span` is how far along it is at both ends of the tick.
    Cycle { hz: f64, from: Table, to: Table, span: [f32; 2] },
    /// Two different stretches of it, for left and right. `None` keeps the last.
    Noise { period: u16, buffers: Option<[Stretch; 2]> },
    /// `speed` is samples per second. `now` starts it, `part` of a sample after its first, and `then` follows
    /// when it runs out. `own` can play a note of its own instead of all this. If the sample is in stereo, those are its
    /// left side, and `side` holds half of what the right one lacks of it, point for point as in their `data`.
    Pcm { speed: f64, now: Option<Stretch>, then: Option<Stretch>, part: f64, own: Option<Arc<Synth>>, side: Option<Arc<[f32]>> },
    /// A channel of the synthesizer, as it is at the beginning of the tick.
    Synth(Box<Shot>),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Place {
    pub position: usize,
    pub row: usize,
}

/// What a voice plays of all that the song has brought along, for whoever makes a list of that.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Played {
    /// See `Listed::id`.
    pub id: u32,
    /// How many of its points are gone through in a second. Nought for what has none.
    pub rate: f64,
    /// Where it begins and how long it is, and where what it goes round in begins and ends: for songs that have no list of
    /// their samples.
    pub lies: Option<Lies>,
}

pub type Lies = ([usize; 2], Option<[usize; 2]>);

/// A replayer that can describe each tick to either kind of engine.
pub trait Front: Send {
    /// Moves on a tick and returns its length in clocks; `None` once the song has stopped.
    fn advance(&mut self) -> Option<u64>;
    /// Clocks in a second.
    fn clock(&self) -> f64 {
        PAULA_HZ
    }
    fn loops(&self) -> u32;
    fn place(&self) -> Place;
    fn regs(&mut self) -> Vec<Regs>;
    /// Voices that do not sound may be left out.
    fn notes(&mut self) -> Vec<Option<Note>>;
    /// How many points of what it plays stand for one of the song's own samples, if it plays those as they are elsewhere.
    fn finer(&self) -> f64 {
        1.0
    }
    /// How many points the waveform of a voice has, if it is a short sample and no synthesizer made it.
    fn points(&self, _voice: usize) -> Option<usize> {
        None
    }
    /// What a voice plays after `notes` were asked for. `None` if it is nothing that the song has brought along, or if nobody knows.
    fn played(&self, _voice: usize) -> Option<Played> {
        None
    }
    /// What is known about the sample that a voice plays.
    fn care(&self, _voice: usize) -> Care {
        Care::amiga(Top::Held)
    }
    /// While this is on, notes need not sound right: they are only passed on the way to somewhere else.
    fn hurry(&mut self, _on: bool) {}
    /// Whether clicks where the loops of samples are joined are to be taken out.
    fn clean_loops(&mut self, _on: bool) {}
    /// Whether notes that the Amiga could only play nearly right are to be right.
    fn true_tuning(&mut self, _on: bool) {}
    /// Which voices are to be in what is `finished`. All others can be left out later.
    fn hear(&mut self, _only: Audible) {}
    /// Whether the song has switched the Amiga's filter on or off.
    fn filter(&self) -> Option<bool> {
        None
    }
    /// The period of the software mixer, if the Amiga needed one.
    fn mixer(&self) -> Option<u32> {
        None
    }
    /// For replayers that know what the sound chip does down to the clock.
    fn exact(&self) -> bool {
        false
    }
    /// Then, in place of `regs`: every new level of each voice in this tick, and when, in clocks.
    fn levels(&mut self) -> Vec<Vec<(u64, f32)>> {
        Vec::new()
    }
    /// What each voice adds to that mixer in this tick, in place of `regs`.
    fn mixed(&mut self) -> Vec<Vec<f32>> {
        Vec::new()
    }
    /// For trackers that mix everything themselves, a frame for each clock: the sound of this tick, and every
    /// channel on its own.
    fn finished(&self) -> Option<(&[[i16; 2]], &[Vec<f32>])> {
        None
    }
    /// The sound of a synthesizer that plays beside it, at its own rate.
    fn synth(&self) -> Option<&[i16]> {
        None
    }
}
