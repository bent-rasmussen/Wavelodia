//! Sounds of a song that lie in one long row, by where they start and how long they are.
use super::cycle::{Cycles, Table};
use super::front::Stretch;
use super::restore::{self, Heard, Kept, Top, UP};
use super::{Grade, curve};
use std::collections::HashMap;
use std::sync::Arc;

/// Loops up to this many bytes are waveforms rather than recordings.
pub const CYCLE: usize = 256;

/// Where a sound lies and how many bytes it has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Part {
    pub start: usize,
    pub len: usize,
}

/// Recordings and what they go on with.
pub type Restored = Kept<(Part, Option<Part>, Top)>;

pub struct Shelf {
    memory: Arc<[f32]>,
    /// From here on there is only silence.
    end: usize,
    cycles: Cycles<Part>,
    restored: Arc<Restored>,
    ear: HashMap<Part, Heard>,
    /// Recordings that may also be played from somewhere in the middle.
    whole: Vec<Part>,
    /// `None` if the points are to be played as they are.
    top: Option<Top>,
    /// Whether clicks in loops are taken out.
    pub clean: bool,
    /// Held for as long as what is restored in the background is wanted.
    wanted: Option<Arc<()>>,
}

fn restored_part(memory: &[f32], first: Part, looped: Option<Part>, top: Top) -> restore::Sample {
    let slice = |p: Part| &memory[p.start..][..p.len];
    restore::restore(slice(first), looped.map(slice), top)
}

impl Shelf {
    /// With `top`, recordings are made better before they are played.
    pub fn new(memory: &[i8], end: usize, grade: &Grade, top: Option<Top>) -> Self {
        Self {
            memory: memory.iter().map(|&b| f32::from(b) / 128.0).collect(),
            end,
            cycles: Cycles::new(grade.top_hz, grade.tables_per_octave),
            restored: Arc::default(),
            ear: HashMap::new(),
            whole: Vec::new(),
            top,
            clean: false,
            wanted: None,
        }
    }

    pub fn with_whole(mut self, whole: Vec<Part>) -> Self {
        self.whole = whole;
        self
    }

    /// With what earlier players of the song have restored already.
    pub fn with_restored(mut self, restored: Arc<Restored>) -> Self {
        self.restored = restored;
        self
    }

    /// Restores all of this in the background, so that no sound has to wait for it when its time comes.
    pub fn prepare(&mut self, all: Vec<(Part, Option<Part>)>) {
        if let Some(top) = self.top {
            let memory = self.memory.clone();
            let all = all.into_iter().map(|(first, looped)| (first, looped, top)).collect();
            self.wanted = Some(self.restored.prepare(all, move |(first, looped, top)| restored_part(&memory, first, looped, top)));
        }
    }

    /// The recording that this is the end of, or all of.
    pub fn whole(&self, p: Part) -> Part {
        let end = p.start + p.len;
        self.whole.iter().copied().find(|w| w.start <= p.start && w.start + w.len == end && end <= self.memory.len()).unwrap_or(p)
    }

    /// As the sound chip sees it, which ignores the lowest bit of an address.
    pub fn raw(&self, p: Part) -> Stretch {
        Stretch { data: self.memory.clone(), start: p.start & !1, len: p.len }
    }

    /// Without the silence at the end; `None` if nothing is left.
    pub fn trim(&self, p: Part) -> Option<Part> {
        let len = p.len.min(self.end.saturating_sub(p.start));
        (len > 2).then_some(Part { start: p.start, len })
    }

    fn slice(&self, p: Part) -> &[f32] {
        &self.memory[p.start..][..p.len]
    }

    /// One cycle of a waveform, for playing it at `hz`.
    pub fn table(&mut self, p: Part, hz: f64) -> Table {
        let wave = &self.memory[p.start..][..p.len];
        self.cycles.table(&p, hz, || curve::redraw(wave))
    }

    /// The same for a waveform that is only there for a moment.
    pub fn passing(&self, wave: &[f32], hz: f64) -> Table {
        // As many points as the highest harmonics need, and no more.
        self.cycles.once(&curve::sketch(wave, 2048), hz)
    }

    /// A loop that is only there for a moment, as fine as `sample` gives it.
    pub fn finer(&self, p: Part) -> (Option<Stretch>, f64) {
        if self.top.is_none() {
            return (Some(Stretch { data: self.memory.clone(), start: p.start, len: p.len }), 1.0);
        }
        let data: Arc<[f32]> = restore::smooth(self.slice(p)).into();
        (Some(Stretch { len: data.len(), data, start: 0 }), UP as f64)
    }

    pub fn wave(&self, p: Part) -> &[f32] {
        self.slice(p)
    }

    /// A recording and what it goes on with, and how much finer they are than they were.
    pub fn sample(&mut self, first: Part, looped: Option<Part>) -> (Stretch, Option<Stretch>, f64) {
        let Some(top) = self.top else {
            let plain = |p: Part| Stretch { data: self.memory.clone(), start: p.start, len: p.len };
            return (plain(first), looped.map(plain), 1.0);
        };
        let part = first;
        let first = self.whole(part);
        let sample = self.restored.get((first, looped, top), || restored_part(&self.memory, first, looped, top)).choose(self.clean);
        let start = (part.start - first.start) * UP;
        // It may have been made longer.
        let len = if looped.is_none() && part.start + part.len == first.start + first.len { sample.first.saturating_sub(start) } else { part.len * UP };
        (Stretch { data: sample.data.clone(), start, len }, sample.looped.clone(), UP as f64)
    }

    /// The note that a synthesizer plays instead of a recording, if one can; see `restore::Sample::strike`.
    pub fn strike(&self, all: Part, speed: f64, touch: f32, turn: &mut u32) -> Option<Stretch> {
        let top = self.top.filter(|_| self.whole(all) == all)?;
        self.restored.get((all, None, top), || restored_part(&self.memory, all, None, top)).strike(speed, touch, turn)
    }

    pub fn listen(&mut self, p: Part) -> Heard {
        let p = self.whole(p);
        if let Some(&h) = self.ear.get(&p) {
            return h;
        }
        let h = restore::listen(self.slice(p));
        self.ear.insert(p, h);
        h
    }
}
