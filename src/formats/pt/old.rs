//! Modules with 15 samples, from the years before ProTracker. Nothing in them says what they are, and the programs of 1987
//! and 1988 did not mean the same by the same command.
//!
//! What each of them did is after the description of the versions at resources.openmpt.org and the player of NostalgicPlayer,
//! see licenses/nostalgicplayer.txt.
use super::load::{Tracker, word};
use super::tables::{NOTES, PERIODS};

pub(super) const SAMPLES: usize = 15;
/// Where the number of positions is, and behind it the tempo and the order.
pub(super) const LENGTH: usize = 470;
pub(super) const PATTERNS: usize = 600;
/// The first programs had no room for longer samples.
const SMALL: usize = 9999;
/// Fifty times a second, which was the only tempo most of them had.
const USUAL: u8 = 0x78;

/// The commands of a cell: where it is in the file is not of interest.
fn cells(patterns: &[u8]) -> impl Iterator<Item = (u16, u8, u8)> {
    patterns.chunks_exact(4).map(|c| (word(c, 0), c[2] & 15, c[3]))
}

fn header(head: &[u8], n: usize) -> &[u8] {
    &head[20 + 30 * n..][..30]
}

/// A sample from one of the disks that came with the programs, as in "ST-01:strings".
fn from_disk(name: &[u8]) -> bool {
    name[..3].eq_ignore_ascii_case(b"st-") && name[5] == b':'
}

/// Whether everything in it makes sense as such a module. It has to be the last guess, after all formats that have a sign.
pub fn is_old(head: &[u8]) -> bool {
    if head.len() < PATTERNS + 1024 || head.starts_with(b"FamiTracker ") {
        return false;
    }
    let positions = usize::from(head[LENGTH]);
    let order = &head[LENGTH + 2..PATTERNS];
    if !(1..=128).contains(&positions) || order[..positions].iter().any(|p| *p >= 64) || order.iter().any(|p| *p >= 128) {
        return false;
    }
    let fits = |n: usize| {
        let h = header(head, n);
        // Some have rubbish behind the end of a name, or far down in the list.
        let name = h[2..10].iter().take_while(|b| **b != 0).all(|b| (32..128).contains(b));
        (name || n >= 7) && h[24] < 16 && h[25] <= 64
    };
    if !(0..SAMPLES).all(fits) || (0..SAMPLES).all(|n| word(header(head, n), 22) == 0) {
        return false;
    }
    // What follows the patterns are samples. The answer must be the same for a whole file as for its beginning.
    let highest = usize::from(order[..positions].iter().copied().max().unwrap_or(0));
    let end = head.len().min(PATTERNS + (highest + 1) * 1024).min(crate::song::HEAD);
    let (mut notes, mut strange) = (0, 0);
    for (note, ..) in cells(&head[PATTERNS..end]) {
        if note != 0 {
            // The upper half byte came into use with the 31 samples.
            if !(100..=1023).contains(&note) {
                return false;
            }
            notes += 1;
            strange += usize::from(!PERIODS[..NOTES].contains(&(note as i16)));
        }
    }
    // It may begin with silence, but then something else has to speak for it.
    4 * strange <= notes && (notes > 0 || (0..SAMPLES).any(|n| from_disk(header(head, n))))
}

/// The program that was most likely used. `patterns` are those that are played.
pub(super) fn version(data: &[u8], patterns: &[u8]) -> Tracker {
    let count = |want: &dyn Fn(u8, u8) -> bool| cells(patterns).filter(|&(_, command, value)| want(command, value)).count();
    let big = (0..SAMPLES).any(|n| 2 * usize::from(word(header(data, n), 22)) > SMALL);
    // Two notes above the first one, which no slide would be written as.
    let chords = count(&|c, v| c == 1 && v > 0x1f && v & 15 != 0);
    let later = count(&|c, _| c >= 3);
    let new_chords = count(&|c, v| c == 0 && v != 0);
    let slides = count(&|c, v| c == 1 && (1..3).contains(&v));
    if !big && (later == 0 && (chords > 0 || new_chords + slides == 0) || chords > 10 * later && chords > slides) {
        return Tracker::Ultimate;
    }
    let (fades, breaks) = (count(&|c, v| c == 13 && v != 0), count(&|c, v| c == 13 && v == 0));
    if count(&|c, _| c == 11) > 0 || breaks > fades {
        Tracker::Second
    } else if fades > 0 || count(&|c, v| c == 14 && v > 1) > 0 {
        Tracker::Early
    } else if big {
        Tracker::Master
    } else if !matches!(data[LENGTH + 1], 0 | USUAL) && all_from_disks(data) {
        Tracker::Ninth
    } else if count(&|c, _| c == 14) > 0 {
        Tracker::Master
    } else {
        Tracker::Early
    }
}

fn all_from_disks(data: &[u8]) -> bool {
    (0..SAMPLES).all(|n| from_disk(header(data, n)))
}

/// Steps of the timer from one tick to the next, if the song has a tempo of its own.
pub(super) fn timer(data: &[u8], made_with: Tracker) -> Option<u32> {
    let tempo = data[LENGTH + 1];
    // Less than 100 is not a tempo but what other programs put there.
    let own = matches!(made_with, Tracker::Ultimate | Tracker::Ninth) && (100..240).contains(&tempo) && tempo != USUAL && all_from_disks(data);
    own.then(|| (240 - u32::from(tempo)).max(56) * 122)
}

/// The same command as ProTracker writes it. What the program did not know does nothing.
pub(super) fn command(made_with: Tracker, c: u16) -> u16 {
    let (sample, value) = (c & 0xf000, c & 0xff);
    let new = match (made_with, c >> 8 & 15) {
        (Tracker::Ultimate, 1) => value,
        (Tracker::Ultimate, 2) if value > 15 => 0x200 | value >> 4,
        (Tracker::Ultimate, 2) => 0x100 | value,
        (Tracker::Ultimate, _) => 0,
        (_, 0..=2 | 12) => c & 0xfff,
        (_, 15) if value & 15 != 0 => 0xf00 | value & 15,
        (Tracker::Early, 13) => 0xa00 | value,
        // Goes on by itself, which the player has to know of.
        (Tracker::Early, 14) => 0xe00 | value,
        (Tracker::Early, _) => 0,
        (_, 14) => 0xe00 | value & 1,
        (Tracker::Second, 11) => 0xb00 | value,
        (Tracker::Second, 13) => 0xd00,
        _ => 0,
    };
    sample | new
}

#[cfg(test)]
mod tests {
    use super::super::load::Song;
    use super::super::replay::Replayer;
    use super::*;
    use crate::chips::amiga::Replay;
    use std::sync::Arc;

    /// Rows of the first voice: note, sample, command.
    type Row = (u16, u16, u16);

    /// Two samples of 32 words: the first without a loop, the second with one of 8 words from byte 32 on.
    fn module(rows: &[Row]) -> Vec<u8> {
        let mut b = vec![0u8; PATTERNS + 1024 + 128];
        for n in 0..2 {
            b[20 + 30 * n..][..13].copy_from_slice(b"ST-01:strings");
            b[42 + 30 * n..][..8].copy_from_slice(&[0, 32, 0, 48, 0, 32 * n as u8, 0, if n == 0 { 1 } else { 8 }]);
        }
        (b[LENGTH], b[LENGTH + 1]) = (1, USUAL);
        for (r, &(note, sample, command)) in rows.iter().enumerate() {
            b[PATTERNS + 16 * r..][..4].copy_from_slice(&[(note >> 8) as u8, note as u8, (sample << 4 | command >> 8) as u8, command as u8]);
        }
        b[PATTERNS + 1024..].iter_mut().enumerate().for_each(|(i, s)| *s = (i as u8).wrapping_mul(5) | 1);
        b
    }

    fn song(rows: &[Row]) -> Song {
        Song::load(&module(rows), None).unwrap()
    }

    /// Period and volume of the first voice in each tick.
    fn played(rows: &[Row], ticks: usize) -> Vec<(u16, u8)> {
        let mut p = Replayer::new(Arc::new(song(rows)));
        (0..ticks).map(|_| {
            p.tick();
            let v = &p.voices()[0];
            (v.period, (64.0 * v.volume).round() as u8)
        }).collect()
    }

    fn periods(rows: &[Row]) -> Vec<u16> {
        first(rows, 6)
    }

    fn first(rows: &[Row], ticks: usize) -> Vec<u16> {
        played(rows, ticks).iter().map(|p| p.0).collect()
    }

    #[test]
    fn the_program_is_told_by_its_commands() {
        let with = |commands: &[u16]| song(&commands.iter().map(|c| (428, 1, *c)).collect::<Vec<_>>()).made_with;
        assert_eq!(with(&[]), Tracker::Ultimate);
        assert_eq!(with(&[0x137, 0x201, 0x210]), Tracker::Ultimate);
        // Effects that mean nothing there do not make it a later one.
        assert_eq!(with(&[0x137, 0x007, 0x007, 0x147]), Tracker::Ultimate);
        assert_eq!(with(&[0x037, 0x102, 0xc20]), Tracker::Early);
        assert_eq!(with(&[0x037, 0xd04, 0xd04, 0xd00]), Tracker::Early);
        assert_eq!(with(&[0x037, 0xe04, 0xe00]), Tracker::Early);
        assert_eq!(with(&[0x037, 0xe01, 0xf05]), Tracker::Master);
        assert_eq!(with(&[0x037, 0xc10, 0xd00]), Tracker::Second);
        assert_eq!(with(&[0x037, 0xc10, 0xb00]), Tracker::Second);
    }

    #[test]
    fn the_same_command_means_what_it_meant() {
        // An arpeggio in the first program is a slide in the next, and its slides go up by the lower half and down by the upper.
        assert_eq!(periods(&[(428, 1, 0x137)]), [428, 360, 285, 428, 360, 285]);
        assert_eq!(periods(&[(428, 1, 0x203), (0, 0, 0x137)]), [428, 425, 422, 419, 416, 413]);
        assert_eq!(periods(&[(428, 1, 0x230), (0, 0, 0x137)]), [428, 431, 434, 437, 440, 443]);
        assert_eq!(periods(&[(428, 1, 0x103), (0, 0, 0xc10)]), [428, 425, 422, 419, 416, 413]);
        assert_eq!(periods(&[(428, 1, 0x037), (0, 0, 0xc10)]), [428, 360, 285, 428, 360, 285]);
    }

    /// Found with songs of that time, against the players of UADE.
    #[test]
    fn a_chord_stays_on_its_last_tone_in_the_first_program() {
        // A chord, then the same without a note, and then a row with nothing at all.
        let rows = [(428, 1, 0x137), (0, 0, 0x137), (0, 0, 0)];
        assert_eq!(first(&rows, 14), [428, 360, 285, 428, 360, 285, 285, 360, 285, 428, 360, 285, 285, 285]);
        let later = [(428, 1, 0x037), (0, 0, 0x037)];
        assert_eq!(first(&later, 12), [428, 360, 285, 428, 360, 285, 428, 360, 285, 428, 360, 285]);
    }

    #[test]
    fn a_fade_goes_on_by_itself_until_a_note_ends_it() {
        let v: Vec<u8> = played(&[(428, 1, 0xe02), (0, 0, 0x101), (0, 0, 0), (428, 1, 0), (0, 0, 0x101)], 30).iter().map(|p| p.1).collect();
        assert_eq!(v[..6], [48, 46, 44, 42, 40, 38]);
        assert_eq!(v[6..12], [38, 36, 34, 32, 30, 28]);
        assert_eq!(v[12..18], [28; 6]);
        assert_eq!(v[18..], [48; 12]);
        let slide: Vec<u8> = played(&[(428, 1, 0xd02), (0, 0, 0x101)], 12).iter().map(|p| p.1).collect();
        assert_eq!(slide, [48, 46, 44, 42, 40, 38, 38, 38, 38, 38, 38, 38]);
    }

    #[test]
    fn breaks_and_speeds() {
        let place = |rows: &[Row], ticks: usize| {
            let mut p = Replayer::new(Arc::new(song(rows)));
            (0..ticks).for_each(|_| _ = p.tick());
            (p.place().row, p.loops())
        };
        // A break goes to the top of the next pattern whatever it says, and a speed has one digit.
        assert_eq!(place(&[(428, 1, 0xc10), (0, 0, 0xd00)], 13), (0, 1));
        assert_eq!(place(&[(428, 1, 0xf23), (0, 0, 0xc10)], 7), (2, 0));
        assert_eq!(place(&[(428, 1, 0xf20), (0, 0, 0xc10)], 7), (1, 0));
    }

    #[test]
    fn only_the_loop_of_a_sample_is_played() {
        let s = song(&[(428, 2, 0x137)]);
        // Where it begins is told in bytes. A silent word and the first sample are before it.
        let two = s.samples[1];
        assert_eq!((two.start, two.words, two.loop_start, two.loop_words), (2 + 64 + 32, 8, 0, 8));
        assert_eq!(s.memory[two.start], (96 * 5 % 256 | 1) as u8 as i8);
        assert_eq!((s.samples(), s.words.len(), s.words[1].as_str()), (2, 15, "ST-01:strings"));
    }

    #[test]
    fn a_tempo_of_its_own_counts_only_where_it_was_known() {
        let mut b = module(&[(428, 1, 0x137)]);
        b[LENGTH + 1] = 0x90;
        assert_eq!(Song::load(&b, None).unwrap().timer, 14187, "not all of its samples are from the disks");
        (0..SAMPLES).for_each(|n| b[20 + 30 * n..][..6].copy_from_slice(b"st-01:"));
        assert_eq!(Song::load(&b, None).unwrap().timer, (240 - 0x90) * 122);
        b[LENGTH + 1] = USUAL;
        assert_eq!(Song::load(&b, None).unwrap().timer, 14187);
        b[LENGTH + 1] = 10;
        assert_eq!(Song::load(&b, None).unwrap().timer, 14187);
    }

    #[test]
    fn patterns_that_nothing_speaks_of_do_not_shift_the_samples() {
        let plain = module(&[(428, 1, 0x137)]);
        let mut more = plain.clone();
        more.splice(PATTERNS + 1024..PATTERNS + 1024, vec![0; 2048]);
        let (a, b) = (Song::load(&plain, None).unwrap(), Song::load(&more, None).unwrap());
        assert_eq!((a.patterns(), b.patterns()), (1, 3));
        assert_eq!(a.memory, b.memory);
    }

    /// Nothing else is taken for one: not our other songs, not one whose sign is gone, and nothing without sense.
    #[test]
    fn nothing_else_is_taken_for_one() {
        let good = module(&[(428, 1, 0x137)]);
        assert!(is_old(&good) && is_old(&good[..PATTERNS + 1024]));
        assert_eq!(crate::Song::kind(&good), Some("MOD"));
        for file in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/testdata")).unwrap() {
            let path = file.unwrap().path();
            assert!(path.is_dir() || !is_old(&std::fs::read(&path).unwrap()), "{}", path.display());
        }
        let mut unsigned = include_bytes!("../../../testdata/demo.mod").to_vec();
        unsigned[super::super::SIGNATURE..][..4].fill(0);
        assert!(!is_old(&unsigned));
        for (at, to) in [(LENGTH, 0), (LENGTH, 129), (LENGTH + 2, 64), (45, 65), (24, 7), (PATTERNS, 0x11), (PATTERNS + 1, 0xad)] {
            let mut bad = good.clone();
            bad[at] = to;
            assert!(!is_old(&bad), "{at} {to}");
        }
        assert!(!is_old(&vec![0; 9000]) && !is_old(&vec![b' '; 9000]));
    }

    /// Damage of any kind, most of it where it still looks like one.
    #[test]
    fn damaged_old_modules_never_panic() {
        // One for each program.
        let goods = [[0x137, 0x203, 0, 0x230], [0x037, 0xe04, 0xd02, 0xf03], [0x037, 0xe01, 0xf03, 0xc20], [0x037, 0xd00, 0xb00, 0xf03]].map(|commands| {
            module(&(0..64u16).map(|r| ([428, 360, 0, 285][usize::from(r % 4)], r % 3, commands[usize::from(r / 5 % 4)])).collect::<Vec<_>>())
        });
        let mut seed = 5u32;
        let mut random = |below: usize| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as usize % below
        };
        let mut heard = std::collections::HashSet::new();
        let mut played = 0;
        for round in 0..4000 {
            let good = &goods[round % 4];
            let mut b = good.clone();
            for _ in 0..1 + random(12) {
                match random(4) {
                    // Lengths, volumes and loops; commands; order and tempo; anywhere.
                    0 => b[42 + 30 * random(SAMPLES) + [0, 1, 4, 5, 6, 7][random(6)]] = random(256) as u8,
                    1 => b[PATTERNS + 4 * random(256) + 2 + random(2)] = random(256) as u8,
                    2 => b[LENGTH + random(8)] = random(130) as u8,
                    _ => b[random(good.len())] = random(256) as u8,
                }
            }
            if round % 5 == 0 {
                b.truncate(random(good.len()));
            }
            if let Ok(song) = Song::load(&b, None) {
                heard.insert(format!("{:?}", song.made_with));
                let mut p = Replayer::new(Arc::new(song));
                p.mute(round % 3 != 0);
                for _ in 0..400 {
                    assert!(p.tick().is_none_or(|clocks| clocks > 0));
                }
                played += 1;
            }
        }
        assert!(played > 1000 && heard.len() >= 4, "{played} {heard:?}");
    }

    /// Which files in a folder are taken for one: `FOLDER` and all below it.
    #[test]
    #[ignore]
    fn what_is_taken_for_one() {
        use std::io::Read;
        let mut left = vec![std::path::PathBuf::from(std::env::var("FOLDER").unwrap())];
        let (mut count, mut found) = (0, 0);
        while let Some(folder) = left.pop() {
            for e in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
                let Ok(kind) = e.file_type() else { continue };
                if kind.is_dir() {
                    left.push(e.path());
                } else if kind.is_file() {
                    let mut head = Vec::new();
                    let Ok(f) = std::fs::File::open(e.path()) else { continue };
                    if f.take(crate::song::HEAD as u64).read_to_end(&mut head).is_err() {
                        continue;
                    }
                    count += 1;
                    if is_old(&head) {
                        found += 1;
                        println!("OLD {:?} {}", crate::Song::kind(&head), e.path().display());
                    }
                }
            }
        }
        println!("{found} of {count} files");
    }
}
