//! What the newer parts of Enhanced do to a song. For notes that are repeated: how many of their beginnings are the same
//! as one of the last sixteen in that voice, without a colour of their own and with it. For that, for first echoes of
//! each voice's own, for echoes that the composer wrote, for places of each instrument's own, for clean loops, for less hiss, for full tails, for full peaks and for rebuilt synths: how much louder or softer the song gets,
//! how far it is from what it was, how wide it is (sides against middle, in dB), and what it costs.
//! usage: improvements SECONDS [variation|echoes|written|ringing|places|loops|hiss|tails|peaks|rebuilt|all] SONG...
use std::time::Instant;
use wavelodia::Song;
use wavelodia::engine::{Analysis, Block, Mode, Options, Player, analyse, dsp::loudness, written::count};

/// How long the beginning of a note is, and how far it may be off, in samples.
const LONG: usize = 2880;
const OFF: usize = 48;

fn play(song: &Song, seconds: f64, o: &Options) -> (Vec<[f32; 2]>, Vec<Vec<f32>>, f64) {
    let mut p = Player::new(song, Mode::Enhanced, o);
    p.seek(15.0);
    let (until, mut b, t) = (p.time() + seconds, Block::default(), Instant::now());
    let (mut all, mut voices) = (Vec::new(), Vec::new());
    while p.time() < until && p.next_block(&mut b) {
        all.extend_from_slice(&b.frames);
        voices.resize(b.voices.len(), Vec::new());
        voices.iter_mut().zip(&b.voices).for_each(|(v, b): (&mut Vec<f32>, _)| v.extend_from_slice(b));
    }
    (all, voices, t.elapsed().as_secs_f64())
}

/// Where the sound suddenly gets louder.
fn beginnings(x: &[f32]) -> Vec<usize> {
    let level: Vec<f32> = x.chunks(48).map(|c| c.iter().fold(0.0, |m, v| v.abs().max(m))).collect();
    let mut found: Vec<usize> = Vec::new();
    for i in 25..level.len() {
        let at = i * 48;
        // Against the loudest of the 20 ms before, so that the turns of a deep tone do not count.
        if level[i] > 0.04 && level[i] > 2.5 * level[i - 22..i - 1].iter().fold(0.0, |m, v| v.max(m)) && found.last().is_none_or(|l| at - l > 4800) && at > OFF && at + LONG + OFF < x.len() {
            found.push(at);
        }
    }
    found
}

fn alike(x: &[f32], a: usize, b: usize) -> f32 {
    // Every third is enough to tell.
    let one = &x[a..a + LONG];
    let power = |x: &[f32]| x.iter().step_by(3).map(|v| v * v).sum::<f32>();
    let own = power(one);
    (b - OFF..=b + OFF).map(|b| {
        let other = &x[b..b + LONG];
        one.iter().zip(other).step_by(3).map(|(a, b)| a * b).sum::<f32>() / (own * power(other) + 1e-12).sqrt()
    }).fold(0.0, f32::max)
}

fn main() {
    let mut args = std::env::args().skip(1).peekable();
    let seconds: f64 = args.next().and_then(|s| s.parse().ok()).expect("seconds");
    let only = args.next_if(|a| ["variation", "echoes", "written", "ringing", "places", "loops", "hiss", "tails", "peaks", "rebuilt", "all"].contains(&a.as_str()));
    let none = Options { variation: false, placed: false, clean_loops: false, less_hiss: false, full_tails: false, rebuilt: false, ringing: false, ..Options::default() };
    for path in args {
        let song = Song::open(path.as_ref()).unwrap();
        // Once for nothing, so that all samples are ready.
        play(&song, 0.1, &none);
        let (plain, voices, before) = play(&song, seconds, &none);
        let Analysis { chairs, written, struck, usual, .. } = analyse(&song, 0);
        let wide = |x: &[[f32; 2]]| {
            let part = |f: fn(&[f32; 2]) -> f32| x.iter().map(|x| f64::from(f(x)).powi(2)).sum::<f64>();
            10.0 * (part(|x| x[0] - x[1]) / part(|x| x[0] + x[1]).max(1e-9)).max(1e-9).log10()
        };
        let lean = |x: &[[f32; 2]]| 10.0 * (x.iter().map(|x| f64::from(x[1] * x[1])).sum::<f64>() / x.iter().map(|x| f64::from(x[0] * x[0])).sum::<f64>()).log10();
        println!("{}", wavelodia::title(path.as_ref()));
        for (name, o) in [("variation", Options { variation: true, ..none }), ("echoes", Options { placed: true, ..none }), ("written", Options { written, ..none }), ("ringing", Options { ringing: true, struck, ..none }), ("places", Options { chairs, ..none }), ("loops", Options { clean_loops: true, ..none }), ("hiss", Options { less_hiss: true, ..none }), ("tails", Options { full_tails: true, ..none }), ("peaks", Options { full_peaks: true, ..none }), ("rebuilt", Options { rebuilt: true, usual, ..none }), ("all", Options { chairs, written, struck, less_hiss: true, full_tails: true, rebuilt: true, usual, ..Options::default() })] {
            if only.as_ref().is_some_and(|o| o != name) {
                continue;
            }
            let (new, others, after) = play(&song, seconds, &o);
            let power = |x: &mut dyn Iterator<Item = f32>| x.map(|v| f64::from(v * v)).sum::<f64>();
            let off = power(&mut plain.iter().zip(&new).flat_map(|(a, b)| [a[0] - b[0], a[1] - b[1]])) / power(&mut plain.iter().flatten().copied());
            print!("  {name:12} {:+.2} dB louder, {:4.0} dB away, {:+4.0} % time, width {:.1} -> {:.1}, right against left {:+.1} -> {:+.1}", loudness(&new, 48_000.0) - loudness(&plain, 48_000.0), 10.0 * off.max(1e-20).log10(), 100.0 * (after / before - 1.0), wide(&plain), wide(&new), lean(&plain), lean(&new));
            if name == "written" {
                let [notes, echoes] = count(&song, 0, written);
                print!(", {echoes} of {notes} notes, rows by instrument {:?}", written.all().collect::<Vec<_>>());
            }
            if name == "variation" {
                let (mut all, mut same) = (0, [0; 2]);
                for (v, o) in voices.iter().zip(&others) {
                    // The same places in both.
                    let at = beginnings(v);
                    for (i, &a) in at.iter().enumerate().skip(1) {
                        all += 1;
                        for (same, x) in same.iter_mut().zip([v, o]) {
                            *same += usize::from(at[i.saturating_sub(16)..i].iter().any(|&b| alike(x, a, b) > 0.995));
                        }
                    }
                }
                let part = |n: usize| 100.0 * n as f64 / f64::from(all.max(1));
                print!(", {all} notes, the same {:.0} -> {:.0} %", part(same[0]), part(same[1]));
            }
            println!();
        }
    }
}
