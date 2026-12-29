//! Stereo files with 16 or 24 bits: WAV, or FLAC when the name says so.
use crate::tags::{Tags, chunk};
use std::io::{self, Write};
use std::path::Path;

fn quantize(s: f32) -> i32 {
    // So that what came from whole numbers becomes the same ones again.
    (f64::from(s) * 8_388_608.0).round().clamp(-8_388_608.0, 8_388_607.0) as i32
}

/// With 16 bits a note that dies away would end in crackles that follow it, for its last steps are coarse. So a random part of a
/// step is added first (TPDF, two throws of a die), and what is left is an even hiss 93 dB below full scale. Silence stays silent,
/// and what had 16 bits from the beginning stays as it is.
fn shorten(frames: &[[f32; 2]]) -> Vec<[i16; 2]> {
    let steps = |s: f32| f64::from(s) * 32_768.0;
    let whole = frames.iter().flatten().all(|&s| steps(s).fract() == 0.0);
    // The same file each time.
    let throw = |n: u64| {
        let n = (n ^ (n >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let n = (n ^ (n >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        let n = n ^ (n >> 31);
        (f64::from(n as u32) - f64::from((n >> 32) as u32)) / 4_294_967_296.0
    };
    frames.iter().enumerate().map(|(i, f)| std::array::from_fn(|side| {
        let more = if whole || *f == [0.0; 2] { 0.0 } else { throw((2 * i as u64 + side as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15)) };
        (steps(f[side]) + more).round().clamp(-32_768.0, 32_767.0) as i16
    })).collect()
}

/// Bytes of sound in a WAV of so many frames, with `more` bytes that are not sound.
fn wav_size(frames: u64, bits: u16, more: u32) -> io::Result<u32> {
    u32::try_from(frames * u64::from(bits / 4) + u64::from(more)).map(|n| n - more).map_err(|_| io::Error::other("too long for a WAV file, which ends at 4 GB; choose FLAC"))
}

/// Whether there is memory for a file of that length while it is made. Without it the program could not go on.
pub fn fits(seconds: f64, rate: u32) -> Result<(), String> {
    // The sound gets twice the room when it has filled what it had, and for a moment there is the old one too.
    let mut all: Vec<[f32; 6]> = Vec::new();
    let frames = (seconds + 10.0) * f64::from(rate);
    if frames < 2e9 && all.try_reserve_exact(frames as usize).is_ok() { Ok(()) } else { Err("this recording is too long to save at that rate".into()) }
}

/// `bits` are 16 or 24. The file tells nothing of itself.
pub fn write(path: &Path, rate: u32, bits: u16, frames: &[[f32; 2]]) -> Result<(), Box<dyn std::error::Error>> {
    write_told(path, rate, bits, frames, &Tags::default())
}

/// What a file of that name is, if `write` takes it at all.
pub fn kind(path: &Path) -> &'static str {
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("flac")) { "FLAC" } else { "WAV" }
}

/// The same with what it tells.
pub fn write_told(path: &Path, rate: u32, bits: u16, frames: &[[f32; 2]], tags: &Tags) -> Result<(), Box<dyn std::error::Error>> {
    if ![16, 24].contains(&bits) {
        return Err("a file has 16 or 24 bits".into());
    }
    let save = match path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() {
        Some("wav") => write_wav,
        Some("flac") => write_flac,
        _ => return Err("the file name must end in .wav or .flac".into()),
    };
    Ok(save(path, rate, bits, frames, tags)?)
}

fn write_flac(path: &Path, rate: u32, bits: u16, frames: &[[f32; 2]], tags: &Tags) -> io::Result<()> {
    // Before a file that is there already is lost.
    crate::flac::takes(rate)?;
    let words = if tags.none() { Vec::new() } else { tags.vorbis() };
    let mut w = io::BufWriter::new(std::fs::File::create(path)?);
    if bits == 16 {
        return crate::flac::write(&mut w, rate, 16, &words, &shorten(frames), |f| f.map(i32::from));
    }
    crate::flac::write(&mut w, rate, 24, &words, frames, |f| f.map(quantize))
}

fn write_wav(path: &Path, rate: u32, bits: u16, frames: &[[f32; 2]], tags: &Tags) -> io::Result<()> {
    // After the sound, which then begins where it does in the simplest of files. Windows shows no title if this stands before it.
    let mut after = Vec::new();
    chunk(&mut after, b"LIST", &tags.info());
    chunk(&mut after, b"id3 ", &tags.id3());
    let more = 36 + after.len() as u32;
    let bytes = wav_size(frames.len() as u64, bits, more)?;
    let mut w = io::BufWriter::new(std::fs::File::create(path)?);
    w.write_all(b"RIFF")?;
    w.write_all(&(more + bytes).to_le_bytes())?;
    w.write_all(b"WAVEfmt ")?;
    w.write_all(&16u32.to_le_bytes())?;
    w.write_all(&1u16.to_le_bytes())?;
    w.write_all(&2u16.to_le_bytes())?;
    w.write_all(&rate.to_le_bytes())?;
    w.write_all(&(rate * u32::from(bits / 4)).to_le_bytes())?;
    w.write_all(&(bits / 4).to_le_bytes())?;
    w.write_all(&bits.to_le_bytes())?;
    w.write_all(b"data")?;
    w.write_all(&bytes.to_le_bytes())?;
    if bits == 16 {
        for s in shorten(frames).iter().flatten() {
            w.write_all(&s.to_le_bytes())?;
        }
    } else {
        for s in frames.iter().flatten() {
            w.write_all(&quantize(*s).to_le_bytes()[..3])?;
        }
    }
    // A frame has 4 or 6 bytes, so this begins at an even place.
    w.write_all(&after)?;
    w.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flac_is_lossless() {
        let frames: Vec<[f32; 2]> = (0..20_000).map(|i| [(i as f32 * 0.031).sin() * 0.8, (i as f32 * 0.17).sin().powi(3)]).collect();
        let path = std::env::temp_dir().join(format!("wavelodia-test-{}.flac", std::process::id()));
        write(&path, 48_000, 24, &frames).unwrap();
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
            for (kind, bits) in [("wav", 24), ("flac", 24), ("wav", 16), ("flac", 16)] {
                let path = std::env::temp_dir().join(format!("wavelodia-same-{}-{rate}-{bits}.{kind}", std::process::id()));
                write(&path, rate, bits, &x).unwrap();
                let back = crate::Song::load(&std::fs::read(&path).unwrap()).map_err(|e| e.to_string()).unwrap();
                std::fs::remove_file(&path).unwrap();
                assert!(render(&back, Mode::Original, &Options { rate, max_seconds: f64::MAX, ..Options::default() }) == x, "{rate} {bits} {kind}");
                assert_eq!(x[77].map(|v| v * 32_768.0), [77 * 2, 77 * 2 + 1].map(|i: u32| f32::from((i.wrapping_mul(2_654_435_761) >> 16) as i16)));
            }
        }
    }

    /// A tone far below the last of 16 bits: rounded alone it would be gone, or have overtones of its own.
    #[test]
    fn sixteen_bits_hiss_but_do_not_bend() {
        const LEN: usize = 48_000;
        let tone = |k: f64| move |i: usize| (std::f64::consts::TAU * k * i as f64 / LEN as f64).sin();
        let x: Vec<[f32; 2]> = (0..LEN).map(|i| [(1.2 / 32_768.0 * tone(500.0)(i)) as f32, 0.0]).collect();
        let part = |y: &[[i16; 2]], k: f64| {
            let turn = |i: usize| std::f64::consts::TAU * k * i as f64 / LEN as f64;
            let (a, b) = y.iter().enumerate().fold((0.0, 0.0), |(a, b), (i, f)| (a + f64::from(f[0]) * turn(i).cos(), b + f64::from(f[0]) * turn(i).sin()));
            a.hypot(b) * 2.0 / LEN as f64
        };
        let y = shorten(&x);
        let hard: Vec<[i16; 2]> = x.iter().map(|f| f.map(|s| (s * 32_768.0).round() as i16)).collect();
        println!("tone {:.3}, its third {:.4}, and without the throws {:.3}, {:.4}", part(&y, 500.0), part(&y, 1500.0), part(&hard, 500.0), part(&hard, 1500.0));
        assert!((part(&y, 500.0) - 1.2).abs() < 0.03 && part(&hard, 1500.0) > 0.1);
        for k in [1500.0, 2500.0, 3500.0] {
            assert!(part(&y, k) < 0.02, "{k}: {}", part(&y, k));
        }
        // Two throws of a die, and the rounding: a quarter of a step squared, whatever plays.
        let noise = |y: &[[i16; 2]]| y.iter().zip(&x).map(|(a, b)| (f64::from(a[0]) - f64::from(b[0]) * 32_768.0).powi(2)).sum::<f64>() / LEN as f64;
        assert!((noise(&y) - 0.25).abs() < 0.01, "{}", noise(&y));
        assert_eq!(shorten(&[[0.0; 2]; 9]), [[0; 2]; 9]);
        assert_eq!(shorten(&[[2.0, -2.0], [0.3, 0.0]])[0], [32_767, -32_768]);
    }

    #[test]
    fn what_cannot_be_written_leaves_the_old_file_alone() {
        let path = std::env::temp_dir().join(format!("wavelodia-old-{}.flac", std::process::id()));
        std::fs::write(&path, "old").unwrap();
        assert!(write(&path, 1_536_000, 24, &[[0.5; 2]; 100]).is_err());
        let left = std::fs::read(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(left, b"old");
    }

    #[test]
    fn too_long_is_said_and_not_tried() {
        assert_eq!([16, 24].map(|bits| wav_size(1000, bits, 36).unwrap()), [4000, 6000]);
        assert!(wav_size(1 << 30, 16, 36).is_err() && wav_size(1 << 30, 24, 36).is_err() && wav_size(900_000_000, 16, 36).is_ok());
        assert!(fits(60.0, 48_000).is_ok());
        assert!(fits(7.0 * 24.0 * 3600.0, 192_000).is_err());
    }
}
