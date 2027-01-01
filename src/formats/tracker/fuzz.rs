//! What the tests for damaged songs have in common.
use super::{Bank, Loop, Tracker, Voice};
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

/// A voice that does not say that it begins has to be where it would have come to by itself: Clean and Enhanced hear
/// of a leap in no other way. Gives how many ticks of a voice were looked at.
pub fn leaps(good: &[u8], open: Open) -> usize {
    let (mut p, _) = open(good).unwrap();
    p.mute(true);
    let (mut before, mut looked): (Vec<Option<(Voice, f64)>>, _) = (Vec::new(), 0);
    // Along the way, and how long it is before it comes to the same place again.
    let along = |v: &Voice| {
        let (begin, end) = (v.path.begin as f64, v.path.end as f64);
        let turn = f64::from(u8::from(v.path.around == Loop::PingPong));
        (if v.backwards { 2.0 * end - turn - v.at } else { v.at }, 2.0f64.powi(i32::from(v.path.around != Loop::Forward)) * (end - begin))
    };
    for tick in 0..3000 {
        let Some(frames) = p.tick() else { break };
        let seconds = frames as f64 / p.rate();
        let now = p.voices();
        before.resize_with(now.len().max(before.len()), || None);
        for (n, (v, old)) in now.iter().zip(&before).enumerate() {
            let (Some(v), Some((old, seconds))) = (v, old) else { continue };
            if v.start || v.path != old.path {
                continue;
            }
            let ((at, turn), (from, _)) = (along(v), along(old));
            let (moved, by) = (at - from, old.hz * seconds);
            let wrong = if v.path.around == Loop::Not { moved - by } else { (moved - by + turn / 2.0).rem_euclid(turn) - turn / 2.0 };
            // Whoever is at the end stays there. The cards begin a frame or two late.
            let over = v.path.around == Loop::Not && from + by >= v.path.end as f64 - 4.0;
            assert!(over || wrong.abs() < 4.0 + by * 0.02, "tick {tick}, voice {n}: {wrong:.1} points beside, {old:?} and then {v:?}");
            looked += 1;
        }
        before = now.iter().map(|v| Some((v.clone()?, seconds))).collect();
    }
    looked
}
