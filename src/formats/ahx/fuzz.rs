use super::{Replayer, Song};

/// Damaged files must load with an error or play without a panic.
#[test]
fn damaged_songs_never_panic() {
    let good = include_bytes!("../../../testdata/torture1.ahx");
    let mut seed = 1u32;
    let mut random = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as usize
    };
    let mut played = 0;
    for round in 0..3000 {
        let mut b = good.to_vec();
        for _ in 0..1 + random() % 30 {
            let at = 4 + random() % (b.len() - 4);
            b[at] = random() as u8;
        }
        if round % 4 == 0 {
            b.truncate(random() % good.len());
        }
        if let Ok(song) = Song::load(&b) {
            let mut p = Replayer::new(&song, random() % 3);
            (0..1500).for_each(|_| { p.tick(); });
            played += 1;
        }
    }
    assert!(played > 500, "only {played} damaged songs still loaded");
}
