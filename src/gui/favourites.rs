//! The songs that the user has marked. What is in a file tells which song it is, so a mark is still there when the song
//! lies somewhere else or has another name.
use std::collections::{BTreeMap, HashMap};
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use crate::history::Names;
use wavelodia::preset;

/// Where they are written down.
const KEPT: &str = "favourites";

/// How long a file is, and what is in it, in short.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Print {
    pub size: u64,
    pub sum: u64,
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

    /// Of a line like `123456 0123456789abcdef name`, with `#2` after the second number for the second tune of a song and
    /// `*3` for three stars. Versions that know nothing of those leave such a line alone.
    fn read(line: &str) -> Option<(Self, Option<usize>, u8)> {
        let (size, rest) = line.trim_start().split_once(' ')?;
        let which = rest.split(' ').next()?;
        let (which, stars) = match which.split_once('*') {
            Some((which, stars)) => (which, stars.parse().ok().filter(|s| (1..=MOST).contains(s))?),
            None => (which, 1),
        };
        let (sum, tune) = match which.split_once('#') {
            Some((sum, tune)) => (sum, Some(tune.parse::<usize>().ok()?.checked_sub(1)?)),
            None => (which, None),
        };
        let sum = Some(sum).filter(|s| s.len() == 16).and_then(|s| u64::from_str_radix(s, 16).ok())?;
        Some((Self { size: size.parse().ok()?, sum }, tune, stars))
    }
}

/// So many stars can one have.
pub const MOST: u8 = 5;

/// What a click or a key does to the stars of a song.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    /// From none to one, and from any to none.
    Turn,
    By(i8),
}

impl Change {
    pub fn on(self, stars: u8) -> u8 {
        match self {
            Self::Turn => u8::from(stars == 0),
            Self::By(n) => stars.saturating_add_signed(n).min(MOST),
        }
    }
}

#[derive(Clone, Default)]
pub struct Favourites {
    all: HashMap<Print, u8>,
    /// Tunes of songs that have several.
    tunes: HashMap<Print, BTreeMap<usize, u8>>,
    /// Only files as long as one of these have to be read to know.
    sizes: HashMap<u64, usize>,
    /// Songs that were played.
    pub played: Arc<Names>,
}

/// To read this much takes no time worth a thought.
const SHORT: u64 = 8 << 20;

impl Favourites {
    pub fn load() -> Self {
        preset::kept(KEPT).map(|t| Self::read(&t)).unwrap_or_default()
    }

    fn read(text: &str) -> Self {
        let mut all = Self::default();
        text.lines().filter_map(Print::read).for_each(|(p, tune, stars)| all.mark(p, tune, stars));
        all
    }

    /// So many stars for all of a song, or for one of its tunes.
    pub fn mark(&mut self, p: Print, tune: Option<usize>, stars: u8) {
        let before = match tune {
            None if stars > 0 => self.all.insert(p, stars),
            None => self.all.remove(&p),
            Some(t) if stars > 0 => self.tunes.entry(p).or_default().insert(t, stars),
            Some(t) => self.tunes.get_mut(&p).and_then(|all| all.remove(&t)),
        };
        if before.is_some() != (stars > 0) {
            let n = self.sizes.entry(p.size).or_default();
            *n = if stars > 0 { *n + 1 } else { n.saturating_sub(1) };
        }
    }

    pub fn stars(&self, p: Option<Print>, tune: Option<usize>) -> u8 {
        let Some(p) = p else { return 0 };
        match tune {
            None => self.all.get(&p).copied(),
            Some(t) => self.tunes.get(&p).and_then(|all| all.get(&t).copied()),
        }.unwrap_or(0)
    }

    /// Those of the song or of the best of its tunes, whichever are more.
    pub fn most(&self, p: Option<Print>) -> u8 {
        self.stars(p, None).max(self.first(p).map_or(0, |t| t.1))
    }

    /// The first of its tunes that has the most.
    fn first(&self, p: Option<Print>) -> Option<(usize, u8)> {
        self.tunes.get(&p?)?.iter().map(|(t, n)| (*t, *n)).min_by_key(|(t, n)| (std::cmp::Reverse(*n), *t))
    }

    /// The tune that this song is to begin with, if the user likes one of them best.
    pub fn best(&self, path: &Path) -> Option<usize> {
        if self.tunes.values().all(BTreeMap::is_empty) {
            return None;
        }
        self.first(self.look(path, std::fs::metadata(path).ok()?.len())).map(|t| t.0)
    }

    /// What is in this file, if it is as long as one of them or as one that was played.
    pub fn look(&self, path: &Path, size: u64) -> Option<Print> {
        if self.sizes.get(&size).is_none_or(|n| *n == 0) {
            let played = self.played.get(&size)?;
            let name = path.file_name()?.to_string_lossy().to_lowercase();
            // No stars hang on this, so the name is good enough.
            if let Some(p) = played.iter().find(|p| p.0 == name) {
                return Some(p.1);
            }
            if size > SHORT {
                return None;
            }
        }
        Print::of(path).ok()
    }
}

/// The text with so many stars for this one. Whatever else is written there stays.
fn marked(text: &str, m: &Mark) -> String {
    let Mark { print: p, tune, stars, name } = m;
    let name: String = name.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let which = tune.map_or_else(String::new, |t| format!("#{}", t + 1));
    // One is what every version of the program knows.
    let many = if *stars > 1 { format!("*{stars}") } else { String::new() };
    let new = (*stars > 0).then(|| format!("{} {:016x}{which}{many} {name}", p.size, p.sum));
    let other = |l: &&str| Print::read(l).is_none_or(|r| (r.0, r.1) != (*p, *tune));
    text.lines().filter(other).map(str::to_owned).chain(new).map(|l| l + "\n").collect()
}

/// How many stars a song is to have from now on.
pub struct Mark {
    pub print: Print,
    /// Nothing for all of it.
    pub tune: Option<usize>,
    pub stars: u8,
    pub name: String,
}

/// What a song is, for one whose stars are to change.
pub struct Known {
    pub print: Print,
    /// The same song wherever it is in the list.
    pub same: Vec<PathBuf>,
}

/// `beside` are those that may be the same.
pub fn know(path: &Path, beside: Vec<PathBuf>) -> Result<Known, String> {
    let print = Print::of(path).map_err(|e| e.to_string())?;
    let same = beside.into_iter().filter(|p| p == path || Print::of(p).is_ok_and(|p| p == print)).collect();
    Ok(Known { print, same })
}

/// Writes stars down, one after the other and beside the window. When it is dropped, all are written.
pub struct Scribe {
    marks: Option<mpsc::Sender<Mark>>,
    pub trouble: mpsc::Receiver<String>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Scribe {
    /// `news` is called when there is trouble.
    pub fn new(news: impl Fn() + Send + 'static) -> Self {
        let ((marks, new), (tell, trouble)) = (mpsc::channel::<Mark>(), mpsc::channel());
        let thread = std::thread::spawn(move || {
            for m in new {
                // Read again each time, for another window may have marked something too.
                let text = match preset::kept(KEPT) {
                    Err(e) if e.kind() == ErrorKind::NotFound => Ok(String::new()),
                    t => t,
                };
                if let Err(e) = text.and_then(|t| preset::keep(KEPT, &marked(&t, &m))) {
                    tell.send(e.to_string()).ok();
                    news();
                }
            }
        });
        Self { marks: Some(marks), trouble, thread: Some(thread) }
    }

    pub fn write(&self, m: Mark) {
        if let Some(s) = &self.marks {
            s.send(m).ok();
        }
    }
}

impl Drop for Scribe {
    fn drop(&mut self) {
        self.marks = None;
        if let Some(t) = self.thread.take() {
            t.join().ok();
        }
    }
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
        let Known { print, same } = know(&one, all).unwrap();
        assert_eq!(same, [one, other.clone(), renamed]);
        let mut f = Favourites::default();
        assert_eq!(f.look(&other, 200_000), None);
        f.mark(print, None, 1);
        f.mark(print, None, 3);
        assert_eq!([&other, &changed].map(|p| f.stars(f.look(p, 200_000), None)), [3, 0]);
        assert_eq!(f.look(&other, 1), None);
        f.mark(print, None, 0);
        f.mark(print, None, 0);
        assert_eq!((f.stars(Some(print), None), f.look(&other, 200_000), f.best(&other)), (0, None, None));
        // Two of its tunes, and not all of it.
        [4, 2, 2].iter().for_each(|t| f.mark(print, Some(*t), 2));
        assert_eq!([None, Some(4), Some(1)].map(|t| f.stars(Some(print), t)), [0, 2, 0]);
        assert_eq!((f.most(Some(print)), f.best(&other), f.best(&changed)), (2, Some(2), None));
        // The one with the most.
        f.mark(print, Some(4), 5);
        assert_eq!((f.most(Some(print)), f.best(&other)), (5, Some(4)));
        [2, 4, 4].iter().for_each(|t| f.mark(print, Some(*t), 0));
        assert_eq!((f.most(Some(print)), f.look(&other, 200_000), f.best(&other)), (0, None, None));
        assert!(know(&root.join("gone"), Vec::new()).is_err());
        std::fs::remove_dir_all(root).unwrap();
        // It must never change, or all marks are lost.
        assert_eq!(Print { size: 0, sum: 0xcbf2_9ce4_8422_2325 }, Print::of(Path::new(if cfg!(windows) { "NUL" } else { "/dev/null" })).unwrap());
    }

    #[test]
    fn what_is_written_down_comes_back() {
        let (a, b) = (Print { size: 12, sum: 0xab }, Print { size: 3_000_000_000, sum: u64::MAX });
        let marked = |text: &str, print, tune, stars, name: &str| marked(text, &Mark { print, tune, stars, name: name.into() });
        let text = marked("from another version\n", a, None, 1, "two  words\nand æøå.mod");
        let text = marked(&text, b, None, 4, "b");
        assert_eq!(text, "from another version\n12 00000000000000ab two  words and æøå.mod\n3000000000 ffffffffffffffff*4 b\n");
        // Not twice, and with the name it has now.
        let text = marked(&text, a, None, 1, "new name.mod");
        assert_eq!(text, "from another version\n3000000000 ffffffffffffffff*4 b\n12 00000000000000ab new name.mod\n");
        let f = Favourites::read(&text);
        assert_eq!(([Some(a), Some(b), None].map(|p| f.stars(p, None)), f.all.len()), ([1, 4, 0], 2));
        // One of its tunes beside all of it.
        let both = marked(&text, a, Some(1), 5, "new name.mod");
        assert!(both.ends_with("\n12 00000000000000ab new name.mod\n12 00000000000000ab#2*5 new name.mod\n"));
        let f = Favourites::read(&both);
        assert_eq!([(a, None), (a, Some(1)), (a, Some(0)), (b, Some(1))].map(|(p, t)| f.stars(Some(p), t)), [1, 5, 0, 0]);
        assert_eq!(marked(&both, a, Some(1), 0, ""), text);
        assert_eq!(marked(&marked(&text, a, None, 0, ""), b, None, 0, ""), "from another version\n");
        for text in ["", "12", "12 ab name", "x 00000000000000ab name", "12 00000000000000zz name", "-1 00000000000000ab name", "\u{0} \u{1}", "12 æøåæøåæø name", "12 00000000000000ab#0 name", "12 00000000000000ab# name", "12 00000000000000ab#x name", "12 00000000000000ab*0 name", "12 00000000000000ab*6 name", "12 00000000000000ab* name", "12 00000000000000ab*2#1 name"] {
            let f = Favourites::read(text);
            assert!(f.all.is_empty() && f.tunes.is_empty(), "{text:?}");
        }
    }

    #[test]
    fn stars_come_and_go_one_by_one() {
        let after = |c: Change| [0, 1, 4, 5].map(|n| c.on(n));
        assert_eq!([Change::Turn, Change::By(1), Change::By(-1)].map(after), [[1, 0, 0, 0], [1, 2, 5, 5], [0, 0, 3, 4]]);
    }
}
