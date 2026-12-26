//! Plays every song in a folder to the end, to find those that go wrong. Files that are no songs are left out.
//! usage: all_songs FOLDER LOG original|clean|enhanced [SECONDS] [THREADS]
//! Every song gets one line in LOG as soon as it is done. Goes on where it stopped if LOG is there already.
use wavelodia::{Song, engine::{Block, Mode, Options, Player}};
use std::{collections::HashSet, fs, io::Write, path::PathBuf, sync::{Mutex, atomic::{AtomicUsize, Ordering::Relaxed}}};

fn walk(p: PathBuf, out: &mut Vec<PathBuf>) {
    if p.is_dir() {
        fs::read_dir(p).into_iter().flatten().flatten().for_each(|e| walk(e.path(), out));
    } else {
        out.push(p);
    }
}

fn play(song: &Song, mode: Mode, seconds: f64) -> Result<String, String> {
    let mut lengths = Vec::new();
    for subsong in 0..=song.subsongs() {
        let mut p = Player::new(song, mode, &Options { subsong, max_seconds: seconds, ..Options::default() });
        let (mut b, mut peak) = (Block::default(), 0f32);
        while p.next_block(&mut b) {
            for v in b.frames.iter().flatten() {
                if !v.is_finite() {
                    return Err(format!("NOT A NUMBER at {:.1} s of {subsong}", p.time()));
                }
                peak = peak.max(v.abs());
            }
        }
        lengths.push(format!("{:.0}{}", p.time(), if peak < 0.001 { " silent" } else if peak > 4.0 { " LOUD" } else { "" }));
    }
    Ok(lengths.join(", "))
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let [_, folder, log, mode, more @ ..] = &a[..] else { return println!("usage: all_songs FOLDER LOG MODE [SECONDS] [THREADS]") };
    let mode = Mode::ALL.into_iter().find(|m| m.name() == mode).expect("no such mode");
    let number = |i: usize, or: f64| more.get(i).and_then(|v| v.parse().ok()).unwrap_or(or);
    let done: HashSet<String> = fs::read_to_string(log).unwrap_or_default().lines().filter_map(|l| l.split('\t').next_back().map(String::from)).collect();
    let mut all = Vec::new();
    walk(folder.into(), &mut all);
    // Half of a TFMX song is no song.
    all.retain(|p| !done.contains(&p.display().to_string()) && !p.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase().starts_with("smpl.")));
    all.sort();
    let out = Mutex::new(fs::OpenOptions::new().create(true).append(true).open(log).expect("cannot write the log"));
    let next = AtomicUsize::new(0);
    std::panic::set_hook(Box::new(|i| eprintln!("{i}")));
    std::thread::scope(|s| for _ in 0..number(1, 4.0) as usize {
        s.spawn(|| while let Some(p) = all.get(next.fetch_add(1, Relaxed)) {
            let Ok(data) = fs::read(p) else { continue };
            let r = wavelodia::guarded(|| match Song::load_with(&data, wavelodia::companion(p).as_deref()) {
                Ok(song) => play(&song, mode, number(0, 600.0)).map_or_else(|e| e, |l| format!("ok\t{l}\t{}", song.describe())),
                Err(e) => format!("REFUSED {e}"),
            });
            let line = r.unwrap_or_else(|_| "CRASHED".into());
            writeln!(out.lock().unwrap(), "{line}\t{}", p.display()).unwrap();
        });
    });
}
