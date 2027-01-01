use super::{Replayer, Song};
use crate::formats::tracker::{Bank, Tracker, fuzz};
use std::sync::Arc;

const DEMO: &[u8] = include_bytes!("../../../testdata/demo.s3m");
const SYNTH: &[u8] = include_bytes!("../../../testdata/fm.s3m");
const TORTURE: [&[u8]; 4] = [include_bytes!("../../../testdata/torture1.s3m"), include_bytes!("../../../testdata/torture2.s3m"), include_bytes!("../../../testdata/torture3.s3m"), include_bytes!("../../../testdata/torture4.s3m")];

fn exact(b: &[u8]) -> Option<(Box<dyn Tracker>, Arc<dyn Bank>)> {
    let song = Arc::new(Song::load(b).ok()?);
    Some((Box::new(Replayer::new(song.clone())), song))
}

fn free(b: &[u8]) -> Option<(Box<dyn Tracker>, Arc<dyn Bank>)> {
    let song = Arc::new(Song::load(b).ok()?);
    Some((Box::new(Replayer::free(song.clone())), song))
}

/// All in front of the samples: where the first of them is.
fn head(good: &[u8]) -> usize {
    let word = |i: usize| usize::from(u16::from_le_bytes([good[i], good[i + 1]]));
    let (orders, count) = (word(32), word(34));
    (0..count).map(|i| word(96 + orders + 2 * i) * 16).filter(|&at| good[at] == 1 && word(at + 14) > 0).map(|at| word(at + 14) * 16).min().unwrap_or(good.len() - 1)
}

#[test]
fn damaged_modules_never_panic() {
    let goods: Vec<_> = TORTURE.into_iter().chain([DEMO, SYNTH]).map(|good| (good, head(good))).collect();
    for open in [exact, free] {
        let played = fuzz::damage(&goods, 0, open);
        assert!(played > 400, "only {played} damaged modules still loaded");
    }
}

#[test]
fn every_leap_is_told() {
    for good in TORTURE.into_iter().chain([DEMO]) {
        // Not as Original: when the card ran out of voices, two channels told one voice how fast to go.
        assert!(fuzz::leaps(good, free) > 100);
    }
}

#[test]
fn silence_changes_nothing() {
    for good in TORTURE.into_iter().chain([DEMO, SYNTH]) {
        fuzz::silence(good, exact);
        fuzz::silence(good, free);
    }
}

/// A song in which two columns play the same channel. In Scream Tracker one takes the note of the other, but what
/// other trackers wrote was meant to be heard.
#[test]
fn others_get_all_their_channels() {
    let mut b = DEMO.to_vec();
    b[64] = 0;
    b[65] = 0;
    b[41] = 0x32;
    let song = Arc::new(Song::load(&b).unwrap());
    assert!(song.others && song.apart[0] != song.apart[1] && song.columns[0] == song.columns[1]);
    let most = |mut r: Replayer| (0..500).map(|_| {
        r.mute(true);
        r.tick();
        let mut on: Vec<_> = r.voices().iter().flatten().filter(|v| !v.stop).map(|v| v.channel).collect();
        on.sort();
        on.dedup();
        on.len()
    }).max().unwrap();
    assert!(most(Replayer::free(song.clone())) > most(Replayer::new(song.clone())));
}

/// Begins with one tick in which nothing but `command` happens, on the first voice of a song from another tracker.
fn told(commands: &[(u8, u8)], free: bool) -> Vec<(f32, [f32; 2])> {
    let mut b = DEMO.to_vec();
    let word = |b: &[u8], i: usize| usize::from(u16::from_le_bytes([b[i], b[i + 1]]));
    let first = word(&b, 96 + word(&b, 32) + 2 * word(&b, 34) + 2 * usize::from(b[96])) * 16;
    let mut p = vec![0, 0];
    for (i, (letter, value)) in commands.iter().enumerate() {
        if i == 0 {
            p.extend([32 | 128, 0x40, 5, letter - 64, *value, 0]);
        } else {
            p.extend([128, letter - 64, *value, 0]);
        }
    }
    p.resize(80, 0);
    (p[0], p[1]) = (80, 0);
    // The pattern goes to the end of the file.
    b.resize(b.len().next_multiple_of(16), 0);
    let at = (b.len() / 16) as u16;
    let list = 96 + word(&b, 32) + 2 * word(&b, 34) + 2 * usize::from(b[96]);
    b[list..list + 2].copy_from_slice(&at.to_le_bytes());
    b.extend(&p);
    assert!(first > 0);
    let song = Arc::new(Song::load(&b).unwrap());
    let speed = usize::from(song.speed);
    let mut r = if free { Replayer::free(song) } else { Replayer::new(song) };
    r.mute(true);
    (0..commands.len()).filter_map(|_| {
        (0..speed).for_each(|_| { r.tick(); });
        r.voices().iter().flatten().find(|v| !v.stop).map(|v| (v.volume, v.sides))
    }).collect()
}

/// Scream Tracker 3 did not know them, but people wrote them for other players.
#[test]
fn places_and_volumes_of_other_trackers_are_heard() {
    let commands = [(b'X', 0), (b'X', 128), (b'M', 32), (b'M', 16)];
    let new = told(&commands, true);
    assert_eq!(new.len(), 4);
    assert!(new[0].1[0] > 0.9 && new[0].1[1] < 0.01, "{new:?}");
    assert!(new[1].1[1] > 0.9 && new[1].1[0] < 0.01, "{new:?}");
    assert!((new[2].0 / new[1].0 - 0.5).abs() < 0.01 && (new[3].0 / new[1].0 - 0.25).abs() < 0.01, "{new:?}");
    let old = told(&commands, false);
    assert!(old.iter().all(|v| v.0 == old[0].0), "{old:?}");
}
