//! What a file that the program makes tells of itself: which song it is, how it was made, and what was done to the sound. Every player
//! shows the title, the artist and the comment. The rest is in fields of our own, for those who look closer.
use crate::engine::{Mode, Options, Quality};
use crate::preset::{self, Sound};
use crate::{Song, day};
use std::path::Path;

/// More than this nobody reads, and a damaged song may be full of it.
const LONGEST: usize = 1000;

/// What was made, for `Tags::of`.
pub struct Made<'a> {
    pub song: &'a Song,
    /// Where it was read from. Only the name of the file is told, never the folder, which may have somebody's name in it.
    pub path: &'a Path,
    pub mode: Mode,
    pub options: &'a Options,
    /// `WAV` or `FLAC`, and how many bits it has.
    pub kind: &'a str,
    pub bits: u16,
    /// How long the song is, without fading out.
    pub seconds: f64,
    /// Loudness of what is written, in LUFS.
    pub loud: Option<f32>,
}

/// Names and what they say, as FLAC has them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tags(Vec<(&'static str, String)>);

/// The improvements that are at work, by the names that they have on the command line.
pub fn improved(o: &Options, recorded: bool) -> Vec<&'static str> {
    let voices = [
        ("movement", o.movement), ("varied hits", o.variation), ("early reflections", o.placed), ("distant echoes", !o.written.none()), ("ringing drums", o.ringing), ("full tails", o.full_tails), ("full peaks", o.full_peaks),
        ("fixed places", !o.chairs.none()), ("click-free loops", o.clean_loops), ("flowing loops", o.flowing_loops), ("less hiss", o.less_hiss), ("steady hiss", o.fresh_hiss), ("true tuning", o.true_tuning),
        ("rebuilt synths", o.rebuilt), ("fuller synths", o.rebuilt && o.fuller), ("stereo synths", o.rebuilt && o.voices), ("stereo samples", o.both_sides),
    ];
    let all = std::iter::once(("balance", o.tone != [0.0; 5])).chain(voices.into_iter().filter(|_| !recorded)).chain(std::iter::once(("new treble", recorded && o.edge[0] > 0.0)));
    all.filter(|(_, on)| *on).map(|(name, _)| name).collect()
}

impl Tags {
    pub fn of(m: &Made) -> Self {
        let (song, o, recorded) = (m.song, m.options, m.song.recorded());
        let mut t = Self::default();
        let name = song.name().trim();
        t.add("TITLE", if name.is_empty() { crate::title(m.path) } else { name.to_owned() });
        t.add("ARTIST", crate::artist(song, m.path).unwrap_or_default());
        let file = m.path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let program = format!("Wavelodia {}", env!("CARGO_PKG_VERSION"));
        let ears = o.headphones && m.mode != Mode::Original;
        let sound = Sound::of(o);
        // Its own come first, so that nobody's preset takes their place.
        let named = preset::built_in().into_iter().chain(preset::load()).find(|p| p.sound == sound).filter(|_| m.mode == Mode::Enhanced).map(|p| p.name);
        let how = [Some(m.mode.title().to_owned()), named.as_ref().map(|n| format!("preset {n}")), ears.then(|| "for headphones".to_owned())];
        t.add("COMMENT", format!("Made from {file} by {program}: {}", how.into_iter().flatten().collect::<Vec<_>>().join(", ")));
        t.add("ENCODER", program);

        t.add("SONG_FILE", file);
        t.add("SONG_FORMAT", song.describe());
        let tunes = song.tunes();
        if let Some(at) = tunes.iter().position(|(n, _)| *n == o.subsong).filter(|_| tunes.len() > 1) {
            let own = &tunes[at].1;
            t.add("SONG_NUMBER", format!("{} of {}{}{own}", at + 1, tunes.len(), if own.is_empty() { "" } else { ": " }));
        }
        let s = m.seconds.round().max(0.0) as u64;
        t.add("SONG_LENGTH", format!("{}:{:02}", s / 60, s % 60));
        // It may be gone by now, and then the rest is still true.
        t.add("SONG_MD5", crate::flac::md5_of(m.path).map(|d| d.iter().map(|b| format!("{b:02x}")).collect()).unwrap_or_default());

        t.add("EXPORT_DATE", day::now());
        t.add("EXPORT_FORMAT", format!("{}, {} Hz, {} bits", m.kind, o.rate, m.bits));
        t.add("EXPORT_QUALITY", match o.quality {
            // As the window calls it.
            Quality::Light | Quality::Live => "quick",
            Quality::Best => "best",
            Quality::Utmost => "maximum",
        }.into());
        t.add("EXPORT_FOR", if ears { "headphones" } else { "speakers" }.into());
        t.add("EXPORT_LOUDNESS", m.loud.map(|l| format!("{l:.1} LUFS")).unwrap_or_default());
        if o.loops > 0 && !recorded {
            t.add("EXPORT_LOOPS", o.loops.to_string());
        }
        let voices = song.channels(o.subsong);
        let heard: Vec<String> = (0..voices).filter(|&v| o.heard.has(v)).map(|v| (v + 1).to_string()).collect();
        if heard.len() < voices {
            t.add("EXPORT_VOICES", format!("only {} of {voices}", if heard.is_empty() { "none".into() } else { heard.join(", ") }));
        }

        t.add("SOUND_MODE", m.mode.title().into());
        t.add("SOUND_PRESET", named.unwrap_or_default());
        t.add("SOUND_KNOBS", match m.mode {
            // As it is, whatever the knobs say.
            Mode::Original if recorded || song.atari() => String::new(),
            Mode::Original => format!("width {:.2}", o.amiga_width),
            Mode::Clean => format!("width {:.2}", o.width),
            Mode::Enhanced => {
                let all = sound.write();
                all.split(", ").filter(|k| !recorded || !["depth", "body", "strings"].iter().any(|n| k.starts_with(n))).collect::<Vec<_>>().join(", ")
            }
        });
        if m.mode == Mode::Original && !recorded && song.level().is_none() && !song.atari() {
            t.add("SOUND_AMIGA", o.amiga.name().into());
        }
        if m.mode == Mode::Enhanced {
            let all = improved(o, recorded);
            t.add("SOUND_ENHANCEMENTS", if all.is_empty() { "none".into() } else { all.join(", ") });
        }
        t
    }

    /// What is not known is left out, and a line stays a line whatever a song is called.
    fn add(&mut self, name: &'static str, is: String) {
        let clean: String = is.chars().map(|c| if c.is_control() { ' ' } else { c }).take(LONGEST).collect();
        if !clean.trim().is_empty() {
            self.0.push((name, clean.trim().to_owned()));
        }
    }

    pub fn none(&self) -> bool {
        self.0.is_empty()
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        self.0.iter().find(|t| t.0 == name).map(|t| t.1.as_str())
    }

    /// The comments of a FLAC file, without the head of their block.
    pub(crate) fn vorbis(&self) -> Vec<u8> {
        let line = |s: &str| [&(s.len() as u32).to_le_bytes(), s.as_bytes()].concat();
        let mut out = line(self.get("ENCODER").unwrap_or("Wavelodia"));
        // Some programs look for a comment under this name, Windows among them.
        let twice = self.get("COMMENT").map(|c| ("DESCRIPTION", c));
        let all: Vec<_> = self.0.iter().map(|(name, is)| (*name, is.as_str())).chain(twice).collect();
        out.extend((all.len() as u32).to_le_bytes());
        all.iter().for_each(|(name, is)| out.extend(line(&format!("{name}={is}"))));
        out
    }

    /// The `LIST` of a WAV file, for the few things that it has names for.
    pub(crate) fn info(&self) -> Vec<u8> {
        let mut out = b"INFO".to_vec();
        for (id, name) in [(b"INAM", "TITLE"), (b"IART", "ARTIST"), (b"ICMT", "COMMENT"), (b"ISFT", "ENCODER")] {
            if let Some(is) = self.get(name) {
                chunk(&mut out, id, &[is.as_bytes(), &[0]].concat());
            }
        }
        if self.none() { Vec::new() } else { out }
    }

    /// All of it as an ID3 tag of version 2.3, which more programs read than any later one.
    pub(crate) fn id3(&self) -> Vec<u8> {
        if self.none() {
            return Vec::new();
        }
        let wide = |s: &str| -> Vec<u8> { std::iter::once(0xfeff).chain(s.encode_utf16()).flat_map(u16::to_le_bytes).collect() };
        let mut all = Vec::new();
        for (name, is) in &self.0 {
            let (id, body) = match *name {
                "TITLE" => (b"TIT2", wide(is)),
                "ARTIST" => (b"TPE1", wide(is)),
                "ENCODER" => (b"TSSE", wide(is)),
                // The language, and a description that is empty.
                "COMMENT" => (b"COMM", [b"eng".to_vec(), wide("\0"), wide(is)].concat()),
                own => (b"TXXX", [wide(&format!("{own}\0")), wide(is)].concat()),
            };
            all.extend(id);
            all.extend((body.len() as u32 + 1).to_be_bytes());
            // No flags, and UTF-16.
            all.extend([0, 0, 1]);
            all.extend(body);
        }
        let n = all.len() as u32;
        let mut out = b"ID3\x03\0\0".to_vec();
        out.extend([21, 14, 7, 0].map(|s| (n >> s & 0x7f) as u8));
        out.extend(all);
        out
    }
}

/// Appends a part of a WAV file. The next one begins at an even place, which is not counted.
pub(crate) fn chunk(out: &mut Vec<u8>, id: &[u8; 4], body: &[u8]) {
    if body.is_empty() {
        return;
    }
    out.extend(id);
    out.extend((body.len() as u32).to_le_bytes());
    out.extend(body);
    if body.len() % 2 == 1 {
        out.push(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Stage;
    use crate::file;

    fn demo(name: &str) -> (std::path::PathBuf, Song) {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata").join(name);
        let song = Song::open(&path).map_err(|e| e.to_string()).unwrap();
        (path, song)
    }

    fn told(name: &str, mode: Mode, o: &Options) -> Tags {
        let (path, song) = demo(name);
        Tags::of(&Made { song: &song, path: &path, mode, options: o, kind: "FLAC", bits: 24, seconds: 125.4, loud: Some(-14.26) })
    }

    #[test]
    fn a_file_tells_how_it_was_made() {
        let o = Options { quality: Quality::Best, headphones: true, stage: Stage::Triode, ..Options::default() };
        let t = told("demo.xm", Mode::Enhanced, &o);
        println!("{t:#?}");
        for (name, is) in [("SONG_FILE", "demo.xm"), ("SONG_LENGTH", "2:05"), ("EXPORT_FORMAT", "FLAC, 48000 Hz, 24 bits"), ("EXPORT_QUALITY", "best"), ("EXPORT_FOR", "headphones"), ("EXPORT_LOUDNESS", "-14.3 LUFS"), ("SOUND_MODE", "Enhanced")] {
            assert_eq!(t.get(name), Some(is));
        }
        assert!(t.get("SOUND_KNOBS").unwrap().ends_with("stage triode") && t.get("SOUND_ENHANCEMENTS").unwrap().starts_with("movement, varied hits"));
        assert_eq!(t.get("SOUND_PRESET"), None);
        assert_eq!(told("demo.xm", Mode::Enhanced, &preset::first(o)).get("SOUND_PRESET"), Some("Neutral"));
        // Nothing of a mode that was not chosen, and no Amiga for a song that never saw one.
        let t = told("demo.xm", Mode::Original, &o);
        assert!(["SOUND_ENHANCEMENTS", "SOUND_AMIGA", "SOUND_PRESET", "EXPORT_VOICES"].iter().all(|n| t.get(n).is_none()) && t.get("EXPORT_FOR") == Some("speakers"));
        let some = Options { heard: crate::Audible::only(|v| v != 1), ..o };
        let t = told("demo.mod", Mode::Original, &some);
        assert_eq!((t.get("SOUND_AMIGA"), t.get("EXPORT_VOICES")), (Some("A1200"), Some("only 1, 3, 4 of 4")));
        // A recording has none of what needs voices.
        let t = told("tone.flac", Mode::Enhanced, &o);
        assert!(!t.get("SOUND_KNOBS").unwrap().contains("depth") && t.get("SOUND_ENHANCEMENTS") == Some("none"));
    }

    /// The folder may have somebody's name in it.
    #[test]
    fn the_folder_is_never_told() {
        let folder = std::env::temp_dir().join(format!("Wavelodia-secret-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        for name in ["demo.mod", "tone.flac", "demo.ahx"] {
            let path = folder.join(name);
            std::fs::copy(demo(name).0, &path).unwrap();
            let song = Song::open(&path).map_err(|e| e.to_string()).unwrap();
            for mode in Mode::ALL {
                let t = Tags::of(&Made { song: &song, path: &path, mode, options: &Options::default(), kind: "WAV", bits: 16, seconds: 1.0, loud: None });
                assert!(t.0.iter().all(|(_, is)| !is.contains("secret") && !is.contains(['/', '\\'])), "{t:?}");
                assert_eq!(t.get("SONG_MD5").map(str::len), Some(32));
            }
        }
        std::fs::remove_dir_all(&folder).unwrap();
    }

    /// The parts of a WAV file, after its head.
    fn parts(x: &[u8]) -> Vec<(String, Vec<u8>)> {
        assert_eq!(u32::from_le_bytes(x[4..8].try_into().unwrap()) as usize, x.len() - 8);
        let (mut at, mut out) = (12, Vec::new());
        while at < x.len() {
            let n = u32::from_le_bytes(x[at + 4..at + 8].try_into().unwrap()) as usize;
            out.push((String::from_utf8(x[at..at + 4].to_vec()).unwrap(), x[at + 8..at + 8 + n].to_vec()));
            at += 8 + n + n % 2;
        }
        assert_eq!(at, x.len());
        out
    }

    #[test]
    fn title_and_artist_come_back_and_the_sound_is_the_same() {
        let x: Vec<[f32; 2]> = (0..9001).map(|i| [(i as f32 * 0.03).sin() * 0.5, (i as f32 * 0.07).sin() * 0.3]).collect();
        // Of odd and even length, and with letters from everywhere.
        for (title, artist) in [("Ærø", "Bj\u{f6}rn"), ("Tune", "Me"), ("\u{65e5}\u{672c} \u{1f3b9}", "a=b; c")] {
            let mut t = Tags::default();
            t.add("TITLE", title.into());
            t.add("ARTIST", artist.into());
            t.add("COMMENT", "one\ntwo".into());
            t.add("SONG_FILE", "x.mod".into());
            for (kind, bits) in [("wav", 16), ("wav", 24), ("flac", 16), ("flac", 24)] {
                let path = |n: &str| std::env::temp_dir().join(format!("wavelodia-tags-{}-{n}.{kind}", std::process::id()));
                file::write(&path("bare"), 44_100, bits, &x).unwrap();
                file::write_told(&path("told"), 44_100, bits, &x, &t).unwrap();
                let [bare, told] = ["bare", "told"].map(|n| {
                    let song = Song::open(&path(n)).map_err(|e| e.to_string()).unwrap();
                    let data = std::fs::read(path(n)).unwrap();
                    std::fs::remove_file(path(n)).unwrap();
                    (song, data)
                });
                assert_eq!((told.0.name(), told.0.author(), bare.0.name()), (title, artist, ""));
                let sound = |s: &Song| crate::engine::render(s, Mode::Original, &Options { rate: 44_100, max_seconds: f64::MAX, ..Options::default() });
                assert!(sound(&bare.0) == sound(&told.0) && sound(&bare.0).len() == x.len());
                if kind == "wav" {
                    let (a, b) = (parts(&bare.1), parts(&told.1));
                    assert_eq!(b.iter().map(|p| p.0.as_str()).collect::<Vec<_>>(), ["fmt ", "data", "LIST", "id3 "]);
                    assert_eq!((a.len(), &a[1].1), (2, &b[1].1));
                }
            }
        }
    }

    #[test]
    fn what_makes_no_sense_is_left_out() {
        let mut t = Tags::default();
        t.add("TITLE", " \0\n ".into());
        assert!(t.none() && t.info().is_empty() && t.id3().is_empty());
        t.add("TITLE", "x".repeat(5000));
        assert_eq!(t.get("TITLE").map(str::len), Some(LONGEST));
    }
}
