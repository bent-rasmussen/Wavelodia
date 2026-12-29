//! Restoration against the truth: real recordings are made into 8-bit samples at a
//! quarter of their rate, restored, and compared with what they were.
//! usage: restoring [--clean | --lines] [--out DIR] FILE...   (16-bit PCM in WAV, or songs of the PC trackers with 16-bit samples)
//! It judges the treble of `Enhanced` in songs for the Amiga, with --lines in songs for a PC, and with --clean that of `Clean`.
//! With --out it also writes the 8-bit sample, the truth and the restored one, to compare with other tools.
use wavelodia::engine::dsp::{Care, Halver, fft};
use wavelodia::Song;
use wavelodia::engine::restore::{More, Top, UP, restore};
use wavelodia::formats::tracker::{Bank, Loop, Path};

fn read(path: &str) -> Option<(f64, Vec<f32>)> {
    let b = std::fs::read(path).ok()?;
    let u16_at = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]);
    let u32_at = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]) as usize;
    let (mut at, mut channels, mut rate) = (12, 0, 0);
    while at + 8 <= b.len() {
        let len = u32_at(at + 4);
        match &b[at..at + 4] {
            b"fmt " => {
                if u16_at(at + 22) != 16 {
                    return None;
                }
                (channels, rate) = (u16_at(at + 10) as usize, u32_at(at + 12));
            }
            b"data" if channels > 0 => {
                let end = (at + 8 + len).min(b.len());
                let x = b[at + 8..end].chunks_exact(2 * channels).map(|f| f.chunks_exact(2).map(|s| f32::from(i16::from_le_bytes([s[0], s[1]]))).sum::<f32>() / (32768.0 * channels as f32));
                return Some((rate as f64, x.collect()));
            }
            _ => {}
        }
        at += 8 + len + len % 2;
    }
    None
}

/// What there is to measure in a file: a name, a rate and the sound of each.
fn sounds(path: &str) -> Vec<(String, f64, Vec<f32>)> {
    let name = path.rsplit(['/', '\\']).next().unwrap().to_owned();
    if path.to_ascii_lowercase().ends_with(".wav") {
        return read(path).filter(|(r, _)| *r >= 44_100.0).map(|(rate, x)| (name, rate, x)).into_iter().collect();
    }
    let song = Song::open(path.as_ref());
    let bank: &dyn Bank = match &song {
        Ok(Song::It(s)) => &**s,
        Ok(Song::Xm(s)) => &**s,
        Ok(Song::S3m(s)) => &**s,
        _ => return Vec::new(),
    };
    let mut ends = std::collections::BTreeMap::new();
    for p in bank.paths().into_iter().filter(|p| bank.fine(p.sample)) {
        let end = ends.entry(p.sample).or_insert(0);
        *end = p.end.max(*end);
    }
    ends.into_iter().map(|(sample, end)| (format!("{} {sample}", name.chars().take(20).collect::<String>()), bank.rate(sample), bank.points(Path { sample, around: Loop::Not, begin: 0, end }))).collect()
}

fn half(x: &[f32]) -> Vec<f32> {
    // The filter is 63 samples late.
    let mut long: Vec<[f32; 2]> = x.iter().chain(&[0.0; 64]).map(|&v| [v; 2]).collect();
    long.truncate(long.len() / 2 * 2);
    long.remove(0);
    long.push([0.0; 2]);
    let mut out = Vec::new();
    Halver::new(Care::Usual, 1).run(&long, &mut out);
    out[31..].iter().map(|f| f[0]).collect()
}

const N: usize = 1024;
/// Band edges as parts of the sample's own top.
const BANDS: [(f64, f64); 6] = [(0.1, 0.5), (0.5, 0.9), (1.05, 1.4), (1.4, 2.0), (2.0, 2.8), (2.8, 3.6)];

/// Level of each band in dB over time, and how unlike hiss it is: 0 for hiss, more for tones that stand apart.
fn bands(x: &[f32]) -> Vec<[[f64; 6]; 2]> {
    x.windows(N).step_by(N / 2).map(|w| {
        let mut a: Vec<(f64, f64)> = w.iter().enumerate().map(|(i, &v)| (f64::from(v) * (std::f64::consts::PI * i as f64 / N as f64).sin().powi(2), 0.0)).collect();
        fft(&mut a, false);
        let mut out = [[0.0; 6]; 2];
        for (b, (lo, hi)) in BANDS.into_iter().enumerate() {
            let k = |b: f64| (b * (N / 2 / UP) as f64) as usize;
            let power: Vec<f64> = a[k(lo)..k(hi)].iter().map(|v| v.0 * v.0 + v.1 * v.1 + 1e-9).collect();
            let n = power.len() as f64;
            let mean = power.iter().sum::<f64>() / n;
            out[0][b] = 10.0 * (mean + 1e-7).log10();
            // Hiss is 2.5 dB by this measure.
            out[1][b] = 10.0 * mean.log10() - power.iter().map(|p| 10.0 * p.log10()).sum::<f64>() / n - 2.5;
        }
        out
    }).collect()
}

/// Level of the tones and of the hiss between them in each band, in dB over time.
fn kinds(x: &[f32]) -> Vec<[[f64; 2]; 6]> {
    const M: usize = 2 * N;
    x.windows(M).step_by(N / 2).map(|w| {
        let mut a: Vec<(f64, f64)> = w.iter().enumerate().map(|(i, &v)| (f64::from(v) * (std::f64::consts::PI * i as f64 / M as f64).sin().powi(2), 0.0)).collect();
        fft(&mut a, false);
        let power: Vec<f64> = a[..N].iter().map(|v| v.0 * v.0 + v.1 * v.1).collect();
        BANDS.map(|(lo, hi)| {
            let k = |b: f64| (b * (N / UP) as f64) as usize;
            let (mut tone, mut hiss) = (0.0, 0.0);
            for i in k(lo)..k(hi) {
                let mut near = power[i.saturating_sub(10)..(i + 11).min(N)].to_vec();
                let middle = near.len() / 2;
                // The mean of hiss is 1.44 times the one in the middle.
                let floor = near.select_nth_unstable_by(middle, f64::total_cmp).1.min(power[i] / 1.44) * 1.44;
                hiss += floor;
                tone += power[i] - floor;
            }
            [tone, hiss].map(|v| 10.0 * (v / (k(hi) - k(lo)) as f64 + 1e-7).log10())
        })
    }).collect()
}

fn main() {
    let (mut total, mut files) = ([[0.0f64; 9]; 6], 0.0);
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let kind = match args.first().map(String::as_str) {
        Some("--clean") => Some(Top::Steps),
        Some("--lines") => Some(Top::Drawn(More::default())),
        _ => None,
    };
    if kind.is_some() {
        args.remove(0);
    }
    let out = (args.first().is_some_and(|a| a == "--out")).then(|| args.drain(..2).nth(1).unwrap());
    for (name, rate, x) in args.iter().flat_map(|a| sounds(a)).filter(|s| s.2.len() > 8000) {
        let x = &x[..x.len().min(200_000)];
        let small = half(&half(x));
        let peak = small.iter().fold(0.0f32, |m, v| m.max(v.abs())).max(1e-6);
        let eight: Vec<f32> = small.iter().map(|v| (v / peak * 120.0).round() / 128.0).collect();
        let truth: Vec<f32> = x.iter().map(|v| v / peak * 120.0 / 128.0).collect();
        let t = bands(&truth);
        let loudest = t.iter().map(|[b, _]| b[0].max(b[1])).fold(f64::MIN, f64::max);
        // Many samples have no treble of their own to compare with.
        let top = |b: usize| t.iter().map(|[l, _]| l[b]).fold(f64::MIN, f64::max);
        if top(4) < loudest - 60.0 {
            continue;
        }
        let made = restore(&eight, None, kind.unwrap_or(Top::Heard(More::default()))).data;
        if let Some(dir) = &out {
            let name = name.trim_end_matches(".wav").replace(' ', "_");
            for (kind, rate, x) in [("eight", rate / UP as f64, &eight[..]), ("truth", rate, &truth[..]), ("made", rate, &made[..])] {
                let dir = std::path::Path::new(dir).join(kind);
                std::fs::create_dir_all(&dir).unwrap();
                let frames: Vec<[f32; 2]> = x.iter().map(|&v| [v * 0.7; 2]).collect();
                wavelodia::file::write(&dir.join(format!("{name}.wav")), rate as u32, 24, &frames).unwrap();
            }
        }
        let m = bands(&made);
        let (tk, mk) = (kinds(&truth), kinds(&made));
        let top_kind = tk.iter().map(|b| b[0][0].max(b[0][1])).fold(f64::MIN, f64::max);
        print!("{name:28}");
        for k in 0..BANDS.len() {
            // Only where there is something to hear.
            let there: Vec<_> = t.iter().zip(&m).filter(|(t, _)| t[0][0].max(t[0][1]) > loudest - 35.0).collect();
            let d: Vec<f64> = there.iter().map(|(t, m)| m[0][k].max(loudest - 75.0) - t[0][k].max(loudest - 75.0)).collect();
            let n = d.len() as f64;
            let mean = d.iter().sum::<f64>() / n;
            let spread = (d.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n).sqrt();
            // The same for how it sounds, where the true treble can be heard.
            let c: Vec<f64> = there.iter().filter(|(t, _)| t[0][k] > loudest - 65.0).map(|(t, m)| m[1][k] - t[1][k]).collect();
            let n = c.len().max(1) as f64;
            let (tones, off) = (c.iter().sum::<f64>() / n, c.iter().map(|v| v.abs()).sum::<f64>() / n);
            let kind = [0, 1].map(|i| {
                let d: Vec<f64> = tk.iter().zip(&mk).filter(|(t, _)| t[0][0].max(t[0][1]) > top_kind - 35.0).map(|(t, m)| m[k][i].max(top_kind - 80.0) - t[k][i].max(top_kind - 80.0)).collect();
                d.iter().sum::<f64>() / d.len().max(1) as f64
            });
            print!(" {mean:+6.1} ±{spread:4.1} {tones:+5.1} ({:+5.1} {:+5.1})", kind[0], kind[1]);
            for (sum, v) in total[k].iter_mut().zip([mean, mean.abs(), spread, tones, off, kind[0], kind[0].abs(), kind[1], kind[1].abs()]) {
                *sum += v;
            }
        }
        files += 1.0;
        println!();
    }
    println!("{files} sounds; average error, absolute error and spread over time in dB, then how much more like tones than like hiss, average and absolute, and the error of the tones and of the hiss, average and absolute.");
    println!("Bands from {BANDS:?} of the sample's own top");
    for t in total {
        println!("  {}", t.map(|v| format!("{:+6.1}", v / files)).join(" "));
    }
}
