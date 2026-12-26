//! Loudness of every mode with one common gain, on speakers and headphones, and how fast it is made.
//! usage: level SONG [SECONDS]
use wavelodia::Song;
use wavelodia::engine::{Mode, Options, Quality, dsp::loudness, master::true_peak, render};
use std::time::Instant;

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("a song");
    let max_seconds = args.next().and_then(|s| s.parse().ok()).unwrap_or(20.0);
    let song = Song::open(path.as_ref()).unwrap();
    let analysis = wavelodia::engine::analyse(&song, 0);
    println!("{path}, tone {:?}", analysis.tone);
    for mode in Mode::ALL {
        for (headphones, quality) in [(false, Quality::Live), (true, Quality::Live), (false, Quality::Best), (true, Quality::Best)] {
            if mode == Mode::Original && headphones {
                continue;
            }
            let t = Instant::now();
            let x = render(&song, mode, &Options { headphones, quality, max_seconds, tone: analysis.tone, tuned: analysis.tuned, ..Options::default() });
            let took = t.elapsed().as_secs_f64();
            let mono: Vec<[f32; 2]> = x.iter().map(|f| [(f[0] + f[1]) * 0.5; 2]).collect();
            println!(
                "  {:9} {:10} {quality:?}: {:6.1} LUFS, peak {:5.1} dB, in mono {:+.1} dB, {:5.1} x real time",
                mode.name(), if headphones { "headphones" } else { "speakers" }, loudness(&x, 48_000.0), 20.0 * true_peak(&x).log10(),
                loudness(&mono, 48_000.0) - loudness(&x, 48_000.0), x.len() as f64 / 48_000.0 / took
            );
        }
    }
}
