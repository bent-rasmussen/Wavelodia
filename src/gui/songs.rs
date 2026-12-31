//! The songs to choose from: those in the folders that are open, and maybe in all folders below them, and in lists.
use crate::ahead::Spot;
use crate::favourites::{Favourites, Print};
use crate::history::History;
use crate::playlist;
use crate::scan::{Tunes, What};
use wavelodia::engine::sounds::Chip;
use wavelodia::{HEAD, Song, artist_and_title, sounds_of, typed};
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
fn format(e: &Entry) -> Option<&'static str> {
    if e.away {
        let name = e.path.file_name()?.to_string_lossy().to_lowercase();
        return typed(&name).map(|t| t.1);
    }
    let mut head = Vec::with_capacity(HEAD);
    std::fs::File::open(&e.path).ok()?.take(HEAD as u64).read_to_end(&mut head).ok()?;
    Song::kind(&head)
}

/// Whether only the name is here and reading would fetch the file from a cloud drive.
#[cfg(windows)]
pub fn away(m: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const OFFLINE: u32 = 0x1000 | 0x4_0000 | 0x40_0000;
    m.file_attributes() & OFFLINE != 0
}

#[cfg(target_os = "macos")]
pub fn away(m: &std::fs::Metadata) -> bool {
    use std::os::macos::fs::MetadataExt;
    const DATALESS: u32 = 0x4000_0000;
    m.st_flags() & DATALESS != 0
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn away(_: &std::fs::Metadata) -> bool {
    false
}

#[derive(Clone)]
pub struct File {
    pub path: PathBuf,
    pub format: &'static str,
    /// In bytes.
    pub size: u64,
    /// The same with that of its sounds, if they lie in a file of their own.
    pub whole: u64,
    /// What is in it, for those that are as long as a favourite.
    pub print: Option<Print>,
    /// What its tunes are made of, if somebody asked and it has been gone through.
    pub sounds: Option<Tunes>,
    /// The days on which it was played, once for each time.
    pub days: Vec<i64>,
    /// The tune that a list means.
    pub tune: Option<usize>,
    /// When it was written.
    pub time: Option<SystemTime>,
    /// Who made it and what it is called, if its name tells.
    whose: Option<(String, String)>,
    /// Its name in small letters.
    low: String,
    /// The folders it is in, and its place in a list. It is nought in a folder.
    way: Way,
    place: usize,
}

impl File {
    /// Its name without its type.
    fn short(&self) -> std::borrow::Cow<'_, str> {
        let name = self.path.file_name().unwrap_or_default().to_string_lossy();
        // Only if the type is right; otherwise it is part of what one wants to see.
        match typed(&name).filter(|t| t.1 == self.format) {
            Some((short, _)) => short.to_owned().into(),
            None => name,
        }
    }
}

/// What the songs in the list stand under.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Under {
    #[default]
    Folders,
    Artists,
    Nothing,
}

/// What comes first in the list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sort {
    #[default]
    Name,
    Newest,
    Format,
    Largest,
}

/// How the list is arranged, and with `turned` what usually comes first comes last.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Arranged {
    pub under: Under,
    pub sort: Sort,
    pub turned: bool,
}

/// A song on its way into the list: what it stands under, its name there as it is sorted, and itself.
type Placed = (Way, String, File);

impl Arranged {
    /// Puts them into order, and tells what each of them stands under.
    fn arrange(self, files: Vec<File>) -> (Vec<Way>, Vec<File>) {
        let artists = if self.under == Under::Artists { artists(&files) } else { HashMap::new() };
        let mut all: Vec<Placed> = files.into_iter().map(|f| match (self.under, &f.whose) {
            (Under::Folders, _) => (f.way.clone(), in_order(&f.short()), f),
            (Under::Artists, Some((who, what))) => (artists[&letters(who)].clone(), in_order(what), f),
            (Under::Artists, None) => (artists[""].clone(), in_order(&f.short()), f),
            (Under::Nothing, _) => (Way::default(), in_order(&f.short()), f),
        }).collect();
        all.sort_by(|a, b| self.order(a, b));
        all.into_iter().map(|(way, _, f)| (way, f)).unzip()
    }

    /// As the list shows them: folders come before the songs beside them.
    fn order(self, (way, name, a): &Placed, (other, called, b): &Placed) -> Ordering {
        let turn = |o: Ordering| if self.turned { o.reverse() } else { o };
        let names = |o: Ordering| if self.sort == Sort::Name { turn(o) } else { o };
        let ways = if Arc::ptr_eq(way, other) {
            Ordering::Equal
        } else {
            let step = |(a, b): (&Step, &Step)| a.place.cmp(&b.place).then_with(|| names(a.cmp(b)));
            // Whichever goes on is in a folder beside the other one.
            way.iter().zip(other.iter()).map(step).find(|o| o.is_ne()).unwrap_or_else(|| other.len().cmp(&way.len()))
        };
        // A playlist has an order of its own.
        let place = if self.under == Under::Folders { a.place.cmp(&b.place) } else { Ordering::Equal };
        let by = match self.sort {
            Sort::Name => Ordering::Equal,
            Sort::Newest => b.time.cmp(&a.time),
            Sort::Format => a.format.cmp(b.format),
            Sort::Largest => b.whole.cmp(&a.whole),
        };
        ways.then(place).then_with(|| turn(by)).then_with(|| names(name.cmp(called))).then_with(|| a.low.cmp(&b.low)).then_with(|| a.path.cmp(&b.path)).then_with(|| a.tune.cmp(&b.tune))
    }
}

fn letters(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// What the songs of each artist stand under, by the letters of the name. It is written the way most of them have it. The
/// one without letters is for those whose name does not tell, and comes last.
fn artists(files: &[File]) -> HashMap<String, Way> {
    let mut written: HashMap<String, HashMap<&str, usize>> = HashMap::new();
    for (who, _) in files.iter().filter_map(|f| f.whose.as_ref()) {
        *written.entry(letters(who)).or_default().entry(who).or_default() += 1;
    }
    let one = |place: usize, name: &str| -> Way { [Step::new(place, name.to_owned())].into() };
    let mut all: HashMap<String, Way> = written.into_iter().filter_map(|(low, names)| {
        let most = names.into_iter().max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(a.0)))?;
        Some((low, one(0, most.0)))
    }).collect();
    all.insert(String::new(), one(1, super::text::NO_ARTIST));
    all
}

/// A name such that 2 comes before 10 when it is compared letter by letter: before each number is how long it is.
fn in_order(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 4);
    let mut rest = name;
    while let Some(c) = rest.chars().next() {
        if c.is_ascii_digit() {
            let end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
            let number = rest[..end].trim_start_matches('0');
            out.push(char::from(b'0' + number.len().min(40) as u8));
            out.push_str(number);
            rest = &rest[end..];
        } else {
            // Those who write names without spaces mean them.
            if c == '_' { out.push(' ') } else { out.extend(c.to_lowercase()) }
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}

/// A folder that was opened, or a list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Root {
    pub path: PathBuf,
    /// Whether the folders below it are opened too.
    pub deep: bool,
    /// But not these.
    pub out: Vec<PathBuf>,
}

/// The same for all ways to write it.
fn plain(p: &Path) -> PathBuf {
    if cfg!(windows) { p.to_string_lossy().to_lowercase().into() } else { p.into() }
}

impl Root {
    /// Whether it is a list, and the folder it is for what is opened by itself.
    pub fn list(&self) -> bool {
        playlist::is(&self.path)
    }

    pub fn is(&self, path: &Path) -> bool {
        plain(&self.path) == plain(path)
    }

    /// Whether all that lies there is in it.
    pub fn holds(&self, path: &Path) -> bool {
        self.deep && !self.list() && plain(path).starts_with(plain(&self.path)) && !self.leaves_out(path)
    }

    /// Nothing of this folder is wanted any more. What was left out in it needs no mention then.
    pub fn leave_out(&mut self, path: &Path) {
        if self.holds(path) {
            self.out.retain(|o| !plain(o).starts_with(plain(path)));
            self.out.push(path.to_path_buf());
        }
    }

    /// Whether somebody wants to see nothing of that folder.
    fn leaves_out(&self, path: &Path) -> bool {
        !self.out.is_empty() && self.out.iter().any(|o| plain(path).starts_with(plain(o)))
    }

    pub fn name(&self) -> String {
        let name = if self.list() { self.path.file_stem() } else { self.path.file_name() };
        name.unwrap_or(self.path.as_os_str()).to_string_lossy().into_owned()
    }
}

/// These with some more. What is in one of them already is not there twice.
pub fn with(roots: &[Root], new: &[Root]) -> Vec<Root> {
    let mut all = roots.to_vec();
    for n in new {
        // Whoever opens a folder that was left out wants it back.
        all.iter_mut().for_each(|r| r.out.retain(|o| !n.is(o)));
        if all.iter().any(|r| r.is(&n.path) && (r.deep || !n.deep) || r.holds(&n.path) && !n.list()) {
            continue;
        }
        let there = all.iter().position(|r| r.is(&n.path)).unwrap_or(all.len());
        all.retain(|r| !r.is(&n.path) && (r.list() || !n.holds(&r.path)));
        all.insert(there.min(all.len()), n.clone());
    }
    all
}

/// What became of one of them.
#[derive(Clone, Default)]
pub struct Opened {
    pub root: Root,
    /// Its songs.
    pub files: Range<usize>,
    /// How many songs of a list are not there.
    pub missing: usize,
    /// The folders that the songs of a list were chosen from. Of a folder it is the folder.
    pub folders: Vec<PathBuf>,
    /// What it was like. Nothing if it could not be read.
    state: Option<u64>,
}

impl Opened {
    pub fn gone(&self) -> bool {
        self.state.is_none()
    }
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
    /// When it must have been played.
    pub played: Played,
    /// Only those as large as these, in the order of `SIZES`, if there are any.
    pub sizes: [bool; SIZES.len() + 1],
    /// Only those that are so much of a chiptune, in the order of `Chip`, if there are any.
    pub chips: [bool; 3],
    /// Only those with so many voices that are heard, in the order of `VOICES`, if there are any.
    pub voices: [bool; VOICES.len() + 1],
    /// Only those of which a synthesizer can play the most.
    pub rebuilt: bool,
}

/// Where one size of a song ends and the next begins, in bytes.
pub const SIZES: [u64; 4] = [20 << 10, 100 << 10, 500 << 10, 2 << 20];

/// The same for its voices.
pub const VOICES: [usize; 4] = [5, 9, 17, 33];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Played {
    #[default]
    Any,
    Never,
    /// Today, or so many days before it.
    Within(i64),
}

impl Played {
    fn lets(self, days: &[i64], today: i64) -> bool {
        match self {
            Self::Any => true,
            Self::Never => days.is_empty(),
            Self::Within(n) => days.last().is_some_and(|d| *d >= today - n),
        }
    }
}

impl Default for Filter {
    fn default() -> Self {
        Self { open: false, kinds: [false; 3], tops: [0, TOPS.len() - 1], played: Played::Any, sizes: [false; 5], chips: [false; 3], voices: [false; 5], rebuilt: false }
    }
}

impl Filter {
    /// What is asked for the treble, if anything is.
    pub fn span(&self) -> [Option<f32>; 2] {
        self.tops.map(|i| Some(TOPS[i]).filter(|r| *r > 0.0 && r.is_finite()))
    }

    /// Whether one has to go through the songs for it.
    pub fn asks(&self) -> bool {
        self.kinds.contains(&true) || self.chips.contains(&true) || self.voices.contains(&true) || self.rebuilt || self.span() != [None; 2]
    }

    /// Whether it leaves anything out at all.
    pub fn chooses(&self) -> bool {
        self.asks() || self.played != Played::Any || self.sizes.contains(&true)
    }

    fn fits(&self, size: u64) -> bool {
        !self.sizes.contains(&true) || self.sizes[SIZES.iter().filter(|s| size >= **s).count()]
    }

    /// One of its tunes is enough. A song that has not been gone through yet has to wait.
    fn lets(&self, tunes: Option<&Tunes>) -> bool {
        !self.asks() || tunes.is_some_and(|t| t.iter().any(|t| self.likes(t.1)))
    }

    fn likes(&self, w: What) -> bool {
        // As the display has it.
        let ([from, to], top) = (self.span(), (w.top / 1000.0).round());
        let kind = !self.kinds.contains(&true) || w.kind.is_some_and(|k| self.kinds[k as usize]);
        // A recording has nothing of a chip as far as anybody can tell.
        let chip = !self.chips.contains(&true) || self.chips[w.chip.unwrap_or(Chip::None) as usize];
        // A recording has none.
        let voices = !self.voices.contains(&true) || w.voices > 0 && self.voices[VOICES.iter().filter(|v| w.voices >= **v).count()];
        kind && chip && voices && (!self.rebuilt || w.rebuilt == Some(true)) && (from.is_none() && to.is_none() || w.top > 0.0 && from.is_none_or(|f| top >= f) && to.is_none_or(|t| top <= t))
    }
}

/// What was found out about a file, and what it was like then. It is only read again when it has changed.
#[derive(Clone)]
struct Seen {
    size: u64,
    time: Option<SystemTime>,
    format: Option<&'static str>,
    print: Option<Print>,
    /// How much its other file has, if it needs one.
    more: u64,
}

/// The folders on the way to a song.
type Way = Arc<[Step]>;

/// One of them. The first in the list is the least.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Step {
    /// The folders that a list is made from come in its own order. All others have nought here.
    place: usize,
    /// As it is sorted, in small letters, and as it is.
    order: String,
    low: String,
    name: String,
}

impl Step {
    fn new(place: usize, name: String) -> Self {
        Self { place, order: in_order(&name), low: name.to_lowercase(), name }
    }
}

/// Which root it is from.
type Found = (usize, File);
type Known = HashMap<PathBuf, Seen>;

/// A file in a folder or a list, how long it is and when it was written.
struct Entry {
    root: usize,
    way: Way,
    path: PathBuf,
    tune: Option<usize>,
    place: usize,
    size: u64,
    time: Option<SystemTime>,
    /// Whether reading it would fetch it from a cloud drive.
    away: bool,
}

/// What was found in a root.
#[derive(Default)]
struct Listed {
    files: Vec<Entry>,
    missing: usize,
    folders: Vec<PathBuf>,
    /// Another number as soon as a file comes, goes or changes.
    state: u64,
}

impl Listed {
    /// The order in which they come says nothing.
    fn mix(&mut self, what: impl Hash) {
        let mut one = DefaultHasher::new();
        what.hash(&mut one);
        self.state = self.state.wrapping_add(one.finish());
    }
}

fn way(place: usize, below: &Path) -> impl Iterator<Item = Step> {
    below.iter().map(|p| p.to_string_lossy()).map(move |p| Step::new(place, p.into_owned()))
}

/// All files of a root. Nothing if it cannot be read or nobody waits for it any more.
fn list(n: usize, root: &Root, given_up: &dyn Fn() -> bool) -> Option<Listed> {
    if root.list() { songs_of(n, &root.path, given_up) } else { files_in(n, root, given_up) }
}

fn files_in(root: usize, r: &Root, given_up: &dyn Fn() -> bool) -> Option<Listed> {
    let mut all = Listed { folders: vec![r.path.clone()], ..Listed::default() };
    let mut folders = vec![r.path.clone()];
    while let Some(folder) = folders.pop() {
        if given_up() {
            return None;
        }
        let way: Way = way(0, folder.strip_prefix(&r.path).unwrap_or(&folder)).collect();
        // An empty path is where the program is.
        let read = std::fs::read_dir(if folder.as_os_str().is_empty() { Path::new(".") } else { &folder });
        if read.is_err() && folder == r.path {
            return None;
        }
        for e in read.into_iter().flatten().flatten() {
            // Links are not followed, so this comes to an end.
            match e.file_type() {
                Ok(t) if t.is_dir() => folders.extend(r.deep.then(|| folder.join(e.file_name())).filter(|f| !r.leaves_out(f))),
                Ok(t) if t.is_file() => {
                    let about = e.metadata().ok();
                    let (size, time) = (about.as_ref().map_or(0, |m| m.len()), about.as_ref().and_then(|m| m.modified().ok()));
                    all.mix((&folder, e.file_name(), size, time));
                    all.files.push(Entry { root, way: way.clone(), path: folder.join(e.file_name()), tune: None, place: 0, size, time, away: about.is_some_and(|m| away(&m)) });
                }
                _ => {}
            }
        }
    }
    Some(all)
}

/// Those of a list, in the folders that it says it is made from, or else one after the other.
fn songs_of(root: usize, path: &Path, given_up: &dyn Fn() -> bool) -> Option<Listed> {
    let playlist::List { songs, folders } = playlist::read(path).ok()?;
    let mut all = Listed::default();
    let mut ways: HashMap<PathBuf, Way> = HashMap::new();
    for (place, s) in songs.into_iter().enumerate() {
        if given_up() {
            return None;
        }
        let about = std::fs::metadata(&s.path).ok().filter(|m| m.is_file());
        let (size, time) = (about.as_ref().map_or(0, |m| m.len()), about.as_ref().and_then(|m| m.modified().ok()));
        all.mix((place, &s.path, s.tune, size, time));
        let Some(about) = about else {
            all.missing += 1;
            continue;
        };
        let way = ways.entry(s.path.parent().map(Path::to_path_buf).unwrap_or_default()).or_insert_with_key(|within| {
            let Some((n, below)) = folders.iter().enumerate().find_map(|(n, f)| Some((n, within.strip_prefix(f).ok()?))) else { return Way::default() };
            let name = folders[n].file_name().filter(|_| folders.len() > 1).map(Path::new);
            name.into_iter().flat_map(|name| way(n, name)).chain(way(0, below)).collect()
        }).clone();
        all.files.push(Entry { root, way, path: s.path, tune: s.tune, place, size, time, away: away(&about) });
    }
    all.mix(&folders);
    all.folders = folders;
    Some(all)
}

/// Which of these are songs. Waiting for the disk takes the time, so many are asked for at once.
fn check(files: &[Entry], loved: &Favourites, known: &Known, wanted: &Weak<()>, progress: &Progress) -> Vec<(usize, Seen)> {
    let next = AtomicUsize::new(0);
    let look = || {
        let mut found = Vec::new();
        while let Some((i, e)) = Some(next.fetch_add(1, Relaxed)).and_then(|i| Some((i, files.get(i)?))).filter(|_| wanted.strong_count() > 0) {
            let (size, time) = (e.size, e.time);
            let before = known.get(&e.path).filter(|s| s.size == size && s.time == time && time.is_some());
            let format = before.map_or_else(|| format(e), |s| s.format);
            let print = before.and_then(|s| s.print).or_else(|| if format.is_none() || e.away { None } else { loved.look(&e.path, size) });
            let beside = || format.filter(|f| *f == "TFMX" && !e.away).and_then(|_| std::fs::metadata(sounds_of(&e.path)?).ok()).map_or(0, |m| m.len());
            progress.done.fetch_add(1, Relaxed);
            progress.songs.fetch_add(usize::from(format.is_some()), Relaxed);
            found.push((i, Seen { size, time, format, print, more: before.map_or_else(beside, |s| s.more) }));
        }
        found
    };
    std::thread::scope(|s| {
        let threads: Vec<_> = (0..files.len().div_ceil(50).min(16)).map(|_| s.spawn(look)).collect();
        threads.into_iter().flat_map(|t| t.join().unwrap_or_default()).collect()
    })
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
    /// What is looked for is shown in folders that are closed too. This one was closed since then.
    shut: bool,
    /// Its songs with all below it, and those that lie in it.
    files: Range<usize>,
    own: Range<usize>,
    /// Where the folders below it end.
    end: usize,
    /// Which of the roots it is in, and whether it is that one itself. It is only shown when there are several.
    pub root: usize,
    pub top: bool,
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
    pub roots: Vec<Opened>,
    pub files: Vec<File>,
    /// The folders, or whatever else the songs stand under.
    pub folders: Vec<Folder>,
    pub arranged: Arranged,
    /// Songs that are in no folder but the only one that was opened.
    own: Range<usize>,
    /// The formats there are, and how many songs of each.
    pub formats: Vec<(&'static str, usize)>,
    /// The one that plays.
    pub now: Option<usize>,
    /// Only songs and folders with this in their name are shown.
    pub find: String,
    /// What was looked for the last time somebody asked, if anything was.
    sought: Option<String>,
    /// Only these formats, if there are any here.
    pub only: Vec<&'static str>,
    /// Only those with so many stars or more.
    pub stars: u8,
    pub filter: Filter,
    /// False while there may be more, with names that do not say what they are.
    pub all: bool,
    /// The line that the keys are at, or a folder that was clicked.
    pub at: Option<Row>,
    /// The one that plays, if somebody asked to see it though it is not wanted.
    guest: Option<usize>,
    /// Where the song that plays was, if its file is gone: before this one.
    gap: Option<usize>,
    /// All that was looked at.
    seen: Arc<Known>,
    today: i64,
}

impl Songs {
    /// The songs in these. Gives up when nobody waits for it any more. Nothing if none of them can be read.
    /// `known` is what was found there before.
    fn read(roots: &[Root], loved: &Favourites, known: &Known, wanted: &Weak<()>, progress: &Progress, arranged: Arranged, early: impl FnOnce(Self)) -> Option<Self> {
        let given_up = || wanted.strong_count() == 0;
        let mut lists: Vec<_> = roots.iter().enumerate().map(|(n, r)| list(n, r, &given_up)).collect();
        if given_up() || lists.iter().all(Option::is_none) {
            return None;
        }
        let opened: Vec<Opened> = roots.iter().zip(&lists).map(|(root, l)| {
            let (missing, folders) = l.as_ref().map(|l| (l.missing, l.folders.clone())).unwrap_or_default();
            Opened { root: root.clone(), files: 0..0, missing, folders, state: l.as_ref().map(|l| l.state) }
        }).collect();
        // Those with the right names come first, so that one can listen while the rest is looked at.
        let files = lists.iter_mut().flatten().flat_map(|l| std::mem::take(&mut l.files));
        let (likely, rest): (Vec<_>, Vec<_>) = files.partition(|e| e.path.file_name().is_some_and(|n| typed(&n.to_string_lossy()).is_some()) || known.get(&e.path).is_some_and(|s| s.format.is_some()));
        progress.of.store(likely.len() + rest.len(), Relaxed);
        let songs = |all: &[Entry], seen: &[(usize, Seen)]| -> Vec<Found> {
            seen.iter().filter_map(|(i, s)| {
                let Entry { root, way, path, tune, place, .. } = &all[*i];
                let low = path.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
                Some((*root, File { path: path.clone(), format: s.format?, size: s.size, whole: s.size + s.more, print: s.print, sounds: None, days: Vec::new(), tune: *tune, time: s.time, whose: artist_and_title(path), low, way: way.clone(), place: *place }))
            }).collect()
        };
        let first = check(&likely, loved, known, wanted, progress);
        let mut found = songs(&likely, &first);
        let mut seen: Known = first.into_iter().map(|(i, s)| (likely[i].path.clone(), s)).collect();
        if !rest.is_empty() {
            early(Self::sorted(opened.clone(), found.clone(), false, arranged));
            let more = check(&rest, loved, known, wanted, progress);
            found.extend(songs(&rest, &more));
            seen.extend(more.into_iter().map(|(i, s)| (rest[i].path.clone(), s)));
        }
        Some(Self { seen: Arc::new(seen), ..Self::sorted(opened, found, true, arranged) })
    }

    /// One root after the other. With several of them each is a folder by itself.
    fn sorted(mut roots: Vec<Opened>, found: Vec<Found>, all: bool, arranged: Arranged) -> Self {
        let open = found.len() <= MANY;
        let mut each: Vec<Vec<File>> = roots.iter().map(|_| Vec::new()).collect();
        found.into_iter().for_each(|(n, f)| each[n].push(f));
        let several = roots.len() > 1;
        let names: Vec<String> = roots.iter().map(|r| r.root.name()).collect();
        let mut out = Self { all, arranged, ..Self::default() };
        for (n, (files, r)) in each.into_iter().zip(&mut roots).enumerate() {
            let (ways, mut files) = arranged.arrange(files);
            let (folders, own) = tree(&ways, open);
            let (at, before) = (out.files.len(), out.folders.len());
            let more = before + usize::from(several);
            let by = |r: &Range<usize>| r.start + at..r.end + at;
            r.files = at..at + files.len();
            if several {
                // Those that are called the same are told apart by where they lie.
                let within = r.root.path.parent().and_then(Path::file_name).filter(|_| names.iter().filter(|m| **m == names[n]).count() > 1);
                let name = within.map_or_else(|| names[n].clone(), |w| format!("{} ({})", names[n], w.to_string_lossy()));
                out.folders.push(Folder { low: name.to_lowercase(), name, inside: None, depth: 0, open: true, shut: false, files: r.files.clone(), own: by(&own), end: more + folders.len(), root: n, top: true });
            } else {
                out.own = own;
            }
            out.folders.extend(folders.into_iter().map(|f| Folder {
                inside: f.inside.map(|i| i + more).or(several.then_some(before)), depth: f.depth + usize::from(several), files: by(&f.files), own: by(&f.own), end: f.end + more, root: n, ..f
            }));
            out.files.append(&mut files);
        }
        if several {
            out.own = out.files.len()..out.files.len();
        }
        for f in &out.files {
            match out.formats.iter_mut().find(|k| k.0 == f.format) {
                Some(k) => k.1 += 1,
                None => out.formats.push((f.format, 1)),
            }
        }
        out.formats.sort_by_key(|k| (std::cmp::Reverse(k.1), k.0));
        Self { roots, ..out }
    }

    /// The same without one of the roots.
    pub fn without(&self, root: usize) -> Self {
        let (mut roots, mut found) = (Vec::new(), Vec::new());
        for (_, r) in self.roots.iter().enumerate().filter(|(n, _)| *n != root) {
            found.extend(self.files[r.files.clone()].iter().map(|f| (roots.len(), f.clone())));
            roots.push(r.clone());
        }
        let mut new = Self { seen: self.seen.clone(), ..Self::sorted(roots, found, self.all, self.arranged) };
        new.follow(self);
        new
    }

    /// The same songs in another order.
    pub fn arrange(&mut self, arranged: Arranged) {
        let found = self.roots.iter().enumerate().flat_map(|(n, r)| self.files[r.files.clone()].iter().map(move |f| (n, f.clone()))).collect();
        self.arranged = arranged;
        let mut new = Self { seen: self.seen.clone(), ..Self::sorted(self.roots.clone(), found, self.all, arranged) };
        new.follow(self);
        if let Some(i) = new.now {
            new.open_around(i);
        }
        *self = new;
    }

    /// Takes over what was read again, if it is the same songs. Then nothing in the list has to move, and whatever goes through
    /// it can go on.
    pub fn renew(&mut self, new: &Self) -> bool {
        let root = |(a, b): (&Opened, &Opened)| a.root == b.root && a.files == b.files && a.missing == b.missing && a.folders == b.folders && !a.gone();
        let file = |(a, b): (&File, &File)| a.path == b.path && a.tune == b.tune && a.whole == b.whole && a.time == b.time && a.format == b.format;
        let same = self.all && new.all && self.arranged == new.arranged && self.roots.len() == new.roots.len() && self.files.len() == new.files.len()
            && new.roots.iter().zip(&self.roots).all(root) && new.files.iter().zip(&self.files).all(file);
        if same {
            self.roots.clone_from(&new.roots);
            self.seen = new.seen.clone();
        }
        same
    }

    /// Where this folder is, if it lies in one that was opened. In a list the folders are only names, and so are artists.
    pub fn path_of(&self, n: usize) -> Option<PathBuf> {
        if self.arranged.under != Under::Folders {
            return None;
        }
        let (f, root) = (&self.folders[n], &self.roots[self.folders[n].root].root);
        let below = self.files.get(f.files.start)?.path.strip_prefix(&root.path).ok().filter(|_| !f.top && !root.list())?;
        Some(root.path.join(below.iter().take(f.low.split(" / ").count()).collect::<PathBuf>()))
    }

    /// The same without this folder.
    pub fn leave_out(&self, path: &Path) -> Self {
        let (mut roots, mut found) = (self.roots.clone(), Vec::new());
        for (n, r) in roots.iter_mut().enumerate() {
            r.root.leave_out(path);
            found.extend(self.files[r.files.clone()].iter().filter(|f| r.root.list() || !r.root.leaves_out(&f.path)).map(|f| (n, f.clone())));
        }
        let mut new = Self { seen: self.seen.clone(), ..Self::sorted(roots, found, self.all, self.arranged) };
        new.follow(self);
        new
    }

    /// What is open, for whoever opens it again.
    pub fn open(&self) -> Vec<Root> {
        self.roots.iter().map(|r| r.root.clone()).collect()
    }

    /// The root that this song is in.
    fn root_of(&self, i: usize) -> Option<&Opened> {
        self.roots.iter().find(|r| r.files.contains(&i))
    }

    /// What makes a folder the same one in another list.
    fn place_in<'a>(&'a self, f: &'a Folder) -> (&'a Path, bool, &'a str) {
        (&self.roots[f.root].root.path, f.top, if f.top { "" } else { &f.low })
    }

    /// The songs in this folder or list, which may be one that is open or lie in one, as they stand here. None if there are none.
    pub fn within(&self, path: &Path) -> Option<Vec<usize>> {
        let all = if let Some(r) = self.roots.iter().find(|r| r.root.is(path)) {
            r.files.clone().collect()
        } else {
            let folder = plain(path);
            self.roots.iter().find(|r| r.root.holds(path))?.files.clone().filter(|i| plain(&self.files[*i].path).starts_with(&folder)).collect()
        };
        Some(all).filter(|all: &Vec<usize>| !all.is_empty())
    }

    /// The folder that what is open lies in. A whole drive is none, for it would take long to look through.
    pub fn above(&self) -> Option<&Path> {
        let [one] = &self.roots[..] else { return None };
        one.root.path.parent().filter(|p| p.parent().is_some())
    }

    /// Opens this folder in the list, and goes on from there.
    pub fn stand_on(&mut self, path: &Path) {
        // The folders are not there to be stood on when the songs stand under something else.
        let Some((files, name)) = self.within(path).zip(path.file_name()).filter(|_| self.arranged.under == Under::Folders) else { return };
        let files = files[0]..files[files.len() - 1] + 1;
        let name = plain(name.as_ref());
        let Some(n) = self.folders.iter().position(|f| f.files == files && Path::new(&f.name).components().next_back().is_some_and(|c| plain(c.as_os_str().as_ref()) == name)) else { return };
        self.at = Some(Row::Folder(n, files.len()));
        let mut open = Some(n);
        while let Some(n) = open {
            (self.folders[n].open, self.folders[n].shut) = (true, false);
            open = self.folders[n].inside;
        }
    }

    /// The folder to begin in when something is to be opened.
    pub fn near(&self) -> &Path {
        let root = self.now.and_then(|i| self.root_of(i)).or(self.roots.first()).map(|r| &r.root);
        root.and_then(|r| if r.list() { r.path.parent() } else { Some(&*r.path) }).unwrap_or(Path::new(""))
    }

    /// The song that somebody asks for by its place in what is shown, or by its name or a part of that.
    pub fn called(&self, what: &str, loved: &Favourites) -> Option<usize> {
        let shown = self.shown(loved);
        if let Ok(n) = what.trim().parse::<usize>() {
            return shown.get(n.checked_sub(1)?).copied();
        }
        let what = what.trim().to_lowercase();
        // The nearest to what was asked for, and of those that are as near the first.
        let far = |i: usize| {
            let (title, file) = (self.title(i).0.to_lowercase(), &self.files[i].low);
            [title == what || *file == what, title.starts_with(&what), file.contains(&what)].iter().position(|t| *t)
        };
        shown.into_iter().filter_map(|i| Some((far(i)?, i))).min().map(|(_, i)| i)
    }

    /// Where a song of the list before is now: in the same root if it can be, for it may be in several.
    fn place_of(&self, before: &Self, i: usize) -> Option<usize> {
        let (f, root) = (&before.files[i], before.root_of(i));
        let same = |i: &usize| self.files[*i].path == f.path && self.files[*i].tune == f.tune;
        let there = root.and_then(|r| self.roots.iter().find(|o| o.root.path == r.root.path)).map_or(0..0, |o| o.files.clone());
        let from = root.map_or(0, |r| i - r.files.start) + there.start;
        there.filter(same).min_by_key(|i| i.abs_diff(from)).or_else(|| (0..self.files.len()).find(same))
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
        self.today = before.today;
        if self.arranged != before.arranged || self.roots.iter().any(Opened::gone) {
            // A drive that is away for a while is no reason to empty the list.
            let kept = |r: &Opened| before.roots.iter().find(|o| r.gone() && o.root == r.root).map(|o| before.files[o.files.clone()].to_vec());
            let found = self.roots.iter().enumerate().flat_map(|(n, r)| kept(r).unwrap_or_else(|| self.files[r.files.clone()].to_vec()).into_iter().map(move |f| (n, f))).collect();
            *self = Self { seen: self.seen.clone(), ..Self::sorted(self.roots.clone(), found, self.all, before.arranged) };
        }
        self.find.clone_from(&before.find);
        self.choose_like(before);
        let was: HashMap<_, _> = before.folders.iter().map(|f| (before.place_in(f), (f.open, f.shut))).collect();
        let open: Vec<_> = self.folders.iter().map(|f| was.get(&self.place_in(f)).copied().unwrap_or((f.open, false))).collect();
        self.folders.iter_mut().zip(open).for_each(|(f, open)| (f.open, f.shut) = open);
        self.sought.clone_from(&before.sought);
        self.now = before.now.and_then(|i| self.place_of(before, i));
        self.guest = self.now.filter(|_| before.guest.is_some());
        // What plays may be gone. The next one is then the one that came after it.
        let after = before.now.map(|i| i + 1).or(before.gap);
        if let Some(i) = after.filter(|_| self.now.is_none()) {
            let at: HashMap<&Path, usize> = self.files.iter().enumerate().rev().map(|(i, f)| (&*f.path, i)).collect();
            self.gap = Some(before.files[i..].iter().find_map(|f| at.get(&*f.path).copied()).unwrap_or(self.files.len()));
        }
        self.at = before.at.and_then(|row| match row {
            Row::Song(i) => self.place_of(before, i).map(Row::Song),
            Row::Folder(n, count) => {
                let old = before.place_in(&before.folders[n]);
                self.folders.iter().position(|f| self.place_in(f) == old).map(|n| Row::Folder(n, count))
            }
            Row::Tune(_) => Some(row),
        });
        let heard: HashMap<&Path, (u64, &Tunes)> = before.files.iter().filter_map(|f| Some((&*f.path, (f.size, f.sounds.as_ref()?)))).collect();
        self.files.iter_mut().filter(|_| !heard.is_empty()).for_each(|f| f.sounds = heard.get(&*f.path).filter(|h| h.0 == f.size).map(|h| h.1.clone()));
        // Marked while this one was being read.
        let known: HashMap<&Path, Print> = before.files.iter().filter_map(|f| Some((&*f.path, f.print?))).collect();
        self.files.iter_mut().filter(|_| !known.is_empty()).for_each(|f| f.print = f.print.or_else(|| known.get(&*f.path).copied()));
    }

    /// Reads on its own thread, for a folder can hold very much. Dropping what comes back stops it. Only what is new since
    /// this list was read takes time.
    pub fn look(&self, roots: Vec<Root>, loved: Favourites, news: impl Fn() + Send + 'static) -> Reading {
        let (send, songs) = mpsc::channel();
        let (wanted, known) = (Arc::new(()), self.seen.clone());
        let (weak, asked, progress, arranged) = (Arc::downgrade(&wanted), roots.clone(), Arc::new(Progress::default()), self.arranged);
        let tells = progress.clone();
        std::thread::spawn(move || {
            let songs = Self::read(&asked, &loved, &known, &weak, &tells, arranged, |songs| {
                let _ = send.send(Some(songs));
                news();
            });
            let _ = send.send(songs);
            news();
        });
        Reading { songs, roots, progress, since: Instant::now(), _wanted: wanted }
    }

    /// Marks the song that plays and opens the folders it is in. False if it is not among them. Where it is there several
    /// times it is the one that is marked already, or else the next to that, but not with another tune.
    pub fn play(&mut self, path: &Path, tune: usize) -> bool {
        let same = |i: &usize| self.files[*i].path == path;
        let here = self.now.or(self.gap).unwrap_or(0);
        self.set(self.now.filter(same).or_else(|| (0..self.files.len()).filter(same).min_by_key(|i| (self.files[*i].tune.is_some_and(|t| t != tune), i.abs_diff(here)))));
        self.now.is_some()
    }

    pub fn set(&mut self, now: Option<usize>) {
        self.now = now;
        self.guest = self.guest.filter(|_| self.guest == now);
        if let Some(i) = now {
            self.gap = None;
            self.open_around(i);
        }
    }

    fn open_around(&mut self, i: usize) {
        self.folders.iter_mut().filter(|f| f.files.contains(&i)).for_each(|f| (f.open, f.shut) = (true, false));
    }

    /// Sees to it that the song that plays has a line in the list, whatever is chosen and in whatever folder it is.
    pub fn show_now(&mut self) {
        // The keys go on from there as well.
        (self.guest, self.at) = (self.now, None);
        if let Some(i) = self.now {
            self.open_around(i);
        }
    }

    /// Whether it is only in the list because somebody asked where it is.
    pub fn is_guest(&self, i: usize, loved: &Favourites) -> bool {
        let find = self.find.trim().to_lowercase();
        self.guest == Some(i) && !(self.wants(i, loved) && (self.files[i].low.contains(&find) || self.folders.iter().any(|f| f.files.contains(&i) && f.low.contains(&find))))
    }

    /// Whether there is a folder at all. It may have lost its songs.
    pub fn is_open(&self) -> bool {
        !self.roots.is_empty()
    }

    /// The one after the one that plays, or with -1 the one before.
    pub fn beside(&self, by: isize) -> Option<usize> {
        self.now.and_then(|i| i.checked_add_signed(by)).or_else(|| self.gap.filter(|_| self.now.is_none())?.checked_add_signed(by.min(0)))
    }

    /// By this one of them is known again when they have been read anew.
    pub fn line_at(&self, i: usize) -> Spot {
        Spot { path: self.files[i].path.clone(), tune: self.files[i].tune, near: i }
    }

    /// Where it is now. A song may be there several times, and then it is the nearest to where it was.
    pub fn find_spot(&self, line: &Spot) -> Option<usize> {
        let all = self.files.iter().enumerate().filter(|(_, f)| f.path == line.path);
        all.min_by_key(|(i, f)| (f.tune != line.tune, i.abs_diff(line.near))).map(|a| a.0)
    }

    /// What is to be opened for it.
    pub fn entry(&self, i: usize) -> playlist::Entry {
        playlist::Entry { path: self.files[i].path.clone(), tune: self.files[i].tune.or_else(|| self.first_tune(i)) }
    }

    /// Whether this kind of song is wanted now.
    fn wants(&self, i: usize, loved: &Favourites) -> bool {
        let f = &self.files[i];
        (self.only.is_empty() || self.only.contains(&f.format)) && (self.stars == 0 || loved.most(f.print) >= self.stars) && self.filter.played.lets(&f.days, self.today) && self.filter.fits(f.whole) && self.filter.lets(f.sounds.as_ref())
    }

    /// Whether a tune of this song is wanted now, by its number. If none of them is, the song is there for another reason.
    fn wants_tune(&self, i: usize, tune: usize) -> bool {
        let Some(all) = self.files[i].sounds.as_ref().filter(|_| self.filter.asks()) else { return true };
        !self.filter.lets(Some(all)) || all.iter().any(|t| t.0 == tune && self.filter.likes(t.1))
    }

    /// The tune with which a song has to begin, if some of its tunes are left out.
    pub fn first_tune(&self, i: usize) -> Option<usize> {
        let f = &self.files[i];
        let all = f.sounds.as_ref().filter(|a| f.tune.is_none() && !a.iter().all(|t| self.wants_tune(i, t.0)))?;
        all.iter().map(|t| t.0).find(|t| self.wants_tune(i, *t))
    }

    /// Whether some of the songs are left out for what they are.
    pub fn filtered(&self) -> bool {
        self.stars > 0 || !self.only.is_empty() || self.filter.chooses()
    }

    /// Which of them were played, and what day it is.
    pub fn told(&mut self, history: &History) {
        self.today = wavelodia::day::today();
        for f in &mut self.files {
            f.days = f.print.map(|p| history.days(p)).unwrap_or_default();
        }
    }

    /// No more of that.
    pub fn show_all(&mut self) {
        self.only.clear();
        (self.stars, self.filter) = (0, Filter { open: self.filter.open, ..Filter::default() });
    }

    /// Whether something is looked for. Then it is shown wherever it is, in folders that are closed too.
    pub fn seeks(&self) -> bool {
        !self.find.trim().is_empty() || self.stars > 0 || self.filter.chooses()
    }

    /// Whether what is in this folder is shown.
    pub fn unfolded(&self, n: usize) -> bool {
        if self.seeks() { !self.folders[n].shut } else { self.folders[n].open }
    }

    /// Opens or closes it. One that is closed while something is looked for is open again when that is over, if it was before.
    pub fn turn(&mut self, n: usize, open: bool) {
        let seeks = self.seeks();
        let f = &mut self.folders[n];
        if seeks { f.shut = !open } else { f.open = open }
    }

    /// Whoever looks for something else wants to see it, wherever it is.
    pub fn sought(&mut self) {
        let now = self.seeks().then(|| self.find.trim().to_owned());
        if self.sought != now {
            self.sought = now;
            self.folders.iter_mut().for_each(|f| f.shut = false);
        }
    }

    /// Those from here on, one way or the other, that are wanted.
    pub fn from<'a>(&'a self, i: usize, by: isize, loved: &'a Favourites) -> impl Iterator<Item = usize> + 'a {
        std::iter::successors(Some(i), move |i| i.checked_add_signed(by)).take_while(|i| *i < self.files.len()).filter(move |i| self.wants(*i, loved))
    }

    /// How many of the songs before each place are shown, whether their folders are open or not.
    fn hits(&self, loved: &Favourites) -> Vec<usize> {
        let find = self.find.trim().to_lowercase();
        if find.is_empty() && !self.filtered() {
            return (0..=self.files.len()).collect();
        }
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
        hits
    }

    /// The songs that are shown, those in closed folders too.
    pub fn shown(&self, loved: &Favourites) -> Vec<usize> {
        self.hits(loved).windows(2).enumerate().filter(|(_, h)| h[1] > h[0]).map(|(i, _)| i).collect()
    }

    /// What the list shows, with the tunes of the song that plays under it, those that are wanted. `tunes` are their numbers.
    pub fn rows(&self, tunes: &[usize], loved: &Favourites) -> Vec<Line> {
        let mut hits = self.hits(loved);
        if let Some(i) = self.guest.filter(|i| self.is_guest(*i, loved)) {
            hits[i + 1..].iter_mut().for_each(|h| *h += 1);
        }
        let mut rows = Vec::new();
        self.fill(None, tunes, &hits, &mut rows);
        rows
    }

    fn fill(&self, inside: Option<usize>, tunes: &[usize], hits: &[usize], rows: &mut Vec<Line>) {
        let (mut next, end, own) = inside.map_or((0, self.folders.len(), &self.own), |n| (n + 1, self.folders[n].end, &self.folders[n].own));
        while let Some(f) = self.folders.get(next).filter(|_| next < end) {
            let count = hits[f.files.end] - hits[f.files.start];
            // One without songs is there too, or nobody could close it.
            if count > 0 || f.top && f.files.is_empty() {
                rows.push(Line { row: Row::Folder(next, count), inside });
                if self.unfolded(next) {
                    self.fill(Some(next), tunes, hits, rows);
                }
            }
            next = f.end;
        }
        for i in own.clone().filter(|i| hits[i + 1] > hits[*i]) {
            rows.push(Line { row: Row::Song(i), inside });
            if self.now == Some(i) && tunes.len() > 1 {
                rows.extend((0..tunes.len()).filter(|t| self.wants_tune(i, tunes[*t])).map(|t| Line { row: Row::Tune(t), inside }));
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
        (self.with_tune(i, &self.files[i].short()), self.files[i].format)
    }

    /// The same as it stands in the list. Under the name of the artist it need not say that again.
    pub fn line_of(&self, i: usize) -> String {
        match &self.files[i].whose {
            Some((_, what)) if self.arranged.under == Under::Artists => self.with_tune(i, what),
            _ => self.title(i).0,
        }
    }

    fn with_tune(&self, i: usize, name: &str) -> String {
        self.files[i].tune.map_or_else(|| name.to_owned(), |t| format!("{name}  #{}", t + 1))
    }

    #[cfg(test)]
    fn name(&self, i: usize) -> std::borrow::Cow<'_, str> {
        self.files[i].path.file_name().unwrap_or_default().to_string_lossy()
    }

    /// Those that may be the same song as this one.
    pub fn like(&self, i: usize) -> Vec<PathBuf> {
        self.files.iter().filter(|f| f.size == self.files[i].size).map(|f| f.path.clone()).collect()
    }
}

/// The folders of songs that are in order, and which songs are in none.
fn tree(ways: &[Way], open: bool) -> (Vec<Folder>, Range<usize>) {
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
    let mut before: &[Step] = &[];
    for (i, way) in ways.iter().enumerate() {
        let same = before.iter().zip(way.iter()).take_while(|(a, b)| a == b).count();
        for n in around.drain(same..) {
            close(&mut folders, n, i);
        }
        for (depth, Step { low, name, .. }) in way.iter().enumerate().skip(same) {
            let inside = around.last().copied();
            let low = inside.map_or_else(String::new, |n| folders[n].low.clone() + " / ") + low;
            around.push(folders.len());
            folders.push(Folder { name: name.clone(), low, inside, depth, open, shut: false, files: i..i, own: i..i, end: 0, root: 0, top: false });
        }
        before = way;
    }
    for n in around {
        close(&mut folders, n, ways.len());
    }
    let own = ways.iter().position(|w| w.is_empty()).unwrap_or(ways.len())..ways.len();
    (joined(folders), own)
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
    pub roots: Vec<Root>,
    progress: Arc<Progress>,
    pub since: Instant,
    _wanted: Arc<()>,
}

/// How far the reading is: songs that were found, how many files were looked into, and how many there are, which is not
/// known before all folders were read.
#[derive(Default)]
struct Progress {
    songs: AtomicUsize,
    done: AtomicUsize,
    of: AtomicUsize,
}

impl Reading {
    /// What is done, how many songs there are so far, and how much of it is done if that is known. How many files there are is
    /// no news to anybody: most of them may be something else.
    pub fn how_far(&self) -> (&'static str, String, Option<f32>) {
        let [songs, done, of] = [&self.progress.songs, &self.progress.done, &self.progress.of].map(|n| n.load(Relaxed));
        if of == 0 { (super::text::READING, String::new(), None) } else { (super::text::LOOKING, super::text::songs(songs), Some(done as f32 / of as f32)) }
    }
}

/// Notices when files come and go in the folders that are open. It looks itself now and then, for a drive somewhere on the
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
        let roots: Vec<(Root, Option<u64>)> = s.roots.iter().map(|r| (r.root.clone(), r.state)).collect();
        std::thread::spawn(move || {
            wavelodia::urgent::give_way();
            let mut pause = often;
            let mut other: Option<(Vec<Option<u64>>, Instant)> = None;
            let over = |r: Result<(), mpsc::TryRecvError>| matches!(r, Err(mpsc::TryRecvError::Disconnected));
            while matches!(stopped.recv_timeout(pause), Err(mpsc::RecvTimeoutError::Timeout)) {
                let begun = Instant::now();
                let now: Vec<Option<u64>> = roots.iter().map(|(r, _)| list(0, r, &|| over(stopped.try_recv())).map(|l| l.state)).collect();
                pause = (begun.elapsed() * REST).clamp(often, SELDOM.max(often));
                // A drive that is away for a while is no reason to empty the list.
                let new = now.iter().zip(&roots).any(|(now, (_, was))| now.is_some() && now != was);
                match other.take().filter(|_| new) {
                    Some((before, since)) if now == before || since.elapsed() > RESTLESS => {
                        let _ = tell.send(());
                        news();
                        return;
                    }
                    before if new => {
                        other = Some((now, before.map_or(begun, |o| o.1)));
                        pause = pause.min(often / 2);
                    }
                    _ => {}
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

/// Songs of these names in one folder, that nobody could read.
#[cfg(test)]
pub fn made_of(names: &[String]) -> Songs {
    tests::placed(&names.iter().map(|n| (n.as_str(), "ML", 1)).collect::<Vec<_>>(), Arranged::default())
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

    fn deep(path: &Path) -> Root {
        Root { path: path.into(), deep: true, ..Root::default() }
    }

    fn open(roots: &[Root], loved: &Favourites) -> Songs {
        let wanted = Arc::new(());
        Songs::read(roots, loved, &Known::new(), &Arc::downgrade(&wanted), &Progress::default(), Arranged::default(), |_| {}).unwrap()
    }

    fn all(root: &Path, deep: bool, loved: &Favourites) -> Songs {
        open(&[Root { path: root.into(), deep, ..Root::default() }], loved)
    }

    fn rows(s: &Songs, tunes: usize) -> Vec<Row> {
        s.rows(&(0..tunes).collect::<Vec<_>>(), &Favourites::default()).into_iter().map(|l| l.row).collect()
    }

    /// Songs in a folder called music, each with how large it is, which is also when it was written.
    pub fn placed(names: &[(&str, &'static str, u64)], arranged: Arranged) -> Songs {
        let root = Path::new("music");
        let found = names.iter().map(|(name, format, n)| {
            let path = root.join(name);
            let below = Path::new(name).parent().unwrap();
            (0, File { format, size: *n, whole: *n, print: None, sounds: None, days: Vec::new(), tune: None, time: Some(SystemTime::UNIX_EPOCH + Duration::from_secs(*n)), whose: artist_and_title(&path), low: path.file_name().unwrap().to_string_lossy().to_lowercase(), way: way(0, below).collect(), place: 0, path })
        }).collect();
        Songs::sorted(vec![Opened { root: deep(root), state: Some(1), ..Opened::default() }], found, true, arranged)
    }

    fn lines(s: &Songs) -> Vec<String> {
        s.rows(&[], &Favourites::default()).into_iter().map(|l| match l.row { Row::Folder(n, _) => format!("[{}]", s.folders[n].name), Row::Song(i) => s.line_of(i), Row::Tune(_) => unreachable!() }).collect()
    }

    /// Not as their files are called: there the type stands behind the name or before it, and a point comes after a space.
    #[test]
    fn songs_stand_in_the_order_that_one_reads() {
        let s = placed(&[
            ("Merge - desert dream tune 4.mod", "MOD", 1), ("Merge - desert dream.mod", "MOD", 2), ("mod.zebra", "MOD", 3), ("aon.apple", "AON", 4), ("track 10.xm", "XM", 5), ("track 2.xm", "XM", 6),
            ("Track_1.xm", "XM", 7), ("10 more/b.mod", "MOD", 8), ("2 more/a.mod", "MOD", 9), ("0007.mod", "MOD", 10), ("12.mod", "MOD", 11),
        ], Arranged::default());
        assert_eq!(lines(&s), ["[2 more]", "a", "[10 more]", "b", "0007", "12", "apple", "Merge - desert dream", "Merge - desert dream tune 4", "Track_1", "track 2", "track 10", "zebra"]);
    }

    #[test]
    fn they_can_be_sorted_in_other_ways_and_the_other_way_round() {
        let all = [("x/b.mod", "MOD", 5), ("x/a.xm", "XM", 9), ("y/c.it", "IT", 7), ("d.mod", "MOD", 6)];
        let of = |under, sort, turned| lines(&placed(&all, Arranged { under, sort, turned }));
        assert_eq!(of(Under::Folders, Sort::Name, true), ["[y]", "c", "[x]", "b", "a", "d"]);
        assert_eq!(of(Under::Folders, Sort::Newest, false), ["[x]", "a", "b", "[y]", "c", "d"]);
        assert_eq!(of(Under::Folders, Sort::Largest, true), ["[x]", "b", "a", "[y]", "c", "d"]);
        assert_eq!(of(Under::Nothing, Sort::Name, false), ["a", "b", "c", "d"]);
        assert_eq!(of(Under::Nothing, Sort::Newest, false), ["a", "c", "d", "b"]);
        assert_eq!(of(Under::Nothing, Sort::Largest, true), ["b", "d", "c", "a"]);
        assert_eq!(of(Under::Nothing, Sort::Format, false), ["c", "b", "d", "a"]);
        assert_eq!(of(Under::Nothing, Sort::Format, true), ["a", "b", "d", "c"]);
    }

    #[test]
    fn an_artist_has_a_folder_however_the_name_is_written() {
        let all = [("x/purple motion - b.xm", "XM", 1), ("y/Purple Motion - a.xm", "XM", 2), ("Purple Motion - c.s3m", "S3M", 3), ("purple_motion_-_d.s3m", "S3M", 4), ("mdat.erbe", "TFMX", 5), ("03 - 4-Mat - space.mod", "MOD", 6), ("Zodiak - 2 - x.it", "IT", 7)];
        let mut s = placed(&all, Arranged { under: Under::Artists, ..Arranged::default() });
        let none = format!("[{}]", crate::text::NO_ARTIST);
        assert_eq!(lines(&s), ["[4-Mat]", "space", "[Purple Motion]", "a", "b", "c", "d", "[Zodiak]", "x", &none, "erbe"]);
        // They are no folders that one could open or leave out.
        assert!((0..s.folders.len()).all(|n| s.path_of(n).is_none()));
        assert_eq!(s.within(&Path::new("music").join("x")), Some(vec![2]));
        s.stand_on(&Path::new("music").join("x"));
        assert_eq!(s.at, None);
        // Those without one come last, whichever way round it is.
        s.arrange(Arranged { turned: true, ..s.arranged });
        assert_eq!(lines(&s), ["[Zodiak]", "x", "[Purple Motion]", "d", "c", "b", "a", "[4-Mat]", "space", &none, "erbe"]);
    }

    #[test]
    fn what_plays_and_what_is_chosen_stay_when_the_order_changes() {
        let mut s = placed(&[("x/A - b.mod", "MOD", 1), ("x/A - c.mod", "MOD", 2), ("y/B - a.xm", "XM", 3)], Arranged::default());
        let c = Path::new("music").join("x").join("A - c.mod");
        assert!(s.play(&c, 0));
        (s.only, s.stars, s.today) = (vec!["MOD"], 2, 7);
        s.folders.iter_mut().for_each(|f| f.open = false);
        for (under, sort) in [(Under::Artists, Sort::Name), (Under::Nothing, Sort::Newest), (Under::Folders, Sort::Largest), (Under::Folders, Sort::Name)] {
            s.arrange(Arranged { under, sort, turned: false });
            let now = s.now.unwrap();
            assert_eq!((&s.files[now].path, &s.only[..], s.stars, s.today, s.files.len()), (&c, &["MOD"][..], 2, 7, 3));
            // It can be seen where it is now.
            assert!(s.folders.iter().filter(|f| f.files.contains(&now)).all(|f| f.open));
        }
    }

    /// Whatever is written in an open folder makes the list be read again. If that is no song, nothing may move.
    #[test]
    fn the_same_songs_read_again_change_nothing() {
        let all = [("x/a.mod", "MOD", 1), ("b.mod", "MOD", 2)];
        let mut s = placed(&all, Arranged::default());
        s.set(Some(0));
        let mut new = placed(&all, Arranged::default());
        new.roots[0].state = Some(2);
        assert!(s.renew(&new));
        // Or it would be read again and again.
        assert_eq!((s.roots[0].state, s.now), (Some(2), Some(0)));
        assert!(!s.renew(&placed(&all[..1], Arranged::default())));
        assert!(!s.renew(&placed(&[all[0], ("b.mod", "MOD", 3)], Arranged::default())));
        assert!(!s.renew(&placed(&all, Arranged { sort: Sort::Newest, ..Arranged::default() })));
        new.roots[0].state = None;
        assert!(!s.renew(&new));
    }

    /// Whoever starts the program with many songs sees how far it is.
    #[test]
    fn reading_tells_how_far_it_is() {
        let progress = Progress::default();
        let wanted = Arc::new(());
        let songs = Songs::read(&[deep(Path::new("testdata"))], &Favourites::default(), &Known::new(), &Arc::downgrade(&wanted), &progress, Arranged::default(), |_| {}).unwrap();
        let reading = Reading { songs: mpsc::channel().1, roots: Vec::new(), progress: Arc::new(progress), since: Instant::now(), _wanted: wanted };
        let (words, count, part) = reading.how_far();
        assert_eq!((words, count, part), ("Looking for songs…", format!("{} songs", songs.files.len()), Some(1.0)));
        assert!(!songs.files.is_empty());
        // Before the folders were gone through nobody knows how much there is.
        reading.progress.of.store(0, Relaxed);
        assert_eq!((reading.how_far().1, reading.how_far().2), (String::new(), None));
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
        assert!(s.play(&root.join("beta").join("One.aon"), 0));
        assert_eq!(rows(&s, 2), [Folder(0, 2), Folder(2, 4), Folder(3, 1), Song(3), Tune(0), Tune(1), Song(4), Song(5), Folder(4, 2), Song(8)]);
        assert!(!s.play(&root.join("gone.ahx"), 0));
        for (find, found) in [("ALPHA", &[Folder(0, 2), Folder(1, 1), Song(0), Song(1)][..]), ("two", &[Folder(2, 1), Song(4)]), ("deep", &[Folder(0, 1), Folder(1, 1), Song(0), Folder(2, 1), Folder(3, 1), Song(2)]), ("nowhere", &[])] {
            s.find = find.into();
            s.sought();
            assert_eq!(rows(&s, 1), found, "{find}");
        }
        // What was found can be folded up, until something else is looked for. Then the folders
        // are as they were before.
        s.find = "two".into();
        s.sought();
        s.turn(2, false);
        s.sought();
        assert_eq!(rows(&s, 1), [Folder(2, 1)]);
        s.turn(2, true);
        assert_eq!(rows(&s, 1), [Folder(2, 1), Song(4)]);
        s.turn(2, false);
        (s.find, s.stars) = (String::new(), 1);
        s.sought();
        assert!(s.unfolded(2));
        s.stars = 0;
        s.sought();
        assert_eq!([0, 2, 4].map(|n| s.unfolded(n)), [false, true, false]);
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
        assert_eq!(s.rows(&[0], &loved).iter().map(|l| l.row).collect::<Vec<_>>(), [Folder(2, 3), Folder(4, 1)]);
        assert_eq!((next(&s, 0, 1), next(&s, 8, -1)), (vec![2, 4, 5, 7], vec![7, 5, 4, 2]));
        // The three with the same thing in them are the same song, whatever they are called.
        (s.only, s.stars) = (Vec::new(), 2);
        assert_eq!(s.rows(&[0], &loved).iter().map(|l| l.row).collect::<Vec<_>>(), [Folder(2, 3), Folder(3, 1), Song(2), Song(4), Song(5)]);
        assert_eq!(s.like(4).len(), 3);
        s.only = vec!["AHX"];
        assert_eq!((s.rows(&[0], &loved), next(&s, 0, 1)), (vec![], vec![]));
        // The one that plays can be asked for though it is left out. Neither is it played again for that, nor kept in a list.
        s.set(Some(3));
        s.folders.iter_mut().for_each(|f| f.open = false);
        let seen = |s: &Songs| s.rows(&[0], &loved).iter().map(|l| l.row).collect::<Vec<_>>();
        assert_eq!((seen(&s), s.is_guest(3, &loved)), (vec![], false));
        // The keys were somewhere else.
        s.at = Some(Song(8));
        s.show_now();
        let rows = s.rows(&[0], &loved);
        assert_eq!((s.go(-1, &rows), s.at), (Some(0), Some(Folder(2, 1))));
        assert_eq!((seen(&s), s.is_guest(3, &loved), next(&s, 0, 1), s.shown(&loved)), (vec![Folder(2, 1), Song(3)], true, vec![], vec![]));
        let mut fresh = all(&root, true, &loved);
        fresh.follow(&s);
        assert_eq!(seen(&fresh), [Folder(2, 1), Song(3)]);
        s.show_all();
        assert!(!s.is_guest(3, &loved) && s.rows(&[0], &loved).iter().filter(|l| l.row == Song(3)).count() == 1);
        s.find = "zed".into();
        assert_eq!((seen(&s), s.is_guest(3, &loved)), (vec![Folder(2, 1), Song(3), Song(8)], true));
        s.set(Some(8));
        assert_eq!(seen(&s), [Song(8)]);
        s.find.clear();
        s.stars = 2;
        // What is not here cannot be asked for.
        let mut other = all(&root.join("beta"), true, &loved);
        s.only = vec!["AHX", "AON"];
        other.follow(&s);
        assert_eq!((other.only, other.stars), (vec!["AHX", "AON"], 2));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn what_is_chosen_stays_in_another_folder() {
        let file = |name: &str, format, sounds| File { path: name.into(), format, size: 1, whole: 1, print: None, sounds, days: Vec::new(), tune: None, time: None, whose: None, low: name.into(), way: Arc::default(), place: 0 };
        let what = |kind, top| Some(Tunes::from([(0, What { kind: Some(kind), top, ..What::default() })]));
        let mut old = Songs { files: vec![file("a.mod", "MOD", None)], formats: vec![("MOD", 1), ("ML", 1)], only: vec!["ML"], stars: 3, ..Songs::default() };
        old.filter = Filter { open: true, kinds: [false, false, true], tops: [8, TOPS.len() - 1], ..Filter::default() };
        let sounds = [what(Kind::Both, 7600.0), what(Kind::Both, 7400.0), what(Kind::Samples, 9000.0), None, what(Kind::Synths, 0.0)];
        let mut new = Songs { files: sounds.iter().map(|s| file("b.mod", "MOD", s.clone())).collect(), formats: vec![("MOD", 5)], ..Songs::default() };
        new.choose_like(&old);
        // What is asked for and not here is seen, or nobody would know why the list is empty.
        assert!(new.stars == 3 && new.filtered() && new.filter == old.filter && new.formats == [("MOD", 5), ("ML", 0)]);
        let shown = |s: &Songs| (0..5).filter(|i| s.wants(*i, &Favourites::default())).collect::<Vec<_>>();
        assert!(shown(&new).is_empty());
        (new.stars, new.only) = (0, vec![]);
        assert_eq!(shown(&new), [0]);
        new.filter.kinds = [false; 3];
        assert_eq!(shown(&new), [0, 2]);
        // What was played, and what never was.
        (new.filter.kinds, new.filter.tops, new.today) = ([false; 3], Filter::default().tops, 100);
        (new.files[1].days, new.files[2].days) = (vec![3, 94], vec![100]);
        let played = [Played::Within(0), Played::Within(6), Played::Within(5), Played::Never].map(|p| {
            new.filter.played = p;
            assert!(new.filtered() && new.seeks());
            shown(&new)
        });
        assert_eq!(played, [vec![2], vec![1, 2], vec![2], vec![0, 3, 4]]);
        new.show_all();
        assert!(shown(&new).len() == 5 && new.filter.open && !new.filtered());
        // Small ones and very large ones, and those that are no chiptunes.
        for (f, (whole, chip)) in new.files.iter_mut().zip([(20_479, Some(Chip::Much)), (20_480, Some(Chip::Some)), (3 << 20, Some(Chip::None)), (2 << 20, None), (99 << 10, Some(Chip::Much))]) {
            f.whole = whole;
            f.sounds = Some(Tunes::from([(0, What { kind: Some(Kind::Samples), chip, rebuilt: Some(whole % 2 == 1), ..What::default() })]));
        }
        new.filter.sizes = [true, false, false, false, true];
        assert_eq!((shown(&new), new.filter.asks(), new.filtered()), (vec![0, 2, 3], false, true));
        new.filter.chips = [true, false, false];
        assert_eq!((shown(&new), new.filter.asks()), (vec![2, 3], true));
        (new.filter.sizes, new.filter.chips) = ([false; 5], [false, true, true]);
        assert_eq!(shown(&new), [0, 1, 4]);
        new.filter.rebuilt = true;
        assert_eq!(shown(&new), [0]);
        new.show_all();
        // By the voices that are heard. A recording has none.
        for (f, voices) in new.files.iter_mut().zip([4, 5, 0, 33, 32]) {
            f.sounds = Some(Tunes::from([(0, What { voices, ..What::default() })]));
        }
        let by = |on: [bool; 5], new: &mut Songs| {
            new.filter.voices = on;
            (shown(new), new.filter.asks() && new.filtered())
        };
        assert_eq!(by([true, false, false, false, false], &mut new), (vec![0], true));
        assert_eq!(by([false, true, false, true, true], &mut new), (vec![1, 3, 4], true));
        new.show_all();
        new.files.iter_mut().zip(sounds).for_each(|(f, s)| f.sounds = s);
        // Songs without samples have no such end, however low one goes, and all songs are let through if none is asked for.
        new.filter.kinds = [true, false, false];
        assert_eq!(shown(&new), [4]);
        // One of the tunes is enough, and the others are not shown. It has to be right in every way.
        let tune = |n, kind, chip| (n, What { kind: Some(kind), chip: Some(chip), ..What::default() });
        new.files[1].sounds = Some(Tunes::from([tune(0, Kind::Samples, Chip::None), tune(3, Kind::Synths, Chip::Some), tune(4, Kind::Synths, Chip::Much)]));
        (new.folders, new.own, new.now) = (Vec::new(), 0..5, Some(1));
        let tunes = |s: &Songs| s.rows(&[0, 3, 4], &Favourites::default()).into_iter().filter_map(|l| if let Row::Tune(t) = l.row { Some(t) } else { None }).collect::<Vec<_>>();
        assert_eq!((shown(&new), tunes(&new), new.first_tune(1), new.first_tune(4)), (vec![1, 4], vec![1, 2], Some(3), None));
        new.filter.chips = [false, false, true];
        assert_eq!((shown(&new), tunes(&new), new.first_tune(1)), (vec![1], vec![2], Some(4)));
        new.filter.kinds = [false, true, false];
        assert!(shown(&new).is_empty());
        // Whoever has named a tune gets that one.
        (new.files[1].tune, new.filter.kinds) = (Some(3), [false; 3]);
        assert_eq!(new.first_tune(1), None);
        new.show_all();
        assert_eq!((tunes(&new), new.first_tune(1)), (vec![0, 1, 2], None));
    }

    #[test]
    fn keys_go_from_line_to_line() {
        let (root, loved) = (folder(), Favourites::default());
        let mut s = all(&root, true, &loved);
        let last = s.rows(&[], &loved).len() - 1;
        // Nothing plays yet, so it begins at the top, and stops at both ends.
        assert_eq!(s.go(1, &s.rows(&[], &loved)), Some(0));
        assert_eq!(s.go(-1, &s.rows(&[], &loved)), Some(0));
        assert_eq!(s.go(isize::MAX, &s.rows(&[], &loved)), Some(last));
        assert_eq!(s.go(isize::MIN, &s.rows(&[], &loved)), Some(0));
        // From the song that plays, through its tunes.
        let one = s.files.iter().position(|f| f.path.ends_with("beta/One.aon")).unwrap();
        (s.at, s.now) = (None, Some(one));
        let rows = s.rows(&[0, 1, 2], &loved);
        let line = rows.iter().position(|l| l.row == Row::Song(one)).unwrap();
        assert_eq!(s.go(2, &rows), Some(line + 2));
        assert_eq!(s.at, Some(Row::Tune(1)));
        // Without tunes it is at their song, and when that folder closes, at the folder.
        let rows = s.rows(&[], &loved);
        assert_eq!(rows[s.line(Row::Tune(1), &rows).unwrap()].row, Row::Song(one));
        let beta = s.folders.iter().position(|f| f.name == "beta").unwrap();
        s.folders[beta].open = false;
        let rows = s.rows(&[], &loved);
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
        assert_eq!(s.go(1, &s.rows(&[], &loved)), None);
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn folders_stay_while_their_songs_go_by() {
        let root = folder();
        let s = all(&root, true, &Favourites::default());
        let rows = s.rows(&[0], &Favourites::default());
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
            let rows = s.rows(&[0], &Favourites::default());
            let made = start.elapsed();
            let held = s.held(&rows, rows.len() as f32 * 0.7, 6).len();
            println!("{} lines, {made:.2?}; {held} folders held, {:.2?}", rows.len(), start.elapsed() - made);
        }
    }

    #[test]
    fn stops_looking_when_nobody_waits() {
        let root = folder();
        assert!(Songs::read(&[deep(&root)], &Favourites::default(), &Known::new(), &Weak::new(), &Progress::default(), Arranged::default(), |_| {}).is_none());
        let reading = Songs::default().look(vec![deep(&root)], Favourites::default(), || {});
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
        let reading = s.look(s.open(), Favourites::default(), || {});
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
        assert!(s.play(&root.join("beta").join("two.ml"), 0));
        s.folders[2].open = false;
        std::fs::write(root.join("beta/new.ml"), b"MLEDMODL\0\0").unwrap();
        assert!(told(&w) && !w.changed());
        let mut s = again(&s).unwrap();
        assert!(s.play(&root.join("beta").join("two.ml"), 0));
        assert_eq!((s.files.len(), s.name(s.now.unwrap()).into_owned(), s.beside(1).map(|i| s.name(i).into_owned())), (10, "two.ml".into(), Some("wrong.ahx".into())));
        // What plays is taken away, and what came after it is next.
        let w = watch(&s);
        std::fs::remove_file(root.join("beta/two.ml")).unwrap();
        std::fs::remove_file(root.join("beta/wrong.ahx")).unwrap();
        assert!(told(&w));
        let mut s = again(&s).unwrap();
        assert!(!s.play(&root.join("beta").join("two.ml"), 0));
        assert_eq!([1, -1].map(|by| s.beside(by).map(|i| s.name(i).into_owned())), [Some("mdat.level 1".into()), Some("One.aon".into())]);
        // The place is kept when more happens.
        std::fs::write(root.join("Alpha/more.ml"), b"MLEDMODL\0\0").unwrap();
        let mut s = again(&s).unwrap();
        assert_eq!((s.now, s.beside(1).map(|i| s.name(i).into_owned())), (None, Some("mdat.level 1".into())));
        assert!(s.play(&root.join("Zed.ahx"), 0) && s.beside(1) == Some(s.files.len()));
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
    fn a_folder_can_be_left_out_and_come_back() {
        let root = folder();
        let loved = Favourites::default();
        for several in [false, true] {
            let mut s = open(&if several { vec![deep(&root), Root { path: "testdata".into(), ..Root::default() }] } else { vec![deep(&root)] }, &loved);
            let named = |s: &Songs, name: &str| s.folders.iter().position(|f| f.name == name).unwrap();
            // The way to each of them is known, also to one that is shown together with another.
            assert_eq!(s.path_of(named(&s, "beta")), Some(root.join("beta")));
            assert_eq!(s.path_of(named(&s, "deep")), Some(root.join("beta").join("deep")));
            assert_eq!(s.path_of(named(&s, "deep / er")), Some(root.join("Alpha").join("deep").join("er")));
            assert!(!several || s.path_of(0).is_none());
            assert!(s.play(&root.join("Zed.ahx"), 0));
            let (all, beta) = (s.files.len(), s.folders[named(&s, "beta")].files.len());
            // There may be so many songs that all folders are closed at first.
            for (name, open) in [("games", false), ("Alpha", true)] {
                let n = named(&s, name);
                s.turn(n, open);
            }
            s = s.leave_out(&root.join("beta").join("deep")).leave_out(&root.join("beta"));
            assert!(!s.unfolded(named(&s, "games")) && s.unfolded(named(&s, "Alpha")), "the others stay as they were");
            assert_eq!((s.files.len(), &s.roots[0].root.out[..], s.now.map(|i| s.name(i).into_owned())), (all - beta, &[root.join("beta")][..], Some("Zed.ahx".into())));
            // It stays away when all is read again, and nothing that happens in it is told.
            let left = s.open();
            assert_eq!(open(&left, &loved).files.len(), all - beta);
            // A folder that begins with the same letters is another one.
            assert!(left[0].holds(&root.join("beta2")) && !left[0].holds(&root.join("beta").join("two.ml")));
            // Opened once more it is there again, and its neighbours are not there twice.
            let back = with(&left, &[deep(&root.join("beta"))]);
            assert_eq!((back.len(), back[0].out.len(), open(&back, &loved).files.len()), (left.len(), 0, all));
        }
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
        assert_eq!((new.files.len(), new.roots[0].state), (s.files.len(), s.roots[0].state));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn several_folders_lie_beside_each_other() {
        use Row::{Folder, Song};
        let (root, loved) = (folder(), Favourites::default());
        let [games, beta] = ["games", "beta"].map(|n| deep(&root.join(n)));
        let mut s = open(&[games.clone(), beta.clone()], &loved);
        // In the order in which they were opened, each a folder by itself.
        let names: Vec<_> = s.folders.iter().map(|f| (&*f.name, f.inside, f.depth, f.files.clone(), f.own.clone(), f.end, f.top)).collect();
        assert_eq!(names, [("games", None, 0, 0..2, 0..2, 1, true), ("beta", None, 0, 2..6, 3..6, 3, true), ("deep", Some(1), 1, 2..3, 2..3, 3, false)]);
        assert_eq!(rows(&s, 1), [Folder(0, 2), Song(0), Song(1), Folder(1, 4), Folder(2, 1), Song(2), Song(3), Song(4), Song(5)]);
        assert_eq!((s.within(&root.join("beta/deep")), s.within(&beta.path), s.within(&root.join("Alpha"))), (Some(vec![2]), Some(vec![2, 3, 4, 5]), None));
        // One more comes in, and what plays and what is closed stay as they were.
        assert!(s.play(&root.join("beta").join("two.ml"), 0));
        (s.folders[0].open, s.at) = (false, Some(Song(4)));
        let mut more = open(&with(&s.open(), &[deep(&root.join("Alpha"))]), &loved);
        more.follow(&s);
        assert_eq!((more.now, more.at, more.folders[0].open, more.roots.len(), more.files.len()), (Some(4), Some(Song(4)), false, 3, 8));
        // The first goes. The files are still there.
        let less = more.without(0);
        assert_eq!((less.now, less.at, less.files.len(), &*less.folders[0].name, less.roots[0].files.clone()), (Some(2), Some(Song(2)), 6, "beta", 0..4));
        assert!(root.join("games/space.mod").is_file());
        // Then the one that plays, and what came after it is next. The last one has the list for itself.
        let last = less.without(0);
        assert_eq!((last.now, last.beside(1), last.folders.iter().map(|f| (&*f.name, f.top)).collect::<Vec<_>>()), (None, Some(0), vec![("deep / er", false)]));
        assert!(last.without(0).files.is_empty());
        // One without songs is seen, and so is one that is away for a while, with the songs it had.
        let nothing = open(&[games.clone(), deep(&root.join("empty"))], &loved);
        assert_eq!(rows(&nothing, 1), [Folder(0, 2), Song(0), Song(1), Folder(1, 0)]);
        std::fs::rename(&games.path, root.join("away")).unwrap();
        let mut gone = open(&[games, beta], &loved);
        assert_eq!((gone.files.len(), gone.roots[0].gone()), (4, true));
        gone.follow(&s);
        assert_eq!((gone.files.len(), gone.now, gone.folders[0].open), (6, Some(4), false));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn one_can_go_a_folder_up() {
        let (root, loved) = (folder(), Favourites::default());
        let from = root.join("beta").join("deep");
        let s = open(&[deep(&from)], &loved);
        assert_eq!(s.above(), Some(&*root.join("beta")));
        let mut up = open(&[deep(s.above().unwrap())], &loved);
        up.stand_on(&from);
        let Some(Row::Folder(n, _)) = up.at else { panic!("{:?}", up.at) };
        assert_eq!((&*up.folders[n].name, up.folders[n].open), ("deep", true));
        // Not to a whole drive, and not from several at once.
        let top = root.ancestors().filter(|a| a.parent().is_some()).last().unwrap();
        let of = |roots: &[&Path]| Songs { roots: roots.iter().map(|r| Opened { root: deep(r), ..Opened::default() }).collect(), ..Songs::default() }.above().map(Path::to_path_buf);
        assert_eq!((of(&[top]), of(&[&top.join("music")]), of(&[&root, &from])), (None, Some(top.into()), None));
    }

    #[test]
    fn a_folder_is_not_there_twice() {
        let base = std::env::temp_dir();
        let at = |p: &str, deep| Root { path: base.join(p), deep, ..Root::default() };
        let [a, ab, abc, list] = [at("a", true), at("a/b", true), at("a/b/c", false), at("a/x.m3u8", true)];
        assert_eq!(with(&[], &[ab.clone(), at("d", true)]), [ab.clone(), at("d", true)]);
        // It lies in one that is open.
        assert_eq!(with(std::slice::from_ref(&a), &[ab.clone(), abc.clone(), a.clone(), at("a", false)]), [a.clone()]);
        // It has some that are open in it. A list is something else, though it lies there too.
        assert_eq!(with(&[ab.clone(), list.clone(), abc], std::slice::from_ref(&a)), [list.clone(), a.clone()]);
        assert_eq!(with(std::slice::from_ref(&a), &[list.clone(), list.clone()]), [a.clone(), list]);
        // Now with what lies below, in the same place.
        assert_eq!(with(&[at("a", false), at("d", true)], std::slice::from_ref(&a)), [a.clone(), at("d", true)]);
        assert_eq!(with(&[a.clone()], &[at("ab", true)]).len(), 2);
        assert_eq!(with(&[a], &[at("A", true)]).len(), if cfg!(windows) { 1 } else { 2 });
    }

    #[test]
    fn a_list_has_its_songs_and_no_others() {
        use Row::{Folder, Song};
        use crate::playlist::{Entry, Named, write};
        let (root, loved) = (folder(), Favourites::default());
        let named = |p: &str, tune| Named { song: Entry { path: root.join(p), tune }, title: p.into() };
        let path = root.join("best.m3u8");
        // Its own order, and the same song with two of its tunes.
        write(&path, &[named("Zed.ahx", None), named("beta/two.ml", Some(1)), named("gone.mod", None), named("beta/readme.txt", None), named("beta/two.ml", None)], &[]).unwrap();
        let list = deep(&path);
        let mut s = open(std::slice::from_ref(&list), &loved);
        assert_eq!((0..3).map(|i| s.title(i).0).collect::<Vec<_>>(), ["Zed", "two  #2", "two"]);
        assert_eq!((rows(&s, 1), s.roots[0].missing, s.roots[0].root.name()), (vec![Song(0), Song(1), Song(2)], 1, "best".into()));
        // It goes on from the one that plays, though the same song comes before it.
        s.set(Some(2));
        assert!(s.play(&root.join("beta").join("two.ml"), 0) && s.now == Some(2));
        let mut both = open(&[deep(&root.join("beta")), list.clone()], &loved);
        both.follow(&s);
        assert_eq!((both.now, both.without(0).now), (Some(6), Some(2)));
        // By its place, or by its name.
        let called = |what: &str| s.called(what, &loved);
        assert_eq!(["2", "TWO", "two.ml", "ze", "o", "0", "4", "three"].map(called), [Some(1), Some(2), Some(1), Some(0), Some(1), None, None, None]);
        // Made from folders, it has them too.
        write(&path, &[named("beta/deep/noname", None), named("beta/two.ml", None), named("games/space.mod", None), named("Zed.ahx", None)], &["beta", "games"].map(|n| root.join(n))).unwrap();
        let s = open(std::slice::from_ref(&list), &loved);
        assert_eq!(rows(&s, 1), [Folder(0, 2), Folder(1, 1), Song(0), Song(1), Folder(2, 1), Song(2), Song(3)]);
        let names = |s: &Songs| s.folders.iter().map(|f| f.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(&s), ["beta", "deep", "games"]);
        // They come as they lay beside each other when it was saved.
        write(&path, &[named("games/space.mod", None), named("beta/deep/noname", None)], &["games", "beta"].map(|n| root.join(n))).unwrap();
        assert_eq!(names(&open(&[list], &loved)), ["games", "beta / deep"]);
        write(&path, &[named("beta/two.ml", None), named("Zed.ahx", None)], &[]).unwrap();
        let s = open(&[deep(&path)], &loved);
        // Both the list and what it names are watched.
        let quick = Duration::from_millis(20);
        let told = |w: &Watch| (0..500).any(|_| { std::thread::sleep(quick / 2); w.changed() });
        let w = Watch::every(quick, &s, || {});
        std::fs::remove_file(root.join("Zed.ahx")).unwrap();
        assert!(told(&w));
        let s = again(&s).unwrap();
        let w = Watch::every(quick, &s, || {});
        write(&path, &[], &[]).unwrap();
        assert!(told(&w) && s.files.len() == 1);
        std::fs::remove_dir_all(root).unwrap();
    }
}
