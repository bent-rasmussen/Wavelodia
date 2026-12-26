//! What moves a sound by itself while it plays, the same on the Amiga and the Atari: vibrato, portamento and
//! a volume on its way to another.

/// A period, higher or lower by so many 256ths.
pub fn tuned(period: u16, by: i16) -> u16 {
    if by == 0 { period } else { (u32::from(period) * u32::from(by.wrapping_add(0x100) as u16) >> 8) as u16 }
}

#[derive(Clone, Copy, Default)]
pub(super) struct Motion {
    pub period: u16,
    pub volume: u8,

    pub envelope: u8,
    pub envelope_wait: u8,
    pub envelope_to: u8,
    pub envelope_by: u8,

    pub vibrato: u8,
    pub vibrato_wait: u8,
    pub vibrato_by: i8,
    pub vibrato_at: i16,

    pub portamento: u16,
    pub portamento_time: u8,
    pub portamento_wait: u8,
    pub portamento_at: u16,
}

impl Motion {
    pub fn glide_to(&mut self, time: u8, by: u16) {
        (self.portamento_time, self.portamento_wait) = (time, 1);
        if self.portamento == 0 {
            self.portamento_at = self.period;
        }
        self.portamento = by;
    }

    /// The pitch, if it has moved.
    pub fn vibrate(&mut self) -> Option<u16> {
        if self.vibrato == 0 {
            return None;
        }
        self.vibrato_at = self.vibrato_at.wrapping_add(self.vibrato_by.into());
        let mut period = self.period;
        if self.vibrato_at != 0 {
            period = ((u32::from(period) * u32::from(self.vibrato_at.wrapping_add(0x800) as u16)) << 5 >> 16) as u16;
        }
        self.vibrato_wait = self.vibrato_wait.wrapping_sub(1);
        if self.vibrato_wait == 0 {
            self.vibrato_wait = self.vibrato;
            self.vibrato_by = self.vibrato_by.wrapping_neg();
        }
        (self.portamento == 0).then_some(period)
    }

    /// The same for portamento.
    pub fn glide(&mut self) -> Option<u16> {
        if self.portamento == 0 {
            return None;
        }
        self.portamento_wait = self.portamento_wait.wrapping_sub(1);
        if self.portamento_wait != 0 {
            return None;
        }
        self.portamento_wait = self.portamento_time;
        let (to, now) = (self.period, self.portamento_at);
        let moved = |by: u16| (u32::from(now) * u32::from(by) >> 8) as u16;
        let on = match now.cmp(&to) {
            std::cmp::Ordering::Equal => None,
            std::cmp::Ordering::Less => Some(moved(self.portamento.wrapping_add(0x100))).filter(|&p| p < to),
            std::cmp::Ordering::Greater => Some(moved(0x100u16.wrapping_sub(self.portamento))).filter(|&p| p > to),
        };
        if on.is_none() {
            self.portamento = 0;
        }
        self.portamento_at = on.unwrap_or(to) & 0x7ff;
        Some(self.portamento_at)
    }

    pub fn shape(&mut self) {
        if self.envelope == 0 {
            return;
        }
        if self.envelope_wait > 0 {
            self.envelope_wait -= 1;
            return;
        }
        self.envelope_wait = self.envelope;
        let (to, now, by) = (self.envelope_to as i8, self.volume as i8, self.envelope_by as i8);
        let on = if to > now {
            Some(now.wrapping_add(by)).filter(|&v| v < to)
        } else {
            Some(now.wrapping_sub(by)).filter(|&v| v >= 0 && v > to)
        };
        if on.is_none() {
            self.envelope = 0;
        }
        self.volume = on.unwrap_or(to) as u8;
    }
}
