//! Hiss in recordings that go round.
//!
//! Many strings and choirs of the nineties were sampled with the noise of the synthesizer and the sampler in them. A loop
//! says the same second of it again and again, and that is easier to hear than hiss that never repeats itself. But a loop
//! has no end, so it can be looked at for as long as it takes to tell tones from what lies between them.
//!
//! What does not stand out above its neighbours is turned down, never taken away, and only where there are clear tones
//! to be found: a loop of a drum or of the wind is all hiss, and is left alone.
use super::dsp::fft;
use std::collections::VecDeque;
use std::f64::consts::TAU;

type Wave = Vec<(f64, f64)>;

/// Neighbours on each side among which the level of the hiss is looked for, and over which it is evened out.
const AROUND: usize = 24;
const EVEN: usize = 16;
/// Moments before and after that are judged together, or what is left of the hiss would twinkle.
const CALM: usize = 2;
/// How much more is taken than the usual level of the hiss, since it goes up and down.
const OVER: f64 = 2.0;
/// Moments that are enough to know a loop by, however long it is.
const MOMENTS: usize = 300;
/// How far the hiss is turned down at most, in dB, and how much any octave may lose with all that is in it: where there
/// is little else than hiss, it is the treble of the sound.
const MOST: f64 = 12.0;
const LOSS: f64 = 4.0;

/// What is known about the hiss of a loop.
#[derive(Debug, Clone)]
pub struct Hiss {
    /// How strong it is at each frequency.
    level: Vec<f64>,
    /// How much of the power around there goes if nothing is left of the hiss.
    share: Vec<f64>,
    /// All of it against all of the tones, in dB.
    pub against: f64,
    /// How unsteady it is: 0 dB for hiss that is always there, more for what comes and goes.
    pub unsteady: f64,
}

/// How many points are looked at together: about a fifth of a second at the usual rates.
fn size(up: usize) -> usize {
    8192 / up.clamp(1, 4)
}

fn window(n: usize) -> Vec<f64> {
    // Used twice, and four of those on top of each other add up to 2.
    (0..n).map(|i| (0.5 - 0.5 * (TAU * i as f64 / n as f64).cos()).sqrt()).collect()
}

fn look(at: impl Fn(usize) -> f32, window: &[f64]) -> Wave {
    let mut a: Wave = window.iter().enumerate().map(|(i, w)| (f64::from(at(i)) * w, 0.0)).collect();
    fft(&mut a, false);
    a.truncate(window.len() / 2 + 1);
    a
}

fn power(v: &(f64, f64)) -> f64 {
    v.0 * v.0 + v.1 * v.1
}

fn median(mut x: Vec<f64>, part: f64) -> f64 {
    let at = ((x.len() - 1) as f64 * part) as usize;
    *x.select_nth_unstable_by(at, f64::total_cmp).1
}

/// Listens to a loop. `up` is how much finer it is going to be, which tells how fast it is played; `None` if it is too short.
pub fn listen(l: &[f32], up: usize) -> Option<Hiss> {
    let n = size(up);
    if l.len() < n {
        return None;
    }
    let window = window(n);
    let moments = l.len().div_ceil(n / 4).min(MOMENTS);
    // A sample that lies beside nought has no tone there.
    let beside = l.iter().sum::<f32>() / l.len() as f32;
    let frames: Vec<Vec<f64>> = (0..moments).map(|f| look(|i| l[(f * l.len() / moments + i) % l.len()] - beside, &window).iter().map(power).collect()).collect();
    // The usual strength of each frequency, and what is usual among its neighbours.
    let usual: Vec<f64> = (0..=n / 2).map(|k| median(frames.iter().map(|f| f[k]).collect(), 0.5)).collect();
    let near = |x: &[f64], k: usize, by: usize| x[k.saturating_sub(by)..(k + by + 1).min(x.len())].to_vec();
    let floor: Vec<f64> = (0..=n / 2).map(|k| (median(near(&usual, k, AROUND), 0.4) + 1e-12).ln()).collect();
    let level: Vec<f64> = (0..=n / 2).map(|k| {
        let near = near(&floor, k, EVEN);
        (near.iter().sum::<f64>() / near.len() as f64).exp()
    }).collect();
    let mean: Vec<f64> = (0..=n / 2).map(|k| frames.iter().map(|f| f[k]).sum::<f64>() / frames.len() as f64).collect();
    // The average of hiss is 1.44 times what lies in the middle of it.
    let hiss: f64 = level.iter().zip(&mean).map(|(l, m)| (1.44 * l).min(*m)).sum();
    let tones: f64 = mean.iter().sum::<f64>() - hiss;
    // How much it changes, where there is no tone. A click where the loop is joined does not count.
    let inside = (0..moments).take_while(|f| f * l.len() / moments + n <= l.len()).count();
    let frames = &frames[..if inside < 4 { moments } else { inside }];
    let (mut now, mut all) = (0.0, 0.0);
    for k in (2..n / 2).filter(|&k| usual[k] < 2.0 * level[k]) {
        now += frames.iter().map(|f| f[k]).sum::<f64>() / frames.len() as f64;
        all += 1.44 * median(frames.iter().map(|f| f[k]).collect(), 0.5);
    }
    let unsteady = 10.0 * ((now + 1e-12) / (all + 1e-12)).log10();
    // Half an octave to each side.
    let sums = |x: &mut dyn Iterator<Item = f64>| x.fold(vec![0.0], |mut s, v| {
        s.push(s[s.len() - 1] + v);
        s
    });
    let (noise, whole) = (sums(&mut level.iter().zip(&mean).map(|(l, m)| (OVER * l).min(*m))), sums(&mut mean.iter().copied()));
    let share = (0..=n / 2).map(|k| {
        let (a, b) = (k * 5 / 7, (k * 7 / 5 + 1).min(n / 2 + 1));
        ((noise[b] - noise[a]) / (whole[b] - whole[a] + 1e-12)).clamp(0.0, 1.0)
    }).collect();
    Some(Hiss { level, share, against: 10.0 * ((hiss + 1e-12) / (tones + 1e-12)).log10(), unsteady })
}

impl Hiss {
    /// How much to do about it, from nothing to all. Hiss that is almost as strong as the tones belongs to the sound, and
    /// so does what comes and goes; what is far below them nobody hears.
    fn care(&self) -> f64 {
        let between = |x: f64, none: f64, all: f64| ((x - none) / (all - none)).clamp(0.0, 1.0);
        between(self.against, -12.0, -16.0) * between(self.unsteady, 4.0, 2.0) * between(self.against, -34.0, -30.0)
    }

    pub fn bothers(&self) -> bool {
        self.care() > 0.05
    }

    /// `x`, which goes on into `l` for ever, and `l`, with less of it. Both stay as long as they were.
    pub fn less(&self, x: &[f32], l: &[f32]) -> (Vec<f32>, Vec<f32>) {
        let n = 2 * (self.level.len() - 1);
        let (hop, window) = (n / 4, window(n));
        // The loop is taken from where it has forgotten what came before it.
        let start = x.len() + (2 * n).div_ceil(l.len()) * l.len();
        let whole = start + l.len();
        let at = |i: usize| match i.checked_sub(n) {
            None => 0.0,
            Some(i) if i < x.len() => x[i],
            Some(i) => l[(i - x.len()) % l.len()],
        };
        let count = (whole + n).div_ceil(hop);
        let mut near: VecDeque<Wave> = (0..CALM.min(count)).map(|f| look(|i| at(f * hop + i), &window)).collect();
        let mut out = vec![0.0f64; whole + 3 * n];
        let power_of = |db: f64| 10f64.powf(-db * self.care() / 10.0);
        let least: Vec<f64> = self.share.iter().map(|s| power_of(MOST).max((power_of(LOSS) - 1.0 + s) / (s + 1e-12))).collect();
        for f in 0..count {
            if f + CALM < count {
                near.push_back(look(|i| at((f + CALM) * hop + i), &window));
            }
            if f > CALM {
                near.pop_front();
            }
            let mut a: Wave = near[f.min(CALM)].iter().enumerate().map(|(k, v)| {
                let now = near.iter().map(|f| power(&f[k])).sum::<f64>() / near.len() as f64;
                let gain = (1.0 - OVER * self.level[k] / (now + 1e-12)).max(least[k]).sqrt();
                (v.0 * gain, v.1 * gain)
            }).collect();
            a.resize(n, (0.0, 0.0));
            for k in 1..n / 2 {
                a[n - k] = (a[k].0, -a[k].1);
            }
            fft(&mut a, true);
            for (i, (v, w)) in a.iter().zip(&window).enumerate() {
                out[f * hop + i] += v.0 * w / (2 * n) as f64;
            }
        }
        let mut out: Vec<f32> = out[n..n + whole].iter().map(|&v| v as f32).collect();
        let mut round = out[start..].to_vec();
        // The end runs into what came before the beginning.
        let seam = hop.min(l.len() / 2);
        for (i, before) in out[start - seam..start].iter().enumerate() {
            let v = &mut round[l.len() - seam + i];
            *v += (before - *v) * (i as f32 + 0.5) / seam as f32;
        }
        // The first time around it is a little different. Its end becomes that of all others, if it is the same.
        if x.ends_with(&l[l.len() - seam..]) {
            for i in 0..seam {
                out[x.len() - seam + i] += (out[start - seam + i] - out[x.len() - seam + i]) * (i as f32 + 0.5) / seam as f32;
            }
        }
        out.truncate(x.len());
        (out, round)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEN: usize = 12_000;

    /// White noise in -1..1, the same every time.
    fn noise(seed: u32) -> impl FnMut() -> f32 {
        let mut s = seed;
        move || {
            s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            s as i32 as f32 / i32::MAX as f32
        }
    }

    /// Three notes with overtones, each a whole number of cycles in the loop.
    fn chord() -> Vec<f32> {
        let tones = [220, 277, 331].into_iter().flat_map(|f| (1..12).map(move |h| (f * h, 0.12 / h as f64)));
        let tones: Vec<(usize, f64)> = tones.collect();
        (0..LEN).map(|i| tones.iter().map(|&(f, a)| a * (TAU * (f * i % LEN) as f64 / LEN as f64 + f as f64).sin()).sum::<f64>() as f32).collect()
    }

    fn power(x: impl Iterator<Item = f32>) -> f64 {
        x.map(|v| f64::from(v).powi(2)).sum::<f64>()
    }

    fn with_hiss(x: &[f32], below: f64) -> Vec<f32> {
        let mut n = noise(7);
        let k = (power(x.iter().copied()) / x.len() as f64 * 3.0 * 10f64.powf(-below / 10.0)).sqrt() as f32;
        x.iter().map(|v| v + k * n()).collect()
    }

    fn apart(a: &[f32], b: &[f32]) -> f64 {
        10.0 * (power(b.iter().copied()) / power(a.iter().zip(b).map(|(a, b)| a - b))).log10()
    }

    #[test]
    fn tones_come_out_of_the_hiss_as_they_went_in() {
        let clean = chord();
        for (below, better) in [(18.0, 4.5), (24.0, 4.5)] {
            let l = with_hiss(&clean, below);
            let h = listen(&l, 4).unwrap();
            assert!(h.bothers() && (h.against + below).abs() < 2.0 && h.unsteady.abs() < 1.0, "{h:?}");
            let (first, round) = h.less(&l, &l);
            assert_eq!((first.len(), round.len()), (LEN, LEN));
            assert!(apart(&round, &clean) > below + better, "{below}: {}", apart(&round, &clean));
            // Each tone by itself, against what it was.
            for f in [220, 277, 331, 4 * 220, 5 * 331] {
                let strength = |x: &[f32]| {
                    let (a, b) = x.iter().enumerate().fold((0.0, 0.0), |(a, b), (i, &v)| {
                        let (s, c) = (TAU * (f * i % LEN) as f64 / LEN as f64).sin_cos();
                        (a + f64::from(v) * s, b + f64::from(v) * c)
                    });
                    20.0 * a.hypot(b).log10()
                };
                let off = strength(&round) - strength(&l);
                assert!(off.abs() < 0.3, "{f}: {off} dB");
            }
            // From the first time around into the next, and from there into itself, as smoothly as anywhere else.
            let steps = |x: &[f32]| x.windows(3).map(|w| (w[0] - 2.0 * w[1] + w[2]).abs()).fold(0.0, f32::max);
            for ends in [&first, &round] {
                let around: Vec<f32> = ends[LEN - 4..].iter().chain(&round[..4]).copied().collect();
                assert!(steps(&around) < 1.1 * steps(&round));
            }
        }
    }

    #[test]
    fn what_is_no_hiss_or_nothing_but_hiss_is_left_alone() {
        let mut n = noise(3);
        let wind: Vec<f32> = (0..LEN).map(|_| 0.3 * n()).collect();
        let beside = wind.iter().map(|v| 0.2 * v + 0.5).collect();
        // Four strokes on a drum, with a tone below them.
        let drums: Vec<f32> = (0..LEN).map(|i| (-((i % 3000) as f32) / 300.0).exp() * n() * 0.5 + 0.3 * (TAU as f32 * (i % 120) as f32 / 120.0).sin()).collect();
        for (name, l) in [("chord", chord()), ("wind", wind), ("wind beside nought", beside), ("drums", drums), ("silence", vec![0.0; LEN])] {
            let h = listen(&l, 4).unwrap();
            assert!(!h.bothers(), "{name}: {} dB, {} dB unsteady", h.against, h.unsteady);
        }
        assert!(listen(&chord()[..2000], 4).is_none());
    }

    #[test]
    fn treble_that_is_mostly_hiss_is_hardly_softer() {
        // Tones below, and above them nothing else than hiss.
        let mut n = noise(5);
        let low: Vec<f32> = (0..LEN).map(|i| [300, 377, 451].iter().map(|f| 0.2 * (TAU * (f * i % LEN) as f64 / LEN as f64).sin() as f32).sum::<f32>() + 0.06 * n()).collect();
        let h = listen(&low, 4).unwrap();
        assert!(h.bothers(), "{h:?}");
        let new = h.less(&low, &low).1;
        let treble = |x: &[f32]| 10.0 * power(x.windows(3).map(|w| w[0] - 2.0 * w[1] + w[2])).log10();
        let softer = treble(&low) - treble(&new);
        assert!((1.0..5.0).contains(&softer), "{softer}");
    }

    #[test]
    fn nothing_is_too_odd() {
        let mut n = noise(11);
        for up in [0, 1, 2, 4, 100] {
            for len in [0, 1, 2, 2047, 2048, 2049, 4097, 8191, 8192, 9001] {
                for kind in 0..3 {
                    let l: Vec<f32> = (0..len).map(|i| [1.0, 0.7 * (i as f32 * 0.31).sin() + 0.05 * n(), if i == 5 { -1.0 } else { 0.0 }][kind]).collect();
                    let Some(h) = listen(&l, up) else { continue };
                    assert!(!h.against.is_nan() && !h.unsteady.is_nan());
                    for first in [0, 1, 300, len, 2 * len + 1] {
                        let x: Vec<f32> = (0..first).map(|i| l[i % len]).collect();
                        let (a, b) = h.less(&x, &l);
                        assert_eq!((a.len(), b.len()), (first, len));
                        assert!(a.iter().chain(&b).all(|v| v.abs() < 2.0));
                    }
                }
            }
        }
    }
}
