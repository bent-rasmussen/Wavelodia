use std::fmt;

#[derive(Debug, PartialEq, Eq)]
pub enum LoadError {
    NotMusicLine,
    Truncated(&'static str),
    NoTune,
    BadSample(usize),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotMusicLine => write!(f, "not a MusicLine module"),
            Self::Truncated(what) => write!(f, "file ends in the middle of {what}"),
            Self::NoTune => write!(f, "no tune in the file"),
            Self::BadSample(n) => write!(f, "sample {n} is damaged"),
        }
    }
}
impl std::error::Error for LoadError {}

/// Rows of a part, and steps of an arpeggio.
pub const ROWS: usize = 128;
/// What a track plays where nothing is written: the end.
const END: u16 = 0x60;

pub struct Tune {
    pub name: String,
    pub tempo: u16,
    pub speed: u8,
    pub groove: u8,
    /// Mixed in software, up to eight voices.
    pub eight: bool,
    /// A list of 256 steps for each voice.
    pub tracks: Vec<[u16; 256]>,
}

#[derive(Clone, Copy, Default)]
pub struct Row {
    pub note: u8,
    pub instrument: u8,
    /// Command and argument.
    pub effects: [(u8, u8); 5],
}

#[derive(Clone, Copy, Default)]
pub struct Step {
    pub note: i8,
    pub sample: u8,
    pub effects: [(u8, u8); 2],
}

/// A value that wanders between two ends.
#[derive(Clone, Copy, Default)]
pub struct Sweep {
    pub start: u16,
    pub repeat: u16,
    pub repeat_end: u16,
    pub speed: u16,
    pub turns: u16,
    pub delay: u16,
}

/// Vibrato or tremolo.
#[derive(Clone, Copy, Default)]
pub struct Swing {
    pub down: bool,
    pub shape: u8,
    pub speed: u16,
    pub delay: u16,
    pub attack_speed: u16,
    pub attack: u16,
    pub depth: u16,
}

/// A window that moves through a sample. All but the last three are in words.
#[derive(Clone, Copy, Default)]
pub struct Window {
    pub start: u16,
    pub repeat: u16,
    pub repeat_end: u16,
    pub length: u16,
    pub step: u16,
    pub wait: u16,
    pub delay: u16,
    pub turns: u16,
}

#[derive(Clone, Default)]
pub struct Instrument {
    pub name: String,
    pub sample: u8,
    /// 0 is a recording, 1 to 5 a waveform of 16 to 256 bytes.
    pub kind: u8,
    /// Lengths and places in words.
    pub length: u16,
    pub repeat_length: u16,
    pub fine_tune: i16,
    pub semi_tone: i16,
    pub start: u16,
    pub repeat_start: u16,
    pub volume: u16,
    pub transposes: bool,
    pub slide: u8,
    pub effects1: u8,
    pub effects2: u8,
    /// Lengths, speeds and volumes of attack, decay, sustain and release.
    pub envelope: [u16; 12],
    pub vibrato: Swing,
    pub tremolo: Swing,
    pub arp: u16,
    pub arp_speed: u8,
    pub arp_groove: u8,
    pub flags1: u8,
    pub transform_waves: [u8; 5],
    pub transform: Sweep,
    pub phase: Sweep,
    pub phase_kind: u16,
    pub flags2: u8,
    pub mix_wave: u8,
    pub mix: Sweep,
    pub resonance: Sweep,
    pub boost: u8,
    pub resonance_amp: u8,
    pub filter: Sweep,
    pub sharp: bool,
    pub window: Window,
}

#[derive(Clone, Default)]
pub struct Sample {
    pub name: String,
    pub kind: u8,
    /// A waveform is followed by its own octaves: 256, 128, 64, 32 and 16 points.
    pub data: Vec<i8>,
    /// In words.
    pub length: u16,
    pub repeat_length: u16,
    /// In bytes.
    pub repeat_start: usize,
    pub fine_tune: i16,
    pub semi_tone: i16,
}

/// Bytes in a waveform with all its octaves.
pub const OCTAVES: usize = 256 + 128 + 64 + 32 + 16;

pub struct Song {
    pub name: String,
    pub author: String,
    /// What the composer has written, line by line.
    pub letter: Vec<String>,
    pub tunes: Vec<Tune>,
    parts: Vec<Option<Box<[Row; ROWS]>>>,
    arps: Vec<Option<Box<[Step; ROWS]>>>,
    /// Counted from 1; number 0 is empty.
    pub instruments: Vec<Instrument>,
    pub samples: Vec<Sample>,
}

/// Reads big-endian numbers off the front.
struct Bytes<'a> {
    rest: &'a [u8],
    what: &'static str,
}

impl<'a> Bytes<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], LoadError> {
        let (a, b) = self.rest.split_at_checked(n).ok_or(LoadError::Truncated(self.what))?;
        self.rest = b;
        Ok(a)
    }

    fn u8(&mut self) -> Result<u8, LoadError> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<u16, LoadError> {
        Ok(self.take(2)?.iter().fold(0, |a, &b| a << 8 | u16::from(b)))
    }

    fn i16(&mut self) -> Result<i16, LoadError> {
        Ok(self.u16()? as i16)
    }

    fn u32(&mut self) -> Result<usize, LoadError> {
        Ok(self.take(4)?.iter().fold(0, |a, &b| a << 8 | usize::from(b)))
    }

    fn text(&mut self, n: usize) -> Result<String, LoadError> {
        Ok(text(self.take(n)?))
    }

    fn sweep(&mut self) -> Result<Sweep, LoadError> {
        Ok(Sweep { start: self.u16()?, repeat: self.u16()?, repeat_end: self.u16()?, speed: self.u16()?, turns: self.u16()?, delay: self.u16()? })
    }

    fn swing(&mut self) -> Result<Swing, LoadError> {
        Ok(Swing {
            down: self.u8()? == 0,
            shape: self.u8()?,
            speed: self.u16()?,
            delay: self.u16()?,
            attack_speed: self.u16()?,
            attack: self.u16()?,
            depth: self.u16()?,
        })
    }
}

fn text(b: &[u8]) -> String {
    b.iter().take_while(|&&c| c != 0).map(|&c| char::from(c)).filter(|c| !c.is_control()).collect::<String>().trim().to_owned()
}

fn tune(b: &mut Bytes) -> Result<Option<Tune>, LoadError> {
    let name = b.text(32)?;
    let (tempo, speed, groove) = (b.u16()?, b.u8()?, b.u8()?);
    b.take(2)?;
    let eight = b.u8()? != 0;
    let channels = usize::from(b.u8()?);
    if channels == 0 {
        return Ok(None);
    }
    let sizes = (0..channels).map(|_| b.u32()).collect::<Result<Vec<_>, _>>()?;
    let tracks = sizes.into_iter().map(|size| {
        let mut track = [END; 256];
        for (to, w) in track.iter_mut().zip(b.take(size)?.chunks_exact(2)) {
            *to = u16::from_be_bytes([w[0], w[1]]);
        }
        Ok(track)
    }).take(8).collect::<Result<_, LoadError>>()?;
    Ok(Some(Tune { name, tempo, speed, groove, eight, tracks }))
}

fn part(b: &mut Bytes) -> Result<Box<[Row; ROWS]>, LoadError> {
    let mut rows = Box::new([Row::default(); ROWS]);
    for row in rows.iter_mut() {
        let flags = b.u8()?;
        if flags & 0x80 != 0 {
            return Ok(rows);
        }
        if flags & 1 != 0 {
            (row.note, row.instrument) = (b.u8()?, b.u8()?);
        }
        for (i, fx) in row.effects.iter_mut().enumerate() {
            if flags & 2 << i != 0 {
                *fx = (b.u8()?, b.u8()?);
            }
        }
    }
    Ok(rows)
}

fn arpeggio(b: &[u8]) -> Box<[Step; ROWS]> {
    let mut steps = Box::new([Step::default(); ROWS]);
    for (s, c) in steps.iter_mut().zip(b.chunks_exact(6)) {
        *s = Step { note: c[0] as i8, sample: c[1], effects: [(c[2], c[3]), (c[4], c[5])] };
    }
    steps
}

fn instrument(b: &mut Bytes) -> Result<Instrument, LoadError> {
    let mut i = Instrument { name: b.text(32)?, sample: b.u8()?, kind: b.u8()?.min(5), ..Default::default() };
    // The Amiga keeps addresses here.
    b.take(4)?;
    i.length = b.u16()?;
    b.take(4)?;
    i.repeat_length = b.u16()?;
    (i.fine_tune, i.semi_tone) = (b.i16()?, b.i16()?);
    (i.start, _, i.repeat_start, _) = (b.u16()?, b.u16()?, b.u16()?, b.u16()?);
    (i.volume, i.transposes, i.slide) = (b.u16()?, b.u8()? != 0, b.u8()?);
    (i.effects1, i.effects2) = (b.u8()?, b.u8()?);
    for v in &mut i.envelope {
        *v = b.u16()?;
    }
    (i.vibrato, i.tremolo) = (b.swing()?, b.swing()?);
    (i.arp, i.arp_speed, i.arp_groove) = (b.u16()?, b.u8()?, b.u8()?);
    i.flags1 = b.u8()?;
    i.transform_waves.copy_from_slice(b.take(5)?);
    (i.transform, i.phase, i.phase_kind) = (b.sweep()?, b.sweep()?, b.u16()?);
    (i.flags2, i.mix_wave) = (b.u8()?, b.u8()?);
    (i.mix, i.resonance) = (b.sweep()?, b.sweep()?);
    (i.boost, i.resonance_amp) = (b.u8()?, b.u8()?);
    i.filter = b.sweep()?;
    i.sharp = b.u16()? & 0xff != 0;
    i.window = Window { start: b.u16()?, repeat: b.u16()?, repeat_end: b.u16()?, length: b.u16()?, step: b.u16()?, wait: b.u16()?, delay: b.u16()?, turns: b.u16()? };
    Ok(i)
}

/// Runs of small differences, marked by a byte that the sample itself does not use.
/// Stops where the data does.
fn unpack(packed: &[u8], mark: u8, len: usize) -> Vec<i8> {
    let mut out = Vec::with_capacity(len);
    let _ = unpack_into(&mut out, packed, mark, len);
    out.truncate(len);
    out
}

fn unpack_into(out: &mut Vec<i8>, packed: &[u8], mark: u8, len: usize) -> Option<()> {
    let mut b = packed.iter().copied();
    while out.len() < len {
        let v = b.next()?;
        if v != mark {
            out.push(v as i8);
            continue;
        }
        let mut at = b.next()? as i8;
        let run = usize::from(b.next()?) << 8 | usize::from(b.next()?);
        out.push(at);
        let mut pair = 0;
        for k in 0..run {
            if k % 2 == 0 {
                pair = b.next()?;
            }
            let nibble = if k % 2 == 0 { pair >> 4 } else { pair & 15 };
            at = at.wrapping_add((nibble << 4) as i8 >> 4);
            out.push(at);
        }
    }
    Some(())
}

/// `after` is the rest of the file. The Amiga unpacks until the sample is full, wherever that takes it, and
/// some files have lost a few bytes or their end.
fn sample(b: &mut Bytes, after: &[u8], n: usize) -> Result<Sample, LoadError> {
    let (len, mark) = (b.u32()?, b.u8()?);
    b.u8()?;
    let name = b.text(32)?;
    let kind = b.u16()? as u8;
    let (at, length, repeat_at, repeat_length) = (b.u32()?, b.u16()?, b.u32()?, b.u16()?);
    let (fine_tune, semi_tone) = (b.i16()?, b.i16()?);
    if len > 1 << 24 {
        return Err(LoadError::BadSample(n));
    }
    let packed = std::mem::take(&mut b.rest);
    let mut data = if packed.len() == len { packed.iter().map(|&v| v as i8).collect() } else { unpack(&[packed, &after[..after.len().min(len)]].concat(), mark, len) };
    if data.is_empty() && len > 0 {
        return Err(LoadError::BadSample(n));
    }
    data.resize(len, 0);
    if len == 256 {
        data.iter_mut().for_each(|v| *v = (*v).max(-127));
        // Each octave is every second point of the one before.
        (0..OCTAVES - 256).for_each(|i| data.push(data[i * 2]));
    }
    // Places are addresses from when the song was saved.
    let repeat_start = repeat_at.checked_sub(at).filter(|&r| r < data.len()).unwrap_or(0);
    let most = |from: usize| ((data.len() - from) / 2).min(65_535) as u16;
    Ok(Sample { length: length.min(most(0)), repeat_length: repeat_length.min(most(repeat_start)), name, kind, repeat_start, fine_tune, semi_tone, data })
}

impl Song {
    pub fn load(data: &[u8]) -> Result<Self, LoadError> {
        let mut b = Bytes { rest: data.strip_prefix(b"MLEDMODL").ok_or(LoadError::NotMusicLine)?, what: "the header" };
        if !b.rest.starts_with(b"VERS") {
            let extra = b.u32()?;
            b.take(extra)?;
        }
        if b.take(4)? != b"VERS" {
            return Err(LoadError::NotMusicLine);
        }
        let version = b.u32()?;
        b.take(version)?;
        let mut song = Self {
            name: String::new(),
            author: String::new(),
            letter: Vec::new(),
            tunes: Vec::new(),
            parts: vec![None; 1024],
            arps: vec![None; 256],
            instruments: vec![Instrument::default()],
            samples: vec![Sample::default()],
        };
        while b.rest.len() >= 8 {
            if b.rest.starts_with(b"\0SMPL") {
                b.take(1)?;
            }
            let kind: [u8; 4] = b.take(4)?.try_into().unwrap_or_default();
            let size = b.u32()?;
            // Samples leave the first six bytes out of their size.
            let size = if &kind == b"SMPL" { size.saturating_add(6) } else { size };
            let what = match &kind {
                b"TUNE" => "a tune",
                b"PART" => "a part",
                b"ARPG" => "an arpeggio",
                b"INST" => "an instrument",
                b"SMPL" => "a sample",
                _ => "the file",
            };
            b.what = what;
            if &kind == b"TUNE" {
                // The Amiga goes by its contents rather than its size.
                song.tunes.extend(tune(&mut b)?);
                continue;
            }
            let size = if &kind == b"SMPL" { size.min(b.rest.len()) } else { size };
            let mut c = Bytes { rest: b.take(size)?, what };
            match &kind {
                b"PART" => {
                    let n = usize::from(c.u16()?);
                    if let Some(slot) = song.parts.get_mut(n) {
                        *slot = Some(part(&mut c)?);
                    }
                }
                b"ARPG" => {
                    let n = usize::from(c.u16()?);
                    if let Some(slot) = song.arps.get_mut(n) {
                        *slot = Some(arpeggio(c.rest));
                    }
                }
                b"INST" if song.instruments.len() < 256 => song.instruments.push(instrument(&mut c)?),
                b"SMPL" if song.samples.len() < 256 => {
                    let n = song.samples.len();
                    song.samples.push(sample(&mut c, b.rest, n)?);
                }
                b"INFO" => {
                    let mut lines = c.rest.split(|&v| v == 0);
                    song.name = lines.next().map(text).unwrap_or_default();
                    song.author = lines.next().map(text).unwrap_or_default();
                    // When it was made and how long it is, and then five lines for whatever there is to say.
                    let plain = |l: &[u8]| l.iter().map(|&c| char::from(c)).filter(|c| !c.is_control()).collect::<String>();
                    song.letter = lines.take(7).map(plain).collect();
                }
                _ => {}
            }
        }
        if song.tunes.is_empty() {
            return Err(LoadError::NoTune);
        }
        if song.name.is_empty() {
            song.name.clone_from(&song.tunes[0].name);
        }
        Ok(song)
    }

    /// Whether the voices are mixed in software, two to a channel.
    pub fn eight(&self, tune: usize) -> bool {
        self.tunes[tune.min(self.tunes.len() - 1)].eight
    }

    pub fn row(&self, part: u16, row: usize) -> Row {
        self.parts.get(usize::from(part)).and_then(|p| p.as_ref()).map(|p| p[row % ROWS]).unwrap_or_default()
    }

    pub fn arp(&self, n: u16, step: u8) -> Step {
        self.arps.get(usize::from(n)).and_then(|a| a.as_ref()).map(|a| a[usize::from(step) % ROWS]).unwrap_or_default()
    }

    pub fn parts(&self) -> usize {
        self.parts.iter().flatten().count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packed_samples_come_back() {
        // A plain byte, then a run of five: 10, +1, -2, +7, -8, +0.
        let packed = [5, 0x99, 10, 0, 5, 0x1e, 0x78, 0x00, 200];
        assert_eq!(unpack(&packed, 0x99, 8), [5, 10, 11, 9, 16, 8, 8, -56]);
        assert_eq!(unpack(&packed[..5], 0x99, 8), [5, 10]);
    }
}
