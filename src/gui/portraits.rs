//! What whole songs measure, for the window about the song. It is done one after the other, only while somebody looks, and behind
//! everything else that the computer has to do.
use crate::even::{Job, Key};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use wavelodia::engine::{Mode, Options, loudness::Level, portrait::{Glimpse, PLACES, Portrait, portrait_seen}};
use wavelodia::preset;
use wavelodia::urgent::{self, Urgency};
use wavelodia::guarded;

/// So long nothing may be turned before it begins, or it would begin with each step of a knob.
const STILL: f64 = 1.0;
/// So many are at hand, for those who go back to a song or turn a knob back.
const KEPT: usize = 24;
/// Where they are written down, so that nobody has to wait for the same song twice, and how many of them at most. One takes one or two
/// kilobytes, and a song three of them.
const WRITTEN: (&str, usize) = ("measured", 3000);

/// What is heard at the moment while a song is measured. It is only worked out for those who look.
#[derive(Debug, Default)]
pub struct Seen {
    wanted: AtomicBool,
    last: Mutex<Option<Arc<Glimpse>>>,
}

impl Seen {
    pub fn last(&self) -> Option<Arc<Glimpse>> {
        self.wanted.store(true, Relaxed);
        self.last.lock().ok()?.clone()
    }

    fn show(&self, what: &dyn Fn() -> Glimpse) {
        if self.wanted.swap(false, Relaxed) {
            let g = Arc::new(what());
            if let Ok(mut last) = self.last.lock() {
                *last = Some(g);
            }
        }
    }
}

/// It is the same if it is about the same work.
impl PartialEq for Seen {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

struct Measuring {
    key: Key,
    seen: Arc<Seen>,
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

/// Numbers from -200 to 60 in steps of a tenth, two letters for each, and `oo` where there is none.
fn pack(all: impl Iterator<Item = Option<f32>>) -> String {
    let letter = |n: u16| char::from(b'0' + (n % 64) as u8);
    let packed: String = all.map(|v| v.map_or(64 * 64 - 1, |v| ((v.clamp(-200.0, 60.0) + 200.0) * 10.0).round() as u16)).flat_map(|n| [letter(n / 64), letter(n)]).collect();
    // Something has to stand there.
    if packed.is_empty() { "-".to_owned() } else { packed }
}

fn unpack(s: &str) -> Option<Vec<Option<f32>>> {
    if s == "-" {
        return Some(Vec::new());
    }
    let digits: Vec<u16> = s.bytes().map(|b| b.checked_sub(b'0').filter(|n| *n < 64).map(u16::from)).collect::<Option<_>>()?;
    let numbers = digits.chunks(2).map(|d| if let [a, b] = d { Some(a * 64 + b) } else { None }).collect::<Option<Vec<_>>>()?;
    numbers.into_iter().map(|n| match n {
        0..=2600 => Some(Some(f32::from(n) / 10.0 - 200.0)),
        4095 => Some(None),
        _ => None,
    }).collect()
}

/// What comes after the key in a line.
fn write(p: Option<&Portrait>) -> String {
    p.map_or("silent".to_owned(), |p| {
        let whole = |all: &[f32]| pack(all.iter().map(|v| Some(*v)));
        let alike = p.alike.map_or("-".to_owned(), |a| format!("{a:.3}"));
        format!("{:.2} {:.2} {alike} {} {} {}", p.level.loud, p.level.peak, whole(&p.strength), pack(p.width.iter().copied()), whole(&p.through))
    })
}

/// None if it is damaged.
fn read(s: &str) -> Option<Option<Portrait>> {
    if s == "silent" {
        return Some(None);
    }
    let parts: Vec<&str> = s.split(' ').collect();
    let [loud, peak, alike, strength, width, through] = parts[..] else { return None };
    let number = |s: &str| s.parse::<f32>().ok().filter(|v| (-200.0..=60.0).contains(v));
    let whole = |s: &str| unpack(s)?.into_iter().collect::<Option<Vec<f32>>>();
    let alike = if alike == "-" { None } else { Some(number(alike).filter(|a| a.abs() <= 1.0)?) };
    let p = Portrait { level: Level { loud: number(loud)?, peak: number(peak)? }, strength: whole(strength)?, width: unpack(width)?, alike, through: whole(through)? };
    (p.strength.len() == PLACES && p.width.len() == PLACES).then_some(Some(p))
}

/// Those of `text` that are of any use, and the lines that are left of it if some are not.
fn sorted_out(text: &str) -> (HashMap<Key, String>, Option<String>) {
    let mut lines: Vec<(Key, &str)> = text.lines().filter_map(|line| {
        let mut parts = line.splitn(6, ' ');
        let key = Key::read(|| parts.next())?;
        Some((key, parts.next()?))
    }).collect();
    // The newest are at the end.
    lines.drain(..lines.len().saturating_sub(WRITTEN.1));
    let left = (lines.len() < text.lines().count()).then(|| lines.iter().map(|(k, p)| format!("{} {p}\n", k.write())).collect());
    (lines.into_iter().map(|(k, p)| (k, p.to_owned())).collect(), left)
}

#[derive(Default)]
pub struct Portraits {
    /// Whether they are written down, and what was there before, as soon as anybody looks.
    keep: bool,
    written: Option<HashMap<Key, String>>,
    known: Vec<(Key, Option<Arc<Portrait>>)>,
    measuring: Option<Measuring>,
    /// What was asked for last, and since when.
    asked: (Vec<Key>, f64),
}

impl Portraits {
    pub fn kept() -> Self {
        Self { keep: true, ..Self::default() }
    }

    fn know(&mut self, key: Key, p: Option<Arc<Portrait>>) {
        self.known.push((key, p));
        if self.known.len() > KEPT {
            self.known.remove(0);
        }
    }

    /// Those that were measured another time.
    fn remember(&mut self, jobs: &[Job]) {
        if !self.keep || jobs.is_empty() {
            return;
        }
        let written = self.written.get_or_insert_with(|| {
            let (all, left) = sorted_out(&preset::kept(WRITTEN.0).unwrap_or_default());
            if let Some(left) = left {
                preset::keep(WRITTEN.0, &left).ok();
            }
            all
        });
        let missing = jobs.iter().filter(|j| !self.known.iter().any(|k| k.0 == j.key));
        let found: Vec<_> = missing.filter_map(|j| Some((j.key, read(written.get(&j.key)?)?))).collect();
        found.into_iter().for_each(|(key, p)| self.know(key, p.map(Arc::new)));
    }

    pub fn of(&self, job: &Job) -> Found {
        if let Some((_, p)) = self.known.iter().find(|k| k.0 == job.key) {
            return Found::All(p.clone());
        }
        self.measuring.as_ref().filter(|m| m.key == job.key).map_or(Found::Nothing, |m| Found::So(f64::from(m.at.load(Relaxed)) / 1000.0))
    }

    /// What is heard in the work that goes on.
    pub fn seen(&self) -> Option<Arc<Seen>> {
        self.measuring.as_ref().map(|m| m.seen.clone())
    }

    /// Whether something that was asked for is not known yet.
    pub fn busy(&self) -> bool {
        self.asked.0.iter().any(|key| !self.known.iter().any(|k| k.0 == *key))
    }

    /// Measures the first of these that is not known. What is none of them any more is given up. While the music `waits` for the
    /// computer, so does this.
    pub fn work(&mut self, jobs: Vec<Job>, waits: bool, now: f64) {
        self.remember(&jobs);
        if let Some(m) = &self.measuring {
            m.waits.store(waits, Relaxed);
            if let Some(p) = m.found.get().cloned() {
                let key = m.key;
                self.measuring = None;
                if let Some(written) = &mut self.written {
                    let line = write(p.as_deref());
                    // It is no loss worth a message if this cannot be written.
                    preset::add(WRITTEN.0, &format!("{} {line}\n", key.write())).ok();
                    written.insert(key, line);
                }
                self.know(key, p);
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
    let seen = Arc::new(Seen::default());
    let shown = seen.clone();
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
        let p = guarded(|| portrait_seen(&song, mode, &options, &goes_on, &|what| shown.show(what))).ok().flatten();
        if wanted() {
            let _ = to.set(p.map(Arc::new));
        }
    });
    Measuring { key, seen, found, at, waits, _wanted: wanted }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavelodia::engine::portrait::portrait;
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
            fresh_hiss: true, full_tails: true, full_peaks: true, rebuilt: true, fuller: true, voices: true, both_sides: true, tone: [2.0; 5], level: 1.7, edge: [9000.0, 12.0],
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

    /// What was measured is the same the next time, as fine as anybody can see it, and what is damaged is measured again.
    #[test]
    fn what_was_measured_is_written_down() {
        let l = song("demo.s3m");
        let job = |mode| Job::new(&l, mode, Options { max_seconds: 4.0, ..Options::default() }).unwrap();
        let (a, b) = (job(Mode::Original), job(Mode::Clean));
        let p = portrait(&a.song, a.mode, &a.options, &|_| true).unwrap();
        let line = |k: &Key, p: Option<&Portrait>| format!("{} {}\n", k.write(), write(p));
        let text = line(&a.key, Some(&p)) + &line(&b.key, None);
        let (all, left) = sorted_out(&text);
        assert!(all.len() == 2 && left.is_none() && read(&all[&b.key]) == Some(None));
        let q = read(&all[&a.key]).unwrap().unwrap();
        let near = |a: &[f32], b: &[f32]| a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.051);
        assert!(near(&p.strength, &q.strength) && near(&p.through, &q.through) && near(&[p.level.loud, p.level.peak, p.alike.unwrap()], &[q.level.loud, q.level.peak, q.alike.unwrap()]));
        assert!(p.width.iter().zip(&q.width).all(|(a, b)| a.zip(*b).map_or(a.is_none() && b.is_none(), |(a, b)| (a - b).abs() < 0.051)));
        assert_eq!(write(Some(&q)), write(Some(&p)));
        // Every number that can be there, and none.
        for v in (0..=2600).map(|n| Some(n as f32 / 10.0 - 200.0)).chain([None]) {
            assert!(unpack(&pack([v].into_iter())).unwrap()[0].is_none_or(|w| (w - v.unwrap()).abs() < 0.01) && unpack(&pack([v].into_iter())).unwrap()[0].is_some() == v.is_some());
        }
        assert_eq!(unpack(&pack([].into_iter())), Some(Vec::new()));
        // A song of four minutes takes less than two kilobytes.
        let long = Portrait { through: vec![-20.0; 480], ..p.clone() };
        assert!(line(&a.key, Some(&long)).len() < 2000);
        let written = write(Some(&p));
        for cut in 0..written.len() {
            assert!(!written.is_char_boundary(cut) || read(&written[..cut]).is_none_or(|p| p.is_some()));
        }
        for bad in ["", "-", "a b c d e f", "1 2 3 4 5 6", &written.replace(' ', "  "), &written.replacen('-', "~", 1)] {
            assert!(read(bad).is_none(), "{bad}");
        }
        // Those of another sound go, and the oldest of too many.
        let (all, left) = sorted_out(&format!("0 1 2 3 4 silent\n\nnonsense\n{text}"));
        assert!(all.len() == 2 && left == Some(text));
        let many: String = (0..WRITTEN.1 + 5).map(|n| line(&Job::new(&l, Mode::Clean, Options { max_seconds: n as f64, ..Options::default() }).unwrap().key, None)).collect();
        let (all, left) = sorted_out(&many);
        assert!(all.len() == WRITTEN.1 && many.ends_with(&left.unwrap()));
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
