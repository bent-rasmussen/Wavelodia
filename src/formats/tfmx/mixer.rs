//! Four voices out of one. The seven-voice player adds them up itself, a tick at a time, and gives the sum to
//! the last voice of the sound chip. What is kept here is each one's own part of the sum, so that they can be
//! told apart; together they are the sum to the last bit.
use crate::chips::amiga::Segment;

/// How many thousand times a second it adds them up; the player can also be told 1 to 28.
const RATE: usize = 24;
/// The chip's period for that.
const PERIOD: u16 = 149;
/// Where the second of the two pieces begins that take turns.
const PIECE: usize = 0x4f8;
/// A place with nothing but silence.
const NOWHERE: i64 = i64::MIN / 2;

pub(super) struct Hand {
    pub location: i64,
    pub length: u16,
    pub period: u16,
    pub volume: u8,
    pub on: bool,
    /// It has been off, and begins anew when it is switched on.
    fresh: bool,
    /// Where the coming repetitions end, and how many bytes they have.
    end: i64,
    around: u16,
    /// Where this one ends. `at` is how far that still is, and in its upper half the fractions of a byte.
    from: i64,
    at: u32,
    step: u32,
    row: i16,
    struck: Option<(i64, u16)>,
}

impl Hand {
    fn new() -> Self {
        Self { location: 0, length: 0, period: 0, volume: 0, on: false, fresh: true, end: NOWHERE, around: 16, from: NOWHERE, at: 0xfff0, step: 0, row: 0, struck: None }
    }

    /// What it goes on with. Anything shorter than 32 words is meant to be silence.
    fn next(&self) -> (i64, u16) {
        if (self.length as i16) < 32 { (NOWHERE, 0x25c) } else { (self.location, self.length & 0x3fff) }
    }

    pub fn switch(&mut self, on: bool) {
        self.on = on;
        self.settle();
    }

    fn settle(&mut self) {
        if !self.on {
            (self.step, self.fresh) = (0, true);
            return;
        }
        let (at, words) = self.next();
        (self.end, self.around) = (at + 2 * i64::from(words), 2 * words);
        if std::mem::take(&mut self.fresh) {
            (self.from, self.at) = (self.end, u32::from(2 * words).wrapping_neg());
            self.struck = Some((at, words));
        }
    }

    fn prepare(&mut self) {
        if self.period > 0 {
            self.row = self.volume.min(63).into();
            // As exact as the Amiga's division: 11 bits after the point.
            let own = u32::from(PERIOD) << 11;
            let (quotient, period) = (own / u32::from(self.period), u32::from(self.period));
            let quotient = if quotient > 0xffff { own & 0xffff } else { own / period };
            self.step = (quotient << 5).rotate_left(16);
        }
        self.settle();
    }

    fn advance(&mut self) {
        let (sum, carry) = self.at.overflowing_add(self.step);
        let mut low = (sum as u16).wrapping_add(carry.into());
        if low as i16 >= 0 {
            self.from = self.end;
            low = low.wrapping_sub(self.around);
        }
        self.at = sum & 0xffff_0000 | u32::from(low);
    }
}

pub(super) struct Mixer {
    /// How much longer than 1/50 of a second a tick is, in percent.
    pub stretch: i16,
    pub hands: [Hand; 4],
    /// Each voice's part, both pieces one after the other.
    pub parts: [Vec<i8>; 4],
    /// Bytes in a piece.
    len: usize,
    second: bool,
    /// Whether the voices play at all.
    pub busy: bool,
    pub begun: bool,
    /// What is still to be written to the chip in this tick.
    pub periods: [u16; 8],
    pub off: u8,
    pub on: u8,
}

/// What the chip gets.
pub(super) struct Orders {
    pub location: i64,
    pub words: u16,
    pub period: u16,
}

impl Mixer {
    pub fn new() -> Self {
        let mut m = Self { stretch: 0, hands: std::array::from_fn(|_| Hand::new()), parts: std::array::from_fn(|_| vec![0; 2 * PIECE]), len: 0, second: true, busy: false, begun: false, periods: [0; 8], off: 0, on: 0 };
        m.begin();
        m
    }

    /// The voices begin, or the length of a tick changes.
    pub fn begin(&mut self) -> Orders {
        self.stretch = self.stretch.max(-32);
        self.len = (RATE * 20 * (100 + i32::from(self.stretch)) as usize / 100 + 1 & !1).min(PIECE);
        self.second = true;
        self.hands.iter_mut().for_each(Hand::settle);
        // Four bytes until it is asked again.
        Orders { location: 0, words: 2, period: PERIOD }
    }

    /// The piece that is made now.
    pub fn turn(&mut self) -> Orders {
        Orders { location: if self.second { PIECE as i64 } else { 0 }, words: (self.len / 2) as u16, period: PERIOD }
    }

    /// Adds up the next piece, or only finds out where all are after it if nobody listens. Returns how long that takes.
    pub fn mix(&mut self, memory: &[i8], quiet: bool) -> u64 {
        let base = if self.second { PIECE } else { 0 };
        self.second = !self.second;
        self.hands.iter_mut().for_each(Hand::prepare);
        for i in base..base + self.len {
            let mut now = [0i16; 4];
            if !quiet {
                for (now, h) in now.iter_mut().zip(&self.hands) {
                    let byte = usize::try_from(h.from + i64::from(h.at as i16)).ok().and_then(|at| memory.get(at)).copied().unwrap_or(0);
                    *now = i16::from(byte) * h.row >> 6;
                }
                // A sum that is too loud is cut off. The loudest pay for it.
                let sum: i16 = now.iter().sum();
                let mut over = sum - sum.clamp(-128, 127);
                while over != 0 {
                    let most = now.iter_mut().max_by_key(|v| **v * over.signum()).expect("four voices");
                    let less = over.clamp(-127, 127);
                    *most -= less;
                    over -= less;
                }
            }
            for (part, now) in self.parts.iter_mut().zip(now) {
                part[i] = now as i8;
            }
            self.hands.iter_mut().for_each(Hand::advance);
        }
        // The emulated Amiga is a fast one.
        self.len as u64 * 9 / 8
    }

    /// The voice, if it has begun since somebody asked last, and what it goes on with.
    pub fn sounds(&mut self, hand: usize) -> (Option<Segment>, Segment) {
        let h = &mut self.hands[hand];
        let segment = |(at, words): (i64, u16)| Segment { start: usize::try_from(at).unwrap_or(usize::MAX) & !1, len: 2 * usize::from(words) };
        (h.struck.take().map(segment), segment(h.next()))
    }
}
