//! When the pictures of the sound get nothing new. To work them out takes time of the processor, and when the computer is busy the sound needs
//! that itself. So they stop while enough of it is still ready, and not only when it has run out.

/// Of what is usually ready ahead: with less than this they stop, and with that much they may go on.
const LITTLE: f32 = 0.75;
const ENOUGH: f32 = 0.85;
/// Seconds for which there has to be enough, at first and at most. Twice as many each time that it did not last.
const WAITS: [f64; 2] = [3.0, 48.0];
/// It lasted if they went on for so many seconds.
const LASTS: f64 = 30.0;
/// Seconds from one picture of the window to the next while they stand still. The time goes on in it, and all keys work.
pub const SELDOM: f64 = 0.1;
/// Seconds in which the curves lie down, and get up again. A picture that comes late moves it on by no more than `STEP`, or one would
/// see it leap.
const FADE: f64 = 0.4;
const STEP: f64 = 0.05;

#[derive(Default)]
pub struct Visuals {
    still: bool,
    /// Since when there has been enough again.
    since: Option<f64>,
    /// For how long there has to be enough this time.
    waits: f64,
    /// When they last went on.
    went: Option<f64>,
    /// How far they are down, from 0 to 1, and when that was so.
    down: f64,
    seen: f64,
    /// How often they stopped.
    pub times: u32,
    /// For a picture of it: they get nothing new from then on.
    pretends: Option<f64>,
}

impl Visuals {
    pub fn still(&self) -> bool {
        self.still
    }

    /// How far the curves have lain down, from 0 to 1. It has to be asked for with each picture.
    pub fn down(&mut self, now: f64) -> f32 {
        let step = (now - std::mem::replace(&mut self.seen, now)).clamp(0.0, STEP) / FADE;
        self.down = (self.down + if self.still { step } else { -step }).clamp(0.0, 1.0);
        (self.down * self.down * (3.0 - 2.0 * self.down)) as f32
    }

    /// Whether they are on their way down or up.
    pub fn goes(&self) -> bool {
        self.down != if self.still { 1.0 } else { 0.0 }
    }

    /// From this moment on, for a picture.
    pub fn pretend(&mut self, from: f64) {
        self.pretends = Some(from);
    }

    /// There is nothing to see yet of another song that could stand still.
    pub fn new_song(&mut self) {
        (self.still, self.since) = (false, None);
    }

    /// `supply` is that of the sound, see `State`. `may` is false where nothing plays, or somebody does not want this.
    pub fn look(&mut self, supply: Option<f32>, may: bool, now: f64) -> bool {
        if let Some(from) = self.pretends {
            self.still = now > from;
            return self.still;
        }
        match supply.filter(|_| may) {
            Some(s) if s < LITTLE => {
                if !self.still {
                    let again = self.went.is_some_and(|w| now - w < LASTS);
                    (self.still, self.waits) = (true, if again { (self.waits * 2.0).min(WAITS[1]) } else { WAITS[0] });
                    self.times += 1;
                }
                self.since = None;
            }
            Some(s) if s >= ENOUGH && self.still => {
                if now - *self.since.get_or_insert(now) >= self.waits {
                    (self.still, self.since, self.went) = (false, None, Some(now));
                }
            }
            _ => (self.still, self.since) = (self.still && may, None),
        }
        self.still
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Looks ten times a second for so many seconds.
    fn goes(v: &mut Visuals, now: &mut f64, supply: Option<f32>, seconds: f64) -> Vec<bool> {
        (0..(seconds * 10.0).round() as usize).map(|_| { *now += 0.1; v.look(supply, true, *now) }).collect()
    }

    #[test]
    fn they_stand_still_before_the_sound_runs_out() {
        let (mut v, mut now) = (Visuals::default(), 0.0);
        // Before it is on its way nobody knows, and what goes up and down a little is as usual.
        assert!(!goes(&mut v, &mut now, None, 5.0).contains(&true));
        for s in [1.0, 0.93, 1.05, 0.8] {
            assert!(!goes(&mut v, &mut now, Some(s), 1.0).contains(&true), "{s}");
        }
        // At once, and until there has been enough for some seconds. What comes in between begins that anew.
        assert!(!goes(&mut v, &mut now, Some(0.7), 0.5).contains(&false));
        assert!(!goes(&mut v, &mut now, Some(1.0), 2.5).contains(&false));
        assert!(!goes(&mut v, &mut now, Some(0.8), 0.5).contains(&false));
        let after = goes(&mut v, &mut now, Some(1.0), 4.0);
        assert!(after[..28].iter().all(|s| *s) && !after[32..].contains(&true));
    }

    /// Else they would stop and go every few seconds.
    #[test]
    fn they_wait_longer_each_time_it_does_not_last() {
        let (mut v, mut now) = (Visuals::default(), 0.0);
        let mut waits = |rest: f64| {
            goes(&mut v, &mut now, Some(1.0), rest);
            goes(&mut v, &mut now, Some(0.3), 1.0);
            let still = goes(&mut v, &mut now, Some(1.0), 60.0).iter().filter(|s| **s).count();
            // It has been well since then, and that counts for the next time.
            (still as f64 / 10.0).round()
        };
        assert_eq!(waits(1.0), 3.0);
        assert_eq!(waits(1.0), 3.0, "a minute without trouble is enough");
        let (mut v, mut now, mut all) = (Visuals::default(), 0.0, Vec::new());
        for _ in 0..6 {
            goes(&mut v, &mut now, Some(0.3), 1.0);
            let mut n = 0;
            while v.still() {
                goes(&mut v, &mut now, Some(1.0), 0.1);
                n += 1;
            }
            all.push((f64::from(n) / 10.0).round());
        }
        assert_eq!(all, [3.0, 6.0, 12.0, 24.0, 48.0, 48.0]);
    }

    #[test]
    fn they_lie_down_and_get_up_without_a_leap() {
        let (mut v, mut now) = (Visuals::default(), 0.0);
        // Sixty pictures a second, one that comes late, and a turn in the middle of it.
        let mut goes = |v: &mut Visuals, supply: f32, may: bool, pictures: usize, each: f64| -> Vec<f32> {
            (0..pictures).map(|_| { now += each; v.look(Some(supply), may, now); v.down(now) }).collect()
        };
        assert_eq!(goes(&mut v, 1.0, true, 60, 1.0 / 60.0), [0.0; 60]);
        assert!(!v.goes());
        let mut all = goes(&mut v, 0.3, true, 10, 1.0 / 60.0);
        assert!(v.goes() && v.still());
        all.extend(goes(&mut v, 0.3, true, 1, 0.7));
        all.extend(goes(&mut v, 0.3, true, 30, 1.0 / 60.0));
        assert!(all.is_sorted() && all[0] > 0.0 && all.last() == Some(&1.0) && !v.goes());
        let mut back = goes(&mut v, 0.3, false, 8, 1.0 / 60.0);
        assert!(v.goes() && !v.still());
        back.extend(goes(&mut v, 0.3, false, 30, 1.0 / 60.0));
        assert!(back.is_sorted_by(|a, b| a >= b) && back.last() == Some(&0.0) && !v.goes());
        for w in all.windows(2).chain(back.windows(2)) {
            assert!((w[0] - w[1]).abs() < 0.2, "{w:?}");
        }
    }

    #[test]
    fn nothing_stands_still_that_nobody_hears() {
        let (mut v, mut now) = (Visuals::default(), 0.0);
        // In a pause, or for whoever has turned it off.
        assert!(!v.look(Some(0.1), false, 1.0));
        assert!(goes(&mut v, &mut now, Some(0.1), 1.0)[0] && !v.look(Some(0.1), false, 3.0));
        // While one sound turns into another they stay as they are.
        assert!(goes(&mut v, &mut now, Some(0.1), 1.0)[0] && v.look(None, true, now));
        v.new_song();
        assert!(!v.look(None, true, now));
    }
}
