//! What a whole song measures: how loud it is, as a whole and all the way through, and on average how strong and how wide it is from the
//! deepest tones to the highest.
//!
//! Two ways of playing the same song can be held against each other with it. It tells what is different, and not which is better.
use super::dsp::fft;
use super::loudness::{Level, Listener};
use super::{Block, Mode, Options, Player};
use crate::song::Song;
use std::f64::consts::PI;

/// So many places from the deepest tone to the highest, at equal steps for the ear.
pub const PLACES: usize = 60;
pub const DEEPEST: f64 = 30.0;
pub const HIGHEST: f64 = 20_000.0;
/// Each of them stands for the third of an octave around it.
const WIDE: f64 = 1.0 / 3.0;
/// Points that are looked at together: 0.34 seconds at 48 kHz, and as long at higher rates. Fewer could not tell the deepest places
/// apart.
const POINTS: usize = 1 << 14;
/// Softer than this is nothing.
const SILENT: f64 = -140.0;
/// So far below the strongest place nobody can tell how wide something is, for it is not heard.
const UNHEARD: f32 = -72.0;
/// Nothing is told to be narrower than this, or wider than the opposite.
pub const NARROW: f32 = -60.0;

/// The frequency of one of the places, in Hz.
pub fn frequency(place: usize) -> f64 {
    DEEPEST * (HIGHEST / DEEPEST).powf((place as f64 + 0.5) / PLACES as f64)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Portrait {
    pub level: Level,
    /// The power at each of the places, in dB. It is that of both sides together.
    pub strength: Vec<f32>,
    /// How much stronger what differs between left and right is than what they share, in dB. What is on one side alone is at 0, and what
    /// is in the middle at `NARROW`. None where there is nothing to hear.
    pub width: Vec<Option<f32>>,
    /// How far left and right go along with each other: 1 if they are the same, 0 if they have nothing to do with each other, and -1 if
    /// one is the other turned against itself. None if one of them is silent.
    pub alike: Option<f32>,
    /// See `Meter::through`.
    pub through: Vec<f32>,
}

/// What is known in the middle of the work: the last piece by itself, about a third of a second, and how loud it was until now.
#[derive(Clone, Debug)]
pub struct Glimpse {
    pub strength: Vec<f32>,
    pub width: Vec<Option<f32>>,
    pub through: Vec<f32>,
}

/// Hears a song piece by piece, however it is cut.
struct Painter {
    listener: Listener,
    rate: f64,
    points: usize,
    window: Vec<f64>,
    held: Vec<[f32; 2]>,
    power: Vec<f64>,
    /// How much of that is the same on both sides; less than nought if it is turned against itself.
    shared: Vec<f64>,
    /// Both of these for the last piece alone.
    last: [Vec<f64>; 2],
    pieces: usize,
    /// The power of left and right, and of what they share.
    sides: [f64; 3],
}

impl Painter {
    fn new(rate: u32) -> Self {
        let points = POINTS << (rate.div_ceil(48_000).next_power_of_two().ilog2());
        let window = (0..points).map(|i| (PI * (i as f64 + 0.5) / points as f64).sin().powi(2)).collect();
        Self { listener: Listener::new(rate), rate: rate.into(), points, window, held: Vec::new(), power: vec![0.0; points / 2 + 1], shared: vec![0.0; points / 2 + 1], last: [(); 2].map(|_| vec![0.0; points / 2 + 1]), pieces: 0, sides: [0.0; 3] }
    }

    fn hear(&mut self, x: &[[f32; 2]]) {
        self.listener.hear(x);
        for [l, r] in x.iter().map(|f| f.map(f64::from)).filter(|f| f.iter().all(|v| v.is_finite())) {
            self.sides = [self.sides[0] + l * l, self.sides[1] + r * r, self.sides[2] + l * r];
        }
        self.held.extend_from_slice(x);
        while self.held.len() >= self.points {
            self.look();
            self.held.drain(..self.points / 2);
        }
    }

    /// At the points that are held, both sides at once: one is the real part, and one the imaginary.
    fn look(&mut self) {
        let mut z = vec![(0.0, 0.0); self.points];
        for ((z, x), w) in z.iter_mut().zip(&self.held).zip(&self.window) {
            // What is no number would spoil all that comes after it.
            let [l, r] = x.map(|v| if v.is_finite() { f64::from(v) * w } else { 0.0 });
            *z = (l, r);
        }
        fft(&mut z, false);
        for (k, (p, s)) in self.power.iter_mut().zip(&mut self.shared).enumerate() {
            let (a, b) = (z[k], z[(self.points - k) % self.points]);
            let [power, shared] = [(a.0 * a.0 + a.1 * a.1 + b.0 * b.0 + b.1 * b.1) / 2.0, a.0 * b.1 + a.1 * b.0];
            (self.last[0][k], self.last[1][k]) = (power, shared);
            *p += power;
            *s += shared;
        }
        self.pieces += 1;
    }

    fn glimpse(&self) -> Glimpse {
        let (strength, width) = self.places(&self.last[0], &self.last[1], 1);
        Glimpse { strength, width, through: self.listener.through() }
    }

    /// How strong and how wide it is at each place, from so many pieces.
    fn places(&self, power: &[f64], shared: &[f64], pieces: usize) -> (Vec<f32>, Vec<Option<f32>>) {
        // A full tone has the same strength here whatever the window and the number of points.
        let whole = self.window.iter().map(|w| w * w).sum::<f64>() * self.points as f64 * pieces as f64;
        let step = self.rate / self.points as f64;
        let of = |all: &[f64], i: usize| -> f64 {
            let half = 2f64.powf(WIDE / 2.0);
            let [from, to] = [frequency(i) / half, frequency(i) * half].map(|f| f / step);
            // Each point of the spectrum stands for the room halfway to the ones beside it, and a place may begin within one.
            (from.round() as usize..=(to.round() as usize).min(self.points / 2)).map(|k| {
                let k0 = k as f64;
                all[k] * ((k0 + 0.5).min(to) - (k0 - 0.5).max(from)).max(0.0)
            }).sum()
        };
        let power: Vec<f64> = (0..PLACES).map(|i| of(power, i)).collect();
        let strength: Vec<f32> = power.iter().map(|p| (10.0 * (2.0 * p / whole + 1e-20).log10()).max(SILENT) as f32).collect();
        let strongest = strength.iter().copied().fold(f32::MIN, f32::max);
        let width = power.iter().enumerate().map(|(i, all)| {
            // What is the sum of both sides, and what is their difference.
            let shared = of(shared, i);
            let [middle, sides] = [all + shared, all - shared].map(|p| p.max(1e-9 * all));
            (strength[i] > (strongest + UNHEARD).max(SILENT as f32)).then(|| ((10.0 * (sides / middle).log10()) as f32).clamp(NARROW, -NARROW))
        }).collect();
        (strength, width)
    }

    /// None if there was nothing to hear.
    fn portrait(mut self) -> Option<Portrait> {
        let level = self.listener.level()?;
        if self.pieces == 0 {
            self.look();
        }
        let (strength, width) = self.places(&self.power, &self.shared, self.pieces);
        let [l, r, both] = self.sides;
        let alike = (l.min(r) > 1e-6 * l.max(r)).then(|| (both / (l * r).sqrt()) as f32);
        Some(Portrait { level, strength, width, alike, through: self.listener.through() })
    }
}

/// Plays a whole song once, as `Player` does with this mode and these options, and measures it. That takes long: some seconds for each
/// minute in Enhanced. `goes_on` hears before each piece how many seconds have been measured, may wait as long as it likes, and tells
/// whether anybody still wants it. None if not, or if there is nothing to hear.
pub fn portrait(song: &Song, mode: Mode, o: &Options, goes_on: &dyn Fn(f64) -> bool) -> Option<Portrait> {
    portrait_seen(song, mode, o, goes_on, &|_| {})
}

/// The same for those who want to see it done: after each piece `shows` gets something that makes a `Glimpse`, and need not ask for it.
pub fn portrait_seen(song: &Song, mode: Mode, o: &Options, goes_on: &dyn Fn(f64) -> bool, shows: &dyn Fn(&dyn Fn() -> Glimpse)) -> Option<Portrait> {
    let (mut player, mut block, mut painter) = (Player::new(song, mode, o), Block::default(), Painter::new(o.rate));
    while goes_on(player.time()) {
        if !player.next_block(&mut block) {
            return painter.portrait();
        }
        let before = painter.pieces;
        painter.hear(&block.frames);
        if painter.pieces > before {
            shows(&|| painter.glimpse());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    fn painted(rate: u32, x: &[[f32; 2]], cut: usize) -> Option<Portrait> {
        let mut p = Painter::new(rate);
        x.chunks(cut).for_each(|c| p.hear(c));
        p.portrait()
    }

    fn tone(rate: u32, hz: f64, seconds: f64, sides: [f64; 2]) -> Vec<[f32; 2]> {
        (0..(seconds * f64::from(rate)) as usize).map(|i| sides.map(|a| (a * (TAU * hz * i as f64 / f64::from(rate)).sin()) as f32)).collect()
    }

    /// A tone of full strength on one side has a power of -3 dB, whatever the rate, and lies at its own place and nowhere else.
    #[test]
    fn a_tone_stands_where_it_is() {
        for rate in [44_100, 48_000, 96_000, 192_000] {
            for hz in [55.0, 440.0, 1000.0, 9000.0, 16_000.0] {
                let p = painted(rate, &tone(rate, hz, 3.0, [1.0, 0.0]), 977).unwrap();
                let there = (0..PLACES).min_by(|a, b| (frequency(*a) / hz).ln().abs().total_cmp(&(frequency(*b) / hz).ln().abs())).unwrap();
                assert!((p.strength[there] + 3.01).abs() < 0.1, "{hz} at {rate}: {}", p.strength[there]);
                for (i, s) in p.strength.iter().enumerate().filter(|(i, _)| (frequency(*i) / hz).log2().abs() > 0.5) {
                    assert!(*s < -50.0, "{hz} at {rate}: {s} at {}", frequency(i));
                }
                // It is as strong on both sides together, and no weaker for being turned against itself.
                let both = painted(rate, &tone(rate, hz, 3.0, [1.0, -1.0]), 977).unwrap();
                assert!((both.strength[there] - p.strength[there] - 3.01).abs() < 0.05);
            }
        }
    }

    /// It is known how wide a tone is that is louder on one side, by how much louder, and it does not matter which side that is.
    #[test]
    fn it_is_as_wide_as_the_sides_differ() {
        for rate in [44_100, 48_000, 96_000] {
            for hz in [55.0, 1000.0, 9000.0] {
                let there = (0..PLACES).min_by(|a, b| (frequency(*a) / hz).ln().abs().total_cmp(&(frequency(*b) / hz).ln().abs())).unwrap();
                for ([l, r], wide, alike) in [([0.5, 0.5], NARROW, Some(1.0)), ([0.5, 0.0], 0.0, None), ([0.0, 0.5], 0.0, None), ([0.5, -0.5], -NARROW, Some(-1.0)), ([0.6, 0.2], 20.0 * 0.5f32.log10(), Some(1.0)), ([0.2, 0.6], 20.0 * 0.5f32.log10(), Some(1.0))] {
                    let p = painted(rate, &tone(rate, hz, 2.0, [l, r]), 977).unwrap();
                    assert!((p.width[there].unwrap() - wide).abs() < 0.1, "{l} {r} at {hz}: {:?} and not {wide}", p.width[there]);
                    assert!(p.alike.map(|a| (a * 100.0).round()) == alike.map(|a: f32| a * 100.0), "{l} {r}: {:?}", p.alike);
                    // Nobody can tell where nothing is.
                    assert!(p.width.iter().enumerate().all(|(i, w)| w.is_none() || (frequency(i) / hz).log2().abs() < 2.0));
                }
            }
        }
        // Two tones that have nothing to do with each other, one on each side.
        let (a, b) = (tone(48_000, 500.0, 2.0, [0.5, 0.0]), tone(48_000, 3000.0, 2.0, [0.0, 0.5]));
        let p = painted(48_000, &a.iter().zip(&b).map(|(a, b)| [a[0], b[1]]).collect::<Vec<_>>(), 512).unwrap();
        assert!(p.alike.unwrap().abs() < 0.01 && p.width.iter().flatten().all(|w| w.abs() < 0.1));
    }

    /// Noise with as much in each octave as in every other lies on one line.
    #[test]
    fn equal_octaves_are_equally_strong() {
        let mut seed = 1u32;
        let mut held = [0.0f64; 6];
        let x: Vec<[f32; 2]> = (0..48_000 * 40).map(|_| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let white = f64::from(seed as i32) / 2f64.powi(31);
            // Paul Kellet's filter: within 0.05 dB from 9 Hz on at 44.1 kHz.
            for (h, (keep, take)) in held.iter_mut().zip([(0.99886, 0.0555179), (0.99332, 0.0750759), (0.969, 0.153852), (0.8665, 0.3104856), (0.55, 0.5329522), (-0.7616, -0.016898)]) {
                *h = keep * *h + take * white;
            }
            [((held.iter().sum::<f64>() + white * 0.5362) * 0.05) as f32; 2]
        }).collect();
        let p = painted(48_000, &x, 4096).unwrap();
        let mean = p.strength.iter().sum::<f32>() / PLACES as f32;
        for (i, s) in p.strength.iter().enumerate() {
            assert!((s - mean).abs() < 1.5, "{s} and not {mean} at {}", frequency(i));
        }
    }

    #[test]
    fn it_is_the_same_however_a_song_is_cut() {
        let x = tone(48_000, 700.0, 2.0, [0.4, 0.2]);
        let one = painted(48_000, &x, x.len()).unwrap();
        for cut in [1, 441, 16_384, 20_000] {
            assert_eq!(painted(48_000, &x, cut).unwrap(), one, "{cut}");
        }
        assert_eq!(Level::of(48_000, &x).unwrap(), one.level);
    }

    #[test]
    fn silence_has_none_and_what_is_no_number_spoils_nothing() {
        for x in [vec![], vec![[0.0; 2]; 96_000]] {
            assert_eq!(painted(48_000, &x, 512), None);
        }
        // Shorter than one look, but long enough to be loud.
        let short = tone(48_000, 1000.0, 0.45, [0.5; 2]);
        assert!(painted(48_000, &short[..20_000], 512).is_some());
        let mut x = tone(48_000, 1000.0, 2.0, [0.5; 2]);
        x[40_000] = [f32::NAN, f32::INFINITY];
        assert!(painted(48_000, &x, 512).is_none_or(|p| p.strength.iter().chain(p.width.iter().flatten()).chain(&p.alike).all(|s| s.is_finite())));
    }

    /// Every song there is here, also those that were damaged on purpose, in all three modes.
    #[test]
    fn every_kind_of_song_can_be_measured() {
        let all: Vec<_> = std::fs::read_dir("testdata").unwrap().map(|f| f.unwrap().path()).collect();
        let measured = |paths: &[std::path::PathBuf]| {
            let mut heard = 0;
            for (path, song) in paths.iter().filter_map(|p| Some((p, Song::open(p).ok()?))) {
                for mode in Mode::ALL {
                    let o = Options { max_seconds: 1.5, ..Options::default() };
                    let p = portrait(&song, mode, &o, &|_| true);
                    heard += usize::from(p.is_some());
                    assert!(p.is_none_or(|p| {
                        let right = |all: &[f32], [from, to]: [f32; 2]| all.iter().all(|v| (from..=to).contains(v));
                        // It is held against the one before in each picture, and must be the same as itself.
                        p == p.clone() && p.strength.len() == PLACES && right(&p.strength, [-140.0, 60.0]) && p.width.len() == PLACES
                            && right(&p.width.iter().flatten().copied().collect::<Vec<_>>(), [NARROW, -NARROW]) && right(&p.through, [-70.0, 60.0])
                            && (1..=20).contains(&p.through.len()) && p.alike.is_none_or(|a| (-1.001..=1.001).contains(&a))
                    }), "{} {mode:?}", path.display());
                }
            }
            heard
        };
        let heard: usize = std::thread::scope(|s| {
            let parts: Vec<_> = all.chunks(all.len().div_ceil(4)).map(|part| s.spawn(move || measured(part))).collect();
            parts.into_iter().map(|t| t.join().unwrap()).sum()
        });
        assert!(heard > 90, "{heard}");
        // It is given up as soon as nobody wants it.
        let song = Song::open("testdata/demo4.ml".as_ref()).unwrap();
        assert_eq!(portrait(&song, Mode::Clean, &Options::default(), &|t| t < 1.0), None);
    }
}
