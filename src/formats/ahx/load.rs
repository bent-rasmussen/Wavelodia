use std::fmt;

const HEADER: usize = 22;
/// Header plus room for 256 playlist entries: jumps past the end must read zeros.
const INSTRUMENT_BYTES: usize = HEADER + 4 * 256;

#[derive(Debug, PartialEq, Eq)]
pub enum LoadError {
    NotAhx,
    UnsupportedRevision(u8),
    Truncated(&'static str),
    BadTrackLength(u8),
    NoPositions,
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAhx => write!(f, "not an AHX/THX module"),
            Self::UnsupportedRevision(r) => write!(f, "unsupported AHX revision {r}"),
            Self::Truncated(what) => write!(f, "file ends in the middle of the {what}"),
            Self::BadTrackLength(n) => write!(f, "track length {n} is outside 1..=64"),
            Self::NoPositions => write!(f, "song has no positions"),
        }
    }
}
impl std::error::Error for LoadError {}

/// Raw instrument bytes. Kept raw because playlist jumps can land in the header.
#[derive(Clone)]
pub struct Instrument(Box<[u8; INSTRUMENT_BYTES]>);

macro_rules! fields { ($($name:ident = $at:expr),* $(,)?) => { $(pub fn $name(&self) -> u8 { self.0[$at] })* } }

impl Instrument {
    fields! {
        volume = 0, filter_speed_wavelength = 1, a_frames = 2, a_volume = 3, d_frames = 4,
        d_volume = 5, s_frames = 6, r_frames = 7, r_volume = 8, filter_lower = 12,
        vibrato_delay = 13, vibrato_depth = 14, vibrato_speed = 15, square_lower = 16,
        square_upper = 17, square_speed = 18, filter_upper = 19, perf_speed = 20, perf_length = 21,
    }

    /// Playlist entry at a byte offset from the start of the instrument.
    pub fn entry(&self, at: usize) -> [u8; 4] {
        self.0.get(at..at + 4).map_or([0; 4], |b| [b[0], b[1], b[2], b[3]])
    }

    pub const FIRST_ENTRY: usize = HEADER;

    /// Whether its list takes a triangle, a sawtooth, a square and noise.
    pub fn waves(&self) -> [bool; 4] {
        let mut all = [false; 4];
        for n in 0..usize::from(self.perf_length()) {
            let e = self.entry(Self::FIRST_ENTRY + 4 * n);
            match e[0] << 1 & 6 | e[1] >> 7 {
                0 => {}
                wave => all[if wave > 4 { 0 } else { usize::from(wave) - 1 }] = true,
            }
        }
        all
    }

    /// What AHX plays for an instrument number that does not exist.
    pub fn empty() -> Self {
        let mut b = Box::new([0; INSTRUMENT_BYTES]);
        for (at, v) in [(1, 4 << 3), (2, 1), (4, 1), (6, 1), (7, 1), (12, 1), (16, 0x20), (17, 0x3f), (18, 1), (19, 0x1f), (20, 1)] {
            b[at] = v;
        }
        Self(b)
    }
}

pub struct Song {
    pub name: String,
    pub revision: u8,
    /// Replayer ticks are `(cia_period + 1) * 5` Paula clocks apart.
    pub cia_period: u16,
    pub positions: Vec<[(u8, i8); 4]>,
    pub restart: usize,
    pub track_length: usize,
    pub subsongs: Vec<u16>,
    tracks: Vec<[u8; 3]>,
    pub instruments: Vec<Instrument>,
    /// What these are called, which is where composers wrote to each other.
    pub names: Vec<String>,
}

struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize, what: &'static str) -> Result<&'a [u8], LoadError> {
        let (head, tail) = self.0.split_at_checked(n).ok_or(LoadError::Truncated(what))?;
        self.0 = tail;
        Ok(head)
    }
}

impl Song {
    pub fn load(data: &[u8]) -> Result<Self, LoadError> {
        if data.get(..3) != Some(b"THX") {
            return Err(LoadError::NotAhx);
        }
        let mut r = Reader(data);
        let h = r.take(14, "header")?;
        let revision = h[3];
        if revision > 1 {
            return Err(LoadError::UnsupportedRevision(revision));
        }
        let flags = u16::from_be_bytes([h[6], h[7]]);
        let positions_len = usize::from(flags & 0x3ff);
        let restart = usize::from(u16::from_be_bytes([h[8], h[9]]));
        let (track_length, highest, instruments_len, subsongs_len) = (h[10], h[11], h[12], h[13]);
        if !(1..=64).contains(&track_length) {
            return Err(LoadError::BadTrackLength(track_length));
        }
        if positions_len == 0 {
            return Err(LoadError::NoPositions);
        }
        let track_length = usize::from(track_length);

        let subsongs = r.take(usize::from(subsongs_len) * 2, "subsong table")?;
        let subsongs = subsongs.chunks_exact(2).map(|b| u16::from_be_bytes([b[0], b[1]])).collect();
        let positions = r.take(positions_len * 8, "position list")?;
        let positions = positions.chunks_exact(8).map(|b| std::array::from_fn(|i| (b[i * 2], b[i * 2 + 1] as i8))).collect();

        let mut tracks = vec![[0u8; 3]; (usize::from(highest) + 1) * 64];
        let first_is_empty = flags & 0x8000 != 0;
        for t in usize::from(first_is_empty)..=usize::from(highest) {
            let steps = r.take(track_length * 3, "tracks")?;
            for (dst, s) in tracks[t * 64..].iter_mut().zip(steps.chunks_exact(3)) {
                *dst = [s[0], s[1], s[2]];
            }
        }

        let mut instruments = Vec::new();
        for _ in 0..instruments_len {
            let header = r.take(HEADER, "instruments")?;
            let list = r.take(usize::from(header[21]) * 4, "instruments")?;
            let mut b = Box::new([0; INSTRUMENT_BYTES]);
            b[..HEADER].copy_from_slice(header);
            b[HEADER..HEADER + list.len()].copy_from_slice(list);
            instruments.push(Instrument(b));
        }
        let mut names = r.0.split(|&b| b == 0).map(|n| n.iter().map(|&b| char::from(b)).collect::<String>());
        let name = names.next().unwrap_or_default();
        let names = names.take(instruments.len()).collect();

        if revision == 0 {
            strip_filter_commands(&mut tracks, &mut instruments);
        }
        Ok(Self {
            name,
            revision,
            cia_period: [14209, 7104, 4736, 3552][usize::from(flags >> 13 & 3)],
            restart: if restart < positions_len { restart } else { 0 },
            positions,
            track_length,
            subsongs,
            tracks,
            instruments,
            names,
        })
    }

    /// A step's three bytes; tracks that do not exist are empty.
    pub fn step(&self, track: u8, row: usize) -> [u8; 3] {
        self.tracks.get(usize::from(track) * 64 + row).copied().unwrap_or_default()
    }

    /// Paula clocks between replayer ticks.
    pub fn tick_clocks(&self) -> u64 {
        (u64::from(self.cia_period) + 1) * 5
    }
}

/// Revision 0 had no filter, so its songs may hold junk in those commands.
fn strip_filter_commands(tracks: &mut [[u8; 3]], instruments: &mut [Instrument]) {
    for s in tracks.iter_mut().filter(|s| s[1] & 15 == 4) {
        s[1] &= 0xf0;
        s[2] = 0;
    }
    for ins in instruments {
        let len = usize::from(ins.perf_length());
        for e in ins.0[HEADER..].chunks_exact_mut(4).take(len) {
            if matches!(e[0] >> 2 & 7, 0 | 4) {
                e[2] = 0;
            }
            if matches!(e[0] >> 5, 0 | 4) {
                e[3] = 0;
            }
        }
    }
}
