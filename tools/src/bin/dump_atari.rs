//! Writes what a TFMX song for the Atari ST has in the 14 registers of the sound chip in each tick, for
//! tools/compare/compare_atari.py: cargo run --release -p wavelodia-tools --bin dump_atari -- SONG OUT TICKS [TUNE]
use wavelodia::Song;
use wavelodia::formats::tfmx::atari::Replayer;

fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let a: Vec<String> = std::env::args().collect();
    let song = Song::open(std::path::Path::new(&a[1]))?;
    let Song::Tfmx(tfmx) = &song else { return Err("not a TFMX song".into()) };
    if !song.atari() {
        return Err("not for the Atari ST".into());
    }
    let mut r = Replayer::new(tfmx, a.get(4).map_or(Ok(0), |t| t.parse())?);
    let mut out = Vec::new();
    for _ in 0..a[3].parse::<usize>()? {
        if r.tick().is_none() {
            break;
        }
        out.extend(r.chip.registers());
    }
    std::fs::write(&a[2], out)?;
    eprintln!("{}, loops {}", song.describe(), r.loops());
    Ok(())
}
