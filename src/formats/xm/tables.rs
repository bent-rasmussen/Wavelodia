//! The tables of FastTracker 2. It worked most of them out when it started, and so do we, with its mistakes.
use std::sync::LazyLock;

/// Notes in 16 steps each, ten octaves and one more note.
pub const NOTES: usize = 10 * 12 * 16 + 16;

/// Periods of the Amiga for the lowest octave, eight to a note.
const FINE: [u32; 96] = [
    907, 900, 894, 887, 881, 875, 868, 862, 856, 850, 844, 838, 832, 826, 820, 814, 808, 802, 796, 791, 785, 779, 774,
    768, 762, 757, 752, 746, 741, 736, 730, 725, 720, 715, 709, 704, 699, 694, 689, 684, 678, 675, 670, 665, 660, 655,
    651, 646, 640, 636, 632, 628, 623, 619, 614, 610, 604, 601, 597, 592, 588, 584, 580, 575, 570, 567, 563, 559, 555,
    551, 547, 543, 538, 535, 532, 528, 524, 520, 516, 513, 508, 505, 502, 498, 494, 491, 487, 484, 480, 477, 474, 470,
    467, 463, 460, 457,
];

/// It read past the end of `FINE` for these.
const STRAY: [u16; 17] = [22, 16, 8, 0, 16, 32, 24, 16, 8, 0, 16, 32, 24, 16, 8, 0, 0];

/// The period of every note, as the Amiga had them, and as steps of the same size.
pub static AMIGA: LazyLock<[u16; NOTES]> = LazyLock::new(|| {
    let even = |i: usize| (FINE[i % 192 / 2] * 64 + (1 << (i / 192)) - 1) >> (i / 192 + 1);
    std::array::from_fn(|i| match i {
        _ if i >= NOTES - STRAY.len() => STRAY[i - (NOTES - STRAY.len())],
        _ if i % 2 == 0 => even(i) as u16,
        _ => ((even(i - 1) + even(i + 1)) / 2) as u16,
    })
});

pub static LINEAR: LazyLock<[u16; NOTES]> = LazyLock::new(|| std::array::from_fn(|i| 7744 - 4 * i as u16));

/// An octave in 768 steps, where 1 is 2^24.
pub static OCTAVE: LazyLock<[i32; 768]> = LazyLock::new(|| std::array::from_fn(|i| ((i as f64 / 768.0).exp2() * 16_777_216.0).round() as i32));

/// How loud a voice is on the side it is turned to, where 1 is 65536. Both sides together are always equally loud.
pub static SIDE: LazyLock<[u32; 257]> = LazyLock::new(|| std::array::from_fn(|i| ((i as f64 / 256.0).sqrt() * 65536.0).round() as u32));

/// Half a sine for vibrato and tremolo.
pub const SWING: [u8; 32] = [
    0, 24, 49, 74, 97, 120, 141, 161, 180, 197, 212, 224, 235, 244, 250, 253, 255, 253, 250, 244, 235, 224, 212, 197,
    180, 161, 141, 120, 97, 74, 49, 24,
];

/// The sine of an instrument's own vibrato.
pub static SINE: LazyLock<[i8; 256]> = LazyLock::new(|| std::array::from_fn(|i| (-64.0 * (i as f64 / 256.0 * std::f64::consts::TAU).sin()).round() as i8));

/// Which note of an arpeggio is heard, by the ticks that are left. It had room for 16 of them: from there on, it
/// read what lay behind, first the table above and then other things.
pub const ARPEGGIO: [u8; 256] = [
    0, 1, 2, 0, 1, 2, 0, 1, 2, 0, 1, 2, 0, 1, 2, 0, 0, 24, 49, 74, 97, 120, 141, 161, 180, 197, 212, 224, 235, 244, 250,
    253, 255, 253, 250, 244, 235, 224, 212, 197, 180, 161, 141, 120, 97, 74, 49, 24, 1, 0, 0, 0, 0, 0, 0, 0, 1, 3, 0, 2,
    0, 4, 0, 0, 0, 5, 6, 0, 0, 7, 0, 1, 0, 2, 0, 3, 4, 5, 0, 0, 11, 0, 10, 2, 1, 3, 4, 7, 0, 5, 6, 0, 0, 0, 0, 0, 3, 0,
    0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 121, 2, 0, 0, 143, 1, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    255, 255, 255, 255, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 70,
    79, 82, 77, 73, 76, 66, 77, 66, 77,
];

/// The notes that a module for the Amiga can hold.
pub const PERIODS: [u16; 96] = [
    6848, 6464, 6096, 5760, 5424, 5120, 4832, 4560, 4304, 4064, 3840, 3624, 3424, 3232, 3048, 2880, 2712, 2560, 2416,
    2280, 2152, 2032, 1920, 1812, 1712, 1616, 1524, 1440, 1356, 1280, 1208, 1140, 1076, 1016, 960, 906, 856, 808, 762,
    720, 678, 640, 604, 570, 538, 508, 480, 453, 428, 404, 381, 360, 339, 320, 302, 285, 269, 254, 240, 226, 214, 202,
    190, 180, 170, 160, 151, 143, 135, 127, 120, 113, 107, 101, 95, 90, 85, 80, 75, 71, 67, 63, 60, 56, 53, 50, 47, 45,
    42, 40, 37, 35, 33, 31, 30, 28,
];
