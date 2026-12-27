//! Getting a song ready to play, away from the window.
use wavelodia::engine::{Analysis, measure};
use wavelodia::{Song, guarded};
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};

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
}

/// What came of it: a song if one could be played, and what was wrong with those before it.
#[derive(Default)]
pub struct Outcome {
    pub loaded: Option<Loaded>,
    pub trouble: Option<String>,
}

pub struct Loading {
    /// The song that was asked for.
    pub first: PathBuf,
    outcome: mpsc::Receiver<Outcome>,
    _wanted: Arc<()>,
}

impl Loading {
    /// The first of these files that is a song. Dropping this gives it up; `news` is called when it is ready.
    pub fn files(paths: Vec<PathBuf>, news: impl FnOnce() + Send + 'static) -> Self {
        let first = paths.first().cloned().unwrap_or_default();
        Self::start(first, news, move |wanted| {
            let mut out = Outcome::default();
            for path in paths {
                if !wanted() {
                    break;
                }
                match read(&path) {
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
        let (path, song, artist, tunes) = (of.path.clone(), of.song.clone(), of.artist.clone(), of.tunes.clone());
        Self::start(path.clone(), news, move |_| match guarded(|| measure(&song, tune)) {
            Ok((seconds, analysis)) => Outcome { loaded: Some(Loaded { path, song, artist, tunes, tune, seconds, analysis }), trouble: None },
            Err(e) => Outcome { loaded: None, trouble: Some(e) },
        })
    }

    fn start(first: PathBuf, news: impl FnOnce() + Send + 'static, work: impl FnOnce(&dyn Fn() -> bool) -> Outcome + Send + 'static) -> Self {
        let (send, outcome) = mpsc::channel();
        let wanted = Arc::new(());
        let weak = Arc::downgrade(&wanted);
        std::thread::spawn(move || {
            let _ = send.send(work(&|| weak.strong_count() > 0));
            news();
        });
        Self { first, outcome, _wanted: wanted }
    }

    /// Nothing as long as it is not ready.
    pub fn ready(&self) -> Option<Outcome> {
        match self.outcome.try_recv() {
            Err(mpsc::TryRecvError::Empty) => None,
            // The thread is gone without a word; that ends it too.
            other => Some(other.unwrap_or_default()),
        }
    }

    pub fn wait(self) -> Outcome {
        self.outcome.recv().unwrap_or_default()
    }
}

fn read(path: &Path) -> Result<Loaded, String> {
    guarded(|| {
        let song = Song::open(path).map_err(|e| e.to_string())?;
        let tunes = song.tunes();
        // The first tune may be no more than a line of text.
        let tune = tunes.first().map_or(0, |t| t.0);
        let (seconds, analysis) = measure(&song, tune);
        Ok(Loaded { path: path.into(), artist: wavelodia::artist(&song, path), song: Arc::new(song), tunes, tune, seconds, analysis })
    })?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join(name)
    }

    #[test]
    fn passes_over_what_is_not_a_song() {
        let (send, news) = mpsc::channel();
        let l = Loading::files(vec![data("Cargo.toml"), data("testdata/gone.ahx"), data("testdata/demo4.ml")], move || send.send(()).unwrap());
        news.recv().unwrap();
        let o = l.ready().unwrap();
        let song = o.loaded.unwrap();
        assert_eq!((song.path, song.tune), (data("testdata/demo4.ml"), 0));
        assert!(song.seconds > 10.0 && song.analysis.gain > 0.0);
        assert!(o.trouble.unwrap().starts_with("gone.ahx: "));
        let o = Loading::files(vec![data("Cargo.toml")], || {}).wait();
        assert!(o.loaded.is_none() && o.trouble.is_some());
        // Nothing to load is no reason to wait for ever.
        assert!(Loading::files(Vec::new(), || {}).wait().loaded.is_none());
    }

    #[test]
    fn another_tune_of_the_same_song() {
        let song = Loading::files(vec![data("testdata/mixed.ml")], || {}).wait().loaded.unwrap();
        let other = Loading::tune(&song, 1, || {}).wait().loaded.unwrap();
        assert_eq!((other.tune, other.song.channels(1), other.tunes.len()), (1, 8, 2));
        assert!(Arc::ptr_eq(&song.song, &other.song));
    }
}
