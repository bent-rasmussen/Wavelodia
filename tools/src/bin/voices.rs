//! Every voice on its own, before panning and effects, as raw f32 at 48 kHz, for
//! tools/compare/compare_modes.py.
//! usage: voices SONG OUT original|clean|enhanced SECONDS [FROM_SECOND]
use wavelodia::Song;
use wavelodia::engine::{Block, Mode, Options, Player, Quality};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().collect();
    let [_, song, out, mode, seconds, from @ ..] = &a[..] else { return Err("usage: voices SONG OUT MODE SECONDS [FROM]".into()) };
    let song = Song::open(song.as_ref()).map_err(|e| e.to_string())?;
    let mode = Mode::ALL.into_iter().find(|m| m.name() == mode).ok_or("unknown mode")?;
    let seconds: f64 = seconds.parse()?;
    let mut p = Player::new(&song, mode, &Options { quality: Quality::Live, ..Options::default() });
    if let Some(from) = from.first() {
        p.seek(from.parse()?);
    }
    let (start, mut block, mut bytes, mut ticks) = (p.time(), Block::default(), Vec::new(), Vec::new());
    while p.time() - start < seconds && p.next_block(&mut block) {
        ticks.extend((block.voices[0].len() as u32).to_le_bytes());
        bytes.extend((0..block.voices[0].len()).flat_map(|i| block.voices.iter().flat_map(move |v| v[i].to_le_bytes())));
    }
    std::fs::write(format!("{out}.ticks"), ticks)?;
    Ok(std::fs::write(format!("{out}.f32"), bytes)?)
}
