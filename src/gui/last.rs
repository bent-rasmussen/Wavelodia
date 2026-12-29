//! What was played last, so that the program can begin where it was left.
use crate::songs::Root;
use wavelodia::preset;
use std::path::{Path, PathBuf, absolute};

#[derive(Clone, Debug, PartialEq)]
pub struct Last {
    /// The folders and lists that were open, if any.
    pub roots: Vec<Root>,
    pub song: PathBuf,
    /// Which of its tunes, and how many seconds into it.
    pub tune: usize,
    pub at: f64,
}

impl Last {
    /// Nothing if it cannot be found again, for instance because of a line break in its name.
    pub fn new(roots: &[Root], song: &Path, tune: usize, at: f64) -> Option<Self> {
        // The program may be started from somewhere else next time.
        let whole = |p: &Path| absolute(Path::new(".").join(p)).ok();
        let roots = roots.iter().map(|r| Some(Root { path: whole(&r.path)?, deep: r.deep, out: r.out.iter().map(|o| whole(o)).collect::<Option<_>>()? })).collect::<Option<_>>()?;
        let last = Self { roots, song: whole(song)?, tune, at: at.round() };
        (Self::read(&last.write()?).as_ref() == Some(&last)).then_some(last)
    }

    /// The first folder has two lines, which is all that versions before there could be more of them know.
    pub fn write(&self) -> Option<String> {
        let yes = |r: &Root| if r.deep { "yes" } else { "no" };
        let mut text = String::new();
        if let Some(first) = self.roots.first() {
            text += &format!("folder = {}\nbelow = {}\n", first.path.to_str()?, yes(first));
        }
        text += &format!("song = {}\ntune = {}\nat = {:.0}\n", self.song.to_str()?, self.tune + 1, self.at);
        for r in self.roots.iter().skip(1) {
            text += &format!("also = {} {}\n", yes(r), r.path.to_str()?);
        }
        for o in self.roots.iter().flat_map(|r| &r.out) {
            text += &format!("without = {}\n", o.to_str()?);
        }
        Some(text)
    }

    fn read(text: &str) -> Option<Self> {
        let value = |name: &str| text.lines().find_map(|l| l.strip_prefix(name)?.strip_prefix(" = "));
        let whole = |p: &str| Some(PathBuf::from(p)).filter(|p| p.is_absolute());
        let first = value("folder").and_then(whole).map(|path| Root { path, deep: value("below") == Some("yes"), out: Vec::new() });
        let more = text.lines().filter_map(|l| {
            let (deep, path) = l.strip_prefix("also = ")?.split_once(' ')?;
            Some(Root { path: whole(path)?, deep: deep == "yes", out: Vec::new() })
        });
        let mut roots: Vec<Root> = first.into_iter().chain(more).collect();
        for out in text.lines().filter_map(|l| whole(l.strip_prefix("without = ")?)) {
            if let Some(r) = roots.iter_mut().find(|r| r.holds(&out)) {
                r.out.push(out);
            }
        }
        Some(Self { roots, song: value("song").and_then(whole)?,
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
            let roots = [Root { path: root.clone(), deep, out: if deep { vec![root.join("not this"), root.join("nor = that")] } else { Vec::new() } }, Root { path: root.join("two  a = b"), deep: true, ..Root::default() }, Root { path: root.join("x.m3u8"), ..Root::default() }];
            let last = Last::new(&roots, &root.join(song), 2, 61.4).unwrap();
            assert_eq!(Last::read(&last.write().unwrap()), Some(last.clone()));
            assert_eq!((&last.roots[..], last.tune, last.at), (&roots[..], 2, 61.0));
        }
        // From where the program is, and from an empty path, which is the same place.
        let here = Last::new(&[Root::default()], Path::new("a.mod"), 0, 0.0).unwrap();
        assert_eq!(here.song.parent(), Some(&*std::env::current_dir().unwrap()));
        assert_eq!(here.roots[0].path, std::env::current_dir().unwrap());
        let all = |p: &Path| [Root { path: p.into(), deep: true, ..Root::default() }];
        assert!(Last::new(&all(&root), &root.join("two\nlines"), 0, 0.0).is_none() && Last::new(&all(&root.join("two\nlines")), &root, 0, 0.0).is_none());
        assert!(Last::new(&[], &root.join("a.mod"), 0, 0.0).is_some_and(|l| l.roots.is_empty()));
    }

    #[test]
    fn a_file_that_makes_no_sense_is_as_good_as_none() {
        // From before the tune and the place were told, or with nonsense for them.
        let last = Last::new(&[Root { path: std::env::temp_dir(), deep: true, ..Root::default() }], &std::env::temp_dir().join("a.mod"), 0, 0.0).unwrap();
        let short: String = last.write().unwrap().lines().take(3).map(|l| format!("{l}\n")).collect();
        assert!(Last::read(&short) == Some(last.clone()) && Last::read(&format!("{short}tune = 0\nat = NaN\n")) == Some(last));
        for text in ["", "folder = \nsong = \n", "folder = somewhere\nsong = a.mod\n", "song = a", "\u{0}\u{1}= = =\n"] {
            assert_eq!(Last::read(text), None);
        }
    }
}
