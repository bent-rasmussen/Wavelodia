//! What is played after this song: what waits in the queue, then the next of the list, or one by chance. It can be asked at any time without
//! going there, for the next song is read while this one plays.
use crate::{favourites::Favourites, playlist::Entry, songs::Songs};
use std::collections::HashSet;
use std::hash::{BuildHasher, DefaultHasher, Hash, Hasher, RandomState};
use std::path::{Path, PathBuf};

/// So many are given, in case the first of them is no song after all.
const MOST: usize = 100;
/// So many seconds before two songs are to be heard together, the second one is made ready.
const READY: f64 = 15.0;

/// Where a song ends for the next one to come in over that, and for how long they are heard together: no longer than half of
/// either, and none if this one is over but for its last moments. `at` is how far it is, and `times` how often it is played.
pub fn meeting(at: f64, times: f64, seconds: [f64; 2], wanted: f64) -> Option<(f64, f64)> {
    let end = times * seconds[0];
    let together = wanted.min(seconds[0] / 2.0).min(seconds[1] / 2.0).min(end - at - 1.0);
    (wanted > 0.0 && together >= 0.5 && end - at < together + READY).then_some((end, together))
}

/// A line of the list, whatever its number is by now.
#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    pub path: PathBuf,
    /// The tune that a list means.
    pub tune: Option<usize>,
    /// Its number when it was seen.
    pub near: usize,
}

impl Spot {
    /// The same for all lines with this song.
    fn mark(&self) -> u64 {
        mark(&self.path, self.tune)
    }
}

fn mark(path: &Path, tune: Option<usize>) -> u64 {
    mixed(0, (path, tune))
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    Queue,
    List,
    Chance,
    /// It was heard before, and one goes back to it, or on from there.
    Again,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Coming {
    pub entry: Entry,
    pub line: Spot,
    way: Way,
}

impl Coming {
    /// It may be in the list several times, or no longer.
    fn of(e: &Entry, way: Way, songs: &Songs) -> Self {
        Self { entry: e.clone(), line: Spot { path: e.path.clone(), tune: e.tune, near: songs.now.unwrap_or(0) }, way }
    }

    fn is(&self, path: &Path, tune: usize) -> bool {
        self.entry.path == path && self.entry.tune.is_none_or(|t| t == tune)
    }
}

/// Songs in no order, each of them once before any comes again.
#[derive(Debug)]
struct Chance {
    /// Gives each line its place in this round. So songs that come later, or that are wanted no longer, need no order made anew.
    seed: u64,
    /// The lines that were played in this round.
    heard: HashSet<u64>,
    /// The way back, the last one last, and what one has gone back from, the next one last.
    before: Vec<Entry>,
    after: Vec<Entry>,
    now: Option<Entry>,
    /// Whether that one plays, and is not just on its way.
    plays: bool,
}

fn mixed(seed: u64, what: impl Hash) -> u64 {
    let mut h = DefaultHasher::new();
    (seed, what).hash(&mut h);
    h.finish()
}

impl Chance {
    fn new(seed: u64) -> Self {
        Self { seed, heard: HashSet::new(), before: Vec::new(), after: Vec::new(), now: None, plays: false }
    }

    /// The next ones by chance. When all were played, they begin again in another order.
    fn pick(&self, songs: &Songs, loved: &Favourites) -> Vec<usize> {
        let (mut fresh, mut all) = (Vec::new(), Vec::new());
        for i in songs.from(0, 1, loved).filter(|i| songs.now != Some(*i)) {
            let one = (mark(&songs.files[i].path, songs.files[i].tune), i);
            if !self.heard.contains(&one.0) { fresh.push(one) } else if fresh.is_empty() { all.push(one) }
        }
        let (seed, from) = if fresh.is_empty() { (mixed(self.seed, "again"), all) } else { (self.seed, fresh) };
        let mut keys: Vec<(u64, usize)> = from.into_iter().map(|(mark, i)| (mixed(seed, mark), i)).collect();
        keys.sort_unstable();
        keys.into_iter().take(MOST).map(|k| k.1).collect()
    }

    fn goes(&mut self, to: &Coming, by: isize) {
        let left = self.now.replace(to.entry.clone()).filter(|_| std::mem::take(&mut self.plays));
        if to.way == Way::Again && by < 0 {
            self.before.pop();
            self.after.extend(left);
        } else {
            if to.way == Way::Again {
                self.after.pop();
            }
            self.before.extend(left);
            self.before.drain(..self.before.len().saturating_sub(10 * MOST));
        }
        if !self.heard.insert(to.line.mark()) && to.way == Way::Chance {
            // The first of another round.
            self.seed = mixed(self.seed, "again");
            self.heard = [to.line.mark()].into();
        }
    }
}

#[derive(Debug, Default)]
pub struct Ahead {
    /// The next one first.
    queue: Vec<Entry>,
    /// Where the list goes on once the queue is empty: after this line.
    left: Option<Spot>,
    /// Only while the order of the list is not wanted.
    chance: Option<Chance>,
    /// What was asked for last and has not begun yet, and which way that was.
    asked: (Vec<Coming>, isize),
    /// Somebody chose another song, so the list goes on from there.
    chosen: bool,
}

impl Ahead {
    pub fn queue(&self) -> &[Entry] {
        &self.queue
    }

    /// Behind the others, or before them.
    pub fn add(&mut self, song: Entry, first: bool) {
        self.queue.insert(if first { 0 } else { self.queue.len() }, song);
    }

    pub fn remove(&mut self, n: usize) {
        if n < self.queue.len() {
            self.queue.remove(n);
        }
    }

    pub fn shift(&mut self, from: usize, to: usize) {
        if from < self.queue.len() {
            let song = self.queue.remove(from);
            self.queue.insert(to.min(self.queue.len()), song);
        }
    }

    pub fn clear(&mut self) {
        self.queue.clear();
    }

    pub fn by_chance(&self) -> bool {
        self.chance.is_some()
    }

    /// Whether songs come by chance from now on. `now` is the one that plays, and its line in the list.
    pub fn mix(&mut self, on: bool, now: Option<(Entry, Spot)>) {
        self.mix_from(on.then(|| RandomState::new().hash_one("songs")), now);
    }

    fn mix_from(&mut self, seed: Option<u64>, now: Option<(Entry, Spot)>) {
        self.chance = seed.map(Chance::new);
        if let (Some(c), Some((song, line))) = (&mut self.chance, now) {
            (c.now, c.plays) = (Some(song), true);
            c.heard.insert(line.mark());
        }
    }

    /// Where the list goes on, one way or the other.
    fn list(&self, by: isize, songs: &Songs) -> Option<usize> {
        match self.left.as_ref().and_then(|l| songs.find_spot(l)) {
            // Back from the queue to the one before it.
            Some(i) => Some(if by > 0 { i + 1 } else { i }),
            None => songs.beside(by),
        }
    }

    /// Whether there is anything to go to.
    pub fn any(&self, by: isize, songs: &Songs, loved: &Favourites) -> bool {
        by > 0 && !self.queue.is_empty() || match &self.chance {
            Some(c) if by < 0 => !c.before.is_empty(),
            Some(c) => !c.after.is_empty() || songs.from(0, 1, loved).any(|i| songs.now != Some(i)),
            None => self.list(by, songs).is_some_and(|i| songs.from(i, by, loved).next().is_some()),
        }
    }

    /// What is played after this song, or with -1 before it, and what instead if that is no song.
    pub fn coming(&self, by: isize, songs: &Songs, loved: &Favourites) -> Vec<Coming> {
        let one = |way| move |e: &Entry| Coming::of(e, way, songs);
        let listed = |way| move |i: usize| Coming { entry: songs.entry(i), line: songs.line_at(i), way };
        let mut all: Vec<Coming> = if by > 0 { self.queue.iter().map(one(Way::Queue)).collect() } else { Vec::new() };
        match &self.chance {
            Some(c) => {
                all.extend(if by > 0 { &c.after } else { &c.before }.iter().rev().map(one(Way::Again)));
                if by > 0 && all.len() < MOST {
                    all.extend(c.pick(songs, loved).into_iter().map(listed(Way::Chance)));
                }
            }
            None => all.extend(self.list(by, songs).into_iter().flat_map(|i| songs.from(i, by, loved)).take(MOST).map(listed(Way::List))),
        }
        all.truncate(MOST);
        all
    }

    /// One that waits in the queue is wanted at once.
    pub fn waiting(&self, n: usize, songs: &Songs) -> Vec<Coming> {
        self.queue.get(n).map(|e| Coming::of(e, Way::Queue, songs)).into_iter().collect()
    }

    /// Somebody goes to the first of these. `now` is the line that they leave.
    pub fn goes(&mut self, to: Vec<Coming>, by: isize, now: Option<Spot>) {
        if let Some(first) = to.first() {
            self.take(first, by, now);
        }
        (self.asked, self.chosen) = ((to, by), false);
    }

    fn take(&mut self, to: &Coming, by: isize, now: Option<Spot>) {
        match to.way {
            Way::Queue => {
                self.queue.iter().position(|e| *e == to.entry).map(|n| self.queue.remove(n));
                self.left = self.left.take().or(now);
            }
            Way::List => self.left = None,
            Way::Chance | Way::Again => {}
        }
        if let Some(c) = &mut self.chance {
            c.goes(to, by);
        }
    }

    /// Somebody asked for something else than what is ahead: another song, or another tune of this one.
    pub fn elsewhere(&mut self, song: bool) {
        self.asked.0.clear();
        self.chosen = song;
    }

    /// This song begins. `line` is where it is in the list. False if it is none of those that were ahead.
    pub fn begins(&mut self, path: &Path, tune: usize, line: Option<Spot>) -> bool {
        let (asked, by) = std::mem::take(&mut self.asked);
        let found = asked.iter().position(|c| c.is(path, tune));
        // Those before it were no songs.
        for c in asked.iter().take(found.map_or(0, |n| n + 1)).skip(1) {
            self.take(c, by, None);
        }
        let song = Entry { path: path.into(), tune: Some(tune) };
        if std::mem::take(&mut self.chosen) && found.is_none() {
            self.left = None;
        }
        if let Some(c) = &mut self.chance {
            if found.is_none() && c.now.as_ref() != Some(&song) {
                c.before.extend(c.now.take().filter(|_| c.plays));
                c.after.clear();
                c.heard.extend(line.map(|l| l.mark()));
            }
            (c.now, c.plays) = (Some(song), true);
        }
        found.is_some()
    }

    /// None of those that were asked for is a song. `now` still plays.
    pub fn fails(&mut self, now: Option<Entry>) {
        self.chosen = false;
        let (asked, by) = std::mem::take(&mut self.asked);
        self.queue.retain(|e| !asked.iter().any(|c| c.way == Way::Queue && c.entry == *e));
        if let (Some(c), false) = (&mut self.chance, asked.is_empty()) {
            c.heard.extend(asked.into_iter().filter(|a| a.way == Way::Chance).map(|a| a.line.mark()));
            let way = if by < 0 { &mut c.after } else { &mut c.before };
            if way.last() == now.as_ref() {
                way.pop();
            }
            (c.plays, c.now) = (now.is_some(), now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Goes on as the window does, and tells what plays then. `bad` are no songs.
    fn step(a: &mut Ahead, s: &mut Songs, by: isize, bad: &[&str]) -> String {
        let to = a.coming(by, s, &Favourites::default());
        assert_eq!(a.any(by, s, &Favourites::default()), !to.is_empty());
        let now = s.now.map(|i| s.line_at(i));
        let Some(first) = to.first().cloned() else { return String::new() };
        s.set(s.find_spot(&first.line));
        let good = to.iter().find(|c| !bad.contains(&name(&c.entry.path).as_str())).map(|c| c.entry.path.clone());
        a.goes(to, by, now);
        begin(a, s, &good.expect("one is a song"), true);
        name(&playing(s))
    }

    fn begin(a: &mut Ahead, s: &mut Songs, path: &Path, ahead: bool) {
        s.play(path, 0);
        assert_eq!(a.begins(path, 0, s.now.map(|i| s.line_at(i))), ahead);
    }

    /// Somebody clicks this one in the list.
    fn click(a: &mut Ahead, s: &mut Songs, which: &str) {
        let i = s.files.iter().position(|f| name(&f.path) == which).unwrap();
        s.set(Some(i));
        a.elsewhere(true);
        begin(a, s, &s.files[i].path.clone(), false);
    }

    fn name(p: &Path) -> String {
        p.file_stem().unwrap().to_string_lossy().into_owned()
    }

    fn playing(s: &Songs) -> PathBuf {
        s.files[s.now.unwrap()].path.clone()
    }

    fn song(s: &Songs, which: &str) -> Entry {
        s.entry(s.files.iter().position(|f| name(&f.path) == which).unwrap())
    }

    fn list(names: &str) -> Songs {
        crate::songs::made_of(&names.chars().map(|c| format!("{c}.ml")).collect::<Vec<_>>())
    }

    fn way(a: &mut Ahead, s: &mut Songs, by: isize, n: usize) -> String {
        (0..n).map(|_| step(a, s, by, &[])).collect()
    }

    #[test]
    fn the_queue_comes_first_and_then_the_list_goes_on() {
        let (mut a, mut s) = (Ahead::default(), list("abcdef"));
        click(&mut a, &mut s, "b");
        assert_eq!(way(&mut a, &mut s, 1, 1), "c");
        for (which, first) in [("f", false), ("a", false), ("e", true)] {
            a.add(song(&s, which), first);
        }
        // To ask changes nothing.
        assert_eq!(a.coming(1, &s, &Favourites::default()), a.coming(1, &s, &Favourites::default()));
        assert_eq!(way(&mut a, &mut s, 1, 5), "efade");
        assert_eq!((a.queue().len(), way(&mut a, &mut s, 1, 2)), (0, "f".into()));
        // Back from the queue is where one came from, and what is left of the queue comes after that.
        click(&mut a, &mut s, "b");
        a.add(song(&s, "f"), false);
        a.add(song(&s, "a"), false);
        assert_eq!(way(&mut a, &mut s, 1, 1) + &way(&mut a, &mut s, -1, 2) + &way(&mut a, &mut s, 1, 3), "fbaabc");
        // Who chooses a song goes on from there.
        a.add(song(&s, "a"), false);
        way(&mut a, &mut s, 1, 1);
        click(&mut a, &mut s, "e");
        assert_eq!(way(&mut a, &mut s, 1, 1), "f");
        // Another tune of a song from the queue is no such choice.
        click(&mut a, &mut s, "b");
        a.add(song(&s, "e"), false);
        way(&mut a, &mut s, 1, 1);
        a.elsewhere(false);
        assert!(!a.begins(&playing(&s), 3, None));
        assert_eq!(way(&mut a, &mut s, 1, 1), "c");
    }

    #[test]
    fn the_queue_can_be_put_in_order() {
        let (mut a, s) = (Ahead::default(), list("abcd"));
        "abcd".chars().for_each(|c| a.add(song(&s, &c.to_string()), false));
        let names = |a: &Ahead| a.queue().iter().map(|e| name(&e.path)).collect::<String>();
        a.shift(0, 2);
        assert_eq!(names(&a), "bcad");
        a.shift(3, 0);
        a.shift(9, 0);
        a.shift(1, 9);
        assert_eq!(names(&a), "dcab");
        a.remove(1);
        a.remove(7);
        assert_eq!((names(&a).as_str(), a.waiting(1, &s).len(), a.waiting(3, &s).len()), ("dab", 1, 0));
        a.clear();
        assert!(a.queue().is_empty());
    }

    #[test]
    fn by_chance_each_song_comes_once_before_any_comes_again() {
        let mut orders = HashSet::new();
        for seed in 0..40 {
            let (mut a, mut s) = (Ahead::default(), list("abcdefgh"));
            click(&mut a, &mut s, "c");
            a.mix_from(Some(seed), Some((song(&s, "c"), s.line_at(2))));
            let first = "c".to_owned() + &way(&mut a, &mut s, 1, 7);
            let again = way(&mut a, &mut s, 1, 8);
            for round in [&first, &again] {
                assert_eq!(round.chars().collect::<HashSet<_>>().len(), 8, "{first} {again}");
            }
            assert!(first != again && !again.starts_with(&first[7..]), "{first} {again}");
            // Back is what was heard, and on from there is the same again.
            let all = first + &again;
            let back: String = all.chars().rev().skip(1).collect();
            assert_eq!(way(&mut a, &mut s, -1, 16), back);
            assert_eq!(way(&mut a, &mut s, 1, 15), all[1..]);
            orders.insert(all);
        }
        assert_eq!(orders.len(), 40);
    }

    #[test]
    fn chance_goes_on_after_a_choice_and_after_the_queue() {
        for seed in 0..20 {
            let (mut a, mut s) = (Ahead::default(), list("abcdefgh"));
            a.mix_from(Some(seed), None);
            let mut heard = way(&mut a, &mut s, 1, 2);
            let free = |heard: &str| ('a'..='h').find(|c| !heard.contains(*c)).unwrap().to_string();
            let chosen = free(&heard);
            click(&mut a, &mut s, &chosen);
            heard += &chosen;
            let waits = free(&heard);
            a.add(song(&s, &waits), false);
            heard += &way(&mut a, &mut s, 1, 5);
            assert_eq!((heard.chars().collect::<HashSet<_>>().len(), &heard[3..4]), (8, waits.as_str()), "{heard}");
            // Without it the list goes on from the song that plays.
            a.mix(false, None);
            click(&mut a, &mut s, "d");
            assert_eq!(way(&mut a, &mut s, 1, 2), "ef");
        }
        // With one song alone there is nothing to choose from.
        let (mut a, mut s) = (Ahead::default(), list("a"));
        a.mix(true, None);
        assert_eq!(way(&mut a, &mut s, 1, 2), "a");
    }

    #[test]
    fn two_songs_meet_at_the_end_of_the_first() {
        // Not yet, now, and when somebody went to a place close to the end.
        assert_eq!([100.0, 162.5, 175.0].map(|at| meeting(at, 1.0, [180.0, 200.0], 3.0)), [None, Some((180.0, 3.0)), Some((180.0, 3.0))]);
        // What is left is shorter than wanted, or as good as nothing.
        assert_eq!([177.0, 179.0, 200.0].map(|at| meeting(at, 1.0, [180.0, 200.0], 3.0)), [Some((180.0, 2.0)), None, None]);
        // One that was to repeat and is not any more, in its third time.
        assert_eq!([170.0, 530.0].map(|at| meeting(at, 3.0, [180.0, 200.0], 5.0)), [None, Some((540.0, 5.0))]);
        // Jingles of a few seconds are heard by themselves as well.
        assert_eq!((meeting(2.0, 1.0, [8.0, 200.0], 12.0), meeting(170.0, 1.0, [180.0, 6.0], 12.0)), (Some((8.0, 4.0)), Some((180.0, 3.0))));
        assert_eq!((meeting(170.0, 1.0, [180.0, 0.4], 12.0), meeting(175.0, 1.0, [180.0, 200.0], 0.0)), (None, None));
    }

    #[test]
    fn what_is_no_song_is_left_out() {
        let (mut a, mut s) = (Ahead::default(), list("abcdef"));
        click(&mut a, &mut s, "b");
        a.add(song(&s, "e"), false);
        a.add(song(&s, "f"), false);
        assert_eq!((step(&mut a, &mut s, 1, &["e"]), a.queue().len()), ("f".into(), 0));
        assert_eq!(step(&mut a, &mut s, 1, &["c"]), "d");
        a.add(song(&s, "a"), false);
        assert_eq!((step(&mut a, &mut s, 1, &["a"]), a.queue().len()), ("e".into(), 0));
        for seed in 0..20 {
            a.mix_from(Some(seed), None);
            let all = (0..5).map(|_| step(&mut a, &mut s, 1, &["c"])).collect::<String>();
            assert!(!all.contains('c') && all.chars().collect::<HashSet<_>>().len() == 5 && a.chance.as_ref().unwrap().before.iter().all(|e| name(&e.path) != "c"), "{all}");
        }
        // And if there is none at all, nothing of it stays.
        a.add(song(&s, "a"), false);
        let (to, now) = (a.coming(1, &s, &Favourites::default()), playing(&s));
        let before = a.chance.as_ref().unwrap().before.len();
        a.goes(to, 1, None);
        a.fails(Some(Entry { path: now.clone(), tune: Some(0) }));
        let c = a.chance.as_ref().unwrap();
        assert_eq!((a.queue().len(), c.before.len(), c.now.as_ref().map(|e| &e.path)), (0, before, Some(&now)));
    }

    #[test]
    fn who_is_quick_does_not_go_back_to_what_never_began() {
        let (mut a, mut s) = (Ahead::default(), list("abcdefgh"));
        a.mix_from(Some(3), None);
        let first = way(&mut a, &mut s, 1, 1);
        for _ in 0..3 {
            let to = a.coming(1, &s, &Favourites::default());
            s.set(s.find_spot(&to[0].line));
            a.goes(to, 1, None);
        }
        way(&mut a, &mut s, 1, 1);
        assert_eq!(way(&mut a, &mut s, -1, 1), first);
    }
}
