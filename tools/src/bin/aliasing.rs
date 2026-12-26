//! How much sound lands where no harmonic belongs, for a steady tone.
use wavelodia::formats::ahx::{Shape, WaveSel, waves::{VOICE_LEN, Waves}};
use wavelodia::engine::{Mode, Options, Quality, Stage, dsp::fft, steady_tone};

const RATE: f64 = 48_000.0;
const N: usize = 1 << 16;
const WINDOW: [f64; 7] = [0.271_051_400_693_42, -0.433_297_939_234_48, 0.218_122_999_543_11, -0.065_925_446_388_03, 0.010_811_742_098_37, -0.000_776_584_825_22, 0.000_013_887_217_35];

/// Off-harmonic power against all power below 20 kHz, in dB.
fn stray(x: &[f32], hz: f64) -> f64 {
    let mut a: Vec<(f64, f64)> = x.iter().enumerate().map(|(i, &v)| {
        let t = std::f64::consts::TAU * i as f64 / N as f64;
        // Blackman and Harris with seven terms: side lobes far below what 24 bits can hold.
        (f64::from(v) * WINDOW.iter().enumerate().map(|(k, a)| a * (k as f64 * t).cos()).sum::<f64>(), 0.0)
    }).collect();
    fft(&mut a, false);
    let bin = RATE / N as f64;
    let (mut all, mut off) = (0.0, 0.0);
    for (k, v) in a.iter().enumerate().take((20_000.0 / bin) as usize).skip(12) {
        let p = v.0 * v.0 + v.1 * v.1;
        all += p;
        let f = k as f64 * bin;
        if (f - (f / hz).round() * hz).abs() > 9.0 * bin { off += p; }
    }
    10.0 * (off / all + 1e-20).log10()
}

fn main() {
    println!("{:22}{:>8}{:>12}{:>12}{:>12}{:>12}", "tone", "Hz", "simple", "original", "clean", "enhanced");
    let quality = match std::env::args().nth(1).as_deref() {
        Some("best") => Quality::Best,
        Some("max") => Quality::Utmost,
        _ => Quality::Live,
    };
    let o = Options { quality, ..Options::default() };
    let waves = Waves::new();
    let tones = [
        ("sawtooth, deep", Shape::Sawtooth, 5, 32, 0, 678), ("sawtooth, long", Shape::Sawtooth, 5, 32, 0, 226), ("sawtooth, high", Shape::Sawtooth, 3, 32, 0, 135),
        ("square, narrow", Shape::Square, 4, 32, 7, 151), ("square, high-pass", Shape::Square, 4, 45, 15, 143),
        ("triangle, short", Shape::Triangle, 2, 32, 0, 160),
    ];
    let line = |(name, shape, wavelength, filter, duty, period): (&str, Shape, u8, u8, u8, u16)| {
        let w = WaveSel { shape, wavelength, filter, duty, noise_at: 0 };
        let hz = wavelodia::formats::ahx::PAULA_HZ / f64::from(period) / f64::from(4u32 << wavelength);
        // What plain players do: pick the nearest byte.
        let mut b = [0i8; VOICE_LEN];
        waves.fill(&w, &mut b);
        let step = wavelodia::formats::ahx::PAULA_HZ / f64::from(period) / RATE;
        let simple: Vec<f32> = (0..N).map(|i| f32::from(b[(i as f64 * step) as usize % VOICE_LEN]) / 128.0).collect();
        let mut line = format!("{name:22}{hz:8.0}{:9.1} dB", stray(&simple, hz));
        for m in Mode::ALL {
            line += &format!("{:9.1} dB", stray(&steady_tone(w, period, m, &o, N), hz));
        }
        for stage in Stage::ALL {
            line += &format!(" {} {:.0}", stage.name(), stray(&steady_tone(w, period, Mode::Enhanced, &Options { stage, ..o }, N), hz));
        }
        let off = Options { stage: Stage::Off, ..o };
        for (name, o) in [("punch 0", Options { punch: 0.0, ..off }), ("bass 0", Options { bass: 0.0, ..off }), ("both 0", Options { punch: 0.0, bass: 0.0, ..off })] {
            line += &format!(" | {name} {:.0}", stray(&steady_tone(w, period, Mode::Enhanced, &o, N), hz));
        }
        line
    };
    std::thread::scope(|t| {
        let line = &line;
        let jobs: Vec<_> = tones.into_iter().map(|tone| t.spawn(move || line(tone))).collect();
        jobs.into_iter().for_each(|j| println!("{}", j.join().expect("a tone failed")));
    });
}
