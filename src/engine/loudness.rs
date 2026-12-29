//! How loud a song is, as EBU R 128 and ITU-R BS.1770 measure it: "integrated loudness" of two channels, in LUFS.
//!
//! Power is taken after a filter that hears as an ear does, in blocks of 0.4 seconds, one every 0.1 seconds. Those below -70 LUFS are
//! silence and do not count, and neither do those more than 10 below the average of the others.
use super::{Block, Mode, Options, Player, master::true_peak};
use crate::song::Song;
use std::f64::consts::PI;

/// What all songs are brought to if they are to be equally loud, in LUFS, and how high the highest peak may get then, in dBTP. The peak
/// is EBU's. EBU wants broadcasts at -23, which is meant for speech and film as well and needs an amplifier turned up; at -18
/// hardly any song has to be held back for its peaks either.
pub const TARGET: f32 = -18.0;
pub const PEAK: f32 = -1.0;

/// Seconds between two numbers of `Meter::through`.
pub const STEP: f64 = 0.5;

const BLOCK: usize = 4;
const HOP: f64 = 0.1;
pub const SILENCE: f64 = -70.0;
const SOFT: f64 = -10.0;

/// The two filters of BS.1770. It tells their numbers for 48 kHz only, and these are the same filters at any rate.
pub(super) fn ear(rate: f64) -> [[f64; 5]; 2] {
    let shelf = {
        let (k, q, vh) = ((PI * 1681.974450955533 / rate).tan(), 0.7071752369554196, 10f64.powf(3.999843853973347 / 20.0));
        let (vb, a0) = (vh.powf(0.4996667741545416), 1.0 + k / q + k * k);
        [(vh + vb * k / q + k * k) / a0, 2.0 * (k * k - vh) / a0, (vh - vb * k / q + k * k) / a0, 2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0]
    };
    let (k, q) = ((PI * 38.13547087602444 / rate).tan(), 0.5003270373238773);
    let a0 = 1.0 + k / q + k * k;
    [shelf, [1.0, -2.0, 1.0, 2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0]]
}

pub(super) fn lufs(power: f64) -> f64 {
    -0.691 + 10.0 * (power + 1e-20).log10()
}

/// Hears a song piece by piece, however it is cut.
pub struct Meter {
    rate: f64,
    ear: [[f64; 5]; 2],
    held: [[[f64; 2]; 2]; 2],
    frame: usize,
    /// Power so far in the tenth of a second we are in, and the average of each before it.
    now: (f64, usize),
    tenths: Vec<f64>,
}

impl Meter {
    pub fn new(rate: f64) -> Self {
        Self { rate, ear: ear(rate), held: Default::default(), frame: 0, now: (0.0, 0), tenths: Vec::new() }
    }

    pub fn hear(&mut self, x: &[[f32; 2]]) {
        let mut end = self.end();
        for f in x {
            for (v, held) in f.iter().zip(&mut self.held) {
                let mut v = f64::from(*v);
                for (c, z) in self.ear.iter().zip(held) {
                    let y = c[0] * v + z[0];
                    *z = [c[1] * v - c[3] * y + z[1], c[2] * v - c[4] * y];
                    v = y;
                }
                self.now.0 += v * v;
            }
            (self.now.1, self.frame) = (self.now.1 + 1, self.frame + 1);
            if self.frame >= end {
                self.tenths.push(self.now.0 / self.now.1 as f64);
                self.now = (0.0, 0);
                end = self.end();
            }
        }
        // The smallest numbers there are make the processor slow.
        self.held.iter_mut().flatten().flatten().for_each(|v| *v = super::dsp::settle(*v));
    }

    /// Where the tenth of a second that we are in ends.
    fn end(&self) -> usize {
        ((self.tenths.len() + 1) as f64 * HOP * self.rate).round() as usize
    }

    /// Of several pieces that lie apart, each heard by itself.
    pub fn of_all(pieces: impl IntoIterator<Item = Self>) -> Option<f64> {
        let mut blocks = Vec::new();
        for p in pieces {
            blocks.extend(p.blocks());
        }
        gated(&blocks)
    }

    fn blocks(&self) -> Vec<f64> {
        self.tenths.windows(BLOCK).map(|w| w.iter().sum::<f64>() / BLOCK as f64).collect()
    }

    /// How loud it was all the way through, in LUFS, one number for each `STEP` seconds: that of the three seconds around it, as many as
    /// EBU takes for "short-term loudness". Nothing is softer than `SILENCE`.
    pub fn through(&self) -> Vec<f32> {
        const AROUND: usize = 15;
        (0..=self.tenths.len()).step_by((STEP / HOP).round() as usize).filter(|_| !self.tenths.is_empty()).map(|i| {
            let around = &self.tenths[i.saturating_sub(AROUND)..(i + AROUND).min(self.tenths.len())];
            lufs(around.iter().sum::<f64>() / around.len() as f64).max(SILENCE) as f32
        }).collect()
    }

    /// None if there is nothing but silence, or less than one whole block.
    pub fn loudness(&self) -> Option<f64> {
        gated(&self.blocks())
    }
}

/// The loudness of blocks with this much power.
fn gated(blocks: &[f64]) -> Option<f64> {
    let above = |least: f64| {
        let (sum, n) = blocks.iter().filter(|p| lufs(**p) > least).fold((0.0, 0), |(s, n), p| (s + p, n + 1));
        (n > 0).then(|| lufs(sum / f64::from(n)))
    };
    // The second gate hangs on what passes the first, and what is counted has to pass both.
    above(SILENCE).and_then(|all| above((all + SOFT).max(SILENCE)))
}

/// How loud something is as a whole, in LUFS, and its highest peak, also between the points, in dBTP.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    pub loud: f32,
    pub peak: f32,
}

impl Level {
    /// None if there is nothing to hear.
    pub fn of(rate: u32, x: &[[f32; 2]]) -> Option<Self> {
        let mut l = Listener::new(rate);
        l.hear(x);
        l.level()
    }

    /// What to multiply by, so that it is as loud as all others. One with peaks too high for that stays softer, for nothing is
    /// pressed together here.
    pub fn gain(self) -> f32 {
        10f32.powf((TARGET - self.loud).min(PEAK - self.peak) / 20.0)
    }
}

/// Measures both at once, piece by piece.
pub(super) struct Listener {
    meter: Meter,
    /// The last points of the piece before it, for a peak may lie between two pieces.
    piece: Vec<[f32; 2]>,
    peak: f32,
}

impl Listener {
    const BEFORE: usize = 32;

    pub(super) fn new(rate: u32) -> Self {
        Self { meter: Meter::new(rate.into()), piece: vec![[0.0; 2]; Self::BEFORE], peak: 0.0 }
    }

    pub(super) fn hear(&mut self, x: &[[f32; 2]]) {
        self.meter.hear(x);
        self.piece.extend_from_slice(x);
        self.peak = self.peak.max(true_peak(&self.piece));
        self.piece.drain(..self.piece.len() - Self::BEFORE);
    }

    pub(super) fn through(&self) -> Vec<f32> {
        self.meter.through()
    }

    pub(super) fn level(&self) -> Option<Level> {
        let level = Level { loud: self.meter.loudness()? as f32, peak: 20.0 * self.peak.max(1e-9).log10() };
        (level.loud.is_finite() && level.peak.is_finite()).then_some(level)
    }
}

/// Plays a whole song once, as `Player` does with this mode and these options, and measures it. That takes long: some seconds for each
/// minute in Enhanced. None if it is given up, which `wanted` tells, or if there is nothing to hear.
pub fn level(song: &Song, mode: Mode, o: &Options, wanted: &dyn Fn() -> bool) -> Option<Level> {
    let (mut player, mut block, mut l) = (Player::new(song, mode, o), Block::default(), Listener::new(o.rate));
    while player.next_block(&mut block) {
        if !wanted() {
            return None;
        }
        l.hear(&block.frames);
    }
    l.level()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    /// Tones of 1 kHz one after the other, each so many seconds and so many dB below full, in both channels.
    fn tones(rate: f64, parts: &[(f64, f64)]) -> Vec<[f32; 2]> {
        let long = parts.iter().map(|(s, db)| (vec![10f64.powf(db / 20.0); (s * rate).round() as usize]).into_iter());
        long.flatten().enumerate().map(|(i, a)| [(a * (TAU * 1000.0 * i as f64 / rate).sin()) as f32; 2]).collect()
    }

    fn measured(rate: f64, x: &[[f32; 2]]) -> Option<f64> {
        let mut m = Meter::new(rate);
        // However it is cut.
        x.chunks(977).for_each(|c| m.hear(c));
        m.loudness()
    }

    /// The signals 1 to 5 of EBU Tech 3341 (November 2023) and its tolerance. 6 has five channels, 7 and 8 are recordings of others,
    /// and 9 to 14 are for meters that move.
    #[test]
    fn it_measures_as_the_ebu_wants() {
        let cases: [(&[(f64, f64)], f64); 5] = [
            (&[(20.0, -23.0)], -23.0),
            (&[(20.0, -33.0)], -33.0),
            (&[(10.0, -36.0), (60.0, -23.0), (10.0, -36.0)], -23.0),
            (&[(10.0, -72.0), (10.0, -36.0), (60.0, -23.0), (10.0, -36.0), (10.0, -72.0)], -23.0),
            (&[(20.0, -26.0), (20.1, -20.0), (20.0, -26.0)], -23.0),
        ];
        for rate in [44_100.0, 48_000.0, 96_000.0, 11_025.0] {
            for (i, (parts, right)) in cases.iter().enumerate() {
                let l = measured(rate, &tones(rate, parts)).unwrap();
                println!("signal {} at {rate}: {l:.3}", i + 1);
                assert!((l - right).abs() <= 0.1, "signal {} at {rate}: {l}", i + 1);
            }
        }
    }

    /// Each number is that of the three seconds around it, or of as many as there are.
    #[test]
    fn it_tells_how_loud_a_song_is_all_the_way_through() {
        for rate in [44_100.0, 48_000.0] {
            let mut m = Meter::new(rate);
            m.hear(&tones(rate, &[(20.0, -40.0), (20.0, -20.0)]));
            let t = m.through();
            assert_eq!(t.len(), 81);
            for (i, v) in t.iter().enumerate() {
                let right = match i as f64 * STEP {
                    s if s <= 18.5 => -40.0,
                    s if s >= 21.5 => -20.0,
                    // In the middle half of it is a hundred times stronger than the other.
                    20.0 => -40.0 + 10.0 * 50.5f32.log10(),
                    _ => continue,
                };
                assert!((v - right).abs() < 0.1, "{v} and not {right} at {}", i as f64 * STEP);
            }
        }
        assert!(Meter::new(48_000.0).through().is_empty());
        let mut m = Meter::new(48_000.0);
        m.hear(&[[0.0; 2]; 48_000]);
        assert_eq!(m.through(), [-70.0; 3]);
    }

    /// What BS.1770 itself says: its numbers for 48 kHz, and that a full tone of 997 Hz in one channel is at -3.01.
    #[test]
    fn the_filters_are_those_of_the_standard() {
        let right = [[1.53512485958697, -2.69169618940638, 1.19839281085285, -1.69065929318241, 0.73248077421585], [1.0, -2.0, 1.0, -1.99004745483398, 0.99007225036621]];
        for (a, b) in ear(48_000.0).iter().flatten().zip(right.iter().flatten()) {
            assert!((a - b).abs() < 1e-6, "{a} {b}");
        }
        let x: Vec<[f32; 2]> = (0..480_000).map(|i| [(TAU * 997.0 * f64::from(i) / 48_000.0).sin() as f32, 0.0]).collect();
        assert!((measured(48_000.0, &x).unwrap() + 3.01).abs() < 0.02);
    }

    #[test]
    fn silence_and_very_short_songs_have_no_loudness() {
        for x in [vec![], vec![[0.0; 2]; 480_000], tones(48_000.0, &[(0.39, -3.0)]), tones(48_000.0, &[(5.0, -80.0)])] {
            assert_eq!(measured(48_000.0, &x), None);
        }
        // Silence around it changes nothing, and what does not fill a block at the end is left out.
        let plain = measured(48_000.0, &tones(48_000.0, &[(9.0, -20.0)])).unwrap();
        let x = tones(48_000.0, &[(30.0, -200.0), (9.0, -20.0), (30.0, -200.0)]);
        assert!((measured(48_000.0, &x).unwrap() - plain).abs() < 0.2);
        let bad = [[f32::MAX; 2], [f32::MIN_POSITIVE; 2]].repeat(48_000);
        measured(48_000.0, &bad);
    }

    #[test]
    fn songs_become_equally_loud_unless_their_peaks_forbid_it() {
        let loudness = |x: &[[f32; 2]]| Level::of(48_000, x).unwrap();
        for db in [-40.0, -23.0, -6.0] {
            let mut x = tones(48_000.0, &[(3.0, db), (3.0, db - 6.0)]);
            let g = loudness(&x).gain();
            x.iter_mut().flatten().for_each(|v| *v *= g);
            let l = loudness(&x);
            assert!((l.loud - TARGET).abs() < 0.02 && l.peak < PEAK, "{db}: {l:?}");
        }
        // Soft, with one hard stroke in it: it is not pressed together.
        let mut x = tones(48_000.0, &[(6.0, -40.0)]);
        x[100_000] = [0.7; 2];
        let g = loudness(&x).gain();
        x.iter_mut().flatten().for_each(|v| *v *= g);
        let l = loudness(&x);
        assert!((l.peak - PEAK).abs() < 0.02 && l.loud < TARGET - 10.0, "{l:?}");
        assert_eq!(Level::of(48_000, &[[0.0; 2]; 96_000]), None);
    }

    /// Measured while it is played or all at once, and a peak where two pieces meet.
    #[test]
    fn a_song_is_measured_as_it_is_played() {
        let song = Song::open("testdata/demo4.ml".as_ref()).unwrap();
        for mode in [Mode::Original, Mode::Enhanced] {
            let o = Options { max_seconds: 12.0, ..Options::default() };
            let (l, whole) = (level(&song, mode, &o, &|| true).unwrap(), Level::of(48_000, &super::super::render(&song, mode, &o)).unwrap());
            assert!((l.loud - whole.loud).abs() < 1e-3 && (l.peak - whole.peak).abs() < 1e-3, "{l:?} {whole:?}");
        }
        assert_eq!(level(&song, Mode::Original, &Options::default(), &|| false), None);
        // The highest place lies halfway between these two points.
        let x: Vec<[f32; 2]> = (0..200).map(|i| [((TAU * (f64::from(i) + 0.5) / 4.0).sin() * (-((f64::from(i) - 99.5) / 9.0).powi(2)).exp()) as f32; 2]).collect();
        for cut in 80..120 {
            let mut l = Listener::new(48_000);
            l.hear(&x[..cut]);
            l.hear(&x[cut..]);
            assert_eq!(l.peak, true_peak(&[vec![[0.0; 2]; 32], x.clone()].concat()), "{cut}");
        }
    }

    /// How loud whole songs are as they are played now: SONGS is a file with one path in each line. Of Original and Enhanced it
    /// tells the loudness with the gain they get, the peak above full scale with it, and seconds of work for each second of song.
    #[test]
    #[ignore = "asks for songs"]
    fn how_even_songs_are() {
        use super::super::analyse;
        for name in std::fs::read_to_string(std::env::var("SONGS").unwrap()).unwrap().lines() {
            let Ok(song) = crate::song::Song::open(name.as_ref()) else { continue };
            let a = analyse(&song, 0);
            let gain = 20.0 * f64::from(a.gain).log10();
            let [plain, better] = [Mode::Original, Mode::Enhanced].map(|mode| {
                let o = Options { rate: 48_000, max_seconds: 900.0, tone: a.tone, edge: a.edge, chairs: a.chairs, written: a.written, struck: a.struck, usual: a.usual, tuned: a.tuned, ..Options::default() };
                let (mut p, mut block, mut m, mut peak, begun) = (Player::new(&song, mode, &o), Block::default(), Meter::new(48_000.0), 0.0f32, std::time::Instant::now());
                while p.next_block(&mut block) {
                    m.hear(&block.frames);
                    peak = peak.max(true_peak(&block.frames));
                }
                let long = p.frame() as f64 / 48_000.0;
                (m.loudness().unwrap_or(-99.0) + gain, 20.0 * f64::from(peak).log10() + gain, begun.elapsed().as_secs_f64() / long, long)
            });
            println!("EVEN {:6.1} {:6.1} {:6.1} {:6.1} {:.3} {:.3} {:5.0} {gain:5.1} {}", plain.0, better.0, plain.1, better.1, plain.2, better.2, better.3, name.rsplit('/').next().unwrap());
        }
    }

    /// How near `measure` comes, which hears 90 seconds of a song, to the loudness and the tone of all of it in Original, and how near
    /// the first 90 seconds alone would come. SONGS is a file with one path in each line.
    #[test]
    #[ignore = "asks for songs"]
    fn how_near_the_quick_measure_comes() {
        use super::super::{dsp, master, measure};
        const RATE: u32 = 44_100;
        for name in std::fs::read_to_string(std::env::var("SONGS").unwrap()).unwrap().lines() {
            let Ok(song) = crate::song::Song::open(name.as_ref()) else { continue };
            let begun = std::time::Instant::now();
            let (seconds, a) = measure(&song, 0);
            let work = begun.elapsed().as_secs_f64();
            let mut x = super::super::render(&song, Mode::Original, &Options { rate: RATE, max_seconds: seconds + 10.0, ..Options::default() });
            x.truncate((seconds * f64::from(RATE)) as usize);
            let whole = Meter::of_all([{
                let mut m = Meter::new(RATE.into());
                m.hear(&x);
                m
            }]).unwrap_or(-99.0);
            let begin = &x[..x.len().min(90 * RATE as usize)];
            let [all, first] = [&x[..], begin].map(|x| master::correction(x, RATE.into()));
            let off = |t: [f32; 5]| t.iter().zip(all).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
            println!("NEAR {:5.2} {:5.2} tone {:4.2} {:4.2} work {work:4.1} long {seconds:4.0} {}", -15.0 - 20.0 * f64::from(a.gain).log10() - whole, dsp::loudness(begin, RATE.into()) - whole, off(a.tone), off(first), name.rsplit('/').next().unwrap());
        }
    }

    /// The signals 15 to 23 of EBU Tech 3341: the peak between the points, 0.2 dB too high or 0.4 too low at most.
    #[test]
    fn the_true_peak_is_as_the_ebu_wants() {
        const RATE: usize = 48_000;
        let fade = |i: usize, n: usize, long: f64| ((i.min(n - 1 - i) as f64 + 0.5) / long).min(1.0);
        let check = |name: &str, x: Vec<f64>, right: f64| {
            let x: Vec<[f32; 2]> = x.into_iter().map(|v| [v as f32; 2]).collect();
            let off = 20.0 * f64::from(true_peak(&x)).log10() - right;
            println!("signal {name}: {off:+.2} dB off");
            assert!((-0.4..=0.2).contains(&off), "signal {name}: {off}");
        };
        for (name, part, turn, loud, right) in [("15", 4.0, 0.0, 0.5, -6.0), ("16", 4.0, 45.0, 0.5, -6.0), ("17", 6.0, 60.0, 0.5, -6.0), ("18", 8.0, 67.5, 0.5, -6.0), ("19", 4.0, 45.0, 1.41, 3.0)] {
            let n = RATE / 5;
            check(name, (0..n).map(|i| loud * fade(i, n, 480.0) * (TAU * i as f64 / part + f64::to_radians(turn)).sin()).collect(), right);
        }
        // One turn of a higher and stronger tone within another, made four times as fine and then thinned out.
        let n = 4 * RATE / 10;
        let begins = (n / 2 / 24) * 24;
        let fine: Vec<f64> = (0..n).map(|i| {
            let tone = |part: f64, i: usize| (TAU * i as f64 / (4.0 * part)).sin();
            let v = if i < begins { 0.5 * tone(6.0, i) } else if i < begins + 16 { tone(4.0, i - begins) } else { 0.5 * tone(6.0, i - begins - 16) };
            v * fade(i, n, 1920.0)
        }).collect();
        const HALF: isize = 256;
        let low: Vec<f64> = (-HALF..=HALF).map(|i| {
            let (x, w) = (i as f64 / 4.0, 0.5 + 0.5 * (PI * i as f64 / (HALF + 1) as f64).cos());
            0.25 * w * if i == 0 { 1.0 } else { (PI * x).sin() / (PI * x) }
        }).collect();
        for offset in 0..4 {
            let x = (0..n / 4).map(|i| low.iter().enumerate().map(|(k, w)| w * (4 * i + offset + k).checked_sub(HALF as usize).and_then(|j| fine.get(j)).unwrap_or(&0.0)).sum()).collect();
            check(&(20 + offset).to_string(), x, 0.0);
        }
    }
}
