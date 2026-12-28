//! Finished recordings. There are no voices to take apart here, only the sound of all of them.
//! `Original` and `Clean` pass it on as it is: to the last bit where the rates agree, and otherwise through
//! a filter that changes nothing one can hear or measure below 21 kHz.
use super::dsp::{Care, kaiser_sinc};
use super::front::{Front, Note, Place, Regs};
use super::polish::Polish;
use super::space::Head;
use super::{Grade, Mode, Options};
use crate::Audible;
use crate::formats::audio::{Reader, Song};

/// Counts the frames, so that a recording has ticks like everything else.
pub struct Clock {
    rate: u32,
    frames: u64,
    at: u64,
    loops: u32,
    most: u32,
}

impl Clock {
    pub fn new(song: &Song, most: u32) -> Self {
        Self { rate: song.rate, frames: song.frames, at: 0, loops: 0, most }
    }
}

impl Front for Clock {
    fn advance(&mut self) -> Option<u64> {
        if self.at == self.frames {
            self.loops = self.loops.saturating_add(1);
            if self.loops > self.most {
                return None;
            }
            self.at = 0;
        }
        let n = u64::from(self.rate / 50).max(1).min(self.frames - self.at);
        self.at += n;
        Some(n)
    }
    fn clock(&self) -> f64 {
        f64::from(self.rate)
    }
    fn loops(&self) -> u32 {
        self.loops
    }
    fn place(&self) -> Place {
        Place::default()
    }
    fn regs(&mut self) -> Vec<Regs> {
        Vec::new()
    }
    fn notes(&mut self) -> Vec<Option<Note>> {
        Vec::new()
    }
}

/// Between two rates that have few places in common, the filter is kept for so many places and read in between.
const PHASES: u64 = 1024;

/// Another rate, and nothing else.
struct Rate {
    /// The two rates without what they have in common.
    from: u64,
    to: u64,
    taps: usize,
    phases: u64,
    kernel: Vec<f32>,
}

impl Rate {
    fn new(from: u32, to: u32, care: Care) -> Self {
        let (length, beta) = match care {
            // Nothing above it is louder than -120 dB.
            Care::Usual => (512, 13.0),
            Care::Utmost => (1024, 16.0),
        };
        let common = {
            let (mut a, mut b) = (from, to);
            while b != 0 {
                (a, b) = (b, a % b);
            }
            a
        };
        let (from, to) = (u64::from(from / common), u64::from(to / common));
        let ratio = (to as f64 / from as f64).min(1.0);
        // As sharp for the slower of the two, whichever that is.
        let taps = ((f64::from(length) / ratio / 8.0).ceil() as usize * 8).min(1 << 15);
        // Nothing is left where the slower one ends.
        let cutoff = (0.5 - 4.1 / 13.0 * beta / f64::from(length)) * ratio;
        let phases = to.min(PHASES * care.finer() as u64);
        let rows = phases as usize + 1;
        let mut kernel = vec![0.0; rows * taps];
        for (p, row) in kernel.chunks_exact_mut(taps).enumerate() {
            let k: Vec<f64> = (0..taps).map(|i| kaiser_sinc(i as f64 - (taps / 2 - 1) as f64 - p as f64 / phases as f64, (taps / 2) as f64, cutoff, beta)).collect();
            let sum: f64 = k.iter().sum();
            row.iter_mut().zip(k).for_each(|(r, k)| *r = (k / sum) as f32);
        }
        Self { from, to, taps, phases, kernel }
    }

    /// Where an outgoing frame is among those that come in, and how far after it, in parts of `to`.
    fn place(&self, out: u64) -> (u64, u64) {
        let at = u128::from(out) * u128::from(self.from);
        ((at / u128::from(self.to)) as u64, (at % u128::from(self.to)) as u64)
    }

    /// `x` begins `taps / 2 - 1` frames before the place.
    fn read(&self, x: &[[f32; 2]], part: u64) -> [f32; 2] {
        let row = |p: u64| &self.kernel[p as usize * self.taps..][..self.taps];
        let at = part * self.phases;
        let (p, rest) = (at / self.to, at % self.to);
        let a = Self::sum(x, row(p));
        if rest == 0 {
            return a.map(|v| v as f32);
        }
        let (b, f) = (Self::sum(x, row(p + 1)), rest as f64 / self.to as f64);
        [0, 1].map(|s| (a[s] + (b[s] - a[s]) * f) as f32)
    }

    fn sum(x: &[[f32; 2]], k: &[f32]) -> [f64; 2] {
        // In rows of eight, which the processor adds at once.
        let mut all = [[0.0f64; 4]; 2];
        for (x, k) in x.chunks_exact(4).zip(k.chunks_exact(4)) {
            for i in 0..4 {
                let k = f64::from(k[i]);
                all[0][i] += f64::from(x[i][0]) * k;
                all[1][i] += f64::from(x[i][1]) * k;
            }
        }
        all.map(|a| a.iter().sum())
    }
}

pub struct Recording<'a> {
    song: &'a Song,
    reader: Option<Reader>,
    rate: Option<Rate>,
    /// Passes from beginning to end; more than one only where it repeats.
    passes: u64,
    /// Frames that have been read, and the number of the first of them, counted through all passes.
    waiting: Vec<[f32; 2]>,
    first: u64,
    /// The difference between left and right is multiplied by this.
    width: f32,
    polish: Option<Polish>,
    head: Option<Head>,
    /// So many frames late do those two make it, and the number of the next frame they get.
    late: u64,
    fed: Option<u64>,
    warm: usize,
    /// Before the last so many of those, it goes more easily.
    near: u64,
    makeup: f32,
    /// Which sides.
    heard: Audible,
}

impl<'a> Recording<'a> {
    pub fn new(song: &'a Song, mode: Mode, grade: &Grade, o: &Options) -> Self {
        let polish = (mode == Mode::Enhanced).then(|| Polish::new(grade, o));
        let head = (mode != Mode::Original && o.headphones).then(|| Head::new(f64::from(o.rate)));
        Self {
            late: (polish.as_ref().map_or(0, Polish::late) + head.as_ref().map_or(0, Head::late)) as u64,
            fed: None,
            // The room rings for long, and the new treble goes by what has been.
            warm: if polish.is_some() { o.rate as usize * 5 / 2 } else { o.rate as usize / 4 },
            near: u64::from(o.rate / 4),
            makeup: super::makeup_recorded(mode, o),
            heard: o.heard,
            song,
            reader: Reader::new(song).ok(),
            rate: (song.rate != o.rate).then(|| Rate::new(song.rate, o.rate, grade.care)),
            passes: u64::from(o.loops) + 1,
            waiting: Vec::new(),
            first: 0,
            // Everywhere else 0.6 is the usual one, so here it is as it was recorded. The Amiga has no say in it.
            width: if mode == Mode::Original { 1.0 } else { o.width / 0.6 },
            polish,
            head,
        }
    }

    /// Whether anything is still heard after the end.
    pub fn rings(&self) -> bool {
        self.polish.is_some()
    }

    /// Makes `waiting` hold the frames `from..to`, as far as there are any; elsewhere it is silent.
    fn fetch(&mut self, from: u64, to: u64) {
        let end = self.first + self.waiting.len() as u64;
        if from < self.first || from > end {
            self.waiting.clear();
            self.first = from;
        } else {
            self.waiting.drain(..(from - self.first) as usize);
            self.first = from;
        }
        let all = self.song.frames;
        loop {
            let next = self.first + self.waiting.len() as u64;
            if next >= to {
                return;
            }
            let (pass, at) = (next / all, next % all);
            let had = self.waiting.len();
            let goes_on = pass < self.passes && self.reader.as_mut().is_some_and(|r| {
                if r.at() != at {
                    r.seek(self.song, at);
                }
                r.read(&mut self.waiting)
            });
            if !goes_on && self.waiting.len() == had {
                // What is missing before the end of a pass is silent, and so is everything after the last.
                let silent = if pass < self.passes { (to - next).min(all - at) } else { to - next };
                self.waiting.resize(had + silent as usize, [0.0; 2]);
            }
        }
    }

    /// `n` frames from number `made` on.
    pub fn tick(&mut self, made: u64, n: usize, out: &mut Vec<[f32; 2]>, scopes: &mut [Vec<f32>]) {
        let from = out.len();
        if self.late == 0 && self.polish.is_none() {
            self.read(made, n, out);
        } else {
            // What is late is asked for early, so that every mode is at the same place at the same time.
            // Whatever has a memory hears a little of what came before.
            // The beginning is a round number, so that what works in windows has them at the same places from anywhere.
            let begin = self.fed.unwrap_or_else(|| {
                let begin = made.saturating_sub((self.warm as u64).max(self.late)) / 4096 * 4096;
                if let Some(p) = &mut self.polish {
                    p.begin(begin);
                }
                begin
            });
            let mut fed = begin;
            let until = made + n as u64 + self.late;
            let mut x = Vec::new();
            while fed < until {
                let part = (until - fed).min(4096) as usize;
                x.clear();
                self.read(fed, part, &mut x);
                if let Some(p) = &mut self.polish {
                    p.run(&mut x, fed + (part as u64) + self.near > made);
                }
                if let Some(h) = &mut self.head {
                    h.run(&mut x);
                    if self.polish.is_none() {
                        x.iter_mut().for_each(|f| *f = f.map(|s| s * self.makeup));
                    }
                }
                // The first of these is this one.
                let first = fed as i64 - self.late as i64;
                let skip = (made as i64 - first).clamp(0, part as i64) as usize;
                out.extend_from_slice(&x[skip..]);
                fed += part as u64;
            }
            self.fed = Some(fed);
        }
        for (side, scope) in scopes.iter_mut().enumerate().take(2) {
            scope.extend(out[from..].iter().map(|f| f[side]));
            if !self.heard.has(side) {
                out[from..].iter_mut().for_each(|f| f[side] = 0.0);
            }
        }
    }

    /// The recording itself at our rate, as wide as it is wanted.
    fn read(&mut self, made: u64, n: usize, out: &mut Vec<[f32; 2]>) {
        let from = out.len();
        if n == 0 {
            return;
        }
        if let Some(rate) = self.rate.take() {
            let before = rate.taps as u64 / 2 - 1;
            let (first, last) = (rate.place(made).0, rate.place(made + n as u64 - 1).0);
            // There is nothing before the beginning.
            let missing = before.saturating_sub(first);
            let start = first + missing - before;
            self.fetch(start, last + rate.taps as u64 - before);
            let mut head = Vec::new();
            for i in 0..n as u64 {
                let (at, part) = rate.place(made + i);
                out.push(if at < before {
                    head.clear();
                    head.resize((before - at) as usize, [0.0; 2]);
                    head.extend_from_slice(&self.waiting[..rate.taps - head.len()]);
                    rate.read(&head, part)
                } else {
                    rate.read(&self.waiting[(at - before - start) as usize..], part)
                });
            }
            self.rate = Some(rate);
        } else {
            self.fetch(made, made + n as u64);
            out.extend_from_slice(&self.waiting[..n]);
        }
        let new = &mut out[from..];
        if self.width != 1.0 {
            let (same, other) = ((1.0 + self.width) * 0.5, (1.0 - self.width) * 0.5);
            new.iter_mut().for_each(|f| *f = [f[0] * same + f[1] * other, f[1] * same + f[0] * other]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Player, render};
    use super::*;
    use std::f64::consts::TAU;

    /// A sine on the left and another on the right, as a float file.
    fn song(rate: u32, n: usize, hz: [f64; 2]) -> crate::Song {
        let mut sound = Vec::new();
        for i in 0..n {
            for hz in hz {
                sound.extend(((0.25 * (TAU * hz * i as f64 / f64::from(rate)).sin()) as f32).to_le_bytes());
            }
        }
        let mut w = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x03\0\x02\0".to_vec();
        w.extend([rate.to_le_bytes(), (rate * 8).to_le_bytes()].concat());
        w.extend(b"\x08\0\x20\0data");
        w.extend((sound.len() as u32).to_le_bytes());
        w.extend(sound);
        let len = w.len() as u32 - 8;
        w[4..8].copy_from_slice(&len.to_le_bytes());
        crate::Song::load(&w).map_err(|e| e.to_string()).unwrap()
    }

    fn plain(rate: u32) -> Options {
        Options { rate, max_seconds: f64::MAX, ..Options::default() }
    }

    #[test]
    fn at_its_own_rate_nothing_is_changed() {
        let s = song(44_100, 50_000, [440.0, 1234.5]);
        let right: Vec<[f32; 2]> = (0..50_000).map(|i| [440.0, 1234.5].map(|hz| (0.25 * (TAU * hz * i as f64 / 44_100.0).sin()) as f32)).collect();
        for mode in [Mode::Original, Mode::Clean] {
            assert_eq!(render(&s, mode, &plain(44_100)), right);
        }
    }

    #[test]
    fn at_another_rate_only_the_rate_is_changed() {
        for (from, to) in [(44_100, 48_000), (48_000, 44_100), (96_000, 44_100), (44_100, 192_000), (22_050, 48_000), (44_101, 48_000), (8_000, 44_100)] {
            let top = f64::from(from.min(to)) * 0.475;
            let s = song(from, from as usize / 2, [1000.0, top]);
            let x = render(&s, Mode::Original, &plain(to));
            assert!(x.len().abs_diff(to as usize / 2) <= 1);
            let mut worst = [0.0f64; 2];
            for (i, f) in x.iter().enumerate().skip(x.len() / 5).take(x.len() * 3 / 5) {
                for (w, (v, hz)) in worst.iter_mut().zip(f.iter().zip([1000.0, top])) {
                    *w = w.max((f64::from(*v) - 0.25 * (TAU * hz * i as f64 / f64::from(to)).sin()).abs() / 0.25);
                }
            }
            assert!(worst.iter().all(|w| 20.0 * w.log10() < -105.0), "{from} {to}: {:?}", worst.map(|w| 20.0 * w.log10()));
        }
    }

    /// What the slower rate cannot hold is gone, and does not come back as something else.
    #[test]
    fn nothing_folds_back() {
        let s = song(96_000, 48_000, [23_000.0, 30_000.0]);
        let x = render(&s, Mode::Original, &plain(44_100));
        let loud = x[4000..18_000].iter().flatten().fold(0.0f32, |m, v| m.max(v.abs()));
        assert!(20.0 * (loud / 0.25).log10() < -110.0, "{loud}");
    }

    #[test]
    fn it_repeats_without_a_gap() {
        // 441 turns fit exactly, so nobody can tell where it begins again.
        let s = song(44_100, 44_100, [441.0, 882.0]);
        for (mode, rate) in [(Mode::Original, 44_100), (Mode::Original, 48_000)] {
            let x = render(&s, mode, &Options { loops: 2, ..plain(rate) });
            assert_eq!(x.len(), rate as usize * 3);
            for (i, f) in x.iter().enumerate().skip(1000).take(x.len() - 2000) {
                let right = 0.25 * (TAU * 441.0 * i as f64 / f64::from(rate)).sin();
                assert!((f64::from(f[0]) - right).abs() < 1e-5, "{i}");
            }
        }
    }

    /// The room still rings from what was loud before, and the new treble goes by it.
    #[test]
    fn jumping_into_a_pause_is_like_getting_there() {
        let sound: Vec<u8> = (0..44_100u32 * 6).flat_map(|i| {
            let g = if (44_100 * 2..44_100 * 3).contains(&i) { 0.5 } else { 0.002 };
            let noise = f64::from(i.wrapping_mul(2_654_435_761) ^ i.wrapping_mul(i) << 7) / f64::from(u32::MAX) - 0.5;
            [((g * noise) * 32_767.0) as i16; 2].map(i16::to_le_bytes).concat()
        }).collect();
        let s = crate::Song::load(&crate::formats::audio::wav(1, 16, 2, 44_100, &sound)).map_err(|e| e.to_string()).unwrap();
        let o = Options { edge: [11_000.0, -12.0], ..plain(48_000) };
        let whole = render(&s, Mode::Enhanced, &o);
        for at in [3.3, 4.0] {
            let mut p = Player::new(&s, Mode::Enhanced, &o);
            p.seek(at);
            let (from, mut block) = (p.frame(), super::super::Block::default());
            let (mut off, mut all) = (0.0, 0.0);
            while p.frame() < from + 9600 && p.next_block(&mut block) {
                let here = p.frame() - block.frames.len();
                for (a, b) in block.frames.iter().zip(&whole[here..]) {
                    off += (a[0] - b[0]).powi(2);
                    all += b[0].powi(2);
                }
            }
            assert!(off < all * 1e-3, "{at}: {}", 10.0 * (off / all).log10());
        }
    }

    #[test]
    fn it_can_end_after_any_pass() {
        let s = song(44_100, 30_000, [440.0, 700.0]);
        let mut p = Player::new(&s, Mode::Enhanced, &Options { loops: 1, ..plain(44_100) });
        p.seek(1.0);
        let (mut block, mut n) = (super::super::Block::default(), 0);
        while p.next_block(&mut block) {
            n = p.frame();
        }
        assert!(n >= 60_000, "{n}");
    }

    #[test]
    fn jumping_there_is_like_getting_there() {
        let s = song(44_100, 200_000, [440.0, 5000.0]);
        for (mode, rate, near) in [(Mode::Original, 48_000, 0.0), (Mode::Clean, 44_100, 0.0), (Mode::Enhanced, 48_000, 0.01)] {
            for headphones in [false, true] {
                let o = Options { headphones, room: 0.0, ..plain(rate) };
                let whole = render(&s, mode, &o);
                let mut p = Player::new(&s, mode, &o);
                p.seek(2.0);
                let (from, mut block) = (p.frame(), super::super::Block::default());
                assert!(p.next_block(&mut block));
                let near = if headphones { f32::max(near, 1e-6) } else { near };
                assert!(block.frames.iter().zip(&whole[from..]).all(|(a, b)| (a[0] - b[0]).abs() <= near && (a[1] - b[1]).abs() <= near), "{mode:?}");
            }
        }
    }

    /// One may change modes while it plays, so all of them must be at the same place.
    #[test]
    fn every_mode_keeps_the_time() {
        let s = song(44_100, 88_200, [300.0, 700.0]);
        let plain_one = render(&s, Mode::Original, &plain(48_000));
        for mode in Mode::ALL {
            for headphones in [false, true] {
                let x = render(&s, mode, &Options { headphones, room: 0.0, ..plain(48_000) });
                let like = |shift: i64| -> f64 { (20_000..60_000).map(|i| f64::from(plain_one[i][0]) * f64::from(x[(i as i64 + shift) as usize][0])).sum() };
                let best = (-40..=40).max_by(|a, b| like(*a).total_cmp(&like(*b))).unwrap();
                assert!(best.abs() <= 6, "{mode:?} {headphones}: {best}");
            }
        }
    }
}
