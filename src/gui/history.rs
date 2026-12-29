//! What was played when, how often, and which parts of a song one goes back to. It is all in one file on this computer.
use crate::favourites::Print;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{SystemTime, UNIX_EPOCH};
use wavelodia::preset;

const KEPT: &str = "history";
/// A song is looked at in so many parts, whatever its length.
pub const PARTS: usize = 100;
/// Less than this is no more than passing by, and is not written down unless it is enough.
const LEAST: f64 = 10.0;
/// Whoever stayed so long may want to come back to it.
const NOTICED: f64 = 2.0;
/// A jump further than this goes to something. The arrow keys only go 5 seconds.
const LEAP: f64 = 6.0;
/// Who stays so long where he jumped to meant this place, and it goes on for so long.
const STAYS: f64 = 3.0;
const PLACE: f64 = 20.0;
const DAY: i64 = 86_400;

/// How much of a song has to be heard: so many seconds or so much of it, whichever comes first. Nothing means that this does not count.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Enough {
    pub seconds: f32,
    pub percent: f32,
}

impl Default for Enough {
    fn default() -> Self {
        Self { seconds: 30.0, percent: 25.0 }
    }
}

impl Enough {
    /// So many seconds of a song of that length. The last notes may be missing from one that was heard to its end.
    fn of(self, length: f64) -> f64 {
        [f64::from(self.seconds), f64::from(self.percent) / 100.0 * length].into_iter().filter(|s| *s > 0.0).fold(length * 0.95, f64::min)
    }
}

/// One time that a song was played.
#[derive(Clone, Debug, PartialEq)]
pub struct Play {
    /// Seconds since 1970, in Greenwich.
    pub begun: i64,
    pub print: Print,
    pub tune: usize,
    /// How many seconds of it were heard, however often each was.
    pub heard: f64,
    pub seconds: f64,
    /// How often each part was heard, and one more where somebody jumped to it. No more than 9.
    pub parts: [u8; PARTS],
    pub path: PathBuf,
}

impl Play {
    /// Nothing if its name cannot be in a line of text.
    fn write(&self) -> Option<String> {
        let path = self.path.to_str().filter(|p| !p.contains(['\n', '\r']))?;
        let (day, s) = (self.begun.div_euclid(DAY), self.begun.rem_euclid(DAY));
        let (y, m, d) = date(day);
        let parts: String = self.parts.iter().map(|p| char::from(b'0' + p.min(&9))).collect();
        Some(format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z {} {:016x}#{} {:.1} {:.0} {parts} {path}\n", s / 3600, s / 60 % 60, s % 60, self.print.size, self.print.sum, self.tune + 1, self.heard, self.seconds))
    }

    fn read(line: &str) -> Option<Self> {
        let mut words = line.splitn(7, ' ');
        let mut word = || words.next();
        let begun = moment(word()?)?;
        let size = word()?.parse().ok()?;
        let (sum, tune) = word()?.split_once('#')?;
        let print = Print { size, sum: u64::from_str_radix(sum, 16).ok()? };
        let (tune, heard, seconds) = (tune.parse::<usize>().ok()?.checked_sub(1)?, word()?, word()?.parse().ok().filter(|s: &f64| s.is_finite())?);
        let mut parts = [0; PARTS];
        parts.iter_mut().zip(word()?.bytes()).for_each(|(p, b)| *p = b.saturating_sub(b'0').min(9));
        // Up to version 0.7.0 it only said whether that was half of the song or four minutes.
        let about = parts.iter().filter(|p| **p > 0).count() as f64 / PARTS as f64 * seconds;
        let heard = match heard {
            "yes" => about.max((seconds / 2.0).min(240.0)),
            "no" => about,
            h => h.parse().ok().filter(|h: &f64| h.is_finite())?,
        };
        Some(Self { begun, print, tune, heard, seconds, parts, path: word()?.into() })
    }
}

/// How much of a song has been heard since it began.
#[derive(Clone)]
pub struct Listening {
    begun: i64,
    path: PathBuf,
    tune: usize,
    seconds: f64,
    /// Where it was the last time somebody asked.
    at: Option<f64>,
    /// Seconds in each part.
    heard: Vec<f64>,
    sought: Vec<u8>,
    /// Whether it was played before this, right through.
    again: bool,
    /// Where somebody jumped to, and how much of that has been taken as meant.
    landing: Option<(f64, usize)>,
}

impl Listening {
    pub fn new(path: &Path, tune: usize, seconds: f64) -> Self {
        let begun = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
        Self { begun, path: path.into(), tune, seconds: seconds.max(0.1), at: None, heard: vec![0.0; PARTS], sought: vec![0; PARTS], again: false, landing: None }
    }

    /// The same song once more.
    pub fn again(&self) -> Self {
        Self { again: true, ..Self::new(&self.path, self.tune, self.seconds) }
    }

    fn part(&self, at: f64) -> usize {
        ((at / self.seconds * PARTS as f64) as usize).min(PARTS - 1)
    }

    /// Somebody goes to another place.
    pub fn jump(&mut self, to: f64) {
        self.landing = self.at.filter(|at| (to - at).abs() > LEAP).map(|_| (to, self.part(to)));
        self.at = Some(to);
    }

    /// It has come this far by itself. True if it has begun from the start again, and this belongs to the next time.
    pub fn hear(&mut self, at: f64) -> bool {
        let Some(from) = self.at.replace(at) else { return false };
        if at < from {
            return at + 1.0 < from;
        }
        // The window may have been asleep in between.
        let width = self.seconds / PARTS as f64;
        for i in self.part(from)..=self.part(at) {
            let (start, end) = (i as f64 * width, (i + 1) as f64 * width);
            self.heard[i] += (at.min(end) - from.max(start)).max(0.0);
        }
        if let Some((place, done)) = self.landing.filter(|l| at - l.0 >= STAYS) {
            let end = self.part(at.min(place + PLACE)) + 1;
            self.sought[done.min(end)..end].iter_mut().for_each(|s| *s += 1);
            self.landing = Some((place, end)).filter(|_| at < place + PLACE);
        }
        false
    }

    /// How many seconds of the song, however often each was heard.
    fn different(&self) -> f64 {
        self.heard.iter().map(|h| h.min(self.seconds / PARTS as f64)).sum()
    }

    /// Whether it was more than a click on the wrong song.
    pub fn noticed(&self) -> bool {
        self.again || self.heard.iter().sum::<f64>() >= NOTICED
    }

    /// Whether it is worth writing down.
    pub fn matters(&self, enough: Enough) -> bool {
        self.different() >= enough.of(self.seconds) || self.heard.iter().sum::<f64>() >= LEAST
    }

    pub fn parts(&self) -> [u8; PARTS] {
        let width = self.seconds / PARTS as f64;
        std::array::from_fn(|i| ((self.heard[i] / width).round().min(9.0) as u8).saturating_add(self.sought[i]).min(9))
    }

    fn play(&self, print: Print) -> Play {
        Play { begun: self.begun, print, tune: self.tune, heard: (self.different() * 10.0).round() / 10.0, seconds: self.seconds, parts: self.parts(), path: self.path.clone() }
    }
}

/// How warm each part is: only what was heard more than once at a time or jumped to counts. Otherwise the beginning would
/// always win, for that is what one hears of every song.
pub fn warmth(sum: &mut [f32; PARTS], parts: &[u8; PARTS]) {
    sum.iter_mut().zip(parts).for_each(|(s, p)| *s += f32::from(p.saturating_sub(1)));
}

/// By how long the files are: what they are called, and which songs they are.
pub type Names = HashMap<u64, Vec<(String, Print)>>;

#[derive(Default)]
pub struct History {
    /// The oldest first.
    pub plays: Vec<Play>,
    of: HashMap<Print, Vec<usize>>,
    pub enough: Enough,
}

impl History {
    pub fn load() -> Self {
        preset::kept(KEPT).map(|t| Self::read(&t)).unwrap_or_default()
    }

    fn read(text: &str) -> Self {
        let mut all = Self::default();
        text.lines().filter_map(Play::read).for_each(|p| all.add(p));
        all
    }

    pub fn add(&mut self, p: Play) {
        self.of.entry(p.print).or_default().push(self.plays.len());
        self.plays.push(p);
    }

    fn all(&self, p: Print) -> impl Iterator<Item = &Play> {
        self.of.get(&p).into_iter().flatten().map(|i| &self.plays[*i])
    }

    pub fn names(&self) -> Names {
        let mut names = Names::new();
        self.plays.iter().for_each(|p| name(&mut names, p));
        names
    }

    /// Whether enough was heard that time to count.
    pub fn counts(&self, p: &Play) -> bool {
        // It is written down with one decimal.
        p.heard + 0.05 >= self.enough.of(p.seconds)
    }

    /// The days on which enough of it was heard to count, one for each time.
    pub fn days(&self, p: Print) -> Vec<i64> {
        self.all(p).filter(|p| self.counts(p)).map(|p| local(p.begun).div_euclid(DAY)).collect()
    }

    pub fn warm(&self, p: Print, tune: usize) -> [f32; PARTS] {
        let mut sum = [0.0; PARTS];
        self.all(p).filter(|p| p.tune == tune).for_each(|p| warmth(&mut sum, &p.parts));
        sum
    }
}

/// So that a song that was played is known by its name and length, and need not be read again.
pub fn name(names: &mut Names, p: &Play) {
    let Some(name) = p.path.file_name().map(|n| n.to_string_lossy().to_lowercase()) else { return };
    let all = names.entry(p.print.size).or_default();
    all.retain(|(n, _)| *n != name);
    all.push((name, p.print));
}

/// Writes down what was heard, beside the window. When it is dropped, all is written.
pub struct Historian {
    ended: Option<mpsc::Sender<(Listening, Option<Print>)>>,
    pub news: mpsc::Receiver<Play>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Historian {
    /// Without `keep` nothing is written, but it is told all the same.
    pub fn new(keep: bool) -> Self {
        let ((ended, new), (tell, news)) = (mpsc::channel::<(Listening, Option<Print>)>(), mpsc::channel());
        let thread = std::thread::spawn(move || {
            for (l, print) in new {
                // Songs may be gone by now, and it is no loss worth a message if something cannot be written.
                let Some(play) = print.or_else(|| Print::of(&l.path).ok()).map(|p| l.play(p)) else { continue };
                if let Some(line) = play.write().filter(|_| keep) {
                    preset::add(KEPT, &line).ok();
                }
                tell.send(play).ok();
            }
        });
        Self { ended: Some(ended), news, thread: Some(thread) }
    }

    pub fn write(&self, l: Listening, print: Option<Print>) {
        if let Some(s) = &self.ended {
            s.send((l, print)).ok();
        }
    }
}

impl Drop for Historian {
    fn drop(&mut self) {
        self.ended = None;
        if let Some(t) = self.thread.take() {
            t.join().ok();
        }
    }
}

/// Year, month and day of a day since 1970.
pub fn date(day: i64) -> (i64, u32, u32) {
    // Years begin in March here, so that the odd day comes last. An era is 400 years.
    let z = day + 719_468;
    let (era, of_era) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let m = (5 * of_year + 2) / 153;
    let month = if m < 10 { m + 3 } else { m - 9 };
    (year + era * 400 + i64::from(month <= 2), month as u32, (of_year - (153 * m + 2) / 5 + 1) as u32)
}

fn day_of(y: i64, m: i64, d: i64) -> i64 {
    let y = y - i64::from(m <= 2);
    let (era, of_era) = (y.div_euclid(400), y.rem_euclid(400));
    let of_year = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
}

/// The seconds since 1970 of `2026-12-28T01:15:07Z`.
fn moment(text: &str) -> Option<i64> {
    let (day, time) = text.strip_suffix('Z')?.split_once('T')?;
    let three = |t: &str, by| -> Option<[i64; 3]> { t.split(by).map(|n| n.parse().ok()).collect::<Option<Vec<i64>>>()?.try_into().ok() };
    let ([y, m, d], [h, min, s]) = (three(day, '-')?, three(time, ':')?);
    let fits = (1..=9999).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d) && (0..24).contains(&h) && (0..60).contains(&min) && (0..61).contains(&s);
    fits.then(|| day_of(y, m, d) * DAY + h * 3600 + min * 60 + s)
}

/// What clocks here showed then, also as seconds since 1970. In summer that was an hour more.
#[cfg(windows)]
pub fn local(utc: i64) -> i64 {
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Time {
        year: u16,
        month: u16,
        weekday: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milli: u16,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SystemTimeToTzSpecificLocalTime(zone: *const std::ffi::c_void, utc: *const Time, local: *mut Time) -> i32;
    }
    let ((y, m, d), s) = (date(utc.div_euclid(DAY)), utc.rem_euclid(DAY));
    let there = Time { year: y.clamp(1601, 9999) as u16, month: m as u16, day: d as u16, hour: (s / 3600) as u16, minute: (s / 60 % 60) as u16, second: (s % 60) as u16, ..Time::default() };
    let mut here = Time::default();
    // SAFETY: both are as long as Windows expects, and no zone means the one that is set.
    if unsafe { SystemTimeToTzSpecificLocalTime(std::ptr::null(), &there, &mut here) } == 0 {
        return utc;
    }
    day_of(here.year.into(), here.month.into(), here.day.into()) * DAY + i64::from(here.hour) * 3600 + i64::from(here.minute) * 60 + i64::from(here.second)
}

#[cfg(target_os = "linux")]
pub fn local(utc: i64) -> i64 {
    use std::ffi::{c_char, c_int, c_long};
    #[repr(C)]
    struct Time {
        parts: [c_int; 9],
        east: c_long,
        zone: *const c_char,
    }
    unsafe extern "C" {
        fn localtime_r(time: *const c_long, out: *mut Time) -> *mut Time;
    }
    let mut here = Time { parts: [0; 9], east: 0, zone: std::ptr::null() };
    // SAFETY: this is `struct tm` as the C library has it on Linux, and it is only written to here.
    let known = c_long::try_from(utc).is_ok_and(|t| !unsafe { localtime_r(&t, &mut here) }.is_null());
    if known { utc + i64::from(here.east) } else { utc }
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn local(utc: i64) -> i64 {
    utc
}

pub fn today() -> i64 {
    local(SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)).div_euclid(DAY)
}

/// "Monday 28 December 2026"
pub fn day_text(day: i64) -> String {
    const DAYS: [&str; 7] = ["Thursday", "Friday", "Saturday", "Sunday", "Monday", "Tuesday", "Wednesday"];
    const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    let (y, m, d) = date(day);
    format!("{} {d} {} {y}", DAYS[day.rem_euclid(7) as usize], MONTHS[m as usize - 1])
}

/// The day on which it was played here, and what the clock showed.
pub fn when(begun: i64) -> (i64, String) {
    let here = local(begun);
    let s = here.rem_euclid(DAY);
    (here.div_euclid(DAY), format!("{:02}:{:02}", s / 3600, s / 60 % 60))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(seconds: f64) -> Listening {
        let mut l = Listening::new(Path::new("a song.mod"), 1, seconds);
        l.jump(0.0);
        l
    }

    /// As the window asks, many times a second.
    fn run(l: &mut Listening, from: f64, to: f64) {
        let mut at = from;
        while at < to {
            at = (at + 0.016).min(to);
            assert!(!l.hear(at));
        }
    }

    #[test]
    fn enough_is_what_somebody_chose() {
        let of = |seconds, percent, length| Enough { seconds, percent }.of(length);
        assert_eq!([Enough::default().of(100.0), Enough::default().of(3600.0)], [25.0, 30.0]);
        assert_eq!([of(30.0, 0.0, 200.0), of(0.0, 50.0, 200.0), of(0.0, 0.0, 200.0), of(30.0, 100.0, 10.0)], [30.0, 100.0, 190.0, 9.5]);
        // As it was before anybody could choose.
        let half = Enough { seconds: 240.0, percent: 50.0 };
        let whole = |l: &Listening| l.different() >= half.of(l.seconds);
        let mut l = song(200.0);
        run(&mut l, 0.0, 9.0);
        assert!(!l.matters(half) && l.noticed() && l.again().noticed() && !song(200.0).noticed());
        run(&mut l, 9.0, 60.0);
        assert!(l.matters(half) && !whole(&l));
        // The same once more is nothing new.
        l.jump(0.0);
        run(&mut l, 0.0, 60.0);
        assert!(!whole(&l) && (l.different() - 60.0).abs() < 0.1);
        // To jump over something is not to hear it, but all that is heard counts, wherever it is.
        l.jump(150.0);
        assert!(!whole(&l));
        run(&mut l, 150.0, 191.0);
        assert!(whole(&l));
        let mut long = song(3600.0);
        run(&mut long, 0.0, 239.0);
        assert!(!whole(&long));
        run(&mut long, 239.0, 241.0);
        assert!(whole(&long));
        // The window was asleep, and the song went on.
        let mut away = song(200.0);
        assert!(!away.hear(120.0) && whole(&away));
        // A very short one is over before that.
        let mut short = song(4.0);
        run(&mut short, 0.0, 4.0);
        assert!(whole(&short) && short.matters(half));
        // It goes round.
        assert!(short.hear(0.1));
    }

    #[test]
    fn what_one_goes_back_to_is_warm_and_the_beginning_is_not() {
        let mut l = song(100.0);
        run(&mut l, 0.0, 50.0);
        let mut sum = [0.0; PARTS];
        warmth(&mut sum, &l.parts());
        assert_eq!(sum, [0.0; PARTS]);
        // Back to what was good, two times.
        for _ in 0..2 {
            l.jump(40.0);
            run(&mut l, 40.0, 50.0);
        }
        // Only on the way to somewhere else.
        l.jump(90.0);
        run(&mut l, 90.0, 91.0);
        l.jump(70.0);
        run(&mut l, 70.0, 95.0);
        warmth(&mut sum, &l.parts());
        assert_eq!([sum[10], sum[39], sum[45], sum[60], sum[75], sum[93]], [0.0, 0.0, 4.0, 0.0, 1.0, 0.0]);
        // The arrow keys go a few seconds back, and then that much is heard twice.
        let mut l = song(100.0);
        run(&mut l, 0.0, 30.0);
        l.jump(25.0);
        run(&mut l, 25.0, 35.0);
        assert_eq!([20, 27, 33].map(|i| l.parts()[i]), [1, 2, 1]);
    }

    #[test]
    fn what_is_written_down_is_read_again() {
        let mut l = song(120.0);
        run(&mut l, 0.0, 100.0);
        let print = Print { size: 1234, sum: 0xabc };
        let play = Play { begun: 1_798_420_507, path: "D:/two  words/æ song.mod".into(), ..l.play(print) };
        let line = play.write().unwrap();
        assert!(line.starts_with("2026-12-28T01:15:07Z 1234 0000000000000abc#2 100.0 120 1111"), "{line}");
        assert_eq!(Play::read(line.trim_end()), Some(play.clone()));
        assert_eq!(Play { path: "a\nb".into(), ..play.clone() }.write(), None);
        for bad in ["", " ", "x", "2026-13-28T01:15:07Z 1 2#1 yes 1 1 a", "2026-12-28T01:15:07Z 1 2#0 yes 1 1 a", "2026-12-28T01:15:07Z 1 2#1 yes NaN 1 a", "2026-12-28T01:15:07Z 1 2#1 NaN 100 1 a", "2026-12-28T01:15:07Z 1 2#1 maybe 100 1 a", "2026-12-28T01:15:07Z 1 2#1 yes 1 1"] {
            assert_eq!(Play::read(bad), None, "{bad}");
        }
        let h = History::read(&format!("{line}nonsense\n{}{}", Play { tune: 0, ..play.clone() }.write().unwrap(), Play { heard: 5.0, parts: [3; PARTS], ..play.clone() }.write().unwrap()));
        assert_eq!((h.plays.len(), h.days(print).len(), h.days(Print { size: 1, sum: 1 }).len()), (3, 2, 0));
        // What older programs wrote: two parts of 100 were heard, and then half of it.
        for (said, heard) in [("no", 4.0), ("yes", 100.0)] {
            assert_eq!(Play::read(&format!("2026-12-28T01:15:07Z 1 2#1 {said} 200 11{:098} a", 0)).unwrap().heard, heard);
        }
        assert_eq!((h.warm(print, 1)[5], h.warm(print, 0)[5]), (2.0, 0.0));
        assert_eq!(h.names()[&1234], [("æ song.mod".to_owned(), print)]);
    }

    #[test]
    fn days_are_right() {
        for (day, is) in [(0, (1970, 1, 1)), (-1, (1969, 12, 31)), (11_016, (2000, 2, 29)), (11_017, (2000, 3, 1)), (20_815, (2026, 12, 28)), (47_540, (2100, 2, 28)), (47_541, (2100, 3, 1))] {
            assert_eq!((date(day), day_of(is.0, is.1.into(), is.2.into())), (is, day));
        }
        assert!((-800_000..800_000).step_by(37).all(|d| { let (y, m, n) = date(d); day_of(y, m.into(), n.into()) == d }));
        assert_eq!(day_text(20_815), "Monday 28 December 2026");
        // Wherever this runs, the clock is within a day of Greenwich, and on a quarter of an hour.
        for utc in [0, 1_782_000_000, 1_798_420_507] {
            let by = local(utc) - utc;
            assert!(by.abs() <= 14 * 3600 && by % 900 == 0, "{by}");
        }
    }
}
