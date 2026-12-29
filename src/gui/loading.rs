//! Getting a song ready to play, away from the window.
use wavelodia::engine::work::{Work, work};
use wavelodia::engine::{Analysis, measure};
use wavelodia::{Song, guarded, listed::Listed, urgent};
use crate::{details::Facts, favourites::Print, playlist::Entry};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock, mpsc};

#[derive(Clone)]
pub struct Loaded {
    pub path: PathBuf,
    pub song: Arc<Song>,
    /// Who made it, if that can be found.
    pub artist: Option<String>,
    /// Those one can choose between, and the one this is about.
    pub tunes: Vec<(usize, String)>,
    pub tune: usize,
    pub seconds: f64,
    pub analysis: Analysis,
    /// By which it is known again, wherever it lies.
    pub print: Option<Print>,
    /// For the window about the song.
    pub facts: Arc<Facts>,
}

impl Loaded {
    /// What it says it is called, or what its file is.
    pub fn called(&self) -> String {
        let name = self.song.name().trim();
        if name.is_empty() || name.eq_ignore_ascii_case("untitled") { wavelodia::title(&self.path) } else { name.to_owned() }
    }
}

/// What came of it: a song if one could be played, and what was wrong with those before it.
#[derive(Default)]
pub struct Outcome {
    pub loaded: Option<Loaded>,
    pub trouble: Option<String>,
}

pub struct Loading {
    /// The song that was asked for.
    pub first: Entry,
    outcome: mpsc::Receiver<Outcome>,
    ahead: Arc<OnceLock<Loaded>>,
    _wanted: Arc<()>,
}

impl Loading {
    /// The first of these files that is a song. If it has several tunes it is the one that is meant, or else the one that
    /// `best` wants. Dropping this gives it up;
    /// `news` is called when it is ready.
    pub fn files(songs: Vec<Entry>, best: impl Fn(&Path) -> Option<usize> + Send + 'static, news: impl FnOnce() + Send + 'static) -> Self {
        let first = songs.first().cloned().unwrap_or_default();
        Self::start(first, news, move |wanted| {
            let mut out = Outcome::default();
            for Entry { path, tune } in songs {
                if !wanted() {
                    break;
                }
                match read(&path, &|p| tune.or_else(|| best(p))) {
                    Ok(l) => {
                        out.loaded = Some(l);
                        break;
                    }
                    Err(e) => out.trouble = Some(format!("{}: {e}", path.file_name().unwrap_or_default().to_string_lossy())),
                }
            }
            out
        })
    }

    /// Another tune of a song.
    pub fn tune(of: &Loaded, tune: usize, news: impl FnOnce() + Send + 'static) -> Self {
        let (path, song, artist, tunes, print) = (of.path.clone(), of.song.clone(), of.artist.clone(), of.tunes.clone(), of.print);
        Self::start(Entry { path: path.clone(), tune: Some(tune) }, news, move |_| match guarded(|| measured(&path, &song, tune)) {
            Ok((seconds, analysis, facts)) => Outcome { loaded: Some(Loaded { path, song, artist, tunes, tune, seconds, analysis, print, facts }), trouble: None },
            Err(e) => Outcome { loaded: None, trouble: Some(e) },
        })
    }

    fn start(first: Entry, news: impl FnOnce() + Send + 'static, work: impl FnOnce(&dyn Fn() -> bool) -> Outcome + Send + 'static) -> Self {
        let (send, outcome) = mpsc::channel();
        let wanted = Arc::new(());
        let ahead = Arc::new(OnceLock::new());
        let (weak, to) = (Arc::downgrade(&wanted), ahead.clone());
        std::thread::spawn(move || {
            let o = work(&|| weak.strong_count() > 0);
            if let Some(l) = &o.loaded {
                let _ = to.set(l.clone());
            }
            let _ = send.send(o);
            news();
        });
        Self { first, outcome, ahead, _wanted: wanted }
    }

    /// Nothing as long as it is not ready.
    pub fn ready(&self) -> Option<Outcome> {
        match self.outcome.try_recv() {
            Err(mpsc::TryRecvError::Empty) => None,
            // The thread is gone without a word; that ends it too.
            other => Some(other.unwrap_or_default()),
        }
    }

    /// The song as soon as it is there, for those who only want to know it. It is not taken away.
    pub fn ahead(&self) -> Option<&Loaded> {
        self.ahead.get()
    }

    pub fn wait(self) -> Outcome {
        self.outcome.recv().unwrap_or_default()
    }
}

/// Which enhancements find something to do in a song. That takes a second or two, so the song plays meanwhile. Dropping this
/// gives it up.
pub struct Working {
    found: Arc<OnceLock<(Arc<Work>, Arc<Vec<Listed>>)>>,
    _wanted: Arc<()>,
}

impl Working {
    pub fn begin(of: &Loaded, news: impl FnOnce() + Send + 'static) -> Self {
        const LONG: f64 = 600.0;
        let (found, wanted) = (Arc::new(OnceLock::new()), Arc::new(()));
        let (song, tune, struck, to, weak) = (of.song.clone(), of.tune, of.analysis.struck, found.clone(), Arc::downgrade(&wanted));
        std::thread::spawn(move || {
            urgent::give_way();
            let wanted = || weak.strong_count() > 0;
            let listened = || {
                let w = work(&song, tune, LONG, &struck, &wanted);
                // Only the sounds of those that have no list of their own.
                let listed = if matches!(*song, Song::Tfmx(_)) { song.listed(&w.heard) } else { Vec::new() };
                (Arc::new(w), Arc::new(listed))
            };
            if let Ok(w) = guarded(listened) && wanted() {
                let _ = to.set(w);
                news();
            }
        });
        Self { found, _wanted: wanted }
    }

    /// Nothing as long as it is not known.
    pub fn found(&self) -> Option<&Arc<Work>> {
        self.found.get().map(|f| &f.0)
    }

    /// The sounds of a song that has no list of them.
    pub fn listed(&self) -> Option<&Arc<Vec<Listed>>> {
        self.found.get().map(|f| &f.1)
    }
}

fn measured(path: &Path, song: &Song, tune: usize) -> (f64, Analysis, Arc<Facts>) {
    let (seconds, analysis) = measure(song, tune);
    let facts = Facts::of(path, song, tune, seconds, analysis.sounds.voices);
    (seconds, analysis, Arc::new(facts))
}

fn read(path: &Path, best: &dyn Fn(&Path) -> Option<usize>) -> Result<Loaded, String> {
    guarded(|| {
        let song = Song::open(path).map_err(|e| e.to_string())?;
        let tunes = song.tunes();
        // The first tune may be no more than a line of text.
        let best = if tunes.len() > 1 { best(path) } else { None };
        let tune = best.filter(|b| tunes.iter().any(|t| t.0 == *b)).or(tunes.first().map(|t| t.0)).unwrap_or(0);
        let (seconds, analysis, facts) = measured(path, &song, tune);
        Ok(Loaded { path: path.into(), artist: wavelodia::artist(&song, path), song: Arc::new(song), tunes, tune, seconds, analysis, print: Print::of(path).ok(), facts })
    })?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join(name)
    }

    fn songs(names: &[&str]) -> Vec<Entry> {
        names.iter().map(|n| Entry { path: data(n), tune: None }).collect()
    }

    #[test]
    fn passes_over_what_is_not_a_song() {
        let (send, news) = mpsc::channel();
        let l = Loading::files(songs(&["Cargo.toml", "testdata/gone.ahx", "testdata/demo4.ml"]), |_| None, move || send.send(()).unwrap());
        news.recv().unwrap();
        let o = l.ready().unwrap();
        let song = o.loaded.unwrap();
        assert_eq!((song.path, song.tune), (data("testdata/demo4.ml"), 0));
        assert!(song.seconds > 10.0 && song.analysis.gain > 0.0);
        assert!(o.trouble.unwrap().starts_with("gone.ahx: "));
        let o = Loading::files(songs(&["Cargo.toml"]), |_| None, || {}).wait();
        assert!(o.loaded.is_none() && o.trouble.is_some());
        // Nothing to load is no reason to wait for ever.
        assert!(Loading::files(Vec::new(), |_| None, || {}).wait().loaded.is_none());
    }

    #[test]
    fn another_tune_of_the_same_song() {
        let first = |best| Loading::files(songs(&["testdata/mixed.ml"]), move |_| best, || {}).wait().loaded.unwrap();
        let song = first(None);
        // It begins with the one that is wanted, if it is there.
        assert_eq!([song.tune, first(Some(7)).tune, first(Some(1)).tune], [0, 0, 1]);
        // A list knows better.
        let listed = vec![Entry { path: data("testdata/mixed.ml"), tune: Some(0) }];
        assert_eq!(Loading::files(listed, |_| Some(1), || {}).wait().loaded.unwrap().tune, 0);
        let other = Loading::tune(&song, 1, || {}).wait().loaded.unwrap();
        assert_eq!((other.tune, other.song.channels(1), other.tunes.len()), (1, 8, 2));
        assert!(Arc::ptr_eq(&song.song, &other.song));
    }
}
