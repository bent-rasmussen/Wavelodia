//! Tables of the MusicLine player, from the formulas they were made with. The few values
//! that the original rounded the other way are listed.
use std::sync::LazyLock;

fn curve<const N: usize>(first: f64, last: f64, over: f64, fixes: &[(usize, i8)]) -> [u16; N] {
    let mut t = std::array::from_fn(|i| (first * (last / first).powf(i as f64 / over)).round() as u16);
    for &(i, by) in fixes {
        t[i] = t[i].wrapping_add_signed(i16::from(by));
    }
    t
}

/// Periods from note 0 up, 32 to the semitone.
pub static PERIODS: LazyLock<[u16; 1921]> = LazyLock::new(|| curve(3590.8, 3590.8 / 32.0, 1920.0, &[(20, 1), (73, 1), (76, 1), (86, 1), (96, 1), (125, 1), (168, 1), (193, 1), (296, 1), (349, 1), (406, 1), (435, 1), (621, 1), (907, 1), (949, 1), (1046, 1), (1179, 1)]));
/// The higher the slower: how lazily the resonance follows the wave.
pub static RESONANCE: LazyLock<[u16; 256]> = LazyLock::new(|| curve(3000.0, 55.0, 255.0, &[(101, -1)]));
/// What resonance loses per sample.
pub static LOSS: LazyLock<[u16; 256]> = LazyLock::new(|| curve(24_080.0, 256.0, 255.0, &[(22, -1), (51, -1), (60, -1), (61, -1), (111, -1), (116, -1), (132, -1), (183, -1)]));
/// Cutoffs of the plain filter and of the resonant one; 32768 is open.
pub static FILTER: LazyLock<[u16; 256]> = LazyLock::new(|| curve(32_768.0, 2048.0, 255.0, &[(105, -1)]));
pub static SHARP_FILTER: LazyLock<[u16; 256]> = LazyLock::new(|| curve(32_768.0, 256.0, 255.0, &[(27, 1), (33, 1), (59, 1), (89, 1), (91, 1)]));

/// A quarter of the sine that vibrato and tremolo follow.
const SINE: [i8; 33] = [0, 1, 3, 4, 6, 7, 9, 10, 12, 13, 15, 16, 18, 19, 20, 21, 22, 24, 25, 26, 27, 27, 28, 29, 30, 30, 31, 31, 31, 32, 32, 32, 32];
/// Half a sine, as in ProTracker.
pub const PT_SINE: [u8; 32] = [0, 24, 49, 74, 97, 120, 141, 161, 180, 197, 212, 224, 235, 244, 250, 253, 255, 253, 250, 244, 235, 224, 212, 197, 180, 161, 141, 120, 97, 74, 49, 24];

/// Vibrato and tremolo shapes: sine, ramp, sawtooth, square. `at` is 0..128.
pub fn swing(shape: u8, at: usize) -> i8 {
    let n = at as i32 & 127;
    let half = (n + 1) / 2;
    match shape {
        0 => {
            let q = SINE[if n & 32 == 0 { n & 31 } else { 32 - (n & 31) } as usize];
            if n < 64 { q } else { -q }
        }
        1 => half as i8,
        2 => if n < 64 { half as i8 } else { -((n - 63) / 2) as i8 },
        _ => if n < 64 { 0 } else { 64 },
    }
}
