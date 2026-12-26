//! MusicLine registers per tick with their time in Paula clocks, for tools/compare/compare_aon.py,
//! and the waveform of each voice, for tools/compare/compare_waves.py.
use wavelodia::formats::ml::{Loop, Replayer, Segment, Song, Trigger};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().collect();
    let [_, song, out, ticks] = &a[..] else { return Err("usage: dump_ml song.ml OUT TICKS".into()) };
    let song = Song::load(&std::fs::read(song)?)?;
    let mut p = Replayer::new(&song, 0);
    let (mut clock, mut bytes, mut waves) = (0u64, Vec::new(), Vec::new());
    // What each voice loops, since when, and how many bytes are left of what was there before.
    let mut looped = vec![(Loop::Silence, 0f64); p.voices()];
    // The last waveform made by each voice, which goes on until there is a new one.
    let mut made = vec![[0i8; 256]; p.voices()];
    // Voices that play past the end of a waveform, where the Amiga finds whatever is next in memory.
    let mut lost = vec![false; p.voices()];
    let past = |s: Segment| s.start + s.len == song.samples[s.sample].data.len() && song.samples[s.sample].kind != 0 && !s.len.is_power_of_two();
    for _ in 0..ticks.parse()? {
        let voices = p.tick();
        bytes.extend((clock as u32).to_le_bytes());
        for (((v, l), made), lost) in voices.iter().zip(&mut looped).zip(&mut made).zip(&mut lost).take(4) {
            bytes.extend(u32::from(v.period).to_le_bytes());
            bytes.extend(u32::from(v.volume).to_le_bytes());
            let long = |l: Loop| match l {
                Loop::To(s) => s.len,
                Loop::Shaped { len } => len,
                _ => 0,
            } as f64;
            if let Some(Trigger::Sample(s)) = v.trigger {
                l.1 = s.len as f64;
            } else if v.trigger.is_none() && v.repeat != Loop::Keep && v.repeat != l.0 {
                l.1 = l.1.max(long(l.0));
            }
            if v.repeat != Loop::Keep {
                l.0 = v.repeat;
            }
            if matches!(v.repeat, Loop::Shaped { .. }) {
                *made = v.wave;
            }
            if v.trigger.is_some() {
                *lost = false;
            }
            // A window that was never set up looks at address 0.
            *lost |= v.moving && v.repeat == Loop::Keep;
            *lost |= matches!(v.trigger, Some(Trigger::Sample(s)) if past(s)) || matches!(v.repeat, Loop::To(s) if past(s));
            // Length, or 0 for a recording; then room for 256 bytes.
            let mut wave = [0i8; 256];
            let len = match l.0 {
                _ if *lost => 0,
                _ if l.1 > 0.0 && !matches!((v.trigger, l.0), (Some(Trigger::Sample(a)), Loop::To(b)) if a == b) => 0,
                Loop::To(s) if s.len <= 256 => {
                    wave[..s.len].copy_from_slice(&song.samples[s.sample].data[s.start..s.start + s.len]);
                    s.len
                }
                Loop::Shaped { len } => {
                    wave = *made;
                    len
                }
                _ => 0,
            };
            waves.extend((len as u16).to_le_bytes());
            waves.extend(wave.map(|b| b as u8));
            l.1 -= p.tick_clocks() as f64 / f64::from(v.period);
        }
        clock += p.tick_clocks();
    }
    println!("loops {} stopped {}", p.loops, p.stopped);
    std::fs::write(format!("{out}.waves"), waves)?;
    Ok(std::fs::write(format!("{out}.aticks"), bytes)?)
}
