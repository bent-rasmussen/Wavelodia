use super::{Replayer, Song};
use crate::formats::tracker::{Bank, Tracker, fuzz};
use std::sync::Arc;

fn open(b: &[u8]) -> Option<(Box<dyn Tracker>, Arc<dyn Bank>)> {
    let song = Arc::new(Song::load(b).ok()?);
    Some((Box::new(Replayer::new(song.clone())), song))
}

/// Where the patterns end.
fn head(good: &[u8]) -> usize {
    let mut at = 336;
    for _ in 0..good[70] {
        at += 9 + usize::from(u16::from_le_bytes([good[at + 7], good[at + 8]]));
    }
    at
}

#[test]
fn damaged_modules_never_panic() {
    let goods = [&include_bytes!("../../../testdata/torture1.xm")[..], include_bytes!("../../../testdata/torture2.xm"), include_bytes!("../../../testdata/torture3.xm"), include_bytes!("../../../testdata/torture4.xm"), include_bytes!("../../../testdata/demo.xm")];
    let played = fuzz::damage(&goods.map(|good| (good, head(good) + 600)), 17, open);
    assert!(played > 400, "only {played} damaged modules still loaded");
    let good = include_bytes!("../../../testdata/eight.mod");
    let played = fuzz::damage(&[(good, 1084)], 0, open);
    assert!(played > 100, "only {played} damaged modules for the Amiga still loaded");
}

#[test]
fn silence_changes_nothing() {
    for good in [&include_bytes!("../../../testdata/demo.xm")[..], include_bytes!("../../../testdata/torture1.xm"), include_bytes!("../../../testdata/torture2.xm"), include_bytes!("../../../testdata/torture3.xm"), include_bytes!("../../../testdata/eight.mod")] {
        fuzz::silence(good, open);
    }
}

/// Speed 0 stops a song. Its last notes sound on, but not for ever.
#[test]
fn a_song_that_stops_comes_to_an_end() {
    let mut b = include_bytes!("../../../testdata/demo.xm").to_vec();
    let at = b.windows(5).position(|w| w[0] & 0x98 == 0x98 && w[0] & 0x87 != 0).unwrap();
    let song = Song::load(&b).unwrap();
    assert!(song.speed > 0 && at > 336);
    // Every pattern begins with a note of the bass: one with a command instead.
    let mut p = Vec::new();
    for _ in 0..song.channels * 64 {
        p.extend_from_slice(&[0x80]);
    }
    p[0] = 0x98;
    p.splice(1..1, [15, 0]);
    let first = 336;
    let old = 9 + usize::from(u16::from_le_bytes([b[first + 7], b[first + 8]]));
    let mut new = b[first..first + 7].to_vec();
    new.extend_from_slice(&(p.len() as u16).to_le_bytes());
    new.extend_from_slice(&p);
    b.splice(first..first + old, new);
    let mut r = Replayer::new(Arc::new(Song::load(&b).unwrap()));
    let ticks = (0..5000).take_while(|_| r.tick().is_some()).count();
    assert!((1..700).contains(&ticks), "{ticks}");
    assert_eq!(r.loops(), 1);
}
