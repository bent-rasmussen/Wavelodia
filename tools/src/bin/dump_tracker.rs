//! What our players of Impulse Tracker, FastTracker 2 and Scream Tracker 3 do, to be held against the originals with
//! tools/compare/compare_it.py, compare_xm.py and compare_s3m.py.
//! dump_tracker SONG SECONDS voices FROM prints every voice from that second on, and with one more word first how loud each
//! sample is in every 256 points of it; dump_tracker SONG SECONDS OUT writes
//! OUT.pcm: 16 bits, stereo, at the rate of the tracker, and OUT.fm if a synthesizer plays along: 16 bits, mono, at
//! the rate of its chip.
use std::sync::Arc;
use wavelodia::{Song, formats::{it, s3m, tracker::{Bank, Tracker}, xm}};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let song = Song::load(&std::fs::read(&args[0]).unwrap()).unwrap();
    println!("{:?}, {}", song.name(), song.describe());
    let (mut player, bank): (Box<dyn Tracker>, Arc<dyn Bank>) = match song {
        Song::It(s) => (Box::new(it::Replayer::new(s.clone())), s),
        Song::Xm(s) => (Box::new(xm::Replayer::new(s.clone())), s),
        Song::S3m(s) => (Box::new(s3m::Replayer::new(s.clone())), s),
        _ => panic!("not made with one of these trackers"),
    };
    let frames = (args[1].parse::<f64>().unwrap() * player.rate()) as usize;
    if let Some(from) = args.get(3) {
        let from = from.parse::<f64>().unwrap() * player.rate();
        player.mute(true);
        for path in bank.paths().into_iter().filter(|_| args.len() > 4) {
            let loud: Vec<String> = bank.points(path).chunks(256).map(|c| format!("{:.4}", (c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32).sqrt())).collect();
            println!("{path:?}: {}", loud.join(" "));
        }
        let mut at = 0;
        while at < frames && let Some(n) = player.tick() {
            if at as f64 >= from {
                for (i, v) in player.voices().iter().enumerate().filter_map(|(i, v)| Some((i, v.as_ref()?))) {
                    println!("{:7.3} {i:3} ch {:2} {}{} {:?} at {:9.2}{} {:8.1} Hz, {:.3} x {:?}, {:?}", at as f64 / player.rate(), v.channel, if v.start { "start" } else { "     " }, if v.stop { " stop" } else { "" }, v.path, v.at, if v.backwards { " back" } else { "" }, v.hz, v.volume, v.sides, v.filter);
                }
                for (c, s) in player.shots().iter().flatten() {
                    println!("{:7.3} FM  ch {c:2} {} {:8.1} Hz, both heard: {}, bends itself {:.2}, {:?}", at as f64 / player.rate(), if s.start { "start" } else { "     " }, s.hz, s.additive, s.feedback, s.parts);
                }
            }
            at += n;
        }
        return;
    }
    let (mut out, mut synth) = (Vec::new(), None);
    let mut lengths = Vec::new();
    while out.len() / 4 < frames && let Some(n) = player.tick() {
        out.extend(player.mixed().iter().flatten().flat_map(|v| v.to_le_bytes()));
        if let Some(s) = player.synth() {
            synth.get_or_insert_with(Vec::new).extend(s.iter().flat_map(|v| v.to_le_bytes()));
        }
        lengths.push(n);
    }
    std::fs::write(format!("{}.pcm", args[2]), out).unwrap();
    if let Some(s) = synth {
        std::fs::write(format!("{}.fm", args[2]), s).unwrap();
    }
    println!("{} ticks, been around {} times", lengths.len(), player.loops());
}
