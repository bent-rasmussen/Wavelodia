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
