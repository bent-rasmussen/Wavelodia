//! Numbers from digdata.c, dig_gus.c, mixer/gus_gf1.c and mixer/sbpro.c in st3play.

/// The rate that a note is thought to be made for: C in the middle.
pub const C2: u32 = 8363;

/// Periods of the twelve notes in the lowest octave. Behind them lies what other tables had there.
pub const PERIODS: [u16; 16] = [27392, 25856, 24384, 23040, 21696, 20480, 19328, 18240, 17216, 16256, 15360, 14512, 13696, 0x0100, 0x0802, 0x0a09];
/// By how many octaves to go up, and again what lay behind.
pub const OCTAVES: [u8; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 0, 5, 11, 17, 27, 32, 42, 47];
pub const FINE: [u16; 16] = [8363, 8413, 8463, 8529, 8581, 8651, 8723, 8757, 7895, 7941, 7985, 8046, 8107, 8169, 8232, 8280];

/// What a note that comes again adds to its volume, or makes of it in sixteenths.
pub const AGAIN: [i8; 16] = [0, -1, -2, -4, -8, -16, 0, 0, 0, 1, 2, 4, 8, 16, 0, 0];
pub const TIMES: [i8; 16] = [0, 0, 0, 0, 0, 0, 10, 8, 0, 0, 0, 0, 0, 0, 24, 32];

const QUARTER: [i16; 17] = [0x00, 0x18, 0x31, 0x4a, 0x61, 0x78, 0x8d, 0xa1, 0xb4, 0xc5, 0xd4, 0xe0, 0xeb, 0xf4, 0xfa, 0xfd, 0xff];

/// The shape that vibrato and tremolo follow: sine, ramp, square; `at` is 0 to 63.
pub fn wave(kind: u8, at: usize) -> i16 {
    match kind {
        1 if at == 0 => 0,
        1 => at as i16 * 8 - 256,
        2 => if at < 32 { 255 } else { 0 },
        _ => {
            let up = QUARTER[if at & 31 > 16 { 32 - (at & 31) } else { at & 31 }];
            if at < 32 { up } else { -up }
        }
    }
}

/// Volume on a Sound Blaster, 0 to 63.
pub const LOUD: [u8; 65] = [
    0, 4, 8, 12, 16, 20, 24, 28, 32, 36, 40, 44, 48, 52, 56, 60, 64, 68, 72, 76, 80, 85, 89, 93, 97, 101, 105, 109, 113, 117, 121, 125, 129, 133, 137, 141, 145, 149,
    153, 157, 161, 165, 170, 174, 178, 182, 186, 190, 194, 198, 202, 206, 210, 214, 218, 222, 226, 230, 234, 238, 242, 246, 250, 255, 255,
];

/// Volume on an Ultrasound, which counts in octaves. The last one is even softer than nothing.
pub const LOG: [u16; 65] = [
    4096, 36848, 40944, 43008, 45040, 46080, 47104, 48128, 49136, 49664, 50176, 50688, 51200, 51712, 52224, 52736, 53232, 53504, 53760, 54016, 54272, 54528,
    54784, 55040, 55296, 55552, 55808, 56064, 56320, 56576, 56832, 57088, 57328, 57472, 57600, 57728, 57856, 57984, 58112, 58240, 58368, 58496, 58624, 58752,
    58880, 59008, 59136, 59264, 59392, 59520, 59648, 59776, 59904, 60032, 60160, 60288, 60416, 60544, 60672, 60800, 60928, 61056, 61184, 61312, 256,
];
pub const SOFTEST: u8 = 64;

/// How many 256ths of an octave a side is softer at each of the 16 places. The other side counts from the other end.
pub const PAN: [u16; 16] = [0, 13, 26, 41, 57, 75, 94, 116, 141, 169, 203, 244, 297, 372, 500, 4095];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waves_have_the_shapes_of_the_tables() {
        const SINE: [i16; 64] = [
            0x00, 0x18, 0x31, 0x4a, 0x61, 0x78, 0x8d, 0xa1, 0xb4, 0xc5, 0xd4, 0xe0, 0xeb, 0xf4, 0xfa, 0xfd, 0xff, 0xfd, 0xfa, 0xf4, 0xeb, 0xe0, 0xd4, 0xc5, 0xb4, 0xa1, 0x8d, 0x78, 0x61, 0x4a, 0x31, 0x18,
            0x00, -0x18, -0x31, -0x4a, -0x61, -0x78, -0x8d, -0xa1, -0xb4, -0xc5, -0xd4, -0xe0, -0xeb, -0xf4, -0xfa, -0xfd, -0xff, -0xfd, -0xfa, -0xf4, -0xeb, -0xe0, -0xd4, -0xc5, -0xb4, -0xa1, -0x8d, -0x78, -0x61, -0x4a, -0x31, -0x18,
        ];
        assert_eq!(std::array::from_fn(|i| wave(0, i)), SINE);
        assert_eq!([0, 1, 2, 31, 32, 33, 63].map(|i| wave(1, i)), [0, -248, -240, -8, 0, 8, 248]);
        assert_eq!([0, 31, 32, 63].map(|i| wave(2, i)), [255, 255, 0, 0]);
    }
}
