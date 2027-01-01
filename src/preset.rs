//! Settings of all the knobs that belong together, under a name.
//! The user's own are kept as plain text, one on each line, in the user's settings, or beside the program if a file lies there:
//! `My sound = width 0.60, depth 0.70, room 1.00, bass 0.30, body 0.30, strings 0.00, punch 0.40, warmth 0.50, stage tape`
use crate::engine::{Options, Stage};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq)]
pub struct Preset {
    pub name: String,
    /// What it is good for; empty for the user's own.
    pub hint: &'static str,
    pub sound: Sound,
}

/// What a preset sets. Headphones and balance are left alone: those depend on the listener and the song.
#[derive(Debug, Clone, Copy)]
pub struct Sound {
    /// Width, depth, room, bass, body, strings, punch and warmth.
    knobs: [f32; 8],
    stage: Stage,
}

const NAMES: [&str; 8] = ["width", "depth", "room", "bass", "body", "strings", "punch", "warmth"];
const LIMITS: [f32; 8] = [1.0, 1.0, 2.0, 1.0, 1.0, 1.0, 1.0, 1.0];

impl PartialEq for Sound {
    /// Equal when nobody could tell them apart.
    fn eq(&self, other: &Self) -> bool {
        self.stage == other.stage && self.knobs.iter().zip(&other.knobs).all(|(a, b)| (a - b).abs() < 0.005)
    }
}

impl Sound {
    pub fn of(o: &Options) -> Self {
        Self { knobs: [o.width, o.depth, o.room, o.bass, o.body, o.strings, o.punch, o.warmth], stage: o.stage }
    }

    pub fn on(self, o: Options) -> Options {
        let [width, depth, room, bass, body, strings, punch, warmth] = self.knobs;
        Options { width, depth, room, bass, body, strings, punch, warmth, stage: self.stage, ..o }
    }

    pub fn write(&self) -> String {
        let knobs: Vec<String> = NAMES.iter().zip(self.knobs).map(|(n, v)| format!("{n} {v:.2}")).collect();
        format!("{}, stage {}", knobs.join(", "), self.stage.name())
    }

    /// Anything missing or unknown stays as in the standard sound.
    pub fn read(s: &str) -> Self {
        let mut sound = Self::of(&Options::default());
        for (name, value) in s.split(',').filter_map(|p| p.trim().split_once(' ')) {
            if let Some(i) = NAMES.iter().position(|n| *n == name) {
                if let Some(v) = value.trim().parse::<f32>().ok().filter(|v| v.is_finite()) {
                    sound.knobs[i] = v.clamp(0.0, LIMITS[i]);
                }
            } else if let Some(s) = Stage::ALL.into_iter().find(|s| name == "stage" && s.name() == value.trim()) {
                sound.stage = s;
            }
        }
        sound
    }
}

/// The presets that come with the program. It begins with the first.
pub fn built_in() -> Vec<Preset> {
    let make = |name: &str, hint, knobs, stage| Preset { name: name.into(), hint, sound: Sound { knobs, stage } };
    let usual = Sound::of(&Options::default());
    //                        width depth room  bass  body  strs  punch warmth
    vec![
        make("Neutral", "Clean and dry, with only a hint of room", [0.60, 0.30, 0.35, 0.0, 0.0, 0.0, 0.0, 0.50], Stage::Off),
        make("Standard", "A bit of everything", usual.knobs, usual.stage),
        make("Warm Tape", "Full bass and rounded tops", [0.60, 0.70, 0.90, 0.45, 0.30, 0.0, 0.30, 0.80], Stage::Tape),
        make("Valve", "Soft and close, with body", [0.55, 0.60, 0.80, 0.35, 0.40, 0.0, 0.35, 0.65], Stage::Triode),
        make("Power Amp", "Tight and forward, for drums and leads", [0.65, 0.50, 0.60, 0.40, 0.20, 0.0, 0.70, 0.60], Stage::PushPull),
        make("Close Up", "Dry and direct, right in front of you", [0.50, 0.15, 0.20, 0.30, 0.35, 0.0, 0.60, 0.50], Stage::Transformer),
        make("Wide Room", "Large, deep and airy", [0.90, 1.00, 1.60, 0.30, 0.30, 0.0, 0.35, 0.40], Stage::Tape),
        make("Late Night", "Gentle, with bass that holds up at low volume", [0.45, 0.80, 0.80, 0.55, 0.40, 0.0, 0.10, 0.40], Stage::Triode),
        make("Open Strings", "Strings ring along with the tune, unplayed", [0.65, 0.70, 0.90, 0.30, 0.35, 0.60, 0.35, 0.40], Stage::Tape),
    ]
}

/// A name as it can stand in the file.
pub fn tidy(name: &str) -> String {
    let name: String = name.chars().map(|c| if c.is_control() || c == '=' { ' ' } else { c }).take(40).collect();
    name.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Gives one of the presets another name. Tells whether it has become another, or else which one has that name already.
pub fn rename(all: &mut [Preset], which: usize, name: &str) -> Result<bool, usize> {
    let name = tidy(name);
    if name.is_empty() || name == all[which].name {
        return Ok(false);
    }
    match all.iter().enumerate().position(|(i, p)| i != which && p.name.to_lowercase() == name.to_lowercase()) {
        Some(other) => Err(other),
        None => {
            all[which].name = name;
            Ok(true)
        }
    }
}

fn read_all(text: &str) -> Vec<Preset> {
    let own = text.lines().filter(|l| !l.trim_start().starts_with('#')).filter_map(|l| l.split_once('='));
    own.map(|(name, s)| Preset { name: tidy(name), hint: "", sound: Sound::read(s) }).filter(|p| !p.name.is_empty()).collect()
}

fn write_all(own: &[Preset]) -> String {
    own.iter().map(|p| format!("{} = {}\n", p.name, p.sound.write())).collect()
}

/// Where the program keeps something of the user's.
fn file(name: &str) -> std::io::Result<PathBuf> {
    // Whoever carries the program around on a stick puts an empty file for the presets there.
    if let Some(presets) = std::env::current_exe().ok().map(|p| p.with_file_name("wavelodia-presets.txt")).filter(|p| p.is_file()) {
        return Ok(presets.with_file_name(format!("wavelodia-{name}.txt")));
    }
    // Programs often lie where their user may not write, and are replaced by newer ones.
    let folder = |name| std::env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute());
    let settings = if cfg!(windows) {
        folder("APPDATA")
    } else if cfg!(target_os = "macos") {
        folder("HOME").map(|home| home.join("Library/Application Support"))
    } else {
        folder("XDG_CONFIG_HOME").or_else(|| Some(folder("HOME")?.join(".config")))
    };
    Ok(settings.ok_or_else(|| std::io::Error::other("there is no home folder"))?.join("wavelodia").join(format!("{name}.txt")))
}

/// What was written there.
pub fn kept(name: &str) -> std::io::Result<String> {
    std::fs::read_to_string(file(name)?)
}

pub fn keep(name: &str, text: &str) -> std::io::Result<()> {
    // Written beside the old file first, so that a failure cannot leave half of one.
    let (path, new) = (file(name)?, file(name)?.with_extension("new"));
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    std::fs::write(&new, text)?;
    std::fs::rename(new, path)
}

/// Puts this after what is there already.
pub fn add(name: &str, line: &str) -> std::io::Result<()> {
    let path = file(name)?;
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    // In one piece, for another window may write there too.
    std::io::Write::write_all(&mut std::fs::OpenOptions::new().create(true).append(true).open(path)?, line.as_bytes())
}

/// `o` with the sound that the program begins with.
pub fn first(o: Options) -> Options {
    built_in()[0].sound.on(o)
}

/// The user's own presets; none if there are none yet.
pub fn load() -> Vec<Preset> {
    kept("presets").map(|t| read_all(&t)).unwrap_or_default()
}

pub fn save(own: &[Preset]) -> std::io::Result<()> {
    keep("presets", &write_all(own))
}

pub fn find(name: &str) -> Option<Preset> {
    let plain = |s: &str| s.to_lowercase().replace([' ', '-'], "");
    built_in().into_iter().chain(load()).find(|p| plain(&p.name) == plain(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_begins_with_neutral() {
        let o = first(Options { rate: 96_000, ..Options::default() });
        assert_eq!((built_in()[0].name.as_str(), o.rate, o.stage), ("Neutral", 96_000, Stage::Off));
        assert_eq!(Sound::of(&o), find("neutral").unwrap().sound);
        // What a preset does not say is as in Standard, or the user's own would change.
        assert_eq!(Sound::read(""), find("standard").unwrap().sound);
    }

    #[test]
    fn presets_survive_being_written_and_read() {
        let all = built_in();
        let back = read_all(&write_all(&all));
        assert_eq!(all.len(), back.len());
        for (a, b) in all.iter().zip(&back) {
            assert_eq!((&a.name, a.sound), (&b.name, b.sound));
            assert_eq!(Sound::of(&a.sound.on(Options::default())), a.sound);
        }
        assert_eq!((all[1].name.as_str(), all[1].sound), ("Standard", Sound::of(&Options::default())));
        assert!(all.iter().enumerate().all(|(i, a)| all[..i].iter().all(|b| a.sound != b.sound && a.name != b.name)));
    }

    #[test]
    fn a_new_name_takes_no_other_preset_away() {
        let mut all = read_all("One = width 0.10\nTwo = width 0.20\n");
        let sounds = [all[0].sound, all[1].sound];
        assert_eq!(rename(&mut all, 0, " two "), Err(1));
        assert_eq!((rename(&mut all, 0, "  "), rename(&mut all, 0, "One ")), (Ok(false), Ok(false)));
        // Only the letters' size, and a sign that the file cannot hold.
        assert_eq!((rename(&mut all, 0, "ONE"), rename(&mut all, 1, "2 = two")), (Ok(true), Ok(true)));
        assert_eq!((all[0].name.as_str(), all[1].name.as_str()), ("ONE", "2 two"));
        assert_eq!([all[0].sound, all[1].sound], sounds);
    }

    #[test]
    fn a_file_written_by_hand_does_no_harm() {
        let p = read_all("# mine\n\n  Loud  one = room 9, bass x, warmth NaN, stage valve, punch 0.9\nnonsense\n = width 1\nEmpty =\n");
        assert_eq!(p.len(), 2);
        let o = p[0].sound.on(Options::default());
        assert_eq!((p[0].name.as_str(), o.room, o.bass, o.warmth, o.punch, o.stage), ("Loud one", 2.0, 0.3, 0.5, 0.9, Stage::Tape));
        assert_eq!(p[1].sound, Sound::of(&Options::default()));
        assert_eq!(tidy(" a = b\n"), "a b");
    }
}
