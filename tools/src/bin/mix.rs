//! The output of our copies of the Amiga's mixers for eight voices, for tools/compare/compare_mix.py.
//! usage: mix SONG OUT SECONDS [CLOCKS...]
//! CLOCKS is when Art of Noise's first buffer is mixed, 0..32000. A real Amiga starts anywhere.
use wavelodia::engine::mixers::{AonMixer, MlMixer};
use wavelodia::{Song, engine::PAULA_HZ, formats::{aon, ml}};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().collect();
    let [_, song, out, seconds, starts @ ..] = &a[..] else { return Err("usage: mix SONG OUT SECONDS [CLOCKS...]".into()) };
    let song = Song::open(song.as_ref()).map_err(|e| e.to_string())?;
    let end = (seconds.parse::<f64>()? * PAULA_HZ) as u64;
    // Which voices share a channel.
    let write = |name: String, ticks: Vec<Vec<Vec<f32>>>, place: [usize; 8]| {
        let mut bytes = Vec::new();
        for voices in ticks {
            for i in 0..voices[0].len() {
                let mut sum = [0.0; 4];
                voices.iter().zip(place).for_each(|(v, p)| sum[p] += v[i] * 64.0);
                bytes.extend(sum.map(|s| s as i8 as u8));
            }
        }
        std::fs::write(name, bytes)
    };
    match &song {
        Song::Aon(s) if s.channels > 4 => {
            let starts = if starts.is_empty() { vec!["0".to_string()] } else { starts.to_vec() };
            for start in &starts {
                let (mut p, mut m, mut clock, mut all) = (aon::Replayer::new(s), AonMixer::new(s), 0, Vec::new());
                m.wait = start.parse()?;
                while clock < end {
                    let voices = p.tick();
                    all.push(m.tick(&voices, p.tick_clocks()));
                    clock += p.tick_clocks();
                }
                write(if starts.len() > 1 { format!("{out}.{start}.mix") } else { format!("{out}.mix") }, all, [0, 0, 1, 1, 2, 2, 3, 3])?;
            }
        }
        Song::Ml(s) if s.eight(0) => {
            let (mut p, mut m, mut clock, mut all) = (ml::Replayer::new(s, 0), MlMixer::new(8), 0, Vec::new());
            while clock < end && !p.stopped {
                let voices = p.tick();
                all.push(m.tick(s, &voices, p.tick_clocks()));
                clock += p.tick_clocks();
            }
            // How long each tick is, for the script.
            std::fs::write(format!("{out}.ticks"), all.iter().flat_map(|t| (t[0].len() as u32).to_le_bytes()).collect::<Vec<_>>())?;
            write(format!("{out}.mix"), all, [0, 1, 2, 3, 0, 1, 2, 3])?;
        }
        _ => return Err("this song needs no mixer".into()),
    }
    Ok(())
}
