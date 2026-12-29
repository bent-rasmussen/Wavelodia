//! Which instruments are struck and have nothing to say about the harmony, though their sound has a pitch.
//!
//! A hiss has no pitch, and so it is a drum. But a cymbal, a bell or a tom has one, and so has a guitar. What tells them
//! apart is what the composer does with them: a drum is struck at the same pitch throughout the song, or at two of them,
//! while others play melodies. A chord may also stay where it is, but does not die away as fast; see
//! `Strand::falls_fast`. In 81 songs for the Amiga that left drums, and hardly anything else.
use super::front::{Note, Sound};
use std::collections::HashMap;

/// More than any song has.
const MOST: usize = 32;
/// So many strokes are needed to know, and so large a part of them at one pitch or two.
const LEAST: usize = 8;
const SAME: f64 = 0.9;

/// `Note::who` of those that are struck. Nobody is at first.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Struck([u32; MOST]);

impl Struck {
    pub fn all(&self) -> impl Iterator<Item = u32> {
        self.0.iter().copied().take_while(|w| *w != 0)
    }

    pub fn has(&self, who: u32) -> bool {
        self.all().any(|w| w == who)
    }
}

/// Counts at which pitches everybody plays, before the song is heard.
#[derive(Default)]
pub struct Counter(HashMap<u32, HashMap<i32, usize>>);

impl Counter {
    pub fn hear(&mut self, notes: &[Option<Note>]) {
        for n in notes.iter().flatten().filter(|n| (n.start || n.struck) && n.gain > 0.0 && n.who != 0) {
            if let Sound::Pcm { speed, now: Some(_), .. } = &n.sound {
                // To the nearest quarter of a tone.
                *self.0.entry(n.who).or_default().entry((speed.max(1.0).log2() * 24.0).round() as i32).or_default() += 1;
            }
        }
    }

    pub fn read(self) -> Struck {
        let mut found: Vec<(usize, u32)> = self.0.into_iter().filter_map(|(who, at)| {
            let mut at: Vec<usize> = at.into_values().collect();
            at.sort_by(|a, b| b.cmp(a));
            let all: usize = at.iter().sum();
            (all >= LEAST && at.iter().take(2).sum::<usize>() as f64 >= SAME * all as f64).then_some((all, who))
        }).collect();
        // Always in the same order, those that are heard most first.
        found.sort_by_key(|f| (std::cmp::Reverse(f.0), f.1));
        let mut struck = Struck::default();
        struck.0.iter_mut().zip(found).for_each(|(s, f)| *s = f.1);
        struck
    }
}

#[cfg(test)]
mod tests {
    use super::super::front::Stretch;
    use super::*;

    #[test]
    fn a_drum_stays_at_its_pitch_and_a_melody_does_not() {
        let data: std::sync::Arc<[f32]> = vec![0.5; 100].into();
        let mut c = Counter::default();
        let mut play = |who: u32, speeds: &[f64]| {
            for &speed in speeds {
                let now = Some(Stretch { data: data.clone(), start: 0, len: 100 });
                c.hear(&[None, Some(Note { heard: 0.0, tone: 500.0, gain: 1.0, start: true, sound: Sound::Pcm { speed, now, then: None, part: 0.0, own: None, side: None }, seat: None, who, struck: false })]);
            }
        };
        play(3, &[8000.0; 20]);
        // Two pitches, and one that is a little out of tune.
        play(5, &[8000.0, 4000.0, 8010.0].repeat(10));
        play(7, &[8000.0, 9000.0, 10_000.0, 12_000.0].repeat(5));
        // Too seldom to know, and nobody in particular.
        play(9, &[8000.0; 5]);
        play(0, &[8000.0; 50]);
        let struck = c.read();
        assert_eq!(struck.all().collect::<Vec<_>>(), [5, 3]);
        assert!(struck.has(3) && !struck.has(7) && !struck.has(0) && !Struck::default().has(0));
    }
}
