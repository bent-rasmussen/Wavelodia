//! Songs with four voices from trackers on a PC. FastTracker, Scream Tracker 3, TakeTracker, ModPlug Tracker and others wrote modules
//! with the sign of ProTracker, and nothing in them says so. But they had more than its three octaves.
//!
//! What is done here is what those programs have in common, and not what one of them does.
use super::load::word;
use std::sync::LazyLock;

/// The periods of ProTracker's own notes, however a sample is tuned. They say nothing about the program.
const ITS_OWN: std::ops::RangeInclusive<u16> = 108..=907;
/// From here on up there is a half tone at nearly every whole number, so that any number looks like one.
const CLOSE: u16 = 56;
/// How far a low note may lie from the right one, in cents. Some programs work theirs out from fewer digits.
const OFF: f64 = 5.0;

/// The period of C-1, and quarters of it that count: these programs measured no coarser.
const C1: f64 = 856.0;
pub(super) const PARTS: i16 = 4;

/// Half tones from C-1 to the first note of the table, which is the lowest that a module has room for, and how many follow.
const FIRST: i32 = -27;
pub(super) const NOTES: usize = 99;

/// Whether somebody has written notes in these patterns that ProTracker did not have. A single one is enough if it is a true half
/// tone: chance hits those seldom, and ProTracker could not write it. If the others outside are none, the pattern is rubbish.
pub(super) fn made(patterns: &[&[u8]]) -> bool {
    let (mut right, mut wrong) = (0, 0);
    for c in patterns.iter().flat_map(|p| p.chunks_exact(4)) {
        // No program had so many samples.
        wrong += usize::from(c[0] >= 0x20);
        let period = word(c, 0) & 0xfff;
        if period < CLOSE || ITS_OWN.contains(&period) {
            continue;
        }
        let (period, up) = (f64::from(period), 12.0 * (C1 / f64::from(period)).log2());
        let note = C1 / (up.round() / 12.0).exp2();
        // Rounded up by some and down by others.
        let half_tone = (period - note).abs() < 1.0 || period > C1 && 100.0 * (up - up.round()).abs() <= OFF;
        if half_tone { right += 1 } else { wrong += 1 }
    }
    right > 0 && right >= 3 * wrong
}

/// The periods of all notes in quarters of a clock, a row for each way to tune a sample.
pub(super) static PERIODS: LazyLock<Vec<i16>> = LazyLock::new(|| {
    let row = |tuned: i32| (0..NOTES as i32).map(move |n| {
        let up = f64::from(FIRST + n) + f64::from(if tuned < 8 { tuned } else { tuned - 16 }) / 8.0;
        (f64::from(PARTS) * C1 / (up / 12.0).exp2()).round() as i16
    });
    (0..16).flat_map(row).collect()
});

/// The highest and the lowest note there is.
pub(super) fn ends() -> [i16; 2] {
    [PERIODS[NOTES - 1], PERIODS[0]]
}

/// Which note of a row lies nearest to a period.
pub(super) fn nearest(row: &[i16], period: i16) -> usize {
    let below = row.partition_point(|p| *p > period);
    match below.checked_sub(1) {
        Some(above) if below == row.len() || i32::from(row[above]) - i32::from(period) < i32::from(period) - i32::from(row[below]) => above,
        _ => below,
    }
}

#[cfg(test)]
mod tests {
    use super::super::{SIGNATURE, Song, Tracker, replay};
    use crate::chips::amiga::Voice;
    use crate::score::Note;
    use std::sync::Arc;

    /// Period, sample and command of the first voice in the rows of a song. It has one sample of 1024 points, looped as told in words.
    fn song(sign: &[u8; 4], rows: &[(u16, u8, u16)], [from, around]: [u16; 2]) -> Song {
        let mut b = vec![0u8; SIGNATURE + 4 + 1024];
        for (i, w) in [512, 64, from, around].into_iter().enumerate() {
            b[42 + 2 * i..][..2].copy_from_slice(&w.to_be_bytes());
        }
        b[950] = 1;
        b[SIGNATURE..][..4].copy_from_slice(sign);
        for (r, &(period, sample, command)) in rows.iter().enumerate() {
            let [first, second] = [period | u16::from(sample & 0x10) << 8, u16::from(sample & 15) << 12 | command].map(u16::to_be_bytes);
            b[SIGNATURE + 4 + 16 * r..][..4].copy_from_slice(&[first, second].concat());
        }
        b.extend((0..1024).map(|i| i as u8));
        Song::load(&b, None).unwrap()
    }

    fn made(sign: &[u8; 4], periods: &[u16]) -> Tracker {
        song(sign, &periods.iter().map(|p| (*p, 1, 0)).collect::<Vec<_>>(), [0, 1]).made_with
    }

    /// The first voice at the end of each tick, six for each row.
    fn heard(sign: &[u8; 4], rows: &[(u16, u8, u16)], around: [u16; 2]) -> Vec<Voice> {
        let mut p = replay(Arc::new(song(sign, rows, around)));
        p.mute(true);
        (0..6 * rows.len()).map(|_| {
            p.tick().unwrap();
            p.voices().swap_remove(0)
        }).collect()
    }

    /// Half tones above C-1.
    fn up(v: &Voice) -> f64 {
        12.0 * (856.0 / (f64::from(v.period) + f64::from(v.quarters) / 4.0)).log2()
    }

    #[test]
    fn notes_that_protracker_had_not_tell_of_a_pc() {
        let of = |periods: &[u16]| made(b"M.K.", periods);
        // C-1, B-3, and notes that are tuned down and up as far as it goes.
        assert_eq!(of(&[856, 113, 907, 108, 427]), Tracker::ProTracker);
        // C-4, C-6, C-0 and E-0, which some round and others work out from fewer digits.
        for p in [107, 75, 76, 63, 64, 1712, 1356, 1359] {
            assert_eq!(of(&[428, 428, 428, p]), Tracker::Other, "{p}");
        }
        assert_eq!(made(b"M!K!", &[107]), Tracker::Other);
        // Beside the half tones, rubbish, and rubbish that has hit one by chance.
        for p in [&[1u16, 20][..], &[2016], &[2816; 12], &[110], &[107, 2816, 2817, 3000], &[1, 2048, 2304, 1280, 1792, 1024]] {
            assert_eq!(of(p), Tracker::ProTracker, "{p:?}");
        }
        // The others have signs of their own, and StarTrekker plays any pitch.
        assert_eq!([b"N.T.", b"FLT4", b"4CHN"].map(|sign| made(sign, &[107, 95])), [Tracker::NoiseTracker, Tracker::StarTrekker, Tracker::Other]);
    }

    /// The byte behind the number of positions. ProTracker writes 127 there and begins at the first one.
    #[test]
    fn a_song_begins_again_where_it_is_told_to() {
        let after = |sign: &[u8; 4], note: u16, from: u8| {
            let mut b = vec![0u8; SIGNATURE + 4 + 1024];
            (b[950], b[951]) = (3, from);
            b[SIGNATURE..][..4].copy_from_slice(sign);
            b[SIGNATURE + 4..][..2].copy_from_slice(&note.to_be_bytes());
            let mut p = replay(Arc::new(Song::load(&b, None).unwrap()));
            (0..3 * 64 * 6 + 3).for_each(|_| { p.tick().unwrap(); });
            p.place().position
        };
        assert_eq!(after(b"M.K.", 107, 2), 2);
        assert_eq!([(107, 0), (107, 3), (107, 127), (428, 2)].map(|(note, from)| after(b"M.K.", note, from)), [0; 4]);
    }

    /// What no position plays may be anything.
    #[test]
    fn only_what_is_played_counts() {
        let mut b = vec![0u8; SIGNATURE + 4 + 2 * 1024];
        (b[950], b[953]) = (1, 1);
        b[SIGNATURE..][..4].copy_from_slice(b"M.K.");
        b[SIGNATURE + 4 + 1024 + 1] = 107;
        assert_eq!(Song::load(&b, None).unwrap().made_with, Tracker::ProTracker);
        b[950] = 2;
        assert_eq!(Song::load(&b, None).unwrap().made_with, Tracker::Other);
    }

    /// All of eight octaves, and every way to tune a sample. ProTracker turned what is above B-3 into a deep rumble.
    #[test]
    fn every_note_has_its_pitch() {
        let written: Vec<(i32, u16)> = (-24..60).map(|n| (n, (856.0 / (f64::from(n) / 12.0).exp2()).round() as u16)).collect();
        for tuned in 0..16u16 {
            // A tone portamento that is there at once has to come to the same.
            for (row, tail) in [(0xe50 | tuned, 0), (0x3ff, 5)] {
                let rows: Vec<_> = [(428, 1, 0xe50 | tuned), (107, 0, 0xe50 | tuned)].into_iter().chain(written.iter().rev().take(62).map(|w| (w.1, 0, row))).collect();
                let all = heard(b"M.K.", &rows, [0, 512]);
                for (r, (n, period)) in written.iter().rev().take(62).enumerate() {
                    let right = f64::from(*n) + f64::from((tuned as i32 + 8) % 16 - 8) / 8.0;
                    let off = 100.0 * (up(&all[6 * (r + 2) + tail]) - right);
                    // At the top, a quarter of a clock is 15 cents.
                    let most = 1200.0 * (1.0 + 0.13 / f64::from(*period)).log2() + 0.1;
                    assert!(off.abs() < most, "period {period}, tuned {tuned}, command {row:x}: {off:.1} cents off");
                }
            }
        }
        // It has the name that belongs to it, and shows it.
        let s = song(b"M.K.", &[(107, 1, 0), (28, 1, 0), (1712, 1, 0), (1814, 1, 0)], [0, 1]);
        assert_eq!([0, 1, 2, 3].map(|r| s.cell(0, r, 0).note), [Note::Key(48), Note::Key(71), Note::Key(0), Note::Unknown]);
        // And so does its command, which begins further in only with a note.
        let does = |sign| [1, 2].map(|r| song(sign, &[(428, 1, 0), (428, 1, 0x910), (0, 1, 0x910)], [0, 1]).cell(0, r, 0).command.unwrap().does);
        assert_eq!([does(b"4CHN"), does(b"M.K.")], [[Some((9, 0x10)), None], [Some((9, 0x10)); 2]]);
    }

    /// Slides, vibrato and chords know no end at B-3 or C-1, and are as wide as in ProTracker.
    #[test]
    fn what_moves_goes_on_above_and_below() {
        let last = |v: &[Voice]| up(v.last().unwrap());
        let c4 = (107, 1, 0);
        // Four ticks of five steps from 113 and from 856, and once more in one step.
        for (rows, right) in [([c4, (113, 1, 0x104)], 93.0), ([c4, (856, 1, 0x20a)], 906.0), ([c4, (113, 1, 0xe15)], 108.0), ([c4, (856, 1, 0xe25)], 861.0)] {
            let off = 100.0 * (last(&heard(b"M.K.", &rows, [0, 512])) - 12.0 * (856f64 / right).log2());
            assert!(off.abs() < 5.0, "{right}: {off} cents");
        }
        // Far beyond all notes it stays at the last one.
        for (command, right) in [(0x1ff, 71.0), (0x2ff, -27.0)] {
            let all = heard(b"M.K.", &[c4, (428, 1, command), (0, 0, command), (0, 0, command), (0, 0, command)], [0, 512]);
            assert!((last(&all) - right).abs() < 0.2, "{command:x}: {}", last(&all));
        }
        // B-3 with the notes a third and a fifth above it.
        let chord = heard(b"M.K.", &[c4, (113, 1, 0x047)], [0, 512]);
        for (tick, right) in [35.0, 39.0, 42.0, 35.0, 39.0, 42.0].into_iter().enumerate() {
            assert!((up(&chord[6 + tick]) - right).abs() < 0.05, "tick {tick}: {}", up(&chord[6 + tick]));
        }
        // The same vibrato swings as far as in a song of ProTracker's own.
        let swing = |first: u16| heard(b"M.K.", &[(first, 1, 0), (428, 1, 0x48f), (0, 0, 0x400), (0, 0, 0x400)], [0, 512])[6..].iter().map(up).collect::<Vec<_>>();
        for (a, b) in swing(107).iter().zip(swing(113)) {
            assert!((a - b).abs() < 0.05, "{a} {b}");
        }
    }

    /// ProTracker begins further and further in, and plays what lies behind a loop once.
    #[test]
    fn a_sample_begins_and_goes_round_where_it_is_told_to() {
        let starts = |first: u16, around| heard(b"M.K.", &[(first, 1, 0), (428, 1, 0x901), (428, 0, 0x901), (428, 0, 0x900), (428, 0, 0)], around).iter().filter_map(|v| v.start.map(|s| [s.start, s.len])).collect::<Vec<_>>();
        // A silent word lies before the sample.
        assert_eq!(starts(107, [0, 1]), [[2, 1024], [258, 768], [258, 768], [258, 768], [2, 1024]]);
        assert_eq!(starts(113, [0, 1])[..3], [[2, 1024], [258, 768], [770, 256]]);
        assert_eq!((starts(107, [0, 256])[0], starts(113, [0, 256])[0]), ([2, 512], [2, 1024]));
        // It has nothing left to play, and is heard for a moment at most.
        let beyond = heard(b"M.K.", &[(107, 1, 0x9ff)], [0, 1]);
        assert_eq!(beyond[0].start.map(|s| s.len), Some(2));
    }
}
