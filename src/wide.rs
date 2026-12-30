//! The loops that most of the time goes to, for processors with AVX2 and for those without. Both add the same numbers
//! in the same order, so the sound is the same to the last bit. In a filter, twice as many at a time gives 1.2 to 1.5
//! times the speed; still more at a time is slower.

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

/// All passes of a Fourier transform, two at a time and two numbers at a time, with the same steps as `dsp::passes`.
/// `turns` gives the first half turn in so many steps.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
pub fn passes(a: &mut [(f64, f64)], sign: f64, turns: fn(usize) -> &'static [(f64, f64)]) {
    use std::arch::x86_64::{__m256d, _mm256_add_pd, _mm256_addsub_pd, _mm256_movedup_pd, _mm256_mul_pd, _mm256_permute_pd, _mm256_set1_pd, _mm256_setr_pd, _mm256_sub_pd};
    type Two = [(f64, f64); 2];
    #[inline]
    #[target_feature(enable = "avx2")]
    fn read(x: &Two) -> __m256d {
        _mm256_setr_pd(x[0].0, x[0].1, x[1].0, x[1].1)
    }
    #[inline]
    #[target_feature(enable = "avx2")]
    fn write(x: &mut Two, v: __m256d) {
        // SAFETY: both are four numbers of 64 bits.
        let [a, b, c, d] = unsafe { std::mem::transmute::<__m256d, [f64; 4]>(v) };
        *x = [(a, b), (c, d)];
    }
    #[inline]
    #[target_feature(enable = "avx2")]
    fn turned(y: __m256d, w: __m256d, sign: __m256d) -> __m256d {
        let (re, im) = (_mm256_movedup_pd(w), _mm256_mul_pd(sign, _mm256_permute_pd::<0b1111>(w)));
        _mm256_addsub_pd(_mm256_mul_pd(y, re), _mm256_mul_pd(_mm256_permute_pd::<0b0101>(y), im))
    }
    let one = |x: &mut (f64, f64), y: &mut (f64, f64), w: (f64, f64)| {
        let w = (w.0, sign * w.1);
        let t = (y.0 * w.0 - y.1 * w.1, y.0 * w.1 + y.1 * w.0);
        *y = (x.0 - t.0, x.1 - t.1);
        *x = (x.0 + t.0, x.1 + t.1);
    };
    // The shortest ones have no two numbers beside each other that are treated alike.
    let n = a.len();
    let mut len = if n.trailing_zeros() % 2 == 1 {
        for [x, y] in a.as_chunks_mut::<2>().0 {
            one(x, y, turns(2)[0]);
        }
        4
    } else {
        let (first, second) = (turns(2), turns(4));
        for [a, b, c, d] in a.as_chunks_mut::<4>().0 {
            one(a, b, first[0]);
            one(c, d, first[0]);
            one(a, c, second[0]);
            one(b, d, second[1]);
        }
        8
    };
    let sign = _mm256_set1_pd(sign);
    while len < n {
        let (first, (second, third)) = (turns(len), turns(2 * len).split_at(len / 2));
        for block in a.chunks_exact_mut(2 * len) {
            let (low, high) = block.split_at_mut(len);
            let ((a, b), (c, d)) = (low.split_at_mut(len / 2), high.split_at_mut(len / 2));
            let all = a.as_chunks_mut::<2>().0.iter_mut().zip(b.as_chunks_mut::<2>().0).zip(c.as_chunks_mut::<2>().0.iter_mut().zip(d.as_chunks_mut::<2>().0));
            let by = first.as_chunks::<2>().0.iter().zip(second.as_chunks::<2>().0).zip(third.as_chunks::<2>().0);
            for (((a, b), (c, d)), ((first, second), third)) in all.zip(by) {
                let (w, p, r) = (read(first), read(a), read(c));
                let (q, s) = (turned(read(b), w, sign), turned(read(d), w, sign));
                let (p, q, r, s) = (_mm256_add_pd(p, q), _mm256_sub_pd(p, q), _mm256_add_pd(r, s), _mm256_sub_pd(r, s));
                let (r, s) = (turned(r, read(second), sign), turned(s, read(third), sign));
                write(a, _mm256_add_pd(p, r));
                write(c, _mm256_sub_pd(p, r));
                write(b, _mm256_add_pd(q, s));
                write(d, _mm256_sub_pd(q, s));
            }
        }
        len *= 4;
    }
}

/// Fills `out` with two to the power of `by` times each of `x`.
pub fn powers(out: &mut [f64], x: &[f64], by: f64) {
    #[cfg(target_arch = "x86_64")]
    if std::arch::is_x86_feature_detected!("avx2") {
        // SAFETY: as above.
        return unsafe { powers_with_avx2(out, x, by) };
    }
    powers_simply(out, x, by);
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
fn powers_with_avx2(out: &mut [f64], x: &[f64], by: f64) {
    powers_simply(out, x, by);
}

#[inline(always)]
fn powers_simply(out: &mut [f64], x: &[f64], by: f64) {
    for (out, x) in out.iter_mut().zip(x) {
        *out = crate::engine::dsp::power_of_two(x * by);
    }
}

/// Both sides weighed by a filter.
pub fn both(x: &[[f32; 2]], k: &[f32]) -> [f32; 2] {
    #[cfg(target_arch = "x86_64")]
    if std::arch::is_x86_feature_detected!("avx2") {
        // SAFETY: as above.
        return unsafe { both_with_avx2(x, k) };
    }
    both_simply(x, k)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
fn both_with_avx2(x: &[[f32; 2]], k: &[f32]) -> [f32; 2] {
    both_simply(x, k)
}

#[inline(always)]
fn both_simply(x: &[[f32; 2]], k: &[f32]) -> [f32; 2] {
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
            let sides: Vec<[f32; 2]> = x.iter().zip(b).map(|(x, b)| [*x, *b]).collect();
            assert_eq!(super::both(&sides, a).map(f32::to_bits), super::both_simply(&sides, a).map(f32::to_bits));
        }
    }

    #[test]
    fn powers_are_as_near_as_numbers_get() {
        let x: Vec<f64> = (0..200_001).map(|i| f64::from(i) / 100.0 - 1000.0).collect();
        let [mut y, mut same] = [vec![0.0; x.len()], vec![0.0; x.len()]];
        super::powers(&mut y, &x, 0.9973);
        super::powers_simply(&mut same, &x, 0.9973);
        assert!(y.iter().zip(&same).all(|(a, b)| a.to_bits() == b.to_bits()));
        let off = x.iter().zip(&y).map(|(x, y)| (y / (x * 0.9973).exp2() - 1.0).abs()).fold(0.0, f64::max);
        assert!(off < 1e-15, "{off:e}");
        assert_eq!([0.0, 1.0, -3.0, 10.0].map(crate::engine::dsp::power_of_two), [1.0, 2.0, 0.125, 1024.0]);
    }
}
