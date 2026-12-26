//! The loop that most of the time goes to, for processors with AVX2 and for those without. Both add the same numbers
//! in the same order, so the sound is the same to the last bit. Twice as many at a time gives 1.2 to 1.5 times the
//! speed; still more at a time is slower.

/// `x` weighed by a filter that lies between `a` and `b`, `part` of the way.
pub fn between(x: &[f32], a: &[f32], b: &[f32], part: f32) -> f32 {
    #[cfg(target_arch = "x86_64")]
    if std::arch::is_x86_feature_detected!("avx2") {
        // SAFETY: the processor has just said that it can.
        return unsafe { with_avx2(x, a, b, part) };
    }
    sum(x, a, b, part)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
fn with_avx2(x: &[f32], a: &[f32], b: &[f32], part: f32) -> f32 {
    sum(x, a, b, part)
}

#[inline(always)]
fn sum(x: &[f32], a: &[f32], b: &[f32], part: f32) -> f32 {
    let mut all = [0.0f32; 8];
    // What is left over when there are no more eights.
    let whole = x.len() / 8 * 8;
    for (((x, a), b), all) in x[whole..].iter().zip(&a[whole..]).zip(&b[whole..]).zip(&mut all) {
        *all = x * (a + (b - a) * part);
    }
    for ((x, a), b) in x.chunks_exact(8).zip(a.chunks_exact(8)).zip(b.chunks_exact(8)) {
        for i in 0..8 {
            all[i] += x[i] * (a[i] + (b[i] - a[i]) * part);
        }
    }
    all.iter().sum()
}

/// `x` weighed by a filter.
pub fn by(x: &[f32], k: &[f32]) -> f32 {
    #[cfg(target_arch = "x86_64")]
    if std::arch::is_x86_feature_detected!("avx2") {
        // SAFETY: as above.
        return unsafe { by_with_avx2(x, k) };
    }
    simply(x, k)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
fn by_with_avx2(x: &[f32], k: &[f32]) -> f32 {
    simply(x, k)
}

#[inline(always)]
fn simply(x: &[f32], k: &[f32]) -> f32 {
    let mut all = [0.0f32; 8];
    for (x, k) in x.chunks_exact(8).zip(k.chunks_exact(8)) {
        for i in 0..8 {
            all[i] += x[i] * k[i];
        }
    }
    all.iter().sum()
}

/// Both sides weighed by a filter.
pub fn both(x: &[[f32; 2]], k: &[f32]) -> [f32; 2] {
    let mut all = [[0.0f32; 4]; 2];
    let (xs, ks) = (x.chunks_exact(4), k.chunks_exact(4));
    let mut rest = [0.0; 2];
    for (x, k) in xs.remainder().iter().zip(ks.remainder()) {
        rest = [rest[0] + x[0] * k, rest[1] + x[1] * k];
    }
    for (x, k) in xs.zip(ks) {
        for i in 0..4 {
            all[0][i] += x[i][0] * k[i];
            all[1][i] += x[i][1] * k[i];
        }
    }
    [0, 1].map(|s| all[s].iter().sum::<f32>() + rest[s])
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_processor_gets_the_same_sound() {
        let v: Vec<f32> = (0..3000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 8) as f32 / 8_388_608.0 - 1.0).collect();
        for i in 0..2000 {
            let n = 60 + i % 9;
            let (x, a, b, part) = (&v[i..][..n], &v[i / 2..][..n], &v[i / 3..][..n], (i % 97) as f32 / 97.0);
            let y = super::between(x, a, b, part);
            assert_eq!(y.to_bits(), super::sum(x, a, b, part).to_bits());
            let right: f32 = x.iter().zip(a).zip(b).map(|((x, a), b)| x * (a + (b - a) * part)).sum();
            assert!((y - right).abs() < 1e-4, "{n}: {y} {right}");
            assert_eq!(super::by(x, a).to_bits(), super::simply(x, a).to_bits());
        }
    }
}
