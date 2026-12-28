//! What the songs in the list are made of, for whoever looks for a certain sound. To find that out takes a moment for each,
//! so it is done once, beside everything else, and written down.
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex, Weak, mpsc};
use std::time::{Duration, Instant, UNIX_EPOCH};
use wavelodia::engine::sounds::{Kind, sounds};
use wavelodia::urgent::{self, Urgency};
use wavelodia::{Song, guarded, preset};

/// Where it is written down.
const KEPT: &str = "sounds";
/// The first line. With another number all songs are gone through again, for when more is asked of them.
const FORM: &str = "wavelodia sounds 2";
/// Seconds of each tune that are gone through: as many as when it is played, so that the display says the same.
const LONG: f64 = 600.0;
/// How often it is written down on the way.
const OFTEN: Duration = Duration::from_secs(15);
const THREADS: usize = 2;
const KINDS: [(Kind, &str); 3] = [(Kind::Synths, "synths"), (Kind::Samples, "samples"), (Kind::Both, "both")];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct What {
    /// Nothing for a recording, and for what is no song after all.
    pub kind: Option<Kind>,
    /// Where the treble of its samples ends, in Hz, or that of a recording. Nought if it has none.
    pub top: f32,
}

/// The same for a file as it was then.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Known {
    size: u64,
    time: u64,
    what: What,
}

type All = HashMap<PathBuf, Known>;

fn read(text: &str) -> All {
    let line = |l: &str| -> Option<(PathBuf, Known)> {
        let mut parts = l.splitn(5, ' ');
        let mut next = || parts.next();
        let (size, time, kind) = (next()?.parse().ok()?, next()?.parse().ok()?, next()?);
        let top = next()?.parse().ok().filter(|t: &f32| t.is_finite())?;
        let kind = KINDS.iter().find(|k| k.1 == kind).map(|k| k.0);
        Some((PathBuf::from(next().filter(|p| !p.is_empty())?), Known { size, time, what: What { kind, top } }))
    };
    let mut lines = text.lines();
    if lines.next() != Some(FORM) { All::new() } else { lines.filter_map(line).collect() }
}

fn write(all: &All) -> String {
    let line = |(path, k): (&PathBuf, &Known)| {
        // A name that is no text, or has a line break in it, is looked at anew each time.
        let path = path.to_str().filter(|p| !p.contains(['\n', '\r']))?;
        let kind = KINDS.iter().find(|n| Some(n.0) == k.what.kind).map_or("-", |n| n.1);
        Some(format!("{} {} {kind} {} {path}\n", k.size, k.time, k.what.top))
    };
    let mut lines: Vec<String> = all.iter().filter_map(line).collect();
    lines.sort_unstable();
    format!("{FORM}\n{}", lines.concat())
}

/// Adds these to what is there by now, for another window may have found some too.
fn keep(new: &All) {
    let mut all = preset::kept(KEPT).map(|t| read(&t)).unwrap_or_default();
    all.extend(new.iter().map(|(p, k)| (p.clone(), *k)));
    // It is no loss worth a message if this cannot be written.
    preset::keep(KEPT, &write(&all)).ok();
}

fn find(path: &Path) -> What {
    let look = || Song::open(path).ok().map(|song| {
        let s = sounds(&song, LONG);
        What { kind: s.kind(song.recorded()), top: s.top }
    });
    guarded(look).ok().flatten().unwrap_or_default()
}

/// Goes through songs. Dropping it stops that.
pub struct Scan {
    news: mpsc::Receiver<(usize, What)>,
    pub done: usize,
    pub of: usize,
    _wanted: Arc<()>,
}

impl Scan {
    /// `files` with their places in the list. What is found is only written down with `kept`.
    pub fn start(files: Vec<(usize, PathBuf)>, kept: bool, news: impl Fn() + Send + Sync + 'static) -> Self {
        let ((send, found), wanted, of) = (mpsc::channel(), Arc::new(()), files.len());
        let weak = Arc::downgrade(&wanted);
        std::thread::spawn(move || {
            urgent::give_way();
            go(&files, kept, &weak, &|i, what| {
                let _ = send.send((i, what));
                news();
            });
        });
        Self { news: found, done: 0, of, _wanted: wanted }
    }

    /// What was found since the last time.
    pub fn news(&mut self) -> Vec<(usize, What)> {
        let new: Vec<_> = self.news.try_iter().collect();
        self.done += new.len();
        new
    }
}

fn go(files: &[(usize, PathBuf)], kept: bool, wanted: &Weak<()>, tell: &(dyn Fn(usize, What) + Sync)) {
    let known = if kept { preset::kept(KEPT).map(|t| read(&t)).unwrap_or_default() } else { All::new() };
    let (next, new) = (AtomicUsize::new(0), Mutex::new((All::new(), Instant::now())));
    let work = || {
        Urgency::LATER.take();
        while let Some((i, path)) = files.get(next.fetch_add(1, Relaxed)).filter(|_| wanted.strong_count() > 0) {
            let about = std::fs::metadata(path).ok();
            let (size, time) = about.as_ref().map_or((0, 0), |m| (m.len(), m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |t| t.as_secs())));
            if let Some(k) = known.get(path).filter(|k| (k.size, k.time) == (size, time)) {
                tell(*i, k.what);
                continue;
            }
            // Nobody asked for it to be fetched from somewhere else.
            if about.as_ref().is_none_or(super::songs::away) {
                tell(*i, What::default());
                continue;
            }
            let what = find(path);
            tell(*i, what);
            let mut new = new.lock().unwrap_or_else(|e| e.into_inner());
            new.0.insert(path.clone(), Known { size, time, what });
            if kept && new.1.elapsed() > OFTEN {
                keep(&new.0);
                new.1 = Instant::now();
            }
        }
    };
    std::thread::scope(|s| for _ in 0..THREADS { s.spawn(work); });
    let new = new.into_inner().unwrap_or_else(|e| e.into_inner()).0;
    if kept && !new.is_empty() {
        keep(&new);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn songs_are_told_apart_by_what_they_are_made_of() {
        let names = ["demo.ahx", "demo.mod", "demo4.ml", "gone.mod", "demo.xm"];
        let files = names.iter().enumerate().map(|(i, n)| (10 + i, Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata").join(n))).collect();
        let mut s = Scan::start(files, false, || {});
        let mut all = [None; 5];
        let since = Instant::now();
        while s.done < s.of && since.elapsed() < Duration::from_secs(60) {
            s.news().into_iter().for_each(|(i, w)| all[i - 10] = Some(w));
            std::thread::sleep(Duration::from_millis(5));
        }
        let [ahx, pt, ml, gone, xm] = all.map(Option::unwrap);
        assert_eq!((ahx.kind, ahx.top), (Some(Kind::Synths), 0.0));
        assert!([pt, xm].iter().all(|w| w.kind == Some(Kind::Samples) && w.top > 1000.0));
        assert!(ml.kind.is_some_and(|k| k != Kind::Samples) && gone == What::default());
    }

    #[test]
    fn what_was_found_comes_back() {
        let k = |kind, top, size| Known { size, time: 1_700_000_000, what: What { kind, top } };
        let all: All = [("C:/a b/two  words æøå.mod", k(Some(Kind::Samples), 4143.05, 12)), ("/b.ahx", k(Some(Kind::Synths), 0.0, 3_000_000_000)), ("c.ml", k(Some(Kind::Both), 8287.0, 1)), ("d.flac", k(None, 16_000.0, 9))].into_iter().map(|(p, k)| (p.into(), k)).collect();
        let text = write(&all);
        assert_eq!((text.lines().count(), read(&text)), (5, all));
        // Written by another version, or by nobody at all.
        for text in ["", "wavelodia sounds 1\n1 2 both 3 4 a", FORM, &format!("{FORM}\n1 2 both 3\n1 2 both 3 \nx 2 both 3 a\n1 2 both NaN a\n1 2\n\n \u{0}")] {
            assert!(read(text).is_empty(), "{text:?}");
        }
    }
}
