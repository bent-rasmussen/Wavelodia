//! Registers per tick with their time in Paula clocks, for tools/compare/compare_aon.py.
use wavelodia::formats::fc::{Replayer, Song, TICK};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().collect();
    let [_, song, out, ticks] = &a[..] else { return Err("usage: dump_fc song.fc OUT TICKS".into()) };
    let song = Song::load(&std::fs::read(song)?)?;
    let mut p = Replayer::new(&song);
    let mut bytes = Vec::new();
    for tick in 0..ticks.parse()? {
        bytes.extend(((tick as u64 * TICK) as u32).to_le_bytes());
        for v in p.tick() {
            bytes.extend(u32::from(v.period).to_le_bytes());
            bytes.extend(u32::from(v.volume).to_le_bytes());
        }
    }
    Ok(std::fs::write(format!("{out}.aticks"), bytes)?)
}
