//! The original 8-bit waveforms, generated bit for bit as AHX does it.

pub const NOISE_LEN: usize = 0x280 * 3;
const BANK: usize = 252 + 252 + 128 * 32 + NOISE_LEN;
/// Filter positions run 1..=63; 32 is unfiltered, below is low-pass, above high-pass.
const BANKS: usize = 63;
/// Paula plays each voice from a loop of this many bytes.
pub const VOICE_LEN: usize = 0x280;

pub struct Waves(Vec<i8>);

fn clip(x: i32) -> i32 {
    match (x >> 16) as i16 {
        i if i > 127 => 127 << 16,
        i if i < -128 => -128 << 16,
        _ => x,
    }
}

fn triangle(len: usize) -> Vec<i8> {
    let q = len / 4;
    let delta = (128 / q) as i32;
    let mut v: Vec<i8> = (0..q).map(|i| (i as i32 * delta) as i8).collect();
    v.push(127);
    v.extend((1..q).map(|i| (128 - i as i32 * delta) as i8));
    let second: Vec<i8> = v.iter().map(|&s| if s == 127 { -128 } else { -s }).collect();
    v.extend(second);
    v
}

fn sawtooth(len: usize) -> impl Iterator<Item = i8> {
    let delta = (256 / (len as i32 - 1)) as i8;
    (0..len).scan(-128i8, move |d, _| {
        let out = *d;
        *d = d.wrapping_add(delta);
        Some(out)
    })
}

pub fn noise() -> Vec<i8> {
    let mut seed = 0x4159_5321u32;
    (0..NOISE_LEN)
        .map(|_| {
            let out = match (seed & 0x100 != 0, seed & 0x8000 != 0) {
                (false, _) => seed as u8 as i8,
                (true, true) => -128,
                (true, false) => 127,
            };
            seed = seed.rotate_right(5) ^ 0b1001_1010;
            let low = seed as u16;
            seed = seed.rotate_left(2);
            seed ^= u32::from(low.wrapping_add(seed as u16));
            seed = seed.rotate_right(3);
            out
        })
        .collect()
}

impl Waves {
    pub fn new() -> Self {
        let mut base = Vec::with_capacity(BANK);
        for i in 0..6 {
            base.extend(triangle(4 << i));
        }
        for i in 0..6 {
            base.extend(sawtooth(4 << i));
        }
        for duty in 1..=32 {
            base.extend((0..128).map(|i| if i < 128 - duty * 2 { -128i8 } else { 127 }));
        }
        base.extend(noise());
        let lengths = [4, 8, 16, 32, 64, 128].into_iter().cycle().take(12).chain([128; 32]).chain([NOISE_LEN]);

        let mut all = vec![0i8; BANK * BANKS];
        all[31 * BANK..32 * BANK].copy_from_slice(&base);
        let mut coefficient = 25i32;
        for bank in 0..31 {
            let mut at = 0;
            for len in lengths.clone() {
                let src = &base[at..at + len];
                let (mut band, mut low) = (0i32, 0i32);
                for pass in 0..4 {
                    if pass == 3 {
                        band &= !0xff;
                        low &= !0xff;
                    }
                    for (k, &s) in src.iter().enumerate() {
                        let high = clip((i32::from(s) << 16) - band - low);
                        band = clip(band + (high >> 8) * coefficient);
                        low = clip(low + (band >> 8) * coefficient);
                        if pass == 3 {
                            all[bank * BANK + at + k] = (low >> 16) as i8;
                            all[(32 + bank) * BANK + at + k] = (high >> 16) as i8;
                        }
                    }
                }
                at += len;
            }
            coefficient += 9;
        }
        Self(all)
    }

    /// Fills a voice's loop buffer the way AHX does.
    pub fn fill(&self, sel: &super::WaveSel, out: &mut [i8; VOICE_LEN]) {
        use super::Shape::*;
        let bank = &self.0[(usize::from(sel.filter) - 1) * BANK..];
        let wl = usize::from(sel.wavelength);
        let len = 4usize << wl;
        match sel.shape {
            Triangle | Sawtooth => {
                let at = len - 4 + if sel.shape == Sawtooth { 252 } else { 0 };
                for (i, o) in out.iter_mut().enumerate() {
                    *o = bank[at + i % len];
                }
            }
            Square => {
                let at = 504 + usize::from(sel.duty) * 128;
                for (i, o) in out.iter_mut().enumerate() {
                    *o = bank[at + (i % len) * (32 >> wl)];
                }
            }
            Noise => out.copy_from_slice(&bank[504 + 4096 + sel.noise_at..][..VOICE_LEN]),
        }
    }
}

impl Default for Waves {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_waves_match_ahx() {
        assert_eq!(triangle(4), [0, 127, 0, -128]);
        assert_eq!(triangle(8), [0, 64, 127, 64, 0, -64, -128, -64]);
        assert_eq!(sawtooth(4).collect::<Vec<_>>(), [-128, -43, 42, 127]);
        assert_eq!(noise()[0], 127); // seed 0x..5321: bit 8 set, bit 15 clear
    }
}
