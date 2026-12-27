//! The bar in the display while the sound waits for the computer. A song's samples are made ready before it is heard, and
//! each of them has a field that lights up; if the sound runs out on the way, the bar fills with what is ready again.
use super::{colour, text};
use eframe::egui::{Color32, Painter, Rect, pos2};

/// Nothing is shown of a wait shorter than this, or every song would begin with a flash.
const SOON: f64 = 0.25;
/// Seconds in which it fades when it is over.
const FADE: f64 = 0.7;
/// How fast it follows what it shows.
const SPEED: f64 = 14.0;
/// More fields than this could not be told apart.
const FIELDS: usize = 48;
/// So many when there is nothing to count.
const MANY: usize = 32;
const ROUND: f32 = 1.5;

#[derive(Default)]
pub struct Waiting {
    since: Option<f64>,
    over: Option<f64>,
    seen: bool,
    fields: usize,
    share: f32,
    drawn: f32,
    last: f64,
}

/// What there is to see.
#[derive(Debug, PartialEq)]
pub struct Look {
    pub words: Option<String>,
    /// 0 if there is nothing to count.
    fields: usize,
    share: f32,
    strength: f32,
    now: f64,
}

impl Waiting {
    /// `waits` is how much is ready of what has to be, from 0 to 1, if the sound waits for it, and `stops` how many times it
    /// has run out in this song. `samples` tells how many of these are ready, and how many there are.
    pub fn look(&mut self, waits: Option<f32>, stops: u32, samples: impl FnOnce() -> [usize; 2], now: f64) -> Option<Look> {
        let mut words = None;
        if let Some(ready) = waits {
            if self.since.is_none() || self.over.is_some() {
                *self = Self { since: Some(now), last: now, ..Self::default() };
            }
            let [made, all] = samples();
            if made < all && ready == 0.0 {
                self.fields = all;
            }
            // It never goes back.
            let share = if self.fields == 0 { ready } else if ready > 0.0 { 1.0 } else { made as f32 / self.fields as f32 };
            self.share = self.share.max(share.min(1.0));
            self.seen |= stops > 0 || self.since.is_some_and(|s| now - s > SOON);
            words = Some(if self.fields == 0 {
                format!("{}  {:.0} %", text::BUFFERING, ready * 100.0)
            } else if ready > 0.0 {
                text::BUFFERING.to_owned()
            } else {
                format!("{}  {made} {} {all}", text::PREPARING, text::OF)
            });
        } else if self.since.is_some() {
            self.share = 1.0;
            if now - *self.over.get_or_insert(now) > FADE {
                *self = Self::default();
            }
        }
        if !self.seen {
            return None;
        }
        self.drawn += (self.share - self.drawn) * (1.0 - (-(now - self.last).max(0.0) * SPEED).exp()) as f32;
        self.last = now;
        let strength = self.over.map_or(1.0, |o| 1.0 - ((now - o) / FADE) as f32);
        Some(Look { words, fields: self.fields, share: self.drawn, strength, now })
    }
}

/// From violet over red to the amber of the display, as in the logo.
fn ink(at: f32) -> Color32 {
    colour::oklch(0.56 + 0.24 * at, 0.19 - 0.045 * at, 300.0 + 132.0 * at)
}

impl Look {
    pub fn show(&self, p: &Painter, r: Rect) {
        let n = if self.fields == 0 { MANY } else { self.fields.min(FIELDS) };
        let gap = 2.0;
        let wide = (r.width() + gap) / n as f32 - gap;
        for k in 0..n {
            let from = r.left() + k as f32 * (wide + gap);
            let field = Rect::from_min_max(pos2(from, r.top()), pos2(from + wide, r.bottom()));
            let c = ink((k as f32 + 0.5) / n as f32).gamma_multiply(self.light(k, n) * self.strength);
            p.rect_filled(field, ROUND.min(wide / 2.0), c);
        }
    }

    /// How bright a field is. A slow wave goes through those that are lit, for as long as it takes.
    fn light(&self, k: usize, n: usize) -> f32 {
        let at = self.share * n as f32;
        let lit = (at - k as f32).clamp(0.0, 1.0);
        let wave = 0.5 - 0.5 * (self.now * 4.4 - k as f64 * 5.0 / n as f64).cos() as f32;
        // The one that is being made breathes too.
        let dark = if lit < 1.0 && at >= k as f32 { 0.28 + 0.27 * wave } else { 0.24 };
        dark + (0.66 + 0.34 * wave - dark) * lit * lit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_song_that_takes_time_shows_its_samples_one_by_one() {
        let mut w = Waiting::default();
        assert_eq!(w.look(None, 0, || [0; 2], 0.0), None);
        // Most songs begin before there is anything to tell.
        assert_eq!(w.look(Some(0.0), 0, || [0, 8], 1.0), None);
        assert_eq!(w.look(None, 0, || [1, 8], 1.1), None);
        assert_eq!(w.look(None, 0, || [8, 8], 3.0), None);
        let mut last = 0.0;
        for (i, made) in [0, 0, 1, 4, 4, 7].into_iter().enumerate() {
            let look = w.look(Some(0.0), 0, || [made, 8], 5.0 + i as f64 * 0.3);
            assert_eq!(look.is_some(), i > 0);
            let Some(look) = look else { continue };
            assert_eq!((look.words, look.fields, look.strength), (Some(format!("Preparing the sounds  {made} of 8")), 8, 1.0));
            assert!(look.share >= last && look.share <= made as f32 / 8.0);
            last = look.share;
        }
        assert!(last > 0.8);
        // The first sound does not have to wait for all of them, and the bar does not begin once more.
        let look = w.look(Some(0.1), 0, || [7, 8], 7.0).unwrap();
        assert!(look.words.as_deref() == Some("Buffering") && look.share > last);
        let look = w.look(None, 0, || [7, 8], 7.2).unwrap();
        assert!(look.words.is_none() && look.share > 0.95 && look.strength == 1.0);
        assert!(w.look(None, 0, || [8, 8], 7.6).unwrap().strength < 0.5);
        assert_eq!(w.look(None, 0, || [8, 8], 8.0), None);
    }

    #[test]
    fn a_song_that_runs_out_shows_how_much_is_ready_again() {
        let mut w = Waiting::default();
        for (i, ready) in [0.0, 0.25, 0.5].into_iter().enumerate() {
            let look = w.look(Some(ready), 1, || [8, 8], i as f64).unwrap();
            assert_eq!((look.words, look.fields), (Some(format!("Buffering  {:.0} %", ready * 100.0)), 0));
            assert!((look.share - ready).abs() < 0.01);
        }
        assert!(w.look(None, 1, || [8, 8], 3.0).is_some());
        // And once more before the first has faded.
        let look = w.look(Some(0.0), 2, || [8, 8], 3.1).unwrap();
        assert!(look.share < 0.01 && look.strength == 1.0);
    }

    #[test]
    fn what_is_lit_pulses_and_never_looks_like_what_is_not() {
        for i in 0..200 {
            let look = Look { words: None, fields: 40, share: 0.5, strength: 1.0, now: f64::from(i) * 0.03 };
            assert!((0..20).all(|k| (0.65..=1.0).contains(&look.light(k, 40))));
            assert!((21..40).all(|k| look.light(k, 40) == 0.24) && look.light(20, 40) < 0.6);
        }
        let at = |now| Look { words: None, fields: 40, share: 1.0, strength: 1.0, now }.light(3, 40);
        assert!((0..50).map(|i| at(f64::from(i) * 0.03)).fold(0.0, f32::max) > 0.95 && (0..50).map(|i| at(f64::from(i) * 0.03)).fold(1.0, f32::min) < 0.7);
    }
}
