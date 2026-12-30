//! One voice of the Amiga's sound chip, clock by clock, for replayers that wait for it or write to it more
//! than once in a tick.
//!
//! The chip has room for the word that sounds and the one after it. It asks for the next one when a word
//! begins, and gets it when the picture reaches the voice's own place in a line. After the last word of a
//! sound it looks at its registers again, and so it goes round and round.
use crate::engine::Place;

/// Clocks per line of the picture.
pub const LINE: u64 = 227;

/// A stretch of the memory with the sounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Segment {
    pub start: usize,
    pub len: usize,
}

/// A voice at the end of a tick.
#[derive(Debug, Clone, PartialEq)]
pub struct Voice {
    pub period: u16,
    /// So many quarters of a clock more. Only trackers on a PC had them.
    pub quarters: u8,
    /// Which row of the player's table of periods its sample is tuned by.
    pub tuned: u8,
    /// 0..=1
    pub volume: f32,
    /// A sound began in this tick.
    pub start: Option<Segment>,
    /// What the chip goes on with when it is through.
    pub next: Segment,
    pub on: bool,
    /// `next` as it is now, if the player keeps changing it.
    pub made: Option<Vec<i8>>,
}

/// What of a voice is worth comparing with the real players.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Register {
    Period,
    Volume,
}

/// A replayer that runs the sound chip itself.
pub trait Replay: Send {
    /// Plays a tick and returns its length in clocks; `None` once the song is over.
    fn tick(&mut self) -> Option<u64>;
    /// Each change on each voice in the last tick, in clocks from its beginning.
    fn levels(&mut self) -> Vec<Vec<(u64, f32)>>;
    fn voices(&mut self) -> Vec<Voice>;
    fn place(&self) -> Place;
    fn loops(&self) -> u32;
    /// Makes no sound, only keeps the place.
    fn mute(&mut self, on: bool);
    /// Whether the song has switched the Amiga's filter on or off.
    fn filter(&self) -> Option<bool> {
        None
    }
    /// Gets ready to be compared with the emulated Amiga: does as that one does where it differs from a real
    /// one, begins so many clocks into a line of the picture, and keeps a list of what it writes.
    fn compare(&mut self, first: u64);
    /// Clock, voice and value of every period and volume written since last time.
    fn log(&mut self) -> Vec<(u64, usize, Register, u16)>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Idle,
    /// Switched on; the first word that comes is thrown away.
    First,
    Second,
    Playing,
}

pub struct Chip {
    /// Where in a line this voice gets its words.
    slot: u64,
    location: i64,
    length: u16,
    period: u16,
    volume: u8,
    on: bool,
    state: State,
    at: i64,
    left: u32,
    /// The word that came last, the one that sounds, and whether its second half is next.
    came: [i8; 2],
    word: [i8; 2],
    second: bool,
    /// When the next sample begins, and when the next word comes.
    next: u64,
    coming: Option<u64>,
    /// The word that came last is the last of its sound.
    last: bool,
    /// What follows the word that came last has been looked up. The emulated Amiga does so later than a real one.
    pub late: bool,
    /// The chip has something to say: a sound begins, for the first time or again.
    asks: bool,
    /// How many more times it is to say so before `woken`.
    waits: Option<u16>,
    pub woken: bool,
    asked: u64,
    sample: i8,
    /// The sound that began last, unless somebody has taken it: where and how many words.
    pub struck: Option<(i64, u16)>,
    latched: u16,
    /// No chip, but a PC that does the same: it has the words when it needs them, and counts periods in quarters of a clock.
    free: bool,
    /// The quarters that are left over.
    rest: u64,
    /// Every change of what is heard, -1..=1, and when.
    pub steps: Vec<(u64, f32)>,
    /// Nobody wants to know them.
    pub mute: bool,
}

/// The chip looks at seven bits, and has nothing louder than 64.
pub fn loudness(volume: u8) -> u8 {
    (volume & 0x7f).min(64)
}

fn reach(length: u16) -> u32 {
    if length == 0 { 0x10000 } else { length.into() }
}

impl Chip {
    pub fn new(voice: usize) -> Self {
        Self {
            slot: 13 + 2 * voice as u64,
            location: 0,
            length: 1,
            // What the emulated Amiga has when it starts. Some sounds begin before they are given a pitch.
            period: 150,
            volume: 0,
            on: false,
            state: State::Idle,
            at: 0,
            left: 0,
            came: [0; 2],
            word: [0; 2],
            second: false,
            next: 0,
            coming: None,
            last: false,
            late: false,
            asked: 0,
            asks: false,
            waits: None,
            woken: false,
            sample: 0,
            struck: None,
            latched: 0,
            free: false,
            rest: 0,
            steps: Vec::new(),
            mute: false,
        }
    }

    fn slot(&self, after: u64) -> u64 {
        let line = after / LINE * LINE + self.slot;
        if line > after { line } else { line + LINE }
    }

    fn heard(&mut self, at: u64) {
        if !self.mute {
            let v = f32::from(self.sample) * f32::from(self.volume) / 8192.0;
            if self.steps.last().is_none_or(|s| s.1 != v) {
                self.steps.push((at, v));
            }
        }
    }

    fn ask(&mut self, now: u64) {
        (self.asks, self.asked) = (true, now);
        if let Some(n) = self.waits {
            self.asks = false;
            self.waits = n.checked_sub(1);
            self.woken |= n == 0;
        }
    }

    /// Everything up to this clock.
    pub fn run(&mut self, to: u64, memory: &[i8]) {
        while self.go(to, memory) {}
    }

    fn go(&mut self, to: u64, memory: &[i8]) -> bool {
        let sample = if self.state == State::Playing { self.next } else { u64::MAX };
        let word = self.coming.filter(|_| self.on).unwrap_or(u64::MAX);
        let more = sample.min(word) < to;
        if more {
            if word <= sample { self.word(word, memory) } else { self.sample(sample) }
        }
        more
    }

    /// Everything until somebody is woken, and when that was.
    pub fn sleep(&mut self, limit: u64, memory: &[i8]) -> Option<u64> {
        while !self.woken {
            if !self.go(limit, memory) {
                return None;
            }
        }
        self.woken = false;
        Some(self.asked)
    }

    fn word(&mut self, now: u64, memory: &[i8]) {
        self.coming = None;
        match self.state {
            State::Idle => return,
            State::First => {
                self.at = self.location;
                self.struck = Some((self.location, self.latched));
                self.state = State::Second;
                self.coming = Some(self.slot(now));
                return self.ask(now);
            }
            State::Second | State::Playing => {}
        }
        if self.left == 0 {
            (self.at, self.left) = (self.location, reach(self.length));
        }
        self.came = [0, 1].map(|k| usize::try_from((self.at & !1) + k).ok().and_then(|at| memory.get(at)).copied().unwrap_or(0));
        self.at += 2;
        self.left -= 1;
        if self.state == State::Second {
            self.state = State::Playing;
            (self.next, self.second) = (now, false);
        } else {
            self.last |= self.left == 0;
        }
        if self.left == 0 && !self.late {
            (self.at, self.left) = (self.location, reach(self.length));
        }
    }

    fn sample(&mut self, now: u64) {
        if !self.second {
            if !self.on {
                // It goes on with the same word until somebody has heard it ask.
                if self.asks {
                    self.state = State::Idle;
                    return;
                }
                self.ask(now);
            }
            self.word = self.came;
            if self.on {
                // High notes want more words than there are lines of the picture.
                let hasty = self.free && u64::from(self.period) < 4 * LINE / 2;
                self.coming = Some(if hasty { now + 1 } else { self.slot(now) });
                if std::mem::take(&mut self.last) {
                    self.ask(now);
                }
            }
        }
        self.sample = self.word[usize::from(self.second)];
        self.second = !self.second;
        let mut wait = if self.period == 0 { 0x10000 } else { self.period.into() };
        if self.free {
            self.rest += wait;
            (wait, self.rest) = (self.rest / 4, self.rest % 4);
        }
        self.next = now + wait;
        self.heard(now);
    }

    /// Every change between these two clocks, counted from the first.
    pub fn levels(&mut self, begun: u64, due: u64) -> Vec<(u64, f32)> {
        let n = self.steps.partition_point(|s| s.0 < due);
        self.steps.drain(..n).map(|(at, v)| (at.saturating_sub(begun), v)).collect()
    }

    /// Whether anything but one held sample comes out of it.
    pub fn sounds(&self) -> bool {
        self.state != State::Idle
    }

    pub fn set_location(&mut self, at: i64) {
        self.location = at;
    }

    pub fn set_length(&mut self, words: u16) {
        self.length = words;
    }

    /// Taken up when the next sample begins.
    pub fn set_period(&mut self, period: u16) {
        self.period = period;
    }

    pub fn set_volume(&mut self, now: u64, volume: u8) {
        self.volume = loudness(volume);
        self.heard(now);
    }

    pub fn switch_on(&mut self, now: u64) {
        self.on = true;
        if self.state == State::Idle {
            (self.at, self.left, self.latched) = (self.location, reach(self.length), self.length);
            self.state = State::First;
            self.coming = Some(self.slot(now));
            if std::mem::take(&mut self.last) {
                self.ask(now);
            }
        } else if self.coming.is_some_and(|c| c < now) {
            // It asked for a word before it was switched off, and gets it now.
            self.coming = Some(self.slot(now));
        }
    }

    pub fn switch_off(&mut self) {
        self.on = false;
        if matches!(self.state, State::First | State::Second) {
            self.state = State::Idle;
        }
    }

    /// Nobody listens for a while, and what it has said so far is forgotten.
    pub fn hush(&mut self) {
        (self.waits, self.asks, self.woken) = (None, false, false);
    }

    /// Sets `woken` once it has asked `more` times and once more. It may have asked already.
    pub fn listen(&mut self, more: u16) {
        self.waits = Some(more);
        if self.asks {
            self.ask(self.asked);
        }
    }

    pub fn deaf(&mut self) {
        (self.waits, self.woken) = (None, false);
    }
}

/// Four voices and the memory they play from, as a player finds them.
pub struct Board {
    /// Where the processor is.
    pub now: u64,
    pub memory: Vec<i8>,
    pub chips: [Chip; 4],
    regs: [(u16, u8, usize, u16); 4],
    /// Every period and volume, for comparing with the real players.
    pub log: Option<Vec<(u64, usize, Register, u16)>>,
}

impl Board {
    pub fn new(now: u64, memory: Vec<i8>) -> Self {
        Self { now, memory, chips: std::array::from_fn(Chip::new), regs: [(150, 0, 0, 1); 4], log: None }
    }

    /// Plays as a PC would, which has no such chip. From here on, every period is given in quarters of a clock.
    pub fn set_free(&mut self) {
        for (chip, regs) in self.chips.iter_mut().zip(&mut self.regs) {
            (chip.free, chip.period) = (true, 4 * chip.period);
            regs.0 = chip.period;
        }
    }

    /// So many new lines of the picture, so that the chip notices what it was told.
    pub fn lines(&mut self, n: u64) {
        self.now = (self.now / LINE + n) * LINE + 4;
    }

    /// What this voice has to do up to now is done, so that it can be told something new.
    fn chip(&mut self, v: usize) -> &mut Chip {
        self.chips[v].run(self.now, &self.memory);
        &mut self.chips[v]
    }

    /// Everything the chip does before `memory` changes.
    pub fn settle(&mut self) {
        (0..4).for_each(|v| _ = self.chip(v));
    }

    fn note(&mut self, v: usize, what: Register, value: u16) {
        if let Some(l) = &mut self.log {
            l.push((self.now, v, what, value));
        }
    }

    pub fn period(&mut self, v: usize, period: u16) {
        self.regs[v].0 = period;
        self.chip(v).set_period(period);
        self.note(v, Register::Period, period);
    }

    pub fn volume(&mut self, v: usize, volume: u8) {
        let (now, volume) = (self.now, loudness(volume));
        self.regs[v].1 = volume;
        self.chip(v).set_volume(now, volume);
        self.note(v, Register::Volume, volume.into());
    }

    /// What it plays when it is switched on, or when it is through with what it plays.
    pub fn sound(&mut self, v: usize, at: usize, words: u16) {
        (self.regs[v].2, self.regs[v].3) = (at, words);
        let chip = self.chip(v);
        chip.set_location(at as i64);
        chip.set_length(words);
    }

    pub fn on(&mut self, v: usize) {
        let now = self.now;
        self.chip(v).switch_on(now);
    }

    pub fn off(&mut self, v: usize) {
        self.chip(v).switch_off();
    }

    pub fn levels(&mut self, begun: u64, due: u64) -> Vec<Vec<(u64, f32)>> {
        self.chips.iter_mut().map(|c| c.levels(begun, due)).collect()
    }

    /// `made` is left empty.
    pub fn voices(&mut self) -> Vec<Voice> {
        let segment = |at: usize, words: u16| Segment { start: at & !1, len: 2 * reach(words) as usize };
        self.chips.iter_mut().zip(self.regs).map(|(c, (period, volume, at, words))| Voice {
            // The chip counts down from nothing as from the highest number and one.
            period: if period == 0 { u16::MAX } else if c.free { period / 4 } else { period },
            quarters: if c.free { (period % 4) as u8 } else { 0 },
            tuned: 0,
            volume: f32::from(volume) / 64.0,
            start: c.struck.take().map(|(at, words)| segment(at as usize, words)),
            next: segment(at, words),
            on: c.sounds(),
            made: None,
        }).collect()
    }
}
