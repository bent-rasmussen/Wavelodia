//! What a sound became when a synthesizer took it over, told as somebody would who sits at one: the wave it is most like, how
//! many overtones it has, and what becomes of its colour. Nothing is played by this. A wave is only named if it is really like it.
use super::tones::{Finder, turn};

/// The waves that every synthesizer has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wave {
    Sine,
    Saw,
    Square,
    Triangle,
    /// Up for a small part of the turn and down for the rest.
    Pulse,
}

/// What becomes of its colour while it sounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Colour {
    Stays,
    /// As when a filter closes, or opens.
    Darker,
    Brighter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Patch {
    /// The one that it is like, as it comes out of a low-pass filter, if it is like any.
    pub wave: Option<Wave>,
    /// So many overtones count for anything.
    pub overtones: usize,
    pub colour: Colour,
    /// How many dB each of the first ones lies below the strongest.
    pub below: [u8; 32],
}

/// Looks at so many places of a sound, and at this many overtones for the wave.
const PLACES: usize = 16;
const MOST: usize = 64;
/// Overtones weaker than this against the whole are not counted, as a share of the power.
const COUNTS: f64 = 1e-5;
/// So much of the power is in the lowest one of a sine.
const ALONE: f64 = 0.985;
/// The most that may be different from a wave: the square root of the strengths, for ears hear the weak ones too.
const LIKE: f64 = 0.035;
/// With fewer than this many above -30 dB all waves are alike.
const ENOUGH: usize = 5;
/// The colour has changed when its middle has moved by this.
const MOVED: f64 = 1.3;

/// Strength of overtone `k` in a wave.
fn strength(wave: Wave, width: f64, k: usize) -> f64 {
    let n = k as f64;
    let odd = f64::from(k % 2 == 1);
    match wave {
        Wave::Sine => f64::from(k == 1),
        Wave::Saw => 1.0 / n,
        Wave::Square => odd / n,
        Wave::Triangle => odd / (n * n),
        Wave::Pulse => (std::f64::consts::PI * n * width).sin().abs() / n,
    }
}

/// The wave whose overtones are most like these, through the filter that suits it best.
fn wave(strengths: &[f64]) -> Option<Wave> {
    const WIDTHS: [f64; 6] = [0.0625, 0.125, 0.1875, 0.25, 0.33, 0.4];
    let all: f64 = strengths.iter().map(|a| a * a).sum();
    let top = strengths.iter().copied().fold(0.0, f64::max);
    if strengths.first().is_some_and(|a| a * a > ALONE * all) {
        return Some(Wave::Sine);
    }
    if strengths.iter().filter(|a| **a > 0.0316 * top).count() < ENOUGH {
        return None;
    }
    // What lies near the hiss of 8 bits says nothing.
    let seen: Vec<f64> = strengths.iter().map(|a| (a / top).sqrt()).map(|s| if s < 0.09 { 0.0 } else { s }).collect();
    let size: f64 = seen.iter().map(|s| s * s).sum();
    let waves = [(Wave::Saw, 0.5), (Wave::Square, 0.5), (Wave::Triangle, 0.5)].into_iter().chain(WIDTHS.map(|w| (Wave::Pulse, w)));
    let filters = (0..24).flat_map(|c| [2, 4].map(|steep| (1.3 * 1.18_f64.powi(c), steep))).chain([(1e9, 2)]);
    let tried = waves.flat_map(|(w, width)| filters.clone().map(move |f| (w, width, f)));
    let far = tried.map(|(w, width, (corner, steep))| {
        let like: Vec<f64> = (1..=seen.len()).map(|k| (strength(w, width, k) / (1.0 + (k as f64 / corner).powi(2 * steep)).sqrt()).sqrt()).collect();
        let (dot, own) = like.iter().zip(&seen).fold((0.0, 1e-12), |(d, o), (a, b)| (d + a * b, o + a * a));
        // One with a width to choose has to be better than one without.
        ((1.0 - dot * dot / (own * size)) * if w == Wave::Pulse { 1.5 } else { 1.0 }, w)
    });
    far.min_by(|a, b| a.0.total_cmp(&b.0)).filter(|f| f.0 < LIKE).map(|f| f.1)
}

/// Tells what a sound is like, if it can be taken apart.
pub fn patch(x: &[f32], looped: Option<&[f32]>) -> Option<Patch> {
    let (period, _) = turn(x, looped.map_or(0, <[f32]>::len))?;
    let n = (((period / 2.0 - 0.01) as usize).max(1)).min(4 * MOST);
    let far = x.len() as f64 - 2.0 * period;
    let finder = Finder::new(period, 2.0, n);
    let rows: Vec<Vec<f64>> = (0..PLACES).map(|i| period + far * i as f64 / (PLACES - 1) as f64).map(|at| finder.around(x, at).into_iter().skip(1).map(|c| c.0.hypot(c.1)).collect()).collect();
    let power = |k: usize| rows.iter().map(|r| r[k] * r[k]).sum::<f64>();
    let all: Vec<f64> = (0..n).map(power).collect();
    let sum = all.iter().sum::<f64>().max(1e-30);
    // Where the middle of its overtones lies in some of the places, those that are loud before those that are not.
    let middle = |r: &[Vec<f64>]| {
        let (weighed, plain) = r.iter().flat_map(|r| r.iter().enumerate()).fold((0.0, 1e-30), |(w, p), (k, a)| (w + (k + 1) as f64 * a * a, p + a * a));
        (weighed / plain, plain / r.len() as f64)
    };
    let (early, late) = (middle(&rows[1..5]), middle(&rows[9..14]));
    // What has all but gone has no colour.
    let colour = match late.0 / early.0 {
        _ if late.1 < 1e-3 * early.1 => Colour::Stays,
        by if by > MOVED => Colour::Brighter,
        by if by < 1.0 / MOVED => Colour::Darker,
        _ => Colour::Stays,
    };
    let strengths: Vec<f64> = all.iter().take(MOST).map(|p| p.sqrt()).collect();
    let top = strengths.iter().copied().fold(1e-15, f64::max);
    let below = std::array::from_fn(|k| strengths.get(k).map_or(u8::MAX, |s| (20.0 * (top / s.max(1e-15)).log10()).round().min(255.0) as u8));
    Some(Patch { below, wave: wave(&strengths), overtones: all.iter().filter(|p| **p > COUNTS * sum).count().max(1), colour })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    /// A wave in 8 bits, each overtone turned as it likes, through a filter that glides from one corner to another.
    fn made(w: Wave, width: f64, period: f64, corners: [f64; 2]) -> Vec<f32> {
        let n = (period / 2.0) as usize;
        let len = 6000;
        let x: Vec<f64> = (0..len).map(|i| {
            let corner = corners[0] * (corners[1] / corners[0]).powf(i as f64 / f64::from(len));
            (1..n).map(|k| strength(w, width, k) / (1.0 + (k as f64 / corner).powi(4)).sqrt() * (TAU * k as f64 * f64::from(i) / period + (k * k) as f64 * 1.7).sin()).sum()
        }).collect();
        let top = x.iter().fold(0.0, |m: f64, v| m.max(v.abs()));
        x.iter().map(|v| (v / top * 120.0).round() as f32 / 128.0).collect()
    }

    #[test]
    fn a_wave_is_told_by_its_name() {
        for period in [61.3, 127.8] {
            for corner in [6.0, 14.0, 1e6] {
                for (w, width) in [(Wave::Sine, 0.5), (Wave::Saw, 0.5), (Wave::Square, 0.5), (Wave::Pulse, 0.125), (Wave::Pulse, 0.25)] {
                    let p = patch(&made(w, width, period, [corner; 2]), None).unwrap();
                    assert_eq!((p.wave, p.colour), (Some(w), Colour::Stays), "{w:?} {width} {period} {corner} {p:?}");
                }
            }
        }
        assert_eq!(patch(&made(Wave::Sine, 0.5, 61.3, [1e6; 2]), None).unwrap().overtones, 1);
        // Half as strong is 6 dB less.
        assert_eq!(patch(&made(Wave::Saw, 0.5, 127.8, [1e6; 2]), None).unwrap().below[..8], [0, 6, 10, 12, 14, 16, 17, 18]);
        assert!((25..=30).contains(&patch(&made(Wave::Saw, 0.5, 61.3, [1e6; 2]), None).unwrap().overtones));
    }

    #[test]
    fn a_filter_that_moves_is_told() {
        let of = |corners| patch(&made(Wave::Saw, 0.5, 127.8, corners), None).unwrap().colour;
        assert_eq!([of([30.0, 2.0]), of([2.0, 30.0])], [Colour::Darker, Colour::Brighter]);
    }

    /// Organs and bells are no waves of a synthesizer, and nothing is said of hiss.
    #[test]
    fn what_is_like_no_wave_gets_no_name() {
        let own = |strengths: &[f64]| (0..6000).map(|i| strengths.iter().enumerate().map(|(k, a)| a * (TAU * (k + 1) as f64 * f64::from(i) / 100.0 + k as f64).sin()).sum::<f64>() as f32 * 0.2).collect::<Vec<f32>>();
        for s in [&[1.0, 1.0, 0.0, 0.9, 0.0, 0.0, 0.0, 0.8, 0.0, 0.5][..], &[0.1, 0.9, 0.2, 0.1, 0.8, 0.1, 0.6, 0.0, 0.7], &[1.0, 0.3, 0.05]] {
            assert_eq!(patch(&own(s), None).unwrap().wave, None, "{s:?}");
        }
        let mut seed = 1_u32;
        let hiss: Vec<f32> = (0..6000).map(|_| { seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); (seed >> 8) as f32 / (1 << 23) as f32 - 1.0 }).collect();
        assert_eq!(patch(&hiss, None), None);
    }
}
