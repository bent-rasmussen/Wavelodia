//! What the strings that ring along do to a song: how loud they are, how much of them rubs against what is played,
//! tuned to the song and to all twelve notes, and what they cost.
//! usage: strings SECONDS SONG...
use wavelodia::Song;
use wavelodia::engine::{Mode, Options, Stage, analyse, dsp::{fft, loudness}, render};
use std::time::Instant;

const N: usize = 8192;

/// Power of each of the twelve notes, whatever their octave.
fn notes(x: &[[f32; 2]]) -> [f64; 12] {
    let mut a: Vec<(f64, f64)> = x.iter().enumerate().map(|(i, f)| (f64::from(f[0] + f[1]) * (std::f64::consts::PI * i as f64 / N as f64).sin().powi(2), 0.0)).collect();
    fft(&mut a, false);
    let mut out = [0.0; 12];
    for (k, v) in a.iter().enumerate().take(N / 16).skip(20) {
        let step = 12.0 * (k as f64 * 48_000.0 / N as f64 / 440.0).log2();
        out[(step.round() as i32).rem_euclid(12) as usize] += v.0 * v.0 + v.1 * v.1;
    }
    out
}

fn main() {
    let mut args = std::env::args().skip(1);
    let max_seconds: f64 = args.next().and_then(|s| s.parse().ok()).expect("seconds");
    for path in args {
        let song = Song::open(path.as_ref()).unwrap();
        let t = Instant::now();
        let a = analyse(&song, 0);
        let looked = t.elapsed().as_secs_f64();
        // Nothing after the strings that would mix them with the rest.
        let o = Options { max_seconds, stage: Stage::Off, bass: 0.0, strings: 0.0, ..Options::default() };
        let t = Instant::now();
        let without = render(&song, Mode::Enhanced, &o);
        let plain = t.elapsed().as_secs_f64();
        let every = std::array::from_fn(|i| 130.81 * 2f32.powf(i as f32 / 12.0));
        print!("{:28}", path.rsplit(['/', '\\']).next().unwrap());
        for tuned in [a.tuned, every] {
            let t = Instant::now();
            let with = render(&song, Mode::Enhanced, &Options { strings: 1.0, tuned, ..o });
            let took = t.elapsed().as_secs_f64();
            let alone: Vec<[f32; 2]> = with.iter().zip(&without).map(|(a, b)| [a[0] - b[0], a[1] - b[1]]).collect();
            let (mut rubs, mut all) = (0.0, 0.0);
            for (s, w) in alone.windows(N).step_by(N / 2).zip(without.windows(N).step_by(N / 2)) {
                let (s, w) = (notes(s), notes(w));
                let most = w.iter().fold(0.0f64, |m, v| m.max(*v));
                for i in 0..12 {
                    if w[i] < most * 0.1 && w[(i + 1) % 12].max(w[(i + 11) % 12]) > most * 0.4 {
                        rubs += s[i];
                    }
                    all += s[i];
                }
            }
            let [a, w, b] = [&alone, &without, &with].map(|x| loudness(x, 48_000.0));
            print!("  {:+6.1} dB, all {:+5.2} dB, rubs {:4.1} %, time {:+4.0} %", a - w, b - w, 100.0 * rubs / all, 100.0 * (took / plain - 1.0));
        }
        println!("  looked at in {looked:.2} s; {:?}", a.tuned.map(|v| v.round()));
    }
}
