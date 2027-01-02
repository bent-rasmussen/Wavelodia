//! Tops that were cut off when a sample was recorded too loud.
//!
//! Where a sound was louder than the sampler could take, its tops stand flat at the limit. In a pad or a bass that crackles, and
//! only where it is loud. What is missing can be guessed from the points around it, but a guess may be worse than the flat top,
//! and nobody can tell that from the guess. So each sample has to prove it first: tops of its own that are whole are cut just as
//! much, guessed, and held against what they were. Only if the guess was nearer nearly every time are the others mended, and
//! else they stay as they are. See docs/techniques.md.
//!
//! The limit is the highest point of the sample itself, for many were made softer after they were recorded.

/// So many equal points in a row at the limit are a flat top. Two may be there by chance, but not in so many tops: where a top is narrow,
/// no more than two are cut.
const FLAT: usize = 3;
const TWO: usize = 3;
/// How wide they are, from the narrow ones to those that are so wide that nobody knows what was there. The wider one is the worse the
/// guess, so each kind has to be proven by itself.
const WIDTHS: [usize; 3] = [5, 12, 24];
const MOST: usize = WIDTHS[2];
/// The shortest sample that is looked at. A shorter one is a wave that somebody drew.
const LONG: usize = 1000;
/// Whole tops that are cut to see whether it works, and the fewest that tell.
const TRIED: usize = 32;
const ENOUGH: usize = 12;
/// How much nearer the guess must be in the middle, and how much further off it may be in one of twenty, in dB.
const NEARER: f64 = -3.0;
const SMOOTHER: f64 = -1.0;
const WORST: f64 = 0.0;
/// Errors below this nobody hears.
const FINE: f64 = 0.3 / 128.0;
/// A top is never more than so many times as high as the limit.
const HIGHER: f64 = 1.8;
/// How many points before it foretell one, among how many that is learnt, and how often it is done over.
const ORDER: usize = 32;
const NEAR: usize = 1536;
const ROUNDS: usize = 4;
/// So many points have to be there on each side of a top.
const AROUND: usize = 40;

/// The sample and the loop it goes on with, with whole tops. None if there is nothing to mend, or if it cannot be trusted.
pub fn whole(x: &[f32], looped: Option<&[f32]>) -> Option<(Vec<f32>, Option<Vec<f32>>)> {
    let looped = looped.filter(|l| !l.is_empty());
    match looped {
        // The loop is the end of it.
        Some(l) if x.ends_with(l) => mended(x, x.len() - l.len()).map(|y| {
            let l = y[x.len() - l.len()..].to_vec();
            (y, Some(l))
        }),
        Some(l) => {
            let (a, b) = (mended(x, 0), mended(l, 0));
            (a.is_some() || b.is_some()).then(|| (a.unwrap_or_else(|| x.to_vec()), Some(b.unwrap_or_else(|| l.to_vec()))))
        }
        None => mended(x, 0).map(|y| (y, None)),
    }
}

/// `seam` is where a loop begins in it: a top that goes over that stays as it is, for it has to fit at two places.
fn mended(x: &[f32], seam: usize) -> Option<Vec<f32>> {
    if x.len() < LONG {
        return None;
    }
    let mut out: Option<Vec<f32>> = None;
    for side in [1.0, -1.0] {
        let y: Vec<f64> = x.iter().map(|v| side * f64::from(*v)).collect();
        let top = y.iter().copied().fold(f64::MIN, f64::max);
        let flat: Vec<(usize, usize)> = flat(&y, top).into_iter().filter(|&(a, b)| b - a <= MOST && a > AROUND && b + AROUND < y.len() && !(a <= seam && seam <= b)).collect();
        if top <= 0.0 || flat.is_empty() {
            continue;
        }
        for (i, most) in WIDTHS.into_iter().enumerate() {
            let least = if i == 0 { 0 } else { WIDTHS[i - 1] };
            let these: Vec<(usize, usize)> = flat.iter().copied().filter(|(a, b)| (least + 1..=most).contains(&(b - a))).collect();
            if these.is_empty() {
                continue;
            }
            if !proven(&y, top, &these) {
                continue;
            }
            let out = out.get_or_insert_with(|| x.to_vec());
            for (a, b) in these {
                if let Some(new) = guess(&y, a, b, top) {
                    out[a..b].iter_mut().zip(new).for_each(|(o, n)| *o = (side * n.min(top * HIGHER)) as f32);
                }
            }
        }
    }
    out
}

/// Where it stands still at `top`.
fn flat(y: &[f64], top: f64) -> Vec<(usize, usize)> {
    let mut all = Vec::new();
    let mut from = None;
    for (i, v) in y.iter().chain(&[f64::MIN]).enumerate() {
        match (from, *v >= top) {
            (None, true) => from = Some(i),
            (Some(a), false) => {
                if i - a >= 2 {
                    all.push((a, i));
                }
                from = None;
            }
            _ => {}
        }
    }
    if all.len() < TWO {
        all.retain(|(a, b)| b - a >= FLAT);
    }
    all
}

/// Whether guessing works for this sample.
fn proven(y: &[f64], top: f64, flat: &[(usize, usize)]) -> bool {
    // The highest tops that are whole: those are most like the ones that are not.
    let mut tops: Vec<usize> = (AROUND + MOST..y.len().saturating_sub(AROUND + MOST)).filter(|&i| y[i] >= y[i - 1] && y[i] > y[i + 1] && y[i] < top && y[i] > 0.3 * top).collect();
    tops.sort_by(|a, b| y[*b].total_cmp(&y[*a]));
    tops.truncate(TRIED * 8);
    let cuts: Vec<(usize, usize, f64)> = tops.iter().enumerate().filter_map(|(i, &at)| {
        // As many points as one of those that are to be mended.
        let long = flat[i % flat.len()];
        let (mut a, mut b) = (at, at + 1);
        while b - a < long.1 - long.0 {
            if y[a - 1] >= y[b] { a -= 1 } else { b += 1 }
            if at - a > MOST || b - at > MOST {
                return None;
            }
        }
        let under = y[a - 1].max(y[b]);
        // All of them are above all around, or it is no top of its own.
        let lowest = y[a..b].iter().copied().fold(f64::MAX, f64::min);
        (lowest > under && y[at] - lowest > 1.0 / 128.0).then_some((a, b, lowest))
    }).take(TRIED).collect();
    if cuts.len() < ENOUGH {
        return false;
    }
    // How far off the shape is, and how far off the bends in it are: a bend that was not there is what crackles. The shape may be much
    // nearer and still have a new bend where the guess begins.
    let (mut shape, mut bends): (Vec<f64>, Vec<f64>) = cuts.iter().map(|&(a, b, level)| {
        let mut cut = y.to_vec();
        cut[a..b].iter_mut().for_each(|v| *v = v.min(level));
        let off = |z: &[f64]| {
            let e: Vec<f64> = [0.0; 2].into_iter().chain(z.iter().zip(&y[a..b]).map(|(z, y)| z - y)).chain([0.0; 2]).collect();
            let size = |sum: f64| (sum / (b - a) as f64).sqrt() + FINE;
            (size(e.iter().map(|e| e * e).sum()), size(bent(&e)))
        };
        let was = off(&cut[a..b]);
        guess(&cut, a, b, level).map_or((0.0, 0.0), |new| {
            let is = off(&new);
            (20.0 * (is.0 / was.0).log10(), 20.0 * (is.1 / was.1).log10())
        })
    }).unzip();
    [(&mut shape, NEARER), (&mut bends, SMOOTHER)].into_iter().all(|(off, middle)| {
        off.sort_by(f64::total_cmp);
        off[off.len() / 2] <= middle && off[(off.len() * 19).div_ceil(20).min(off.len()) - 1] <= WORST
    })
}

/// The points from `a` to `b`, none of them below the limit. A top bends down all the way, so it never rises faster than just before it
/// was cut, and never falls faster than just after. A guess does, now and then, and that is worse than a flat top. None if there would
/// be sharper bends than the flat one has, for those are what crackles.
fn guess(y: &[f64], a: usize, b: usize, limit: f64) -> Option<Vec<f64>> {
    /// So many points tell how steep a side is, and each may be one step of 8 bits off.
    const SIDE: usize = 3;
    const STEP: f64 = 1.0 / 128.0;
    let mut all = goes_on(y, a, b, limit)?;
    let steep = |from: &dyn Fn(usize) -> f64| (1..=SIDE).map(|d| ((from(0) - from(d)).max(0.0) + STEP) / d as f64).fold(f64::MAX, f64::min);
    let (up, down) = (steep(&|d| y[a - 1 - d]), steep(&|d| y[b + d]));
    // All of it gets lower, for a top that is cut off once more has new corners.
    let by = all.iter().enumerate().map(|(i, v)| {
        let most = (y[a - 1] + up * (i + 1) as f64).min(y[b] + down * (b - a - i) as f64);
        (most + STEP / 2.0 - limit).max(0.0) / (v - limit).max(1e-9)
    }).fold(1.0, f64::min);
    all.iter_mut().for_each(|v| *v = limit + (*v - limit) * by);
    let bends = |top: &[f64]| bent(&[&y[a - 2..a], top, &y[b..b + 2]].concat());
    (bends(&all) < bends(&y[a..b])).then_some(all)
}

/// How sharp the bends in it are, all together.
fn bent(y: &[f64]) -> f64 {
    y.windows(3).map(|y| (y[0] - 2.0 * y[1] + y[2]).powi(2)).sum()
}

/// The share of each of the points before it that foretells one, with the sign turned, and 1 for itself (Levinson and Durbin).
fn foretelling(z: &[f64]) -> Vec<f64> {
    let n = z.len() as f64;
    let w: Vec<f64> = z.iter().enumerate().map(|(i, v)| v * (0.5 - 0.5 * (std::f64::consts::TAU * (i as f64 + 0.5) / n).cos())).collect();
    let mut r: Vec<f64> = (0..=ORDER).map(|k| w.iter().zip(&w[k..]).map(|(a, b)| a * b).sum()).collect();
    r[0] = r[0] * (1.0 + 1e-5) + 1e-12;
    let (mut a, mut left) = (vec![1.0], r[0]);
    for k in 1..=ORDER {
        let turn = -a.iter().enumerate().map(|(i, v)| v * r[k - i]).sum::<f64>() / left;
        a.push(0.0);
        let old = a.clone();
        (0..=k).for_each(|i| a[i] = old[i] + turn * old[k - i]);
        left = (left * (1.0 - turn * turn)).max(1e-15);
    }
    a
}

/// As the points around it would go on: with the least surprise for what foretells each of them from those before.
fn goes_on(y: &[f64], a: usize, b: usize, limit: f64) -> Option<Vec<f64>> {
    let n = b - a;
    let from = a.saturating_sub(NEAR / 2).min(y.len().saturating_sub(NEAR));
    let mut z = y[from..(from + NEAR).min(y.len())].to_vec();
    let mean = z.iter().sum::<f64>() / z.len() as f64;
    z.iter_mut().for_each(|v| *v -= mean);
    let (at, limit) = (a - from, limit - mean);
    for _ in 0..ROUNDS {
        let t = foretelling(&z);
        // The surprise of all points, as a square form of those that are not known.
        let both: Vec<f64> = (0..=ORDER).map(|k| t.iter().zip(&t[k..]).map(|(a, b)| a * b).sum()).collect();
        let weight = |apart: usize| both.get(apart).copied().unwrap_or(0.0);
        let known: Vec<f64> = (at..at + n).map(|i| {
            (i.saturating_sub(ORDER)..(i + ORDER + 1).min(z.len())).filter(|j| !(at..at + n).contains(j)).map(|j| weight(i.abs_diff(j)) * z[j]).sum()
        }).collect();
        // The least of it with none below the limit, one point after the other.
        let mut u = vec![limit; n];
        for _ in 0..400 {
            let mut most = 0.0f64;
            for i in 0..n {
                let others: f64 = (0..n).filter(|j| *j != i).map(|j| weight(i.abs_diff(j)) * u[j]).sum();
                let new = (-(known[i] + others) / weight(0)).max(limit);
                most = most.max((new - u[i]).abs());
                u[i] = new;
            }
            if most < 1e-5 { break }
        }
        z[at..at + n].copy_from_slice(&u);
    }
    z[at..at + n].iter().all(|v| v.is_finite()).then(|| z[at..at + n].iter().map(|v| v + mean).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    /// Saws a little out of tune, so many points to a turn, through a filter: they swell and fade, and are loudest where they meet.
    fn saws(n: usize, turns: &[f64], most: i32, falls: f64) -> Vec<f32> {
        let one = |i: usize, turn: f64, from: f64| (1..most).map(f64::from).map(|k| (TAU * k * i as f64 / turn + from * k).sin() / k.powf(falls)).sum::<f64>();
        let x: Vec<f64> = (0..n).map(|i| turns.iter().enumerate().map(|(j, t)| one(i, *t, 0.3 + 0.09 * j as f64)).sum()).collect();
        let most = x.iter().fold(0.0f64, |m, v| m.max(v.abs()));
        x.iter().map(|v| (v / most) as f32).collect()
    }

    fn pad(n: usize) -> Vec<f32> {
        saws(n, &[151.3, 150.1], 14, 2.0)
    }

    fn cut(x: &[f32], at: f32, steps: f32) -> Vec<f32> {
        x.iter().map(|v| (v * steps).round().clamp(-at * steps, at * steps) / steps).collect()
    }

    /// For each top that was mended: how far it is from what it was before it was cut, in dB against the cut, and the same for the bends
    /// in it, which are what crackles.
    fn nearer(real: &[f32], cut: &[f32], now: &[f32]) -> Vec<[f64; 2]> {
        let mut all = Vec::new();
        let mut i = 0;
        while i < cut.len() {
            if now[i] == cut[i] {
                i += 1;
                continue;
            }
            let end = (i..cut.len()).find(|j| cut[*j] != cut[i]).unwrap_or(cut.len());
            let apart = |x: &[f32]| {
                let e: Vec<f64> = (i - 2..end + 2).map(|j| if (i..end).contains(&j) { f64::from(x[j] - real[j]) } else { 0.0 }).collect();
                [e.iter().map(|e| e * e).sum::<f64>(), bent(&e)]
            };
            // Points of 8 bits are never nearer than that, whatever anybody does.
            let (is, was, least) = (apart(now), apart(cut), (end - i) as f64 * FINE.powi(2));
            all.push([0, 1].map(|n| 10.0 * ((is[n] + least) / (was[n] + least)).log10()));
            i = end;
        }
        all
    }

    /// The shape alone is not enough: tops of strings came nearer to what they were, and crackled more.
    #[test]
    fn tops_that_were_cut_come_back() {
        let mut mended = 0;
        for (name, x) in [("a pad", pad(24_000)), ("three voices", saws(24_000, &[167.7, 166.3, 168.9], 24, 1.6)), ("strings", saws(24_000, &[83.1, 82.7, 83.6, 82.9, 83.3], 30, 1.5)), ("a bass", saws(24_000, &[420.5, 419.1], 60, 1.3))] {
            // Also one that was made softer afterwards: its limit is then somewhere below that of the format.
            for (at, steps) in [(0.97, 128.0), (0.94, 128.0), (0.9, 128.0), (0.9, 101.0), (0.94, 32_768.0)] {
                let c = cut(&x, at, steps);
                let Some((y, _)) = whole(&c, None) else { continue };
                // Nothing else changes.
                assert!(c.iter().zip(&y).all(|(c, y)| c == y || c.abs() >= at * 0.99));
                let each = nearer(&x, &c, &y);
                mended += each.len();
                for (n, what) in ["shape", "bends"].into_iter().enumerate() {
                    let mut d: Vec<f64> = each.iter().map(|e| e[n]).collect();
                    d.sort_by(f64::total_cmp);
                    let (middle, most) = (d[d.len() / 2], d[(d.len() * 19).div_ceil(20) - 1]);
                    println!("{name} cut at {at} of {steps} steps, {} tops: {what} {middle:.1} dB, {most:.1} at the worst", d.len());
                    assert!(middle < -0.5 && most < 1.0, "{name} cut at {at} of {steps} steps: {what} {middle:.1} dB, {most:.1} at the worst");
                }
            }
        }
        assert!(mended > 200, "only {mended}");
    }

    #[test]
    fn what_is_meant_to_be_flat_stays_flat() {
        let square: Vec<f32> = (0..12_000).map(|i| if i / 60 % 2 == 0 { 0.7 } else { -0.7 }).collect();
        assert!(whole(&square, None).is_none());
        // Noise tells nothing about what comes next, and a whole sound needs nothing.
        let mut s = 1u32;
        let noise: Vec<f32> = (0..12_000).map(|_| { s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); (s as i32 as f32 / i32::MAX as f32 * 1.4).clamp(-1.0, 1.0) }).collect();
        assert!(whole(&noise, None).is_none());
        assert!(whole(&pad(12_000), None).is_none());
    }

    #[test]
    fn a_loop_stays_the_end_of_its_sample() {
        let x = pad(24_000);
        let c = cut(&x, 0.9, 128.0);
        let (y, l) = whole(&c, Some(&c[9000..])).expect("it was cut");
        let l = l.expect("it has a loop");
        assert!(y.ends_with(&l) && l.len() == c.len() - 9000 && y.len() == c.len());
    }

    /// How long it takes at most, and that nothing stops it.
    #[test]
    fn nothing_is_too_odd() {
        for x in [vec![], vec![1.0; 5000], vec![0.0; 5000], (0..5000).map(|i| (i % 7) as f32 / 7.0).collect(), (0..3000).map(|i| if i % 50 < 4 { 1.0 } else { -0.1 }).collect::<Vec<f32>>()] {
            for l in [None, Some(&x[..x.len() / 2]), Some(&x[x.len() / 3..])] {
                if let Some((y, _)) = whole(&x, l) {
                    assert!(y.len() == x.len() && y.iter().all(|v| v.is_finite() && v.abs() <= 2.0));
                }
            }
        }
    }
}
