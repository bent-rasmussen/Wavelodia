use super::{Replayer, Song};

/// Damaged files must load with an error or play without a panic.
#[test]
fn damaged_songs_never_panic() {
    let mut seed = 1u32;
    let mut random = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as usize
    };
    let mut played = 0;
    for good in [&include_bytes!("../../../testdata/torture1.fc")[..], include_bytes!("../../../testdata/torture1.smod")] {
        for round in 0..1500 {
            let mut b = good.to_vec();
            for _ in 0..1 + random() % 40 {
                let at = 4 + random() % (if round % 2 == 0 { 0x600 } else { b.len() - 4 });
                b[at] = random() as u8;
            }
            if round % 5 == 0 {
                b.truncate(random() % good.len());
            }
            if let Ok(song) = Song::load(&b) {
                let mut p = Replayer::new(&song);
                for _ in 0..1000 {
                    p.tick();
                }
                played += 1;
            }
        }
    }
    assert!(played > 500, "only {played} damaged songs still loaded");
}
