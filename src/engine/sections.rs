//! Where the parts of a song begin: at a position where other instruments play than did before.
//!
//! Trackers go through a list of patterns, and composers bring in the bass, the drums or the tune where a new one begins.
//! For each position it is noted how much of the time every instrument sounds. If that is very different from the position
//! before, something new begins there. How a part is called, and whether it is the same as an earlier one, nobody can tell.
use super::front::{Note, Place};
use std::collections::HashMap;

/// More than anybody could tell apart in a line.
const MOST: usize = 32;
/// Positions shorter than this many seconds are taken together with the next.
const SHORT: f64 = 2.5;
/// Parts are at least this long, and in a long song a part of all of it, or they would tell no more than a ruler does.
const APART: f64 = 5.0;
const SHARE: f64 = 24.0;
/// How different two positions are, 0..=1, before it counts.
const OTHER: f64 = 0.33;

/// Seconds where a part begins, the beginning of the song left out. The rest is 0.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sections([f32; MOST]);

impl Default for Sections {
    fn default() -> Self {
        Self([0.0; MOST])
    }
}

impl Sections {
    pub fn iter(&self) -> impl Iterator<Item = f32> + '_ {
        self.0.iter().copied().take_while(|s| *s > 0.0)
    }
}

type Heard = HashMap<(bool, u32), f64>;

#[derive(Default)]
pub struct Counter {
    now: Heard,
    position: usize,
    from: f64,
    time: f64,
    /// When each one began, how long it was, and who was heard in it for how many seconds.
    all: Vec<(f64, f64, Heard)>,
}

impl Counter {
    pub fn hear(&mut self, notes: &[Option<Note>], place: Place, seconds: f64) {
        if place.position != self.position && self.time - self.from >= SHORT {
            self.end();
        }
        self.position = place.position;
        for (v, n) in notes.iter().enumerate().filter_map(|(v, n)| Some((v, n.as_ref().filter(|n| n.gain > 0.02)?))) {
            // Where nobody knows who plays, the voice tells most.
            *self.now.entry(if n.who == 0 { (false, v as u32) } else { (true, n.who) }).or_default() += seconds;
        }
        self.time += seconds;
    }

    fn end(&mut self) {
        self.all.push((self.from, self.time - self.from, std::mem::take(&mut self.now)));
        self.from = self.time;
    }

    pub fn read(mut self) -> Sections {
        self.end();
        let least = APART.max(self.time / SHARE);
        let mut found: Vec<(f64, f64)> = self.all.windows(2).map(|w| (w[1].0, apart(&w[0], &w[1]))).filter(|f| f.1 >= OTHER).collect();
        // Of two that are close the clearer one counts, and so do the clearest if there are too many.
        found.sort_by(|a, b| b.1.total_cmp(&a.1));
        let mut kept: Vec<f64> = Vec::new();
        for (at, _) in found {
            if kept.len() < MOST && at >= APART && self.time - at >= APART && kept.iter().all(|k| (k - at).abs() >= least) {
                kept.push(at);
            }
        }
        kept.sort_by(f64::total_cmp);
        let mut s = Sections::default();
        s.0.iter_mut().zip(kept).for_each(|(s, k)| *s = k as f32);
        s
    }
}

/// How much of what is heard in one of them is not heard in the other.
fn apart(a: &(f64, f64, Heard), b: &(f64, f64, Heard)) -> f64 {
    let part = |of: &(f64, f64, Heard), who| of.2.get(who).map_or(0.0, |s| (s / of.1.max(0.1)).min(1.0));
    let keys = a.2.keys().chain(b.2.keys().filter(|k| !a.2.contains_key(k)));
    let (off, all) = keys.map(|k| (part(a, k), part(b, k))).fold((0.0, 0.0), |(off, all), (x, y)| (off + (x - y).abs(), all + x.max(y)));
    // Silence is like nothing else, but one short sound more or less is no new part.
    if all > 0.2 { off / all } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::super::front::Sound;
    use super::*;

    /// Positions of so many seconds, and who plays in each.
    fn found(long: f64, all: &[&[u32]]) -> Vec<f32> {
        let mut c = Counter::default();
        for (position, who) in all.iter().enumerate() {
            for row in 0..(long * 50.0) as usize {
                let notes: Vec<_> = who.iter().map(|w| Some(Note { heard: 200.0, tone: 200.0, gain: 0.5, start: row == 0, sound: Sound::Silence, seat: None, who: *w, struck: false })).collect();
                c.hear(&notes, Place { position, row }, 0.02);
            }
        }
        c.read().iter().map(f32::round).collect()
    }

    #[test]
    fn a_part_begins_where_others_play() {
        let (few, more, others): (&[u32], &[u32], &[u32]) = (&[1, 2], &[1, 2, 3, 4], &[5, 6]);
        assert_eq!(found(8.0, &[few, few, more, more, others, others, few]), [16.0, 32.0, 48.0]);
        // One instrument of many more or less is no new part, and neither is another order of the same.
        assert_eq!(found(8.0, &[&[1, 2, 3, 4], &[1, 2, 3], &[3, 2, 1], &[4, 1, 2, 3]]), [0.0; 0]);
        // Nor the last moment, and a song with one position has none.
        assert_eq!((found(3.0, &[few, few, others]), found(60.0, &[few])), (vec![], vec![]));
        assert_eq!(found(0.0, &[]), [0.0; 0]);
    }

    #[test]
    fn there_are_never_so_many_that_they_say_nothing() {
        let all: Vec<&[u32]> = (0..200).map(|i| if i % 2 == 0 { &[1u32, 2][..] } else { &[3, 4] }).collect();
        for long in [0.5, 3.0, 6.0] {
            let n = found(long, &all);
            assert!(n.len() <= SHARE as usize && n.windows(2).all(|w| f64::from(w[1] - w[0]) >= APART - 1.0), "{n:?}");
        }
    }
}
