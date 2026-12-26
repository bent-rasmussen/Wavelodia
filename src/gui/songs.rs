//! The songs to choose from: those in a folder, and maybe in all folders below it.
use wavelodia::{HEAD, Song, typed};
use std::io::Read;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Weak, mpsc};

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
#[cfg(windows)]
fn elsewhere(e: &std::fs::DirEntry) -> bool {
    use std::os::windows::fs::MetadataExt;
    const OFFLINE: u32 = 0x1000 | 0x4_0000 | 0x40_0000;
    e.metadata().is_ok_and(|m| m.file_attributes() & OFFLINE != 0)
}

#[cfg(not(windows))]
fn elsewhere(_: &std::fs::DirEntry) -> bool {
    false
}

#[derive(Clone)]
pub struct File {
    pub path: PathBuf,
    pub format: &'static str,
}

/// With its folder, and its name for sorting.
type Found = (Arc<str>, String, File);

/// Which of these are songs. Waiting for the disk takes the time, so many are asked for at once.
fn check(files: &[(Arc<str>, std::fs::DirEntry)], wanted: &Weak<()>) -> Vec<Found> {
    let next = AtomicUsize::new(0);
    let look = || {
        let mut found = Vec::new();
        while let Some((folder, e)) = files.get(next.fetch_add(1, Ordering::Relaxed)).filter(|_| wanted.strong_count() > 0) {
            if let Some(format) = format(e) {
                found.push((folder.clone(), e.file_name().to_string_lossy().to_lowercase(), File { path: e.path(), format }));
            }
        }
        found
    };
    std::thread::scope(|s| {
        let threads: Vec<_> = (0..files.len().div_ceil(50).min(16)).map(|_| s.spawn(look)).collect();
        threads.into_iter().flat_map(|t| t.join().unwrap_or_default()).collect()
    })
}

/// The songs that lie in the same folder.
pub struct Group {
    /// Seen from the folder that was opened; empty for that one itself.
    pub name: String,
    pub files: Range<usize>,
    pub open: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Row {
    Folder(usize),
    Song(usize),
    /// One of the tunes of the song that plays.
    Tune(usize),
}

#[derive(Default)]
pub struct Songs {
    pub root: PathBuf,
    pub files: Vec<File>,
    pub groups: Vec<Group>,
    /// The one that plays.
    pub now: Option<usize>,
    /// Only songs and folders with this in their name are shown.
    pub find: String,
    /// False while there may be more, with names that do not say what they are.
    pub all: bool,
    /// Whether those in the folders below are here too.
    pub deep: bool,
}

impl Songs {
    /// The songs in a folder, and with `deep` in all below it too. Gives up when nobody waits for it any more.
    pub fn read(root: &Path, deep: bool, wanted: &Weak<()>, early: impl FnOnce(Self)) -> Self {
        let mut files: Vec<(Arc<str>, std::fs::DirEntry)> = Vec::new();
        let mut folders = vec![root.to_path_buf()];
        let given_up = || wanted.strong_count() == 0;
        while let Some(folder) = folders.pop().filter(|_| !given_up()) {
            let name: Arc<str> = folder.strip_prefix(root).unwrap_or(&folder).iter().map(|p| p.to_string_lossy()).collect::<Vec<_>>().join(" / ").into();
            for e in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
                // Links are not followed, so this comes to an end.
                match e.file_type() {
                    Ok(t) if t.is_dir() => folders.extend(deep.then(|| e.path())),
                    Ok(t) if t.is_file() => files.push((name.clone(), e)),
                    _ => {}
                }
            }
        }
        // Those with the right names come first, so that one can listen while the rest is looked at.
        let (likely, rest): (Vec<_>, Vec<_>) = files.into_iter().partition(|(_, e)| typed(&e.file_name().to_string_lossy()).is_some());
        let mut found = check(&likely, wanted);
        if !rest.is_empty() {
            early(Self { deep, ..Self::sorted(root, found.clone(), false) });
            found.extend(check(&rest, wanted));
        }
        Self { deep, ..Self::sorted(root, found, true) }
    }

    fn sorted(root: &Path, mut found: Vec<Found>, all: bool) -> Self {
        found.sort_by_cached_key(|(folder, name, _)| (folder.to_lowercase(), folder.clone(), name.clone()));
        let mut groups: Vec<Group> = Vec::new();
        for (i, (name, ..)) in found.iter().enumerate() {
            match groups.last_mut() {
                Some(g) if *g.name == **name => g.files.end = i + 1,
                _ => groups.push(Group { name: name.to_string(), files: i..i + 1, open: found.len() <= MANY }),
            }
        }
        Self { root: root.into(), files: found.into_iter().map(|f| f.2).collect(), groups, now: None, find: String::new(), all, deep: false }
    }

    /// Goes on looking the way the list before did.
    pub fn follow(&mut self, before: &Self) {
        self.find.clone_from(&before.find);
        for g in &mut self.groups {
            if let Some(b) = before.groups.iter().find(|b| b.name == g.name) {
                g.open = b.open;
            }
        }
    }

    /// Reads on its own thread, for a folder can hold very much. Dropping what comes back stops it.
    pub fn look(root: PathBuf, deep: bool, news: impl Fn() + Send + 'static) -> Reading {
        let (send, songs) = mpsc::channel();
        let wanted = Arc::new(());
        let weak = Arc::downgrade(&wanted);
        std::thread::spawn(move || {
            let songs = Self::read(&root, deep, &weak, |songs| {
                let _ = send.send(songs);
                news();
            });
            let _ = send.send(songs);
            news();
        });
        Reading { songs, _wanted: wanted }
    }

    /// Marks the song that plays and opens the folder it is in. False if it is not among them.
    pub fn play(&mut self, path: &Path) -> bool {
        self.now = self.files.iter().position(|f| f.path == path);
        if let Some(i) = self.now {
            self.groups.iter_mut().filter(|g| g.files.contains(&i)).for_each(|g| g.open = true);
        }
        self.now.is_some()
    }

    /// What the list shows, with the tunes of the song that plays under it.
    pub fn rows(&self, tunes: usize) -> Vec<Row> {
        let find = self.find.trim().to_lowercase();
        let mut rows = Vec::new();
        for (n, g) in self.groups.iter().enumerate() {
            let whole = g.name.to_lowercase().contains(&find);
            let hit = |i: &usize| whole || self.name(*i).to_lowercase().contains(&find);
            if !g.files.clone().any(|i| hit(&i)) {
                continue;
            }
            if !g.name.is_empty() {
                rows.push(Row::Folder(n));
            }
            // What was looked for is shown, wherever it is. Songs without a folder of their own cannot be closed away.
            if !g.open && find.is_empty() && !g.name.is_empty() {
                continue;
            }
            for i in g.files.clone().filter(hit) {
                rows.push(Row::Song(i));
                if self.now == Some(i) && tunes > 1 {
                    rows.extend((0..tunes).map(Row::Tune));
                }
            }
        }
        rows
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
}

pub struct Reading {
    pub songs: mpsc::Receiver<Songs>,
    _wanted: Arc<()>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder() -> PathBuf {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let root = std::env::temp_dir().join(format!("wavelodia-songs-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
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
        let root = folder();
        let wanted = Arc::new(());
        let mut s = Songs::read(&root, true, &Arc::downgrade(&wanted), |_| {});
        assert_eq!(s.groups.iter().map(|g| (g.name.as_str(), g.files.clone())).collect::<Vec<_>>(), [("", 0..1), ("Alpha", 1..2), ("Alpha / deep / er", 2..3), ("beta", 3..6), ("beta / deep", 6..7), ("games", 7..9)]);
        assert_eq!((0..9).map(|i| s.name(i).into_owned()).collect::<Vec<_>>(), ["Zed.ahx", "aon.first", "x.thx", "One.aon", "two.ml", "wrong.ahx", "noname", "mdat.level 1", "space.mod"]);
        assert_eq!((0..9).map(|i| s.title(i)).collect::<Vec<_>>(), [("Zed", "AHX"), ("first", "AON"), ("x", "AHX"), ("One", "AON"), ("two", "ML"), ("wrong.ahx", "ML"), ("noname", "ML"), ("level 1", "TFMX"), ("space", "MOD")].map(|(n, f)| (n.to_owned(), f)));
        s.groups.iter_mut().for_each(|g| g.open = false);
        assert_eq!(s.rows(1), [Row::Song(0), Row::Folder(1), Row::Folder(2), Row::Folder(3), Row::Folder(4), Row::Folder(5)]);
        // The folder of the song that plays opens by itself.
        assert!(s.play(&root.join("beta").join("One.aon")));
        assert_eq!(s.rows(2)[3..], [Row::Folder(3), Row::Song(3), Row::Tune(0), Row::Tune(1), Row::Song(4), Row::Song(5), Row::Folder(4), Row::Folder(5)]);
        assert!(!s.play(&root.join("gone.ahx")));
        s.find = "ALPHA".into();
        assert_eq!(s.rows(1), [Row::Folder(1), Row::Song(1), Row::Folder(2), Row::Song(2)]);
        s.find = "two".into();
        assert_eq!(s.rows(1), [Row::Folder(3), Row::Song(4)]);
        // One file opened by itself brings only its neighbours.
        assert_eq!(Songs::read(&root.join("beta"), false, &Arc::downgrade(&wanted), |_| {}).files.len(), 3);
        assert_eq!(Songs::read(&root, false, &Arc::downgrade(&wanted), |_| {}).files.len(), 1);
        std::fs::remove_dir_all(root).unwrap();
    }

    /// How long a big folder takes: WAVELODIA_FOLDER=… cargo test --release -- --ignored --nocapture big
    #[test]
    #[ignore]
    fn a_big_folder() {
        let Some(root) = std::env::var_os("WAVELODIA_FOLDER") else { return };
        let (wanted, start) = (Arc::new(()), std::time::Instant::now());
        let s = Songs::read(Path::new(&root), true, &Arc::downgrade(&wanted), |_| {});
        println!("{} songs in {} folders, {:.2?}", s.files.len(), s.groups.len(), start.elapsed());
        let start = std::time::Instant::now();
        println!("{} rows, {:.2?}", s.rows(1).len(), start.elapsed());
    }

    #[test]
    fn stops_looking_when_nobody_waits() {
        let root = folder();
        assert!(Songs::read(&root, true, &Weak::new(), |_| {}).files.is_empty());
        let reading = Songs::look(root.clone(), true, || {});
        // First those with the right names, then the others too.
        let (mut first, mut all) = (reading.songs.recv().unwrap(), reading.songs.recv().unwrap());
        assert_eq!(((first.files.len(), first.all), (all.files.len(), all.all)), ((8, false), (9, true)));
        first.groups[1].open = false;
        first.find = "x".into();
        all.follow(&first);
        assert_eq!((all.groups[1].open, all.groups[2].open, all.find.as_str()), (false, true, "x"));
        std::fs::remove_dir_all(root).unwrap();
    }
}
