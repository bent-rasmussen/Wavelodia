//! How close the redrawn waveforms come to the curves they were made from.
//! Prints the error in dB below the tone: among the harmonics that the points can hold,
//! and among those above. Two methods: plain curves through the points, and `curve`.
use wavelodia::engine::cycle::FINE;
use wavelodia::engine::dsp::fft;
use wavelodia::engine::{curve, restore};
use std::f64::consts::TAU;

type Wave = (&'static str, fn(f64) -> f64);
const WAVES: [Wave; 10] = [
    ("sine", |p| (TAU * p).sin()),
    ("triangle", |p| 1.0 - 4.0 * (p - 0.5).abs()),
    ("saw", |p| 2.0 * p - 1.0),
    ("square", |p| if p < 0.5 { 1.0 } else { -1.0 }),
    ("pulse", |p| if p < 0.13 { 1.0 } else { -0.4 }),
    ("fm", |p| (TAU * p + 1.5 * (2.0 * TAU * p).sin()).sin()),
    ("organ", |p| 0.5 * (TAU * p).sin() + 0.3 * (2.0 * TAU * p).sin() + 0.2 * (3.0 * TAU * p).sin()),
    ("soft saw", |p| filtered(p, 3.0, 0.7)),
    ("resonant", |p| filtered(p, 5.0, 3.0)),
    ("half sine", |p| (TAU * p).sin().max(0.0) * 2.0 - 1.0),
];

/// A sawtooth through a resonant filter at harmonic `h`.
fn filtered(p: f64, h: f64, q: f64) -> f64 {
    (1..200).map(f64::from).map(|k| {
        let (re, im) = (1.0 - (k / h).powi(2), k / h / q);
        0.4 / k / re.hypot(im) * (TAU * k * p - im.atan2(re)).sin()
    }).sum()
}

fn levels(x: &[f64]) -> Vec<f64> {
    let mut a: Vec<(f64, f64)> = x.iter().map(|&v| (v, 0.0)).collect();
    fft(&mut a, false);
    a[1..FINE / 2].iter().map(|v| v.0.hypot(v.1)).collect()
}

fn main() {
    let mut total = [[0.0; 2]; 2];
    let (mut count, mut times) = (0.0, Vec::new());
    for (name, f) in WAVES {
        for n in [32usize, 64, 128] {
            let mut sum = [[0.0; 2]; 2];
            for level in [0.93, 0.71, 0.33] {
                let truth: Vec<f64> = (0..FINE).map(|i| level * f((i as f64 + 0.5) / FINE as f64)).collect();
                let eight: Vec<f32> = (0..n).map(|i| ((level * f((i as f64 + 0.5) / n as f64) * 128.0).round().clamp(-128.0, 127.0) / 128.0) as f32).collect();
                let t = levels(&truth);
                let all: f64 = t.iter().map(|v| v * v).sum();
                let start = std::time::Instant::now();
                let new = curve::redraw(&eight);
                times.push(start.elapsed().as_secs_f64());
                for (sum, y) in sum.iter_mut().zip([restore::redraw(&eight), new]) {
                    let y = levels(&y);
                    let error = |r: std::ops::Range<usize>| 10.0 * (r.map(|k| (y[k] - t[k]).powi(2)).sum::<f64>() / all + 1e-12).log10();
                    sum[0] += error(0..n / 2 - 1) / 3.0;
                    sum[1] += error(n / 2 - 1..t.len()) / 3.0;
                }
            }
            println!("{name:10}{n:4}   plain {:6.1} {:6.1}   curve {:6.1} {:6.1}", sum[0][0], sum[0][1], sum[1][0], sum[1][1]);
            for k in 0..4 {
                total[k / 2][k % 2] += sum[k / 2][k % 2];
            }
            count += 1.0;
        }
    }
    println!("mean             plain {:6.1} {:6.1}   curve {:6.1} {:6.1}", total[0][0] / count, total[0][1] / count, total[1][0] / count, total[1][1] / count);
    times.sort_by(f64::total_cmp);
    println!("{:.1} ms each, slowest {:.1} ms", times[times.len() / 2] * 1000.0, times[times.len() - 1] * 1000.0);
}
