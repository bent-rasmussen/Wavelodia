//! Reads samples along the smooth curve they were taken from, at any speed.
use super::dsp::{Care, kaiser_sinc};
use super::Grade;
use super::front::Stretch;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, OnceLock, PoisonError};

const PHASES: usize = 1024;
/// Filters per octave for samples that are read faster than they are heard.
const STEPS: f64 = 4.0;
/// What is above the top may fold back so far that nobody hears it.
const SLACK: f64 = 1.167;
/// The longest filter, unless even that is not enough for a sample read `FASTEST` times as fast as it is heard.
const LONGEST: usize = 1024;
const FASTEST: usize = 8;
/// Filters from this length on are used only once for every point, to put `DENSE` in place of it. Between those,
/// `SHORT` of them are enough.
const LONG: usize = 128;
const DENSE: usize = 4;
const SHORT: usize = 16;
/// So many points ahead are needed for that, and so many in all.
const AHEAD: usize = SHORT / 2 / DENSE;
const AROUND: usize = SHORT / DENSE + 2;

struct Bank {
    taps: usize,
    phases: usize,
    /// `phases + 1` rows of `taps`.
    kernel: Vec<f32>,
}

impl Bank {
    /// Falls off right at the edge of what the samples can hold, or of what is `faster` lower than that.
    fn new(taps: usize, care: Care, faster: f64) -> Self {
        Self::with(taps, care, faster, (((PHASES * care.finer()) as f64 / faster) as usize).max(64))
    }

    fn with(taps: usize, care: Care, faster: f64, phases: usize) -> Self {
        let cutoff = (0.5 - 0.9 * care.slower() / taps as f64) / faster;
        let taps = ((taps as f64 * faster) as usize).next_multiple_of(8);
        let mut kernel = Vec::with_capacity((phases + 1) * taps);
        for p in 0..=phases {
            let row: Vec<f64> = (0..taps).map(|i| kaiser_sinc(i as f64 - (taps / 2 - 1) as f64 - p as f64 / phases as f64, (taps / 2) as f64, cutoff, care.beta())).collect();
            let sum: f64 = row.iter().sum();
            kernel.extend(row.iter().map(|v| (v / sum) as f32));
        }
        Self { taps, phases, kernel }
    }

    fn at(&self, window: &[f32], frac: f64) -> f32 {
        let x = frac * self.phases as f64;
        let p = (x as usize).min(self.phases - 1);
        let f = (x - p as f64) as f32;
        let row = |p: usize| &self.kernel[p * self.taps..][..self.taps];
        crate::wide::between(window, row(p), row(p + 1), f)
    }
}

/// The filters, each made when it is first needed.
pub struct Curve {
    taps: usize,
    care: Care,
    /// From points to dense points, and from those to any place between them.
    dense: Option<[Bank; 2]>,
    banks: Vec<OnceLock<Bank>>,
}

impl Curve {
    /// Making the filters takes about as long as playing for a second, so all songs share them.
    pub fn shared(&Grade { curve_taps, care, .. }: &Grade) -> Arc<Self> {
        static ALL: LazyLock<Mutex<HashMap<(usize, Care), Arc<Curve>>>> = LazyLock::new(Mutex::default);
        ALL.lock().unwrap_or_else(PoisonError::into_inner).entry((curve_taps, care)).or_insert_with(|| Arc::new(Self::new(curve_taps, care))).clone()
    }

    fn new(taps: usize, care: Care) -> Self {
        let most = ((LONGEST / taps).max(FASTEST) as f64).log2() * STEPS;
        let dense = (taps >= LONG).then(|| [Bank::with(taps, care, 1.0, DENSE), Bank::with(SHORT, Care::Utmost, 1.0, 2 * PHASES)]);
        Self { taps, care, dense, banks: (0..=most as usize).map(|_| OnceLock::new()).collect() }
    }

    /// Which filter keeps everything out that `step` points at a time are too few for.
    fn which(&self, step: f64) -> usize {
        // Most need none, and a logarithm for every point would take longer than all the rest of this.
        if step <= SLACK {
            return 0;
        }
        ((STEPS * (step / SLACK).log2()).ceil().max(0.0) as usize).min(self.banks.len() - 1)
    }

    fn bank(&self, n: usize) -> &Bank {
        self.banks[n].get_or_init(|| Bank::new(self.taps, self.care, (n as f64 / STEPS).exp2()))
    }
}

/// A sample being played.
pub struct Strand {
    now: Stretch,
    at: usize,
    pub then: Option<Stretch>,
    /// The last points, twice over, so that they are always in one piece. Filters read the middle of them.
    window: Vec<f32>,
    head: usize,
    frac: f64,
    /// The highest filter there is room for.
    most: usize,
    /// How fast it was read last, and with which filter. That seldom changes from one point to the next.
    usual: (f64, usize),
    dense: Option<Dense>,
}

/// The same around the place that is heard, with `DENSE` points for each.
struct Dense {
    points: [f32; AROUND * DENSE],
    /// So many of the last points have not been worked out yet. Nobody has listened since.
    behind: usize,
}

impl Dense {
    /// `window` ends with the last point that has been read.
    fn follow(&mut self, window: &[f32], long: &Bank) {
        for late in (0..std::mem::take(&mut self.behind)).rev() {
            self.points.copy_within(DENSE.., 0);
            let end = window.len() - late;
            let x = &window[end - long.taps..end];
            for (k, v) in self.points[(AROUND - 1) * DENSE..].iter_mut().enumerate() {
                *v = crate::wide::by(x, &long.kernel[k * long.taps..][..long.taps]);
            }
        }
    }

    fn at(&self, frac: f64, short: &Bank) -> f32 {
        let x = frac * DENSE as f64;
        let i = (x as usize).min(DENSE - 1);
        // The place that is heard lies `AHEAD` points before the last.
        let from = (AROUND - 1 - AHEAD) * DENSE + i + 1 - SHORT / 2;
        short.at(&self.points[from..from + SHORT], x - i as f64)
    }
}

impl Strand {
    /// Begins `frac` of a point after the first. `step` is how fast it will be read at first.
    pub fn new(now: Stretch, then: Option<Stretch>, curve: &Curve, step: f64, frac: f64) -> Self {
        // It may go up by as much as an octave.
        let most = curve.which(step * 2.0);
        let dense = curve.dense.as_ref().filter(|_| most == 0).map(|_| Dense { points: [0.0; AROUND * DENSE], behind: 0 });
        let taps = if dense.is_some() { curve.taps } else { curve.bank(most).taps };
        let (room, ahead) = if dense.is_some() { (taps + AROUND, taps / 2 + AHEAD) } else { (taps, taps / 2) };
        let mut s = Self { now, at: 0, then, window: vec![0.0; room * 2], head: 0, frac, most, usual: (0.0, 0), dense };
        // Read ahead to the middle of the filter, so that the start is on time.
        (0..=ahead).for_each(|_| s.pull());
        s
    }

    /// Nothing more will come of it.
    pub fn is_over(&self) -> bool {
        self.at >= self.now.len && self.then.as_ref().is_none_or(|s| s.len == 0)
    }

    /// Whether what is left of it only dies away, as a drum does. `speed` is how many points are heard in a second. Speech
    /// and a beat with several strokes grow louder again, and a loop goes on for ever.
    pub fn dies_away(&self, speed: f64) -> bool {
        !self.is_over() && dies_away(&self.now, self.at, self.then.as_ref(), speed)
    }

    /// Whether it is 12 dB softer a quarter of a second after it was loudest, as drums are, and chords are not.
    pub fn falls_fast(&self, speed: f64) -> bool {
        falls_fast(&self.now, speed)
    }

    /// How many points it repeats, if it has got as far as its loop.
    pub fn turns(&self) -> Option<usize> {
        let next = self.then.as_ref()?;
        (Arc::ptr_eq(&next.data, &self.now.data) && (next.start, next.len) == (self.now.start, self.now.len)).then_some(next.len)
    }

    fn pull(&mut self) {
        while self.at >= self.now.len {
            let Some(next) = self.then.clone().filter(|s| s.len > 0) else { break };
            (self.now, self.at) = (next, 0);
        }
        let v = if self.at < self.now.len { self.now.data[self.now.start + self.at] } else { 0.0 };
        self.at = (self.at + 1).min(self.now.len.max(self.at));
        let taps = self.window.len() / 2;
        self.window[self.head] = v;
        self.window[self.head + taps] = v;
        self.head = if self.head + 1 == taps { 0 } else { self.head + 1 };
        if let Some(d) = &mut self.dense {
            d.behind = (d.behind + 1).min(AROUND);
        }
    }

    pub fn next(&mut self, curve: &Curve, step: f64) -> f32 {
        if let (Some(d), Some([long, short])) = (&mut self.dense, &curve.dense) {
            if d.behind > 0 {
                d.follow(&self.window[self.head..][..self.window.len() / 2], long);
            }
            let v = d.at(self.frac, short);
            self.skip(step);
            return v;
        }
        if step != self.usual.0 {
            self.usual = (step, curve.which(step).min(self.most));
        }
        let bank = curve.bank(self.usual.1);
        let from = self.head + (self.window.len() / 2 - bank.taps) / 2;
        let v = bank.at(&self.window[from..from + bank.taps], self.frac);
        self.skip(step);
        v
    }

    /// The same as so many `pull`, but for what the filters have read.
    fn leap(&mut self, mut points: usize) {
        loop {
            let left = self.now.len.saturating_sub(self.at);
            if points <= left {
                self.at += points;
                return;
            }
            let Some(next) = self.then.clone().filter(|s| s.len > 0) else {
                self.at = self.at.max(self.now.len);
                return;
            };
            // Rounds of a loop end where they began.
            points = (points - left - 1) % next.len + 1;
            (self.now, self.at) = (next, 0);
        }
    }

    pub fn skip(&mut self, step: f64) {
        self.frac += step;
        // Far ahead only the last points matter.
        let window = self.window.len() / 2;
        if self.frac >= (2 * window) as f64 {
            let far = (self.frac as usize) - window;
            self.leap(far);
            self.frac -= far as f64;
        }
        while self.frac >= 1.0 {
            self.frac -= 1.0;
            self.pull();
        }
    }
}

/// See `Strand::dies_away`; `at` is how much of it has been heard.
pub fn dies_away(now: &Stretch, at: usize, then: Option<&Stretch>, speed: f64) -> bool {
    const LONGEST: f64 = 2.0;
    let part = |s: &Stretch| s.data.get(s.start..s.start + s.len).unwrap_or_default().to_vec();
    if then.is_some_and(|s| part(s).iter().any(|v| v.abs() > 0.01)) {
        return false;
    }
    let Some(left) = now.data.get(now.start + at..now.start + now.len).filter(|l| l.len() as f64 <= speed * LONGEST) else { return false };
    // A fiftieth of a second at a time, and hiss may go up and down a little.
    let mut least = f32::MAX;
    left.chunks((speed / 50.0) as usize + 8).all(|x| {
        let loud = (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
        let falls = loud <= least * 1.6 + 0.004;
        least = least.min(loud);
        falls
    })
}

/// See `Strand::falls_fast`.
pub fn falls_fast(now: &Stretch, speed: f64) -> bool {
    let block = (speed / 50.0) as usize + 8;
    let loud: Vec<f32> = now.data.get(now.start..now.start + now.len).unwrap_or_default().chunks(block).map(|x| x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).collect();
    let (top, most) = loud.iter().enumerate().fold((0, 0.0), |m, (i, l)| if *l > m.1 { (i, *l) } else { m });
    loud.iter().skip(top + 1).take(12).any(|l| *l < most / 16.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::{PI, TAU};

    #[test]
    fn a_leap_ends_where_single_steps_do() {
        let part = |start: usize, len: usize| Stretch { data: (0..9000).map(|i| (i as f32 * 0.37).sin()).collect::<Vec<_>>().into(), start, len };
        let curve = Curve::new(32, Care::Usual);
        for (now, then) in [(part(0, 9000), None), (part(5, 700), Some(part(100, 1))), (part(0, 2000), Some(part(1500, 500))), (part(0, 3), Some(part(7, 8000)))] {
            for step in [40.0, 700.25, 1999.5, 2000.0, 2500.75, 100_000.5] {
                let mut s = [0; 2].map(|_| Strand::new(now.clone(), then.clone(), &curve, 1.0, 0.25));
                for _ in 0..3 {
                    s[0].skip(step);
                    // Never far enough at once to leap.
                    (0..(step * 4.0) as usize).for_each(|_| s[1].skip(0.25));
                    let [a, b] = &mut s;
                    assert_eq!((a.frac, a.is_over(), a.at % a.now.len, a.now.start), (b.frac, b.is_over(), b.at % b.now.len, b.now.start), "{} {step}", now.len);
                    assert!((0..200).all(|_| a.next(&curve, 0.5) == b.next(&curve, 0.5)), "{} {step}", now.len);
                }
            }
        }
    }

    #[test]
    fn a_drum_dies_away_and_speech_does_not() {
        let mut chance = 1u32;
        let mut hiss = |len: usize, loud: &dyn Fn(f64) -> f64| -> Arc<[f32]> {
            (0..len).map(|i| {
                chance = chance.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (f64::from(chance) / f64::from(u32::MAX) - 0.5) as f32 * loud(i as f64 / 8000.0) as f32
            }).collect()
        };
        let curve = Curve::new(32, Care::Usual);
        let dies = |data: &Arc<[f32]>, from: usize, then: Option<Stretch>| {
            let now = Stretch { data: data.clone(), start: from, len: data.len() - from };
            Strand::new(now, then, &curve, 0.2, 0.0).dies_away(8000.0)
        };
        let drum = hiss(6000, &|t| (-t * 8.0).exp());
        assert!((0..5500).step_by(500).all(|from| dies(&drum, from, None)));
        assert!(!dies(&drum, 0, Some(Stretch { data: drum.clone(), start: 0, len: 2000 })), "a loop");
        let quiet: Arc<[f32]> = vec![0.0; 2].into();
        assert!(dies(&drum, 0, Some(Stretch { data: quiet, start: 0, len: 2 })), "the silence that ProTracker goes round in");
        let twice = hiss(6000, &|t| (-(t % 0.3) * 12.0).exp());
        assert!(!dies(&twice, 0, None) && dies(&twice, 4900, None), "two strokes, and the last of them");
        assert!(!dies(&hiss(17_000, &|_| 1.0), 0, None), "too long for a drum");
        let falls = |data: &Arc<[f32]>| Strand::new(Stretch { data: data.clone(), start: 0, len: data.len() }, None, &curve, 0.2, 0.0).falls_fast(8000.0);
        assert!(falls(&drum) && !falls(&hiss(6000, &|t| (-t * 3.0).exp())) && !falls(&hiss(6000, &|_| 1.0)) && !falls(&hiss(100, &|_| 1.0)) && !falls(&hiss(0, &|_| 1.0)));
        assert!(falls(&hiss(6000, &|t| (t * 10.0).min(1.0) * (-(t - 0.1).max(0.0) * 8.0).exp())), "it may take a moment to begin");
    }

    /// Plays a sine of `f` cycles per sample at `step`, and gives what was lost of it and the noise beside it, in dB.
    fn sine(taps: usize, care: Care, f: f64, step: f64) -> (f64, f64) {
        let data: Vec<f32> = (0..30_000).map(|i| (0.9 * (TAU * f * i as f64).sin()) as f32).collect();
        let len = data.len();
        let curve = Curve::new(taps, care);
        let mut s = Strand::new(Stretch { data: data.into(), start: 0, len }, None, &curve, step, 0.0);
        let y: Vec<f64> = (0..((len - 200) as f64 / step) as usize).map(|_| f64::from(s.next(&curve, step))).skip(400).collect();
        // The best fitting sine, under a window that falls off smoothly.
        let w = |i: usize| (PI * (i as f64 + 0.5) / y.len() as f64).sin().powi(4);
        let (mut ss, mut sc, mut cc, mut ys, mut yc) = (0.0, 0.0, 0.0, 0.0, 0.0);
        for (i, v) in y.iter().enumerate() {
            let ((s, c), w) = ((TAU * f * step * i as f64).sin_cos(), w(i));
            ss += w * s * s;
            sc += w * s * c;
            cc += w * c * c;
            ys += w * v * s;
            yc += w * v * c;
        }
        let det = ss * cc - sc * sc;
        let (a, b) = ((ys * cc - yc * sc) / det, (yc * ss - ys * sc) / det);
        let (mut noise, mut all) = (0.0, 0.0);
        for (i, v) in y.iter().enumerate() {
            let (s, c) = (TAU * f * step * i as f64).sin_cos();
            noise += w(i) * (v - a * s - b * c).powi(2);
            all += w(i) * (a * s + b * c).powi(2);
        }
        (20.0 * (a.hypot(b) / 0.9).log10(), 10.0 * (all / noise).log10())
    }

    /// The way the makers of libsamplerate test theirs: worst signal-to-noise ratio, and the part of the band that loses less than 3 dB.
    #[test]
    fn samples_are_read_cleanly() {
        for (taps, care, clean, wide) in [(32, Care::Usual, 80.0, 0.9), (128, Care::Usual, 80.0, 0.95), (512, Care::Utmost, 130.0, 0.985)] {
            let noise = [0.02, 0.11, 0.23, 0.31, 0.4].iter().flat_map(|&f| [0.137, 0.5, 0.731, 0.9973].map(|step| sine(taps, care, f, step).1)).fold(f64::MAX, f64::min);
            let (mut lo, mut hi) = (0.35, 0.499);
            for _ in 0..12 {
                let mid = (lo + hi) / 2.0;
                if sine(taps, care, mid, 0.5).0 > -3.0 { lo = mid } else { hi = mid }
            }
            println!("{taps} taps: signal to noise {noise:.1} dB, bandwidth {:.1} %", lo * 200.0);
            assert!(noise > clean && lo * 2.0 > wide);
        }
    }

    /// A tone that is too high to be heard once the sample is sped up does not come back as a lower one.
    #[test]
    fn fast_samples_do_not_fold() {
        for (taps, care, step) in [1.6, 2.3, 4.0, 7.9].into_iter().flat_map(|step| [(32, Care::Usual, step), (128, Care::Usual, step), (512, Care::Utmost, step)]) {
            // As cycles per frame that comes out: what is kept, and what is not.
            let low = sine(taps, care, 0.38 / step, step);
            assert!(low.0 > -1.0 && low.1 > 70.0, "{step} {low:?}");
            // At 48 kHz these would come back at 18 and 14 kHz.
            for (high, most) in [(0.62, 0.01), (0.7, 0.001)] {
                let data: Vec<f32> = (0..60_000).map(|i| (TAU * high / step * i as f64).sin() as f32).collect();
                let len = data.len();
                let curve = Curve::new(taps, care);
                let mut s = Strand::new(Stretch { data: data.into(), start: 0, len }, None, &curve, step, 0.0);
                let loud = (0..5000).map(|_| s.next(&curve, step)).skip(600).fold(0.0f32, |a, v| a.max(v.abs()));
                assert!(loud < most, "{taps} {step} {high}: {loud}");
            }
        }
    }
}
