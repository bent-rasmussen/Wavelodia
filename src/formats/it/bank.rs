//! The samples of a song for the engine.
use super::load::{Data, Sample, Song, flag};
use crate::formats::tracker::{Bank, Loop, Path};

/// The way through a sample as long as the key is held, or once it has been let go.
pub fn path(n: usize, s: &Sample, off: bool) -> Path {
    let kind = |on: u8| if s.flags & on != 0 { Loop::PingPong } else { Loop::Forward };
    let (around, [begin, end]) = if s.flags & flag::SUSTAIN != 0 && !off {
        (kind(flag::SUSTAIN_PINGPONG), s.sustain)
    } else if s.flags & flag::LOOP != 0 {
        (kind(flag::PINGPONG), s.around)
    } else {
        (Loop::Not, [0, s.length])
    };
    Path { sample: n, around, begin: begin as usize, end: end as usize }
}

impl Bank for Song {
    fn points(&self, path: Path) -> Vec<f32> {
        // Behind the last point is only what Impulse Tracker needs to draw its lines.
        let s = &self.samples[path.sample];
        s.data.points(s.length as usize, path.end)
    }

    fn sides(&self, path: Path) -> Option<[Vec<f32>; 2]> {
        // A right side with nothing in it is one that the file has lost.
        let s = &self.samples[path.sample];
        (s.flags & flag::STEREO != 0).then(|| [&s.data, &s.right].map(|d| d.points(s.length as usize, path.end))).filter(|[l, r]| l != r && r.iter().any(|v| *v != 0.0))
    }

    fn rate(&self, sample: usize) -> f64 {
        self.samples[sample].c5.into()
    }

    fn fine(&self, sample: usize) -> bool {
        matches!(self.samples[sample].data, Data::Wide(_))
    }

    fn paths(&self) -> Vec<Path> {
        self.samples.iter().enumerate().filter(|(_, s)| s.there() && s.length > 0).flat_map(|(n, s)| {
            let (held, off) = (path(n, s, false), path(n, s, true));
            std::iter::once(held).chain((off != held).then_some(off))
        }).filter(|p| p.end > p.begin).collect()
    }
}
