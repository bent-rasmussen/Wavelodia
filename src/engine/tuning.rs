//! What the notes of an Amiga would be if its sound chip knew more than whole numbers.
//!
//! The chip counts so many clocks for each point of a sample. High notes have few, so what is nearest may be up to 6 cents too high
//! or too low, and the players have tables of such numbers. Here a number from such a table becomes the note that was meant. What
//! lies between two of them, in a slide or a vibrato, or beside one on purpose, is moved as they are, so that nothing jumps.
use std::sync::LazyLock;

/// Nobody rounds further than this. A number that is off by more, in octaves, was meant to be.
const MOST: f64 = 12.0 / 1200.0;

pub struct Tuning {
    /// For each way to tune a sample: the numbers of its table as octaves, from the lowest, and by how much the note that is meant
    /// lies above.
    rows: Vec<Vec<[f64; 2]>>,
}

impl Tuning {
    /// Each row begins with the same note and goes up by semitones: the first eight tuned up by an eighth of one each, and the
    /// others down, as ProTracker has them.
    fn new<'a>(rows: impl IntoIterator<Item = &'a [u16]>) -> Self {
        let rows: Vec<Vec<f64>> = rows.into_iter().map(|r| r.iter().map(|&p| f64::from(p).log2()).collect()).collect();
        let above = |row: usize, n: usize| (n as f64 + (if row < 8 { row as f64 } else { row as f64 - 16.0 }) / 8.0) / 12.0;
        // The song as a whole gets neither higher nor lower.
        let (sum, count) = rows.iter().enumerate().flat_map(|(r, row)| row.iter().enumerate().map(move |(n, p)| p + above(r, n))).fold((0.0, 0), |(s, n), v| (s + v, n + 1));
        let middle = sum / f64::from(count);
        let right = |r: usize, n: usize, p: f64| Some(p - (middle - above(r, n))).filter(|by| by.abs() < MOST).unwrap_or(0.0);
        Self { rows: rows.iter().enumerate().map(|(r, row)| row.iter().enumerate().map(|(n, &p)| [p, right(r, n, p)]).collect()).collect() }
    }

    /// The period that was meant.
    pub fn period(&self, row: u8, period: u16) -> f64 {
        let (row, p) = (&self.rows[usize::from(row) % self.rows.len()], f64::from(period.max(1)));
        let at = p.log2();
        // They fall.
        let next = row.partition_point(|v| v[0] > at);
        let by = match (next.checked_sub(1).map(|n| row[n]), row.get(next)) {
            (Some(a), Some(b)) => a[1] + (b[1] - a[1]) * (a[0] - at) / (a[0] - b[0]),
            (Some(end), None) | (None, Some(&end)) => end[1],
            (None, None) => 0.0,
        };
        p * (-by).exp2()
    }
}

/// `period` as it is, or as it was meant.
pub fn period(tuning: Option<&Tuning>, row: u8, period: u16) -> f64 {
    tuning.map_or(f64::from(period), |t| t.period(row, period))
}

pub static PROTRACKER: LazyLock<Tuning> = LazyLock::new(|| {
    let all = crate::formats::pt::periods();
    Tuning::new(all.iter().map(Vec::as_slice))
});
pub static AON: LazyLock<Tuning> = LazyLock::new(|| Tuning::new(crate::formats::aon::PERIODS.chunks(60)));
/// The same numbers in AHX and Future Composer: five octaves.
pub static USUAL: LazyLock<Tuning> = LazyLock::new(|| Tuning::new([&crate::formats::aon::PERIODS[..60]]));
/// The first 48 rise; the rest are some of those again.
pub static TFMX: LazyLock<Tuning> = LazyLock::new(|| Tuning::new([&crate::formats::tfmx::PERIODS[..48]]));

#[cfg(test)]
mod tests {
    use super::*;

    fn cents(a: f64, b: f64) -> f64 {
        1200.0 * (a / b).log2()
    }

    /// The fifth from C to G had 7 cents too few in the highest octave.
    #[test]
    fn chords_are_as_they_were_meant() {
        for (name, t, rows, count) in [("pt", &*PROTRACKER, 16, 36), ("aon", &*AON, 16, 60), ("usual", &*USUAL, 1, 60), ("tfmx", &*TFMX, 1, 48)] {
            assert_eq!((t.rows.len(), t.rows.iter().all(|r| r.len() == count)), (rows, true), "{name}");
            let (mut most, mut was, mut sum) = (0.0f64, 0.0f64, 0.0);
            for (r, row) in t.rows.iter().enumerate() {
                let all: Vec<u16> = row.iter().map(|v| v[0].exp2().round() as u16).collect();
                for w in all.windows(8) {
                    let true_ = |p| t.period(r as u8, p);
                    most = most.max((cents(true_(w[0]), true_(w[7])) - 700.0).abs());
                    was = was.max((cents(w[0].into(), w[7].into()) - 700.0).abs());
                }
                sum += all.iter().map(|&p| cents(p.into(), t.period(r as u8, p))).sum::<f64>();
                // Nothing is moved further than it was off.
                assert!(row.iter().all(|v| v[1].abs() * 1200.0 < 10.0), "{name} {r}");
            }
            assert!(most < 0.01 && was > 5.0 && sum.abs() < 0.1, "{name}: {most} {was} {sum}");
        }
    }

    /// A slide goes on in one direction, and two voices that are a little apart stay so.
    #[test]
    fn what_lies_between_stays_between() {
        for t in [&*PROTRACKER, &*AON, &*USUAL, &*TFMX] {
            for row in 0..16 {
                for p in 50..4000 {
                    let (a, b) = (t.period(row, p), t.period(row, p + 1));
                    let (was, is) = (cents(f64::from(p) + 1.0, p.into()), cents(b, a));
                    assert!(is > 0.35 * was && is < 1.65 * was, "{row} {p}: {was} {is}");
                    assert!(cents(a, p.into()).abs() < 10.0);
                }
            }
        }
        assert!(PROTRACKER.period(200, 0).is_finite() && PROTRACKER.period(0, u16::MAX).is_finite());
    }
}
