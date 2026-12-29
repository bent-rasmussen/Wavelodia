//! The samples of a song for the engine, numbered through all instruments.
use super::load::{SAMPLES, Sample, Song};
use crate::formats::tracker::{Bank, Data, Path};

fn path(n: usize, s: &Sample) -> Path {
    Path { sample: n, around: s.around, begin: s.begin, end: s.end }
}

impl Bank for Song {
    fn points(&self, path: Path) -> Vec<f32> {
        self.sample(path.sample).data.points(path.end, path.end)
    }

    fn sides(&self, path: Path) -> Option<[Vec<f32>; 2]> {
        let sides = self.sample(path.sample).sides.as_ref()?;
        Some([0, 1].map(|i| sides[i].points(path.end, path.end))).filter(|[l, r]| l != r)
    }

    fn rate(&self, sample: usize) -> f64 {
        let s = self.sample(sample);
        8363.0 * (f64::from(s.relative) / 12.0 + f64::from(s.fine) / 1536.0).exp2()
    }

    fn player(&self, sample: usize) -> u32 {
        (sample / SAMPLES) as u32 + 1
    }

    fn fine(&self, sample: usize) -> bool {
        matches!(self.sample(sample).data, Data::Wide(_))
    }

    fn paths(&self) -> Vec<Path> {
        self.sounds().map(|(n, s)| path(n, s)).collect()
    }
}
