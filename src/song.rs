//! A song in any of the formats we play.
use crate::engine::Mode;
use crate::formats::{ahx, aon, audio, fc, it, ml, pt, s3m, tfmx, xm};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub enum Song {
    Ahx(ahx::Song),
    Aon(aon::Song),
    Ml(ml::Song),
    Fc(fc::Song),
    Tfmx(Box<tfmx::Song>),
    Pt(Arc<pt::Song>),
    It(Arc<it::Song>),
    Xm(Arc<xm::Song>),
    S3m(Arc<s3m::Song>),
    Audio(audio::Song),
}

/// Some songs come as two files, one with the music and one with its sounds. This is the other one, if there is one.
pub fn companion(song: &Path) -> Option<Vec<u8>> {
    if let Some(found) = sounds_of(song) {
        return std::fs::read(found).ok();
    }
    // The sounds StarTrekker and Audio Sculpture make themselves: "song.mod" and "song.mod.nt".
    let more = |kind: &str| std::fs::read(song.with_file_name([song.file_name()?, kind.as_ref()].into_iter().collect::<std::ffi::OsString>())).ok();
    [".nt", ".NT", ".as", ".AS"].into_iter().filter(|_| typed(&song.file_name().unwrap_or_default().to_string_lossy()).is_some_and(|t| t.1 == "MOD")).find_map(more)
}

/// Where the sounds of a song lie that has them in a file of their own. Without that it makes no sound at all.
pub fn sounds_of(song: &Path) -> Option<PathBuf> {
    // Bytes, for names from an Amiga are not always proper text on Linux.
    let name = song.file_name()?.as_encoded_bytes();
    let end = |n: usize| name.len().checked_sub(n);
    let pairs = [("mdat.", "smpl.", Some(0)), (".mdat", ".smpl", end(5)), (".tfx", ".sam", end(4))];
    let fits = |from: &str, at: usize| name[at..].get(..from.len()).is_some_and(|n| n.eq_ignore_ascii_case(from.as_bytes()));
    let (new, at) = pairs.into_iter().find_map(|(from, to, at)| Some((to, at.filter(|at| fits(from, *at))?)))?;
    let mut wanted = name.to_vec();
    for (b, new) in wanted[at..].iter_mut().zip(new.bytes()) {
        *b = if b.is_ascii_uppercase() { new.to_ascii_uppercase() } else { new };
    }
    if let Some(found) = std::str::from_utf8(&wanted).ok().map(|n| song.with_file_name(n)).filter(|p| p.is_file()) {
        return Some(found);
    }
    // Where capital letters count, the two may not agree about them. The one most like it is the one.
    let folder = song.parent().filter(|f| !f.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let like = |n: &[u8]| n.iter().zip(&wanted).filter(|(a, b)| a == b).count();
    let all = std::fs::read_dir(folder).ok()?.flatten().filter(|e| e.file_name().as_encoded_bytes().eq_ignore_ascii_case(&wanted));
    all.max_by_key(|e| like(e.file_name().as_encoded_bytes())).map(|e| e.path())
}

/// So much of a file tells which format it is.
/// Three frames of an MP3 fit in it.
pub const HEAD: usize = 4500;

/// A name without its type, and the format that type stands for. Amiga files often carry it in front: "aon.songname".
pub fn typed(name: &str) -> Option<(&str, &'static str)> {
    let format = |kind: &str| match kind.to_ascii_lowercase().as_str() {
        "ahx" | "thx" => Some("AHX"),
        "aon" | "aon4" | "aon8" => Some("AON"),
        "ml" => Some("ML"),
        "fc" | "fc14" | "fc13" | "fc3" | "fc4" | "smod" => Some("FC"),
        "mdat" | "tfx" | "tfmx" => Some("TFMX"),
        "mod" => Some("MOD"),
        "it" => Some("IT"),
        "xm" => Some("XM"),
        "s3m" => Some("S3M"),
        "wav" | "wave" => Some("WAV"),
        "flac" => Some("FLAC"),
        "mp3" => Some("MP3"),
        "ogg" | "oga" => Some("OGG"),
        _ => None,
    };
    name.rsplit_once('.').and_then(|(n, kind)| Some((n, format(kind)?))).or_else(|| name.split_once('.').and_then(|(kind, n)| Some((n, format(kind)?))))
}

/// What a song without a name of its own is called.
pub fn title(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    typed(&name).map_or_else(|| path.file_stem().unwrap_or_default().to_string_lossy().into_owned(), |t| t.0.to_owned())
}

impl Song {
    /// Reads a song from its file, and from the one next to it if it has two.
    pub fn open(path: &Path) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        use std::io::Read;
        let mut head = Vec::with_capacity(HEAD);
        std::fs::File::open(path)?.take(HEAD as u64).read_to_end(&mut head)?;
        // Recordings are long, and stay where they are.
        if let Some(kind) = Self::kind(&head).filter(|k| audio::KINDS.contains(k)) {
            return Ok(Self::Audio(audio::Song::open(path, kind)?));
        }
        Self::load_with(&std::fs::read(path)?, companion(path).as_deref())
    }

    pub fn load(data: &[u8]) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        Self::load_with(data, None)
    }

    pub fn load_with(data: &[u8], companion: Option<&[u8]>) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        match Self::kind(data) {
            Some("AHX") => Ok(Self::Ahx(ahx::Song::load(data)?)),
            Some("AON") => Ok(Self::Aon(aon::Song::load(data)?)),
            Some("ML") => Ok(Self::Ml(ml::Song::load(data)?)),
            Some("FC") => Ok(Self::Fc(fc::Song::load(data)?)),
            Some("TFMX") => Ok(Self::Tfmx(Box::new(tfmx::Song::load(data, companion)?))),
            Some("MOD") if pt::is_song(data) || !xm::is_mod(data) => Ok(Self::Pt(Arc::new(pt::Song::load(data, companion)?))),
            Some("XM" | "MOD") => Ok(Self::Xm(Arc::new(xm::Song::load(data)?))),
            Some("IT") => Ok(Self::It(Arc::new(it::Song::load(data)?))),
            Some("S3M") => Ok(Self::S3m(Arc::new(s3m::Song::load(data)?))),
            Some(kind) if audio::KINDS.contains(&kind) => Ok(Self::Audio(audio::Song::load(data, kind)?)),
            _ => Err("not a song in any of the formats we play".into()),
        }
    }

    /// The format, told from the first `HEAD` bytes of a file. What the file is called does not matter.
    pub fn kind(head: &[u8]) -> Option<&'static str> {
        if let Some(kind) = audio::kind(head) {
            return Some(kind);
        }
        match head {
            [b'T', b'H', b'X', 0 | 1, ..] => Some("AHX"),
            [b'A', b'O', b'N', b'4' | b'8', ..] => Some("AON"),
            [b'M', b'L', b'E', b'D', b'M', b'O', b'D', b'L', ..] => Some("ML"),
            [b'F', b'C', b'1', b'3' | b'4', ..] | [b'S', b'M', b'O', b'D', ..] => Some("FC"),
            [b'T', b'F', b'H', b'D', ..] => Some("TFMX"),
            _ if it::is_song(head) => Some("IT"),
            _ if xm::is_song(head) => Some("XM"),
            _ if s3m::is_song(head) => Some("S3M"),
            _ if tfmx::is_song(head) => Some("TFMX"),
            _ if pt::is_song(head) || xm::is_mod(head) => Some("MOD"),
            // The oldest modules have no sign, so everything else comes first.
            _ => audio::kind_at_last(head).or_else(|| pt::is_old(head).then_some("MOD")),
        }
    }

    /// Empty if the format has no room for one.
    pub fn name(&self) -> &str {
        match self {
            Self::Ahx(s) => &s.name,
            Self::Aon(s) => &s.name,
            Self::Ml(s) => &s.name,
            Self::Pt(s) => &s.name,
            Self::It(s) => &s.name,
            Self::Xm(s) => &s.name,
            Self::S3m(s) => &s.name,
            Self::Audio(s) => &s.name,
            Self::Fc(_) | Self::Tfmx(_) => "",
        }
    }

    /// Some MusicLine songs have tunes of both kinds, so this and more depends on the tune.
    pub fn format(&self, subsong: usize) -> &str {
        match self {
            Self::Ahx(_) => "AHX",
            Self::Aon(s) if s.channels == 8 => "Art of Noise, 8 voices",
            Self::Aon(_) => "Art of Noise, 4 voices",
            Self::Ml(s) if s.eight(subsong) => "MusicLine, 8 voices",
            Self::Ml(_) => "MusicLine, 4 voices",
            Self::Fc(s) if s.old => "Future Composer 1.3",
            Self::Fc(_) => "Future Composer 1.4",
            Self::Tfmx(s) => match s.kind {
                tfmx::Kind::Old => "TFMX 1.5",
                tfmx::Kind::Pro => "TFMX Pro",
                tfmx::Kind::Seven => "TFMX, 7 voices",
                tfmx::Kind::Atari => "TFMX, Atari ST",
            },
            Self::Pt(s) => match s.made_with {
                pt::Tracker::ProTracker => "ProTracker",
                pt::Tracker::NoiseTracker => "NoiseTracker",
                pt::Tracker::StarTrekker => "StarTrekker",
                pt::Tracker::Other => "MOD, 4 voices",
                pt::Tracker::Ultimate => "Ultimate SoundTracker",
                pt::Tracker::Early => "SoundTracker II to VI",
                pt::Tracker::Ninth => "SoundTracker IX",
                pt::Tracker::Master => "Master SoundTracker",
                pt::Tracker::Second => "SoundTracker 2",
            },
            Self::It(s) => s.tracker(),
            Self::Xm(s) => s.tracker(),
            Self::S3m(s) => s.tracker(),
            Self::Audio(s) => &s.text,
        }
    }

    pub fn channels(&self, subsong: usize) -> usize {
        match self {
            Self::Tfmx(s) if s.kind == tfmx::Kind::Seven => 7,
            Self::Tfmx(s) if s.kind == tfmx::Kind::Atari => 3,
            Self::Ahx(_) | Self::Fc(_) | Self::Tfmx(_) | Self::Pt(_) => 4,
            Self::Aon(s) => s.channels,
            Self::It(s) => s.hosts,
            Self::Xm(s) => s.channels,
            Self::S3m(s) => s.channels(),
            // Left and right.
            Self::Audio(_) => 2,
            Self::Ml(s) => if s.eight(subsong) { 8 } else { 4 },
        }
    }

    pub fn subsongs(&self) -> usize {
        match self {
            Self::Ahx(s) => s.subsongs.len(),
            Self::Aon(_) | Self::Fc(_) | Self::Pt(_) | Self::It(_) | Self::Xm(_) | Self::S3m(_) | Self::Audio(_) => 0,
            Self::Ml(s) => s.tunes.len() - 1,
            Self::Tfmx(s) => s.tunes.len() - 1,
        }
    }

    /// The tunes one can choose between, with their names if they have any. Leaves out those that are no
    /// more than a line of text or begin where another one does.
    pub fn tunes(&self) -> Vec<(usize, String)> {
        match self {
            Self::Ahx(s) => {
                let mut from = vec![0];
                let more = s.subsongs.iter().enumerate().filter(|&(_, &p)| {
                    let new = usize::from(p) < s.positions.len() && !from.contains(&p);
                    from.push(p);
                    new
                });
                std::iter::once((0, String::new())).chain(more.map(|(i, _)| (i + 1, String::new()))).collect()
            }
            Self::Aon(_) | Self::Fc(_) | Self::Pt(_) | Self::It(_) | Self::Xm(_) | Self::S3m(_) | Self::Audio(_) => vec![(0, String::new())],
            Self::Tfmx(s) => (0..s.tunes.len()).map(|n| (n, String::new())).collect(),
            Self::Ml(s) => s.tunes.iter().enumerate().filter(|(_, t)| !t.tracks.is_empty()).map(|(i, t)| (i, t.name.trim()))
                // What the editor calls a tune that nobody gave a name.
                .map(|(i, n)| (i, if n.eq_ignore_ascii_case("untitled") { "" } else { n }.to_owned())).collect(),
        }
    }

    /// How loud the song wants a voice at full volume, if it is not for the Amiga to say.
    pub fn level(&self) -> Option<f32> {
        match self {
            Self::It(s) => Some(f32::from(s.mix) / 128.0),
            Self::Xm(_) => Some(xm::LEVEL),
            Self::S3m(s) => Some(s3m::level(s)),
            _ if self.atari() => Some(tfmx::ATARI_LEVEL),
            _ => None,
        }
    }

    /// Whether it is for the Atari ST and not for the Amiga.
    pub fn atari(&self) -> bool {
        matches!(self, Self::Tfmx(s) if s.kind == tfmx::Kind::Atari)
    }

    /// Where the Amiga puts each voice: -1 left, 1 right. Trackers for the PC have many voices, and move them.
    pub fn sides(&self, subsong: usize) -> &'static [f32] {
        match self {
            Self::It(_) | Self::Xm(_) | Self::S3m(_) => &[0.0; it::VOICES],
            Self::Audio(_) => &[-1.0, 1.0],
            _ if self.atari() => &[0.0; tfmx::ATARI_VOICES],
            Self::Ml(s) if s.eight(subsong) => &[-1.0, 1.0, 1.0, -1.0, -1.0, 1.0, 1.0, -1.0],
            Self::Tfmx(s) if s.kind == tfmx::Kind::Seven => &[-1.0, 1.0, 1.0, -1.0, -1.0, -1.0, -1.0],
            _ if self.channels(subsong) == 8 => &[-1.0, -1.0, 1.0, 1.0, 1.0, 1.0, -1.0, -1.0],
            _ => &[-1.0, 1.0, 1.0, -1.0],
        }
    }

    /// Who made it, if it says so.
    pub fn author(&self) -> &str {
        match self {
            Self::Aon(s) => &s.author,
            Self::Ml(s) => &s.author,
            Self::Audio(s) => &s.author,
            _ => "",
        }
    }

    /// How many times faster it goes in a mode than in `Original`.
    pub fn faster(&self, mode: Mode) -> f64 {
        match self {
            Self::S3m(s) if mode != Mode::Original => s3m::slower(s),
            _ => 1.0,
        }
    }

    /// What its samples are called, and its message if it has one.
    pub fn words(&self) -> Vec<&str> {
        match self {
            Self::Pt(s) => s.words.iter().map(|w| &**w).collect(),
            Self::It(s) => s.instruments.iter().map(|i| &*i.name).chain(s.samples.iter().map(|i| &*i.name)).chain([&*s.message]).collect(),
            Self::Xm(s) => s.instruments.iter().flatten().flat_map(|i| [&*i.name].into_iter().chain(i.samples.iter().map(|s| &*s.name))).collect(),
            Self::S3m(s) => s.instruments.iter().map(|i| &*i.name).collect(),
            Self::Ahx(_) | Self::Aon(_) | Self::Ml(_) | Self::Fc(_) | Self::Tfmx(_) | Self::Audio(_) => Vec::new(),
        }
    }

    /// Which number an instrument has in the song and what it is called there, by `Note::who`. Some formats have no names,
    /// and TFMX has no numbers either: there it is told by where its sample lies.
    pub fn instrument(&self, who: u32) -> (String, &str) {
        let n = who as usize;
        let before = n.wrapping_sub(1);
        let name = match self {
            Self::Pt(s) => match s.number(before) {
                Some(i) => return (format!("{:02}", i + 1), s.words.get(i).map_or("", |w| w.trim())),
                None => "",
            },
            // Its instruments are counted from nought, and that one is empty.
            Self::Xm(s) => return (format!("{before:02}"), s.instruments.get(before).and_then(Option::as_ref).map_or("", |i| i.name.trim())),
            Self::It(s) => s.samples.get(before).map_or("", |s| &s.name),
            Self::S3m(s) => s.instruments.get(before).map_or("", |i| &i.name),
            Self::Ml(s) => s.instruments.get(n).map_or("", |i| &i.name),
            Self::Tfmx(_) => return (format!("${before:05X}"), ""),
            Self::Fc(s) => return (format!("{:02}", s.number(who)), ""),
            Self::Ahx(_) | Self::Aon(_) | Self::Audio(_) => "",
        };
        (format!("{n:02}"), name.trim())
    }

    /// How many of its samples are ready to be played in the mode that was asked for last, and how many these are.
    pub fn prepared(&self) -> [usize; 2] {
        match self {
            Self::Pt(s) => s.restored.progress(),
            Self::Tfmx(s) => s.restored.progress(),
            Self::It(s) => s.ready.progress(),
            Self::S3m(s) => s.ready.progress(),
            Self::Xm(s) => s.ready.progress(),
            _ => [0; 2],
        }
    }

    /// The sample rate of a recording, if a file can have the same.
    pub fn rate(&self) -> Option<u32> {
        if let Self::Audio(s) = self { Some(s.rate).filter(|r| (8_000..=192_000).contains(r)) } else { None }
    }

    /// Whether this is sound that was finished elsewhere, without voices to work on.
    pub fn recorded(&self) -> bool {
        matches!(self, Self::Audio(_))
    }

    pub fn describe(&self) -> String {
        match self {
            Self::Audio(s) => if s.author.is_empty() { s.text.clone() } else { format!("{} by {}", s.text, s.author) },
            Self::Ahx(s) => format!("AHX revision {}, {} positions of {} rows, {} instruments, {} subsongs", s.revision, s.positions.len(), s.track_length, s.instruments.len(), s.subsongs.len()),
            Self::Ml(s) => format!("{} by {}, {} tunes, {} parts, {} instruments, {} samples", self.format(0), if s.author.is_empty() { "unknown" } else { &s.author }, s.tunes.len(), s.parts(), s.instruments.len() - 1, s.samples.len() - 1),
            Self::Fc(s) => format!("{}, {} positions, {} samples", self.format(0), s.positions, s.samples()),
            Self::Tfmx(s) => format!("{}, {} tunes, {} bytes of samples", self.format(0), s.tunes.len(), s.samples.len()),
            Self::It(s) => format!("{}, {} channels, {} positions, {} patterns, {} instruments, {} samples", self.format(0), s.hosts, s.positions(), s.counts[2], s.counts[0], s.sounds()),
            Self::Xm(s) => format!("{}, {} channels, {} positions, {} patterns, {} instruments, {} samples", self.format(0), s.channels, s.length, s.patterns.len(), s.instruments.iter().skip(1).flatten().count(), s.sounds().count()),
            Self::S3m(s) => format!("{} for {}, {} channels, {} positions, {} patterns, {} samples, {} instruments for the synthesizer", self.format(0), s.card(), s.channels(), s.positions(), s.patterns.len(), s.count(|k| *k == s3m::Kind::Sample), s.count(|k| matches!(k, s3m::Kind::Fm(_)))),
            Self::Pt(s) => {
                let made = if s.made() > 0 { format!(", {} sounds of its own", s.made()) } else { String::new() };
                format!("{}, {} positions, {} patterns, {} samples{made}", self.format(0), s.positions(), s.patterns(), s.samples())
            }
            Self::Aon(s) => format!("{} by {}, {} positions, {} instruments, {} waves", self.format(0), if s.author.is_empty() { "unknown" } else { &s.author }, s.positions.len(), s.instruments.len(), s.waves.len() - 1),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Copied from an Amiga, the two halves of a TFMX song do not always agree about capital letters.
    #[test]
    fn the_other_half_is_found() {
        let folder = std::env::temp_dir().join(format!("wavelodia-pairs-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        for (song, other) in [("mdat.one", "smpl.one"), ("MDAT.TWO", "SMPL.TWO"), ("mdat.Three", "SMPL.three"), ("four.tfx", "four.SAM"), ("Five.mdat", "five.smpl"), ("seven.mod", "seven.mod.nt"), ("mod.eight", "mod.eight.AS")] {
            std::fs::write(folder.join(other), other).unwrap();
            assert_eq!(companion(&folder.join(song)).as_deref(), Some(other.as_bytes()), "{song}");
        }
        assert_eq!(companion(&folder.join("mdat.six")), None);
        assert_eq!(companion(&folder.join("one.mod")), None);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
