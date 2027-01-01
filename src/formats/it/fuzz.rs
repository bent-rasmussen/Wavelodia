use super::{Replayer, Song};
use crate::formats::tracker::{Bank, Tracker, fuzz};
use std::sync::Arc;

fn open(b: &[u8]) -> Option<(Box<dyn Tracker>, Arc<dyn Bank>)> {
    let song = Arc::new(Song::load(b).ok()?);
    Some((Box::new(Replayer::new(song.clone())), song))
}

#[test]
fn damaged_modules_never_panic() {
    let goods = [&include_bytes!("../../../testdata/torture1.it")[..], include_bytes!("../../../testdata/torture2.it"), include_bytes!("../../../testdata/torture3.it"), include_bytes!("../../../testdata/torture4.it"), include_bytes!("../../../testdata/torture5.it"), include_bytes!("../../../testdata/demo.it"), include_bytes!("../../../testdata/outside.it"), include_bytes!("../../../testdata/stereo.it")];
    let goods = goods.map(|good| (good, u32::from_le_bytes(good[192 + usize::from(good[32])..][..4].try_into().unwrap()) as usize));
    let played = fuzz::damage(&goods, 4, open);
    assert!(played > 800, "only {played} damaged modules still loaded");
}

#[test]
fn silence_changes_nothing() {
    for good in [&include_bytes!("../../../testdata/demo.it")[..], include_bytes!("../../../testdata/torture1.it"), include_bytes!("../../../testdata/torture3.it"), include_bytes!("../../../testdata/torture5.it")] {
        fuzz::silence(good, open);
    }
}

#[test]
fn every_leap_is_told() {
    for good in [&include_bytes!("../../../testdata/torture1.it")[..], include_bytes!("../../../testdata/torture2.it"), include_bytes!("../../../testdata/torture3.it"), include_bytes!("../../../testdata/torture4.it"), include_bytes!("../../../testdata/torture5.it"), include_bytes!("../../../testdata/demo.it")] {
        assert!(fuzz::leaps(good, open) > 100);
    }
}

/// An instrument without a note, and O beside it: the sound goes on from there.
#[test]
fn an_offset_needs_no_note() {
    let mut song = Song::load(include_bytes!("../../../testdata/demo.it")).unwrap();
    let long = song.samples.iter().position(|s| s.length > 4000).unwrap() as u8 + 1;
    let pattern = usize::from(song.orders[0]);
    song.instruments.iter_mut().for_each(|i| i.notes = [(60, long); 120]);
    // In the first row a note with an instrument, in the fourth an instrument and O02.
    let packed = [&[0x81, 3, 60, 1, 0, 0, 0, 0x81, 10, 1, 15, 2][..], &[0; 61]].concat();
    song.patterns[pattern] = super::load::Pattern { rows: 64, packed };
    let mut p = Replayer::new(Arc::new(song));
    p.mute(true);
    let mut begun = Vec::new();
    for _ in 0..60 {
        p.tick();
        begun.extend(p.voices().iter().flatten().filter(|v| v.start).map(|v| v.at));
    }
    assert_eq!(begun, [0.0, 512.0]);
}

/// A shape that Impulse Tracker has not: it is played as a sine, not left out.
#[test]
fn an_unknown_shape_of_vibrato_is_a_sine() {
    let heard = |shape: u8| {
        let mut song = Song::load(include_bytes!("../../../testdata/demo.it")).unwrap();
        song.samples.iter_mut().for_each(|s| s.vibrato = [40, 60, 200, shape]);
        let mut p = Replayer::new(Arc::new(song));
        p.mute(true);
        (0..300).flat_map(|_| { p.tick(); p.voices().iter().flatten().map(|v| v.hz).collect::<Vec<_>>() }).collect::<Vec<_>>()
    };
    assert!(heard(21) == heard(0) && heard(21) != heard(1));
}

/// Notes for a synthesizer outside are not heard, but must not change what the others get by chance.
#[test]
fn notes_for_outside_leave_the_lots_of_the_others_alone() {
    let places = |outside: Option<usize>| {
        let mut song = Song::load(include_bytes!("../../../testdata/demo.it")).unwrap();
        for (n, i) in song.instruments.iter_mut().enumerate() {
            (i.random_pan, i.nna) = (64, 0);
            if Some(n) == outside {
                i.midi_channel = 1;
            }
        }
        let mut p = Replayer::new(Arc::new(song));
        p.mute(true);
        let mut all = Vec::new();
        for tick in 0..600 {
            p.tick();
            all.extend(p.voices().iter().flatten().filter(|v| v.start).map(|v| (tick, v.channel, v.sides)));
        }
        all
    };
    let (all, mut shorter) = (places(None), 0);
    for n in 0..3 {
        let some = places(Some(n));
        assert!(!some.is_empty() && some.iter().all(|v| all.contains(v)), "{n}");
        shorter += usize::from(some.len() < all.len());
    }
    assert!(shorter > 0);
}

/// A list of patterns that begins with its end once made it look for the first one for ever.
#[test]
fn a_song_without_a_beginning_is_refused() {
    let mut b = include_bytes!("../../../testdata/demo.it").to_vec();
    for first in [200, 247, 255] {
        b[192] = first;
        assert!(Song::load(&b).is_err());
    }
    // This one only means to skip a line.
    b[192..195].copy_from_slice(&[254, 254, 0]);
    let mut p = Replayer::new(Arc::new(Song::load(&b).unwrap()));
    assert!(p.tick().is_some());
}
