//! The songs to choose from: those in a folder, and maybe in all folders below it.
use crate::favourites::{Favourites, Print};
use crate::scan::What;
use wavelodia::{HEAD, Song, typed};
use std::io::Read;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::cmp::Ordering;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Weak, mpsc};
use std::time::{Duration, Instant, SystemTime};

/// For the file dialog, where it can be told to show no others.
#[cfg(windows)]
pub const FORMATS: [&str; 21] = ["ahx", "thx", "aon", "ml", "fc", "fc14", "fc13", "fc3", "smod", "mdat", "tfx", "mod", "it", "xm", "s3m", "wav", "wave", "flac", "mp3", "ogg", "oga"];
/// With more songs than this the folders start closed.
const MANY: usize = 60;

/// The format of a file, by what is in it. Names can be wrong or missing.
fn format(e: &std::fs::DirEntry) -> Option<&'static str> {
    if elsewhere(e) {
        let name = e.file_name().to_string_lossy().to_lowercase();
        return typed(&name).map(|t| t.1);
    }
    let mut head = Vec::with_capacity(HEAD);
    std::fs::File::open(e.path()).ok()?.take(HEAD as u64).read_to_end(&mut head).ok()?;
    Song::kind(&head)
}

/// Whether only the name is here and reading would fetch the file from a cloud drive.
fn elsewhere(e: &std::fs::DirEntry) -> bool {
    e.metadata().is_ok_and(|m| away(&m))
}

#[cfg(windows)]
pub fn away(m: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const OFFLINE: u32 = 0x1000 | 0x4_0000 | 0x40_0000;
    m.file_attributes() & OFFLINE != 0
}

#[cfg(not(windows))]
pub fn away(_: &std::fs::Metadata) -> bool {
    false
}

#[derive(Clone)]
pub struct File {
    pub path: PathBuf,
    pub format: &'static str,
    /// In bytes.
    pub size: u64,
    /// What is in it, for those that are as long as a favourite.
    pub print: Option<Print>,
    /// What it is made of, if somebody asked and it has been gone through.
    pub sounds: Option<What>,
    /// Its name in small letters.
    low: String,
}

/// Where one can say that the treble is to end, in kHz. The first and the last leave it open.
pub const TOPS: [f32; 21] = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 13.0, 14.0, 15.0, 16.0, 17.0, 18.0, 19.0, f32::INFINITY];

/// Songs with a certain kind of sound.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Filter {
    /// Whether all that one can choose is seen.
    pub open: bool,
    /// Only these, in the order of `Kind`, if there are any.
    pub kinds: [bool; 3],
    /// Between which of `TOPS` the treble of its samples must end.
    pub tops: [usize; 2],
}

impl Default for Filter {
    fn default() -> Self {
        Self { open: false, kinds: [false; 3], tops: [0, TOPS.len() - 1] }
    }
}

impl Filter {
    /// What is asked for the treble, if anything is.
    pub fn span(&self) -> [Option<f32>; 2] {
        self.tops.map(|i| Some(TOPS[i]).filter(|r| *r > 0.0 && r.is_finite()))
    }

    pub fn asks(&self) -> bool {
        self.kinds.contains(&true) || self.span() != [None; 2]
    }

    /// One that has not been gone through yet has to wait.
    fn lets(&self, w: Option<What>) -> bool {
        let Some(w) = w.filter(|_| self.asks()) else { return !self.asks() };
        // As the display has it.
        let ([from, to], top) = (self.span(), (w.top / 1000.0).round());
        let kind = !self.kinds.contains(&true) || w.kind.is_some_and(|k| self.kinds[k as usize]);
        kind && (from.is_none() && to.is_none() || w.top > 0.0 && from.is_none_or(|f| top >= f) && to.is_none_or(|t| top <= t))
    }
}

/// What was found out about a file, and what it was like then. It is only read again when it has changed.
#[derive(Clone)]
struct Seen {
    size: u64,
    time: Option<SystemTime>,
    format: Option<&'static str>,
    print: Option<Print>,
}

/// The folders on the way to a song, in small letters and as they are.
type Way = Arc<[(String, String)]>;
type Found = (Way, File);
type Known = HashMap<PathBuf, Seen>;

/// A file in a folder, how long it is and when it was written.
struct Entry {
    way: Way,
    path: PathBuf,
    at: std::fs::DirEntry,
    size: u64,
    time: Option<SystemTime>,
}

/// All files in a folder, and with `deep` in all below it too, with a number that is another one as soon as a file comes,
/// goes or changes. Nothing if the folder cannot be read or nobody waits for it any more.
fn list(root: &Path, deep: bool, given_up: &dyn Fn() -> bool) -> Option<(Vec<Entry>, u64)> {
    let mut files = Vec::new();
    let mut folders = vec![root.to_path_buf()];
    let mut state = 0u64;
    while let Some(folder) = folders.pop() {
        if given_up() {
            return None;
        }
        let way: Way = folder.strip_prefix(root).unwrap_or(&folder).iter().map(|p| p.to_string_lossy()).map(|p| (p.to_lowercase(), p.into_owned())).collect();
        // An empty path is where the program is.
        let read = std::fs::read_dir(if folder.as_os_str().is_empty() { Path::new(".") } else { &folder });
        if read.is_err() && folder == root {
            return None;
        }
        for e in read.into_iter().flatten().flatten() {
            // Links are not followed, so this comes to an end.
            match e.file_type() {
                Ok(t) if t.is_dir() => folders.extend(deep.then(|| folder.join(e.file_name()))),
                Ok(t) if t.is_file() => {
                    let about = e.metadata().ok();
                    let (size, time) = (about.as_ref().map_or(0, |m| m.len()), about.and_then(|m| m.modified().ok()));
                    let mut one = DefaultHasher::new();
                    (&folder, e.file_name(), size, time).hash(&mut one);
                    // The order in which they come says nothing.
                    state = state.wrapping_add(one.finish());
                    files.push(Entry { way: way.clone(), path: folder.join(e.file_name()), at: e, size, time });
                }
                _ => {}
            }
        }
    }
    Some((files, state))
}

/// Which of these are songs. Waiting for the disk takes the time, so many are asked for at once.
fn check(files: &[Entry], loved: &Favourites, known: &Known, wanted: &Weak<()>) -> Vec<(PathBuf, Seen, Way)> {
    let next = AtomicUsize::new(0);
    let look = || {
        let mut found = Vec::new();
        while let Some(e) = files.get(next.fetch_add(1, Relaxed)).filter(|_| wanted.strong_count() > 0) {
            let (path, size, time) = (e.path.clone(), e.size, e.time);
            let before = known.get(&path).filter(|s| s.size == size && s.time == time && time.is_some());
            let format = before.map_or_else(|| format(&e.at), |s| s.format);
            let print = before.and_then(|s| s.print).or_else(|| if format.is_none() || elsewhere(&e.at) { None } else { loved.look(&path, size) });
            found.push((path, Seen { size, time, format, print }, e.way.clone()));
        }
        found
    };
    std::thread::scope(|s| {
        let threads: Vec<_> = (0..files.len().div_ceil(50).min(16)).map(|_| s.spawn(look)).collect();
        threads.into_iter().flat_map(|t| t.join().unwrap_or_default()).collect()
    })
}

/// As the list shows them: folders come before the songs beside them.
fn order(a: &Found, b: &Found) -> Ordering {
    let ways = if Arc::ptr_eq(&a.0, &b.0) {
        Ordering::Equal
    } else {
        // Whichever goes on is in a folder beside the other one.
        a.0.iter().zip(b.0.iter()).map(|(a, b)| a.cmp(b)).find(|o| o.is_ne()).unwrap_or_else(|| b.0.len().cmp(&a.0.len()))
    };
    ways.then_with(|| a.1.low.cmp(&b.1.low)).then_with(|| a.1.path.cmp(&b.1.path))
}

/// A folder that has songs in it or somewhere below it.
pub struct Folder {
    /// One that has nothing but another folder in it is shown together with that.
    pub name: String,
    /// All the way to it, in small letters.
    low: String,
    /// The folder it is in, and how many there are around it.
    pub inside: Option<usize>,
    pub depth: usize,
    pub open: bool,
    /// Its songs with all below it, and those that lie in it.
    files: Range<usize>,
    own: Range<usize>,
    /// Where the folders below it end.
    end: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Row {
    /// With the number of songs in it that are shown.
    Folder(usize, usize),
    Song(usize),
    /// One of the tunes of the song that plays.
    Tune(usize),
}

/// One line of the list, and the folder it is in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub row: Row,
    pub inside: Option<usize>,
}

/// A folder that stays at the top while its songs go by: which line it is, and how many lines down it is held.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Held {
    pub line: usize,
    pub down: f32,
}

#[derive(Default)]
pub struct Songs {
    pub root: PathBuf,
    pub files: Vec<File>,
    pub folders: Vec<Folder>,
    /// Songs that are in no folder but the one that was opened.
    own: Range<usize>,
    /// The formats there are, and how many songs of each.
    pub formats: Vec<(&'static str, usize)>,
    /// The one that plays.
    pub now: Option<usize>,
    /// Only songs and folders with this in their name are shown.
    pub find: String,
    /// Only these formats, if there are any here.
    pub only: Vec<&'static str>,
    /// Only those with so many stars or more.
    pub stars: u8,
    pub filter: Filter,
    /// False while there may be more, with names that do not say what they are.
    pub all: bool,
    /// Whether those in the folders below are here too.
    pub deep: bool,
    /// The line that the keys are at, or a folder that was clicked.
    pub at: Option<Row>,
    /// Where the song that plays was, if its file is gone: before this one.
    gap: Option<usize>,
    /// All that was looked at, and what the folder was like then.
    seen: Arc<Known>,
    state: u64,
}

impl Songs {
    /// The songs in a folder, and with `deep` in all below it too. Gives up when nobody waits for it any more.
    /// Nothing if the folder cannot be read. `known` is what was found there before.
    fn read(root: &Path, deep: bool, loved: &Favourites, known: &Known, wanted: &Weak<()>, early: impl FnOnce(Self)) -> Option<Self> {
        let (files, state) = list(root, deep, &|| wanted.strong_count() == 0)?;
        // Those with the right names come first, so that one can listen while the rest is looked at.
        let (likely, rest): (Vec<_>, Vec<_>) = files.into_iter().partition(|e| typed(&e.at.file_name().to_string_lossy()).is_some());
        let songs = |all: &[(PathBuf, Seen, Way)]| -> Vec<Found> {
            all.iter().filter_map(|(path, s, way)| {
                let low = path.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
                Some((way.clone(), File { path: path.clone(), format: s.format?, size: s.size, print: s.print, sounds: None, low }))
            }).collect()
        };
        let mut all = check(&likely, loved, known, wanted);
        if !rest.is_empty() {
            early(Self { deep, ..Self::sorted(root, songs(&all), false) });
            all.extend(check(&rest, loved, known, wanted));
        }
        let found = songs(&all);
        Some(Self { deep, state, seen: Arc::new(all.into_iter().map(|(p, s, _)| (p, s)).collect()), ..Self::sorted(root, found, true) })
    }

    fn sorted(root: &Path, mut found: Vec<Found>, all: bool) -> Self {
        found.sort_by(order);
        let open = found.len() <= MANY;
        // Its own songs come last, after those in the folders below it.
        let close = |folders: &mut Vec<Folder>, n: usize, at: usize| {
            let end = folders.len();
            let f = &mut folders[n];
            (f.files.end, f.own.end, f.end) = (at, at, end);
            if let Some(i) = f.inside {
                folders[i].own.start = at;
            }
        };
        let mut folders: Vec<Folder> = Vec::new();
        // Those we are in, from the outermost.
        let mut around: Vec<usize> = Vec::new();
        let mut before: &[(String, String)] = &[];
        for (i, (way, _)) in found.iter().enumerate() {
            let same = before.iter().zip(way.iter()).take_while(|(a, b)| a == b).count();
            for n in around.drain(same..) {
                close(&mut folders, n, i);
            }
            for (depth, (low, name)) in way.iter().enumerate().skip(same) {
                let inside = around.last().copied();
                let low = inside.map_or_else(String::new, |n| folders[n].low.clone() + " / ") + low;
                around.push(folders.len());
                folders.push(Folder { name: name.clone(), low, inside, depth, open, files: i..i, own: i..i, end: 0 });
            }
            before = way;
        }
        for n in around {
            close(&mut folders, n, found.len());
        }
        let own = found.iter().position(|f| f.0.is_empty()).unwrap_or(found.len())..found.len();
        let mut formats: Vec<(&'static str, usize)> = Vec::new();
        for (_, f) in &found {
            match formats.iter_mut().find(|k| k.0 == f.format) {
                Some(k) => k.1 += 1,
                None => formats.push((f.format, 1)),
            }
        }
        formats.sort_by_key(|k| (std::cmp::Reverse(k.1), k.0));
        Self { root: root.into(), files: found.into_iter().map(|f| f.1).collect(), folders: joined(folders), own, formats, all, ..Self::default() }
    }

    /// Goes on looking the way the list before did.
    pub fn choose_like(&mut self, before: &Self) {
        (self.stars, self.filter) = (before.stars, before.filter);
        self.only.clone_from(&before.only);
        // One that is asked for but not here can be seen, and be left out again.
        for format in &self.only {
            if !self.formats.iter().any(|f| f.0 == *format) {
                self.formats.push((format, 0));
            }
        }
    }

    pub fn follow(&mut self, before: &Self) {
        self.find.clone_from(&before.find);
        self.choose_like(before);
        let was: HashMap<&str, bool> = before.folders.iter().map(|f| (&*f.low, f.open)).collect();
        for f in &mut self.folders {
            f.open = was.get(&*f.low).copied().unwrap_or(f.open);
        }
        // What plays may be gone. The next one is then the one that came after it.
        let after = before.now.map(|i| i + 1).or(before.gap);
        if let Some(i) = after.filter(|_| before.now.is_none_or(|i| !self.files.iter().any(|f| f.path == before.files[i].path))) {
            let at: HashMap<&Path, usize> = self.files.iter().enumerate().map(|(i, f)| (&*f.path, i)).collect();
            self.gap = Some(before.files[i..].iter().find_map(|f| at.get(&*f.path).copied()).unwrap_or(self.files.len()));
        }
        self.at = before.at.and_then(|row| match row {
            Row::Song(i) => self.files.iter().position(|f| f.path == before.files[i].path).map(Row::Song),
            Row::Folder(n, count) => self.folders.iter().position(|f| f.low == before.folders[n].low).map(|n| Row::Folder(n, count)),
            Row::Tune(_) => Some(row),
        });
        let heard: HashMap<&Path, (u64, What)> = before.files.iter().filter_map(|f| Some((&*f.path, (f.size, f.sounds?)))).collect();
        self.files.iter_mut().filter(|_| !heard.is_empty()).for_each(|f| f.sounds = heard.get(&*f.path).filter(|h| h.0 == f.size).map(|h| h.1));
        // Marked while this one was being read.
        let known: HashMap<&Path, Print> = before.files.iter().filter_map(|f| Some((&*f.path, f.print?))).collect();
        self.files.iter_mut().filter(|_| !known.is_empty()).for_each(|f| f.print = f.print.or_else(|| known.get(&*f.path).copied()));
    }

    /// Reads on its own thread, for a folder can hold very much. Dropping what comes back stops it.
    pub fn look(root: PathBuf, deep: bool, loved: Favourites, news: impl Fn() + Send + 'static) -> Reading {
        Self::start(root, deep, loved, Arc::default(), news)
    }

    /// The same folder once more. Only what is new there takes time.
    pub fn again(&self, loved: Favourites, news: impl Fn() + Send + 'static) -> Reading {
        Self::start(self.root.clone(), self.deep, loved, self.seen.clone(), news)
    }

    fn start(root: PathBuf, deep: bool, loved: Favourites, known: Arc<Known>, news: impl Fn() + Send + 'static) -> Reading {
        let (send, songs) = mpsc::channel();
        let wanted = Arc::new(());
        let weak = Arc::downgrade(&wanted);
        std::thread::spawn(move || {
            let songs = Self::read(&root, deep, &loved, &known, &weak, |songs| {
                let _ = send.send(Some(songs));
                news();
            });
            let _ = send.send(songs);
            news();
        });
        Reading { songs, _wanted: wanted }
    }

    /// Marks the song that plays and opens the folders it is in. False if it is not among them.
    pub fn play(&mut self, path: &Path) -> bool {
        self.now = self.files.iter().position(|f| f.path == path);
        if let Some(i) = self.now {
            self.gap = None;
            self.folders.iter_mut().filter(|f| f.files.contains(&i)).for_each(|f| f.open = true);
        }
        self.now.is_some()
    }

    /// Whether there is a folder at all. It may have lost its songs.
    pub fn is_open(&self) -> bool {
        !self.files.is_empty() || !self.root.as_os_str().is_empty()
    }

    /// The one after the one that plays, or with -1 the one before.
    pub fn beside(&self, by: isize) -> Option<usize> {
        self.now.and_then(|i| i.checked_add_signed(by)).or_else(|| self.gap.filter(|_| self.now.is_none())?.checked_add_signed(by.min(0)))
    }

    /// Whether this kind of song is wanted now.
    fn wants(&self, i: usize, loved: &Favourites) -> bool {
        let f = &self.files[i];
        (self.only.is_empty() || self.only.contains(&f.format)) && (self.stars == 0 || loved.most(f.print) >= self.stars) && self.filter.lets(f.sounds)
    }

    /// Whether some of the songs are left out for what they are.
    pub fn filtered(&self) -> bool {
        self.stars > 0 || !self.only.is_empty() || self.filter.asks()
    }

    /// No more of that.
    pub fn show_all(&mut self) {
        self.only.clear();
        (self.stars, self.filter) = (0, Filter { open: self.filter.open, ..Filter::default() });
    }

    /// Whether something is looked for. Then it is shown wherever it is, in folders that are closed too.
    pub fn seeks(&self) -> bool {
        !self.find.trim().is_empty() || self.stars > 0 || self.filter.asks()
    }

    /// Those from here on, one way or the other, that are wanted.
    pub fn from<'a>(&'a self, i: usize, by: isize, loved: &'a Favourites) -> impl Iterator<Item = usize> + 'a {
        std::iter::successors(Some(i), move |i| i.checked_add_signed(by)).take_while(|i| *i < self.files.len()).filter(move |i| self.wants(*i, loved))
    }

    /// What the list shows, with the tunes of the song that plays under it.
    pub fn rows(&self, tunes: usize, loved: &Favourites) -> Vec<Line> {
        let find = self.find.trim().to_lowercase();
        // A folder that is looked for comes with all that is in it.
        let mut whole = vec![find.is_empty(); self.files.len()];
        if !find.is_empty() {
            self.folders.iter().filter(|f| f.low.contains(&find)).for_each(|f| whole[f.files.clone()].fill(true));
        }
        let mut hits = Vec::with_capacity(self.files.len() + 1);
        let mut sum = 0;
        hits.push(0);
        for (i, whole) in whole.into_iter().enumerate() {
            sum += usize::from((whole || self.files[i].low.contains(&find)) && self.wants(i, loved));
            hits.push(sum);
        }
        let mut rows = Vec::new();
        self.fill(None, self.seeks(), tunes, &hits, &mut rows);
        rows
    }

    fn fill(&self, inside: Option<usize>, all: bool, tunes: usize, hits: &[usize], rows: &mut Vec<Line>) {
        let (mut next, end, own) = inside.map_or((0, self.folders.len(), &self.own), |n| (n + 1, self.folders[n].end, &self.folders[n].own));
        while let Some(f) = self.folders.get(next).filter(|_| next < end) {
            let count = hits[f.files.end] - hits[f.files.start];
            if count > 0 {
                rows.push(Line { row: Row::Folder(next, count), inside });
                if f.open || all {
                    self.fill(Some(next), all, tunes, hits, rows);
                }
            }
            next = f.end;
        }
        for i in own.clone().filter(|i| hits[i + 1] > hits[*i]) {
            rows.push(Line { row: Row::Song(i), inside });
            if self.now == Some(i) && tunes > 1 {
                rows.extend((0..tunes).map(|t| Line { row: Row::Tune(t), inside }));
            }
        }
    }

    /// Which line this is, or if it is not shown, the folder it is in.
    pub fn line(&self, row: Row, rows: &[Line]) -> Option<usize> {
        let find = |row| rows.iter().position(|l| match (l.row, row) {
            (Row::Folder(a, _), Row::Folder(b, _)) => a == b,
            (a, b) => a == b,
        });
        let around = |i: usize| self.folders.iter().rposition(|f| f.files.contains(&i));
        let inside = match row {
            Row::Folder(n, _) => self.folders[n].inside,
            Row::Song(i) => around(i),
            Row::Tune(_) => self.now.and_then(around),
        };
        let song = self.now.filter(|_| matches!(row, Row::Tune(_))).map(Row::Song);
        find(row).or_else(|| find(song?)).or_else(|| std::iter::successors(inside, |n| self.folders[*n].inside).find_map(|n| find(Row::Folder(n, 0))))
    }

    /// Goes this many lines down, or up. The first time it sets off from the song that plays.
    pub fn go(&mut self, by: isize, rows: &[Line]) -> Option<usize> {
        let from = self.at.or(self.now.map(Row::Song)).and_then(|r| self.line(r, rows));
        let to = from.map_or(0, |n| n.saturating_add_signed(by)).min(rows.len().checked_sub(1)?);
        self.at = Some(rows[to].row);
        Some(to)
    }

    /// How many folders this line is in.
    pub fn depth(&self, line: &Line) -> usize {
        line.inside.map_or(0, |n| self.folders[n].depth + 1)
    }

    /// The folders that what is at the top belongs to, when the list has gone `top` lines up and they have gone with it.
    pub fn held(&self, rows: &[Line], top: f32, most: usize) -> Vec<Held> {
        let mut held: Vec<Held> = Vec::new();
        for k in 0..most {
            // What would be right under those held so far.
            let at = (top + k as f32).max(0.0) as usize;
            let Some(first) = rows.get(at) else { break };
            let own = if let Row::Folder(n, _) = first.row { Some(n) } else { first.inside };
            let Some(n) = std::iter::successors(own, |n| self.folders[*n].inside).find(|n| self.folders[*n].depth == k) else { break };
            let is = |l: &Line| matches!(l.row, Row::Folder(m, _) if m == n);
            let Some(line) = rows[..=at].iter().rposition(is).filter(|l| (*l as f32) < top + k as f32) else { break };
            // It must be in the one above.
            if held.last().is_some_and(|h| !matches!(rows[h.line].row, Row::Folder(m, _) if self.folders[n].inside == Some(m))) {
                break;
            }
            // The next one pushes it out.
            let end = at + 1 + rows[at + 1..].iter().position(|l| self.depth(l) <= k).unwrap_or(rows.len() - at - 1);
            held.push(Held { line, down: (k as f32).min(end as f32 - 1.0 - top) });
        }
        held
    }

    /// The name without its type, and the format.
    pub fn title(&self, i: usize) -> (String, &'static str) {
        let (name, format) = (self.name(i), self.files[i].format);
        // Only if the type is right; otherwise it is part of what one wants to see.
        let short = typed(&name).filter(|t| t.1 == format).map_or(&*name, |t| t.0);
        (short.to_owned(), format)
    }

    pub fn name(&self, i: usize) -> std::borrow::Cow<'_, str> {
        self.files[i].path.file_name().unwrap_or_default().to_string_lossy()
    }

    /// Those that may be the same song as this one.
    pub fn like(&self, i: usize) -> Vec<PathBuf> {
        self.files.iter().filter(|f| f.size == self.files[i].size).map(|f| f.path.clone()).collect()
    }
}

/// Folders with nothing in them but one other folder become one with it.
fn joined(all: Vec<Folder>) -> Vec<Folder> {
    let mut to: Vec<Option<usize>> = Vec::with_capacity(all.len());
    let mut kept: Vec<Folder> = Vec::with_capacity(all.len());
    let ends: Vec<usize> = all.iter().map(|f| f.end).collect();
    let mut before = String::new();
    for (n, mut f) in all.into_iter().enumerate() {
        f.name = std::mem::take(&mut before) + &f.name;
        f.inside = f.inside.and_then(|i| to[i]);
        if f.own.is_empty() && ends.get(n + 1) == Some(&f.end) {
            before = f.name + " / ";
            to.push(f.inside);
            continue;
        }
        f.depth = f.inside.map_or(0, |i| kept[i].depth + 1);
        to.push(Some(kept.len()));
        kept.push(f);
    }
    // Where each of them ends now: after the last one that is in it.
    for n in 0..kept.len() {
        kept[n].end = (n + 1..kept.len()).find(|m| kept[*m].files.start >= kept[n].files.end).unwrap_or(kept.len());
    }
    kept
}

/// The songs, or nothing if the folder cannot be read.
pub struct Reading {
    pub songs: mpsc::Receiver<Option<Songs>>,
    _wanted: Arc<()>,
}

/// Notices when files come and go in the folder that is open. It looks itself now and then, for a drive somewhere on the
/// network does not always tell. Dropping it stops it.
pub struct Watch {
    news: mpsc::Receiver<()>,
    _stop: mpsc::Sender<()>,
}

/// How often to look, at least and at most. A folder that takes long to look through is left alone for longer.
const OFTEN: Duration = Duration::from_secs(2);
const SELDOM: Duration = Duration::from_secs(300);
const REST: u32 = 25;
/// Files that are being copied go on changing. This long it waits for the end of that before it tells anyway.
const RESTLESS: Duration = Duration::from_secs(8);

impl Watch {
    pub fn new(s: &Songs, news: impl Fn() + Send + 'static) -> Self {
        Self::every(OFTEN, s, news)
    }

    fn every(often: Duration, s: &Songs, news: impl Fn() + Send + 'static) -> Self {
        let ((tell, told), (stop, stopped)) = (mpsc::channel(), mpsc::channel::<()>());
        let (root, deep, state) = (s.root.clone(), s.deep, s.state);
        std::thread::spawn(move || {
            wavelodia::urgent::give_way();
            let mut pause = often;
            let mut other: Option<(u64, Instant)> = None;
            let over = |r: Result<(), mpsc::TryRecvError>| matches!(r, Err(mpsc::TryRecvError::Disconnected));
            while matches!(stopped.recv_timeout(pause), Err(mpsc::RecvTimeoutError::Timeout)) {
                let begun = Instant::now();
                // A drive that is away for a while is no reason to empty the list.
                let now = list(&root, deep, &|| over(stopped.try_recv())).map(|l| l.1);
                pause = (begun.elapsed() * REST).clamp(often, SELDOM.max(often));
                match (now, other) {
                    (Some(now), Some((before, since))) if now != state && (now == before || since.elapsed() > RESTLESS) => {
                        let _ = tell.send(());
                        news();
                        return;
                    }
                    (Some(now), _) if now != state => {
                        other = Some((now, other.map_or(begun, |o| o.1)));
                        pause = pause.min(often / 2);
                    }
                    (Some(_), _) => other = None,
                    (None, _) => {}
                }
            }
        });
        Self { news: told, _stop: stop }
    }

    /// Whether something is different now. It says so once.
    pub fn changed(&self) -> bool {
        self.news.try_recv().is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavelodia::engine::sounds::Kind;

    fn folder() -> PathBuf {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let root = std::env::temp_dir().join(format!("wavelodia-songs-{}-{}", std::process::id(), N.fetch_add(1, Relaxed)));
        const ML: &[u8] = b"MLEDMODL\0\0";
        // Of these the mark comes late in the file.
        let mut space = [0; 1084];
        space[1080..].copy_from_slice(b"M.K.");
        let files: [(&str, &[u8]); 14] = [("games/space.mod", &space), ("games/mdat.level 1", b"TFMX-SONG ...."), ("games/smpl.level 1", b"\0\0\0\0"), ("beta/deep/noname", ML), ("Zed.ahx", b"THX\x01....."), ("beta/two.ml", ML), ("beta/One.aon", b"AON4artofnoise"), ("beta/readme.txt", b"THX is a sound system"), ("Alpha/deep/er/x.thx", b"THX\0....."), ("Alpha/aon.first", b"AON8artofnoise"), ("empty/none.mod", b"M.K......."), ("beta/fake.ahx", b"no song at all"), ("beta/tiny.ml", b"ML"), ("beta/wrong.ahx", ML)];
        for (f, data) in files {
            let p = root.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, data).unwrap();
        }
        root
    }

    fn all(root: &Path, deep: bool, loved: &Favourites) -> Songs {
        let wanted = Arc::new(());
        Songs::read(root, deep, loved, &Known::new(), &Arc::downgrade(&wanted), |_| {}).unwrap()
    }

    fn rows(s: &Songs, tunes: usize) -> Vec<Row> {
        s.rows(tunes, &Favourites::default()).into_iter().map(|l| l.row).collect()
    }

    #[test]
    fn a_name_is_shown_without_its_type() {
        for (name, short) in [("hyperion.fc", "hyperion"), ("FC14.hyperion", "hyperion"), ("one.two.SMOD", "one.two")] {
            assert_eq!(typed(name), Some((short, "FC")));
        }
        assert_eq!(typed("hyperion.txt"), None);
        assert_eq!(typed("hyperion"), None);
        assert_eq!(["d/mdat.level 1.2", "d/one.two.ahx", "d/three.four"].map(|p| wavelodia::title(Path::new(p))), ["level 1.2", "one.two", "three"]);
    }

    #[test]
    fn finds_songs_in_all_folders_below() {
        use Row::{Folder, Song, Tune};
        let root = folder();
        let mut s = all(&root, true, &Favourites::default());
        assert_eq!((0..9).map(|i| s.name(i).into_owned()).collect::<Vec<_>>(), ["x.thx", "aon.first", "noname", "One.aon", "two.ml", "wrong.ahx", "mdat.level 1", "space.mod", "Zed.ahx"]);
        assert_eq!((0..9).map(|i| s.title(i)).collect::<Vec<_>>(), [("x", "AHX"), ("first", "AON"), ("noname", "ML"), ("One", "AON"), ("two", "ML"), ("wrong.ahx", "ML"), ("level 1", "TFMX"), ("space", "MOD"), ("Zed", "AHX")].map(|(n, f)| (n.to_owned(), f)));
        // A folder with nothing but another one in it is shown together with that.
        let folders: Vec<_> = s.folders.iter().map(|f| (&*f.name, f.inside, f.depth, f.files.clone(), f.own.clone(), f.end)).collect();
        assert_eq!(folders, [("Alpha", None, 0, 0..2, 1..2, 2), ("deep / er", Some(0), 1, 0..1, 0..1, 2), ("beta", None, 0, 2..6, 3..6, 4), ("deep", Some(2), 1, 2..3, 2..3, 4), ("games", None, 0, 6..8, 6..8, 5)]);
        assert_eq!(s.formats, [("ML", 3), ("AHX", 2), ("AON", 2), ("MOD", 1), ("TFMX", 1)]);
        s.folders.iter_mut().for_each(|f| f.open = false);
        assert_eq!(rows(&s, 1), [Folder(0, 2), Folder(2, 4), Folder(4, 2), Song(8)]);
        // The folder of the song that plays opens by itself.
        assert!(s.play(&root.join("beta").join("One.aon")));
        assert_eq!(rows(&s, 2), [Folder(0, 2), Folder(2, 4), Folder(3, 1), Song(3), Tune(0), Tune(1), Song(4), Song(5), Folder(4, 2), Song(8)]);
        assert!(!s.play(&root.join("gone.ahx")));
        for (find, found) in [("ALPHA", &[Folder(0, 2), Folder(1, 1), Song(0), Song(1)][..]), ("two", &[Folder(2, 1), Song(4)]), ("deep", &[Folder(0, 1), Folder(1, 1), Song(0), Folder(2, 1), Folder(3, 1), Song(2)]), ("nowhere", &[])] {
            s.find = find.into();
            assert_eq!(rows(&s, 1), found, "{find}");
        }
        // One file opened by itself brings only its neighbours.
        assert_eq!(all(&root.join("beta"), false, &Favourites::default()).files.len(), 3);
        let here = all(&root, false, &Favourites::default());
        assert_eq!((here.files.len(), rows(&here, 1)), (1, vec![Song(0)]));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn only_what_is_wanted_is_shown_and_played() {
        use Row::{Folder, Song};
        let root = folder();
        let mut loved = Favourites::default();
        loved.mark(Print::of(&root.join("beta/two.ml")).unwrap(), None, 2);
        let mut s = all(&root, true, &loved);
        s.folders.iter_mut().for_each(|f| f.open = false);
        let next = |s: &Songs, i, by| s.from(i, by, &loved).collect::<Vec<_>>();
        assert_eq!((next(&s, 6, 1), next(&s, 1, -1)), (vec![6, 7, 8], vec![1, 0]));
        s.only = vec!["ML", "MOD"];
        assert_eq!(s.rows(1, &loved).iter().map(|l| l.row).collect::<Vec<_>>(), [Folder(2, 3), Folder(4, 1)]);
        assert_eq!((next(&s, 0, 1), next(&s, 8, -1)), (vec![2, 4, 5, 7], vec![7, 5, 4, 2]));
        // The three with the same thing in them are the same song, whatever they are called.
        (s.only, s.stars) = (Vec::new(), 2);
        assert_eq!(s.rows(1, &loved).iter().map(|l| l.row).collect::<Vec<_>>(), [Folder(2, 3), Folder(3, 1), Song(2), Song(4), Song(5)]);
        assert_eq!(s.like(4).len(), 3);
        s.only = vec!["AHX"];
        assert_eq!((s.rows(1, &loved), next(&s, 0, 1)), (vec![], vec![]));
        // What is not here cannot be asked for.
        let mut other = all(&root.join("beta"), true, &loved);
        s.only = vec!["AHX", "AON"];
        other.follow(&s);
        assert_eq!((other.only, other.stars), (vec!["AHX", "AON"], 2));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn what_is_chosen_stays_in_another_folder() {
        let file = |name: &str, format, sounds| File { path: name.into(), format, size: 1, print: None, sounds, low: name.into() };
        let what = |kind, top| Some(What { kind: Some(kind), top });
        let mut old = Songs { files: vec![file("a.mod", "MOD", None)], formats: vec![("MOD", 1), ("ML", 1)], only: vec!["ML"], stars: 3, ..Songs::default() };
        old.filter = Filter { open: true, kinds: [false, false, true], tops: [8, TOPS.len() - 1] };
        let sounds = [what(Kind::Both, 7600.0), what(Kind::Both, 7400.0), what(Kind::Samples, 9000.0), None, what(Kind::Synths, 0.0)];
        let mut new = Songs { files: sounds.into_iter().map(|s| file("b.mod", "MOD", s)).collect(), formats: vec![("MOD", 5)], ..Songs::default() };
        new.choose_like(&old);
        // What is asked for and not here is seen, or nobody would know why the list is empty.
        assert!(new.stars == 3 && new.filtered() && new.filter == old.filter && new.formats == [("MOD", 5), ("ML", 0)]);
        let shown = |s: &Songs| (0..5).filter(|i| s.wants(*i, &Favourites::default())).collect::<Vec<_>>();
        assert!(shown(&new).is_empty());
        (new.stars, new.only) = (0, vec![]);
        assert_eq!(shown(&new), [0]);
        new.filter.kinds = [false; 3];
        assert_eq!(shown(&new), [0, 2]);
        new.show_all();
        assert!(shown(&new).len() == 5 && new.filter.open && !new.filtered());
        // Songs without samples have no such end, however low one goes, and all songs are let through if none is asked for.
        new.filter.kinds = [true, false, false];
        assert_eq!(shown(&new), [4]);
    }

    #[test]
    fn keys_go_from_line_to_line() {
        let (root, loved) = (folder(), Favourites::default());
        let mut s = all(&root, true, &loved);
        let last = s.rows(0, &loved).len() - 1;
        // Nothing plays yet, so it begins at the top, and stops at both ends.
        assert_eq!(s.go(1, &s.rows(0, &loved)), Some(0));
        assert_eq!(s.go(-1, &s.rows(0, &loved)), Some(0));
        assert_eq!(s.go(isize::MAX, &s.rows(0, &loved)), Some(last));
        assert_eq!(s.go(isize::MIN, &s.rows(0, &loved)), Some(0));
        // From the song that plays, through its tunes.
        let one = s.files.iter().position(|f| f.path.ends_with("beta/One.aon")).unwrap();
        (s.at, s.now) = (None, Some(one));
        let rows = s.rows(3, &loved);
        let line = rows.iter().position(|l| l.row == Row::Song(one)).unwrap();
        assert_eq!(s.go(2, &rows), Some(line + 2));
        assert_eq!(s.at, Some(Row::Tune(1)));
        // Without tunes it is at their song, and when that folder closes, at the folder.
        let rows = s.rows(0, &loved);
        assert_eq!(rows[s.line(Row::Tune(1), &rows).unwrap()].row, Row::Song(one));
        let beta = s.folders.iter().position(|f| f.name == "beta").unwrap();
        s.folders[beta].open = false;
        let rows = s.rows(0, &loved);
        for row in [Row::Song(one), Row::Tune(1)] {
            assert!(matches!(rows[s.line(row, &rows).unwrap()].row, Row::Folder(n, _) if n == beta));
        }
        // Songs that come in before it do not move it, and one that is gone leaves nothing behind.
        s.at = Some(Row::Song(one));
        std::fs::write(root.join("Alpha/aon.a"), b"AON4artofnoise").unwrap();
        let mut next = all(&root, true, &loved);
        next.follow(&s);
        assert!(matches!(next.at, Some(Row::Song(i)) if i == one + 1 && next.files[i].path == s.files[one].path));
        std::fs::remove_file(root.join("beta/One.aon")).unwrap();
        let mut gone = all(&root, true, &loved);
        gone.follow(&next);
        assert_eq!(gone.at, None);
        // With nothing to show there is nowhere to go.
        s.find = "no such song".into();
        assert_eq!(s.go(1, &s.rows(0, &loved)), None);
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn folders_stay_while_their_songs_go_by() {
        let root = folder();
        let s = all(&root, true, &Favourites::default());
        let rows = s.rows(1, &Favourites::default());
        assert_eq!(rows.len(), 14);
        let held = |top, most| s.held(&rows, top, most).into_iter().map(|h| (h.line, h.down)).collect::<Vec<_>>();
        assert_eq!(held(0.0, 5), []);
        assert_eq!(held(0.5, 5), [(0, 0.0), (1, 1.0)]);
        assert_eq!(held(0.5, 1), [(0, 0.0)]);
        // The next song is not in the inner one, and pushes it out.
        assert_eq!(held(1.5, 5), [(0, 0.0), (1, 0.5)]);
        assert_eq!(held(2.0, 5), [(0, 0.0)]);
        assert_eq!(held(3.25, 5), [(0, -0.25)]);
        assert_eq!(held(4.0, 5), []);
        assert_eq!(held(8.0, 5), [(4, 0.0)]);
        assert_eq!((held(13.0, 5), held(99.0, 5)), (vec![], vec![]));
        assert!(s.held(&[], 0.0, 5).is_empty());
        std::fs::remove_dir_all(root).unwrap();
    }

    /// How long a big folder takes: WAVELODIA_FOLDER=… cargo test --release -- --ignored --nocapture big
    #[test]
    #[ignore]
    fn a_big_folder() {
        let Some(root) = std::env::var_os("WAVELODIA_FOLDER") else { return };
        let start = std::time::Instant::now();
        let mut s = all(Path::new(&root), true, &Favourites::default());
        println!("{} songs in {} folders, {:.2?}", s.files.len(), s.folders.len(), start.elapsed());
        s.folders.iter_mut().for_each(|f| f.open = true);
        for find in ["", "a"] {
            s.find = find.into();
            let start = std::time::Instant::now();
            let rows = s.rows(1, &Favourites::default());
            let made = start.elapsed();
            let held = s.held(&rows, rows.len() as f32 * 0.7, 6).len();
            println!("{} lines, {made:.2?}; {held} folders held, {:.2?}", rows.len(), start.elapsed() - made);
        }
    }

    #[test]
    fn stops_looking_when_nobody_waits() {
        let root = folder();
        assert!(Songs::read(&root, true, &Favourites::default(), &Known::new(), &Weak::new(), |_| {}).is_none());
        let reading = Songs::look(root.clone(), true, Favourites::default(), || {});
        // First those with the right names, then the others too.
        let (mut first, mut all) = (reading.songs.recv().unwrap().unwrap(), reading.songs.recv().unwrap().unwrap());
        assert_eq!(((first.files.len(), first.all), (all.files.len(), all.all)), ((8, false), (9, true)));
        first.folders[0].open = false;
        first.find = "x".into();
        all.follow(&first);
        assert_eq!((all.folders[0].open, all.folders[1].open, all.find.as_str()), (false, true, "x"));
        std::fs::remove_dir_all(root).unwrap();
    }

    /// The same folder again, as the window does it.
    fn again(s: &Songs) -> Option<Songs> {
        let reading = s.again(Favourites::default(), || {});
        let mut new = std::iter::from_fn(|| reading.songs.recv().ok()).last()??;
        assert!(new.all);
        new.follow(s);
        Some(new)
    }

    #[test]
    fn files_that_come_and_go_are_noticed() {
        let root = folder();
        let mut s = all(&root, true, &Favourites::default());
        let quick = Duration::from_millis(20);
        let watch = |s: &Songs| Watch::every(quick, s, || {});
        let told = |w: &Watch| (0..500).any(|_| { std::thread::sleep(quick / 2); w.changed() });
        // Nothing happens, so nothing is told.
        let w = watch(&s);
        std::thread::sleep(quick * 15);
        assert!(!w.changed());
        s.folders.iter_mut().for_each(|f| f.open = false);
        assert!(s.play(&root.join("beta").join("two.ml")));
        s.folders[2].open = false;
        std::fs::write(root.join("beta/new.ml"), b"MLEDMODL\0\0").unwrap();
        assert!(told(&w) && !w.changed());
        let mut s = again(&s).unwrap();
        assert!(s.play(&root.join("beta").join("two.ml")));
        assert_eq!((s.files.len(), s.name(s.now.unwrap()).into_owned(), s.beside(1).map(|i| s.name(i).into_owned())), (10, "two.ml".into(), Some("wrong.ahx".into())));
        // What plays is taken away, and what came after it is next.
        let w = watch(&s);
        std::fs::remove_file(root.join("beta/two.ml")).unwrap();
        std::fs::remove_file(root.join("beta/wrong.ahx")).unwrap();
        assert!(told(&w));
        let mut s = again(&s).unwrap();
        assert!(!s.play(&root.join("beta").join("two.ml")));
        assert_eq!([1, -1].map(|by| s.beside(by).map(|i| s.name(i).into_owned())), [Some("mdat.level 1".into()), Some("One.aon".into())]);
        // The place is kept when more happens.
        std::fs::write(root.join("Alpha/more.ml"), b"MLEDMODL\0\0").unwrap();
        let mut s = again(&s).unwrap();
        assert_eq!((s.now, s.beside(1).map(|i| s.name(i).into_owned())), (None, Some("mdat.level 1".into())));
        assert!(s.play(&root.join("Zed.ahx")) && s.beside(1) == Some(s.files.len()));
        // Another song under the same name.
        let w = watch(&s);
        std::fs::write(root.join("Zed.ahx"), b"AON4artofnoise").unwrap();
        assert!(told(&w));
        let s = again(&s).unwrap();
        assert_eq!(s.title(s.files.len() - 1), ("Zed.ahx".into(), "AON"));
        // A folder that is away tells nothing, and one that comes back as it was does not either.
        let w = watch(&s);
        let away = root.with_extension("away");
        std::fs::rename(&root, &away).unwrap();
        std::thread::sleep(quick * 15);
        assert!(!w.changed() && again(&s).is_none());
        std::fs::rename(&away, &root).unwrap();
        std::thread::sleep(quick * 15);
        assert!(!w.changed());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn only_what_is_new_is_read_again() {
        let root = folder();
        let mut s = all(&root, true, &Favourites::default());
        // It would be another one if somebody read it.
        let odd = root.join("Zed.ahx");
        Arc::make_mut(&mut s.seen).get_mut(&odd).unwrap().format = Some("XM");
        let new = again(&s).unwrap();
        assert_eq!(new.files.iter().find(|f| f.path == odd).unwrap().format, "XM");
        assert_eq!((new.files.len(), new.state), (s.files.len(), s.state));
        std::fs::remove_dir_all(root).unwrap();
    }
}
