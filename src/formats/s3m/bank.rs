//! The samples of a song for the engine.
use super::load::{Card, FADE, Instrument, Kind, Song};
use crate::formats::tracker::{Bank, Loop, Path};

fn way(n: usize, i: &Instrument) -> Path {
    match i.around {
        Some([begin, end]) => Path { sample: n, around: Loop::Forward, begin, end },
        None => Path { sample: n, around: Loop::Not, begin: 0, end: i.length + FADE },
    }
}

pub fn path(song: &Song, n: usize) -> Path {
    way(n, &song.instruments[n])
}

/// Where a voice is, with all rounds of a loop that have been laid out on top of each other.
pub fn place(song: &Song, n: usize, at: f64) -> f64 {
    match song.instruments[n].around {
        Some([begin, end]) if at >= end as f64 => begin as f64 + (at - begin as f64) % (end - begin) as f64,
        _ => at,
    }
}

impl Bank for Song {
    fn points(&self, path: Path) -> Vec<f32> {
        self.instruments[path.sample].points(path.end)
    }

    fn rate(&self, sample: usize) -> f64 {
        self.instruments[sample].c2.min(1 << 20).into()
    }

    fn fine(&self, sample: usize) -> bool {
        self.instruments[sample].fine
    }

    fn lines(&self) -> bool {
        matches!(self.card, Card::Ultrasound)
    }

    fn paths(&self) -> Vec<Path> {
        self.instruments.iter().enumerate().filter(|(_, i)| i.kind == Kind::Sample && i.length > 0).map(|(n, i)| way(n, i)).collect()
    }
}
