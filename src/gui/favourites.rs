//! The songs that the user has marked. What is in a file tells which song it is, so a mark is still there when the song
//! lies somewhere else or has another name.
use std::collections::{HashMap, HashSet};
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use wavelodia::preset;

/// Where they are written down.
const KEPT: &str = "favourites";

/// How long a file is, and what is in it, in short.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Print {
    size: u64,
    sum: u64,
}

impl Print {
    pub fn of(path: &Path) -> std::io::Result<Self> {
        let (mut file, mut part) = (std::fs::File::open(path)?, vec![0; 1 << 16]);
        // FNV-1a, which will be the same in every version of the program.
        let (mut size, mut sum) = (0, 0xcbf2_9ce4_8422_2325_u64);
        loop {
            match file.read(&mut part) {
                Ok(0) => return Ok(Self { size, sum }),
                Ok(n) => {
                    size += n as u64;
                    sum = part[..n].iter().fold(sum, |s, b| (s ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3));
                }
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
    }

    /// Of a line like `123456 0123456789abcdef name`.
    fn read(line: &str) -> Option<(Self, &str)> {
        let (size, rest) = line.trim_start().split_once(' ')?;
        let (sum, name) = rest.split_once(' ').unwrap_or((rest, ""));
        let sum = Some(sum).filter(|s| s.len() == 16).and_then(|s| u64::from_str_radix(s, 16).ok())?;
        Some((Self { size: size.parse().ok()?, sum }, name))
    }
}

#[derive(Clone, Default)]
pub struct Favourites {
    all: HashSet<Print>,
    /// Only files as long as one of these have to be read to know.
    sizes: HashMap<u64, usize>,
}

impl Favourites {
    pub fn load() -> Self {
        preset::kept(KEPT).map(|t| Self::read(&t)).unwrap_or_default()
    }

    fn read(text: &str) -> Self {
        let mut all = Self::default();
        text.lines().filter_map(Print::read).for_each(|(p, _)| all.mark(p, true));
        all
    }

    pub fn mark(&mut self, p: Print, on: bool) {
        if on && self.all.insert(p) {
            *self.sizes.entry(p.size).or_default() += 1;
        } else if !on && self.all.remove(&p) {
            *self.sizes.entry(p.size).or_default() -= 1;
        }
    }

    pub fn has(&self, p: Option<Print>) -> bool {
        p.is_some_and(|p| self.all.contains(&p))
    }

    /// What is in this file, if it is as long as one of them.
    pub fn look(&self, path: &Path, size: u64) -> Option<Print> {
        self.sizes.get(&size).filter(|n| **n > 0).and_then(|_| Print::of(path).ok())
    }
}

/// The text with this one marked, or not any more. Whatever else is written there stays.
fn marked(text: &str, p: Print, name: Option<&str>) -> String {
    let name: Option<String> = name.map(|n| n.chars().map(|c| if c.is_control() { ' ' } else { c }).collect());
    let new = name.map(|n| format!("{} {:016x} {n}", p.size, p.sum));
    text.lines().filter(|l| Print::read(l).is_none_or(|r| r.0 != p)).map(str::to_owned).chain(new).map(|l| l + "\n").collect()
}

/// A song that has been marked, or is no longer.
pub struct Mark {
    pub print: Print,
    pub on: bool,
    /// The same song wherever it is in the list.
    pub same: Vec<PathBuf>,
}

/// Marks a song and writes that down, if anything is to be. `beside` are those that may be the same.
pub fn mark(path: &Path, on: bool, beside: Vec<PathBuf>, keep: bool) -> Result<Mark, String> {
    static TURN: Mutex<()> = Mutex::new(());
    let _turn = TURN.lock();
    let print = Print::of(path).map_err(|e| e.to_string())?;
    if keep {
        // Read again each time, for another window may have marked something too.
        let text = match preset::kept(KEPT) {
            Err(e) if e.kind() == ErrorKind::NotFound => String::new(),
            t => t.map_err(|e| e.to_string())?,
        };
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        preset::keep(KEPT, &marked(&text, print, on.then_some(&*name))).map_err(|e| e.to_string())?;
    }
    let same = beside.into_iter().filter(|p| p == path || Print::of(p).is_ok_and(|p| p == print)).collect();
    Ok(Mark { print, on, same })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_song_is_known_by_what_is_in_it() {
        let root = std::env::temp_dir().join(format!("wavelodia-favourites-{}", std::process::id()));
        std::fs::create_dir_all(root.join("b")).unwrap();
        let [one, other, renamed, changed] = ["one.mod", "b/one.mod", "b/two.mod", "changed.mod"].map(|n| root.join(n));
        // Longer than what is read at a time.
        let mut data: Vec<u8> = (0..200_000u32).map(|i| (i * i >> 7) as u8).collect();
        for p in [&one, &other, &renamed] {
            std::fs::write(p, &data).unwrap();
        }
        *data.last_mut().unwrap() ^= 1;
        std::fs::write(&changed, &data).unwrap();
        let all = vec![one.clone(), other.clone(), renamed.clone(), changed.clone()];
        let Mark { print, on, same } = mark(&one, true, all, false).unwrap();
        assert!(on);
        assert_eq!(same, [one, other.clone(), renamed]);
        let mut f = Favourites::default();
        assert_eq!(f.look(&other, 200_000), None);
        f.mark(print, true);
        f.mark(print, true);
        assert!(f.has(f.look(&other, 200_000)));
        assert!(!f.has(f.look(&changed, 200_000)));
        assert_eq!(f.look(&other, 1), None);
        f.mark(print, false);
        assert_eq!((f.has(Some(print)), f.look(&other, 200_000)), (false, None));
        assert!(mark(&root.join("gone"), true, Vec::new(), false).is_err());
        std::fs::remove_dir_all(root).unwrap();
        // It must never change, or all marks are lost.
        assert_eq!(Print { size: 0, sum: 0xcbf2_9ce4_8422_2325 }, Print::of(Path::new(if cfg!(windows) { "NUL" } else { "/dev/null" })).unwrap());
    }

    #[test]
    fn what_is_written_down_comes_back() {
        let (a, b) = (Print { size: 12, sum: 0xab }, Print { size: 3_000_000_000, sum: u64::MAX });
        let text = marked("from another version\n", a, Some("two  words\nand æøå.mod"));
        let text = marked(&text, b, Some("b"));
        assert_eq!(text, "from another version\n12 00000000000000ab two  words and æøå.mod\n3000000000 ffffffffffffffff b\n");
        // Not twice, and with the name it has now.
        let text = marked(&text, a, Some("new name.mod"));
        assert_eq!(text, "from another version\n3000000000 ffffffffffffffff b\n12 00000000000000ab new name.mod\n");
        let f = Favourites::read(&text);
        assert_eq!((f.has(Some(a)), f.has(Some(b)), f.has(None), f.all.len()), (true, true, false, 2));
        assert_eq!(marked(&marked(&text, a, None), b, None), "from another version\n");
        for text in ["", "12", "12 ab name", "x 00000000000000ab name", "12 00000000000000zz name", "-1 00000000000000ab name", "\u{0} \u{1}", "12 æøåæøåæø name"] {
            assert!(Favourites::read(text).all.is_empty(), "{text:?}");
        }
    }
}
