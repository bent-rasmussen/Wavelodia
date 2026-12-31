//! When the window is drawn again. While music plays that is all the time, as often as the screen shows a new picture. Otherwise it is
//! left alone until something happens: egui draws it for the mouse and the keys, and threads ask for it when they have news. What
//! changes by itself after that has to be told here, or nobody sees it.
use std::time::Duration;
use wavelodia::live::{Live, State};

/// So often it is drawn while something is on its way.
const OFTEN: f64 = 0.1;
/// For so many seconds after something has happened there may be more to come of it: a menu that opens when a button has been held
/// down for a moment, a window that takes its time to appear, a pause that lets the last sound fade.
const AFTER: f64 = 1.0;

#[derive(Default)]
pub struct Rest {
    until: f64,
}

impl Rest {
    /// Seconds until the next picture, or none if there is nothing to wait for. `happened` tells that this one was asked for, by
    /// somebody's hand or by a thread. `busy` is whether something changes by itself, and `ends` are the times at which something
    /// goes away.
    pub fn next(&mut self, now: f64, happened: bool, busy: bool, ends: &[f64]) -> Option<f64> {
        if happened {
            self.until = now + AFTER;
        }
        if busy || now < self.until {
            return Some(OFTEN);
        }
        // A little later, for it is still there at that very moment. What stays for good is nothing to wait for.
        ends.iter().filter(|e| (now..now + 1e6).contains(e)).map(|e| e - now + 0.03).min_by(f64::total_cmp)
    }
}

/// What the window shows of the sound also when none is heard: whether the other one is ready to compare with, that this one had to
/// be made simpler, and that the sound card has gone away.
fn seen(s: &State, away: bool) -> impl PartialEq + use<> {
    (s.beside, s.next, s.followed, s.eased, s.finished, s.failed, s.drops, s.stops, s.waiting.is_some(), away)
}

/// Calls `news` when any of that changes, for as long as this sound output is there. The threads that make the sound have no time to
/// do so, and to look is next to nothing beside a new picture of the whole window.
pub fn listen(live: &Live, news: impl Fn() + Send + 'static) {
    let look = live.look();
    std::thread::spawn(move || {
        let mut before = None;
        while let Some((state, away)) = look() {
            let now = Some(seen(&state, away));
            if before != now && before.is_some() {
                news();
            }
            before = now;
            std::thread::sleep(Duration::from_secs_f64(OFTEN));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_rests_when_nothing_happens_any_more() {
        let mut r = Rest::default();
        // A click, and what may come of it.
        assert_eq!(r.next(5.0, true, false, &[]), Some(OFTEN));
        assert_eq!(r.next(5.9, false, false, &[]), Some(OFTEN));
        assert_eq!(r.next(6.1, false, false, &[]), None);
        // A meter falls for as long as it takes.
        assert_eq!(r.next(7.0, false, true, &[]), Some(OFTEN));
        assert_eq!(r.next(60.0, false, true, &[]), Some(OFTEN));
        assert_eq!(r.next(60.1, false, false, &[]), None);
    }

    #[test]
    fn it_is_drawn_once_more_when_a_message_goes_away() {
        let mut r = Rest::default();
        let next = r.next(10.0, false, false, &[2.0, 40.0, 16.0]).unwrap();
        assert!((6.0..6.1).contains(&next));
        assert_eq!(r.next(10.0 + next, false, false, &[2.0, 16.0]), None);
        assert_eq!(r.next(10.0, false, false, &[f64::MAX]), None);
    }

    #[test]
    fn a_change_of_the_sound_is_news() {
        let a = State::default();
        assert!(seen(&a, false) == seen(&State { time: 5.0, ..a }, false));
        assert!(seen(&a, false) != seen(&a, true) && seen(&a, false) != seen(&State { drops: 1, ..a }, false));
        assert!(seen(&a, false) != seen(&State { beside: wavelodia::live::Beside::Ready, ..a }, false));
    }
}
