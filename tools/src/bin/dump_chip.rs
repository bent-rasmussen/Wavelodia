//! Writes what a TFMX or ProTracker song tells the sound chip and what comes out of it, for
//! tools/compare/compare_chip.py: cargo run --release -p wavelodia-tools --bin dump_chip -- SONG OUT FRAMES [TUNE] [CLOCKS PER FRAME] [PLACE IN LINE] [PLACE IN FRAME]
use wavelodia::chips::amiga::Register;
use wavelodia::{Song, engine};
use std::io::Write;

fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let a: Vec<String> = std::env::args().collect();
    let path = std::path::Path::new(&a[1]);
    let song = Song::open(path)?;
    let frames: usize = a[3].parse()?;
    let tune = a.get(4).map_or(Ok(0), |t| t.parse())?;
    let step: usize = a.get(5).map_or(Ok(80), |t| t.parse())?;
    let first: u64 = a.get(6).map_or(Ok(117), |t| t.parse())?;
    eprintln!("{}", song.describe());
    let mut r = engine::on_chip(&song, tune).ok_or("its player does not run the sound chip")?;
    r.compare(first);
    let mut regs = vec![[[0u16; 2]; 4]; frames];
    let mut levels = vec![[0f32; 4]; frames];
    let start: u64 = a.get(7).map_or(Ok(0), |t| t.parse())?;
    let mut clock = start;
    // From this frame on, the value holds.
    let frame = |at: u64| usize::try_from(at).unwrap().div_ceil(step);
    let (mut last_regs, mut last) = ([[(0usize, 0u16); 2]; 4], [(0u64, 0f32); 7]);
    // What the emulated Amiga gives is the average over a frame, at half the size.
    let end = (frames * step) as u64;
    let mut hold = |v: usize, from: u64, to: u64, value: f32| {
        let (mut from, to) = (from.min(end), to.min(end));
        while from < to {
            let f = from as usize / step;
            let until = to.min(((f + 1) * step) as u64);
            levels[f][v] += value / 2.0 * (until - from) as f32 / step as f32;
            from = until;
        }
    };
    while clock / step as u64 <= frames as u64 {
        let Some(n) = r.tick() else { break };
        for (at, v, reg, value) in r.log() {
            let (k, at) = (usize::from(reg == Register::Volume), frame(at - first + start).min(frames));
            let (from, old) = last_regs[v][k];
            (from..at).for_each(|f| regs[f][v][k] = old);
            last_regs[v][k] = (at, value);
        }
        for (v, l) in r.levels().into_iter().enumerate() {
            for (at, value) in l {
                hold(v.min(3), last[v].0, clock + at, last[v].1);
                last[v] = (clock + at, value);
            }
        }
        clock += n;
    }
    for v in 0..4 {
        (0..2).for_each(|k| (last_regs[v][k].0..frames).for_each(|f| regs[f][v][k] = last_regs[v][k].1));
    }
    // With seven voices the last four are one to the Amiga.
    (0..7).for_each(|v| hold(v.min(3), last[v].0, end, last[v].1));
    std::fs::File::create(format!("{}.regs", a[2]))?.write_all(&regs.iter().flatten().flatten().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>())?;
    std::fs::File::create(format!("{}.f32", a[2]))?.write_all(&levels.iter().flatten().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>())?;
    eprintln!("{clock} clocks, loops {}", r.loops());
    Ok(())
}
