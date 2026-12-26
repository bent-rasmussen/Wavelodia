//! What movement in long notes does to a song: how much of the time a voice that sounds has any, how far it is from
//! the voice without it, how loud the song is, and what it costs.
//! usage: movement SECONDS SONG...
use wavelodia::Song;
use wavelodia::engine::{Block, Mode, Options, Player, analyse, dsp::loudness};
use std::time::Instant;

/// The song, every voice, and how long it took.
fn play(song: &Song, o: &Options) -> (Vec<[f32; 2]>, Vec<Vec<f32>>, f64) {
    let (mut p, mut b, t) = (Player::new(song, Mode::Enhanced, o), Block::default(), Instant::now());
    let (mut all, mut voices) = (Vec::new(), Vec::new());
    while p.time() < o.max_seconds && p.next_block(&mut b) {
        all.extend_from_slice(&b.frames);
        voices.resize(b.voices.len(), Vec::new());
        voices.iter_mut().zip(&b.voices).for_each(|(v, b): (&mut Vec<f32>, _)| v.extend_from_slice(b));
    }
    (all, voices, t.elapsed().as_secs_f64())
}

fn main() {
    let mut args = std::env::args().skip(1);
    let max_seconds: f64 = args.next().and_then(|s| s.parse().ok()).expect("seconds");
    for path in args {
        let song = Song::open(path.as_ref()).unwrap();
        let a = analyse(&song, 0);
        let o = Options { max_seconds, tone: a.tone, ..Options::default() };
        let (without, still, plain) = play(&song, &o);
        let (with, moving, took) = play(&song, &Options { movement: true, ..o });
        // In tenths of a second.
        let (mut sounds, mut moves, mut off) = (0, 0, 0.0);
        for (a, b) in still.iter().zip(&moving) {
            for (a, b) in a.chunks_exact(4800).zip(b.chunks_exact(4800)) {
                let power = a.iter().map(|v| v * v).sum::<f32>();
                let other = a.iter().zip(b).map(|(a, b)| (a - b).powi(2)).sum::<f32>();
                if power > 4800.0 * 1e-6 {
                    sounds += 1;
                    if other > power * 1e-4 {
                        moves += 1;
                        off += f64::from(other / power);
                    }
                }
            }
        }
        let share = 100.0 * f64::from(moves) / f64::from(sounds.max(1));
        println!("{:32} {share:5.1} % of the time, {:5.1} dB below the voice; song {:+.2} dB, time {:+3.0} %", path.rsplit(['/', '\\']).next().unwrap(), 10.0 * (off / f64::from(moves.max(1))).log10(), loudness(&with, 48_000.0) - loudness(&without, 48_000.0), 100.0 * (took / plain - 1.0));
    }
}
