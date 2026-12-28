//! The way back to what was heard before, song by song.
use std::path::PathBuf;

/// As many as anybody wants to go back.
const MOST: usize = 100;

/// A song, or one tune of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Stop {
    pub path: PathBuf,
    pub tune: usize,
}

#[derive(Default)]
pub struct Trail {
    /// The last one last, and none of them twice.
    stops: Vec<Stop>,
    /// The one that was gone back to. From there it goes further back, until something else is chosen.
    here: Option<Stop>,
}

impl Trail {
    /// From what was played on other days, the last one last.
    pub fn new(before: impl Iterator<Item = Stop>) -> Self {
        let mut all = Self::default();
        before.for_each(|s| all.add(s));
        all
    }

    fn add(&mut self, s: Stop) {
        self.stops.retain(|o| *o != s);
        self.stops.push(s);
        self.stops.drain(..self.stops.len().saturating_sub(MOST));
    }

    /// The one before this.
    pub fn before(&self, now: Option<&Stop>) -> Option<&Stop> {
        let end = now.filter(|n| self.here.as_ref() == Some(n)).and_then(|n| self.stops.iter().position(|s| s == n)).unwrap_or(self.stops.len());
        self.stops[..end].iter().rev().find(|s| Some(*s) != now)
    }

    /// Goes there. `heard` is whether what plays now was heard, so that it is worth coming back to.
    pub fn back(&mut self, now: Option<&Stop>, heard: bool) -> Option<Stop> {
        let to = self.before(now)?.clone();
        // It is the end of the way that one goes back on.
        if let Some(n) = now.filter(|n| heard && self.here.as_ref() != Some(n)) {
            self.add(n.clone());
        }
        self.here = Some(to.clone());
        Some(to)
    }

    /// Something else begins after this.
    pub fn leave(&mut self, last: Stop, heard: bool, next: &Stop) {
        if last == *next || self.here.as_ref() == Some(next) {
            return;
        }
        self.here = None;
        if heard {
            self.add(last);
        }
    }

    /// It is not there any more.
    pub fn forget(&mut self, s: &Stop) {
        self.stops.retain(|o| o != s);
    }

    /// The last ones, the last first, without the one that plays.
    pub fn latest(&self, now: Option<&Stop>, most: usize) -> Vec<Stop> {
        self.stops.iter().rev().filter(|s| Some(*s) != now).take(most).cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stop(name: &str) -> Stop {
        Stop { path: name.into(), tune: 0 }
    }

    /// Plays these one after the other, as somebody does who chooses them in the list.
    fn choose(t: &mut Trail, now: &mut Stop, names: &[&str]) {
        for n in names {
            t.leave(now.clone(), true, &stop(n));
            *now = stop(n);
        }
    }

    /// Goes back as the window does it: what plays is left only when the other one is there.
    fn back(t: &mut Trail, now: &mut Stop) -> bool {
        let Some(to) = t.back(Some(now), true) else { return false };
        t.leave(now.clone(), true, &to);
        *now = to;
        true
    }

    fn way(t: &mut Trail, now: &mut Stop) -> String {
        let mut names = String::new();
        while back(t, now) {
            names += now.path.to_str().unwrap();
        }
        names
    }

    #[test]
    fn it_goes_back_song_by_song() {
        let (mut t, mut now) = (Trail::default(), stop("a"));
        assert!(!back(&mut t, &mut now));
        choose(&mut t, &mut now, &["b", "c", "d"]);
        assert!(back(&mut t, &mut now) && now == stop("c") && back(&mut t, &mut now) && now == stop("b"));
        // Who chooses something there comes back to where that was, and then to what was heard before that.
        choose(&mut t, &mut now, &["e"]);
        assert_eq!(way(&mut t, &mut now), "bdca");
        // A song that was heard twice is there once, where it was heard last.
        let (mut t, mut now) = (Trail::default(), stop("a"));
        choose(&mut t, &mut now, &["b", "a", "c"]);
        assert_eq!(way(&mut t, &mut now), "ab");
        choose(&mut t, &mut now, &["b"]);
        assert!(!t.latest(Some(&now), 9).contains(&now));
    }

    #[test]
    fn what_was_not_heard_is_no_place_to_go_back_to() {
        let (mut t, a, b, c) = (Trail::default(), stop("a"), stop("b"), stop("c"));
        t.leave(a.clone(), true, &b);
        t.leave(b, false, &c);
        assert_eq!(t.back(Some(&c), false), Some(a.clone()));
        assert_eq!(t.latest(None, 9), std::slice::from_ref(&a));
        t.forget(&a);
        assert_eq!(t.before(None), None);
        // Another tune of a song is something else, and the same tune from the beginning is not.
        let other = Stop { tune: 1, ..a.clone() };
        t.leave(a.clone(), true, &a);
        assert_eq!(t.before(None), None);
        t.leave(a.clone(), true, &other);
        assert_eq!(t.before(Some(&other)), Some(&a));
    }

    #[test]
    fn other_days_count_too_and_it_does_not_grow_for_ever() {
        let t = Trail::new((0..MOST * 3).map(|i| stop(&(i % (MOST + 20)).to_string())));
        assert!(t.stops.len() == MOST && t.latest(None, 2).len() == 2);
        assert_eq!(t.before(None), t.stops.last());
    }
}
