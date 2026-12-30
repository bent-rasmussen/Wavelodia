use super::{Replayer, Song};
use crate::chips::amiga::Replay;
use std::sync::Arc;

const PATTERNS: usize = super::SIGNATURE + 4;

/// Reads all notes, and beyond the end of everything.
fn look_through(song: &Song) {
    for (position, row) in (0..=song.positions()).flat_map(|p| (0..=super::ROWS).map(move |r| (p, r))) {
        for voice in 0..5 {
            std::hint::black_box(song.cell(position, row, voice));
        }
    }
}

/// Damaged modules must load with an error or play without a panic, and never stand still.
#[test]
fn damaged_modules_never_panic() {
    let mut seed = 7u32;
    let mut random = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as usize
    };
    // With this sign it is from a PC, and has other limits.
    let mut pc = include_bytes!("../../../testdata/torture1.mod").to_vec();
    pc[super::SIGNATURE..PATTERNS].copy_from_slice(b"4CHN");
    let goods = [&include_bytes!("../../../testdata/torture1.mod")[..], &pc, include_bytes!("../../../testdata/torture2.mod"), include_bytes!("../../../testdata/torture4.mod"), include_bytes!("../../../testdata/demo.mod")];
    let mut played = 0;
    for good in goods {
        for round in 0..200 {
            let mut b = good.to_vec();
            for _ in 0..1 + random() % 60 {
                // The head with the samples and the order, or anywhere.
                let at = if round % 2 == 0 { 20 + random() % (super::SIGNATURE - 20) } else { PATTERNS + random() % (b.len() - PATTERNS) };
                b[at] = random() as u8;
            }
            if round % 5 == 0 {
                b.truncate(random() % good.len());
            }
            if let Ok(song) = Song::load(&b, None) {
                look_through(&song);
                let mut p = Replayer::new(Arc::new(song));
                p.mute(round % 4 != 0);
                for _ in 0..600 {
                    assert!(p.tick().is_none_or(|clocks| clocks > 0));
                }
                played += 1;
            }
        }
    }
    assert!(played > 500, "only {played} damaged modules still loaded");
}

/// A module with these commands on the rows of its first pattern, one voice after another, and one short sound.
fn with(rows: &[[(u16, u8, u16); 4]]) -> Replayer {
    let mut b = vec![0u8; PATTERNS + 1024 + 64];
    // 32 words, full volume, all of it repeated.
    b[42..50].copy_from_slice(&[0, 32, 0, 64, 0, 0, 0, 32]);
    b[950] = 1;
    b[super::SIGNATURE..PATTERNS].copy_from_slice(b"M.K.");
    for (r, row) in rows.iter().enumerate() {
        for (v, &(note, sample, command)) in row.iter().enumerate() {
            b[PATTERNS + 16 * r + 4 * v..][..4].copy_from_slice(&[(note >> 8) as u8, note as u8, sample << 4 | (command >> 8) as u8, command as u8]);
        }
    }
    b[PATTERNS + 1024..].iter_mut().enumerate().for_each(|(i, s)| *s = (i as u8).wrapping_mul(8));
    Replayer::new(Arc::new(Song::load(&b, None).unwrap()))
}

const NONE: (u16, u8, u16) = (0, 0, 0);

/// Seconds until it has been heard once.
fn once(mut p: Replayer) -> f64 {
    p.mute(true);
    let mut clocks = 0;
    while p.loops() == 0 && clocks < 3_546_895 * 1000 {
        clocks += p.tick().expect("it goes on");
    }
    clocks as f64 / 3_546_895.0
}

#[test]
fn songs_come_to_an_end() {
    let plain = once(with(&[[(428, 1, 0), NONE, NONE, NONE]]));
    assert!((plain - 64.0 * 6.0 / 50.0).abs() < 0.05, "{plain} s");
    // Rows 0 to 3 three times more, and the same with a jump back into the middle.
    let mut rows = [[NONE; 4]; 64];
    rows[3][1] = (0, 0, 0xe63);
    let again = once(with(&rows));
    assert!((again - (64.0 + 12.0) * 6.0 / 50.0).abs() < 0.05, "{again} s");
    rows[63][0] = (0, 0, 0xd10);
    let broken = once(with(&rows));
    assert!((broken - (64.0 + 12.0) * 6.0 / 50.0).abs() < 0.05, "{broken} s");
    // Two loops that keep each other going never leave the first rows.
    let mut rows = [[NONE; 4]; 64];
    (rows[2][0], rows[3][1]) = ((0, 0, 0xe61), (0, 0, 0xe61));
    let forever = once(with(&rows));
    assert!(forever < 60.0, "{forever} s");
}

/// A command of the first voice that moves on must not change which notes the others get.
#[test]
fn all_voices_of_a_row_are_read_before_it_moves_on() {
    let mut rows = [[NONE; 4]; 64];
    rows[0] = [(428, 1, 0xb00), (404, 1, 0), (381, 1, 0xd05), (360, 1, 0)];
    let mut p = with(&rows);
    p.tick();
    assert_eq!(p.voices().iter().map(|v| v.period).collect::<Vec<_>>(), [428, 404, 381, 360]);
}

/// The same for songs from StarTrekker, with damage to either file.
#[test]
fn damaged_sounds_of_its_own_never_panic() {
    let (song, sounds) = (include_bytes!("../../../testdata/star.mod"), include_bytes!("../../../testdata/star.mod.nt"));
    let mut seed = 9u32;
    let mut random = |below: usize| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as usize % below
    };
    let mut played = 0;
    for round in 0..150 {
        let (mut b, mut s) = (song.to_vec(), sounds.to_vec());
        for _ in 0..1 + random(40) {
            // The sign stays, so that they still belong together.
            let at = random(b.len());
            b[at] = if (super::SIGNATURE..PATTERNS).contains(&at) { b[at] } else { random(256) as u8 };
            let at = 16 + random(s.len() - 16);
            s[at] = random(256) as u8;
        }
        if round % 5 == 0 {
            s.truncate(random(sounds.len()));
        }
        let Ok(song) = Song::load(&b, Some(&s)) else { continue };
        look_through(&song);
        let mut p = super::replay(Arc::new(song));
        p.mute(round % 3 != 0);
        for _ in 0..600 {
            assert!(p.tick().is_some_and(|clocks| clocks > 0));
            p.voices();
        }
        played += 1;
    }
    assert!(played > 60, "only {played} damaged modules still loaded");
}

/// Without its second file a song is played as far as it goes; with it, all four voices sound.
#[test]
fn the_second_file_is_heard() {
    let song = include_bytes!("../../../testdata/star.mod");
    let heard = |sounds: Option<&[u8]>| {
        let song = Arc::new(Song::load(song, sounds).unwrap());
        let mut p = super::replay(song.clone());
        for _ in 0..3 {
            p.tick();
        }
        (song.made(), p.levels().iter().filter(|l| l.iter().any(|(_, v)| *v != 0.0)).count())
    };
    assert_eq!(heard(None), (0, 0));
    assert_eq!(heard(Some(include_bytes!("../../../testdata/star.mod.nt"))), (10, 4));
    assert_eq!(heard(Some(b"something else")), (0, 0));
}
