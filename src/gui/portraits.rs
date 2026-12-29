//! What whole songs measure, for the window about the song. It is done one after the other, only while somebody looks, and behind
//! everything else that the computer has to do.
use crate::even::{Job, Key};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use wavelodia::engine::{Mode, Options, portrait::{Portrait, portrait}};
use wavelodia::urgent::{self, Urgency};
use wavelodia::guarded;

/// So long nothing may be turned before it begins, or it would begin with each step of a knob.
const STILL: f64 = 1.0;
/// So many are kept, for those who go back to a song or turn a knob back.
const KEPT: usize = 24;

struct Measuring {
    key: Key,
    found: Arc<OnceLock<Option<Arc<Portrait>>>>,
    /// Milliseconds of the song that have been measured.
    at: Arc<AtomicU32>,
    waits: Arc<AtomicBool>,
    _wanted: Arc<()>,
}

/// How far one of them is.
#[derive(Clone, Debug, PartialEq, Default)]
pub enum Found {
    #[default]
    Nothing,
    /// So many seconds of the song so far.
    So(f64),
    /// None if there is nothing to hear in it.
    All(Option<Arc<Portrait>>),
}

/// Only what this mode listens to. What is turned for Enhanced alone makes no other Original and no other Clean, so they need not be
/// measured again.
pub fn turned_for(mode: Mode, o: Options) -> Options {
    let heard = Options { level: o.level, ..Options::default() };
    match mode {
        Mode::Original => Options { amiga: o.amiga, amiga_width: o.amiga_width, ..heard },
        Mode::Clean => Options { width: o.width, headphones: o.headphones, ..heard },
        Mode::Enhanced => o,
    }
}

#[derive(Default)]
pub struct Portraits {
    known: Vec<(Key, Option<Arc<Portrait>>)>,
    measuring: Option<Measuring>,
    /// What was asked for last, and since when.
    asked: (Vec<Key>, f64),
}

impl Portraits {
    pub fn of(&self, job: &Job) -> Found {
        if let Some((_, p)) = self.known.iter().find(|k| k.0 == job.key) {
            return Found::All(p.clone());
        }
        self.measuring.as_ref().filter(|m| m.key == job.key).map_or(Found::Nothing, |m| Found::So(f64::from(m.at.load(Relaxed)) / 1000.0))
    }

    /// Measures the first of these that is not known. What is none of them any more is given up. While the music `waits` for the
    /// computer, so does this.
    pub fn work(&mut self, jobs: Vec<Job>, waits: bool, now: f64) {
        if let Some(m) = &self.measuring {
            m.waits.store(waits, Relaxed);
            if let Some(p) = m.found.get() {
                self.known.push((m.key, p.clone()));
                if self.known.len() > KEPT {
                    self.known.remove(0);
                }
                self.measuring = None;
            } else if !jobs.iter().any(|j| j.key == m.key) {
                self.measuring = None;
            } else {
                return;
            }
        }
        if !self.asked.0.iter().eq(jobs.iter().map(|j| &j.key)) {
            self.asked = (jobs.iter().map(|j| j.key).collect(), now);
        }
        if waits || now - self.asked.1 < STILL {
            return;
        }
        self.measuring = jobs.into_iter().find(|j| !self.known.iter().any(|k| k.0 == j.key)).map(begin);
    }
}

fn begin(Job { key, song, mode, options }: Job) -> Measuring {
    let (found, wanted, at, waits) = (Arc::new(OnceLock::new()), Arc::new(()), Arc::new(AtomicU32::new(0)), Arc::new(AtomicBool::new(false)));
    let (to, weak, so, hold) = (found.clone(), Arc::downgrade(&wanted), at.clone(), waits.clone());
    std::thread::spawn(move || {
        urgent::give_way();
        Urgency::LATER.take();
        let wanted = || weak.strong_count() > 0;
        let rest = || std::thread::sleep(Duration::from_millis(40));
        let goes_on = |seconds: f64| {
            // The samples are made by threads that are as urgent as others. Made here, whoever plays the song might wait for one.
            let ready = || { let [ready, all] = song.prepared(); ready >= all };
            while wanted() && (hold.load(Relaxed) || seconds == 0.0 && !ready()) {
                rest();
            }
            so.store((seconds * 1000.0) as u32, Relaxed);
            wanted()
        };
        let p = guarded(|| portrait(&song, mode, &options, &goes_on)).ok().flatten();
        if wanted() {
            let _ = to.set(p.map(Arc::new));
        }
    });
    Measuring { key, found, at, waits, _wanted: wanted }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loading::{Loaded, Loading};
    use crate::playlist::Entry;
    use std::time::Instant;

    fn song(name: &str) -> Loaded {
        Loading::files(vec![Entry { path: format!("{}/testdata/{name}", env!("CARGO_MANIFEST_DIR")).into(), tune: None }], |_| None, || {}).wait().loaded.unwrap()
    }

    #[test]
    fn songs_are_measured_when_nobody_turns_anything() {
        let l = song("demo.xm");
        let jobs = |width: f32| [Mode::Original, Mode::Enhanced].map(|m| Job::new(&l, m, Options { max_seconds: 3.0, width, ..Options::default() }).unwrap());
        let mut all = Portraits::default();
        // It waits while a knob is on its way, and while the music waits.
        for (width, waits, now) in [(0.1, false, 0.0), (0.2, false, 0.9), (0.3, false, 1.8), (0.3, true, 9.0)] {
            all.work(jobs(width).into(), waits, now);
            assert!(all.measuring.is_none());
        }
        let begun = Instant::now();
        while jobs(0.3).iter().any(|j| !matches!(all.of(j), Found::All(_))) {
            // It gives way to all else, so on a busy computer it takes its time. This only ends what would never end.
            assert!(begun.elapsed() < Duration::from_secs(600));
            all.work(jobs(0.3).into(), false, 10.0);
            std::thread::sleep(Duration::from_millis(5));
        }
        let [old, new] = jobs(0.3).map(|j| all.of(&j));
        assert!(matches!((&old, &new), (Found::All(Some(a)), Found::All(Some(b))) if a != b));
        // What is wanted no more is given up, and what is known stays so.
        all.work(jobs(0.5).into(), false, 20.0);
        all.work(jobs(0.5).into(), false, 21.0);
        assert!(all.measuring.is_some() && matches!(all.of(&jobs(0.5)[0]), Found::So(_)));
        all.work(Vec::new(), false, 22.0);
        assert!(all.measuring.is_none() && all.of(&jobs(0.5)[0]) == Found::Nothing && all.of(&jobs(0.3)[0]) == old);
    }

    /// With everything turned that can be turned, each sounds as it does with only what it listens to. If Clean or Original ever listens
    /// to more, the page about the sound would show an old measurement, and this fails.
    #[test]
    fn nothing_that_a_mode_listens_to_is_forgotten() {
        use wavelodia::engine::{Amiga, Block, Player, Stage};
        let everything = Options {
            width: 0.35, room: 0.4, depth: 0.2, stage: Stage::PushPull, warmth: 0.9, bass: 0.9, body: 0.8, strings: 0.7, tuned: [110.0; 12], punch: 0.9,
            movement: true, variation: true, placed: true, ringing: true, clean_loops: true, flowing_loops: true, less_hiss: true, true_tuning: true,
            fresh_hiss: true, full_tails: true, rebuilt: true, both_sides: true, tone: [2.0; 5], level: 1.7, edge: [9000.0, 12.0],
            amiga: Amiga::A500, amiga_width: 0.4, headphones: true, ..Options::default()
        };
        // The first second is enough, for all of them are at work from the beginning.
        let begin = |song: &wavelodia::Song, mode: Mode, o: Options| {
            let (mut player, mut block, mut all) = (Player::new(song, mode, &o), Block::default(), Vec::new());
            while all.len() < 48_000 && player.next_block(&mut block) {
                all.extend_from_slice(&block.frames);
            }
            all
        };
        let mut differ = 0;
        for f in std::fs::read_dir("testdata").unwrap() {
            let path = f.unwrap().path();
            let Ok(song) = wavelodia::Song::open(&path) else { continue };
            for mode in [Mode::Original, Mode::Clean] {
                let [all, few, none] = [everything, turned_for(mode, everything), Options::default()].map(|o| begin(&song, mode, o));
                assert!(all == few, "{} {mode:?}", path.display());
                differ += usize::from(all != none);
            }
        }
        assert!(differ > 10, "{differ}");
    }

    /// One that waits goes on afterwards from where it was.
    #[test]
    fn it_stands_still_while_the_music_needs_the_computer() {
        let l = song("demo4.ml");
        let job = || vec![Job::new(&l, Mode::Original, Options { max_seconds: 600.0, ..Options::default() }).unwrap()];
        let mut all = Portraits::default();
        all.work(job(), false, 0.0);
        all.work(job(), false, 2.0);
        all.work(job(), true, 2.1);
        std::thread::sleep(Duration::from_millis(200));
        let at = |all: &Portraits| all.of(&job()[0]);
        let before = at(&all);
        std::thread::sleep(Duration::from_millis(200));
        assert!(matches!(before, Found::So(_) | Found::All(_)) && at(&all) == before);
        let begun = Instant::now();
        while !matches!(at(&all), Found::All(_)) {
            assert!(begun.elapsed() < Duration::from_secs(120));
            all.work(job(), false, 3.0);
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}
