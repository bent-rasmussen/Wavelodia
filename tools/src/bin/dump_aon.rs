//! Registers per tick with their time in Paula clocks, for tools/compare/compare_aon.py.
use wavelodia::formats::aon::{Replayer, Song};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().collect();
    let [_, song, out, ticks] = &a[..] else { return Err("usage: dump_aon song.aon OUT TICKS".into()) };
    let song = Song::load(&std::fs::read(song)?)?;
    let mut p = Replayer::new(&song);
    let (mut clock, mut bytes) = (0u64, Vec::new());
    for _ in 0..ticks.parse()? {
        let voices = p.tick();
        bytes.extend((clock as u32).to_le_bytes());
        for v in voices {
            bytes.extend(u32::from(v.period).to_le_bytes());
            bytes.extend(u32::from(v.volume).to_le_bytes());
        }
        clock += p.tick_clocks();
    }
    Ok(std::fs::write(format!("{out}.aticks"), bytes)?)
}
