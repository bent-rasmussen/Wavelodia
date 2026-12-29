//! What the songs in the list are made of, for whoever looks for a certain sound. To find that out takes a moment for each,
//! so it is done once, beside everything else, and written down.
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex, Weak, mpsc};
use std::time::{Duration, Instant, UNIX_EPOCH};
use wavelodia::engine::sounds::{Chip, Kind, sounds};
use wavelodia::engine::work::rebuildable;
use wavelodia::urgent::{self, Urgency};
use wavelodia::{Song, guarded, preset};

/// Where it is written down.
const KEPT: &str = "sounds";
/// The first line. With another number all songs are gone through again, for when more is asked of them.
const FORM: &str = "wavelodia sounds 5";
/// Seconds of each tune that are gone through: as many as when it is played, so that the display says the same.
const LONG: f64 = 600.0;
/// How often it is written down on the way.
const OFTEN: Duration = Duration::from_secs(15);
const THREADS: usize = 2;
const KINDS: [(Kind, &str); 3] = [(Kind::Synths, "synths"), (Kind::Samples, "samples"), (Kind::Both, "both")];
const CHIPS: [(Chip, &str); 3] = [(Chip::None, "none"), (Chip::Some, "some"), (Chip::Much, "much")];
const REBUILT: [(bool, &str); 2] = [(true, "yes"), (false, "no")];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct What {
    /// Nothing for a recording, and for what is no song after all.
    pub kind: Option<Kind>,
    /// Where the treble of its samples ends, in Hz, or that of a recording. Nought if it has none.
    pub top: f32,
    /// How much of a chiptune it is. Nothing for the same as above.
    pub chip: Option<Chip>,
    /// Whether a synthesizer can play most of it instead of samples, if somebody asked. It takes longer than all the rest.
    pub rebuilt: Option<bool>,
    /// How many of its voices are heard. Nought for a recording.
    pub voices: usize,
}

/// The same for each tune of a song, with its number, for one may be made of something else than the other. What is no song
/// has none.
pub type Tunes = Arc<[(usize, What)]>;

/// Whether all is known that somebody asks for.
pub fn enough(tunes: &Tunes, rebuilt: bool) -> bool {
    !rebuilt || tunes.iter().all(|t| t.1.rebuilt.is_some())
}

/// The same for a file as it was then.
#[derive(Clone, Debug, PartialEq)]
struct Known {
    size: u64,
    time: u64,
    tunes: Tunes,
}

type All = HashMap<PathBuf, Known>;

fn meant<T: Copy>(words: &[(T, &str)], word: &str) -> Option<T> {
    words.iter().find(|w| w.1 == word).map(|w| w.0)
}

fn word<T: Copy + PartialEq>(words: &[(T, &'static str)], what: Option<T>) -> &'static str {
    words.iter().find(|w| Some(w.0) == what).map_or("-", |w| w.1)
}

fn read(text: &str) -> All {
    let tune = |s: &str| -> Option<(usize, What)> {
        let mut parts = s.split(':');
        let mut next = || parts.next();
        let (n, kind) = (next()?.parse().ok()?, next()?);
        let top = next()?.parse().ok().filter(|t: &f32| t.is_finite())?;
        Some((n, What { kind: meant(&KINDS, kind), top, chip: meant(&CHIPS, next()?), rebuilt: meant(&REBUILT, next()?), voices: next()?.parse().ok()? }))
    };
    let line = |l: &str| -> Option<(PathBuf, Known)> {
        let mut parts = l.splitn(4, ' ');
        let mut next = || parts.next();
        let (size, time, tunes) = (next()?.parse().ok()?, next()?.parse().ok()?, next()?);
        let tunes = if tunes == "-" { Tunes::default() } else { tunes.split(',').map(tune).collect::<Option<_>>()? };
        Some((PathBuf::from(next().filter(|p| !p.is_empty())?), Known { size, time, tunes }))
    };
    let mut lines = text.lines();
    if lines.next() != Some(FORM) { All::new() } else { lines.filter_map(line).collect() }
}

fn write(all: &All) -> String {
    let line = |(path, k): (&PathBuf, &Known)| {
        // A name that is no text, or has a line break in it, is looked at anew each time.
        let path = path.to_str().filter(|p| !p.contains(['\n', '\r']))?;
        let one = |(n, w): &(usize, What)| format!("{n}:{}:{}:{}:{}:{}", word(&KINDS, w.kind), w.top, word(&CHIPS, w.chip), word(&REBUILT, w.rebuilt), w.voices);
        let tunes = if k.tunes.is_empty() { "-".into() } else { k.tunes.iter().map(one).collect::<Vec<_>>().join(",") };
        Some(format!("{} {} {tunes} {path}\n", k.size, k.time))
    };
    let mut lines: Vec<String> = all.iter().filter_map(line).collect();
    lines.sort_unstable();
    format!("{FORM}\n{}", lines.concat())
}

/// Adds these to what is there by now, for another window may have found some too.
fn keep(new: &All) {
    let mut all = preset::kept(KEPT).map(|t| read(&t)).unwrap_or_default();
    all.extend(new.iter().map(|(p, k)| (p.clone(), k.clone())));
    // It is no loss worth a message if this cannot be written.
    preset::keep(KEPT, &write(&all)).ok();
}

/// What is not known yet. With `rebuilt` that is asked for too.
fn find(path: &Path, known: Option<Tunes>, rebuilt: bool) -> Tunes {
    let look = || Song::open(path).ok().map(|song| {
        let what = |tune| {
            let s = sounds(&song, tune, LONG);
            What { kind: s.kind(song.recorded()), top: s.top, chip: s.chippy(song.recorded()), rebuilt: None, voices: s.voices }
        };
        let tunes = known.unwrap_or_else(|| song.tunes().into_iter().map(|t| (t.0, what(t.0))).collect());
        let more = |&(n, w): &(usize, What)| (n, What { rebuilt: w.rebuilt.or_else(|| rebuilt.then(|| rebuildable(&song, n, LONG))), ..w });
        tunes.iter().map(more).collect()
    });
    guarded(look).ok().flatten().unwrap_or_default()
}

/// Goes through songs. Dropping it stops that.
pub struct Scan {
    news: mpsc::Receiver<(usize, Tunes)>,
    pub done: usize,
    pub of: usize,
    /// Whether it looks for what can be rebuilt.
    pub rebuilt: bool,
    _wanted: Arc<()>,
}

impl Scan {
    /// `files` with their places in the list. What is found is only written down with `kept`.
    pub fn start(files: Vec<(usize, PathBuf)>, rebuilt: bool, kept: bool, news: impl Fn() + Send + Sync + 'static) -> Self {
        let ((send, found), wanted, of) = (mpsc::channel(), Arc::new(()), files.len());
        let weak = Arc::downgrade(&wanted);
        std::thread::spawn(move || {
            urgent::give_way();
            go(&files, rebuilt, kept, &weak, &|i, tunes| {
                let _ = send.send((i, tunes));
                news();
            });
        });
        Self { news: found, done: 0, of, rebuilt, _wanted: wanted }
    }

    /// What was found since the last time.
    pub fn news(&mut self) -> Vec<(usize, Tunes)> {
        let new: Vec<_> = self.news.try_iter().collect();
        self.done += new.len();
        new
    }
}

fn go(files: &[(usize, PathBuf)], rebuilt: bool, kept: bool, wanted: &Weak<()>, tell: &(dyn Fn(usize, Tunes) + Sync)) {
    let known = if kept { preset::kept(KEPT).map(|t| read(&t)).unwrap_or_default() } else { All::new() };
    let (next, new) = (AtomicUsize::new(0), Mutex::new((All::new(), Instant::now())));
    let work = || {
        Urgency::LATER.take();
        while let Some((i, path)) = files.get(next.fetch_add(1, Relaxed)).filter(|_| wanted.strong_count() > 0) {
            let about = std::fs::metadata(path).ok();
            let (size, time) = about.as_ref().map_or((0, 0), |m| (m.len(), m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |t| t.as_secs())));
            let before = known.get(path).filter(|k| (k.size, k.time) == (size, time)).map(|k| k.tunes.clone());
            if let Some(tunes) = before.clone().filter(|t| enough(t, rebuilt)) {
                tell(*i, tunes);
                continue;
            }
            // Nobody asked for it to be fetched from somewhere else.
            if about.as_ref().is_none_or(super::songs::away) {
                tell(*i, Tunes::default());
                continue;
            }
            let tunes = find(path, before, rebuilt);
            tell(*i, tunes.clone());
            let mut new = new.lock().unwrap_or_else(|e| e.into_inner());
            new.0.insert(path.clone(), Known { size, time, tunes });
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
        let names = ["demo.ahx", "demo.mod", "demo4.ml", "gone.mod", "demo.xm", "mixed.ml"];
        let files = names.iter().enumerate().map(|(i, n)| (10 + i, Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata").join(n))).collect();
        let mut s = Scan::start(files, true, false, || {});
        let mut all = [const { None }; 6];
        let since = Instant::now();
        while s.done < s.of && since.elapsed() < Duration::from_secs(60) {
            s.news().into_iter().for_each(|(i, w)| all[i - 10] = Some(w));
            std::thread::sleep(Duration::from_millis(5));
        }
        let all: [Tunes; 6] = all.map(Option::unwrap);
        assert_eq!(all.each_ref().map(|t| t.len()), [1, 1, 1, 0, 1, 2]);
        assert!(all.iter().all(|t| enough(t, true)) && all[5][0].0 != all[5][1].0);
        let [ahx, pt, ml, xm] = [0, 1, 2, 4].map(|n| all[n][0].1);
        assert_eq!((ahx.kind, ahx.top), (Some(Kind::Synths), 0.0));
        assert!([pt, xm].iter().all(|w| w.kind == Some(Kind::Samples) && w.top > 1000.0));
        assert!(ml.kind.is_some_and(|k| k != Kind::Samples));
        assert!(ahx.chip.is_some() && ahx.rebuilt == Some(false));
        assert!([ahx, pt, ml, xm].iter().all(|w| (1..=32).contains(&w.voices)) && ahx.voices <= 4 && pt.voices <= 4);
    }

    #[test]
    fn what_was_found_comes_back() {
        let k = |kind, top, size| Known { size, time: 1_700_000_000, tunes: (0..size as usize % 5).map(|n| (n * 2, What { kind, top, chip: kind.map(|k| if k == Kind::Samples { Chip::None } else { Chip::Much }), rebuilt: Some(size > 9).filter(|_| size > 1), voices: n * 9 })).collect() };
        let all: All = [("C:/a b/two  words æøå.mod", k(Some(Kind::Samples), 4143.05, 12)), ("/b.ahx", k(Some(Kind::Synths), 0.0, 3_000_000_000)), ("c.ml", k(Some(Kind::Both), 8287.0, 1)), ("d.flac", k(None, 16_000.0, 9))].into_iter().map(|(p, k)| (p.into(), k)).collect();
        let text = write(&all);
        assert_eq!((text.lines().count(), read(&text)), (5, all));
        // Written by another version, or by nobody at all.
        for text in ["", "wavelodia sounds 4\n1 2 0:both:3:none:yes a", FORM, &format!("{FORM}\n1 2 0:both:3:none:yes:4\n1 2 0:both:3:none:yes:4 \nx 2 0:both:3:none:yes:4 a\n1 2 0:both:NaN:none:yes:4 a\n1 2 0:both:3:none:yes a\n1 2 0:both:3:none:yes:-1 a\n1 2 , a\n1 2\n\n \u{0}")] {
            assert!(read(text).is_empty(), "{text:?}");
        }
    }
}
