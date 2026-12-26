//! What the tests for damaged songs have in common.
use super::{Bank, Loop, Tracker};
use std::collections::HashSet;
use std::sync::Arc;

type Open = fn(&[u8]) -> Option<(Box<dyn Tracker>, Arc<dyn Bank>)>;

/// Damaged modules must load with an error or play without a panic, and never stand still. What they ask the
/// engine for must be there. Gives how many could still be played. `head` is where the samples begin, which are the
/// largest part of a song, and `keep` what tells which format it is.
pub fn damage(goods: &[(&[u8], usize)], keep: usize, open: Open) -> usize {
    std::thread::scope(|t| {
        let all: Vec<_> = goods.iter().enumerate().map(|(n, &(good, head))| t.spawn(move || {
            let mut seed = 7u32 + n as u32;
            let mut random = || {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (seed >> 8) as usize
            };
            let mut played = 0;
            for round in 0..300 {
                let mut b = good.to_vec();
                for _ in 0..1 + random() % 60 {
                    let at = match round % 3 {
                        0 => keep + random() % (head - keep),
                        1 => keep + random() % (good.len().min(head + 12_000) - keep),
                        _ => keep + random() % (good.len() - keep),
                    };
                    b[at] = random() as u8;
                }
                if round % 5 == 0 {
                    b.truncate(random() % good.len());
                }
                let Some((mut p, bank)) = open(&b) else { continue };
                p.mute(round % 4 != 0);
                let mut seen = HashSet::new();
                for _ in 0..400 {
                    let Some(frames) = p.tick() else { break };
                    assert!(frames > 0);
                    if round % 4 == 0 {
                        assert_eq!(p.mixed().len(), frames);
                        continue;
                    }
                    assert!(p.voices().len() <= 128);
                    for v in p.voices().iter().flatten() {
                        assert!(v.hz.is_finite() && v.at.is_finite() && v.volume.is_finite(), "{v:?}");
                        // On its way back it may be past the first point, which is played twice.
                        assert!(v.volume >= 0.0 && v.hz >= 0.0 && v.at > -1.0, "{v:?}");
                        if seen.insert(v.path) {
                            let points = bank.points(v.path).len();
                            assert!(v.path.end < points && (v.path.around == Loop::Not || v.path.begin < v.path.end), "{v:?} of {points}");
                        }
                    }
                }
                played += 1;
            }
            played
        })).collect();
        all.into_iter().map(|t| t.join().unwrap()).sum()
    })
}

/// Whether it makes sound or only keeps the place, it must come to the same places.
pub fn silence(good: &[u8], open: Open) {
    let [mut a, mut b] = [0, 1].map(|_| open(good).unwrap().0);
    b.mute(true);
    for i in 0..1500 {
        if i == 900 {
            b.mute(false);
        }
        assert_eq!(a.tick(), b.tick(), "{i}");
        assert_eq!((a.loops(), a.place()), (b.loops(), b.place()), "{i}");
    }
    // Ramps and filters have settled soon after.
    let (mut wrong, mut all) = (0.0, 1.0);
    for (a, b) in a.mixed().iter().flatten().zip(b.mixed().iter().flatten()) {
        wrong += (f64::from(*a) - f64::from(*b)).powi(2);
        all += f64::from(*a).powi(2);
    }
    assert!(wrong < all * 1e-4, "{:.1} dB apart", 10.0 * (wrong / all).log10());
}
