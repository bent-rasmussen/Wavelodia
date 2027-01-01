//! Keeps `Original` true to the Amiga. Everything here has been compared with the original players running on
//! an emulated Amiga (see tools/compare/ and docs/techniques.md), and each test but the last is about something that once was wrong.
use super::front::Front as _;
use super::front::{Action, Regs, Stretch};
use super::paula::Paula;
use super::{Mode, Options, front, PAULA_HZ, Player, Quality};
use crate::Song;
use std::f64::consts::PI;

fn song(name: &str) -> Song {
    let path = format!("{}/testdata/{name}", env!("CARGO_MANIFEST_DIR"));
    Song::open(path.as_ref()).map_err(|e| e.to_string()).unwrap()
}

fn stretch(data: &[f32]) -> Stretch {
    Stretch { data: data.into(), start: 0, len: data.len() }
}

/// A voice with one output sample per clock, so that what comes out can be read off directly.
/// The steps are smooth, but settled well before a sample of 200 clocks is half over.
struct Bench(Paula);

const HALF: usize = 32;

impl Bench {
    fn new() -> Self {
        let grade = super::Grade { step_taps: 2 * HALF, top_hz: 0.4 * PAULA_HZ, ..Quality::Live.grade(48_000) };
        Self(Paula::new(PAULA_HZ, &grade))
    }

    fn tick(&mut self, period: u16, volume: f32, action: Action, late: [f64; 2], n: usize) -> Vec<f32> {
        let mut out = vec![0.0; n];
        self.0.tick(&Regs { period, volume, action, late: [late[0], late[1], 0.0] }, n, |i, v| out[i] = v);
        out
    }
}

/// The value in the middle of each sample.
fn samples(x: &[f32], period: usize) -> Vec<f32> {
    x[HALF..].chunks(period).filter(|c| c.len() > period / 2).map(|c| (c[period / 2] * 128.0).round()).collect()
}

fn ramp(n: usize, from: i32) -> Vec<f32> {
    (0..n as i32).map(|i| (from + i) as f32 / 128.0).collect()
}

/// Steps were once added up instead of integrated, which made the treble up to 2.7 dB too strong.
#[test]
fn treble_is_as_strong_as_on_the_amiga() {
    for (rate, quality) in [(44_100.0, Quality::Live), (48_000.0, Quality::Live), (48_000.0, Quality::Best), (96_000.0, Quality::Best)] {
        let mut p = Paula::new(rate, &quality.grade(rate as u32));
        // One sample in 32 is up: all overtones start equal, and holding each sample takes a known part of them.
        let mut data = [0.0; 32];
        data[5] = 0.5;
        let (period, n) = (200.0, rate as usize);
        let hz = PAULA_HZ / period / 32.0;
        let mut x = vec![0.0; 2 * n];
        p.tick(&Regs { period: 200, volume: 1.0, action: Action::Swap(stretch(&data)), late: [0.0; 3] }, 2 * n, |i, v| x[i] = v);
        for k in [1.0, 4.0, 9.0, 18.0, 27.0, 30.0] {
            let (mut re, mut im, mut all) = (0.0, 0.0, 0.0);
            for (i, v) in x[n..].iter().enumerate() {
                let window = 1.0 - (2.0 * PI * i as f64 / n as f64).cos();
                let (sin, cos) = (2.0 * PI * k * hz * i as f64 / rate).sin_cos();
                (re, im, all) = (re + f64::from(*v) * window * cos, im + f64::from(*v) * window * sin, all + window);
            }
            let heard = (re * re + im * im).sqrt() / all;
            let held = PI * k / 32.0;
            let right = 0.5 / 32.0 * held.sin() / held;
            let off = 20.0 * (heard / right).log10();
            assert!(off.abs() < 0.05, "{quality:?} at {rate}: {:.0} Hz is {off:+.2} dB off", k * hz);
        }
    }
}

/// The chip gets one word per line of the picture. Below period 114 that is too few, and it repeats some.
#[test]
fn high_notes_repeat_words() {
    let words = |period: u16| {
        let mut b = Bench::new();
        let x = b.tick(period, 1.0, Action::Swap(stretch(&ramp(128, 0))), [0.0; 2], 400_000);
        let s = samples(&x, period.into());
        let again = s.chunks_exact(2).zip(s.chunks_exact(2).skip(1)).filter(|(a, b)| a == b).count();
        (again as f64, s.len() as f64 / 2.0)
    };
    for period in [114, 124, 200] {
        assert_eq!(words(period).0, 0.0, "period {period}");
    }
    for period in [103, 107, 113] {
        let (again, all) = words(period);
        // As many new words as there are lines, and the rest repeats.
        let right = all * (1.0 - 2.0 * f64::from(period) / 227.0);
        assert!((again - right).abs() < 2.0, "period {period}: {again} words again and not {right:.1}");
    }
}

/// Songs from trackers on a PC have notes above B-3 and below C-1 under the sign of ProTracker. Every mode plays them at their pitch, as
/// strong as the others, and Original without the words that the Amiga's chip would have to repeat.
#[test]
fn notes_beyond_three_octaves_are_heard_as_written() {
    // A note of ProTracker, and after four rows the one at this period: so many points for a turn, with one overtone or none.
    let song = |period: u16, turn: f64, overtone: f64| {
        let mut b = vec![0u8; crate::formats::pt::SIGNATURE + 4 + 1024];
        for (i, w) in [512u16, 64, 0, 512].into_iter().enumerate() {
            b[42 + 2 * i..][..2].copy_from_slice(&w.to_be_bytes());
        }
        b[950] = 1;
        b[1080..1084].copy_from_slice(b"M.K.");
        // The last one tells where it is from, for the highest could be any number.
        for (row, p) in [(0, 226), (4, period), (60, 107)] {
            b[1084 + 16 * row..][..4].copy_from_slice(&[(p >> 8) as u8, p as u8, 0x10, 0]);
        }
        let at = |i: i32, k: f64| (k * f64::from(i) / turn * 2.0 * PI).sin();
        b.extend((0..1024).map(|i| (60.0 * (at(i, 1.0) + if overtone > 0.0 { at(i, overtone) } else { 0.0 })).round() as i8 as u8));
        Song::load(&b).unwrap()
    };
    let o = Options { movement: false, variation: false, placed: false, ringing: false, room: 0.0, stage: super::Stage::Off, max_seconds: 1.2, ..Options::default() };
    // Every octave, and between them where a whole clock is far from the right pitch.
    for (up, period) in [(-24.0, 3424), (-12.0, 1712), (-3.0, 1018), (12.0, 428), (36.0, 107), (39.0, 90), (42.0, 76), (45.0, 64), (48.0, 53), (50.0, 48), (54.0, 38), (57.0, 32), (59.0, 28)] {
        // Low notes with a short turn, or they would be too deep to hear. In high ones the overtone lies above all that can be heard, up to
        // 49 kHz, and must not come back as a false tone.
        let (turn, overtone) = if up < 0.0 { (16.0, 0.0) } else { (64.0, if up > 49.0 { 25.0 } else { 0.0 }) };
        let right = PAULA_HZ / 856.0 * f64::exp2(up / 12.0) / turn;
        let song = song(period, turn, overtone);
        for mode in Mode::ALL {
            let x: Vec<f64> = super::render(&song, mode, &o).iter().map(|f| f64::from(f[0]) + f64::from(f[1])).collect();
            // The wave at a pitch, from a place on and for so long, and all that sounds there.
            let hann = |i: usize, n: usize| 1.0 - (2.0 * PI * i as f64 / n as f64).cos();
            let wave = |hz: f64, from: usize, n: usize| (0..n).fold([0.0; 2], |a, i| {
                let (sin, cos) = (2.0 * PI * hz * (from + i) as f64 / 48_000.0).sin_cos();
                [a[0] + x[from + i] * hann(i, n) * cos, a[1] + x[from + i] * hann(i, n) * sin]
            });
            // How far it gets ahead of the right one in eight turns, and then in an eighth of a second.
            let (from, mut hz) = (25_000, right);
            for n in [(8.0 * 48_000.0 / right) as usize, 6000] {
                let [a, b] = [wave(hz, from, n), wave(hz, from + n, n)];
                hz -= (b[1] * a[0] - b[0] * a[1]).atan2(a[0] * b[0] + a[1] * b[1]) / (2.0 * PI) * 48_000.0 / n as f64;
            }
            let cents = 1200.0 * (hz / right).log2();
            let (note, all) = (wave(hz, from, 6000), (0..6000).map(|i| (x[from + i] * hann(i, 6000)).powi(2)).sum::<f64>());
            let part = (note[0] * note[0] + note[1] * note[1]) * 3.0 / 6000.0 / all;
            println!("{period}: {mode:?} {cents:.1} cents off, {:.0} % of all that sounds", 100.0 * part);
            assert!(cents.abs() < 1200.0 * (1.0 + 0.13 / f64::from(period)).log2() + 1.0 && part > 0.8, "{mode:?} at {period}: {cents:.1} cents off, {:.0} % of all that sounds", 100.0 * part);
        }
    }
}

/// What follows a loop is settled when its last word begins, not when it ends.
#[test]
fn the_next_loop_is_chosen_one_word_ahead() {
    let turn = 8 * 200;
    // The new loop is set just before, or just after, the last two samples begin.
    for (at, right) in [(6 * 200 - 20, 50.0), (6 * 200 + 20, 0.0)] {
        let mut b = Bench::new();
        let mut x = b.tick(200, 1.0, Action::Swap(stretch(&ramp(8, 0))), [0.0; 2], turn);
        let set = at as f64 / turn as f64;
        x.extend(b.tick(200, 1.0, Action::Play { now: None, queued: None, then: Some(stretch(&ramp(8, 50))) }, [0.0, set], turn));
        x.extend(b.tick(200, 1.0, Action::Keep, [0.0; 2], 2 * turn));
        let s = samples(&x, 200);
        assert_eq!(s[8..16], [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0]);
        assert_eq!(s[16], right, "set at clock {at}");
        assert_eq!(s[24], 50.0);
    }
}

/// Until its loop is set, a short note repeats itself and not what was looped before it.
#[test]
fn a_new_note_forgets_the_old_loop() {
    let mut b = Bench::new();
    let n = 24 * 200;
    let mut x = b.tick(200, 1.0, Action::Swap(stretch(&ramp(8, 0))), [0.0; 2], n);
    x.extend(b.tick(200, 1.0, Action::Play { now: Some(stretch(&ramp(4, 60))), queued: None, then: Some(stretch(&ramp(4, 90))) }, [8.0 / 24.0, 16.0 / 24.0], n));
    let s = samples(&x, 200);
    // The last sample of the old note is held; then come two turns of the new one, one more since its last word had begun, and the loop.
    assert_eq!(s[24..32], [7.0; 8]);
    assert_eq!(s[32..40], [60.0, 61.0, 62.0, 63.0, 60.0, 61.0, 62.0, 63.0]);
    assert_eq!(s[44..48], [90.0, 91.0, 92.0, 93.0]);
}

/// The chip looks only between two samples whether a voice is on. A low note takes longer over those than
/// Future Composer switches it off for, so nothing starts over: the new sound follows when the old one ends.
#[test]
fn a_break_too_short_goes_unseen() {
    for (period, seen) in [(200, true), (1500, false)] {
        let mut b = Bench::new();
        let mut x = b.tick(period, 1.0, Action::Swap(stretch(&ramp(8, 0))), [0.0; 2], 21_400);
        // On again after 2400 clocks. The low note has begun two samples at 21,000.
        let note = stretch(&ramp(8, 60));
        x.extend(b.tick(period, 1.0, Action::Play { now: Some(note.clone()), queued: None, then: Some(note) }, [0.1, 0.2], 24_000));
        let s = samples(&x, period.into());
        if seen {
            assert_eq!(s[119..127], [60.0, 61.0, 62.0, 63.0, 64.0, 65.0, 66.0, 67.0]);
        } else {
            // Those were the last of a turn, and with them the next turn had been decided on.
            assert_eq!(s[14..26], [6.0, 7.0, 0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 60.0, 61.0]);
        }
    }
}

/// A voice that is switched off stays where it was, and is still turned up and down.
#[test]
fn a_voice_that_is_switched_off_holds_its_last_sample() {
    let mut b = Bench::new();
    let mut x = b.tick(200, 1.0, Action::Swap(stretch(&ramp(8, 8))), [0.0; 2], 24 * 200);
    x.extend(b.tick(200, 1.0, Action::Stop, [0.0; 2], 24 * 200));
    x.extend(b.tick(200, 0.5, Action::Keep, [0.0; 2], 24 * 200));
    let s = samples(&x, 200);
    assert_eq!(s[16..24], [8.0, 9.0, 10.0, 11.0, 12.0, 13.0, 14.0, 15.0]);
    assert!(s[24..26].iter().chain(&s[27..48]).all(|&v| v == s[30]), "{:?}", &s[24..48]);
    assert_eq!(s[50..70], [(s[30] / 2.0).round(); 20]);
}

/// The tempo command sets a timer that MusicLine does not use when it mixes eight voices.
#[test]
fn eight_voices_of_musicline_keep_their_tempo() {
    let Song::Ml(s) = song("torture8.ml") else { panic!() };
    let mut p = crate::formats::ml::Replayer::new(&s, 0);
    for t in 0..600 {
        p.tick();
        assert_eq!(p.tick_clocks(), 562 * 126, "tick {t}");
    }
}

#[test]
fn ticks_are_as_long_as_the_timers_make_them() {
    for (name, clocks) in [("demo4.aon", (591_149 / 125 + 1) * 15), ("demo8.aon", (1_773_447 / 125 + 1) * 5), ("demo8.ml", 562 * 126)] {
        let song = song(name);
        let mut f = front(&song, Mode::Original, &Quality::Live.grade(48_000), 0, 0);
        assert_eq!(f.advance(), Some(clocks), "{name}");
    }
}

/// A sound without a loop ends in one silent word, but the waves of the synth sound before it go on moving that loop.
#[test]
fn single_words_are_looped_too() {
    let Song::Aon(s) = song("torture3.aon") else { panic!() };
    let mut p = crate::formats::aon::Replayer::new(&s);
    let loops: Vec<_> = (0..134).map(|_| p.tick()[0].repeat).collect();
    let word = |wave, start| crate::formats::aon::Loop::To(crate::formats::aon::Segment { wave, start, len: 2 });
    assert_eq!(loops[131], word(s.waves.len() - 1, 0));
    assert_eq!(loops[132], word(0, 448));
}

/// Seconds at which the filter goes on or off, against what each original player did.
#[test]
fn songs_switch_the_filter() {
    for (name, first) in [("filter4.aon", false), ("filter8.aon", true), ("filter4.ml", false), ("filter8.ml", false), ("filter.mod", false)] {
        let song = song(name);
        let aon = name.ends_with("aon");
        let mut f = front(&song, Mode::Original, &Quality::Live.grade(48_000), 0, 0);
        let resting = super::Original::new(&song, &Quality::Live.grade(48_000), &Options::default(), &*f).filter;
        assert_eq!(resting, first, "{name} at the start");
        let mut changes = Vec::new();
        let (mut clocks, mut was) = (0, None);
        while (clocks as f64) < 3.8 * PAULA_HZ {
            let length = f.advance().unwrap();
            if f.filter() != was {
                was = f.filter();
                changes.push(((clocks as f64 / PAULA_HZ * 10.0).round() / 10.0, was.unwrap()));
            }
            clocks += length;
        }
        // Art of Noise counts the other way: E00 is on. It starts at 0.1 s.
        let right: Vec<_> = if aon { vec![(0.6, false), (1.1, true), (1.5, false), (2.5, true), (3.5, false)] } else { vec![(0.5, true), (1.0, false), (1.4, true), (2.4, false), (3.4, true)] };
        assert_eq!(changes, right, "{name}");
    }
}

/// The window has a lamp for it, which has to tell what is heard and not what the song asks for next.
#[test]
fn every_block_tells_whether_its_filter_is_on() {
    for (name, right) in [("filter.mod", [(0.5, true), (1.0, false), (1.4, true), (2.4, false), (3.4, true)]), ("filter4.aon", [(1.1, true), (1.5, false), (2.5, true), (3.5, false), (0.0, false)])] {
        let song = song(name);
        for mode in [Mode::Original, Mode::Clean, Mode::Enhanced] {
            let mut p = Player::new(&song, mode, &Options::default());
            let (mut block, mut was, mut changes) = (super::Block::default(), false, Vec::new());
            while p.time() < 3.8 {
                let begins = p.time();
                assert!(p.next_block(&mut block), "{name}");
                if std::mem::replace(&mut was, block.filter) != block.filter {
                    changes.push(((begins * 10.0).round() / 10.0, block.filter));
                }
            }
            let right: Vec<_> = right.into_iter().filter(|c| c.0 > 0.0).collect();
            assert_eq!(changes, right, "{name}, {mode:?}");
        }
    }
}

/// A sound that runs past the end of its wave goes on into the next one, as they lie in the Amiga's memory.
#[test]
fn sounds_run_on_into_the_next_wave() {
    let Song::Aon(s) = song("torture8.aon") else { panic!() };
    let mut p = crate::formats::aon::Replayer::new(&s);
    let found = (0..90).flat_map(|_| p.tick()).any(|v| matches!(v.repeat, crate::formats::aon::Loop::To(l) if l.start < s.waves[l.wave].len() && l.start + l.len > s.waves[l.wave].len()));
    assert!(found);
    let memory = s.waves.concat();
    for (i, w) in s.waves.iter().enumerate() {
        assert_eq!(memory[memory.len() - s.room[i]..][..w.len()], w[..]);
    }
}

/// Waves are packed without gaps, so many lie at odd addresses. The sound chip drops the lowest bit and
/// starts a byte early; found with a song from Modland where every second voice was shifted.
#[test]
fn sounds_at_odd_addresses_start_a_byte_early() {
    let song = song("odd.aon");
    let grade = Quality::Live.grade(48_000);
    let mut starts = [Mode::Original, Mode::Clean].map(|mode| {
        let mut f = super::aon_front::AonFront::new(match &song { Song::Aon(s) => s, _ => panic!() }, mode, &grade);
        let mut starts = Vec::new();
        for _ in 0..600 {
            f.advance();
            starts.extend(f.regs().into_iter().filter_map(|r| if let super::front::Action::Play { now: Some(s), .. } = r.action { Some(s).filter(|s| s.start + s.len < s.data.len()).map(|s| s.start) } else { None }));
        }
        starts
    });
    let clean = starts[1].split_off(0);
    assert!(clean.iter().filter(|&s| s % 2 == 1).count() > 10);
    assert_eq!(starts[0], clean.iter().map(|s| s & !1).collect::<Vec<_>>());
}

/// A sample offset past the end of the sound starts silence. It once let the old note go on instead.
#[test]
fn starting_past_the_end_cuts_the_old_note_off() {
    let Song::Aon(s) = song("torture8.aon") else { panic!() };
    let mut p = crate::formats::aon::Replayer::new(&s);
    let ticks: Vec<_> = (0..312).map(|_| p.tick()[4]).collect();
    let word = crate::formats::aon::Segment { wave: s.waves.len() - 1, start: 0, len: 2 };
    assert_eq!(ticks[311].trigger, Some(word));
    assert_eq!(s.waves[word.wave], [0, 0]);
}

/// Songs that jump back into themselves start over there. They once played for ever.
#[test]
fn songs_that_jump_back_come_to_an_end() {
    let data = std::fs::read(format!("{}/testdata/jumps.aon", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let song = Song::load(&data).unwrap();
    // Three patterns, and the last one goes back to the second.
    let seconds = super::length(&song, 0, 600.0);
    assert!((seconds - 3.0 * 64.0 * 0.12).abs() < 0.2, "{seconds}");
    let (mut p, mut block) = (Player::new(&song, Mode::Original, &Options::default()), super::Block::default());
    while p.next_block(&mut block) {}
    assert!((p.time() - seconds - super::FADE).abs() < 0.2, "{}", p.time());
}

/// Some songs have tunes for four voices and tunes for eight. Each is played its own way.
#[test]
fn each_tune_has_its_own_number_of_voices() {
    let song = song("mixed.ml");
    assert_eq!([0, 1].map(|t| (song.channels(t), front(&song, Mode::Original, &Quality::Live.grade(48_000), t, 0).mixer().is_some())), [(4, false), (8, true)]);
}

/// Movement is for Enhanced alone, and only once a note has stood still for a while.
#[test]
fn only_long_notes_in_enhanced_move() {
    let play = |mode, movement| {
        let song = song("demo4.ml");
        super::render(&song, mode, &Options { movement, max_seconds: 3.0, ..Options::default() })
    };
    for mode in [Mode::Original, Mode::Clean] {
        assert!(play(mode, true) == play(mode, false), "{mode:?}");
    }
    use crate::formats::ahx;
    let wave = ahx::WaveSel { shape: ahx::Shape::Sawtooth, wavelength: 5, filter: 32, duty: 0, noise_at: 0 };
    let held = |movement| super::steady_tone(wave, 428, Mode::Enhanced, &Options { movement, stage: super::Stage::Off, ..Options::default() }, 48_000);
    let (with, without) = (held(true), held(false));
    let power = |x: &[f32]| x.iter().map(|v| f64::from(v * v)).sum::<f64>();
    let moved = with.iter().zip(&without).map(|(a, b)| a - b).collect::<Vec<_>>();
    let far = 10.0 * (power(&moved) / power(&without)).log10();
    let louder = 10.0 * (power(&with) / power(&without)).log10();
    assert!((-30.0..-6.0).contains(&far) && louder.abs() < 0.3, "{far} {louder}");
}

/// A module that plays one sample once. Its length, its volume, where its loop begins and how long that is, all but the
/// volume in words.
fn one_sample(about: [u16; 4], points: impl Iterator<Item = f64>) -> Song {
    let mut b = vec![0u8; 20 + 31 * 30];
    let words = |b: &mut Vec<u8>, at: usize, v: [u16; 4]| for (i, w) in v.into_iter().enumerate() {
        b[at + 2 * i..][..2].copy_from_slice(&w.to_be_bytes());
    };
    words(&mut b, 20 + 22, about);
    b.extend([1, 127]);
    b.extend([0; 128]);
    b.extend(b"M.K.");
    let mut notes = [0u8; 1024];
    // Sample 1 at period 428, once.
    notes[..4].copy_from_slice(&[0x01, 0xac, 0x10, 0]);
    b.extend(notes);
    b.extend(points.map(|v| v.round() as i8 as u8));
    Song::load(&b).unwrap()
}

/// Its loop clicks once each time it goes round.
fn clicking() -> Song {
    one_sample([3000, 64, 1000, 2000], (0..6000).map(|i| (f64::from(i) * std::f64::consts::TAU * 80.4 / 4000.0).sin() * 100.0))
}

/// Three notes of ten overtones with hiss 19 dB below them, in a loop of two thirds of a second.
fn hissing() -> Song {
    let mut n = 1u32;
    one_sample([3000, 64, 0, 3000], (0..6000).map(move |i| {
        n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let tones: f64 = (1..=10).flat_map(|h| [160, 202, 240].map(|f| (f64::from(h * f * i % 6000) / 6000.0 * std::f64::consts::TAU).sin() / f64::from(h))).sum();
        25.0 * tones + 7.0 * f64::from(n as i32) / f64::from(i32::MAX)
    }))
}

/// Five tones that sway, in a loop of 0.7 seconds where none of them has turned whole times.
fn stuttering() -> Song {
    one_sample([3000, 64, 0, 3000], (0..6000).map(|i| {
        let t = f64::from(i) / 8287.0;
        [220.3, 277.9, 330.1, 441.7, 661.2].iter().enumerate().map(|(k, hz)| (std::f64::consts::TAU * hz * t + 0.3 * (13.0 * t + k as f64).sin()).sin() * 60.0 / (k + 2) as f64).sum::<f64>()
    }))
}

/// A drum of a quarter of a second, that stops when it has only fallen by 18 dB.
fn cut_short() -> Song {
    one_sample([1000, 64, 0, 1], (0..2000).map(|i| f64::from(i) / 2000.0).map(|t| (t * std::f64::consts::TAU * 40.0).sin() * 120.0 * 10f64.powf(-0.9 * t)))
}

/// A sound from the first sample disk.
fn famous() -> Song {
    let points = super::rebuilt::tests::famous();
    one_sample([points.len() as u16 / 2, 64, 0, 1], points.into_iter().map(|v| f64::from(v) * 128.0))
}

/// A module of one tone and one voice, that plays a tune on every fourth row and its echo three rows later.
fn echoing() -> Song {
    let mut b = vec![0u8; 20 + 31 * 30];
    for (i, w) in [1000u16, 64, 0, 1000].into_iter().enumerate() {
        b[20 + 22 + 2 * i..][..2].copy_from_slice(&w.to_be_bytes());
    }
    b.extend([1, 127]);
    b.extend([0; 128]);
    b.extend(b"M.K.");
    let mut notes = [0u8; 1024];
    const TUNE: [u16; 5] = [428, 381, 339, 285, 320];
    for n in 0..16 {
        let [high, low] = TUNE[n % TUNE.len()].to_be_bytes();
        notes[n * 4 * 16..][..4].copy_from_slice(&[high, low, 0x1c, 64]);
        notes[(n * 4 + 3) * 16..][..4].copy_from_slice(&[high, low, 0x1c, 20]);
    }
    b.extend(notes);
    b.extend((0..2000).map(|i| (f64::from(i % 40) / 40.0 * 200.0 - 100.0) as i8 as u8));
    Song::load(&b).unwrap()
}

/// How fast the samples of a song are played, whichever way its player keeps them.
#[test]
fn the_rates_of_the_samples_are_told() {
    // One note at period 428, and a tune.
    let (one, tune) = (super::analyse(&famous(), 0).sounds.rates, super::analyse(&echoing(), 0).sounds.rates);
    let hz = |period: f32| super::PAULA_HZ as f32 / period;
    println!("{one:?} {tune:?}");
    assert!(one.iter().all(|r| (r / hz(428.0) - 1.0).abs() < 1e-3) && (tune[0] / hz(428.0) - 1.0).abs() < 1e-3 && (tune[1] / hz(285.0) - 1.0).abs() < 1e-3);
    use super::sounds::{Kind, sounds};
    for (name, kinds) in [("demo.mod", &[Kind::Samples][..]), ("demo.xm", &[Kind::Samples]), ("demo.s3m", &[Kind::Samples, Kind::Both]), ("demo.it", &[Kind::Samples]), ("demo4.aon", &[Kind::Synths, Kind::Both]), ("demo4.ml", &[Kind::Synths, Kind::Both]), ("mixed.ml", &[Kind::Synths, Kind::Both]), ("demo.fc", &[Kind::Synths, Kind::Both]), ("demo.tfx", &[Kind::Both, Kind::Samples]), ("demo.ahx", &[Kind::Synths]), ("atari.tfx", &[Kind::Synths])] {
        let song = song(name);
        let (now, all) = (super::analyse(&song, 0).sounds, sounds(&song, 0, 600.0));
        println!("{name}: {now:?}, all of it {all:?}");
        for s in [now, all] {
            let rates = s.rates;
            // Nothing in a sample is higher than half the rate at which it is read, give or take the width of a band.
            assert!((s.top > 100.0) == (rates[1] > 0.0) && s.top <= rates[1] * 0.56, "{name}: {}", s.top);
            assert!(kinds.contains(&s.kind(false).unwrap()) && (rates == [0.0; 2] || rates[0] > 1000.0 && rates[0] <= rates[1] && rates[1] < 100_000.0), "{name}");
        }
        assert!(all.rates[1] >= now.rates[1] && (all.synths || !now.synths));
    }
}

/// The parts of Enhanced that can be chosen one by one do what they say, and nothing at all to the other modes.
#[test]
fn what_can_be_turned_off_is_for_enhanced_alone() {
    let none = Options { movement: false, variation: false, placed: false, clean_loops: false, less_hiss: false, full_tails: false, ringing: false, max_seconds: 3.0, ..Options::default() };
    let songs = [song("demo.s3m"), clicking(), song("demo.mod"), echoing(), hissing(), cut_short(), famous(), stuttering()];
    let chairs = super::analyse(&songs[2], 0).chairs;
    let written = super::analyse(&songs[3], 0).written;
    assert_eq!(super::written::count(&songs[3], 0, written), [32, 16]);
    for (s, choices) in [(0, [Options { variation: true, ..none }, Options { placed: true, ..none }]), (1, [Options { clean_loops: true, ..none }, none]), (2, [Options { chairs, ..none }, none]), (3, [Options { written, ..none }, none]), (4, [Options { less_hiss: true, ..none }, none]), (5, [Options { full_tails: true, ..none }, none]), (6, [Options { rebuilt: true, ..none }, none]), (7, [Options { flowing_loops: true, ..none }, none])] {
        for mode in Mode::ALL {
            let plain = super::render(&songs[s], mode, &none);
            for (i, o) in choices.iter().enumerate() {
                let new = super::render(&songs[s], mode, o);
                assert!(new.len() == plain.len() && (new == plain) == (mode != Mode::Enhanced || s > 0 && i == 1), "{mode:?} {s} {i}");
                let power = |x: &[[f32; 2]]| x.iter().flatten().map(|v| f64::from(v * v)).sum::<f64>();
                let louder = 10.0 * (power(&new) / power(&plain)).log10();
                // A synthesizer lets go of a low note sooner than a slow sample ends.
                assert!(louder.abs() < if s == 6 { 1.0 } else { 0.3 }, "{louder} dB louder {s} {i}");
            }
        }
    }
    // The clicks are gone. Neither room nor stage, so that they stand alone.
    let bend = |clean_loops| {
        let x = super::render(&songs[1], Mode::Enhanced, &Options { clean_loops, room: 0.0, stage: super::Stage::Off, ..none });
        x[24_000..].windows(3).map(|w| (w[0][0] - 2.0 * w[1][0] + w[2][0]).abs()).fold(0.0, f32::max)
    };
    let (before, after) = (bend(false), bend(true));
    assert!(after < before * 0.4, "{before} {after}");
    // A drum that stopped goes on, softer and softer.
    let drum = |full_tails| {
        let x = super::render(&songs[5], Mode::Enhanced, &Options { full_tails, room: 0.0, stage: super::Stage::Off, ..none });
        [0.21, 0.25, 0.4, 2.5].map(|t| 10.0 * (x[(t * 48_000.0) as usize..][..960].iter().map(|f| f64::from(f[0]).powi(2)).sum::<f64>() / 960.0 + 1e-12).log10())
    };
    let (was, is) = (drum(false), drum(true));
    println!("{was:.1?} {is:.1?}");
    assert!((was[0] - is[0]).abs() < 0.5 && was[1] < was[0] - 20.0 && is[1] > is[0] - 12.0 && is[2] < is[1] - 5.0 && is[3] < -80.0, "{was:?} {is:?}");
    // And so is much of the hiss between the tones. A tone above the last of them is nothing else, and there it stays.
    let hiss = |less_hiss| {
        let x = super::render(&songs[4], Mode::Enhanced, &Options { less_hiss, room: 0.0, stage: super::Stage::Off, ..none });
        let mut a: Vec<(f64, f64)> = (0..65_536).map(|i| (f64::from(x[24_000 + i][0]) * (i as f64 / 65_536.0 * std::f64::consts::PI).sin().powi(2), 0.0)).collect();
        super::dsp::fft(&mut a, false);
        // What turns once in the loop is at this place, and so each tone is at so many times that.
        let once = 8287.0 / 6000.0 * 65_536.0 / 48_000.0;
        let tone = |k: usize| [160.0, 202.0, 240.0].iter().any(|f| (1..=10).any(|h| (k as f64 - f64::from(h) * f * once).abs() < 8.0));
        [300..3000, 4850..5300].map(|all| 10.0 * all.filter(|k| !tone(*k)).map(|k| a[k].0 * a[k].0 + a[k].1 * a[k].1).sum::<f64>().log10())
    };
    let (before, after) = (hiss(false), hiss(true));
    let less: [f64; 2] = std::array::from_fn(|i| before[i] - after[i]);
    println!("{less:.1?} dB less hiss");
    assert!((3.0..12.0).contains(&less[0]) && less[1].abs() < 1.5, "{less:?}");
}

#[derive(Clone, Copy, PartialEq)]
enum Drum {
    Hiss,
    /// It grows louder again before it is over.
    Swells,
    /// It has a pitch, always the same.
    Bell,
    /// And it plays a melody.
    Tune,
}

/// A module where a drum begins on every eighth row, and a tone takes its voice one row later if `taken`.
fn drumming(taken: bool, drum: Drum) -> Song {
    let mut b = vec![0u8; 20 + 31 * 30];
    for (sample, words) in [[2000u16, 64, 0, 1], [1000, 24, 0, 1000]].into_iter().enumerate() {
        for (i, w) in words.into_iter().enumerate() {
            b[20 + 30 * sample + 22 + 2 * i..][..2].copy_from_slice(&w.to_be_bytes());
        }
    }
    b.extend([1, 127]);
    b.extend([0; 128]);
    b.extend(b"M.K.");
    let mut notes = [0u8; 1024];
    let note = |period: u16, what: u8| [(period >> 8) as u8, period as u8, what, 0];
    for (n, tune) in [428, 381, 340, 320, 428, 285, 254, 340].into_iter().enumerate() {
        notes[n * 8 * 16..][..4].copy_from_slice(&note(if drum == Drum::Tune { tune } else { 428 }, 0x10));
        if taken {
            notes[(n * 8 + 1) * 16..][..4].copy_from_slice(&note(428, 0x20));
        }
    }
    b.extend(notes);
    let mut chance = 1u32;
    b.extend((0..4000).map(|i| {
        chance = chance.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let falls = (-f64::from(i) / 900.0).exp() + if drum == Drum::Swells && i > 2500 { 0.6 } else { 0.0 };
        let sound = if matches!(drum, Drum::Hiss | Drum::Swells) { f64::from((chance >> 24) as u8 as i8) } else { (f64::from(i) * std::f64::consts::TAU / 4.6).sin() * 120.0 };
        (if i < 2 { 0.0 } else { sound * falls.min(1.0) }) as i8 as u8
    }));
    b.extend((0..2000).map(|i| ((f64::from(i) * std::f64::consts::TAU / 40.0).sin() * 100.0) as i8 as u8));
    Song::load(&b).unwrap()
}

/// A drum dies away in Enhanced though something else takes its voice, as loud as if nothing had. Only in Enhanced, only if
/// it does die away, and only if that is wanted.
#[test]
fn drums_ring_out() {
    let o = Options { movement: false, variation: false, placed: false, clean_loops: false, less_hiss: false, full_tails: false, ringing: false, room: 0.0, max_seconds: 3.0, ..Options::default() };
    let play = |song: &Song, mode, ringing| super::render(song, mode, &Options { ringing, ..o });
    // The hiss while the tone is heard: a tenth of a second after it began, and for as long.
    let hiss = |x: &[[f32; 2]]| {
        let power = |from: usize| x[from + 10_560..from + 15_360].windows(3).map(|w| f64::from(w[0][0] - 2.0 * w[1][0] + w[2][0]).powi(2)).sum::<f64>();
        10.0 * (0..3).map(|n| power(n * 46_080)).sum::<f64>().log10()
    };
    for drum in [Drum::Hiss, Drum::Bell] {
        let song = drumming(true, drum);
        let struck = super::analyse(&song, 0).struck;
        for mode in [Mode::Original, Mode::Clean] {
            assert!(play(&song, mode, true) == play(&song, mode, false), "{mode:?}");
        }
        let on = super::render(&song, Mode::Enhanced, &Options { ringing: true, struck, ..o });
        let (off, on, alone) = (hiss(&play(&song, Mode::Enhanced, false)), hiss(&on), hiss(&play(&drumming(false, drum), Mode::Enhanced, false)));
        println!("{off:.1} dB of treble without, {on:.1} with, {alone:.1} when nothing takes the voice");
        assert!(on > off + 8.0 && (on - alone).abs() < 2.0, "{off} {on} {alone}");
    }
    // What grows louder again is none, and what plays a melody neither.
    for drum in [Drum::Swells, Drum::Tune] {
        let song = drumming(true, drum);
        let struck = super::analyse(&song, 0).struck;
        assert!(super::render(&song, Mode::Enhanced, &Options { ringing: true, struck, ..o }) == play(&song, Mode::Enhanced, false));
    }
}

/// Jumping into a song sounds the same as having listened that far.
#[test]
fn seeking_changes_nothing() {
    for name in ["demo4.aon", "demo8.aon", "demo4.ml", "demo8.ml", "demo.fc", "demo.tfx", "seven.tfx", "atari.tfx", "demo.mod", "demo.ahx", "demo.it", "demo.xm", "demo.s3m", "fm.s3m"] {
        let song = song(name);
        let o = Options::default();
        let play = |to: f64, from: f64| {
            let (mut p, mut block, mut out) = (Player::new(&song, Mode::Original, &o), super::Block::default(), Vec::new());
            if from > 0.0 {
                p.seek(from);
            }
            let start = (p.time() * 48_000.0).round() as usize;
            while p.time() < to && p.next_block(&mut block) {
                out.extend_from_slice(&block.frames);
            }
            (start, out)
        };
        let (_, whole) = play(6.0, 0.0);
        let (start, part) = play(6.0, 4.0);
        // The capacitors at the sockets take a while to settle.
        let skip = 36_000;
        let (mut wrong, mut all) = (0.0, 0.0);
        for (a, b) in whole[start + skip..].iter().zip(&part[skip..]) {
            wrong += (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2);
            all += a[0].powi(2) + a[1].powi(2);
        }
        let db = 10.0 * (wrong / all).log10();
        assert!(db < -50.0, "{name}: {db:.1} dB apart");
    }
}

/// The notes of rebuilt synths that sound on after a jump are the same as if one had listened that far. They are not made
/// until then, and all others not at all.
#[test]
fn seeking_finds_rebuilt_notes_in_the_middle() {
    let dry = Options { room: 0.0, movement: false, variation: false, ringing: false, ..Options::default() };
    let mut tried = 0;
    for name in ["demo.mod", "demo.xm", "demo.it", "demo.s3m", "demo8.aon", "demo8.ml", "eight.mod", "star.mod"] {
        let song = song(name);
        let a = super::analyse(&song, 0);
        for fuller in [false, true] {
            let o = Options { rebuilt: true, fuller, usual: a.usual, struck: a.struck, ..dry };
            let play = |from: f64, o: &Options| {
                let (mut p, mut block, mut out) = (Player::new(&song, Mode::Enhanced, o), super::Block::default(), Vec::new());
                p.seek(from);
                let start = p.frame();
                while p.time() < from.max(3.0) + 1.0 && p.next_block(&mut block) {
                    out.extend(block.frames.iter().map(|f| f[0] + f[1]));
                }
                (start, out)
            };
            let apart = |a: &[f32], b: &[f32]| {
                let (wrong, all) = a.iter().zip(b).fold((0.0, 1e-9), |(w, s), (a, b)| (w + (a - b).powi(2), s + a * a));
                10.0 * (wrong / all).log10()
            };
            // The first moment settles, and what follows soon begins anew.
            let part = 9_600..38_400;
            let mut off = [0.0; 2];
            for (off, o) in off.iter_mut().zip([&o, &dry]) {
                let (whole, (start, there)) = (play(0.0, o).1, play(3.0, o));
                *off = apart(&whole[start..][part.clone()], &there[part.clone()]);
            }
            let differs = apart(&play(3.0, &dry).1[part.clone()], &play(3.0, &o).1[part.clone()]);
            println!("{name}, fuller {fuller}: {:.1} dB apart after a jump, {:.1} without; rebuilt itself changes {differs:.1}", off[0], off[1]);
            if differs > -40.0 {
                tried += 1;
                assert!(off[0] < (off[1] + 3.0).max(-30.0), "{name}: {off:?}");
            }
        }
    }
    assert!(tried > 3, "{tried}");
}

/// Where parts are found: SONGS=file;file;...
#[test]
#[ignore]
fn where_parts_begin() {
    let names = std::env::var("SONGS").unwrap();
    std::thread::scope(|s| for path in names.split(';') {
        s.spawn(move || {
            let song = Song::open(std::path::Path::new(path)).unwrap();
            let (seconds, a) = super::measure(&song, 0);
            let parts: Vec<String> = a.sections.iter().map(|s| format!("{}:{:02}", s as u32 / 60, s as u32 % 60)).collect();
            println!("{:4.0} s, {:2} parts: {} - {}", seconds, parts.len(), path.rsplit('/').next().unwrap(), parts.join(" "));
        });
    });
}

/// How long it takes to jump, with all enhancements and without one of them: SONG=file FROM=seconds.
#[test]
#[ignore]
fn how_long_a_jump_takes() {
    let song = Song::open(std::path::Path::new(&std::env::var("SONG").unwrap())).unwrap();
    let from: f64 = std::env::var("FROM").unwrap().parse().unwrap();
    let a = super::analyse(&song, 0);
    let all = Options { tone: a.tone, chairs: a.chairs, written: a.written, struck: a.struck, usual: a.usual, level: a.level, movement: true, variation: true, placed: true, ringing: true, full_tails: true, clean_loops: true, flowing_loops: true, less_hiss: true, rebuilt: true, ..Options::default() };
    let go = |name: &str, o: Options| {
        for _ in 0..2 {
            let begun = std::time::Instant::now();
            let mut p = Player::new(&song, Mode::Enhanced, &o);
            let made = begun.elapsed().as_secs_f64();
            p.seek(from);
            let there = begun.elapsed().as_secs_f64();
            let mut block = super::Block::default();
            while p.time() < from + 1.0 && p.next_block(&mut block) {}
            println!("{name}: ready {made:.2} s, there {there:.2} s, one more second {:.2} s", begun.elapsed().as_secs_f64() - there);
        }
    };
    go("nothing", Options { variation: false, movement: false, placed: false, ringing: false, full_tails: false, clean_loops: false, less_hiss: false, rebuilt: false, ..Options::default() });
    go("without rebuilt", Options { rebuilt: false, ..all });
    go("without varied", Options { variation: false, ..all });
    go("without ringing", Options { ringing: false, ..all });
    go("without movement", Options { movement: false, ..all });
    go("all", all);
}

/// Nor does it move anybody from the place that the song gave them.
#[test]
fn seeking_finds_everybody_in_their_places() {
    // Without what goes on for long after a note.
    let dry = Options { room: 0.0, movement: false, variation: false, strings: 0.0, body: 0.0, stage: super::Stage::Off, ..Options::default() };
    for name in ["demo8.aon", "demo8.ml", "demo.fc", "demo.tfx", "demo.mod", "demo.ahx", "demo.it", "demo.xm", "demo.s3m"] {
        let song = song(name);
        let play = |from: f64, o: &Options| {
            let (mut p, mut block, mut out) = (Player::new(&song, Mode::Enhanced, o), super::Block::default(), Vec::new());
            p.seek(from);
            let start = (p.time() * 48_000.0).round() as usize;
            while p.time() < 6.0 && p.next_block(&mut block) {
                out.extend_from_slice(&block.frames);
            }
            (start, out)
        };
        // How much stronger the right side is, a tenth of a second at a time, in dB.
        let lean = |x: &[[f32; 2]]| {
            let side = |s: usize| x.iter().map(|x| x[s] * x[s]).sum::<f32>() + 1e-6;
            10.0 * (side(1) / side(0)).log10()
        };
        let off = |o: &Options| {
            let ((_, whole), (start, part)) = (play(0.0, o), play(4.0, o));
            whole[start + 24_000..].chunks_exact(4800).zip(part[24_000..].chunks_exact(4800)).map(|(a, b)| (lean(a) - lean(b)).abs()).fold(0.0, f32::max)
        };
        let o = Options { chairs: super::analyse(&song, 0).chairs, ..dry };
        assert!(!o.chairs.none(), "{name}");
        // The first notes after a jump are not quite the same without places either.
        let (with, without) = (off(&o), off(&dry));
        assert!(with < without + 0.2, "{name}: {with} dB, and {without} dB without places");
    }
}

/// Nor does it in the seconds when a song that goes round is being faded out.
#[test]
fn jumping_into_the_fade_goes_on_fading() {
    let song = song("demo.mod");
    let o = Options { max_seconds: 6.0, ..Options::default() };
    let play = |from: f64| {
        let (mut p, mut block, mut out) = (Player::new(&song, Mode::Original, &o), super::Block::default(), Vec::new());
        p.seek(from);
        let start = p.frame();
        while p.next_block(&mut block) {
            out.extend_from_slice(&block.frames);
        }
        (start, out)
    };
    let (_, whole) = play(0.0);
    let (start, part) = play(8.0);
    assert!(whole.len() - start - part.len() < 2, "{} and {} from {start}", whole.len(), part.len());
    let skip = 36_000;
    let off = whole[start + skip..].iter().zip(&part[skip..]).map(|(a, b)| (a[0] - b[0]).abs()).fold(0.0, f32::max);
    assert!(off < 0.003, "{off}");
}

struct Digest(u64);

impl Digest {
    fn add(&mut self, v: u64) {
        self.0 = (self.0 ^ v).wrapping_mul(0x0100_0000_01b3).rotate_left(23);
    }

    fn stretch(&mut self, s: &Option<Stretch>) {
        let Some(s) = s else { return self.add(1) };
        self.add(s.len as u64);
        s.data[s.start..s.start + s.len].iter().for_each(|v| self.add((v * 128.0) as i64 as u64));
    }
}

/// Every period, volume, wave and mixed sample of these songs has been compared with the original players.
/// If a change here is meant, compare again with the scripts before writing down the new numbers.
#[test]
fn the_chip_gets_the_same_numbers() {
    let right: [(&str, u64); 64] = [
        ("demo.ahx", 0xae73b9abbfe00eb5),
        ("jumps.ahx", 0x8381fefc3c622497),
        ("waves.ahx", 0x2ece4d4c10ec2d2a),
        ("torture1.ahx", 0x001559ce93f5ec12),
        ("torture2.ahx", 0xbde87503b1f42da7),
        ("torture3.ahx", 0x321be8bb0fad0b90),
        ("demo4.aon", 0x673d479ef39e73c6),
        ("demo8.aon", 0xdff4baa2f5f8d684),
        ("torture1.aon", 0xa5ae985ec0a590a0),
        ("torture2.aon", 0xfc3da8720fb44139),
        ("torture3.aon", 0xf70df1f4372953c3),
        ("torture8.aon", 0x97a308829750a4ef),
        ("odd.aon", 0x6c774f56007ab60e),
        ("demo4.ml", 0xe9b94f7078718c9b),
        ("demo8.ml", 0x0ab4a7d6761908a7),
        ("torture1.ml", 0xe46aeebac82b4653),
        ("torture2.ml", 0xa3c857171f65fb51),
        ("torture3.ml", 0x7905dfd42e2069ed),
        ("torture8.ml", 0xf9880c42f341bb22),
        ("filter8.ml", 0x470a54ee569845ad),
        ("demo.fc", 0x8ecd51f244ab67b6),
        ("torture1.fc", 0xea32dd4300024eac),
        ("torture2.fc", 0x65b79b639635e084),
        ("torture3.fc", 0x0566819c31bfb948),
        ("torture1.smod", 0x8bd2728b80de95c6),
        ("torture2.smod", 0x1e7b1ad828cb8c4c),
        ("torture3.smod", 0xd4877aa607d11a65),
        ("demo.tfx", 0xbb1e77f302a3c532),
        ("seven.tfx", 0x44d4a46a9882bdbc),
        ("torture1.tfx", 0xc32dcdc4b6162997),
        ("torture2.tfx", 0xf963d5d83be78e27),
        ("torture3.tfx", 0x2bad709a0faee83e),
        ("torture4.tfx", 0x20108b4c86d2e45e),
        ("torture5.tfx", 0x9ce15da8450fa308),
        ("torture7.tfx", 0x282a98e5569fe231),
        ("torture8.tfx", 0x21ac4ab830d7e1e8),
        ("demo.mod", 0x20f0caff41a81a1e),
        ("torture1.mod", 0x1ac88d70d3d8b1e1),
        ("torture2.mod", 0xd953907d50991482),
        ("torture3.mod", 0x8d1e093ca6932839),
        ("torture4.mod", 0xdcd22d4dbde7ba97),
        ("star.mod", 0x88b47fa71be54e0e),
        ("atari.tfx", 0xb72cb4126953b0c7),
        ("torture9.tfx", 0x161f05c3d59de4a5),
        ("demo.it", 0xb0787eed94369172),
        ("torture1.it", 0x8319a0ca9d5cfd1d),
        ("torture2.it", 0x777be71ec43926e7),
        ("torture3.it", 0xdae7ca1fdf479b53),
        ("torture4.it", 0x7ee44a0d2ad0d1b0),
        ("torture5.it", 0x1c9bfb7d3f0e55ae),
        ("outside.it", 0xbdc6f59ab1104183),
        // Not compared: whoever plays only the left side of a sample plays this like any other.
        ("stereo.it", 0x8ee2f43b489a0e99),
        ("demo.xm", 0x091cf08241d7b50c),
        ("torture1.xm", 0x7aee89c038451c7a),
        ("torture2.xm", 0xac854af3ed4f43ed),
        ("torture3.xm", 0xe12643aa5a5082f1),
        ("torture4.xm", 0x11c619f149457432),
        ("eight.mod", 0xfa8a5526333f0e46),
        ("demo.s3m", 0xf20fd0a613d846f4),
        ("fm.s3m", 0x265c8281768bb8ec),
        ("torture1.s3m", 0x997c43d8e9529fbd),
        ("torture2.s3m", 0xf1cdf6942d49f207),
        ("torture3.s3m", 0x47d8aabfe0677dc0),
        ("torture4.s3m", 0x3190cc621a58d510),
    ];
    let found = right.map(|(name, _)| {
        let song = song(name);
        let mut f = front(&song, Mode::Original, &Quality::Live.grade(48_000), 0, 0);
        let mut d = Digest(0xcbf2_9ce4_8422_2325);
        for _ in 0..1150 {
            let Some(clocks) = f.advance() else { break };
            d.add(clocks);
            if let Some((frames, _)) = f.finished() {
                frames.iter().for_each(|f| d.add(u64::from(f[0] as u16) << 16 | u64::from(f[1] as u16)));
                f.synth().into_iter().flatten().for_each(|v| d.add(*v as u64));
                continue;
            }
            if f.exact() {
                for (at, level) in f.levels().iter().flatten() {
                    d.add(*at);
                    // The volumes of the Atari's chip are powers, whose last digits are up to the computer.
                    d.add(if song.atari() { (level * 4096.0).round() as u64 } else { level.to_bits().into() });
                }
                continue;
            }
            if f.mixer().is_some() {
                f.mixed().iter().flatten().for_each(|v| d.add(v.to_bits().into()));
                continue;
            }
            for r in f.regs() {
                d.add(r.period.into());
                d.add((r.volume * 64.0) as u64);
                match &r.action {
                    Action::Keep => d.add(2),
                    Action::Stop => d.add(4),
                    Action::Swap(s) => d.stretch(&Some(s.clone())),
                    Action::Play { now, queued, then } => [now, queued, then].iter().for_each(|s| d.stretch(s)),
                }
            }
        }
        (name, d.0)
    });
    assert_eq!(found, right);
}

/// Songs with random damage, all the way to sound. The players have tests of their own that go through many
/// more, but a real song once got past those and stopped the program where its waves were looked up.
#[test]
fn damaged_songs_never_stop_the_program() {
    std::thread::scope(|t| for name in ["torture2.ahx", "torture1.aon", "torture8.aon", "torture1.ml", "torture8.ml", "torture1.fc", "torture1.smod", "torture1.tfx", "torture4.tfx", "torture7.tfx", "torture9.tfx", "torture1.mod", "torture4.mod", "torture1.it", "torture3.it", "torture4.it", "torture1.xm", "torture3.xm", "eight.mod", "torture1.s3m", "torture3.s3m", "torture4.s3m"] {
        // The name says which song it was if one stops.
        let all = std::thread::Builder::new().name(name.into());
        all.spawn_scoped(t, move || {
            let mut seed = 7u32;
            let mut random = move |below: usize| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (seed >> 8) as usize % below
            };
            let good = std::fs::read(format!("{}/testdata/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
            let mut played = 0;
            for round in 0..100 {
                let mut b = good.clone();
                for _ in 0..1 + random(30) {
                    let at = 4 + random(b.len() - 4);
                    b[at] = random(256) as u8;
                }
                if round % 6 == 0 {
                    b.truncate(random(good.len()));
                }
                let Ok(song) = Song::load(&b) else { continue };
                played += 1;
                let (mode, seconds) = [(Mode::Original, 8.0), (Mode::Original, 8.0), (Mode::Clean, 2.0), (Mode::Enhanced, 1.0)][round % 4];
                let (mut p, mut block) = (Player::new(&song, mode, &Options { subsong: random(3), less_hiss: true, full_tails: true, rebuilt: true, fuller: true, ..Options::default() }), super::Block::default());
                let mut ticks = 0;
                while p.time() < seconds && p.next_block(&mut block) {
                    ticks += 1;
                    assert!(ticks < 40_000, "{name} round {round} stands still");
                    assert!(block.frames.iter().flatten().all(|v| v.is_finite()), "{name} round {round} {mode:?}");
                }
            }
            assert!(played > 25, "only {played} of {name} still loaded");
        }).unwrap();
    });
}
