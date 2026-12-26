//! The Future Composer players, one tick at a time. Names of places in the Amiga's code are left out, but
//! the order of everything is theirs.
use super::load::{Entry, POSITION, Segment, Song};
use super::tables::PERIODS;
use crate::engine::Place;

/// Paula clocks from one tick to the next: 50 a second.
pub const TICK: u64 = 70_938;

/// What happens to a voice at the start of a tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dma {
    Keep,
    /// The voice falls silent, or rather stays where it is.
    Stop,
    Start(Segment),
}

/// A sound chosen in this tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sound {
    pub first: Segment,
    /// What it goes on with.
    pub looped: Option<Segment>,
    /// From its beginning, not just new contents for what is playing.
    pub start: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct Voice {
    pub period: u16,
    /// 0..=64
    pub volume: u8,
    /// The same without the steps of its list, 0.0..=1.0.
    pub fine_volume: f32,
    /// Whether it is switched on at all.
    pub on: bool,
    pub dma: Dma,
    /// What the sound chip is told to go on with, before voices start and after.
    pub queued: Option<Segment>,
    pub then: Option<Segment>,
    pub sound: Option<Sound>,
    /// Ticks the previous waveform lasted.
    pub wave_ticks: u8,
    /// Which of the lists that are an instrument here it follows, by any number but nought.
    pub instrument: u32,
}

#[derive(Clone, Copy)]
struct Channel {
    /// Where this voice reads its positions, and the offset of the next one.
    place: i64,
    next: i64,
    /// The pattern and how far into it.
    pattern: i64,
    row: i64,
    note: u8,
    transpose: u8,
    sound_transpose: u8,

    volume: u8,
    volumes: i64,
    volume_at: i16,
    volume_wait: u8,
    volume_speed: u8,
    volume_hold: u8,
    volume_slide: u8,
    volume_slide_time: u8,
    volume_slide_turn: bool,

    pitches: i64,
    pitch_at: i16,
    pitch: u8,
    pitch_hold: u8,

    vibrato_speed: u8,
    vibrato_depth: u8,
    vibrato: u8,
    vibrato_wait: u8,
    vibrato_flags: u8,

    portamento: u8,
    portamento_turn: bool,
    bend: u8,
    bend_time: u8,
    bend_turn: bool,
    bent: u16,

    /// What the sound chip was last told.
    told: (i64, u16),
    on: bool,
    entry: Entry,
    /// Ticks until the loop is set, and one more.
    loop_wait: u8,

    /// For the smooth volume: where it comes from, how long the step takes and how far it is.
    from: f32,
    step: u8,
    age: u8,
    wave_age: u8,
    ends: u32,
}

pub struct Replayer<'a> {
    song: &'a Song,
    channels: [Channel; 4],
    wait: u8,
    speed: u8,
    /// Counts patterns that begin; a speed is read for every fourth.
    begun: u8,
    /// Times the song has reached its end.
    pub loops: u32,
}

/// Lists that send each other round in circles would hang the Amiga. We go on after so many.
const PATIENCE: usize = 100;

impl<'a> Replayer<'a> {
    pub fn new(song: &'a Song) -> Self {
        let speed = match song.byte(song.sequence + 12) {
            0 => 3,
            s => s,
        };
        let channels = std::array::from_fn(|c| {
            let place = song.sequence + 3 * c as i64;
            Channel {
                place,
                next: POSITION,
                pattern: song.patterns + 64 * i64::from(song.byte(place)),
                row: 0,
                note: 0,
                transpose: song.byte(place + 1),
                sound_transpose: song.byte(place + 2),
                volume: 0,
                volumes: 0,
                volume_at: 0,
                volume_wait: 1,
                volume_speed: 1,
                volume_hold: 0,
                volume_slide: 0,
                volume_slide_time: 0,
                volume_slide_turn: false,
                pitches: 0,
                pitch_at: 0,
                pitch: 0,
                pitch_hold: 0,
                vibrato_speed: 0,
                vibrato_depth: 0,
                vibrato: 0,
                vibrato_wait: 0,
                vibrato_flags: 0,
                portamento: 0,
                portamento_turn: false,
                bend: 0,
                bend_time: 0,
                bend_turn: false,
                bent: 0,
                told: (song.end as i64, 0x100),
                on: false,
                entry: Entry { start: song.end as i64, words: 1, loop_start: 0, loop_words: 1 },
                loop_wait: 0,
                from: 0.0,
                step: 1,
                age: 0,
                wave_age: 0,
                ends: 0,
            }
        });
        Self { song, channels, wait: speed, speed, begun: 0, loops: 0 }
    }

    /// Where the first voice is.
    pub fn place(&self) -> Place {
        let c = &self.channels[0];
        Place { position: ((c.next / POSITION - 1).max(0) as usize).min(self.song.positions - 1), row: (c.row / 2 - 1).max(0) as usize }
    }

    pub fn tick(&mut self) -> [Voice; 4] {
        let was_on = self.channels.map(|c| c.on);
        self.wait = self.wait.wrapping_sub(1);
        if self.wait == 0 {
            self.wait = self.speed;
            for c in 0..4 {
                self.row(c);
            }
            self.loops = self.channels.iter().map(|c| c.ends).min().unwrap_or(0);
        }
        std::array::from_fn(|c| self.play(c, was_on[c]))
    }

    /// Reads the next row of a voice.
    fn row(&mut self, c: usize) {
        const LAST: i64 = 64;
        let song = self.song;
        let ch = &mut self.channels[c];
        if ch.row == LAST || !song.old && song.byte(ch.pattern + ch.row) == 0x49 {
            ch.row = 0;
            if ch.next == song.positions as i64 * POSITION {
                ch.next = 0;
                ch.ends += 1;
            }
            let at = ch.place + ch.next;
            self.begun += 1;
            if self.begun == 5 {
                self.begun = 1;
                // Meant to be the end of the position, but when the voices are not together it is not.
                let speed = song.byte(at + 12);
                if speed != 0 {
                    (self.wait, self.speed) = (speed, speed);
                }
            }
            ch.pattern = song.patterns + 64 * i64::from(song.byte(at));
            ch.transpose = song.byte(at + 1);
            ch.sound_transpose = song.byte(at + 2);
            ch.next += POSITION;
        }
        let at = ch.pattern + ch.row;
        let (note, info) = (song.byte(at), song.byte(at + 1));
        ch.row += 2;
        if note != 0 {
            ch.bent = 0;
        }
        if note != 0 || info & 0xc0 != 0 {
            ch.portamento = if info & 0x80 != 0 { song.byte(at + 3) } else { 0 };
        }
        if note & 0x7f == 0 {
            return;
        }
        ch.note = note & 0x7f;
        ch.on = false;
        let list = song.volumes + 64 * i64::from((info & 0x3f).wrapping_add(ch.sound_transpose));
        let [speed, pitches, vibrato_speed, vibrato_depth, vibrato_wait] = [0, 1, 2, 3, 4].map(|k| song.byte(list + k));
        (ch.volumes, ch.volume_at, ch.volume_wait, ch.volume_speed, ch.volume_hold) = (list + 5, 0, speed, speed, 0);
        (ch.pitches, ch.pitch_at, ch.pitch_hold) = (song.pitches + 64 * i64::from(pitches), 0, 0);
        (ch.vibrato_speed, ch.vibrato_depth, ch.vibrato, ch.vibrato_wait, ch.vibrato_flags) = (vibrato_speed, vibrato_depth, vibrato_depth, vibrato_wait, 0x40);
    }

    fn play(&mut self, c: usize, was_on: bool) -> Voice {
        let song = self.song;
        let ch = &mut self.channels[c];
        ch.wave_age = ch.wave_age.saturating_add(1);
        let wave_ticks = ch.wave_age;
        let (mut start, mut sound) = (false, None);
        let told = ch.told;
        ch.pitches(song, &mut start, &mut sound);
        ch.volumes(song);
        let period = ch.period(song);
        if start {
            ch.on = true;
        }
        let queued = ch.told;
        if ch.loop_wait != 0 {
            ch.loop_wait -= 1;
            if ch.loop_wait == 1 {
                ch.loop_wait = 0;
                // Sounds in 1.4 can begin their loop before themselves.
                let from = if song.old { i64::from(ch.entry.loop_start) } else { i64::from(ch.entry.loop_start as i16) };
                ch.told = (ch.entry.start + from, ch.entry.loop_words);
            }
        }
        if sound.is_some() {
            ch.wave_age = 0;
        }
        let segment = |(at, words)| song.segment(at, words);
        let volume = (ch.volume & 0x7f).min(64);
        Voice {
            period,
            volume,
            fine_volume: ch.smooth(volume, sound.is_some_and(|s| s.start)),
            on: ch.on,
            dma: if start { Dma::Start(segment(queued)) } else if was_on && !ch.on { Dma::Stop } else { Dma::Keep },
            queued: (queued != told).then(|| segment(queued)),
            then: (ch.told != queued).then(|| segment(ch.told)),
            sound,
            wave_ticks,
            instrument: ch.volumes as u32 + 1,
        }
    }
}

impl Channel {
    /// Chooses a sound; the chip is told at once, and of the loop a tick later.
    fn choose(&mut self, song: &Song, entry: Entry, start: bool) -> Sound {
        self.entry = entry;
        self.told = (entry.start, entry.words);
        self.loop_wait = 3;
        let from = if song.old { i64::from(entry.loop_start) } else { i64::from(entry.loop_start as i16) };
        // A loop of a single word is there to end the sound.
        let looped = (entry.loop_words != 1).then(|| song.segment(entry.start + from, entry.loop_words));
        Sound { first: song.segment(entry.start, entry.words), looped, start }
    }

    fn begin_volumes(&mut self) {
        (self.volume_at, self.volume_wait) = (0, 1);
    }

    /// The list of pitches, which also chooses sounds.
    fn pitches(&mut self, song: &Song, start: &mut bool, sound: &mut Option<Sound>) {
        let entry = |n: u8| song.entries.get(usize::from(n)).copied().unwrap_or(Entry { start: song.end as i64, words: 1, loop_start: 0, loop_words: 1 });
        for _ in 0..PATIENCE {
            if self.pitch_hold != 0 {
                self.pitch_hold -= 1;
                return;
            }
            let at = |ch: &Self, k: i64| song.byte(ch.pitches + i64::from(ch.pitch_at) + k);
            if at(self, 0) == 0xe1 {
                return;
            }
            if at(self, 0) == 0xe0 {
                self.pitch_at = i16::from(at(self, 1) & 0x3f);
            }
            let (command, a, b) = (at(self, 0), at(self, 1), at(self, 2));
            match (command, song.old) {
                (0xe2, _) => {
                    *sound = Some(self.choose(song, entry(a), true));
                    *start = true;
                    self.begin_volumes();
                    self.pitch_at = self.pitch_at.wrapping_add(2);
                }
                (0xe4, _) => {
                    *sound = Some(self.choose(song, entry(a), sound.is_some_and(|s| s.start)));
                    self.pitch_at = self.pitch_at.wrapping_add(2);
                }
                (0xe9, false) => {
                    *start = true;
                    let pack = entry(a).start;
                    if song.long(pack) == u32::from_be_bytes(*b"SSMP") {
                        let head = pack + 4 + 16 * i64::from(b);
                        let from = pack + 4 + 320 + i64::from(song.long(head));
                        let [words, loop_start, loop_words] = [4, 6, 8].map(|k| song.word(head + k));
                        *sound = Some(self.choose(song, Entry { start: from, words, loop_start, loop_words }, true));
                        self.begin_volumes();
                    }
                    self.pitch_at = self.pitch_at.wrapping_add(3);
                }
                (0xe7, _) => {
                    (self.pitches, self.pitch_at) = (song.pitches + 64 * i64::from(a), 0);
                    continue;
                }
                (0xea, false) => {
                    (self.bend, self.bend_time) = (a, b);
                    self.pitch_at = self.pitch_at.wrapping_add(3);
                }
                (0xe8, _) => {
                    self.pitch_hold = a;
                    self.pitch_at = self.pitch_at.wrapping_add(2);
                    continue;
                }
                (0xe3, _) => {
                    (self.vibrato_speed, self.vibrato_depth) = (a, b);
                    self.pitch_at = self.pitch_at.wrapping_add(3);
                }
                _ => {}
            }
            // Whatever comes after a command is a pitch.
            self.pitch = at(self, 0);
            self.pitch_at = self.pitch_at.wrapping_add(1);
            return;
        }
    }

    fn volumes(&mut self, song: &Song) {
        for _ in 0..PATIENCE {
            if self.volume_hold != 0 {
                self.volume_hold -= 1;
                return;
            }
            if !song.old && self.volume_slide_time != 0 {
                return self.slide_volume();
            }
            self.volume_wait = self.volume_wait.wrapping_sub(1);
            if self.volume_wait != 0 {
                return;
            }
            self.volume_wait = self.volume_speed;
            for _ in 0..PATIENCE {
                let at = |k: i64| song.byte(self.volumes + i64::from(self.volume_at) + k);
                match (at(0), song.old) {
                    (0xe1, _) => return,
                    (0xea, false) => {
                        (self.volume_slide, self.volume_slide_time) = (at(1), at(2));
                        self.volume_at = self.volume_at.wrapping_add(3);
                        return self.slide_volume();
                    }
                    (0xe8, old) => {
                        self.volume_hold = at(1);
                        self.volume_at = self.volume_at.wrapping_add(2);
                        if old {
                            break;
                        }
                        return;
                    }
                    // Counted from the start of the list, which has five bytes before the volumes.
                    (0xe0, _) => self.volume_at = i16::from((at(1) & 0x3f).wrapping_sub(5)),
                    (v, _) => {
                        self.set_volume(v, self.volume_speed);
                        self.volume_at = self.volume_at.wrapping_add(1);
                        return;
                    }
                }
            }
        }
    }

    /// Every other tick.
    fn slide_volume(&mut self) {
        self.volume_slide_turn = !self.volume_slide_turn;
        if self.volume_slide_turn {
            self.volume_slide_time = self.volume_slide_time.wrapping_sub(1);
            let v = self.volume.wrapping_add(self.volume_slide);
            if v < 128 {
                self.set_volume(v, 2);
            } else {
                self.volume_slide_time = 0;
                self.set_volume(0, 2);
            }
        }
    }

    fn set_volume(&mut self, v: u8, ticks: u8) {
        let now = |v: u8| f32::from((v & 0x7f).min(64)) / 64.0;
        self.from = self.from + (now(self.volume) - self.from) * self.along();
        self.volume = v;
        // Falling volumes are steps of a slope. Rising ones are a note that begins, and must not be late.
        let fall = self.from - now(v);
        self.step = if (0.0..=0.25).contains(&fall) { ticks.max(1) } else { 1 };
        self.age = 0;
    }

    fn along(&self) -> f32 {
        (f32::from(self.age) / f32::from(self.step)).min(1.0)
    }

    fn smooth(&mut self, volume: u8, start: bool) -> f32 {
        if start {
            self.step = 1;
        }
        self.age = self.age.saturating_add(1);
        self.from + (f32::from(volume) / 64.0 - self.from) * self.along()
    }

    fn period(&mut self, song: &Song) -> u16 {
        let old = song.old;
        let note = if self.pitch & 0x80 != 0 { self.pitch } else { self.pitch.wrapping_add(self.note).wrapping_add(self.transpose) } & 0x7f;
        let mut period = match usize::from(note) {
            n @ 84.. if old => song.beyond_periods(n - 84),
            n => PERIODS[n],
        };
        if self.vibrato_wait != 0 {
            self.vibrato_wait -= 1;
        } else {
            const RISING: u8 = 0x20;
            let whole = self.vibrato_depth.wrapping_mul(2);
            if self.vibrato_flags & RISING == 0 {
                let (v, under) = self.vibrato.overflowing_sub(self.vibrato_speed);
                self.vibrato = if under { 0 } else { v };
                if under {
                    self.vibrato_flags |= RISING;
                }
            } else {
                self.vibrato = self.vibrato.wrapping_add(self.vibrato_speed);
                if self.vibrato >= whole {
                    self.vibrato_flags &= !RISING;
                    self.vibrato = whole;
                }
            }
            let mut by = i32::from(self.vibrato) - i32::from(whole >> 1);
            // Wider for low notes, twice for every octave below the top one.
            let mut octave = u32::from(note) * 2 + 0xa0;
            while octave < 0x100 {
                by <<= 1;
                octave += 0x18;
            }
            period = period.wrapping_add(by as u16);
        }
        self.vibrato_flags ^= 1;

        // In 1.4 slides move every other tick.
        self.portamento_turn = !self.portamento_turn || old;
        if self.portamento_turn && self.portamento != 0 {
            let by = u16::from(self.portamento & 0x1f);
            self.bent = if self.portamento > 0x1f { self.bent.wrapping_add(by) } else { self.bent.wrapping_sub(by) };
        }
        if !old {
            self.bend_turn = !self.bend_turn;
            if self.bend_turn && self.bend_time != 0 {
                self.bend_time -= 1;
                self.bent = self.bent.wrapping_sub(i16::from(self.bend as i8) as u16);
            }
        }
        period.wrapping_add(self.bent).clamp(113, if old { 1712 } else { 3424 })
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn waves_of_1_3_follow_its_samples() {
        assert_eq!(super::super::load::SAMPLES + super::super::tables::WAVE_WORDS.len(), 57);
        assert_eq!(super::super::tables::WAVE_WORDS.iter().map(|&w| 2 * usize::from(w)).sum::<usize>(), super::super::tables::WAVES.len());
    }
}
