//! The `Original` voices of any song as raw f32, for comparing with an emulated Amiga.
//! usage: dump SONG OUT RATE SECONDS [START...]
use wavelodia::{Song, engine::original_voices};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().collect();
    let [_, song, out, rate, seconds, start @ ..] = &a[..] else { return Err("usage: dump SONG OUT RATE SECONDS [START...]".into()) };
    let song = Song::open(song.as_ref()).map_err(|e| e.to_string())?;
    let start: Vec<usize> = start.iter().map(|s| s.parse()).collect::<Result<_, _>>()?;
    let v = original_voices(&song, rate.parse()?, seconds.parse()?, &start);
    let bytes: Vec<u8> = (0..v[0].len()).flat_map(|i| v.iter().flat_map(move |v| v[i].to_le_bytes())).collect();
    std::fs::write(format!("{out}.f32"), bytes)?;
    if let Song::Ahx(s) = &song {
        let mut p = wavelodia::formats::ahx::Replayer::new(s, 0);
        let ticks: Vec<u8> = (0..(seconds.parse::<f64>()? * wavelodia::formats::ahx::PAULA_HZ / s.tick_clocks() as f64) as usize)
            .flat_map(|_| p.tick().map(|v| [v.period.to_le_bytes(), v.volume.to_le_bytes(), (v.wave.shape as u16).to_le_bytes()]).into_iter().flatten().flatten().collect::<Vec<_>>())
            .collect();
        std::fs::write(format!("{out}.ticks"), ticks)?;
    }
    Ok(())
}
