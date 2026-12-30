//! Songs equally loud. Each is measured once, from its beginning to its end and as it is heard, and the number is written down.
use crate::{favourites::Print, loading::Loaded};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};
use wavelodia::engine::{Mode, Options, Quality, loudness::{self, Level}};
use wavelodia::{Audible, Song, guarded, preset, urgent};

/// Where the numbers are written down.
const KEPT: &str = "loudness";
/// A program that may sound different measures anew. `build.rs` makes this number of the whole engine.
const SOUND: &str = env!("SOUND");

/// A tune, and all that is chosen about how it sounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Key {
    print: Print,
    tune: usize,
    sound: u64,
}

impl Key {
    pub fn write(&self) -> String {
        format!("{SOUND} {} {:016x} {} {:016x}", self.print.size, self.print.sum, self.tune, self.sound)
    }

    /// None if another sound was measured.
    pub fn read<'a>(mut next: impl FnMut() -> Option<&'a str>) -> Option<Self> {
        if next()? != SOUND {
            return None;
        }
        let print = Print { size: next()?.parse().ok()?, sum: u64::from_str_radix(next()?, 16).ok()? };
        Some(Self { print, tune: next()?.parse().ok()?, sound: u64::from_str_radix(next()?, 16).ok()? })
    }
}

/// What is to be measured.
pub struct Job {
    pub key: Key,
    pub song: Arc<Song>,
    pub mode: Mode,
    pub options: Options,
}

impl Job {
    /// None if the file is gone.
    pub fn new(l: &Loaded, mode: Mode, o: Options) -> Option<Self> {
        // Once through, with all voices. The rate and the quality make no difference one could hear in the loudness.
        let options = Options { rate: 48_000, quality: Quality::Live, subsong: l.tune, loops: 0, heard: Audible::ALL, ..o };
        let sound = format!("{} {options:?}", mode.name()).bytes().fold(0xcbf2_9ce4_8422_2325_u64, |s, b| (s ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
        Some(Self { key: Key { print: l.print?, tune: l.tune, sound }, song: l.song.clone(), mode, options })
    }
}

struct Measuring {
    key: Key,
    found: Arc<OnceLock<Option<Level>>>,
    _wanted: Arc<()>,
}

#[derive(Default)]
pub struct Levels {
    /// Nothing for those that cannot be measured, for example because they are silent.
    known: HashMap<Key, Option<Level>>,
    /// Whether they are written down.
    keep: bool,
    measuring: Option<Measuring>,
}

fn write(k: &Key, l: Level) -> String {
    format!("{} {:.2} {:.2}", k.write(), l.loud, l.peak)
}

fn read(line: &str) -> Option<(Key, Level)> {
    let mut parts = line.split_whitespace();
    let mut next = || parts.next();
    let key = Key::read(&mut next)?;
    let number = |s: &str| s.parse::<f32>().ok().filter(|v| (-200.0..=60.0).contains(v));
    Some((key, Level { loud: number(next()?)?, peak: number(next()?)? }))
}

impl Levels {
    pub fn load() -> Self {
        let text = preset::kept(KEPT).unwrap_or_default();
        let known: HashMap<_, _> = text.lines().filter_map(read).collect();
        // Those of another sound are of no use any more.
        if known.len() < text.lines().count() {
            let lines: String = known.iter().map(|(k, l)| write(k, *l) + "\n").collect();
            preset::keep(KEPT, &lines).ok();
        }
        Self { known: known.into_iter().map(|(k, l)| (k, Some(l))).collect(), keep: true, measuring: None }
    }

    /// What to multiply this song by. As long as it is not measured, `guess` tells what brings it to about -15.
    pub fn gain(&self, job: Option<&Job>, guess: f32) -> f32 {
        job.and_then(|j| *self.known.get(&j.key)?).map_or(guess * 10f32.powf((loudness::TARGET + 15.0) / 20.0), Level::gain)
    }

    /// Measures the first of these that is not known, one at a time. What is none of them any more is given up.
    pub fn work(&mut self, jobs: impl IntoIterator<Item = Job>) {
        let mut jobs: Vec<Job> = jobs.into_iter().collect();
        if let Some(m) = &self.measuring {
            if let Some(&l) = m.found.get() {
                self.known.insert(m.key, l);
                if let Some(l) = l.filter(|_| self.keep) {
                    // It is no loss worth a message if this cannot be written.
                    preset::add(KEPT, &write(&m.key, l)).ok();
                }
                self.measuring = None;
            } else if !jobs.iter().any(|j| j.key == m.key) {
                self.measuring = None;
            } else {
                return;
            }
        }
        jobs.retain(|j| !self.known.contains_key(&j.key));
        self.measuring = jobs.into_iter().next().map(|Job { key, song, mode, options }| {
            let (found, wanted) = (Arc::new(OnceLock::new()), Arc::new(()));
            let (to, weak) = (found.clone(), Arc::downgrade(&wanted));
            std::thread::spawn(move || {
                urgent::give_way();
                let l = guarded(|| loudness::level(&song, mode, &options, &|| weak.strong_count() > 0));
                let _ = to.set(l.ok().flatten());
            });
            Measuring { key, found, _wanted: wanted }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loading::Loading;
    use crate::playlist::Entry;
    use std::time::{Duration, Instant};

    fn song(name: &str) -> Loaded {
        Loading::files(vec![Entry { path: format!("{}/testdata/{name}", env!("CARGO_MANIFEST_DIR")).into(), tune: None }], |_| None, || {}).wait().loaded.unwrap()
    }

    #[test]
    fn a_song_is_measured_once_for_each_sound() {
        let (l, other) = (song("demo4.ml"), song("demo.ahx"));
        let job = |l: &Loaded, o: Options| Job::new(l, Mode::Original, Options { max_seconds: 5.0, ..o }).unwrap();
        let usual = Options::default();
        // What makes another sound is measured anew, and what does not is not.
        assert_ne!(job(&l, usual).key, job(&l, Options { width: 0.2, ..usual }).key);
        assert_ne!(job(&l, usual).key, job(&other, usual).key);
        assert_eq!(job(&l, usual).key, job(&l, Options { rate: 96_000, quality: Quality::Best, loops: 3, ..usual }).key);
        let mut all = Levels::default();
        let guess = all.gain(Some(&job(&l, usual)), 1.0);
        assert!((guess - 0.708).abs() < 0.001);
        // The song that plays and the one after it, for as long as it takes.
        let begun = Instant::now();
        while all.known.len() < 2 {
            assert!(begun.elapsed() < Duration::from_secs(60));
            all.work([job(&l, usual), job(&other, usual)]);
            std::thread::sleep(Duration::from_millis(5));
        }
        let level = all.known[&job(&l, usual).key].unwrap();
        assert_eq!(all.gain(Some(&job(&l, usual)), 1.0), level.gain());
        all.work([job(&l, usual)]);
        assert!(all.measuring.is_none());
        // One that nobody waits for any more is given up.
        all.work([job(&l, Options { width: 0.3, ..usual })]);
        all.work([]);
        assert!(all.measuring.is_none());
    }

    #[test]
    fn numbers_are_read_as_they_were_written() {
        let key = Key { print: Print { size: 1234, sum: u64::MAX - 5 }, tune: 3, sound: 77 };
        let l = Level { loud: -14.25, peak: 0.5 };
        assert_eq!(read(&write(&key, l)), Some((key, l)));
        for bad in ["", "0.1.0 5 5 5 5 5 5", SOUND, &format!("{SOUND} 1 2 3 4 NaN 0"), &format!("{SOUND} 1 2 3 4 -9000 0"), &format!("{SOUND} 1 2 3 4 5")] {
            assert_eq!(read(bad), None, "{bad}");
        }
    }
}
