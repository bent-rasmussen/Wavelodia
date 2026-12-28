//! What was played last, so that the program can begin where it was left.
use wavelodia::preset;
use std::path::{Path, PathBuf, absolute};

#[derive(Clone, Debug, PartialEq)]
pub struct Last {
    pub folder: PathBuf,
    /// Whether the list also had what lies in the folders below it.
    pub deep: bool,
    pub song: PathBuf,
    /// Which of its tunes, and how many seconds into it.
    pub tune: usize,
    pub at: f64,
}

impl Last {
    /// Nothing if it cannot be found again, for instance because of a line break in its name.
    pub fn new(folder: &Path, deep: bool, song: &Path, tune: usize, at: f64) -> Option<Self> {
        // The program may be started from somewhere else next time.
        let whole = |p: &Path| absolute(Path::new(".").join(p)).ok();
        let last = Self { folder: whole(folder)?, deep, song: whole(song)?, tune, at: at.round() };
        (Self::read(&last.write()?).as_ref() == Some(&last)).then_some(last)
    }

    pub fn write(&self) -> Option<String> {
        Some(format!("folder = {}\nbelow = {}\nsong = {}\ntune = {}\nat = {:.0}\n", self.folder.to_str()?, if self.deep { "yes" } else { "no" }, self.song.to_str()?, self.tune + 1, self.at))
    }

    fn read(text: &str) -> Option<Self> {
        let value = |name: &str| text.lines().find_map(|l| l.strip_prefix(name)?.strip_prefix(" = "));
        let path = |name| value(name).map(PathBuf::from).filter(|p| p.is_absolute());
        Some(Self { folder: path("folder")?, deep: value("below") == Some("yes"), song: path("song")?,
            tune: value("tune").and_then(|v| v.parse::<usize>().ok()?.checked_sub(1)).unwrap_or(0),
            at: value("at").and_then(|v| v.parse().ok()).filter(|v| (0.0..1e6).contains(v)).unwrap_or(0.0),
        })
    }

    pub fn load() -> Option<Self> {
        Self::read(&preset::kept("last").ok()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comes_back_as_it_was() {
        let root = std::env::temp_dir();
        for (deep, song) in [(true, "Ærø = 3/a song.mod"), (false, "mdat. two  spaces ")] {
            let last = Last::new(&root, deep, &root.join(song), 2, 61.4).unwrap();
            assert_eq!(Last::read(&last.write().unwrap()), Some(last.clone()));
            assert_eq!((last.folder, last.deep, last.tune, last.at), (root.clone(), deep, 2, 61.0));
        }
        // From where the program is, and from an empty path, which is the same place.
        let here = Last::new(Path::new(""), false, Path::new("a.mod"), 0, 0.0).unwrap();
        assert_eq!(here.song.parent(), Some(&*std::env::current_dir().unwrap()));
        assert_eq!(here.folder, std::env::current_dir().unwrap());
        assert_eq!(Last::new(&root, true, &root.join("two\nlines"), 0, 0.0), None);
    }

    #[test]
    fn a_file_that_makes_no_sense_is_as_good_as_none() {
        // From before the tune and the place were told, or with nonsense for them.
        let last = Last::new(&std::env::temp_dir(), true, &std::env::temp_dir().join("a.mod"), 0, 0.0).unwrap();
        let short: String = last.write().unwrap().lines().take(3).map(|l| format!("{l}\n")).collect();
        assert!(Last::read(&short) == Some(last.clone()) && Last::read(&format!("{short}tune = 0\nat = NaN\n")) == Some(last));
        for text in ["", "folder = \nsong = \n", "folder = somewhere\nsong = a.mod\n", "song = a", "\u{0}\u{1}= = =\n"] {
            assert_eq!(Last::read(text), None);
        }
    }
}
