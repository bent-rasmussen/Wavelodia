//! What a song brings along: its sounds one by one, as its file has them, and what its composer wrote beside them.
use crate::formats::{aon, ml, s3m, tfmx, tracker::Loop, tracker::Bank};
use crate::engine::work::Heard;
use crate::song::Song;

/// So many columns has the picture of a sound.
pub const COLUMNS: usize = 62;

/// What a line of the list is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Sample,
    /// A row of so many waveforms, each with so many points.
    Waves(usize, usize),
    Made(Maker),
    /// There is no sound, only what somebody wrote in its place.
    Words,
    /// From here on they are instruments, which play the samples above.
    Instruments,
}

/// Sounds that have no points in the file, and what makes them while the song plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Maker {
    /// AHX: whether it takes a triangle, a sawtooth, a square and noise.
    Ahx([bool; 4]),
    /// The same four of StarTrekker, but a sine in place of the triangle, and one alone.
    StarTrekker(usize),
    /// The synthesizer of a sound card.
    Opl,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    /// By which `Heard` tells it. Nought if that is never told.
    pub id: u32,
    pub number: String,
    pub name: String,
    pub kind: Kind,
    pub points: usize,
    /// Which of them it goes round in.
    pub around: Option<[usize; 2]>,
    /// The lowest and the highest point in each column, where the strongest of all is 127.
    pub shape: Vec<[i8; 2]>,
    /// It is not worth a line if nobody hears it.
    pub spare: bool,
}

/// The lowest and highest of all points in each column. A sound that is no longer than that has some of them twice.
fn shape(points: &[f32]) -> Vec<[i8; 2]> {
    let top = points.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    if top <= 0.0 {
        return Vec::new();
    }
    let n = points.len();
    (0..COLUMNS).map(|i| {
        let (from, to) = (i * n / COLUMNS, (i + 1) * n / COLUMNS);
        let part = &points[from..to.max(from + 1)];
        let ends = part.iter().fold([f32::MAX, f32::MIN], |[a, b], v| [a.min(*v), b.max(*v)]);
        ends.map(|v| (v / top * 127.0) as i8)
    }).collect()
}

fn floats(points: &[i8]) -> Vec<f32> {
    points.iter().map(|&v| f32::from(v)).collect()
}

impl Listed {
    fn new(id: usize, number: String, name: &str, kind: Kind) -> Self {
        // What one would not see is left out, and the room before a name is not, for some draw with their names.
        let name: String = name.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
        Self { id: id as u32, number, name: name.trim_end().to_owned(), kind, points: 0, around: None, shape: Vec::new(), spare: false }
    }

    fn with(self, points: &[f32], around: Option<[usize; 2]>) -> Self {
        // A waveform goes round as a whole.
        let around = if matches!(self.kind, Kind::Waves(..)) { Some([0, points.len()]) } else { around };
        Self { points: points.len(), around: around.map(|a| a.map(|v| v.min(points.len()))).filter(|[a, b]| a < b), shape: shape(points), ..self }
    }

    /// Whether there is anything to tell about it.
    fn says(&self) -> bool {
        self.kind != Kind::Words || !self.name.trim().is_empty()
    }
}

fn numbered(n: usize) -> String {
    format!("{n:02}")
}

/// One of a tracker for the PC. What lies behind the end of its loop is there, and never heard.
fn tracked(l: Listed, bank: &dyn Bank, length: usize, around: Loop, ends: [usize; 2]) -> Listed {
    let sample = l.id as usize - 1;
    let points = bank.points(crate::formats::tracker::Path { sample, around: Loop::Not, begin: 0, end: length.saturating_sub(1) });
    l.with(&points[..length.min(points.len())], (around != Loop::Not).then_some(ends))
}

/// The names of instruments, unless they say no more than those of the samples do.
fn instruments<'a>(names: impl Iterator<Item = (usize, &'a str)>, samples: &[Listed]) -> Vec<Listed> {
    let told = |n: &str| samples.iter().any(|s| s.name.trim() == n.trim());
    let mut all: Vec<Listed> = names.filter(|(_, n)| !told(n)).map(|(i, n)| Listed::new(0, numbered(i), n, Kind::Words)).filter(Listed::says).collect();
    if !all.is_empty() {
        all.insert(0, Listed::new(0, String::new(), "", Kind::Instruments));
    }
    all
}

impl Song {
    /// Its sounds in the order of its file. TFMX has them all in one heap, and only what is `heard` tells where one begins.
    pub fn listed(&self, heard: &[Heard]) -> Vec<Listed> {
        let mut all: Vec<Listed> = match self {
            Self::Pt(s) => s.words.iter().enumerate().map(|(n, name)| {
                if let Some(wave) = s.makes(n) {
                    return Listed::new(0, numbered(n + 1), name, Kind::Made(Maker::StarTrekker(wave)));
                }
                match s.lies(n) {
                    Some((start, len, around)) => Listed::new(start + 1, numbered(n + 1), name, Kind::Sample).with(&floats(&s.memory[start..start + len]), around),
                    None => Listed::new(0, numbered(n + 1), name, Kind::Words),
                }
            }).collect(),
            Self::It(s) => s.samples.iter().enumerate().map(|(n, one)| {
                if !one.there() || one.length == 0 {
                    return Listed::new(0, numbered(n + 1), &one.name, Kind::Words);
                }
                // After the key is let go, or as long as it is held if that is all there is.
                let paths = [true, false].map(|off| crate::formats::it::path(n, one, off));
                let path = paths.into_iter().find(|p| p.around != Loop::Not).unwrap_or(paths[0]);
                tracked(Listed::new(n + 1, numbered(n + 1), &one.name, Kind::Sample), &**s, one.length as usize, path.around, [path.begin, path.end])
            }).collect(),
            Self::S3m(s) => s.instruments.iter().enumerate().map(|(n, one)| match one.kind {
                s3m::Kind::Sample if one.length > 0 => {
                    let around = if one.around.is_some() { Loop::Forward } else { Loop::Not };
                    tracked(Listed::new(n + 1, numbered(n + 1), &one.name, Kind::Sample), &**s, one.length, around, one.around.unwrap_or_default())
                }
                s3m::Kind::Fm(_) => Listed::new(0, numbered(n + 1), &one.name, Kind::Made(Maker::Opl)),
                _ => Listed::new(0, numbered(n + 1), &one.name, Kind::Words),
            }).collect(),
            Self::Xm(s) => {
                const EACH: usize = crate::formats::xm::SAMPLES;
                let mut all = Vec::new();
                for (i, one) in s.instruments.iter().enumerate().skip(1).filter_map(|(i, one)| Some((i, one.as_ref()?))) {
                    let sounds: Vec<_> = one.samples.iter().enumerate().filter(|(_, s)| s.end > 0).collect();
                    let list = |n: usize, number: String, name: &str| {
                        let one = &one.samples[n];
                        tracked(Listed::new(i * EACH + n + 1, number, name, Kind::Sample), &**s, one.length.max(one.end), one.around, [one.begin, one.end])
                    };
                    match &sounds[..] {
                        [] => all.push(Listed::new(0, numbered(i), &one.name, Kind::Words)),
                        // One sample has one line.
                        [(n, alone)] => all.push(list(*n, numbered(i), if one.name.trim().is_empty() { &alone.name } else { &one.name })),
                        _ => {
                            all.push(Listed::new(0, numbered(i), &one.name, Kind::Words));
                            all.extend(sounds.iter().enumerate().map(|(k, (n, sound))| list(*n, format!("{i:02}.{}", k + 1), &sound.name)));
                        }
                    }
                }
                all
            }
            Self::Ml(s) => s.samples.iter().enumerate().skip(1).map(|(n, one)| {
                let l = Listed::new(n, numbered(n), &one.name, Kind::Sample);
                if one.data.len() == ml::OCTAVES {
                    // The same waveform is there again in other octaves.
                    return Listed { kind: Kind::Waves(1, 256), ..l }.with(&floats(&one.data[..256]), None);
                }
                let around = [one.repeat_start, one.repeat_start + 2 * usize::from(one.repeat_length)];
                l.with(&floats(&one.data), (one.repeat_length > 1).then_some(around))
            }).collect(),
            Self::Aon(s) => s.instruments.iter().enumerate().map(|(n, one)| {
                let name = s.names.get(n).map_or("", |n| &**n);
                let wave = s.waves.get(one.wave).map_or(&[][..], |w| w);
                let l = |kind| Listed::new(n + 1, numbered(n + 1), name, kind);
                match one.kind {
                    aon::Kind::Sample { start, length, loop_start, loop_length } => {
                        let [start, length, from, long] = [start, length, loop_start, loop_length].map(|v| 2 * v as usize);
                        // Its loop is counted from the beginning of the wave, and one that comes later is played to its end.
                        let end = if long > 0 && from > 0 { from.saturating_add(long) } else { start.saturating_add(length) }.min(wave.len());
                        let points = &wave[start.min(end)..end];
                        let from = from.saturating_sub(start);
                        if points.is_empty() { l(Kind::Words) } else { l(Kind::Sample).with(&floats(points), (long > 2).then_some([from, from.saturating_add(long)])) }
                    }
                    aon::Kind::Synth(y) => {
                        let long = 2 * usize::from(y.length);
                        if long == 0 || wave.len() < long { l(Kind::Words) } else { l(Kind::Waves(wave.len() / long, long)).with(&floats(wave), None) }
                    }
                }
            }).collect(),
            Self::Fc(s) => (0..s.sounds()).filter_map(|n| {
                let ((start, len, around), wave) = (s.lies(n)?, s.waves(n));
                let points = floats(&s.memory[start..start + len]);
                Some(Listed { spare: wave, ..Listed::new(n + 1, numbered(n), "", if wave { Kind::Waves(1, len) } else { Kind::Sample }).with(&points, around) })
            }).collect(),
            Self::Tfmx(s) if s.kind != tfmx::Kind::Atari => heard.iter().filter_map(|h| {
                let ([start, len], around) = h.lies?;
                let points = floats(s.samples.get(start..start + len)?);
                Some(Listed::new(h.id as usize, format!("${start:05X}"), "", Kind::Sample).with(&points, around.map(|a| a.map(|v| v.saturating_sub(start)))))
            }).collect(),
            Self::Ahx(s) => s.instruments.iter().enumerate().map(|(n, one)| Listed::new(n + 1, numbered(n + 1), s.names.get(n).map_or("", |n| &**n), Kind::Made(Maker::Ahx(one.waves())))).collect(),
            Self::Tfmx(_) | Self::Audio(_) => Vec::new(),
        };
        all.retain(Listed::says);
        let more = match self {
            Self::It(s) => instruments(s.instruments.iter().enumerate().map(|(n, i)| (n + 1, &*i.name)), &all),
            Self::Ml(s) => instruments(s.instruments.iter().enumerate().skip(1).map(|(n, i)| (n, &*i.name)), &all),
            _ => Vec::new(),
        };
        all.extend(more);
        all
    }

    /// What its composer wrote to whoever plays it, line by line. `None` if the format has no room for that.
    pub fn letter(&self) -> Option<Vec<String>> {
        let lines = match self {
            Self::It(s) => &s.letter,
            Self::Aon(s) => &s.remark,
            Self::Ml(s) => &s.letter,
            _ => return None,
        };
        // Nothing but empty lines is nothing, and so are those before the first and after the last.
        let full = |l: &String| !l.trim().is_empty();
        let (first, last) = (lines.iter().position(full), lines.iter().rposition(full));
        Some(first.zip(last).map_or(Vec::new(), |(a, b)| lines[a..=b].to_vec()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{struck::Struck, work::work};
    use std::path::PathBuf;

    fn data(name: &str) -> PathBuf {
        PathBuf::from(format!("{}/testdata/{name}", env!("CARGO_MANIFEST_DIR")))
    }

    /// Every sound that a voice plays is in the list, with a rate that a sound can have, and the list has what is counted elsewhere.
    #[test]
    fn what_is_heard_is_in_the_list() {
        for name in ["demo.mod", "demo.xm", "demo.it", "stereo.it", "demo.s3m", "demo4.ml", "demo8.ml", "demo4.aon", "demo8.aon", "demo.fc", "demo.tfx", "demo.ahx"] {
            let path = data(name);
            if !path.exists() {
                continue;
            }
            let song = Song::open(&path).map_err(|e| e.to_string()).unwrap();
            let heard = work(&song, 0, 60.0, &Struck::default(), &|| true).heard;
            let all = song.listed(&heard);
            println!("{name}: {} in the list, {} heard, {:?}", all.len(), heard.len(), song.letter());
            assert!(!heard.is_empty(), "{name}");
            for h in &heard {
                let l = all.iter().find(|l| l.id == h.id).unwrap_or_else(|| panic!("{name}: {} is heard and not in the list", h.id));
                let made = matches!(l.kind, Kind::Made(_));
                assert!(made || l.points > 0 && (50.0..=500_000.0).contains(&h.rates[0]) && h.rates[0] <= h.rates[1], "{name}: {l:?} {h:?}");
            }
            for l in &all {
                println!("  {:5} {:24} {:?} {} {:?} {:?}", l.number, l.name, l.kind, l.points, l.around, heard.iter().find(|h| h.id == l.id).map(|h| (h.rates, h.finds)));
                assert!(l.shape.is_empty() || l.shape.len() == COLUMNS);
                assert!(l.around.is_none_or(|[a, b]| a < b && b <= l.points), "{name}: {l:?}");
            }
            let mut ids: Vec<u32> = all.iter().map(|l| l.id).filter(|i| *i > 0).collect();
            let n = ids.len();
            ids.sort_unstable();
            ids.dedup();
            assert_eq!(ids.len(), n, "{name}: two of them have the same number");
        }
        assert!(Song::open(&data("tone.flac")).ok().unwrap().listed(&[]).is_empty());
    }

    /// `SONGS` is a file of paths.
    #[test]
    #[ignore = "asks for songs"]
    fn what_is_listed() {
        for path in std::fs::read_to_string(std::env::var("SONGS").unwrap()).unwrap().lines() {
            let Ok(song) = Song::open(path.as_ref()) else { continue };
            let heard = work(&song, 0, 120.0, &Struck::default(), &|| true).heard;
            println!("{path}");
            for l in song.listed(&heard) {
                println!("  {:6} {:24} {:7} {:?} {:?}", l.number, l.name, l.points, l.around, heard.iter().find(|h| h.id == l.id).map(|h| h.finds));
            }
        }
    }

    /// Damaged files have a list and a letter, or none, and are listened to without a panic. Nothing in them is longer than it is.
    #[test]
    fn damaged_songs_have_a_list_too() {
        let songs = ["torture1.mod", "torture1.xm", "torture1.it", "torture1.s3m", "torture1.ml", "torture1.aon", "torture1.fc", "torture1.smod", "torture1.tfx", "torture1.ahx"];
        let one = |name: &str| {
            let good = std::fs::read(data(name)).unwrap();
            let mut seed = 1u32;
            let mut random = || {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (seed >> 8) as usize
            };
            let mut loaded = 0;
            for round in 0..200 {
                let mut b = good.clone();
                for _ in 0..1 + random() % 40 {
                    // The names, lengths and loops are near the beginning of most of them.
                    let at = 4 + random() % (if round % 2 == 0 { b.len().min(0x600) } else { b.len() } - 4);
                    b[at] = random() as u8;
                }
                if round % 5 == 0 {
                    b.truncate(random() % good.len());
                }
                let Ok(song) = Song::load(&b) else { continue };
                loaded += 1;
                let heard = if round % 10 == 1 { work(&song, 0, 2.0, &Struck::default(), &|| true).heard } else { Vec::new() };
                for l in song.listed(&heard) {
                    assert!(l.around.is_none_or(|[a, b]| a < b && b <= l.points) && [0, COLUMNS].contains(&l.shape.len()), "{name}, round {round}: {l:?}");
                }
                song.letter();
            }
            println!("{name}: {loaded} still loaded");
            loaded
        };
        let loaded: usize = std::thread::scope(|s| {
            let parts: Vec<_> = songs.chunks(3).map(|part| s.spawn(move || part.iter().map(|n| one(n)).sum::<usize>())).collect();
            parts.into_iter().map(|t| t.join().unwrap()).sum()
        });
        assert!(loaded > 500, "only {loaded} damaged songs still loaded");
    }

    #[test]
    fn a_picture_has_the_ends_of_each_part() {
        let long: Vec<f32> = (0..6200).map(|i| if i < 3100 { 0.5 } else { -0.25 }).collect();
        let s = shape(&long);
        assert_eq!((s.len(), s[0], s[61]), (COLUMNS, [127, 127], [-63, -63]));
        // A waveform of a few points is drawn in steps, and silence is not drawn.
        assert_eq!(shape(&[1.0, -1.0]).iter().filter(|c| c[0] > 0).count(), COLUMNS / 2);
        assert!(shape(&[0.0; 100]).is_empty() && shape(&[]).is_empty());
    }

    #[test]
    fn instruments_are_only_named_if_that_is_new() {
        let samples = [Listed::new(1, "01".into(), "bass ", Kind::Sample)];
        let told = |names: &[&'static str]| instruments(names.iter().copied().enumerate().map(|(n, i)| (n + 1, i)), &samples).iter().map(|l| format!("{} {}", l.number, l.name)).collect::<Vec<_>>();
        assert!(told(&["bass", "", "  "]).is_empty());
        assert_eq!(told(&["bass", "hello", "all"]), [" ", "02 hello", "03 all"]);
    }
}
