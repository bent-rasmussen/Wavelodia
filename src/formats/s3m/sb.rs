//! How Scream Tracker 3 mixes for a Sound Blaster, number for number: no lines between the points, and 8 bits in the
//! end. After mixer/sbpro.c in st3play.
use super::load::{FM, NO_LOOP, Song, is_sample};
use super::slot::{Out, Slot};
use super::tables::LOUD;

/// The card counted down from a million, and that is how far it could count.
const STEREO: f64 = 1e6 / 46.0;
const MONO: f64 = 1e6 / 23.0;
/// What the program thought these two rates were.
const STEREO_THOUGHT: u32 = 22_000;
const MONO_THOUGHT: u32 = 43_478;
const MIDDLE: u16 = 1024;

pub struct SoundBlaster {
    stereo: bool,
    /// From a sum to what the card gets.
    squeeze: Vec<i8>,
}

pub fn rate(stereo: bool) -> f64 {
    if stereo { STEREO } else { MONO }
}

pub fn thought(stereo: bool) -> u32 {
    if stereo { STEREO_THOUGHT } else { MONO_THOUGHT }
}

/// How much louder the sum of all voices is made. In stereo there are half as many to a side.
fn loudness(song: &Song) -> u16 {
    match u16::from(song.loudness) {
        // Next to nothing gets below it, and becomes the most there is.
        v if song.stereo => (v * 11 >> 3).wrapping_sub(2).clamp(16, 127),
        0 => 48,
        v => v.max(16),
    }
}

/// A voice at full volume.
pub fn level(song: &Song) -> f32 {
    f32::from(loudness(song)) / 128.0
}

/// How much of a channel goes left and right. The first eight are on the left.
pub fn sides(stereo: bool, channel: usize, mix: u8) -> [bool; 2] {
    let left = channel < 8;
    match mix {
        _ if !stereo => [true; 2],
        0 | 2 => [left, !left],
        1 | 3 => [!left, left],
        _ => [true; 2],
    }
}

impl Slot {
    fn sounds(&self) -> bool {
        self.speed != 0 && self.sample.is_some() && self.at < self.end
    }

    fn step(&mut self) {
        self.part = self.part.wrapping_add(self.speed);
        self.at = self.at.wrapping_add(self.part >> 16);
        self.part &= 0xffff;
        if self.at >= self.end {
            if self.back == NO_LOOP {
                self.speed = 0;
            } else {
                // Safe, because short loops have been laid out several times. One that is too short after all falls silent.
                self.at = self.at.wrapping_sub(self.end - self.back);
            }
        }
    }

    /// As many steps, without looking at what is there.
    fn pass(&mut self, mut frames: u64) {
        while frames > 0 && self.sounds() {
            let left = (u64::from(self.end - self.at) << 16) - u64::from(self.part);
            let n = (left.div_ceil(self.speed.into()) - 1).min(frames - 1);
            let to = (u64::from(self.at) << 16 | u64::from(self.part)) + n * u64::from(self.speed);
            (self.at, self.part) = ((to >> 16) as u32, (to & 0xffff) as u32);
            self.step();
            frames -= n + 1;
        }
    }
}

impl SoundBlaster {
    pub fn new(song: &Song) -> Self {
        let c = 2048 * 16 / u32::from(loudness(song));
        let a = (2048 - c) / 2;
        let (step, mut at) = ((65_536 / c) as u16, 0u16);
        let squeeze = (0..2048).map(|i| {
            if i < a {
                return i8::MIN;
            }
            if i >= a + c {
                return i8::MAX;
            }
            let v = (at >> 8) as u8 ^ 0x80;
            at = at.wrapping_add(step);
            v as i8
        }).collect();
        Self { stereo: song.stereo, squeeze }
    }

    pub fn mix(&self, slots: &mut [Slot], song: &Song, frames: usize, out: &mut Out) {
        let mut sums = vec![[MIDDLE; 2]; frames];
        for (c, slot) in slots[..FM].iter_mut().enumerate() {
            let Some(n) = slot.sample else { continue };
            let (data, loud, sides) = (&song.instruments[n].laid, i16::from(LOUD[usize::from(slot.volume.min(64))]), sides(self.stereo, c, slot.mix));
            let alone = song.hosts[c].map(|h| &mut out.alone[h]);
            let on = song.hosts[c].is_none_or(|h| out.heard.has(h));
            let sides = if on { sides } else { sides.map(|_| Default::default()) };
            let mut ignored = Vec::new();
            let alone = alone.unwrap_or(&mut ignored);
            for (i, sum) in sums.iter_mut().enumerate() {
                if !slot.sounds() {
                    break;
                }
                let v = i16::from(data.get(slot.at as usize).copied().unwrap_or(0)) * loud >> 8;
                for (s, on) in sum.iter_mut().zip(sides) {
                    *s = s.wrapping_add_signed(v * i16::from(on));
                }
                if let Some(a) = alone.get_mut(i) {
                    *a = f32::from(v) / 128.0;
                }
                slot.step();
            }
        }
        // More channels than Scream Tracker had room for on one side come around at the other end.
        out.mixed.extend(sums.iter().map(|s| s.map(|v| i16::from(self.squeeze[usize::from(v & 2047)]) << 8)));
    }

    pub fn pass(&self, slots: &mut [Slot], frames: usize) {
        slots.iter_mut().enumerate().filter(|(c, _)| is_sample(*c)).for_each(|(_, s)| s.pass(frames as u64));
    }
}

/// Whether anything of it can be heard now.
pub fn heard(slot: &Slot) -> bool {
    slot.sounds()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn to_pass_is_to_take_every_step() {
        for (at, end, back, speed) in [(0, 500, 20, 70_000), (3, 40, 38, 65_536 * 3), (7, 900, NO_LOOP, 12_345), (0, 602, 600, 65_536 * 3 + 9), (499, 500, 0, 1), (10, 5, 0, 99), (0, 60_000, 100, 700_000)] {
            for frames in [1, 2, 37, 900, 1739] {
                let mut a = Slot { sample: Some(0), at, end, back, speed, part: 77, ..Slot::default() };
                let mut b = a.clone();
                a.pass(frames);
                for _ in 0..frames {
                    if b.sounds() {
                        b.step();
                    }
                }
                assert_eq!((a.at, a.part, a.speed), (b.at, b.part, b.speed), "{at} {end} {back} {speed} {frames}");
            }
        }
    }
}
