use super::{Kind, Replayer, Song, atari};
use crate::chips::amiga::Replay;

/// Damaged files must load with an error or play without a panic, and never stand still.
#[test]
fn damaged_songs_never_panic() {
    let mut seed = 1u32;
    let mut random = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as usize
    };
    let goods = [&include_bytes!("../../../testdata/torture1.tfx")[..], include_bytes!("../../../testdata/torture2.tfx"), include_bytes!("../../../testdata/torture4.tfx"), include_bytes!("../../../testdata/torture7.tfx"), include_bytes!("../../../testdata/torture9.tfx")];
    let mut played = [0; 4];
    for good in goods {
        // The song comes first in the file, then its sounds.
        let song_end = 18 + u32::from_be_bytes([good[10], good[11], good[12], good[13]]) as usize;
        for round in 0..250 {
            let mut b = good.to_vec();
            for _ in 0..1 + random() % 40 {
                let at = if round % 2 == 0 { 18 + 0x100 + random() % (song_end - 18 - 0x100) } else { 4 + random() % (b.len() - 4) };
                b[at] = random() as u8;
            }
            if round % 5 == 0 {
                b.truncate(random() % good.len());
            }
            if let Ok(song) = Song::load(&b, None) {
                played[match song.kind { Kind::Old => 0, Kind::Pro => 1, Kind::Seven => 2, Kind::Atari => 3 }] += 1;
                if song.kind == Kind::Atari {
                    let mut p = atari::Replayer::new(&song, 0);
                    p.chip.mute = round % 4 != 0;
                    (0..600).try_for_each(|_| p.tick().map(|_| ()));
                    continue;
                }
                let mut p = Replayer::new(&song, 0);
                p.mute(round % 4 != 0);
                (0..600).try_for_each(|_| p.tick().map(|_| ()));
            }
        }
    }
    assert!(played.iter().all(|&n| n > 60), "only {played:?} damaged songs still loaded");
}

/// Two songs by Erno have no end to their only tune, and were refused for it.
#[test]
fn a_tune_without_an_end_still_plays() {
    let good = include_bytes!("../../../testdata/demo.tfx");
    let tunes = Song::load(good, None).unwrap().tunes.len();
    let mut b = good.to_vec();
    // The ends of the tunes, after the header of the one file that holds both.
    b[18 + 0x140..18 + 0x142].copy_from_slice(&0x1ffu16.to_be_bytes());
    let song = Song::load(&b, None).unwrap();
    assert_eq!(song.tunes.len(), tunes);
    let mut p = Replayer::new(&song, 0);
    p.mute(true);
    assert!((0..600).all(|_| p.tick().is_some()));
}

/// A song with the older player's marks, these tracks at its only step, and nothing to hear.
fn bare(patterns: &[&[u32]]) -> Replayer {
    let mut d = vec![0u8; 0x1000];
    let mut put = |at: usize, bytes: &[u8]| d[at..at + bytes.len()].copy_from_slice(bytes);
    put(0, b"TFMX-SONG ");
    put(16, b"(Empty)         ");
    (1..32).for_each(|t| put(0x100 + 2 * t, &[1, 0xff]));
    (0..8).for_each(|t| put(0x800 + 2 * t, &[if t < patterns.len() { t as u8 } else { 0xff }, 0]));
    // One sound that does nothing.
    put(0x600, &0xe00u32.to_be_bytes());
    put(0xe00, &[7, 0, 0, 0]);
    for (t, p) in patterns.iter().enumerate() {
        put(0x400 + 4 * t, &(0x900 + 0x40 * t as u32).to_be_bytes());
        p.iter().enumerate().for_each(|(i, c)| put(0x900 + 0x40 * t + 4 * i, &c.to_be_bytes()));
    }
    Replayer::new(&Song::load(&d, Some(&[0; 64])).unwrap(), 0)
}

/// Seconds until it has been heard once.
fn once(mut p: Replayer) -> u64 {
    p.mute(true);
    let mut clocks = 0;
    while p.loops() == 0 && clocks < 3_546_895 * 1000 {
        clocks += p.tick().expect("it goes on");
    }
    clocks / 3_546_895
}

/// In some tunes each track goes round by itself, and they would not meet for hours.
#[test]
fn tracks_that_go_round_apart_come_to_an_end() {
    let wait = |rows: u32| 0xf300_0000 | rows << 16;
    const AGAIN: u32 = 0xf100_0000;
    let apart = once(bare(&[&[wait(250), AGAIN], &[wait(240), AGAIN], &[wait(238), wait(200), AGAIN]]));
    assert!((120..135).contains(&apart), "{apart} s");
    // The same, but the last one goes on to the next step after four and a half minutes.
    let long = once(bare(&[&[wait(250), AGAIN], &[wait(240), AGAIN], &[wait(250), 0xf132_0000, 0xf000_0000]]));
    assert!((200..400).contains(&long), "{long} s");
    // And when they are the same length, they have come round at once.
    let together = once(bare(&[&[wait(100), AGAIN], &[wait(50), wait(49), AGAIN]]));
    assert!(together < 10, "{together} s");
}
