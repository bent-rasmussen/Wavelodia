//! How Scream Tracker 3 plays on a Gravis Ultrasound, number for number: the card has 16, 24 or 32 voices, draws lines
//! between the points, and slides its volumes. After dig_gus.c and mixer/gus_gf1.c in st3play.
use super::load::{NO_LOOP, Song};
use super::slot::{Out, Slot};
use super::tables::{LOG, PAN, SOFTEST};
use crate::formats::tracker::Ease;

/// What the program thought its rate was, whichever it was.
pub const THOUGHT: u32 = 38_587;
/// Steps between two points.
const PARTS: u32 = 512;
/// How fast volumes slide, in 2048ths of an octave.
const SLIDE: u16 = 15 << 3;
/// A voice in the middle at full volume, before it is shared between both sides.
pub const LEVEL: f32 = 0.492 * std::f32::consts::FRAC_1_SQRT_2;

pub fn rate(voices: usize) -> f64 {
    14.0 * 44_100.0 / voices as f64
}

/// How the card gets from one volume to the next, which counts in octaves.
pub fn ease(voices: usize) -> Ease {
    Ease::Double((f64::from(4096 / u32::from(SLIDE) / 2) / rate(voices)) as f32)
}

/// Where a channel without a place of its own is.
pub fn usual(channel: usize, stereo: bool) -> usize {
    match channel {
        ..16 if !stereo => 7,
        ..8 => 3,
        8..16 => 12,
        _ => 0,
    }
}

/// How much of a voice at one of the 16 places goes left and right. The middle of a song without places was a little to
/// the left, and no better for it.
pub fn sides(stereo: bool, pan: f32) -> [f32; 2] {
    if stereo { [15.0 - pan, pan].map(|v| (v / 7.5).sqrt()) } else { [1.0; 2] }
}

#[derive(Debug, Clone)]
struct Voice {
    /// The channel that began it, which may have gone on to another voice since.
    channel: usize,
    sample: Option<usize>,
    at: u32,
    part: u32,
    speed: u32,
    begin: u32,
    end: u32,
    looped: bool,
    stopped: bool,
    pan: usize,
    volume: u16,
    goal: u16,
    down: bool,
    still: bool,
    /// 1 while it plays, below nothing while it fades out.
    used: i8,
    /// Is let go at the end of the update.
    trigger: bool,
    /// For the engine.
    start: bool,
}

/// What the engine gets to know about a voice.
pub struct Heard {
    pub channel: usize,
    pub sample: usize,
    pub at: f64,
    pub hz: f64,
    pub start: bool,
    /// It has been given up, and fades out.
    pub stop: bool,
}

pub struct Ultrasound {
    voices: Vec<Voice>,
    /// The voice tried last, and the one last taken by force.
    tried: usize,
    forced: usize,
    stereo: bool,
    /// How many the card has, which may be fewer than there are here.
    count: usize,
}

impl Voice {
    fn slide(&mut self, from: u8, to: u8) {
        let [from, to] = [from, to].map(|v| LOG[usize::from(v.min(SOFTEST))]);
        self.volume = from >> 1;
        // Only the upper half of the numbers fits.
        self.goal = to >> 8 << 7;
        (self.down, self.still) = (from >= to, false);
    }

    fn volumes(&self) -> [i32; 2] {
        let v = i32::from(self.volume >> 3);
        [PAN[self.pan], PAN[15 - self.pan]].map(|off| (v - i32::from(off)).max(0))
    }

    fn turn(&mut self) {
        // Without a sample it stands still, and does not even stop.
        if self.at < self.end || self.sample.is_none() {
            return;
        }
        if self.looped {
            self.at = self.begin + (self.at - self.end).checked_rem(self.end - self.begin).unwrap_or(0);
        } else {
            self.stopped = true;
        }
    }

    fn step(&mut self) {
        if self.sample.is_none() {
            return;
        }
        self.part += self.speed;
        self.at += self.part / PARTS;
        self.part %= PARTS;
    }

    fn ramp(&mut self, frames: u32) {
        if self.still {
            return;
        }
        let by = u32::from(SLIDE) * frames;
        let (now, goal) = (u32::from(self.volume), u32::from(self.goal));
        let there = if self.down { now <= goal + by } else { now + by >= goal };
        self.volume = if there { self.goal } else if self.down { (now - by) as u16 } else { (now + by) as u16 };
        self.still = there;
    }

    /// As many frames, without looking at what is there.
    fn pass(&mut self, mut frames: u64) {
        while frames > 0 && self.sample.is_some() {
            self.turn();
            if self.stopped {
                return;
            }
            if self.begin == self.end && self.at == self.end {
                // Behind its end already, it is put back there by every frame.
                let part = (u64::from(self.part) + (frames - 1) * u64::from(self.speed)) % u64::from(PARTS);
                self.part = part as u32;
                self.step();
                return;
            }
            let (left, speed) = (u64::from(self.end - self.at) * u64::from(PARTS) - u64::from(self.part), u64::from(self.speed));
            let n = if speed == 0 { frames } else { left.div_ceil(speed).min(frames) };
            let to = u64::from(self.at) * u64::from(PARTS) + u64::from(self.part) + n * speed;
            (self.at, self.part) = ((to / u64::from(PARTS)) as u32, (to % u64::from(PARTS)) as u32);
            frames -= n;
        }
    }
}

impl Ultrasound {
    /// With `spare` voices more than the card had, so that none has to be taken from another note.
    pub fn new(song: &Song, spare: usize) -> Self {
        let idle = Voice { channel: 0, sample: None, at: 0, part: 0, speed: 0, begin: 0, end: 0, looped: false, stopped: true, pan: 7, volume: 0, goal: 0, down: false, still: true, used: 0, trigger: false, start: false };
        Self { voices: vec![idle; song.voices + spare], tried: 0, forced: 0, stereo: song.stereo, count: song.voices }
    }

    fn speed(&self, speed: u32) -> u32 {
        // The lowest bit is not used by the card.
        u32::from(match self.count {
            16 => speed >> 6,
            24 => speed.wrapping_mul(2) / 85,
            _ => speed >> 5,
        } as u16 >> 1)
    }

    /// Makes room for a new note.
    fn free(&mut self) {
        let mut any = false;
        // One that has been taken from its channel may already have been given up by it, and be about to begin.
        for v in self.voices.iter_mut().filter(|v| v.used <= 0 && v.stopped && !v.trigger) {
            (v.used, any) = (0, true);
        }
        if any {
            return;
        }
        // The one that has faded for longest, and the last of them.
        match (0..self.voices.len()).filter(|&i| self.voices[i].used <= 0).max_by_key(|&i| self.voices[i].used) {
            Some(i) => self.voices[i].used = 0,
            None => {
                self.forced = (self.forced + 1) % self.voices.len();
                self.voices[self.forced].used = 0;
            }
        }
    }

    /// Before every tick, for all channels: also those that have nothing to play move on in search of a voice.
    pub fn update(&mut self, slots: &mut [Slot]) {
        for v in &mut self.voices {
            v.start = false;
        }
        for (c, slot) in slots.iter_mut().enumerate() {
            self.tell(c, slot);
        }
        for v in &mut self.voices {
            v.used += i8::from(v.used < 0);
            if std::mem::take(&mut v.trigger) {
                v.stopped = false;
            }
        }
    }

    fn tell(&mut self, channel: usize, slot: &mut Slot) {
        if let Some(i) = slot.voice {
            let speed = self.speed(slot.speed);
            let v = &mut self.voices[i];
            if slot.known == slot.at {
                if slot.speed != 0 {
                    slot.at = if v.sample == slot.sample && (v.at < 65_536 || v.end > 65_536) { v.at } else { 0 };
                    slot.known = slot.at;
                }
                v.speed = speed;
                if slot.known_volume != slot.volume {
                    v.slide(slot.known_volume, slot.volume);
                    slot.known_volume = slot.volume;
                }
                return;
            }
            if slot.known_volume != SOFTEST {
                v.slide(slot.known_volume, SOFTEST);
                slot.known_volume = SOFTEST;
            }
            v.used = -4;
        }
        slot.known = slot.at;
        loop {
            let n = self.voices.len();
            if let Some(i) = (1..=n).map(|k| (self.tried + k) % n).find(|&i| self.voices[i].used == 0) {
                self.tried = i;
                break;
            }
            self.free();
        }
        if slot.end == 0 {
            slot.voice = None;
            return;
        }
        slot.voice = Some(self.tried);
        // The program reckoned with 16 voices here, however many there were, and put it right in the next tick.
        let speed = if self.voices.len() > self.count { self.speed(slot.speed) } else { u32::from((slot.speed >> 6) as u16 >> 1) };
        let v = &mut self.voices[self.tried];
        let looped = slot.back != NO_LOOP;
        *v = Voice {
            channel,
            sample: slot.sample,
            at: slot.at,
            part: 0,
            speed,
            begin: if looped { slot.back } else { 0 },
            end: slot.end,
            looped,
            stopped: true,
            pan: match slot.pan {
                Some(pan) if self.stereo => pan.into(),
                _ => usual(channel, self.stereo),
            },
            used: 1,
            trigger: true,
            start: true,
            ..*v
        };
        v.slide(if slot.volume == 1 { 2 } else { 1 }, slot.volume);
        slot.known_volume = slot.volume;
    }

    pub fn mix(&mut self, song: &Song, frames: usize, out: &mut Out) {
        let mut sums = vec![[0i32; 2]; frames];
        for v in &mut self.voices {
            let data = v.sample.map_or(&[][..], |n| &song.instruments[n].laid);
            let point = |at: u32| i32::from(data.get(at as usize).copied().unwrap_or(0)) << 8;
            let on = song.hosts[v.channel].is_none_or(|h| out.heard.has(h));
            let mut ignored = Vec::new();
            let alone = song.hosts[v.channel].map_or(&mut ignored, |h| &mut out.alone[h]);
            for (i, sum) in sums.iter_mut().enumerate() {
                if !v.stopped {
                    v.turn();
                }
                if v.stopped {
                    v.ramp((frames - i) as u32);
                    break;
                }
                let (a, b) = (point(v.at), point(v.at + 1));
                let p = a + ((b - a) * v.part as i32 >> 9);
                let mut most = 0;
                for (s, volume) in sum.iter_mut().zip(v.volumes()) {
                    let one = p * (256 + (volume & 255)) >> (24 - (volume >> 8));
                    *s += if on { one } else { 0 };
                    most = if one.abs() > i32::abs(most) { one } else { most };
                }
                if let Some(a) = alone.get_mut(i) {
                    *a += most as f32 / 32_768.0;
                }
                v.step();
                v.ramp(1);
            }
        }
        out.mixed.extend(sums.iter().map(|s| s.map(|v| v.clamp(-0x8000, 0x7fff) as i16)));
    }

    pub fn pass(&mut self, frames: usize) {
        for v in &mut self.voices {
            if !v.stopped {
                v.pass(frames as u64);
            }
            v.ramp(frames as u32);
        }
    }

    pub fn heard(&self) -> impl Iterator<Item = Option<Heard>> {
        let rate = rate(self.count);
        self.voices.iter().map(move |v| {
            let sounds = !v.stopped && v.used != 0 && (v.used > 0 || !v.still);
            v.sample.filter(|_| sounds).map(|sample| Heard { channel: v.channel, sample, at: f64::from(v.at) + f64::from(v.part) / f64::from(PARTS), hz: f64::from(v.speed) / f64::from(PARTS) * rate, start: v.start, stop: v.used < 0 })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn to_pass_is_to_take_every_step() {
        let idle = Voice { channel: 0, sample: None, at: 0, part: 0, speed: 0, begin: 0, end: 0, looped: false, stopped: false, pan: 7, volume: 0, goal: 0, down: false, still: true, used: 0, trigger: false, start: false };
        for (at, begin, end, looped, speed) in [(0, 20, 500, true, 700), (3, 38, 40, true, 1700), (7, 0, 900, false, 100), (9, 9, 10, true, 32_767), (900, 900, 900, true, 700), (5, 600, 600, true, 100), (0, 0, 50, false, 0), (60, 0, 50, false, 3)] {
            for frames in [1, 2, 37, 900, 1739] {
                let mut a = Voice { sample: Some(0), at, begin, end, looped, speed, part: 77, ..idle.clone() };
                let mut b = a.clone();
                a.pass(frames);
                for _ in 0..frames {
                    if !b.stopped {
                        b.turn();
                    }
                    if !b.stopped {
                        b.step();
                    }
                }
                assert_eq!((a.at, a.part, a.stopped), (b.at, b.part, b.stopped), "{at} {begin} {end} {looped} {speed} {frames}");
            }
        }
        for (from, to) in [(1, 63), (63, 64), (40, 41), (0, 1), (64, 0)] {
            for frames in [1, 2, 30, 200, 900] {
                let mut a = idle.clone();
                a.slide(from, to);
                let mut b = a.clone();
                a.ramp(frames);
                (0..frames).for_each(|_| b.ramp(1));
                assert_eq!((a.volume, a.still), (b.volume, b.still), "{from} {to} {frames}");
            }
        }
    }
}
