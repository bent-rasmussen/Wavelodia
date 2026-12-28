//! How the later players go through a song: steps of eight patterns each, and what those ask for.
use super::load::{Kind, Song, Tune, long, word};
use super::replay::PATIENCE;
use super::tracks::{Fade, State, Track, Tracks};

/// What patterns and steps want done.
pub(super) enum Order {
    /// A note, or one of the commands that go to a voice.
    Note([u8; 4]),
    Silence(u8),
    /// So many beats a minute.
    Beats(u16),
    /// The seven-voice player is to share its last voice, with ticks so many percent longer.
    Share(Option<i16>),
}

pub(super) struct Sequence {
    pub tracks: Tracks,
    pub fade: Fade,
    seven: bool,
    muted: [bool; 8],
    count: i16,
    /// How often the tune has ended in this tick.
    ended: u32,
    pub stopped: bool,
    orders: Vec<Order>,
}

impl Sequence {
    /// Reads the first step of the tune, which may already want something done.
    pub fn new(song: &Song, tune: Tune, speed: u16) -> (Self, Vec<Order>) {
        let mut s = Self { tracks: Tracks::new(song, tune, speed), fade: Fade::default(), seven: song.kind == Kind::Seven, muted: song.muted, count: 0, ended: 0, stopped: false, orders: Vec::new() };
        s.step(&song.data);
        s.count = 0;
        let orders = std::mem::take(&mut s.orders);
        (s, orders)
    }

    /// A tick. What is to be done, how often the tune has ended, and all there is to know about the patterns if
    /// they have moved.
    pub fn tick(&mut self, data: &[u8]) -> (Vec<Order>, u32, Option<State>) {
        self.ended = 0;
        self.count = self.count.wrapping_sub(1);
        if self.count >= 0 {
            return (Vec::new(), 0, None);
        }
        self.count = self.tracks.speed as i16;
        self.turn(data);
        (std::mem::take(&mut self.orders), self.ended, Some(self.tracks.state()))
    }

    fn turn(&mut self, data: &[u8]) {
        self.tracks.row += 1;
        let mut t = 0;
        for _ in 0..PATIENCE {
            if t == 8 {
                return;
            }
            // After a new step everything starts over.
            t = if self.track(t, data) { 0 } else { t + 1 };
        }
        self.stopped = true;
    }

    /// Returns whether the pattern is over and a new step has begun.
    fn track(&mut self, t: usize, data: &[u8]) -> bool {
        let muted = self.muted[t];
        let track = &mut self.tracks.all[t];
        if track.pattern >= 0x90 {
            if track.pattern == 0xfe {
                track.pattern = 0xff;
                let v = track.transpose;
                if !muted {
                    self.orders.push(Order::Silence(v));
                }
            }
            return false;
        }
        if track.wait > 0 {
            track.wait -= 1;
            return false;
        }
        for _ in 0..PATIENCE {
            let track = &mut self.tracks.all[t];
            let [mut a, mut b, c, mut d] = long(data, track.data + 4 * usize::from(track.at)).to_be_bytes();
            let to = u16::from_be_bytes([c, d]);
            if a < 0xf0 {
                let kind = a;
                if (0x7f..0xc0).contains(&kind) {
                    track.wait = d;
                    d = 0;
                }
                a = a.wrapping_add(track.transpose);
                if kind < 0xc0 {
                    a &= 0x3f;
                }
                track.at = track.at.wrapping_add(1);
                if !muted {
                    self.orders.push(Order::Note([a, b, c, d]));
                }
                if (0x7f..0xc0).contains(&kind) {
                    return false;
                }
                continue;
            }
            match a {
                0xf0 => {
                    track.pattern = 0xff;
                    self.ended += u32::from(self.tracks.next());
                    self.step(data);
                    return true;
                }
                0xf1 => {
                    if track.repeat == 0 {
                        track.repeat = b;
                        track.at = to;
                    } else {
                        track.repeat -= 1;
                        track.at = if track.repeat == 0 { track.at.wrapping_add(1) } else { to };
                    }
                    continue;
                }
                0xf2 => {
                    let data = self.tracks.pattern(data, b);
                    let track = &mut self.tracks.all[t];
                    (track.pattern, track.data, track.at) = (b, data, to);
                    continue;
                }
                0xf3 => {
                    track.wait = b;
                    track.at = track.at.wrapping_add(1);
                    return false;
                }
                0xf4 | 0xfe => {
                    track.pattern = 0xff;
                    return false;
                }
                0xf5..=0xf7 | 0xfc => {
                    if a == 0xf5 {
                        b = b.wrapping_add(track.transpose);
                    }
                    if !muted {
                        self.orders.push(Order::Note([a, b, c, d]));
                    }
                }
                0xf8 => {
                    track.back = (track.data, track.at);
                    let data = self.tracks.pattern(data, b);
                    let track = &mut self.tracks.all[t];
                    (track.pattern, track.data, track.at) = (b, data, to);
                    continue;
                }
                0xf9 => {
                    // Whichever track this is, the first one returns.
                    let first = &mut self.tracks.all[0];
                    (first.data, first.at) = first.back;
                }
                0xfa => self.fade.begin(b, d),
                0xfb => {
                    let data = self.tracks.pattern(data, b & 0x7f);
                    self.tracks.all[usize::from(c & 7)] = Track { pattern: b, transpose: d, data, at: 0, wait: 0, repeat: 0, back: self.tracks.all[usize::from(c & 7)].back };
                }
                // Messages for the game.
                _ => {}
            }
            let track = &mut self.tracks.all[t];
            track.at = track.at.wrapping_add(1);
        }
        self.stopped = true;
        false
    }

    /// Reads the next step of the tune, and those that are commands on the way there.
    pub fn step(&mut self, data: &[u8]) {
        self.tracks.row = 0;
        for _ in 0..PATIENCE {
            let at = (self.tracks.steps as i64 + i64::from((self.tracks.step << 4) as i16)).max(0) as usize;
            if word(data, at) != 0xeffe {
                return self.tracks.begin(data, at);
            }
            let [command, x, y] = [2, 4, 6].map(|o| word(data, at + o));
            match command {
                1 => match self.tracks.turns {
                    0 => {
                        self.tracks.turns = -1;
                        self.tracks.step = self.tracks.step.wrapping_add(1);
                    }
                    n if n > 0 => {
                        self.tracks.turns -= 1;
                        self.tracks.step = x;
                    }
                    _ => {
                        self.ended += u32::from(y as i16 <= 0);
                        self.tracks.turns = (y as i16).wrapping_sub(1);
                        self.tracks.step = x;
                    }
                },
                2 => {
                    self.tracks.speed = x;
                    self.count = x as i16;
                    if !self.seven && y as i16 >= 0 && y & 0x1ff != 0 {
                        self.orders.push(Order::Beats(y & 0x1ff));
                    }
                    self.tracks.step = self.tracks.step.wrapping_add(1);
                }
                3 if self.seven => {
                    self.tracks.step = self.tracks.step.wrapping_add(1);
                    self.orders.push(Order::Share((y as i16 >= 0).then_some((y as i8).into())));
                }
                3 | 4 => {
                    self.fade.begin(x as u8, y as u8);
                    self.tracks.step = self.tracks.step.wrapping_add(1);
                }
                _ => {
                    self.stopped = true;
                    return;
                }
            }
        }
        self.stopped = true;
    }
}
