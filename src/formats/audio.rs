//! Finished recordings: WAV, FLAC, MP3 and OGG Vorbis. Symphonia takes them apart; this keeps count of every
//! frame, so that a recording can be entered anywhere and still be the same to the last bit.
use std::io::{Cursor, Read, Seek, SeekFrom};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use symphonia::core::audio::{Channels, Position};
use symphonia::core::codecs::CodecParameters;
use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia::core::errors::Error as Fault;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::{MetadataOptions, StandardTag};
use symphonia::core::packet::Packet;
use symphonia::core::units::Timestamp;

type Error = Box<dyn std::error::Error + Send + Sync>;

/// Rates that make sense; anything else is a damaged file.
const RATES: std::ops::RangeInclusive<u32> = 1_000..=1_536_000;
/// Longer than this, in seconds, nothing is.
const LONGEST: u64 = 7 * 24 * 3600;

/// Where the bytes are. A file is read as it plays, for an hour of music is too much to keep.
enum Source {
    File(PathBuf),
    Memory(Arc<[u8]>),
}

pub struct Song {
    source: Source,
    /// "WAV", "FLAC", "MP3" or "OGG".
    pub kind: &'static str,
    pub name: String,
    pub author: String,
    /// What it is, in words.
    pub text: String,
    pub rate: u32,
    pub channels: usize,
    pub frames: u64,
    /// Whether the way it is stored throws something away.
    pub lossy: bool,
    /// Whether one can go straight to a place in it.
    direct: bool,
    /// The number that the first frame of an OGG has, if it was taken from the middle of something that went on for long.
    first: i64,
    /// What a file should have said at the front, and where.
    mended: Vec<(u64, [u8; 4])>,
}

pub const KINDS: [&str; 4] = ["WAV", "FLAC", "MP3", "OGG"];

/// Which of these a file is, told from its beginning.
pub fn kind(head: &[u8]) -> Option<&'static str> {
    match head {
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'A', b'V', b'E', ..] => Some("WAV"),
        [b'f', b'L', b'a', b'C', ..] => Some("FLAC"),
        [b'O', b'g', b'g', b'S', 0, ..] => Some("OGG"),
        _ => None,
    }
}

/// The same for what is less certain, and so has to be asked about last.
pub fn kind_at_last(head: &[u8]) -> Option<&'static str> {
    if let [b'I', b'D', b'3', 2..=4, _, _, a, b, c, d, ..] = *head {
        if [a, b, c, d].iter().all(|v| *v < 128) {
            let len = [a, b, c, d].iter().fold(0, |n, v| n << 7 | usize::from(*v));
            return Some(if head.get(len + 10..).and_then(kind) == Some("FLAC") { "FLAC" } else { "MP3" });
        }
    }
    let from = head.iter().position(|b| *b != 0)?;
    let mut rest = &head[from..];
    let mut first = None;
    // One frame may be chance, but not one after another.
    for _ in 0..3 {
        let Some((len, like)) = mpeg_frame(rest) else { return None };
        if *first.get_or_insert(like) != like {
            return None;
        }
        match rest.get(len..) {
            Some(r) if r.len() >= 4 => rest = r,
            _ => break,
        }
    }
    (rest.len() < head.len() - from).then_some("MP3")
}

/// The length of the MP3 frame that begins here, and what all frames of a file have in common.
fn mpeg_frame(x: &[u8]) -> Option<(usize, [u8; 2])> {
    let [0xff, b, c, _, ..] = *x else { return None };
    let (version, layer, bits, rate) = (b >> 3 & 3, b >> 1 & 3, usize::from(c >> 4), usize::from(c >> 2 & 3));
    if b >> 5 != 7 || version == 1 || layer != 1 || bits == 0 || bits == 15 || rate == 3 {
        return None;
    }
    let one = version == 3;
    let kbps = if one { [0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320] } else { [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160] }[bits];
    let hz = [44_100, 48_000, 32_000][rate] >> match version { 3 => 0, 2 => 1, _ => 2 };
    let padding = usize::from(c >> 1 & 1);
    Some((if one { 144_000 } else { 72_000 } * kbps / hz + padding, [b & 0xfe, c & 0x0c]))
}

impl Song {
    pub fn open(path: &Path, kind: &'static str) -> Result<Self, Error> {
        Self::examine(Source::File(path.into()), kind)
    }

    pub fn load(data: &[u8], kind: &'static str) -> Result<Self, Error> {
        Self::examine(Source::Memory(data.into()), kind)
    }

    fn examine(source: Source, kind: &'static str) -> Result<Self, Error> {
        let mut song = Self { source, kind, name: String::new(), author: String::new(), text: String::new(), rate: 0, channels: 0, frames: 0, lossy: false, direct: true, first: 0, mended: Vec::new() };
        // A decoder we did not write must not take the program down with it.
        let r = catch_unwind(AssertUnwindSafe(|| song.look()));
        r.map_err(|_| "this file is damaged")??;
        Ok(song)
    }

    fn look(&mut self) -> Result<(), Error> {
        self.mended = match self.kind {
            "FLAC" => mend(&mut *self.stream()?),
            "WAV" => mend_wav(&mut *self.stream()?).unwrap_or_default(),
            _ => Vec::new(),
        };
        let bytes = self.stream()?.byte_len();
        let mut p = Parts::open(self)?;
        let track = p.format.tracks().iter().find(|t| t.id == p.track).ok_or("no sound in this file")?.clone();
        let Some(CodecParameters::Audio(codec)) = &track.codec_params else { return Err("no sound in this file".into()) };
        self.rate = codec.sample_rate.filter(|r| RATES.contains(r)).ok_or("this file does not say how fast it goes")?;
        self.channels = codec.channels.as_ref().map_or(0, Channels::count);
        let (short, bits) = (p.decoder.codec_info().short_name, codec.bits_per_sample.or(codec.bits_per_coded_sample));
        self.lossy = matches!(short, "mp3" | "vorbis");
        // Symphonia counts the blocks of this one wrongly when it looks for a place.
        // And in an MP3 made of several it counts a frame too many for each.
        self.direct = !short.starts_with("adpcm") && self.kind != "MP3" && p.format.tracks().len() == 1;
        let mut meta = p.format.metadata();
        loop {
            if let Some(now) = meta.current() {
                for tag in now.media.tags.iter().chain(now.per_track.iter().flat_map(|t| &t.metadata.tags)) {
                    let (into, text) = match &tag.std {
                        Some(StandardTag::TrackTitle(t)) => (&mut self.name, t),
                        Some(StandardTag::Artist(t)) => (&mut self.author, t),
                        _ => continue,
                    };
                    let clean: String = text.chars().filter(|c| !c.is_control()).take(200).collect();
                    if into.is_empty() {
                        clean.trim().clone_into(into);
                    }
                }
            }
            if meta.is_latest() {
                break;
            }
            meta.pop();
        }
        if self.kind == "WAV" {
            // Symphonia reads these and forgets them.
            let told = self.stream().ok().and_then(|mut f| info(&mut *f)).unwrap_or_default();
            for (into, text) in [&mut self.name, &mut self.author].into_iter().zip(told) {
                if into.is_empty() {
                    *into = text.chars().filter(|c| !c.is_control()).take(200).collect::<String>().trim().to_owned();
                }
            }
        }
        // What a file says about its length may be a guess or damaged, or be about the first of several parts.
        let told = track.num_frames.filter(|n| *n > 0 && *n < u64::from(self.rate) * LONGEST);
        let padding = u64::from(track.padding.filter(|_| self.kind == "MP3").unwrap_or(0));
        let told = match told {
            Some(n) if self.kind == "WAV" && short.starts_with("pcm") => {
                let each = u64::from(bits.unwrap_or(8).div_ceil(8)) * self.channels.max(1) as u64;
                Some(n.min(bytes.unwrap_or(u64::MAX) / each))
            }
            // Its last frame has to be there.
            Some(n) if self.kind == "FLAC" && self.direct => {
                let last = SeekTo::Timestamp { ts: Timestamp::new(n as i64 - 1), track_id: p.track };
                let found = p.format.seek(SeekMode::Accurate, last).is_ok_and(|t| t.actual_ts <= t.required_ts) && p.packet().is_some_and(|k| k.pts.get() + k.dur.get() as i64 >= n as i64);
                if !found {
                    p = Parts::open(self)?;
                }
                found.then_some(n)
            }
            _ => None,
        };
        self.frames = told.unwrap_or_else(|| {
            let mut end = 0;
            while let Some(packet) = p.packet() {
                end = end.max(u64::try_from(until(&packet)).unwrap_or(0));
            }
            end.saturating_sub(padding)
        });
        self.first = p.first;
        self.direct &= !p.joined;
        if self.frames == 0 {
            return Err("there is no sound in this file".into());
        }
        self.frames = self.frames.min(u64::from(self.rate) * LONGEST);
        // And something must come out of it.
        let mut some = Vec::new();
        let mut reader = Reader::new(self)?;
        while some.is_empty() && reader.read(&mut some) {}
        if some.is_empty() {
            return Err("nothing in this file could be played".into());
        }
        self.channels = self.channels.max(1);
        let mut text = vec![match (self.kind, short) {
            ("OGG", "vorbis") => "OGG Vorbis".to_owned(),
            ("OGG", "flac") => "OGG FLAC".to_owned(),
            (k, _) => k.to_owned(),
        }];
        if self.lossy {
            let kbps = bytes.unwrap_or(0) as f64 * 8.0 / self.seconds() / 1000.0;
            text.push(format!("{kbps:.0} kbit/s"));
        } else if short.starts_with("adpcm") {
            text.push("ADPCM".into());
        } else if let Some((_, bits)) = short.split_once("pcm_f").and_then(|(a, b)| Some((a, b.get(..2)?))) {
            text.push(format!("{bits} bit float"));
        } else if let Some(bits) = bits {
            text.push(format!("{bits} bit"));
        }
        text.push(format!("{} kHz", f64::from(self.rate) / 1000.0));
        match self.channels {
            1 => text.push("mono".into()),
            2 => {}
            n => text.push(format!("{n} channels")),
        }
        self.text = text.join(", ");
        Ok(())
    }

    fn stream(&self) -> Result<Box<dyn MediaSource>, Error> {
        let plain: Box<dyn MediaSource> = match &self.source {
            Source::File(p) => Box::new(std::fs::File::open(p)?),
            Source::Memory(m) => Box::new(Cursor::new(m.clone())),
        };
        Ok(if self.mended.is_empty() { plain } else { Box::new(Mended { inner: plain, at: 0, new: self.mended.clone() }) })
    }

    pub fn seconds(&self) -> f64 {
        self.frames as f64 / f64::from(self.rate)
    }
}

/// Where in the recording a packet ends.
fn until(p: &Packet) -> i64 {
    p.pts.get().saturating_add(i64::try_from(p.trim_start.get().saturating_add(p.dur.get())).unwrap_or(0))
}

/// Some encoders count the last block of a FLAC as its shortest, ours among them once. Then the decoder expects blocks
/// of changing length, and finds none. The first block tells how it really is; this gives what should have been written.
/// It also hides the table of places in the file. One wrong number there makes the search for a place go on for ever,
/// and it finds its way as well without.
fn mend(file: &mut dyn MediaSource) -> Vec<(u64, [u8; 4])> {
    let mut new = Vec::new();
    mend_flac(file, &mut new);
    new
}

fn mend_flac(file: &mut dyn MediaSource, new: &mut Vec<(u64, [u8; 4])>) -> Option<()> {
    let mut from = 0;
    let mut tag = [0; 10];
    file.read_exact(&mut tag).ok()?;
    if tag[..3] == *b"ID3" {
        from = 10 + tag[6..10].iter().fold(0, |n, b| n << 7 | u64::from(b & 0x7f));
        from += if tag[5] & 0x10 != 0 { 10 } else { 0 };
    }
    let mut head = [0; 12];
    file.seek(SeekFrom::Start(from)).ok()?;
    file.read_exact(&mut head).ok()?;
    if head[..4] != *b"fLaC" {
        return None;
    }
    let mut at = from + 4;
    for _ in 0..10_000 {
        file.seek(SeekFrom::Start(at)).ok()?;
        let mut block = [0; 4];
        file.read_exact(&mut block).ok()?;
        if block[0] & 0x7f == 3 {
            new.push((at, [block[0] & 0x80 | 1, block[1], block[2], block[3]]));
        }
        at += 4 + u64::from(u32::from_be_bytes([0, block[1], block[2], block[3]]));
        if block[0] >= 128 {
            file.seek(SeekFrom::Start(at)).ok()?;
            file.read_exact(&mut block).ok()?;
            if head[8..10] != head[10..12] && block[..2] == [0xff, 0xf8] {
                new.push((from + 8, [head[10], head[11], head[10], head[11]]));
            }
            return Some(());
        }
    }
    None
}

/// Title and artist of a WAV file, from the list of words that may stand before the sound or after it.
fn info(file: &mut dyn MediaSource) -> Option<[String; 2]> {
    /// Longer than any that was made for reading.
    const LONGEST: u32 = 1 << 20;
    let (mut at, mut found) = (12, <[String; 2]>::default());
    for _ in 0..1000 {
        let mut part = [0; 12];
        file.seek(SeekFrom::Start(at)).ok()?;
        if file.read_exact(&mut part).is_err() {
            break;
        }
        let size = u32::from_le_bytes([part[4], part[5], part[6], part[7]]);
        if part[..4] == *b"LIST" && part[8..] == *b"INFO" {
            let mut words = Vec::new();
            file.take(u64::from(size.clamp(4, LONGEST) - 4)).read_to_end(&mut words).ok()?;
            let mut rest = &words[..];
            while let Some((head, more)) = rest.split_first_chunk::<8>() {
                let long = (u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize).min(more.len());
                if let Some(which) = [b"INAM", b"IART"].iter().position(|n| head[..4] == **n) {
                    let text = &more[..long];
                    // Old programs wrote one byte for each letter.
                    found[which] = std::str::from_utf8(text).map_or_else(|_| text.iter().map(|b| char::from(*b)).collect(), str::to_owned);
                }
                rest = more.get(long + long % 2..).unwrap_or_default();
            }
        }
        at += 8 + u64::from(size) + u64::from(size % 2);
    }
    Some(found)
}

/// A recording that was broken off, or sent before its end was known, says at the front that it is shorter than it is,
/// or empty. Lengths that cannot be right are replaced by what the file has.
fn mend_wav(file: &mut dyn MediaSource) -> Option<Vec<(u64, [u8; 4])>> {
    const UNTIL_THE_END: [u8; 4] = [0xff; 4];
    let end = file.byte_len()?;
    let mut head = [0; 12];
    file.read_exact(&mut head).ok()?;
    if head[..4] != *b"RIFF" {
        return None;
    }
    let told = 8 + u64::from(u32::from_le_bytes([head[4], head[5], head[6], head[7]]));
    let mut at = 12;
    for _ in 0..1000 {
        file.seek(SeekFrom::Start(at)).ok()?;
        let mut part = [0; 8];
        file.read_exact(&mut part).ok()?;
        let len = u64::from(u32::from_le_bytes([part[4], part[5], part[6], part[7]]));
        if part[..4] == *b"data" {
            let mut new = Vec::new();
            let rest = end.saturating_sub(at + 8);
            if told < end || at + 8 + len > told {
                new.push((4, UNTIL_THE_END));
            }
            if len > rest || (len == 0 && told != end) {
                new.push((at + 4, u32::try_from(rest).map_or(UNTIL_THE_END, u32::to_le_bytes)));
            }
            return Some(new);
        }
        at += 8 + len + len % 2;
    }
    None
}

/// A FLAC with that put right.
struct Mended {
    inner: Box<dyn MediaSource>,
    at: u64,
    new: Vec<(u64, [u8; 4])>,
}

impl Read for Mended {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(buf)?;
        for (k, new) in self.new.iter().flat_map(|(at, new)| (*at..).zip(*new)) {
            if let Some(b) = (k >= self.at).then(|| (k - self.at) as usize).filter(|i| *i < n) {
                buf[b] = new;
            }
        }
        self.at += n as u64;
        Ok(n)
    }
}

impl Seek for Mended {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        self.at = self.inner.seek(to)?;
        Ok(self.at)
    }
}

impl MediaSource for Mended {
    fn is_seekable(&self) -> bool {
        self.inner.is_seekable()
    }
    fn byte_len(&self) -> Option<u64> {
        self.inner.byte_len()
    }
}

/// A file taken apart, and what turns its parts into sound.
struct Parts {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track: u32,
    /// How much of each channel goes left and right.
    shares: Vec<[f32; 2]>,
    rate: Option<u32>,
    /// An OGG may be several recordings after each other, each with its own count, which need not begin at nought.
    counted: bool,
    /// What is added to the count of the present one, and where all so far ends.
    base: i64,
    end: i64,
    /// Whether the next packet is the first of its recording.
    fresh: bool,
    first: i64,
    joined: bool,
}

impl Parts {
    fn open(song: &Song) -> Result<Self, Error> {
        let stream = MediaSourceStream::new(song.stream()?, Default::default());
        let mut hint = Hint::new();
        hint.with_extension(&song.kind.to_ascii_lowercase());
        let format = symphonia::default::get_probe().probe(&hint, stream, FormatOptions::default(), MetadataOptions::default()).map_err(|e| format!("this {} file cannot be read: {e}", song.kind))?;
        let (decoder, track, rate) = Self::decoder(&*format)?;
        Ok(Self { format, decoder, track, shares: Vec::new(), rate, counted: song.kind == "OGG", base: 0, end: 0, fresh: true, first: 0, joined: false })
    }

    fn decoder(format: &dyn FormatReader) -> Result<(Box<dyn AudioDecoder>, u32, Option<u32>), Error> {
        let track = format.default_track(TrackType::Audio).ok_or("there is no sound in this file")?;
        let Some(CodecParameters::Audio(codec)) = &track.codec_params else { return Err("the sound in this file is of an unknown kind".into()) };
        // What does not belong to the music is cut off here instead: for an MP3 the demuxer may only guess where the end is.
        let options = AudioDecoderOptions::default().gapless(false);
        let decoder = symphonia::default::get_codecs().make_audio_decoder(codec, &options).map_err(|_| "the sound in this file is stored in a way we do not know")?;
        Ok((decoder, track.id, codec.sample_rate))
    }

    /// The next part of our track. Damage in between is passed over.
    fn packet(&mut self) -> Option<Packet> {
        // Each failure moves on in the file; this only makes sure of it.
        for _ in 0..10_000 {
            match self.format.next_packet() {
                Ok(Some(mut p)) if p.track_id == self.track => {
                    if self.counted {
                        if std::mem::take(&mut self.fresh) {
                            let from = p.pts.get().max(0);
                            self.base = self.end.saturating_sub(from);
                            if !self.joined {
                                self.first = from;
                            }
                        }
                        p.pts = Timestamp::new(p.pts.get().saturating_add(self.base));
                        self.end = self.end.max(until(&p));
                    }
                    return Some(p);
                }
                Ok(Some(_)) | Err(Fault::DecodeError(_)) => {}
                // Another recording begins in the same file. At another rate it would sound wrong.
                Err(Fault::ResetRequired) => {
                    let (decoder, track, rate) = Self::decoder(&*self.format).ok()?;
                    if rate != self.rate {
                        return None;
                    }
                    (self.decoder, self.track, self.fresh, self.joined) = (decoder, track, true, true);
                }
                Ok(None) | Err(_) => return None,
            }
        }
        None
    }
}

/// Everything in front of the listener, and what is behind a little softer, as is the custom.
fn shares(channels: &Channels, count: usize) -> Vec<[f32; 2]> {
    const HALF: f32 = std::f32::consts::FRAC_1_SQRT_2;
    let left = Position::FRONT_LEFT | Position::FRONT_LEFT_CENTER;
    let right = Position::FRONT_RIGHT | Position::FRONT_RIGHT_CENTER;
    let left_behind = Position::REAR_LEFT | Position::SIDE_LEFT;
    let right_behind = Position::REAR_RIGHT | Position::SIDE_RIGHT;
    let deep = Position::LFE1 | Position::LFE2;
    match (channels, count) {
        (_, 0) => Vec::new(),
        (_, 1) => vec![[1.0; 2]],
        (_, 2) => vec![[1.0, 0.0], [0.0, 1.0]],
        // The reader makes places up when the file names none, and then the fourth would be the deep one, which is left out.
        (Channels::Positioned(p), 4) if Some(*p) == Position::from_count(4) => vec![[1.0, 0.0], [0.0, 1.0], [HALF, 0.0], [0.0, HALF]],
        (Channels::Positioned(p), 5) if Some(*p) == Position::from_count(5) => vec![[1.0 / 5f32.sqrt(); 2]; 5],
        (Channels::Positioned(p), _) if p.iter().count() == count => p.iter().map(|p| {
            if left.contains(p) { [1.0, 0.0] }
            else if right.contains(p) { [0.0, 1.0] }
            else if left_behind.contains(p) { [HALF, 0.0] }
            else if right_behind.contains(p) { [0.0, HALF] }
            else if deep.contains(p) { [0.0; 2] }
            else { [HALF; 2] }
        }).collect(),
        // Nobody says where they are.
        _ => (0..count).map(|_| [1.0 / (count as f32).sqrt(); 2]).collect(),
    }
}

/// Reads a recording from anywhere to its end.
pub struct Reader {
    parts: Option<Parts>,
    /// The next frame that is given out.
    at: u64,
    frames: u64,
    rate: u32,
    /// So much is decoded unheard before a place that is jumped to, until the decoder knows all it should.
    lead: u64,
    samples: Vec<f32>,
    /// What comes after a long gap, until the gap is over.
    held: Option<Packet>,
}

impl Reader {
    pub fn new(song: &Song) -> Result<Self, Error> {
        let lead = match song.kind {
            // A frame may use bytes from as many before it as it takes to fill 511 bytes, and each fades into the next.
            "MP3" => 1152 * 24,
            "OGG" => 8192 * 2,
            _ => 0,
        };
        Ok(Self { parts: Some(Parts::open(song)?), at: 0, frames: song.frames, rate: song.rate, lead, samples: Vec::new(), held: None })
    }

    /// The number of the frame that comes next.
    pub fn at(&self) -> u64 {
        self.at
    }

    /// Goes to a frame. What follows is exactly what it would be after playing all that comes before.
    pub fn seek(&mut self, song: &Song, frame: u64) {
        if frame >= self.frames {
            self.at = frame;
            return;
        }
        let near = self.at + self.lead + u64::from(self.rate) / 4;
        if frame >= self.at && frame <= near {
            self.at = frame;
            return;
        }
        let ahead = frame > self.at;
        self.at = frame;
        if ahead && !song.direct {
            // What lies between is only counted.
            return;
        }
        self.held = None;
        let from = i64::try_from(frame.saturating_sub(self.lead)).unwrap_or(0).saturating_add(song.first);
        let there = catch_unwind(AssertUnwindSafe(|| {
            let p = self.parts.as_mut().filter(|_| song.direct)?;
            p.decoder.reset();
            let to = SeekTo::Timestamp { ts: Timestamp::new(from), track_id: p.track };
            (p.fresh, p.base) = (false, -song.first);
            p.format.seek(SeekMode::Accurate, to).ok().filter(|t| t.actual_ts <= t.required_ts)
        })).ok().flatten();
        if there.is_none() {
            // From the beginning then, however long it takes.
            self.parts = catch_unwind(AssertUnwindSafe(|| Parts::open(song).ok())).ok().flatten();
        }
    }

    /// Adds a few more frames to `out`; false at the end. What is broken is silent.
    pub fn read(&mut self, out: &mut Vec<[f32; 2]>) -> bool {
        let more = catch_unwind(AssertUnwindSafe(|| self.next(out))).unwrap_or(false);
        if !more {
            // It may end earlier than it says. Nobody has to look for the rest again.
            self.frames = self.frames.min(self.at);
        }
        more
    }

    fn next(&mut self, out: &mut Vec<[f32; 2]>) -> bool {
        let Some(p) = &mut self.parts else { return false };
        while self.at < self.frames {
            let Some(packet) = self.held.take().or_else(|| p.packet()) else { break };
            let start = packet.pts.get();
            // Far from where we are going, nobody needs to know what it sounds like.
            let end = start.saturating_add(i64::try_from(packet.dur.get().saturating_add(packet.trim_start.get())).unwrap_or(0));
            if end < self.at.saturating_sub(self.lead) as i64 {
                continue;
            }
            // Something is missing. That keeps the rest in its place, a while at a time.
            const WHILE: u64 = 10;
            let gap = u64::try_from(start).unwrap_or(0).min(self.frames).saturating_sub(self.at).min(WHILE * u64::from(self.rate));
            if gap == WHILE * u64::from(self.rate) {
                out.resize(out.len() + gap as usize, [0.0; 2]);
                self.at += gap;
                self.held = Some(packet);
                return true;
            }
            let Ok(sound) = p.decoder.decode(&packet) else { continue };
            let count = sound.spec().channels().count();
            if p.shares.len() != count {
                p.shares = shares(sound.spec().channels(), count);
            }
            sound.copy_to_vec_interleaved(&mut self.samples);
            if count == 0 || self.samples.is_empty() {
                continue;
            }
            let mut n = (self.samples.len() / count) as i64;
            if p.counted {
                // The end of one recording is not to cover the beginning of the next.
                n = n.min(end - start);
            }
            let (at, stop) = (self.at as i64, self.frames as i64);
            if start.saturating_add(n) <= at {
                continue;
            }
            let gap = (start - at).clamp(0, stop - at);
            out.resize(out.len() + gap as usize, [0.0; 2]);
            self.at += gap as u64;
            if self.at >= self.frames {
                return true;
            }
            let from = (self.at as i64 - start) as usize;
            let until = n.min(stop - start).max(from as i64) as usize;
            let shares = &p.shares;
            out.extend(self.samples.chunks_exact(count).take(until).skip(from).map(|f| {
                let mut both = [0.0; 2];
                for (s, share) in f.iter().zip(shares) {
                    // A float file may hold anything.
                    let s = if s.is_finite() { s.clamp(-1000.0, 1000.0) } else { 0.0 };
                    both = [both[0] + s * share[0], both[1] + s * share[1]];
                }
                both
            }));
            self.at += (until - from) as u64;
            return true;
        }
        false
    }
}

#[cfg(test)]
pub(crate) use tests::wav;

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    struct Random(u64);

    impl Random {
        fn next(&mut self) -> u64 {
            self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            self.0 >> 33
        }
    }

    /// What testdata/tone.mp3 and the others were made of, by tools/compare/compare_audio.py.
    fn tone(i: u64) -> [f64; 2] {
        let t = i as f64 / 44_100.0;
        [0.4 * (TAU * (300.0 * t + 900.0 * t * t)).sin(), 0.3 * (TAU * 3_000.0 * t).sin()]
    }

    fn data(name: &str) -> Vec<u8> {
        std::fs::read(format!("{}/testdata/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    fn load(x: &[u8]) -> Result<Song, String> {
        let kind = crate::Song::kind(x).filter(|k| KINDS.contains(k)).ok_or("not known")?;
        Song::load(x, kind).map_err(|e| e.to_string())
    }

    fn all(s: &Song) -> Vec<[f32; 2]> {
        let (mut out, mut r) = (Vec::new(), Reader::new(s).unwrap());
        while r.read(&mut out) {}
        out
    }

    /// A WAV file by hand: `format` 1 is whole numbers and 3 is float.
    pub(crate) fn wav(format: u16, bits: u16, channels: u16, rate: u32, sound: &[u8]) -> Vec<u8> {
        let each = channels * bits.div_ceil(8);
        let mut w = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0".to_vec();
        w.extend([format.to_le_bytes(), channels.to_le_bytes()].concat());
        w.extend([rate.to_le_bytes(), (rate * u32::from(each)).to_le_bytes()].concat());
        w.extend([each.to_le_bytes(), bits.to_le_bytes()].concat());
        w.extend(b"data");
        w.extend((sound.len() as u32).to_le_bytes());
        w.extend(sound);
        let len = w.len() as u32 - 8;
        w[4..8].copy_from_slice(&len.to_le_bytes());
        w
    }

    /// The same with four bits for each number, in blocks of 1017 frames.
    fn adpcm(sound: &[u8]) -> Vec<u8> {
        // Each block begins with where it starts from.
        let sound: Vec<u8> = sound.chunks(1024).flat_map(|b| b.iter().enumerate().map(|(i, v)| if i < 8 { 0 } else { *v })).collect();
        let mut w = wav(0x11, 4, 2, 22_050, &sound);
        w[16] = 20;
        w[32..34].copy_from_slice(&1024u16.to_le_bytes());
        w.splice(36..36, [2, 0, 0xf9, 3]);
        let len = w.len() as u32 - 8;
        w[4..8].copy_from_slice(&len.to_le_bytes());
        w
    }

    #[test]
    fn whole_numbers_come_out_as_they_are() {
        let x: Vec<i32> = (0..9000).map(|i: i32| i.wrapping_mul(1_103_515_245).wrapping_add(12_345)).collect();
        for (bits, bytes) in [(16, 2), (24, 3)] {
            let sound: Vec<u8> = x.iter().flat_map(|v| v.to_le_bytes()[4 - bytes..].to_vec()).collect();
            let s = load(&wav(1, bits, 2, 48_000, &sound)).unwrap();
            assert_eq!((s.frames, s.rate, s.text.as_str()), (4500, 48_000, format!("WAV, {bits} bit, 48 kHz").as_str()));
            let right: Vec<f32> = x.iter().map(|v| (v >> (32 - bits)) as f32 / (1i64 << (bits - 1)) as f32).collect();
            assert_eq!(all(&s).concat(), right);
        }
        let float: Vec<f32> = x.iter().map(|v| *v as f32 / 2e9).collect();
        let sound: Vec<u8> = float.iter().flat_map(|v| v.to_le_bytes()).collect();
        assert_eq!(all(&load(&wav(3, 32, 2, 96_000, &sound)).unwrap()).concat(), float);
        // One channel goes to both sides.
        let s = load(&wav(1, 8, 1, 8_000, &[0, 128, 255])).unwrap();
        assert_eq!(all(&s), [[-1.0; 2], [0.0; 2], [127.0 / 128.0; 2]]);
    }

    #[test]
    fn a_flac_holds_what_was_put_in() {
        let frames: Vec<[f32; 2]> = (0..30_000).map(|i| tone(i).map(|v| v as f32)).collect();
        let path = std::env::temp_dir().join(format!("wavelodia-audio-{}.flac", std::process::id()));
        crate::file::write(&path, 44_100, 24, &frames).unwrap();
        let song = crate::Song::open(&path).map_err(|e| e.to_string()).unwrap();
        let crate::Song::Audio(s) = song else { panic!() };
        let back = all(&s);
        // As we once wrote it.
        let mut old = std::fs::read(&path).unwrap();
        old[8..10].copy_from_slice(&[1, 44]);
        assert_eq!(all(&load(&old).unwrap()), back);
        // Entered anywhere it is the same.
        let mut r = Reader::new(&s).unwrap();
        for from in [29_999, 4_095, 4_096, 17_000, 0] {
            let mut part = Vec::new();
            r.seek(&s, from);
            assert!(r.read(&mut part));
            assert_eq!(part, back[from as usize..][..part.len()]);
        }
        drop(r);
        std::fs::remove_file(&path).unwrap();
        assert_eq!((s.text.as_str(), back.len()), ("FLAC, 24 bit, 44.1 kHz", 30_000));
        assert!(back.iter().flatten().zip(frames.iter().flatten()).all(|(a, b)| (a - b).abs() < 1.3e-7));
    }

    /// The first frame of the file is the first of the sound, and the last is the last.
    fn in_place(s: &Song, n: u64) {
        let x = all(s);
        assert_eq!((x.len() as u64, s.frames), (n, n));
        let (mut off, mut whole) = (0.0, 0.0);
        for (i, f) in x.iter().enumerate() {
            for (a, b) in f.iter().zip(tone(i as u64)) {
                off += (f64::from(*a) - b).powi(2);
                whole += b * b;
            }
        }
        let db = 10.0 * (off / whole).log10();
        assert!(db < -30.0, "{}: {db}", s.text);
    }

    #[test]
    fn mp3_and_vorbis_begin_and_end_where_the_music_does() {
        for (name, kind) in [("tone.mp3", "MP3"), ("tone.ogg", "OGG Vorbis")] {
            let s = load(&data(name)).unwrap();
            assert!(s.text.starts_with(kind) && s.lossy);
            if kind != "MP3" {
                assert_eq!((s.name.as_str(), s.author.as_str()), ("A tone", "Nobody"));
            }
            in_place(&s, 60_000);
            let whole = all(&s);
            let mut r = Reader::new(&s).unwrap();
            for from in [59_000, 100, 31_234, 31_300, 58_111, 0] {
                let mut part = Vec::new();
                r.seek(&s, from);
                while part.len() < 900 && r.read(&mut part) {}
                assert_eq!(part, whole[from as usize..][..part.len()], "{name} from {from}");
                assert!(part.len() >= 900);
            }
        }
    }

    /// Without the frame that tells how long it is, one has to count.
    #[test]
    fn an_mp3_that_does_not_know_its_length_is_played_to_the_end() {
        let x = data("tone.mp3");
        let (len, _) = mpeg_frame(&x).unwrap();
        let bare = &x[len..];
        let s = load(bare).unwrap();
        let (mut at, mut count) = (0, 0);
        while let Some((len, _)) = bare.get(at..).and_then(mpeg_frame) {
            (at, count) = (at + len, count + 1);
        }
        assert_eq!((s.frames, all(&s).len() as u64), (count * 1152, count * 1152));
        assert!(count * 1152 > 60_000);
    }

    #[test]
    fn a_file_is_known_by_what_is_in_it() {
        for (name, kind) in [("tone.mp3", "MP3"), ("tone.ogg", "OGG"), ("demo.ahx", "AHX"), ("demo.xm", "XM"), ("demo.it", "IT")] {
            let x = data(name);
            assert_eq!(crate::Song::kind(&x[..x.len().min(crate::HEAD)]), Some(kind));
        }
        // Tags may be in front of either, and some files begin with nothing.
        assert_eq!(kind_at_last(b"ID3\x04\0\0\0\0\0\x05.....fLaC"), Some("FLAC"));
        let x = data("tone.mp3");
        assert_eq!(kind_at_last(&[&[0; 100], &x[..]].concat()), Some("MP3"));
        // Chance alone makes no MP3.
        let mut r = Random(7);
        for _ in 0..20_000 {
            let x: Vec<u8> = [0xff, 0xfb].into_iter().chain((0..2000).map(|_| r.next() as u8)).collect();
            assert_eq!(kind_at_last(&x), None);
        }
        for x in [&b""[..], b"I", b"ID3", b"\xff", b"\0\0\0", b"RIFF", b"\xff\xfb\x90"] {
            assert_eq!(crate::Song::kind(x), None);
        }
    }

    #[test]
    fn a_wav_with_wrong_lengths_plays_to_its_end() {
        let sound: Vec<u8> = (0..40_000u32).map(|i| (i * 7) as u8).collect();
        let x = wav(1, 16, 2, 44_100, &sound);
        let right = all(&load(&x).unwrap());
        for (riff, data) in [(0, 0), (36, 0), (0, 40_000), (100, 40_000), (u32::MAX, u32::MAX), (0, u32::MAX), (40_036, u32::MAX), (u32::MAX, 40_000)] {
            let mut x = x.clone();
            x[4..8].copy_from_slice(&riff.to_le_bytes());
            x[40..44].copy_from_slice(&data.to_le_bytes());
            let s = load(&x).unwrap_or_else(|e| panic!("{riff} {data}: {e}"));
            assert_eq!(s.frames, 10_000, "{riff} {data}");
            assert!(all(&s) == right, "{riff} {data}");
        }
        // Other things after the sound are not sound.
        let mut more = x.clone();
        more.extend(b"LIST\x04\0\0\0INFO");
        assert_eq!(load(&more).unwrap().frames, 10_000);
        // Words may stand on either side of the sound, in the letters of today or of old, and may be damaged.
        let words = b"LIST\x26\0\0\0INFOINAM\x03\0\0\0Hi\0\0IART\x06\0\0\0Bj\xf6rn\0ICMT\0\0\0\0";
        for at in [36, x.len()] {
            let mut told = x.clone();
            told.splice(at..at, *words);
            let s = load(&told).unwrap();
            assert_eq!((s.frames, s.name.as_str(), s.author.as_str()), (10_000, "Hi", "Bj\u{f6}rn"));
            for i in 0..words.len() {
                for wrong in [0, 7, 0x7f, 0xff] {
                    let mut told = told.clone();
                    told[at + i] = wrong;
                    load(&told).ok();
                    load(&told[..at + i]).ok();
                }
            }
        }
        assert!(load(&wav(1, 16, 2, 44_100, &[])).map_or(true, |s| s.frames == 0));
    }

    #[test]
    fn a_file_cut_short_ends_there() {
        let sound: Vec<u8> = (0..40_000u32).map(|i| (i * 7) as u8).collect();
        let x = wav(1, 16, 2, 44_100, &sound);
        let s = load(&x[..x.len() - 20_000]).unwrap();
        assert!(s.frames.abs_diff(5000) < 16);
        for name in ["tone.mp3", "tone.ogg"] {
            let x = data(name);
            let s = load(&x[..x.len() * 9 / 10]).unwrap();
            let n = all(&s).len() as u64;
            assert!(n > 10_000 && n < 58_000 && n <= s.frames, "{name}: {n} of {}", s.frames);
        }
    }

    /// Everything from `frame` on has to be the same, whether one goes there or plays on until it comes.
    fn same_from_anywhere(s: &Song, places: &[u64]) {
        let right = all(s);
        assert_eq!(right.len() as u64, s.frames);
        for &at in places {
            let (mut r, mut out) = (Reader::new(s).unwrap(), Vec::new());
            r.seek(s, at);
            while out.len() < 3000 && r.read(&mut out) {}
            assert!(out[..] == right[at as usize..][..out.len()] && !out.is_empty(), "{at}");
        }
    }

    #[test]
    fn a_wrong_table_of_places_does_no_harm() {
        let x = data("tone.flac");
        let begin = 4 + 38;
        let mut table = vec![3, 0, 0, 54];
        // The third says that it comes before the second.
        for (frame, at) in [(0u64, 0u64), (20_000, 30_000), (10_000, 60_000)] {
            table.extend([&frame.to_be_bytes()[..], &at.to_be_bytes()[..], &[0x10, 0]].concat());
        }
        for front in [&b""[..], b"ID3\x04\0\0\0\0\0\x05....."] {
            let s = load(&[front, &x[..begin], &table, &x[begin..]].concat()).unwrap();
            assert_eq!(s.frames, 60_000);
            same_from_anywhere(&s, &[15_000, 45_000, 0, 59_000]);
        }
    }

    #[test]
    fn a_flac_is_as_long_as_what_is_in_it() {
        let mut x = data("tone.flac");
        x[4 + 4 + 13] |= 0x04;
        assert_eq!(load(&x).unwrap().frames, 60_000);
        let x = data("tone.flac");
        let s = load(&x[..x.len() / 2]).unwrap();
        assert!(s.frames > 10_000 && s.frames < 50_000 && all(&s).len() as u64 == s.frames, "{}", s.frames);
    }

    /// The pages of an OGG with another name and other numbers.
    fn pages(x: &[u8], serial: u32, later: u64) -> Vec<u8> {
        let (mut out, mut at) = (Vec::new(), 0);
        while at < x.len() {
            let count = x[at + 26] as usize;
            let len = 27 + count + x[at + 27..][..count].iter().map(|v| *v as usize).sum::<usize>();
            let mut page = x[at..at + len].to_vec();
            let place = u64::from_le_bytes(page[6..14].try_into().unwrap());
            if place != 0 && place != u64::MAX {
                page[6..14].copy_from_slice(&(place + later).to_le_bytes());
            }
            page[14..18].copy_from_slice(&serial.to_le_bytes());
            page[22..26].fill(0);
            let sum = page.iter().fold(0u32, |sum, b| (0..8).fold(sum ^ u32::from(*b) << 24, |s, _| if s >> 31 == 1 { s << 1 ^ 0x04c1_1db7 } else { s << 1 }));
            page[22..26].copy_from_slice(&sum.to_le_bytes());
            out.extend(page);
            at += len;
        }
        out
    }

    #[test]
    fn an_ogg_of_several_plays_them_all() {
        let x = data("tone.ogg");
        let right = all(&load(&x).unwrap());
        let s = load(&[pages(&x, 1, 0), pages(&x, 2, 0), pages(&x, 3, 0)].concat()).unwrap();
        assert_eq!(s.frames, 180_000);
        assert!(all(&s) == [&right[..], &right, &right].concat());
        same_from_anywhere(&s, &[70_000, 130_000, 30_000]);
    }

    #[test]
    fn an_ogg_from_the_middle_of_a_broadcast_begins_at_once() {
        let x = data("tone.ogg");
        let s = load(&pages(&x, 7, 44_100 * 3600 * 200)).unwrap();
        // Before its beginning the encoder has 128 more, and here nothing tells that they are not music.
        assert_eq!(s.frames, 60_128);
        assert!(all(&s)[128..] == all(&load(&x).unwrap()));
        same_from_anywhere(&s, &[50_000, 20_000]);
    }

    #[test]
    fn an_mp3_of_several_is_the_same_from_anywhere() {
        let x = data("tone.mp3");
        let s = load(&[&x[..], &x, &x].concat()).unwrap();
        assert!(s.frames > 175_000, "{}", s.frames);
        same_from_anywhere(&s, &[100_000, 170_000, 30_000, 65_000]);
    }

    #[test]
    fn what_comes_after_a_long_gap_is_not_lost() {
        let path = std::env::temp_dir().join(format!("wavelodia-gap-{}.flac", std::process::id()));
        let x: Vec<[f32; 2]> = (0..44_100 * 30).map(|i| { let v = (i as f32 * 0.05).sin() * 0.3; [v, -v] }).collect();
        crate::file::write(&path, 44_100, 24, &x).unwrap();
        let x = std::fs::read(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        let s = load(&[&x[..x.len() / 10], &x[x.len() * 9 / 10..]].concat()).unwrap();
        assert_eq!(s.frames, 44_100 * 30);
        let y = all(&s);
        let first = 44_100 * 5 + y[44_100 * 5..].iter().position(|f| f[0] != 0.0).unwrap();
        assert!(first < 44_100 * 28, "{first}");
        same_from_anywhere(&s, &[first as u64 - 100, first as u64 + 5000, 44_100 * 15]);
    }

    #[test]
    fn four_channels_without_places_are_all_heard() {
        for channels in [3, 4, 5, 7] {
            for c in 0..channels {
                let sound: Vec<u8> = (0..4000).flat_map(|i| (if i % channels == c { 10_000i16 } else { 0 }).to_le_bytes()).collect();
                let y = all(&load(&wav(1, 16, channels, 44_100, &sound)).unwrap());
                assert!(y[10].iter().any(|v| *v > 0.1) || (channels == 7 && c == 3), "{channels} {c}");
            }
        }
    }

    #[test]
    fn damaged_recordings_never_stop_the_program() {
        let sound: Vec<u8> = (0..60_000u32).map(|i| (i * i >> 7) as u8).collect();
        let files = [data("tone.mp3"), data("tone.ogg"), wav(1, 16, 2, 44_100, &sound), wav(3, 32, 1, 44_100, &sound), adpcm(&sound), data("tone.flac")];
        std::thread::scope(|t| {
            for (k, file) in files.iter().enumerate() {
                t.spawn(move || {
                    let mut r = Random(k as u64 * 77 + 5);
                    let mut played = 0;
                    let whole: Vec<_> = KINDS.iter().map(|kind| Song::load(file, kind).map(|s| all(&s).len())).collect();
                    assert!(whole.iter().any(|n| matches!(n, Ok(n) if *n > 7000)), "{k}: {whole:?}");
                    for round in 0..150 {
                        let mut x = file.clone();
                        // At the front there is most to break.
                        let within = if round % 2 == 0 { x.len().min(200) } else { x.len() };
                        for _ in 0..1 + r.next() % 6 {
                            let at = r.next() as usize % within;
                            x[at] = r.next() as u8;
                        }
                        if round % 5 == 0 {
                            x.truncate(r.next() as usize % x.len());
                        }
                        let begun = std::time::Instant::now();
                        for kind in KINDS {
                            let Ok(s) = Song::load(&x, kind) else { continue };
                            played += 1;
                            let mut reader = Reader::new(&s).unwrap();
                            let mut out = Vec::new();
                            for _ in 0..5 {
                                reader.seek(&s, r.next() % s.frames);
                                for _ in 0..20 {
                                    out.clear();
                                    reader.read(&mut out);
                                    assert!(out.iter().flatten().all(|v| v.is_finite()));
                                    assert!(out.len() < 20 * 1_536_000);
                                }
                            }
                        }
                        assert!(begun.elapsed().as_secs() < 20, "kind {k} round {round} took {:?}", begun.elapsed());
                    }
                    assert!(played > 10, "{k}: {played}");
                });
            }
        });
    }
}
