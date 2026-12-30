//! What is known about a song: as plain text for the clipboard, and line by line for the window about the song.
use crate::{clock, text};
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use wavelodia::formats::{s3m, tfmx};
use wavelodia::listed::Listed;
use wavelodia::{Song, Source, artist_from, engine::length, sounds_of};

/// One line for each thing that is known. Reads the song, and that may take a while.
pub fn of(path: &Path, tune: usize) -> Result<String, String> {
    let song = Song::open(path).map_err(|e| e.to_string())?;
    let artist = wavelodia::artist(&song, path);
    let bytes = std::fs::metadata(path).map(|m| m.len()).unwrap_or_default();
    Ok(written(path, song.name(), artist.as_deref(), &song.describe(), length(&song, tune, 3600.0), bytes))
}

fn written(path: &Path, title: &str, artist: Option<&str>, format: &str, seconds: f64, bytes: u64) -> String {
    let file = path.file_name().unwrap_or_default().to_string_lossy();
    let place = path.parent().map(|p| p.display().to_string()).unwrap_or_default();
    let (title, long, size) = (title.trim(), clock(seconds), format!("{:.0} KB", (bytes as f64 / 1024.0).max(1.0)));
    let lines = [("File", &*file), ("Folder", &place), ("Title", title), ("Artist", artist.unwrap_or_default()), ("Format", format), ("Length", &long), ("Size", &size)];
    // What is not known is left out, and a line stays a line whatever a song is called.
    let line = |(what, is): &(&str, &str)| format!("{what}: {}", is.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>());
    lines.iter().filter(|l| !l.1.is_empty()).map(line).collect::<Vec<_>>().join("\n")
}

/// One thing that is known.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Fact {
    pub what: &'static str,
    pub is: String,
    /// What is said beside it in a softer voice.
    pub note: String,
    /// All of it, if there is more than has room.
    pub whole: String,
}

impl Fact {
    fn new(what: &'static str, is: impl Into<String>) -> Self {
        Self { what, is: is.into(), ..Self::default() }
    }

    fn note(self, note: impl Into<String>) -> Self {
        Self { note: note.into(), ..self }
    }
}

/// What it is, and how it is made. What is not known is left out.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    pub left: Vec<Fact>,
    pub right: Vec<Fact>,
    /// How many samples the file has, where that can be counted.
    pub samples: usize,
    /// All its sounds, one by one. Those of TFMX are only known when it has been listened to.
    pub listed: Vec<Listed>,
    /// What the composer wrote, if the format has room for that.
    pub letter: Option<Vec<String>>,
    /// What is worth knowing about this kind of list, and what is said if there is none: in short, and why.
    pub aside: &'static str,
    pub nothing: [&'static str; 2],
}

/// So many of something, and nothing if there are none.
fn some(n: usize, one: &str) -> Option<String> {
    (n > 0).then(|| text::so_many(n, one))
}

fn joined(all: impl IntoIterator<Item = Option<String>>) -> String {
    all.into_iter().flatten().collect::<Vec<_>>().join(", ")
}

impl Facts {
    /// `heard` is how many of its voices play something, if that has been counted. This looks at the file, so it is not for the
    /// thread that draws.
    pub fn of(path: &Path, song: &Song, tune: usize, seconds: f64, heard: usize) -> Self {
        let plain = |s: &str| s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>().trim().to_owned();
        let title = plain(song.name());
        let file = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let by = artist_from(song, path).map(|(who, from)| Fact::new(text::ARTIST, plain(&who)).note(match from {
            Source::Song => "",
            Source::File => text::FROM_FILE,
            Source::Samples => text::FROM_SAMPLES,
        }));
        let tunes = song.tunes().len();
        let channels = song.channels(tune);
        let voices = Fact::new(text::CHANNELS, channels.to_string()).note(if heard > 0 && heard < channels { text::so_many_heard(heard) } else { String::new() });
        let left = [
            Fact::new(text::TITLE, title),
            by.unwrap_or_default(),
            Fact::new(text::FORMAT, format(song, path, tune)),
            Fact::new(text::TRACKER, tracker(song).unwrap_or_default()),
            Fact { whole: path.display().to_string(), ..Fact::new(text::FILE_NAME, file) },
        ];
        let right = [
            Fact::new(text::LENGTH, clock(seconds)).note(if tunes > 1 { text::of_tunes(tunes) } else { String::new() }),
            if song.recorded() { Fact::default() } else { voices },
            Fact::new(text::ORDER, order(song, tune)),
            Fact::new(text::FILE_SIZE, joined([size(path), Some(made_of(song)).filter(|m| !m.is_empty())])),
        ];
        let known = |all: &[Fact]| all.iter().filter(|f| !f.is.is_empty()).cloned().collect();
        Self { left: known(&left), right: known(&right), samples: samples(song), listed: song.listed(&[]), letter: song.letter(), aside: aside(song), nothing: nothing(song) }
    }
}

/// The four letters in a MOD by which players know it, if it has them.
fn sign(path: &Path) -> Option<String> {
    let (mut f, mut sign) = (std::fs::File::open(path).ok()?, [0; 4]);
    f.seek(SeekFrom::Start(1080)).ok()?;
    f.read_exact(&mut sign).ok()?;
    sign.iter().all(u8::is_ascii_graphic).then(|| sign.iter().map(|&b| char::from(b)).collect())
}

fn format(song: &Song, path: &Path, tune: usize) -> String {
    let modules = || sign(path).map_or("MOD".to_owned(), |s| text::signed_with("MOD", &s));
    match song {
        // The first ones had fifteen samples and no sign, and what stands in its place there is music.
        Song::Pt(s) if s.words.len() > 15 => modules(),
        Song::Pt(_) => "MOD".into(),
        // One with many voices is played as an XM.
        Song::Xm(s) if s.tracker().starts_with("MOD,") => modules(),
        Song::Xm(_) => "XM".into(),
        Song::It(_) => "IT".into(),
        Song::S3m(s) => text::made_for("S3M", s.card()),
        Song::Ahx(s) => text::revision("AHX", s.revision),
        Song::Aon(_) | Song::Ml(_) | Song::Fc(_) | Song::Tfmx(_) | Song::Audio(_) => song.format(tune).into(),
    }
}

/// The program it was made with, where a format has more than one and the file tells.
fn tracker(song: &Song) -> Option<String> {
    let name = match song {
        Song::Pt(_) | Song::It(_) | Song::Xm(_) => song.format(0),
        Song::S3m(_) => song.format(0).trim_start_matches("S3M, "),
        _ => return None,
    };
    (!["MOD, ", "XM", "S3M"].iter().any(|n| name.starts_with(n))).then(|| name.to_owned())
}

fn order(song: &Song, tune: usize) -> String {
    let places = |positions: usize, patterns: usize| joined([some(positions, text::POSITIONS), some(patterns, text::PATTERNS)]);
    match song {
        Song::Pt(s) => places(s.positions(), s.patterns()),
        Song::It(s) => places(s.positions(), s.counts[2]),
        Song::Xm(s) => places(s.length.into(), s.patterns.len()),
        Song::S3m(s) => places(s.positions(), s.patterns.len()),
        Song::Ahx(s) => some(s.positions.len(), text::POSITIONS).map_or(String::new(), |p| text::of_rows(&p, s.track_length)),
        Song::Aon(s) => places(s.positions.len(), 0),
        Song::Fc(s) => places(s.positions, 0),
        Song::Ml(s) => joined([some(s.parts(), text::PARTS)]),
        Song::Tfmx(s) => places(s.tunes.get(tune).map_or(0, |t| usize::from(t.last.saturating_sub(t.first)) + 1), 0),
        Song::Audio(_) => String::new(),
    }
}

fn aside(song: &Song) -> &'static str {
    match song {
        Song::Pt(_) => text::NO_ROOM_IN_MOD,
        Song::Xm(s) if s.tracker().starts_with("MOD,") => text::NO_ROOM_IN_MOD,
        Song::Xm(_) => text::NO_ROOM_IN_XM,
        Song::S3m(_) => text::NO_ROOM_IN_S3M,
        Song::Fc(_) => text::NO_NAMES_IN_FC,
        Song::Tfmx(_) => text::NO_NAMES_IN_TFMX,
        Song::Ahx(_) => text::NO_SAMPLES_IN_AHX,
        Song::It(_) | Song::Ml(_) | Song::Aon(_) | Song::Audio(_) => "",
    }
}

/// What is said where no sounds can be listed. Empty as long as there may be some.
fn nothing(song: &Song) -> [&'static str; 2] {
    match song {
        Song::Audio(_) => text::NO_SAMPLES_RECORDED,
        Song::Tfmx(s) if s.kind == tfmx::Kind::Atari => text::NO_SAMPLES_ATARI,
        Song::Tfmx(_) => [""; 2],
        _ => text::NO_SAMPLES,
    }
}

fn samples(song: &Song) -> usize {
    match song {
        Song::Pt(s) => s.samples(),
        Song::It(s) => s.sounds(),
        Song::Xm(s) => s.sounds().count(),
        Song::S3m(s) => s.sounds(),
        Song::Ml(s) => s.samples.len().saturating_sub(1),
        Song::Fc(s) => s.samples(),
        Song::Ahx(_) | Song::Aon(_) | Song::Tfmx(_) | Song::Audio(_) => 0,
    }
}

fn made_of(song: &Song) -> String {
    let both = |samples: usize, synths: usize, one: &str| joined([some(samples, text::SAMPLE), some(synths, one)]);
    match song {
        Song::Pt(s) => both(samples(song), s.made(), text::SYNTH),
        Song::It(s) => both(samples(song), s.counts[0], text::INSTRUMENT),
        Song::Xm(s) => both(samples(song), s.instruments.iter().skip(1).flatten().count(), text::INSTRUMENT),
        Song::S3m(s) => both(samples(song), s.count(|k| matches!(k, s3m::Kind::Fm(_))), text::FM_INSTRUMENT),
        Song::Ahx(s) => both(0, s.instruments.len(), text::INSTRUMENT),
        Song::Aon(s) => joined([some(s.instruments.len(), text::INSTRUMENT), some(s.waves.len().saturating_sub(1), text::WAVE)]),
        Song::Ml(s) => joined([some(s.instruments.len().saturating_sub(1), text::INSTRUMENT), some(samples(song), text::SAMPLE)]),
        Song::Fc(_) => both(samples(song), 0, ""),
        // Its sounds lie in one heap, and only playing them tells where each begins.
        Song::Tfmx(s) if s.kind != tfmx::Kind::Atari => some(s.samples.len().div_ceil(1024), text::KB).map_or(String::new(), |kb| text::of_samples(&kb)),
        Song::Tfmx(_) | Song::Audio(_) => String::new(),
    }
}

/// With its other half, for those that come in two files.
fn size(path: &Path) -> Option<String> {
    let bytes = |p: &Path| std::fs::metadata(p).map_or(0, |m| m.len());
    let other = sounds_of(path).map_or(0, |p| bytes(&p));
    match bytes(path) + other {
        0 => None,
        all => Some(text::size(all, other > 0)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_thing_that_is_known_has_a_line() {
        let path = Path::new("music").join("a song.mod");
        assert_eq!(written(&path, " One\ntwo ", Some("Me"), "ProTracker, 4 channels", 125.2, 2048), "File: a song.mod\nFolder: music\nTitle: One two\nArtist: Me\nFormat: ProTracker, 4 channels\nLength: 2:05\nSize: 2 KB");
        let short = written(&path, "  ", None, "AHX", 1.0, 10);
        assert!(!short.contains("Title") && !short.contains("Artist") && short.ends_with("Size: 1 KB"), "{short}");
    }

    #[test]
    fn a_song_tells_what_it_is_and_nothing_else_does() {
        let data = |n: &str| std::path::PathBuf::from(format!("{}/testdata/{n}", env!("CARGO_MANIFEST_DIR")));
        let all = of(&data("demo.xm"), 0).unwrap();
        assert!(all.starts_with("File: demo.xm\nFolder: ") && all.contains("\nFormat: ") && all.contains("\nLength: "), "{all}");
        assert!(of(&data("nothing.mod"), 0).is_err());
    }

    fn told(name: &str) -> Vec<String> {
        let path = std::path::PathBuf::from(format!("{}/testdata/{name}", env!("CARGO_MANIFEST_DIR")));
        let song = Song::open(&path).unwrap();
        let f = Facts::of(&path, &song, song.tunes().first().map_or(0, |t| t.0), 125.0, 2);
        f.left.iter().chain(&f.right).map(|f| format!("{}: {} {}", f.what, f.is, f.note).trim().to_owned()).collect()
    }

    /// One of each kind says what it is, and nothing that is not known. Damaged ones say something as well.
    #[test]
    fn every_format_tells_what_it_is() {
        for (name, all) in [
            ("demo.mod", &["Format: MOD (M.K.)", "Tracker: ProTracker", "Channels: 4 2 used"][..]),
            ("star.mod", &["Tracker: StarTrekker"]),
            ("eight.mod", &["Format: MOD (8CHN)"]),
            ("demo.xm", &["Format: XM"]),
            ("demo.it", &["Format: IT", "Tracker: Impulse Tracker"]),
            ("demo.s3m", &["Tracker: Scream Tracker 3"]),
            ("fm.s3m", &["Format: S3M for Sound Blaster"]),
            ("demo.ahx", &["Format: AHX, revision 1"]),
            ("demo8.aon", &["Format: Art of Noise, 8 voices"]),
            ("demo4.ml", &["Format: MusicLine, 4 voices"]),
            ("demo.fc", &["Format: Future Composer 1.4"]),
            ("demo.tfx", &["Format: TFMX Pro"]),
            ("tone.flac", &["Format: FLAC, 16 bit, 44.1 kHz"]),
        ] {
            let is = told(name);
            for a in all {
                assert!(is.iter().any(|f| f == a), "{name} without {a}: {is:?}");
            }
            assert!(is.iter().any(|f| f.starts_with("File: ")) && is.iter().any(|f| f.starts_with("Size: ")) && is.contains(&"Length: 2:05".to_owned()), "{is:?}");
        }
        assert!(told("tone.flac").iter().all(|f| !f.starts_with("Channels") && !f.starts_with("Order") && !f.starts_with("Tracker")));
        let mut gone_through = 0;
        for f in std::fs::read_dir(format!("{}/testdata", env!("CARGO_MANIFEST_DIR"))).unwrap() {
            let path = f.unwrap().path();
            let Ok(song) = Song::open(&path) else { continue };
            for (tune, _) in song.tunes() {
                let f = Facts::of(&path, &song, tune, 1.0, 0);
                assert!(f.left.len() >= 2 && f.left.len() <= 5 && f.right.len() >= 2 && f.right.len() <= 4, "{}: {f:?}", path.display());
                assert!(f.left.iter().chain(&f.right).all(|f| !f.is.trim().is_empty() && !f.is.contains(['\n', '\r'])));
            }
            // Both are seen in the same window.
            let listed = song.listed(&[]).iter().filter(|l| !l.spare && matches!(l.kind, wavelodia::listed::Kind::Sample | wavelodia::listed::Kind::Waves(..))).count();
            assert!(samples(&song) == listed || matches!(song, Song::Aon(_)), "{}: {} samples, and {listed} in the list", path.display(), samples(&song));
            gone_through += 1;
        }
        assert!(gone_through > 30, "{gone_through}");
    }

    /// A file that went away after it was read tells what is left.
    #[test]
    fn a_file_that_is_gone_is_no_trouble() {
        let song = Song::open(format!("{}/testdata/demo.mod", env!("CARGO_MANIFEST_DIR")).as_ref()).unwrap();
        let f = Facts::of(Path::new("nowhere/at all.mod"), &song, 0, 10.0, 4);
        assert!(f.right.iter().all(|f| !f.is.contains(text::KB)) && f.left.iter().any(|f| f.is == "MOD"));
    }
}
