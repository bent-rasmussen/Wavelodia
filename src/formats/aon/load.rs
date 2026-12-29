use std::fmt;

#[derive(Debug, PartialEq, Eq)]
pub enum LoadError {
    NotAon,
    Truncated(String),
    Missing(&'static str),
    BadInstrument(usize),
    BadPattern(u8),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAon => write!(f, "not an Art of Noise module"),
            Self::Truncated(chunk) => write!(f, "file ends in the middle of {chunk}"),
            Self::Missing(chunk) => write!(f, "no {chunk} chunk"),
            Self::BadInstrument(n) => write!(f, "instrument {n} is of an unknown type"),
            Self::BadPattern(n) => write!(f, "pattern {n} does not exist"),
        }
    }
}
impl std::error::Error for LoadError {}

#[derive(Clone, Copy, Default)]
pub struct Cell {
    pub note: u8,
    pub instrument: u8,
    pub arpeggio: u8,
    pub effect: u8,
    pub arg: u8,
}

#[derive(Clone, Copy)]
pub enum Kind {
    /// Offsets and lengths in words.
    Sample { start: u32, length: u32, loop_start: u32, loop_length: u32 },
    Synth(Synth),
}

#[derive(Clone, Copy)]
pub struct Synth {
    /// One cycle, in words.
    pub length: u8,
    pub vib_param: u8,
    pub vib_delay: u8,
    pub vib_wave: u8,
    pub wave_speed: u8,
    pub wave_length: u8,
    pub loop_start: u8,
    pub loop_length: u8,
    /// 0 forwards, 1 backwards, 2 back and forth.
    pub loop_control: u8,
}

#[derive(Clone, Copy)]
pub struct Instrument {
    pub kind: Kind,
    pub volume: u8,
    pub fine_tune: u8,
    pub wave: usize,
    pub envelope_start: u8,
    pub envelope_add: u8,
    pub envelope_end: u8,
    pub envelope_sub: u8,
}

pub struct Song {
    pub name: String,
    pub author: String,
    pub channels: usize,
    pub positions: Vec<u8>,
    pub restart: usize,
    pub arpeggios: [[u8; 4]; 16],
    cells: Vec<Cell>,
    pub instruments: Vec<Instrument>,
    /// What these are called, if the song says so.
    pub names: Vec<String>,
    /// What the composer has written, line by line.
    pub remark: Vec<String>,
    /// The last one is not from the song: a silent word, which sounds without a loop end in.
    pub waves: Vec<Vec<i8>>,
    /// How far it is from the start of each wave to the end of the last. They lie in a row in the Amiga's
    /// memory, and a sound that runs past the end of its wave goes on into the next.
    pub room: Vec<usize>,
    /// The byte in front of the first wave if that one lies at an odd address. The sound chip only starts
    /// at even ones.
    pub before: Option<i8>,
}

pub const ROWS: usize = 64;

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

fn text(b: &[u8]) -> String {
    b.iter().take_while(|&&c| c != 0).map(|&c| char::from(c)).collect::<String>().trim().to_owned()
}

/// All lines of a text, as they are. Rubbish behind its end is left out.
fn lines(b: &[u8]) -> Vec<String> {
    let all: String = b.iter().take_while(|&&c| c != 0).map(|&c| char::from(c)).collect();
    all.split(['\n', '\r']).map(|l| l.trim_end().to_owned()).collect()
}

impl Song {
    pub fn load(data: &[u8]) -> Result<Self, LoadError> {
        let channels = match data.get(..4) {
            Some(b"AON4") => 4,
            Some(b"AON8") => 8,
            _ => return Err(LoadError::NotAon),
        };
        let find = |name: &'static str| -> Result<&[u8], LoadError> {
            let mut rest = data.get(46..).unwrap_or_default();
            while rest.len() >= 8 {
                let size = u32_at(rest, 4) as usize;
                let body = &rest[8..];
                let truncated = || LoadError::Truncated(String::from_utf8_lossy(&rest[..4]).into_owned());
                let (chunk, tail) = body.split_at_checked(size).ok_or_else(truncated)?;
                if &rest[..4] == name.as_bytes() {
                    return Ok(chunk);
                }
                rest = tail;
            }
            Err(LoadError::Missing(name))
        };
        let short = |name: &str| LoadError::Truncated(name.into());

        let info = find("INFO")?;
        let &[_, position_count, restart, ..] = info else { return Err(short("INFO")) };
        let positions = find("PLST")?.get(..usize::from(position_count)).ok_or_else(|| short("PLST"))?.to_vec();
        if positions.is_empty() {
            return Err(LoadError::Missing("PLST"));
        }
        let arps = find("ARPG")?.get(..64).ok_or_else(|| short("ARPG"))?;
        let arpeggios = std::array::from_fn(|i| std::array::from_fn(|k| arps[i * 4 + k]));

        let cells: Vec<Cell> = find("PATT")?
            .chunks_exact(4)
            .map(|b| Cell { note: b[0] & 63, instrument: b[1] & 63, arpeggio: b[2] >> 6 << 2 | b[1] >> 6, effect: b[2] & 63, arg: b[3] })
            .collect();
        if let Some(&bad) = positions.iter().find(|&&p| (usize::from(p) + 1) * ROWS * channels > cells.len()) {
            return Err(LoadError::BadPattern(bad));
        }

        let instruments: Vec<Instrument> = find("INST")?
            .chunks_exact(32)
            .enumerate()
            .map(|(n, b)| {
                let kind = match b[0] {
                    0 => Kind::Sample { start: u32_at(b, 4), length: u32_at(b, 8), loop_start: u32_at(b, 12), loop_length: u32_at(b, 16) },
                    1 => Kind::Synth(Synth {
                        length: b[4],
                        vib_param: b[10],
                        vib_delay: b[11],
                        vib_wave: b[12],
                        wave_speed: b[13],
                        wave_length: b[14],
                        loop_start: b[15],
                        loop_length: b[16],
                        loop_control: b[17],
                    }),
                    _ => return Err(LoadError::BadInstrument(n + 1)),
                };
                Ok(Instrument {
                    kind,
                    volume: b[1],
                    fine_tune: b[2] & 15,
                    wave: usize::from(b[3]),
                    envelope_start: b[28],
                    envelope_add: b[29],
                    envelope_end: b[30],
                    envelope_sub: b[31],
                })
            })
            .collect::<Result<_, _>>()?;

        let mut rest = find("WAVE")?;
        let at = rest.as_ptr() as usize - data.as_ptr() as usize;
        let before = (at % 2 == 1).then(|| data[at - 1] as i8);
        let mut waves: Vec<Vec<i8>> = Vec::new();
        for len in find("WLEN")?.chunks_exact(4).map(|b| u32_at(b, 0) as usize) {
            let (wave, tail) = rest.split_at_checked(len).ok_or_else(|| short("WAVE"))?;
            waves.push(wave.iter().map(|&b| b as i8).collect());
            rest = tail;
        }
        waves.push(vec![0; 2]);
        let mut room: Vec<usize> = waves.iter().rev().scan(0, |all, w| { *all += w.len(); Some(*all) }).collect();
        room.reverse();
        Ok(Self {
            name: find("NAME").map(text).unwrap_or_default(),
            author: find("AUTH").map(text).unwrap_or_default(),
            channels,
            restart: if restart < position_count { usize::from(restart) } else { 0 },
            positions,
            arpeggios,
            cells,
            names: find("INAM").map(|b| b.chunks_exact(32).take(instruments.len()).map(text).collect()).unwrap_or_default(),
            remark: find("RMRK").map(lines).unwrap_or_default(),
            instruments,
            waves,
            room,
            before,
        })
    }

    pub fn cell(&self, pattern: u8, row: usize, channel: usize) -> Cell {
        self.cells.get((usize::from(pattern) * ROWS + row) * self.channels + channel).copied().unwrap_or_default()
    }
}
