//! What Clean and Enhanced make of songs that Scream Tracker 3 or its card would have played with less in them, and
//! what a review found to be wrong there. Everything is made here, so that it is clear what should be heard.
use super::load::{LoadError, Song as Loaded};
use crate::engine::{Block, Mode, Options, Player};
use crate::song::Song;

/// Imitates files of other trackers, of Scream Tracker 3.2 and of 3.01.
const OTHER: u16 = 0x3216;
const OWN: u16 = 0x1320;
const EARLY: u16 = 0x1301;
const C4: u8 = 0x40;
const A4: u8 = 0x49;

struct Sample {
    points: Vec<i16>,
    turns: Option<[u32; 2]>,
    c2: u32,
}

/// Row, column, note, instrument, volume, command and what comes with it.
type Cell = (u8, u8, u8, u8, u8, u8, u8);

struct Made {
    with: u16,
    global: u8,
    columns: [u8; 32],
    orders: Vec<u8>,
    samples: Vec<Sample>,
    /// One instrument for the synthesizer behind the samples.
    fm: bool,
    loudness: u8,
    cells: Vec<Cell>,
}

/// A sine `long` points long.
fn sine(long: usize) -> Vec<i16> {
    (0..long).map(|i| (20_000.0 * (std::f64::consts::TAU * i as f64 / long as f64).sin()) as i16).collect()
}

fn held(long: usize, c2: u32) -> Sample {
    Sample { points: sine(long), turns: Some([0, long as u32]), c2 }
}

impl Made {
    fn new(with: u16, cells: &[Cell]) -> Self {
        let mut columns = [255; 32];
        columns[..4].copy_from_slice(&[0, 8, 1, 9]);
        Self { with, global: 64, columns, orders: vec![0, 0], samples: vec![held(32, 8363)], fm: false, loudness: 0xb0, cells: cells.to_vec() }
    }

    fn bytes(&self) -> Vec<u8> {
        let count = self.samples.len() + usize::from(self.fm);
        let mut b = vec![0; 96];
        (b[28], b[29]) = (0x1a, 16);
        for (at, v) in [(32, self.orders.len() as u16), (34, count as u16), (36, 1), (40, self.with), (42, 2)] {
            b[at..at + 2].copy_from_slice(&v.to_le_bytes());
        }
        b[44..48].copy_from_slice(b"SCRM");
        b[48..52].copy_from_slice(&[self.global, 6, 125, self.loudness]);
        b[64..96].copy_from_slice(&self.columns);
        b.extend(&self.orders);
        let mut at = b.len();
        b.resize(at + 2 * count + 2, 0);
        let mut place = |b: &mut Vec<u8>| {
            b.resize(b.len().next_multiple_of(16), 0);
            let here = (b.len() / 16) as u16;
            b[at..at + 2].copy_from_slice(&here.to_le_bytes());
            at += 2;
        };
        for s in &self.samples {
            place(&mut b);
            let mut h = [0; 80];
            h[0] = 1;
            let from = b.len() / 16 + 5;
            (h[13], h[14], h[15]) = ((from >> 16) as u8, from as u8, (from >> 8) as u8);
            h[16..20].copy_from_slice(&(s.points.len() as u32).to_le_bytes());
            let turns = s.turns.unwrap_or_default();
            h[20..24].copy_from_slice(&turns[0].to_le_bytes());
            h[24..28].copy_from_slice(&turns[1].to_le_bytes());
            (h[28], h[31]) = (64, 4 | u8::from(s.turns.is_some()));
            h[32..36].copy_from_slice(&s.c2.to_le_bytes());
            // Where it lay on the Ultrasound.
            h[40] = 1;
            b.extend(h);
            b.extend(s.points.iter().flat_map(|v| (*v as u16 ^ 0x8000).to_le_bytes()));
        }
        if self.fm {
            place(&mut b);
            let mut h = [0; 80];
            h[0] = 2;
            h[16..28].copy_from_slice(&[0x21, 0x21, 0x3f, 0, 0xf0, 0xf0, 0x0f, 0x0f, 0, 0, 0, 0]);
            (h[28], h[32], h[33]) = (63, 0xab, 0x20);
            b.extend(h);
        }
        place(&mut b);
        let mut p = Vec::new();
        for row in 0..64 {
            for &(_, column, note, ins, vol, cmd, info) in self.cells.iter().filter(|c| c.0 == row) {
                p.push(column | 0xe0);
                p.extend([note, ins, vol, if cmd == 0 { 0 } else { cmd - 64 }, info]);
            }
            p.push(0);
        }
        b.extend((p.len() as u16 + 2).to_le_bytes());
        b.extend(p);
        b
    }

    fn play(&self, mode: Mode, seconds: f64) -> Vec<[f32; 2]> {
        play(&self.bytes(), mode, seconds, 48_000)
    }

    /// In Clean.
    fn clean(&self, seconds: f64) -> Vec<[f32; 2]> {
        self.play(Mode::Clean, seconds)
    }
}

fn play(b: &[u8], mode: Mode, seconds: f64, rate: u32) -> Vec<[f32; 2]> {
    let song = Song::load(b).unwrap();
    let (mut p, mut block, mut out) = (Player::new(&song, mode, &Options { rate, ..Options::default() }), Block::default(), Vec::new());
    while p.time() < seconds && p.next_block(&mut block) {
        out.extend_from_slice(&block.frames);
    }
    out
}

/// How loud it is on both sides during a row, but for its beginning.
fn row(out: &[[f32; 2]], row: usize) -> [f64; 2] {
    let part = &out[row * 5760 + 1500..(row + 1) * 5760];
    [0, 1].map(|s| (part.iter().map(|f| f64::from(f[s]).powi(2)).sum::<f64>() / part.len() as f64).sqrt())
}

/// Its pitch: how often it goes up through the middle in a second.
fn pitch(out: &[[f32; 2]], row: usize) -> f64 {
    let part = &out[row * 5760 + 1500..(row + 1) * 5760];
    part.windows(2).filter(|w| w[0][0] + w[0][1] < 0.0 && w[1][0] + w[1][1] >= 0.0).count() as f64 / (part.len() as f64 / 48_000.0)
}

fn near(a: f64, b: f64) -> bool {
    (a / b - 1.0).abs() < 0.05
}

const NOTE: Cell = (0, 0, C4, 1, 255, 0, 0);

/// With 24 or 32 voices the Ultrasound was slower, and a sound that is played once was over too early.
#[test]
fn a_sound_is_heard_to_its_end_however_many_voices_the_card_has() {
    // Nearly a second, which is eight rows.
    let mut song = Made::new(0x1320, &[NOTE]);
    song.samples = vec![Sample { points: sine(32).repeat(256), turns: None, c2: 8363 }];
    for voices in [16, 24, 32] {
        let mut b = song.bytes();
        b[52] = voices;
        let out = play(&b, Mode::Clean, 1.5, 48_000);
        let loud = [1, 3, 5, 7, 9].map(|r| row(&out, r)[0] > 0.01);
        assert_eq!(loud, [true, true, true, true, false], "{voices} voices");
    }
}

#[test]
fn a_voice_that_stands_still_does_not_silence_the_song() {
    // A short waveform is cut off, or never had a pitch.
    for first in [NOTE, (0, 0, 255, 1, 255, 0, 0)] {
        for with in [OTHER, OWN] {
            let out = Made::new(with, &[first, (4, 0, 255, 0, 255, b'S', 0xc2), (8, 0, C4, 1, 255, 0, 0)]).play(Mode::Enhanced, 1.4);
            assert!(out.iter().flatten().all(|v| v.is_finite()) && row(&out, 9)[0] > 0.01, "{first:?} {with:x}: {:?}", row(&out, 9));
        }
    }
}

#[test]
fn numbers_from_the_file_do_not_run_away() {
    let mut m = Made::new(OTHER, &[NOTE]);
    m.orders = vec![254; 33_000];
    m.orders.push(0);
    assert_eq!(Loaded::load(&m.bytes()).err(), Some(LoadError::Nothing));
    // More instruments than anybody could name, all in the same place.
    let b = Made::new(OTHER, &[NOTE]).bytes();
    let mut many = b[..98].to_vec();
    many[34..36].copy_from_slice(&30_000u16.to_le_bytes());
    let behind = (98 + 30_001 * 2usize).next_multiple_of(16);
    let old = usize::from(u16::from_le_bytes([b[98], b[99]])) * 16;
    many.extend(std::iter::repeat_n(((behind / 16) as u16).to_le_bytes(), 30_001).flatten());
    many.resize(behind, 0);
    many.extend(&b[old..]);
    let song = Loaded::load(&many).unwrap();
    assert!(song.instruments.len() == 255, "{}", song.instruments.len());
}

#[test]
fn a_loop_may_begin_anywhere() {
    for begin in [65_534u32, 65_535] {
        let mut m = Made::new(OTHER, &[NOTE]);
        let whole: Vec<i16> = sine(50).into_iter().cycle().take(70_000).collect();
        m.samples = vec![Sample { points: whole, turns: Some([begin, begin + 1000]), c2: 65_000 }];
        let out = m.clean(2.0);
        assert!(row(&out, 14)[0] > 0.05, "from {begin}: {:?}", row(&out, 14));
    }
}

#[test]
fn the_volume_of_a_song_is_that_of_all_its_notes() {
    let m = |with, cmd, info| Made::new(with, &[NOTE, (4, 1, 255, 0, 255, b'V', 0x40), (5, 1, 255, 0, 255, cmd, info)]).clean(1.0);
    let part = |out: &[[f32; 2]]| row(out, 7)[0] / row(out, 3)[0];
    let (v, own) = (part(&m(OTHER, b'V', 8)), part(&m(EARLY, b'V', 8)));
    assert!(near(v, 0.125) && near(own, 1.0), "{v} {own}");
    // It slides by 4 in all ticks but the first, or once by 15.
    let (w, fine) = (part(&m(OTHER, b'W', 4)), part(&m(OTHER, b'W', 0xfe)));
    assert!(near(w, 44.0 / 64.0) && near(fine, 50.0 / 64.0), "{w} {fine}");
}

#[test]
fn a_song_without_samples_may_still_be_from_scream_tracker() {
    let mut m = Made::new(OWN, &[(0, 0, C4, 1, 255, 0, 0)]);
    (m.samples, m.fm, m.columns[0]) = (vec![], true, 16);
    assert!(!Loaded::load(&m.bytes()).unwrap().others);
    m.with = 0x5130;
    assert!(Loaded::load(&m.bytes()).unwrap().others);
}

#[test]
fn a_tremor_does_not_click() {
    let mut m = Made::new(OWN, &(0..12).map(|r| (r, 0, if r == 0 { C4 } else { 255 }, u8::from(r == 0), 255, b'I', 0x33)).collect::<Vec<_>>());
    m.samples = vec![held(400, 8363)];
    let out = m.clean(1.4);
    let step = out[4000..].windows(2).map(|w| (w[1][0] - w[0][0]).abs()).fold(0.0, f32::max);
    let most = out.iter().map(|f| f[0].abs()).fold(0.0, f32::max);
    assert!(step < 0.1 * most, "a step of {step} where the peak is {most}");
}

#[test]
fn slow_tempos_are_something_else_elsewhere() {
    // The note is where it would be without the command.
    let out = Made::new(OTHER, &[(4, 1, 255, 0, 255, b'T', 2), (8, 0, C4, 1, 255, 0, 0)]).clean(1.2);
    assert!(row(&out, 7)[0] < 0.001 && row(&out, 8)[0] > 0.05, "{:?} {:?}", row(&out, 7), row(&out, 8));
}

#[test]
fn the_volume_column_may_hold_a_place() {
    let out = Made::new(OTHER, &[(0, 0, C4, 1, 20, 0, 0), (4, 0, 255, 0, 192, 0, 0)]).clean(0.8);
    let ([l, r], [left, right]) = (row(&out, 3), row(&out, 5));
    assert!(l > r && right > 0.05 * l && left < 0.02 * right && (left + right) < 2.5 * (l + r), "{l} {r}, then {left} {right}");
}

#[test]
fn commands_remember_only_what_is_theirs() {
    let m = |cmd, info| {
        let mut cells = vec![NOTE, (4, 0, 255, 0, 255, b'J', 0x37), (5, 0, 255, 0, 255, cmd, info)];
        cells.extend((8..10).map(|r| (r, 0, 255, 0, 255, b'J', 0)));
        Made::new(OTHER, &cells).clean(1.2)
    };
    let (alone, other) = (pitch(&m(b'J', 0), 8), pitch(&m(b'X', 0x40), 8));
    assert!(near(alone, other), "{alone} {other}");
}

#[test]
fn commands_share_what_they_remember_where_scream_tracker_is_followed() {
    // A slide down without a number after one of the volume, which has one.
    let slides = |with| {
        let out = Made::new(with, &[NOTE, (4, 0, 255, 0, 255, b'D', 0x80), (5, 0, 255, 0, 255, b'E', 0)]).clean(1.2);
        pitch(&out, 8) < 0.85 * pitch(&out, 2)
    };
    assert_eq!([OWN, 0x5130, 0x6100, 0x7100, OTHER, 0x2100, 0x4100].map(slides), [true, true, true, true, false, false, false]);
}

#[test]
fn the_first_versions_wrote_no_volume_for_the_song() {
    let level = |with| {
        let mut m = Made::new(with, &[NOTE]);
        m.global = 0;
        row(&m.clean(0.4), 1)[0]
    };
    assert!(level(EARLY) > 0.05 && level(OWN) < 0.001, "{} {}", level(EARLY), level(OWN));
}

#[test]
fn a_voice_stays_where_the_ultrasound_had_it() {
    for with in [OTHER, OWN] {
        let out = Made::new(with, &[NOTE, (4, 0, 255, 0, 255, b'S', 0xa1)]).clean(0.8);
        let ([l, r], [left, right]) = (row(&out, 3), row(&out, 5));
        assert!(near(l, left) && near(r, right), "{with:x}: {l} {r}, then {left} {right}");
    }
    // A longer way in than one command can say.
    let mut m = Made::new(OTHER, &[(0, 0, 255, 0, 255, b'S', 0xa1), (1, 0, C4, 1, 255, b'O', 1)]);
    let mut points = vec![0; 65_536];
    points.extend(sine(50).into_iter().cycle().take(20_000));
    m.samples = vec![Sample { points, turns: None, c2: 22_050 }];
    assert!(row(&m.clean(0.6), 2)[0] > 0.05);
}

#[test]
fn high_notes_and_fast_samples_keep_their_pitch() {
    let m = |c2, note| {
        let mut m = Made::new(OTHER, &[(0, 0, note, 1, 255, 0, 0)]);
        m.samples = vec![held(400, c2)];
        pitch(&m.clean(0.6), 1)
    };
    let (slow, fast) = (m(48_000, 0x30), m(96_000, 0x30));
    assert!(near(fast, 2.0 * slow), "{slow} {fast}");
    let (low, high) = (m(44_100, 0x50), m(44_100, 0x70));
    assert!(near(high, 4.0 * low), "{low} {high}");
}

#[test]
fn a_column_that_is_off_still_leads_the_song() {
    let m = |setting, with| {
        let mut m = Made::new(with, &[(0, 3, C4, 1, 255, b'A', 3), (8, 0, C4, 1, 255, 0, 0)]);
        m.columns[3] = setting;
        let song = Loaded::load(&m.bytes()).unwrap();
        (m.clean(1.2), song.hosts.iter().flatten().count())
    };
    let (out, count) = m(129, OTHER);
    // Twice as fast, and the note of the column itself is not heard.
    assert!(row(&out, 2)[0] < 0.001 && row(&out, 4)[0] > 0.05 && count == 3, "{:?} {:?}, {count} channels", row(&out, 2), row(&out, 4));
    let (out, _) = m(129, EARLY);
    assert!(row(&out, 5)[0] < 0.001, "{:?}", row(&out, 5));
}

#[test]
fn columns_on_one_channel_of_the_synthesizer_are_both_heard() {
    let m = |second| {
        let mut m = Made::new(0x5131, &[(0, 0, C4, 1, 255, 0, 0), (0, 1, A4, 1, 255, 0, 0)]);
        (m.samples, m.fm) = (vec![], true);
        (m.columns[0], m.columns[1]) = (16, second);
        (m.clean(0.4), Loaded::load(&m.bytes()).unwrap())
    };
    let ((both, song), (one, _)) = (m(16), m(255));
    assert!(song.apart[1] == 17, "{:?}", &song.apart[..2]);
    assert!(row(&both, 1)[0] > 1.2 * row(&one, 1)[0], "{:?} {:?}", row(&both, 1), row(&one, 1));
    // Without the synthesizer, no channel is there twice.
    let mut m = Made::new(0x5131, &[NOTE]);
    m.columns[..25].iter_mut().enumerate().for_each(|(i, c)| *c = i as u8);
    assert_eq!(Loaded::load(&m.bytes()).unwrap().hosts.iter().flatten().count(), 25);
}

#[test]
fn the_volume_of_the_samples_does_not_drive_the_synthesizer() {
    let m = |loudness| {
        // Two samples that lay in different places make it a song for the Sound Blaster.
        let mut m = Made::new(EARLY, &[(0, 0, C4, 3, 255, 0, 0)]);
        (m.samples, m.fm, m.columns[0], m.loudness) = (vec![held(32, 8363), held(32, 8363)], true, 16, loudness);
        assert_eq!(Loaded::load(&m.bytes()).unwrap().card(), "Sound Blaster");
        m.play(Mode::Enhanced, 0.5)
    };
    let (soft, loud) = (m(0x90), m(0xff));
    let (apart, all) = soft.iter().zip(&loud).fold((0.0, 0.0), |(d, a), (x, y)| (d + (x[0] - y[0]).powi(2), a + y[0].powi(2)));
    assert!(all > 1.0 && apart < 1e-6 * all, "{apart} of {all}");
}

/// Whatever the sound device is able to do. Strong feedback takes the longest way through the synthesizer.
#[test]
fn any_rate_will_do() {
    let mut m = Made::new(OWN, &[(0, 0, C4, 1, 255, 0, 0), (2, 0, A4, 1, 255, 0, 0)]);
    (m.samples, m.fm, m.columns[0]) = (vec![], true, 16);
    let mut b = m.bytes();
    let registers = b.windows(4).position(|w| w == [0x21, 0x21, 0x3f, 0]).unwrap();
    (b[registers + 2], b[registers + 10]) = (0, 14);
    for rate in [8000, 11_025, 16_000, 22_050, 24_000, 32_000, 43_000, 44_100, 192_000, 768_000] {
        for mode in [Mode::Original, Mode::Clean, Mode::Enhanced] {
            let out = play(&b, mode, 0.4, rate);
            let loud = out.iter().flatten().map(|v| v.powi(2)).sum::<f32>() / out.len() as f32;
            assert!(out.len() > rate as usize / 4 && (1e-4..1.0).contains(&loud), "{mode:?} at {rate}: {loud}");
        }
    }
}

/// After a jump, a note of the synthesizer that is held is there at once.
#[test]
fn a_held_note_is_there_after_a_jump() {
    let mut m = Made::new(OWN, &[(0, 0, C4, 1, 255, 0, 0)]);
    (m.samples, m.fm, m.columns[0]) = (vec![], true, 16);
    let mut b = m.bytes();
    let registers = b.windows(4).position(|w| w == [0x21, 0x21, 0x3f, 0]).unwrap();
    // It goes on fading away, as slowly as it can.
    (b[registers], b[registers + 1]) = (1, 1);
    (b[registers + 4], b[registers + 5], b[registers + 6], b[registers + 7]) = (0xf1, 0xf1, 0xf1, 0xf1);
    let song = Song::load(&b).unwrap();
    let play = |from: f64, to: f64| {
        let (mut p, mut block, mut out) = (Player::new(&song, Mode::Clean, &Options { rate: 48_000, ..Options::default() }), Block::default(), Vec::new());
        p.seek(from);
        let start = (p.time() * 48_000.0).round() as usize;
        while p.time() < to && p.next_block(&mut block) {
            out.extend(block.frames.iter().map(|f| f[0]));
        }
        (start, out)
    };
    let level = |part: &[f32]| (part.iter().map(|v| v.powi(2)).sum::<f32>() / part.len() as f32).sqrt();
    let (_, whole) = play(0.0, 2.2);
    for i in 0..10 {
        let (start, part) = play(1.5 + 0.03 * f64::from(i), 2.0);
        // From 3 to 12 milliseconds after.
        let (a, b) = (level(&whole[start + 150..start + 600]), level(&part[150..600]));
        assert!(a > 0.003 && (b / a - 1.0).abs() < 0.2, "at {start}: {a} {b}");
    }
}

#[test]
fn a_new_sound_comes_in_as_softly_as_on_the_ultrasound() {
    // It begins at its loudest.
    let mut m = Made::new(OWN, &[NOTE]);
    m.samples = vec![Sample { points: (0..200).map(|i| (20_000.0 * (std::f64::consts::TAU * f64::from(i) / 200.0).cos()) as i16).collect(), turns: Some([0, 200]), c2: 8363 }];
    let out = m.clean(0.1);
    let most = |a: usize, b: usize| out[a..b].iter().map(|f| f[0].abs()).fold(0.0, f32::max);
    // Six octaves of 17 frames at 38,588 Hz. The sound itself has fallen to three quarters by then.
    let (early, all) = (most(0, 48), most(0, 2400));
    assert!(early > 0.0 && early < 0.2 * all && most(0, 130) > 0.7 * all, "{early} {} {all}", most(0, 130));
}

/// On a Sound Blaster in stereo, Clean is 1.2 % faster than Original. Going from one to the other once jumped by that much of
/// all that had been played.
#[test]
fn all_modes_are_at_the_same_place_at_the_same_time() {
    for loudness in [0x30, 0xb0] {
        let mut m = Made::new(OWN, &[NOTE]);
        // Two samples in the same place cannot have been on the Ultrasound.
        (m.loudness, m.orders, m.samples) = (loudness, vec![0; 20], vec![held(32, 8363), held(32, 8363)]);
        let song = Song::load(&m.bytes()).unwrap();
        let place = |mode: Mode| {
            let (mut p, mut block) = (Player::new(&song, mode, &Options::default()), Block::default());
            p.seek(100.0 / song.faster(mode));
            assert!(p.next_block(&mut block));
            (block.place.position, block.place.row)
        };
        let all = [Mode::Original, Mode::Clean, Mode::Enhanced].map(place);
        assert!(all[0] == all[1] && all[1] == all[2] && all[0].0 > 10, "{all:?}");
        assert!((song.faster(Mode::Clean) > 1.01) == (loudness > 0x7f), "{}", song.faster(Mode::Clean));
    }
}
