//! Hits that were cut short go on dying away.
//!
//! Memory was dear, so many drums stop while they can still be heard. What comes after is made from the end of the sample
//! itself: a model tells how each point follows from those before it (Burg), and is then left to run by itself. Tones ring on
//! as tones, and what cannot be foretold goes on as hiss of the same colour. How fast it is to fall can only be told roughly
//! by how fast it fell so far; see docs/techniques.md.

/// The end of the sample that the model is made from, in seconds, and how far back it looks.
const LEARN: f64 = 0.25;
const REACH: f64 = 0.0145;
const LONGEST: f64 = 2.0;
/// From real hits that were whole: the speed is 2 to the power of this and of so much of the speed so far, in dB a second.
const SPEED: [f64; 2] = [3.4, 0.4];
/// Rather too short than too long.
const QUICKER: f64 = 1.4;
/// How far below its loudest a hit is where it was cut, in dB. One that has hardly fallen was held and stopped on purpose.
const CUT: [f64; 2] = [-35.0, -8.0];
/// Points per second. Broken songs can ask for anything, and the model gets slow when there are very many.
const RATES: std::ops::RangeInclusive<f64> = 4_000.0..=100_000.0;

fn loudness(x: &[f32], block: usize) -> Vec<f64> {
    x.chunks_exact(block).map(|c| (c.iter().map(|&v| f64::from(v).powi(2)).sum::<f64>() / block as f64).sqrt()).collect()
}

/// How each point follows from the `order` before it, and the power of what does not.
pub(super) fn model(x: &[f64], order: usize) -> (Vec<f64>, f64) {
    let (mut f, mut b) = (x.to_vec(), x.to_vec());
    let (mut a, mut left) = (vec![1.0], x.iter().map(|v| v * v).sum::<f64>() / x.len() as f64);
    for m in 1..=order {
        let (mut both, mut all) = (0.0, 1e-15);
        for i in m..x.len() {
            both += f[i] * b[i - 1];
            all += f[i] * f[i] + b[i - 1] * b[i - 1];
        }
        let k = -2.0 * both / all;
        a.push(0.0);
        a = (0..=m).map(|i| a[i] + k * a[m - i]).collect();
        left *= 1.0 - k * k;
        for i in (m..x.len()).rev() {
            (f[i], b[i]) = (f[i] + k * b[i - 1], b[i - 1] + k * f[i]);
        }
    }
    (a, left)
}

/// Where the hit was cut and what is to come after that; `None` if it is not one, or is over by itself.
pub fn after(x: &[f32], rate: f64) -> Option<(usize, Vec<f32>)> {
    if !RATES.contains(&rate) {
        return None;
    }
    let db = |v: f64| 20.0 * (v + 1e-9).log10();
    let block = ((rate * 0.005) as usize).max(8);
    let e = loudness(x, block);
    let (peak, top) = e.iter().enumerate().fold((0, 0.0), |m, (i, &v)| if v > m.1 { (i, v) } else { m });
    if x.len() as f64 > 3.0 * rate || top < 0.01 || peak as f64 > 0.3 * e.len() as f64 || (e.len() - peak) * block < (rate * 0.04) as usize {
        return None;
    }
    // It only dies away, 20 ms at a time, and is 12 dB softer within a quarter of a second, as drums are.
    let slow = loudness(&x[peak * block..], block * 4);
    let mut least = f64::MAX;
    let falls = slow.iter().all(|&v| { let ok = v <= least * 1.6 + 0.004; least = least.min(v); ok });
    if !falls || !slow.iter().take(13).any(|&v| v < slow[0] / 4.0) {
        return None;
    }
    // Some were faded out over the last few points, so that they would not click.
    let mut n = e.len();
    while n > e.len() - 3 && e[n - 1] < 0.4 * (e[n - 5..n - 1].iter().sum::<f64>() / 4.0) {
        n -= 1;
    }
    let end = db((e[n - 4..n].iter().map(|v| v * v).sum::<f64>() / 4.0).sqrt() / top);
    if !(CUT[0]..=CUT[1]).contains(&end) {
        return None;
    }
    let n = if n < e.len() { n * block } else { x.len() };
    let since = n - peak * block;
    let speed = (SPEED[0] + SPEED[1] * (-end / (since as f64 / rate)).log2()).exp2() * QUICKER;
    let len = (((60.0 + end) / speed).min(LONGEST) * rate) as usize;
    let last = &x[n - ((since as f64 * 0.85).min(LEARN * rate) as usize).max(96).min(n)..n];
    let order = (last.len() / 3).min((REACH * rate) as usize);
    // As loud all the way, so that the model hears the sound and not its fall.
    let blocks: Vec<(f64, f64)> = last.chunks(block * 2).enumerate().map(|(i, c)| (((i * block * 2) as f64 + c.len() as f64 / 2.0), db((c.iter().map(|&v| f64::from(v).powi(2)).sum::<f64>() / c.len() as f64).sqrt()))).collect();
    let k = blocks.len() as f64;
    let (mt, ml) = (blocks.iter().map(|b| b.0).sum::<f64>() / k, blocks.iter().map(|b| b.1).sum::<f64>() / k);
    let fall = (blocks.iter().map(|b| (b.0 - mt) * (b.1 - ml)).sum::<f64>() / (blocks.iter().map(|b| (b.0 - mt).powi(2)).sum::<f64>() + 1e-9)).min(0.0);
    let mut y: Vec<f64> = last.iter().enumerate().map(|(i, &v)| f64::from(v) * 10f64.powf(fall * (last.len() - i) as f64 / 20.0)).collect();
    let (a, left) = model(&y, order);
    let from = y.len();
    let mut seed = 1u32;
    let mut chance = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        f64::from(seed as i32) / f64::from(i32::MAX)
    };
    for i in from..from + len {
        // Three of them make it nearly normal.
        let new = (chance() + chance() + chance()) * left.sqrt();
        let told: f64 = a[1..].iter().zip(y[i - order..].iter().rev()).map(|(a, y)| a * y).sum();
        y.push(new - told);
    }
    let fade = len / 4;
    Some((n, y[from..].iter().enumerate().map(|(i, v)| {
        let end = if i + fade < len { 1.0 } else { (0.5 * std::f64::consts::PI * (i + fade - len) as f64 / fade as f64).cos().powi(2) };
        (v * 10f64.powf(-speed * (i + 1) as f64 / rate / 20.0) * end) as f32
    }).collect()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    /// A drum with a tone and hiss, that falls by `fall` dB a second.
    fn drum(seconds: f64, fall: f64) -> Vec<f32> {
        let mut seed = 7u32;
        (0..(seconds * 11_000.0) as usize).map(|i| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let t = i as f64 / 11_000.0;
            ((0.7 * (TAU * 180.0 * t).sin() + 0.2 * f64::from(seed as i32) / f64::from(i32::MAX)) * 10f64.powf(-fall * t / 20.0)) as f32
        }).collect()
    }

    #[test]
    fn a_drum_that_was_cut_rings_out_in_tune_and_others_are_left_alone() {
        let whole = drum(1.0, 75.0);
        let cut = &whole[..2750];
        let (n, tail) = after(cut, 11_000.0).unwrap();
        assert_eq!(n, cut.len());
        // Its tone goes on where it was, against the drum as it would have been.
        let power = |x: &[f32]| x.iter().map(|v| v * v).sum::<f32>();
        let both = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f32>() / (power(a) * power(b)).sqrt();
        assert!(both(&tail[..300], &whole[n..n + 300]) > 0.9, "{}", both(&tail[..300], &whole[n..n + 300]));
        // It is over in the end, and never grows.
        assert!(tail.len() < 11_000 && tail.iter().rev().take(200).all(|v| v.abs() < 0.001));
        assert!(tail.iter().all(|v| v.abs() < 0.12));
        // One that is over by itself, one that is held, a beat of two strokes, and nothing at all.
        assert!(after(&whole, 11_000.0).is_none());
        assert!(after(&drum(0.25, 10.0), 11_000.0).is_none());
        assert!(after(&[cut, cut].concat(), 11_000.0).is_none());
        for x in [&[][..], &[0.0; 5000], &[1.0; 7], &[f32::NAN; 900], &whole[..450]] {
            let _ = after(x, 11_000.0);
        }
        // However many points there are in a second, it does no harm.
        for rate in [0.0, 1.0, 100.0, 3999.0, 4000.0, 5000.0, 44_100.0, 100_000.0, 1e9, f64::NAN, f64::INFINITY] {
            for n in [1, 50, 96, 160, 165, 400, 1500, 2750] {
                assert!(after(&whole[..n], rate).is_none_or(|(at, tail)| at <= n && tail.len() <= 200_000 && tail.iter().all(|v| v.abs() < 1.0)));
            }
        }
    }
}
