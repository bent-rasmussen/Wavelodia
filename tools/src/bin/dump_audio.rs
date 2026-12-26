//! For tools/compare/compare_audio.py: `whole` writes a recording as `Original` plays it, as 32-bit floats;
//! `seeks` enters it in many places and compares with what was there when it was played through.
use wavelodia::Song;
use wavelodia::formats::audio::Reader;
use wavelodia::engine::{Mode, Options, render};
use std::io::Write;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let song = Song::open(args[1].as_ref()).unwrap_or_else(|e| { eprintln!("{e}"); std::process::exit(1) });
    let Song::Audio(s) = &song else { panic!("not a recording") };
    if args[2] == "whole" {
        let all = render(&song, Mode::Original, &Options { rate: s.rate, max_seconds: f64::MAX, ..Options::default() });
        let bytes: Vec<u8> = all.iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
        std::io::stdout().write_all(&bytes).unwrap();
        return;
    }
    let mut all = Vec::new();
    let mut r = Reader::new(s).unwrap();
    while r.read(&mut all) {}
    let (mut worst, mut at) = (0.0f32, 12_345u64);
    for _ in 0..40 {
        at = at * 1_103_515_245 % 2_147_483_647;
        let from = at % s.frames;
        r.seek(s, from);
        let mut part = Vec::new();
        while part.len() < 5000 && r.read(&mut part) {}
        let right = &all[from as usize..];
        assert!(part.len() >= right.len().min(5000), "too little after {from}: {} of {}", part.len(), right.len());
        worst = part.iter().zip(right).flat_map(|(a, b)| [(a[0] - b[0]).abs(), (a[1] - b[1]).abs()]).fold(worst, f32::max);
    }
    println!("{}, jumps off by {:.1} dB", s.text, 20.0 * (worst + 1e-9).log10());
    std::process::exit(i32::from(worst > 1e-6));
}
