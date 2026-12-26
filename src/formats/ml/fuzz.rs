use super::{Replayer, Song};

/// Damaged files must load with an error or play without a panic.
fn damage(good: &[u8], mut seed: u32) -> usize {
    let mut random = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as usize
    };
    let mut played = 0;
    for round in 0..600 {
        let mut b = good.to_vec();
        for _ in 0..1 + random() % 40 {
            let at = 8 + random() % (b.len() - 8);
            b[at] = random() as u8;
        }
        if round % 5 == 0 {
            b.truncate(random() % good.len());
        }
        let Ok(song) = Song::load(&b) else { continue };
        for tune in 0..song.tunes.len().min(3) {
            let mut p = Replayer::new(&song, tune);
            for _ in 0..600 {
                for v in p.tick() {
                    assert!((106..=3591).contains(&v.period) && v.volume <= 64, "period {} volume {}", v.period, v.volume);
                }
                assert!(p.tick_clocks() > 0);
            }
        }
        played += 1;
    }
    played
}

#[test]
fn damaged_songs_never_panic() {
    let played = damage(include_bytes!("../../../testdata/torture1.ml"), 1) + damage(include_bytes!("../../../testdata/torture2.ml"), 2) + damage(include_bytes!("../../../testdata/torture8.ml"), 3);
    assert!(played > 300, "only {played} damaged songs still loaded");
}
