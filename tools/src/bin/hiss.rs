//! Hiss in the loops of songs: how much there is, how steady it is, and what `Less hiss` does about it.
//! usage: hiss SONG...            every loop that is long enough: its hiss against its tones and how unsteady it is, in dB,
//!                                whether anything is done, and how much each band changes: all of it, and between the tones
//!        hiss --above SONG...    also what becomes of the treble that is put above the sample's own top; takes much longer
//!        hiss --known SONG...    the same with loops of 16 bits that have hardly any hiss, after hiss was put on them,
//!                                so that the right answer is known: signal to noise before and after
use std::collections::BTreeSet;
use wavelodia::Song;
use wavelodia::engine::{dsp::fft, hiss, restore::{Care, More, Top, UP, restore_with}};
use wavelodia::formats::tracker::{Bank, Loop};

struct Looped {
    name: String,
    rate: f64,
    up: usize,
    fine: bool,
    x: Vec<f32>,
    begin: usize,
}

fn loops(path: &str) -> Vec<Looped> {
    let short: String = path.rsplit(['/', '\\']).next().unwrap().chars().take(24).collect();
    let song = Song::open(path.as_ref());
    let bank: &dyn Bank = match &song {
        Ok(Song::It(s)) => &**s,
        Ok(Song::Xm(s)) => &**s,
        Ok(Song::S3m(s)) => &**s,
        Ok(Song::Pt(_)) => return amiga(path, &short),
        _ => return Vec::new(),
    };
    let called = |i: usize| match &song {
        Ok(Song::It(s)) => s.samples.get(i).map(|s| s.name.clone()),
        Ok(Song::Xm(s)) => s.instruments.get(i / 16).and_then(|n| n.as_ref()).map(|n| format!("{} {}", n.name, n.samples[i % 16].name)),
        Ok(Song::S3m(s)) => s.instruments.get(i).map(|s| s.name.clone()),
        _ => None,
    }.unwrap_or_default();
    let mut seen = BTreeSet::new();
    let paths = bank.paths().into_iter().filter(|p| p.around == Loop::Forward && seen.insert((p.sample, p.begin, p.end)));
    paths.map(|p| {
        let mut x = bank.points(p);
        x.truncate(p.end);
        let rate = bank.rate(p.sample);
        Looped { name: format!("{short:24} {:2} {:26}", p.sample + 1, called(p.sample).chars().take(26).collect::<String>()), rate, up: if rate > 30_000.0 { 2 } else { UP }, fine: bank.fine(p.sample), x, begin: p.begin }
    }).collect()
}

/// A module with 31 samples.
fn amiga(path: &str, short: &str) -> Vec<Looped> {
    let b = std::fs::read(path).unwrap();
    let word = |i: usize| b.get(i..i + 2).map_or(0, |w| usize::from(u16::from_be_bytes([w[0], w[1]])));
    let patterns = b.get(952..1080).map_or(0, |o| *o.iter().max().unwrap() as usize + 1);
    let (mut at, mut out) = (1084 + patterns * 1024, Vec::new());
    for i in 0..31 {
        let o = 20 + 30 * i;
        let (len, start, round) = (2 * word(o + 22), 2 * word(o + 26), 2 * word(o + 28));
        let end = start + round;
        if round > 2 && end <= len && at + end <= b.len() {
            out.push(Looped { name: format!("{short:24} {:2} {:26}", i + 1, b[o..o + 22].iter().take_while(|c| **c >= 32).map(|&c| c as char).collect::<String>()), rate: 11_000.0, up: UP, fine: false, x: b[at..at + end].iter().map(|&v| f32::from(v as i8) / 128.0).collect(), begin: start });
        }
        at += len;
    }
    out
}

/// The strength of four bands, all of it and what lies between the tones, in dB.
fn bands(l: &[f32]) -> [[f64; 4]; 2] {
    const N: usize = 4096;
    let mut all = vec![0.0; N / 2];
    for at in (0..l.len()).step_by(N / 2) {
        let mut a: Vec<(f64, f64)> = (0..N).map(|i| (f64::from(l[(at + i) % l.len()]) * (std::f64::consts::PI * i as f64 / N as f64).sin().powi(2), 0.0)).collect();
        fft(&mut a, false);
        all.iter_mut().zip(&a).for_each(|(s, v)| *s += v.0 * v.0 + v.1 * v.1);
    }
    let band = |k: usize| &all[[20, 180, 560, 1100][k]..[180, 560, 1100, 2000][k]];
    let db = |v: f64| 10.0 * (v + 1e-9).log10();
    [std::array::from_fn(|k| db(band(k).iter().sum())), std::array::from_fn(|k| {
        let mut x = band(k).to_vec();
        let at = x.len() / 4;
        db(*x.select_nth_unstable_by(at, f64::total_cmp).1)
    })]
}

/// How much there is above the top of the sample that this was made of, in dB.
fn above(x: &[f32], up: usize) -> f64 {
    const N: usize = 16_384;
    let mut all = 0.0;
    for at in (0..x.len()).step_by(N / 2).take(40) {
        let mut a: Vec<(f64, f64)> = (0..N).map(|i| (f64::from(x[(at + i) % x.len()]) * (std::f64::consts::PI * i as f64 / N as f64).sin().powi(2), 0.0)).collect();
        fft(&mut a, false);
        all += a[N / 2 / up * 21 / 20..N / 2].iter().map(|v| v.0 * v.0 + v.1 * v.1).sum::<f64>();
    }
    10.0 * (all + 1e-9).log10()
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let known = args.first().is_some_and(|a| a == "--known");
    let above_too = args.first().is_some_and(|a| a == "--above");
    if known || above_too {
        args.remove(0);
    }
    let mut seen = BTreeSet::new();
    let (mut all, mut acted) = (0, 0);
    for s in args.iter().flat_map(|a| loops(a)) {
        let l = &s.x[s.begin..];
        let Some(h) = hiss::listen(l, s.up) else { continue };
        // The same sound is in many songs.
        if !seen.insert(l.iter().step_by(97).map(|v| (v * 1000.0) as i32).collect::<Vec<_>>()) {
            continue;
        }
        if known {
            if !s.fine || h.against > -36.0 || h.unsteady > 4.0 {
                continue;
            }
            let power = |x: &mut dyn Iterator<Item = f64>| x.map(|v| v * v).sum::<f64>();
            let loud = (power(&mut l.iter().map(|&v| f64::from(v))) / l.len() as f64).sqrt();
            print!("{:54}", s.name);
            for below in [12.0f64, 18.0, 24.0, 40.0] {
                let mut seed = 1u32;
                // Hiss that falls towards the top, as that of old samplers does.
                let mut last = 0.0;
                let hiss: Vec<f64> = l.iter().map(|_| {
                    seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    last = 0.5 * last + f64::from(seed as i32) / f64::from(i32::MAX);
                    last
                }).collect();
                let k = loud * 10f64.powf(-below / 20.0) / (power(&mut hiss.iter().copied()) / l.len() as f64).sqrt();
                let mut x = s.x.clone();
                x[s.begin..].iter_mut().zip(&hiss).for_each(|(x, h)| *x += (h * k) as f32);
                let heard = hiss::listen(&x[s.begin..], s.up).unwrap();
                let new = heard.less(&x, &x[s.begin..]).1;
                let off = power(&mut new.iter().zip(l).map(|(a, b)| f64::from(a - b))) / l.len() as f64;
                print!("  {below:2.0} -> {:4.1}{}", 20.0 * loud.log10() - 10.0 * off.log10(), if heard.bothers() { " " } else { "-" });
            }
            println!();
            continue;
        }
        all += 1;
        print!("{:54} {:6.0} Hz {:5.2} s  hiss {:+6.1}  unsteady {:4.1} ", s.name, s.rate, l.len() as f64 / s.rate, h.against, h.unsteady);
        if h.bothers() {
            acted += 1;
            let new = h.less(&s.x, l).1;
            let (a, b) = (bands(l), bands(&new));
            print!(" less:");
            for part in [0, 1] {
                print!(" {} ", (0..4).map(|k| format!("{:+5.1}", b[part][k] - a[part][k])).collect::<Vec<_>>().join(" "));
            }
        }
        if above_too && h.bothers() {
            // What becomes of the treble above the sample's own top.
            let [a, b] = [false, true].map(|calm| {
                let y = restore_with(&s.x, Some(l), Care { bits: if s.fine { 16 } else { 8 }, up: s.up, rate: s.rate, top: Top::Heard(More { calm, ..More::default() }) });
                let l = y.looped.unwrap();
                l.data[l.start..][..l.len].to_vec()
            });
            let off: Vec<f32> = a.iter().zip(&b).map(|(a, b)| a - b).collect();
            let [a, b, off] = [&a, &b, &off].map(|x| above(x, s.up));
            print!(" | above {:+5.1}, away {:+5.1}", b - a, off - a);
        }
        println!();
    }
    if !known {
        println!("{acted} of {all} loops");
    }
}
