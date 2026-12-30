//! What the display says when the computer cannot keep up. Whoever hears the sound drop out is always told, and why.
use super::text;
use wavelodia::engine::{Mode, Quality};
use wavelodia::live::State;

/// Seconds for which it is said after the last time.
const SAID: f64 = 30.0;

#[derive(Default)]
pub struct Gaps {
    /// How often it had happened when we last looked.
    seen: u32,
    /// How often in this song.
    times: u32,
    /// Whether the song takes longer to calculate than to play. Otherwise something held us up for a moment.
    slow: bool,
    last: Option<f64>,
}

/// How the sound is made.
pub struct How {
    pub mode: Mode,
    pub quality: Quality,
    /// Whether something simpler may take its place.
    pub simpler: bool,
}

impl Gaps {
    /// Another song plays now. What happened up to here, also while it was being read, is not its fault.
    pub fn new_song(&mut self, drops: u32) {
        // Unless it is for a picture.
        if self.last != Some(f64::MAX) {
            *self = Self { seen: drops, ..Self::default() };
        }
    }

    /// So many times, for a picture.
    pub fn pretend(&mut self, times: u32) {
        (self.times, self.slow, self.last) = (times, true, Some(f64::MAX));
    }

    /// When that is not said any more.
    pub fn ends(&self) -> f64 {
        self.last.map_or(0.0, |l| l + SAID)
    }

    /// What to say, and what more there is to know about it. `plays` is false in a pause, where nobody hears anything.
    pub fn look(&mut self, s: &State, plays: bool, how: &How, now: f64) -> Option<(&'static str, String, bool)> {
        // It begins again with a new sound output.
        let more = s.drops.checked_sub(self.seen).unwrap_or(s.drops);
        self.seen = s.drops;
        if more > 0 && plays {
            self.times += more;
            self.slow = s.slow || s.eased.is_some();
            self.last = Some(now);
        }
        if self.last.is_some_and(|l| now - l < SAID) {
            let why = if self.slow { format!("{} {}", how.mode.title(), text::NEEDS_MORE) } else { text::HELD_UP.to_owned() };
            let help = match (self.slow, how) {
                (false, _) => text::HELP_BUSY,
                (_, How { quality: Quality::Best, .. }) => text::HELP_BEST,
                (_, How { simpler: false, .. }) => text::HELP_ALLOW,
                (_, How { mode: Mode::Enhanced, .. }) => text::HELP_CLEAN,
                _ => text::HELP_BUSY,
            };
            return Some((text::DROPPED, [text::dropped(self.times), why, help.to_owned()].join("\n"), true));
        }
        s.eased.map(|e| if e.asked == Quality::Best { (text::EASED_SHORT, text::EASED.to_owned(), false) } else { (text::BUSY_SHORT, text::BUSY.to_owned(), false) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavelodia::live::Eased;

    #[test]
    fn a_gap_is_always_told() {
        let mut g = Gaps::default();
        let how = |quality, simpler| How { mode: Mode::Enhanced, quality, simpler };
        let live = how(Quality::Live, true);
        let state = |drops, slow| State { drops, slow, ..State::default() };
        assert_eq!(g.look(&state(0, true), true, &live, 0.0), None, "slow is no harm as long as nobody hears it");
        let (short, long, loud) = g.look(&state(1, true), true, &live, 1.0).unwrap();
        assert!(loud && short == text::DROPPED && long.contains(" once ") && long.contains("Enhanced") && long.ends_with(text::HELP_CLEAN));
        // Each kind of help is one that helps.
        let mut help = |how: How| g.look(&state(1, true), true, &how, 2.0).unwrap().1.lines().last().unwrap().to_owned();
        assert_eq!([help(how(Quality::Live, false)), help(how(Quality::Best, false))], [text::HELP_ALLOW, text::HELP_BEST]);
        // Once more, and then with a new sound output, which counts from the beginning.
        assert!(g.look(&state(2, false), true, &live, 20.0).unwrap().1.contains("2 times") && g.look(&state(0, false), true, &live, 21.0).is_some());
        assert!(g.look(&state(1, false), true, &live, 22.0).unwrap().1.contains("3 times"));
        assert!(g.look(&state(1, false), true, &live, 51.0).is_some() && g.look(&state(1, false), true, &live, 53.0).is_none());
        // Nobody hears it in a pause, and another song begins at nought.
        assert_eq!(g.look(&state(2, false), false, &live, 60.0), None);
        g.look(&state(3, false), true, &live, 61.0).unwrap();
        // The fourth came while the new song was being read.
        g.new_song(4);
        assert_eq!(g.look(&state(4, false), true, &live, 62.0), None);
        // Something simpler is told too, more quietly.
        let eased = State { eased: Some(Eased { mode: Mode::Enhanced, asked: Quality::Live, to: Quality::Live }), ..state(4, false) };
        assert!(g.look(&eased, true, &live, 63.0).is_some_and(|t| !t.2 && t.0 == text::BUSY_SHORT));
    }
}
