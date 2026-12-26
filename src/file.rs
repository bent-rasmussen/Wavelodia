//! 24-bit stereo files: WAV, or FLAC when the name says so.
use std::io::{self, Write};
use std::path::Path;

fn quantize(s: f32) -> i32 {
    // So that what came from whole numbers becomes the same ones again.
    (f64::from(s) * 8_388_608.0).round().clamp(-8_388_608.0, 8_388_607.0) as i32
}

/// Bytes of sound in a WAV of so many frames.
fn wav_size(frames: u64) -> io::Result<u32> {
    u32::try_from(frames * 6 + 36).map(|n| n - 36).map_err(|_| io::Error::other("too long for a WAV file, which ends at 4 GB; choose FLAC"))
}

/// Whether there is memory for a file of that length while it is made. Without it the program could not go on.
pub fn fits(seconds: f64, rate: u32) -> Result<(), String> {
    // The sound gets twice the room when it has filled what it had, and for a moment there is the old one too.
    let mut all: Vec<[f32; 6]> = Vec::new();
    let frames = (seconds + 10.0) * f64::from(rate);
    if frames < 2e9 && all.try_reserve_exact(frames as usize).is_ok() { Ok(()) } else { Err("this recording is too long to save at that rate".into()) }
}

pub fn write(path: &Path, rate: u32, frames: &[[f32; 2]]) -> Result<(), Box<dyn std::error::Error>> {
    let save = match path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() {
        Some("wav") => write_wav,
        Some("flac") => write_flac,
        _ => return Err("the file name must end in .wav or .flac".into()),
    };
    Ok(save(path, rate, frames)?)
}

fn write_flac(path: &Path, rate: u32, frames: &[[f32; 2]]) -> io::Result<()> {
    // Before a file that is there already is lost.
    crate::flac::takes(rate)?;
    crate::flac::write(&mut io::BufWriter::new(std::fs::File::create(path)?), rate, 24, frames, |f| f.map(quantize))
}

fn write_wav(path: &Path, rate: u32, frames: &[[f32; 2]]) -> io::Result<()> {
    let bytes = wav_size(frames.len() as u64)?;
    let mut w = io::BufWriter::new(std::fs::File::create(path)?);
    w.write_all(b"RIFF")?;
    w.write_all(&(36 + bytes).to_le_bytes())?;
    w.write_all(b"WAVEfmt ")?;
    w.write_all(&16u32.to_le_bytes())?;
    w.write_all(&1u16.to_le_bytes())?;
    w.write_all(&2u16.to_le_bytes())?;
    w.write_all(&rate.to_le_bytes())?;
    w.write_all(&(rate * 6).to_le_bytes())?;
    w.write_all(&6u16.to_le_bytes())?;
    w.write_all(&24u16.to_le_bytes())?;
    w.write_all(b"data")?;
    w.write_all(&bytes.to_le_bytes())?;
    for s in frames.iter().flatten() {
        w.write_all(&quantize(*s).to_le_bytes()[..3])?;
    }
    w.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flac_is_lossless() {
        let frames: Vec<[f32; 2]> = (0..20_000).map(|i| [(i as f32 * 0.031).sin() * 0.8, (i as f32 * 0.17).sin().powi(3)]).collect();
        let path = std::env::temp_dir().join(format!("wavelodia-test-{}.flac", std::process::id()));
        write(&path, 48_000, &frames).unwrap();
        let mut r = claxon::FlacReader::open(&path).unwrap();
        let back: Vec<i32> = r.samples().map(Result::unwrap).collect();
        drop(r);
        let head = std::fs::read(&path).unwrap();
        assert_eq!(head[8..10], head[10..12]);
        std::fs::remove_file(&path).unwrap();
        assert_eq!(back, frames.iter().flatten().map(|&s| quantize(s)).collect::<Vec<_>>());
    }

    /// A recording that goes through `Original` and into a file is the same recording.
    #[test]
    fn a_recording_is_saved_as_it_is() {
        use crate::engine::{Mode, Options, file_gain, render};
        for rate in [22_050, 44_100, 48_000] {
            let sound: Vec<u8> = (0..20_000u32).flat_map(|i| ((i.wrapping_mul(2_654_435_761) >> 16) as i16).to_le_bytes()).collect();
            let song = crate::Song::load(&crate::formats::audio::wav(1, 16, 2, rate, &sound)).map_err(|e| e.to_string()).unwrap();
            let x = render(&song, Mode::Original, &Options { rate, max_seconds: f64::MAX, amiga_width: 0.3, ..Options::default() });
            assert_eq!(file_gain(&song, Mode::Original, &x), 1.0);
            for kind in ["wav", "flac"] {
                let path = std::env::temp_dir().join(format!("wavelodia-same-{}-{rate}.{kind}", std::process::id()));
                write(&path, rate, &x).unwrap();
                let back = crate::Song::load(&std::fs::read(&path).unwrap()).map_err(|e| e.to_string()).unwrap();
                std::fs::remove_file(&path).unwrap();
                assert!(render(&back, Mode::Original, &Options { rate, max_seconds: f64::MAX, ..Options::default() }) == x, "{rate} {kind}");
                assert_eq!(x[77].map(|v| v * 32_768.0), [77 * 2, 77 * 2 + 1].map(|i: u32| f32::from((i.wrapping_mul(2_654_435_761) >> 16) as i16)));
            }
        }
    }

    #[test]
    fn what_cannot_be_written_leaves_the_old_file_alone() {
        let path = std::env::temp_dir().join(format!("wavelodia-old-{}.flac", std::process::id()));
        std::fs::write(&path, "old").unwrap();
        assert!(write(&path, 1_536_000, &[[0.5; 2]; 100]).is_err());
        let left = std::fs::read(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(left, b"old");
    }

    #[test]
    fn too_long_is_said_and_not_tried() {
        assert_eq!(wav_size(1000).unwrap(), 6000);
        assert!(wav_size(1 << 30).is_err());
        assert!(fits(60.0, 48_000).is_ok());
        assert!(fits(7.0 * 24.0 * 3600.0, 192_000).is_err());
    }
}
