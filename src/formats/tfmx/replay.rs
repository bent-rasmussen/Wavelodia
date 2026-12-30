//! What the TFMX players have in common: the machine they run on.
use super::load::{Kind, Song};
use super::mixer::{Mixer, Orders};
use super::tracks::Rounds;
use super::{old, pro};
use crate::chips::amiga::{Chip, LINE, Register, Replay, Segment, Voice, loudness};
use crate::engine::Place;

/// Paula clocks for one of the timer that calls the players.
const TIMER: u64 = 5;
/// That timer at 50 ticks a second.
const FIFTY: u32 = 14_187;
/// Players and picture start at different times. The first tick comes so far into a line.
const FIRST: u64 = 117;
/// Programs that go round in circles would hang the Amiga. We go on after so many commands.
pub(super) const PATIENCE: usize = 2000;
/// How many ticks sounds are given to end after the last pattern has, and how long silence must last.
const LAST: u32 = 250;
const QUIET: u32 = 25;
/// Clocks until the processor answers the sound chip.
const ANSWER: u64 = 6;
/// Clocks. Nothing takes longer.
const SECOND: u64 = 3_546_895;
/// Tunes whose tracks go round apart are over after this at the earliest.
const APART: u64 = 120 * SECOND;

/// The sound chip, the timer and the memory with the sounds, as the players see them.
pub(super) struct Desk {
    /// Where the processor is.
    pub now: u64,
    pub timer: u32,
    pub memory: Vec<i8>,
    /// The seven-voice player has four for the last voice: one for each part of the sum.
    chips: Vec<Chip>,
    regs: [(u16, u8, i64, u16, bool); 4],
    pub mixer: Option<Mixer>,
    /// Every period and volume, for comparing with the real players.
    pub log: Option<Vec<(u64, usize, Register, u16)>>,
}

impl Desk {
    fn new(song: &Song) -> Self {
        let mut memory = song.samples.clone();
        // The players use the first bytes themselves: four that are silent, and a page of waveforms.
        memory.resize(memory.len().max(MADE.end), 0);
        memory[..4].fill(0);
        let mut timer = FIFTY;
        if song.sixty {
            timer = timer * 50 / 60;
        }
        let mixer = (song.kind == Kind::Seven).then(Mixer::new);
        let chips = (0..if mixer.is_some() { 7 } else { 4 }).map(|v| Chip::new(v.min(3))).collect();
        Self { now: FIRST, timer, memory, chips, regs: [(150, 0, 0, 1, false); 4], mixer, log: None }
    }

    /// Nine new lines of the picture, so that the chip notices what it was told.
    fn lines(&mut self) {
        self.now = (self.now / LINE + 9) * LINE + 4;
    }

    /// The same in the middle of a sound's program. The seven-voice player waits for all of them together.
    pub fn wait(&mut self) {
        if self.mixer.is_none() {
            self.lines();
        }
    }

    /// Where the picture is, as the chip that draws it says.
    pub fn beam(&self) -> u16 {
        ((self.now / LINE % 312) << 8 | self.now % LINE) as u16
    }

    /// What this voice of the sound chip has to do up to now is done, so that it can be told something new.
    fn chip(&mut self, v: usize) -> &mut Chip {
        self.chips[v].run(self.now, self.mixer.as_ref().and_then(|m| m.parts.get(v.wrapping_sub(3))).unwrap_or(&self.memory));
        &mut self.chips[v]
    }

    /// Everything the chip does before `memory` changes.
    pub fn settle(&mut self) {
        (0..self.chips.len()).for_each(|v| _ = self.chip(v));
    }

    fn hand(&mut self, v: usize) -> Option<&mut super::mixer::Hand> {
        self.mixer.as_mut()?.hands.get_mut(v.wrapping_sub(4))
    }

    /// Voices of the sound chip that sound for this one of its four.
    fn choir(&self, v: usize) -> std::ops::Range<usize> {
        if v == 3 { 3..self.chips.len() } else { v..v + 1 }
    }

    fn note(&mut self, v: usize, what: Register, value: u16) {
        if let Some(l) = &mut self.log {
            l.push((self.now, v, what, value));
        }
    }

    pub fn period(&mut self, v: usize, period: u16) {
        // It writes them all at once when the tick ends.
        if let Some(m) = &mut self.mixer { m.periods[v] = period } else { self.write_period(v, period) }
    }

    fn write_period(&mut self, v: usize, period: u16) {
        self.regs[v].0 = period;
        self.choir(v).for_each(|v| self.chip(v).set_period(period));
        self.note(v, Register::Period, period);
    }

    pub fn volume(&mut self, v: usize, volume: u8) {
        if let Some(h) = self.hand(v) {
            h.volume = volume;
            return;
        }
        // The seven-voice player has nothing else for the last one.
        if self.mixer.is_none() || v < 3 {
            self.write_volume(v, volume);
        }
    }

    /// How loud the four voices are together.
    pub fn sum_volume(&mut self, volume: u8) {
        self.write_volume(3, volume);
    }

    fn write_volume(&mut self, v: usize, volume: u8) {
        self.regs[v].1 = loudness(volume);
        let now = self.now;
        self.choir(v).for_each(|v| self.chip(v).set_volume(now, volume));
        self.note(v, Register::Volume, loudness(volume).into());
    }

    pub fn location(&mut self, v: usize, at: i64) {
        if let Some(h) = self.hand(v) {
            h.location = at;
        } else {
            self.regs[v].2 = at;
            self.choir(v).for_each(|v| self.chip(v).set_location(at));
        }
    }

    pub fn length(&mut self, v: usize, words: u16) {
        if let Some(h) = self.hand(v) {
            h.length = words;
        } else {
            self.regs[v].3 = words;
            self.choir(v).for_each(|v| self.chip(v).set_length(words));
        }
    }

    pub fn on(&mut self, v: usize) {
        if let Some(h) = self.hand(v) {
            h.switch(true);
        } else if let Some(m) = &mut self.mixer {
            m.on |= 1 << v;
        } else {
            self.switch_on(v);
        }
    }

    fn switch_on(&mut self, v: usize) {
        self.regs[v].4 = true;
        let now = self.now;
        self.choir(v).for_each(|v| self.chip(v).switch_on(now));
    }

    pub fn off(&mut self, v: usize) {
        if let Some(h) = self.hand(v) {
            h.switch(false);
        } else {
            self.regs[v].4 = false;
            self.choir(v).for_each(|v| self.chip(v).switch_off());
        }
    }

    /// Off when the next tick begins.
    pub fn off_soon(&mut self, v: usize) {
        if let Some(m) = &mut self.mixer {
            m.off |= 1 << v;
        }
    }

    pub fn hush(&mut self, v: usize) {
        if self.hand(v).is_none() {
            self.chip(v).hush();
        }
    }

    pub fn deaf(&mut self, v: usize) {
        if self.hand(v).is_none() {
            self.chip(v).deaf();
        }
    }

    pub fn listen(&mut self, v: usize, more: u16) {
        if self.hand(v).is_none() {
            self.chip(v).listen(more);
        }
    }

    pub fn woken(&mut self, v: usize) -> bool {
        self.hand(v).is_none() && std::mem::take(&mut self.chip(v).woken)
    }

    fn order(&mut self, o: &Orders) {
        self.location(3, o.location);
        self.length(3, o.words);
        self.write_period(3, o.period);
    }

    /// Four voices are to share one from now on, and a tick is to be so many percent longer.
    pub fn share(&mut self, stretch: Option<i16>) {
        let Some(m) = &mut self.mixer else { return };
        m.stretch = stretch.unwrap_or(m.stretch);
        m.busy = true;
        let o = m.begin();
        self.write_volume(3, 0);
        self.order(&o);
        if let Some(m) = &mut self.mixer {
            m.off &= !8;
        }
    }

    /// How a tick of the seven-voice player begins: the chip wants to know what it plays next.
    fn open(&mut self) {
        let Some(m) = &mut self.mixer else { return };
        let (o, begun) = (m.turn(), std::mem::replace(&mut m.begun, true));
        self.now += if begun { ANSWER } else { 0 };
        self.order(&o);
        if !begun {
            self.switch_on(3);
        }
        self.settle();
        let quiet = self.chips[3].mute;
        let Some(m) = &mut self.mixer else { return };
        self.now += m.mix(&self.memory, quiet);
        let off = std::mem::take(&mut m.off);
        for v in (0..3).filter(|v| off >> v & 1 != 0) {
            self.off(v);
            // So that it is through with its last word soon.
            self.write_period(v, 9);
        }
        self.lines();
    }

    /// How it ends: what the programs of the sounds have decided is written all at once.
    fn close(&mut self) {
        let Some(m) = &mut self.mixer else { return };
        for (h, &p) in m.hands.iter_mut().zip(&m.periods[4..]) {
            h.period = p;
        }
        let (periods, on) = (m.periods, std::mem::take(&mut m.on));
        (0..3).for_each(|v| self.write_period(v, periods[v]));
        self.lines();
        (0..3).filter(|v| on >> v & 1 != 0).for_each(|v| self.switch_on(v));
        // Whatever the chip has asked for in the meantime is not heard.
        self.chips[3].run(self.now, self.mixer.as_ref().map_or(&self.memory, |m| &m.parts[0]));
        self.chips[3].hush();
    }

    /// When the chip asks for more.
    fn asked(&mut self) -> Option<u64> {
        let m = self.mixer.as_ref()?;
        self.chips[3].listen(0);
        self.chips[3].sleep(self.now + SECOND, &m.parts[0])
    }

    fn segment(&self, at: i64, words: u16) -> Segment {
        let len = if words == 0 { 0x20000 } else { 2 * usize::from(words) };
        Segment { start: usize::try_from(at).ok().filter(|&s| s < self.memory.len()).unwrap_or(self.memory.len()) & !1, len }
    }
}

/// Where the Pro player puts the waveforms it makes, two pages for each voice.
pub const MADE: std::ops::Range<usize> = 4..0x904;

pub(super) enum Player {
    Old(old::Player),
    /// Also with seven voices.
    Pro(Box<pro::Player>),
}

/// Why a player has nothing more to do.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct End {
    /// The song was told to stop.
    pub stopped: bool,
    /// No track plays a pattern any more.
    pub idle: bool,
}

pub struct Replayer {
    pub(super) desk: Desk,
    player: Player,
    /// When the coming tick begins, and when it is due after that.
    due: u64,
    begun: u64,
    idle: u32,
    rounds: Rounds,
}

impl Replayer {
    /// `tune` counts through `Song::tunes`.
    pub fn new(song: &Song, tune: usize) -> Self {
        let mut desk = Desk::new(song);
        let tune = song.tunes[tune.min(song.tunes.len() - 1)];
        let player = match song.kind {
            Kind::Old => Player::Old(old::Player::new(song, tune, &mut desk)),
            Kind::Pro | Kind::Seven | Kind::Atari => Player::Pro(Box::new(pro::Player::new(song, tune, &mut desk))),
        };
        Self { due: desk.now, begun: desk.now, desk, player, idle: 0, rounds: Rounds::new(APART) }
    }
}

impl Replay for Replayer {
    /// Makes no sound, only keeps the place.
    fn mute(&mut self, on: bool) {
        self.desk.chips.iter_mut().for_each(|c| c.mute = on);
    }

    /// Plays a tick and returns its length in clocks; `None` once the song is over.
    fn tick(&mut self) -> Option<u64> {
        let end = match &self.player {
            Player::Old(p) => p.end(),
            Player::Pro(p) => p.end(),
        };
        if end.stopped {
            return None;
        }
        self.idle = if end.idle { self.idle + 1 } else { 0 };
        let quiet = |d: &Desk| d.regs.iter().take(if d.mixer.is_some() { 3 } else { 4 }).all(|r| r.1 == 0 || !r.4) && d.mixer.iter().flat_map(|m| &m.hands).all(|h| h.volume == 0 || !h.on);
        if self.idle >= LAST || self.idle >= QUIET && quiet(&self.desk) {
            return None;
        }
        self.begun = self.due;
        // A tick that takes too long makes the next one late.
        self.desk.now = self.desk.now.max(self.due);
        self.desk.open();
        let (ended, state) = match &mut self.player {
            Player::Old(p) => p.tick(&mut self.desk),
            Player::Pro(p) => p.tick(&mut self.desk),
        };
        self.rounds.count(self.due, ended, state);
        self.desk.close();
        self.due = match self.desk.asked() {
            Some(at) => at,
            None => self.due + TIMER * (u64::from(self.desk.timer) + 1),
        };
        self.desk.now = self.desk.now.max(self.due);
        self.desk.settle();
        Some(self.due - self.begun)
    }

    /// Each change on each voice in the last tick, in clocks from its beginning.
    fn levels(&mut self) -> Vec<Vec<(u64, f32)>> {
        let (begun, due) = (self.begun, self.due);
        self.desk.chips.iter_mut().map(|c| c.levels(begun, due)).collect()
    }

    /// Four, or seven of which the last four are what the player adds up.
    fn voices(&mut self) -> Vec<Voice> {
        let sum = f32::from(self.desk.regs[3].1) / 64.0;
        let made = |s: Segment, v: usize, desk: &Desk| match &self.player {
            Player::Pro(p) if p.makes(v) && MADE.contains(&s.start) => desk.memory.get(s.start..s.start + s.len).map(<[i8]>::to_vec),
            _ => None,
        };
        let alone = if self.desk.mixer.is_some() { 3 } else { 4 };
        let mut all: Vec<Voice> = (0..alone).map(|v| {
            let (period, volume, at, words, _) = self.desk.regs[v];
            let next = self.desk.segment(at, words);
            let start = self.desk.chips[v].struck.take().map(|(at, words)| self.desk.segment(at, words));
            Voice { period, quarters: 0, tuned: 0, volume: f32::from(volume) / 64.0, start, next, on: self.desk.chips[v].sounds(), made: made(next, v, &self.desk) }
        }).collect();
        for h in 0..if alone == 3 { 4 } else { 0 } {
            let Some(m) = &mut self.desk.mixer else { break };
            let (start, next) = m.sounds(h);
            let hand = &m.hands[h];
            let (period, volume, on) = (hand.period, sum * f32::from(hand.volume.min(64)) / 64.0, hand.on);
            all.push(Voice { period, quarters: 0, tuned: 0, volume, start, next, on, made: made(next, h + 4, &self.desk) });
        }
        all
    }

    fn place(&self) -> Place {
        match &self.player {
            Player::Old(p) => p.place(),
            Player::Pro(p) => p.place(),
        }
    }

    fn loops(&self) -> u32 {
        self.rounds.loops
    }

    fn compare(&mut self, first: u64) {
        (self.desk.now, self.due, self.desk.log) = (first, first, Some(Vec::new()));
        self.desk.chips.iter_mut().for_each(|c| c.late = true);
    }

    fn log(&mut self) -> Vec<(u64, usize, Register, u16)> {
        self.desk.log.as_mut().map(std::mem::take).unwrap_or_default()
    }
}
