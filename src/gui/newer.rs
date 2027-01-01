//! Looks once a day whether a newer version has come out. Only its number is fetched.
use crate::text;
use eframe::egui;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use wavelodia::preset;

const OWN: &str = env!("CARGO_PKG_VERSION");
const FILE: &str = "newest";
const HOUR: u64 = 3600;
const DAY: u64 = 24 * HOUR;

/// What is known about it, in seconds since 1970.
#[derive(Debug, Clone, Default, PartialEq)]
struct Known {
    newest: Option<String>,
    /// When GitHub last answered.
    answered: Option<u64>,
    /// When it last did not.
    failed: Option<u64>,
    asking: bool,
}

/// What there is to tell.
#[derive(Debug, Clone, PartialEq)]
pub enum News {
    Unknown,
    Asking,
    Failed,
    /// This is the newest.
    None,
    /// This is newer than the last release, which is that one.
    Ahead(String),
    Out(String),
}

pub struct Newer {
    /// Whether it looks by itself.
    pub daily: bool,
    wanted: Arc<AtomicBool>,
    known: Arc<Mutex<Known>>,
}

impl Default for Newer {
    fn default() -> Self {
        Self { daily: true, wanted: Arc::default(), known: Arc::default() }
    }
}

impl Newer {
    /// Looks now and then whether a day has gone by, for as long as the program runs: some let it run for weeks. It goes by the
    /// clock on the wall, for a computer that sleeps counts no time.
    pub fn begin(&self, ctx: &egui::Context) {
        if let (Ok(mut known), Ok(text)) = (self.known.lock(), preset::kept(FILE)) {
            *known = read(&text);
        }
        let (wanted, known, ctx) = (self.wanted.clone(), self.known.clone(), ctx.clone());
        std::thread::spawn(move || {
            // The first song comes first.
            std::thread::sleep(Duration::from_secs(5));
            loop {
                let due = known.lock().is_ok_and(|k| k.due(now()));
                if due && wanted.load(Ordering::Relaxed) {
                    ask(&known, &ctx);
                }
                std::thread::sleep(Duration::from_secs(60));
            }
        });
    }

    /// The thread has to know what was chosen in the settings.
    pub fn follow(&self) {
        self.wanted.store(self.daily, Ordering::Relaxed);
    }

    /// Somebody wants to know now.
    pub fn look(&self, ctx: &egui::Context) {
        let (known, ctx) = (self.known.clone(), ctx.clone());
        std::thread::spawn(move || ask(&known, &ctx));
    }

    pub fn news(&self) -> News {
        self.known.lock().map_or(News::Unknown, |k| k.news(OWN, now()))
    }

    /// To see how it looks.
    pub fn pretend(&self, newest: String) {
        if let Ok(mut k) = self.known.lock() {
            *k = Known { newest: Some(newest), answered: Some(now()), ..Known::default() };
        }
    }
}

/// Where the newest one is told about and can be fetched.
pub fn page() -> String {
    format!("{}/releases/latest", text::HOME)
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl Known {
    fn due(&self, now: u64) -> bool {
        // A clock that was wrong may have left a time that is still to come.
        let over = |since: Option<u64>, long| since.is_none_or(|s| s > now || now - s >= long);
        !self.asking && over(self.answered, DAY) && over(self.failed, HOUR)
    }

    fn news(&self, own: &str, now: u64) -> News {
        // An old answer may still tell that there is a newer one, but not that there is none.
        let fresh = self.answered.is_some_and(|a| a <= now && now - a < 2 * DAY);
        match &self.newest {
            Some(n) if above(n, own) => News::Out(n.clone()),
            _ if self.asking => News::Asking,
            _ if self.failed.is_some() => News::Failed,
            Some(n) if fresh && above(own, n) => News::Ahead(n.clone()),
            Some(_) if fresh => News::None,
            _ => News::Unknown,
        }
    }
}

fn ask(known: &Mutex<Known>, ctx: &egui::Context) {
    match known.lock() {
        Ok(mut k) if !k.asking => k.asking = true,
        _ => return,
    }
    ctx.request_repaint();
    let newest = fetch();
    let Ok(mut k) = known.lock() else { return };
    k.asking = false;
    if newest.is_some() {
        (k.newest, k.answered, k.failed) = (newest, Some(now()), None);
        preset::keep(FILE, &write(&k)).ok();
    } else {
        k.failed = Some(now());
    }
    drop(k);
    ctx.request_repaint();
}

/// GitHub sends whoever asks for the latest release on to the page of that one, and its address ends with the number. Trial
/// versions are not counted. curl comes with Windows and macOS, and nearly every Linux has it, so the program needs
/// no library for this.
fn fetch() -> Option<String> {
    let windows = std::env::var_os("SystemRoot").map(|r| std::path::Path::new(&r).join("System32\\curl.exe")).filter(|p| cfg!(windows) && p.is_file());
    let mut curl = Command::new(windows.unwrap_or_else(|| "curl".into()));
    curl.args(["-q", "--silent", "--head", "--location", "--max-redirs", "5", "--proto", "=https", "--max-time", "20", "--write-out", "\\n%{http_code} %{url_effective}"]);
    curl.arg(page()).stdin(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        // Or a black window comes up for a moment.
        const NO_WINDOW: u32 = 0x0800_0000;
        std::os::windows::process::CommandExt::creation_flags(&mut curl, NO_WINDOW);
    }
    let out = curl.output().ok().filter(|o| o.status.success())?;
    number(String::from_utf8_lossy(&out.stdout).lines().last()?)
}

/// The number in what curl wrote last.
fn number(line: &str) -> Option<String> {
    let place = line.strip_prefix("200 https://github.com/")?;
    let number = place.split_once("/releases/tag/v")?.1;
    (number.len() < 30 && parts(number).is_some()).then(|| number.to_owned())
}

/// The three numbers, and whether it is the finished one and no trial.
fn parts(version: &str) -> Option<([u32; 3], bool)> {
    let (numbers, trial) = version.split_once('-').map_or((version, None), |(n, t)| (n, Some(t)));
    let mut all = numbers.split('.').map(|n| n.parse().ok());
    let three = [all.next()??, all.next()??, all.next()??];
    let plain = |t: &str| !t.is_empty() && t.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
    (all.next().is_none() && trial.is_none_or(plain)).then_some((three, trial.is_none()))
}

/// Whether `a` came after `b`. Of two trials of the same version it does not tell.
fn above(a: &str, b: &str) -> bool {
    parts(a).zip(parts(b)).is_some_and(|(a, b)| a > b)
}

fn write(k: &Known) -> String {
    format!("version = {}\nasked = {}\n", k.newest.as_deref().unwrap_or_default(), k.answered.unwrap_or_default())
}

fn read(text: &str) -> Known {
    let value = |key: &str| text.lines().filter_map(|l| l.split_once('=')).find(|(k, _)| k.trim() == key).map(|(_, v)| v.trim());
    let newest = value("version").filter(|v| parts(v).is_some()).map(str::to_owned);
    Known { answered: value("asked").and_then(|v| v.parse().ok()).filter(|_| newest.is_some()), newest, ..Known::default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_later_number_is_newer() {
        for (a, b) in [("1.0.1", "1.0.0"), ("1.10.0", "1.9.9"), ("2.0.0", "1.99.99"), ("1.0.0", "1.0.0-rc.1"), ("1.0.0-rc.1", "0.9.0")] {
            assert!(above(a, b) && !above(b, a), "{a} {b}");
        }
        for odd in ["", "1", "1.0", "1.0.0.0", "1.0.x", "1.0.0-", "1.0.0-<b>", "-1.0.0"] {
            assert!(!above(odd, "0.1.0") && !above("0.1.0", odd), "{odd}");
        }
        assert!(parts(OWN).is_some() && !above(OWN, OWN));
    }

    #[test]
    fn only_the_page_of_a_release_has_a_number() {
        assert_eq!(number("200 https://github.com/bent-rasmussen/Wavelodia/releases/tag/v0.9.0").as_deref(), Some("0.9.0"));
        // Without any release, from a page to sign in to a network, and from somewhere else.
        for line in ["", "200 https://github.com/bent-rasmussen/Wavelodia/releases", "404 https://github.com/a/b/releases/tag/v1.0.0", "200 https://hotel.example/releases/tag/v9.0.0", "200 https://github.com/a/b/releases/tag/v9", "000 https://github.com/a/b/releases/latest"] {
            assert_eq!(number(line), None, "{line}");
        }
    }

    #[test]
    fn it_asks_once_a_day_however_long_the_program_runs() {
        let mut k = Known::default();
        assert!(k.due(1000 * DAY));
        k.answered = Some(1000 * DAY);
        let asks: Vec<u64> = (0..5 * 24 * 60).map(|minute| 1000 * DAY + minute * 60).filter(|&t| k.due(t) && { k.answered = Some(t); true }).collect();
        assert_eq!(asks, [1001, 1002, 1003, 1004].map(|d| d * DAY));
        // After a time without a network it tries again each hour, and a clock that was put back stops nothing.
        k.failed = Some(1010 * DAY);
        assert!(!k.due(1010 * DAY + HOUR - 1) && k.due(1010 * DAY + HOUR));
        assert!(Known { answered: Some(3000 * DAY), ..Known::default() }.due(1000 * DAY));
        assert!(!Known { asking: true, ..Known::default() }.due(1000 * DAY));
    }

    #[test]
    fn it_tells_what_it_knows() {
        let day = 1000 * DAY;
        let k = |newest: &str| Known { newest: Some(newest.into()), answered: Some(day), ..Known::default() };
        assert_eq!(k("1.1.0").news("1.0.0", day + 30 * DAY), News::Out("1.1.0".into()));
        assert_eq!((k("1.0.0").news("1.0.0", day), k("1.0.0").news("1.0.0", day + 30 * DAY)), (News::None, News::Unknown));
        assert_eq!(k("0.9.0").news("1.0.0-rc.1", day), News::Ahead("0.9.0".into()));
        assert_eq!(Known { failed: Some(day), ..k("1.0.0") }.news("1.0.0", day), News::Failed);
        assert_eq!(Known { asking: true, failed: Some(day), ..Known::default() }.news("1.0.0", day), News::Asking);
        assert_eq!(Known::default().news("1.0.0", day), News::Unknown);
    }

    #[test]
    fn it_is_known_the_next_time() {
        let k = Known { newest: Some("1.2.3".into()), answered: Some(77), ..Known::default() };
        assert_eq!(read(&write(&k)), k);
        for odd in ["", "version = <b>\nasked = 5", "asked = 5\n", "version\n=\n"] {
            assert_eq!(read(odd), Known::default(), "{odd}");
        }
    }

    /// Needs the network: `cargo test --bin wavelodia-gui github_tells -- --ignored --nocapture`.
    #[test]
    #[ignore = "asks GitHub"]
    fn github_tells_the_newest() {
        let newest = fetch().expect("an answer");
        println!("the newest is {newest}");
        assert!(newest.split('.').count() == 3);
    }
}
