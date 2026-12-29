//! How large recordings become as FLAC, against WAV, and how long that takes.
use std::time::Instant;
use wavelodia::engine::{Mode, Options, render};
use wavelodia::{Song, file};

fn main() {
    let path = std::env::temp_dir().join(format!("wavelodia-size-{}.flac", std::process::id()));
    let mut all = [0.0; 3];
    let line = |[wav, flac, took]: [f64; 3], name: &str| println!("{wav:9.3} MB WAV {flac:9.3} MB FLAC {:6.1} % {took:7.3} s  {name}", 100.0 * flac / wav);
    for p in std::env::args().skip(1) {
        let song = Song::open(p.as_ref()).unwrap_or_else(|e| panic!("{p}: {e}"));
        let Song::Audio(s) = &song else { panic!("{p} is not a recording") };
        let x = render(&song, Mode::Original, &Options { rate: s.rate, max_seconds: f64::MAX, ..Options::default() });
        let from = Instant::now();
        file::write(&path, s.rate, 24, &x).unwrap();
        let took = from.elapsed().as_secs_f64();
        let size = std::fs::metadata(&path).unwrap().len();
        std::fs::remove_file(&path).unwrap();
        let one = [(44 + 6 * x.len()) as f64 / 1e6, size as f64 / 1e6, took];
        line(one, &p);
        all = [0, 1, 2].map(|i| all[i] + one[i]);
    }
    line(all, "together");
}
