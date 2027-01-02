//! The bar in the display while the sound waits for the computer. A song's samples are made ready before it is heard, and
//! each of them has a field that lights up; if the sound runs out on the way, the bar fills with what is ready again.
use super::theme::{self, Theme};
use super::{colour, text};
use eframe::egui::{Color32, Painter, Rect, pos2};
use std::f64::consts::TAU;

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
/// So many waves are seen at once, and so many seconds pass between two of them.
const WAVES: f64 = 2.5;
const BETWEEN: f64 = 1.1;
/// Seconds the light takes from one end to the other, and how much of the bar its tail covers.
const ROUND_TRIP: f64 = 1.3;
const TAIL: f64 = 0.3;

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
    /// Nobody knows yet how long it takes.
    open: bool,
}

impl Waiting {
    /// `waits` is how much is ready of what has to be, from 0 to 1, if the sound waits for it, and `stops` how many times it
    /// has run out in this song. `samples` tells how many of these are ready, and how many there are.
    pub fn look(&mut self, waits: Option<f32>, stops: u32, samples: impl FnOnce() -> [usize; 2], now: f64) -> Option<Look> {
        let (mut words, mut open) = (None, false);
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
            open = self.fields == 0 && ready == 0.0;
            words = Some(if open {
                text::PREPARING_SOUND.to_owned()
            } else if self.fields == 0 {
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
        Some(Look { words, fields: self.fields, share: self.drawn, strength, now, open })
    }
}

/// Lightness, chroma and hue of what is still to come, and of what is ready. A field that is on its way goes from one to the other.
fn ends(theme: Theme) -> [[f32; 3]; 2] {
    match theme {
        // The two colours at the ends of the logo: violet, and over red the amber of the display.
        Theme::Usual => [[0.58, 0.19, 296.0], [0.8, 0.145, 432.0]],
        // As in its spectrum.
        Theme::A500 => [[0.52, 0.19, 330.0], [0.8, 0.155, 432.0]],
        Theme::Glenz => [[0.55, 0.18, 278.0], [0.86, 0.12, 210.0]],
        // From the night to the sand, and from the dust to the lamp.
        Theme::Sand if theme::day() => [[0.72, 0.06, 245.0], [0.55, 0.108, 68.0]],
        Theme::Sand => [[0.56, 0.05, 285.0], [0.86, 0.075, 442.0]],
        Theme::Lamp => [[0.5, 0.055, 300.0], [0.92, 0.055, 432.0]],
        // On a light ground what is ready is the darker one: clay, as the key in the middle.
        Theme::Stone => [[0.6, 0.045, 66.0], [0.5, 0.125, 38.0]],
    }
}

fn ink(lit: f32) -> Color32 {
    let [from, to] = ends(theme::now());
    let [l, c, h] = std::array::from_fn(|i| from[i] + (to[i] - from[i]) * lit);
    colour::oklch(l, c, h)
}

impl Look {
    pub fn show(&self, p: &Painter, r: Rect) {
        let n = if self.fields == 0 { MANY } else { self.fields.min(FIELDS) };
        let (gap, round, r) = match theme::now() {
            // What moves there is made of thin lines.
            Theme::Lamp => (2.0, 1.0, Rect::from_x_y_ranges(r.x_range(), r.bottom() - r.height() * 0.4..=r.bottom())),
            Theme::A500 | Theme::Glenz => (2.0, 0.0, r),
            _ => (2.0, ROUND, r),
        };
        let wide = (r.width() + gap) / n as f32 - gap;
        for k in 0..n {
            let from = r.left() + k as f32 * (wide + gap);
            let field = Rect::from_min_max(pos2(from, r.top()), pos2(from + wide, r.bottom()));
            let c = ink(self.lit(k, n)).gamma_multiply(self.light(k, n) * self.strength);
            p.rect_filled(field, round.min(wide / 2.0), c);
        }
    }

    /// How much of a field is ready.
    fn lit(&self, k: usize, n: usize) -> f32 {
        if self.open {
            // A light runs through them, with a tail behind it, so that it is seen that something is going on.
            let head = (self.now / ROUND_TRIP).fract() * (1.0 + TAIL) * n as f64;
            let behind = (head - k as f64) / (TAIL * n as f64);
            return if (0.0..1.0).contains(&behind) { (1.0 - behind).powi(2) as f32 } else { 0.0 };
        }
        (self.share * n as f32 - k as f32).clamp(0.0, 1.0)
    }

    /// How bright a field is. A wave runs from left to right through all of them, for as long as it takes: strongly
    /// through those that are ready, and as a shimmer through the others.
    fn light(&self, k: usize, n: usize) -> f32 {
        let lit = self.lit(k, n);
        let wave = 0.5 + 0.5 * ((self.now / BETWEEN - k as f64 / n as f64 * WAVES) * TAU).cos() as f32;
        let (dark, bright) = (0.22 + 0.22 * wave, 0.5 + 0.5 * wave);
        dark + (bright - dark) * lit * lit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_ready_stands_out_in_each_theme() {
        for (theme, side) in theme::looks() {
            (theme::set(theme), theme::set_side(side));
            let ([[to_come, ..], [ready, ..]], name) = (ends(theme), format!("{theme:?}, {side:?}"));
            // The display is light in Sandstone, and in the light side of a theme that has one.
            let more = if theme == Theme::Stone || theme::day() { to_come - ready } else { ready - to_come };
            assert!(more > 0.09, "{name}");
        }
    }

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
            assert_eq!((look.words, look.fields), (Some(if i == 0 { "Preparing the sound".to_owned() } else { format!("Buffering  {:.0} %", ready * 100.0) }), 0));
            assert_eq!(look.open, i == 0);
            assert!((look.share - ready).abs() < 0.01);
        }
        assert!(w.look(None, 1, || [8, 8], 3.0).is_some());
        // And once more before the first has faded.
        let look = w.look(Some(0.0), 2, || [8, 8], 3.1).unwrap();
        assert!(look.share < 0.01 && look.strength == 1.0);
    }

    #[test]
    fn a_wave_runs_to_the_right_through_what_is_lit() {
        // Amber and violet are the colours of this one.
        theme::set(Theme::Usual);
        let look = |share, now| Look { words: None, fields: 40, share, strength: 1.0, now, open: false };
        let brightest = |now| (0..14).max_by(|a, b| look(1.0, now).light(*a, 40).total_cmp(&look(1.0, now).light(*b, 40))).unwrap_or(0);
        assert_eq!([0.0, 0.25, 0.5, 0.75].map(|t| brightest(t * BETWEEN)), [0, 4, 8, 12]);
        for i in 0..200 {
            let look = look(0.5, f64::from(i) * 0.03);
            assert!((0..20).all(|k| look.light(k, 40) > 0.47) && (20..40).all(|k| look.light(k, 40) < 0.45));
        }
        // As long as there is nothing to count, a light goes all the way through the dark ones, and begins again.
        let open = |now| Look { open: true, ..look(0.0, now) };
        let lit = |now: f64| (0..40).filter(|k| open(now).lit(*k, 40) > 0.3).collect::<Vec<_>>();
        assert!([0.2, 0.5, 0.8].map(|t| lit(t)).windows(2).all(|w| w[0].last() < w[1].last()) && lit(0.8).len() < 9);
        assert!((0..40).all(|k| (0..130).any(|i| open(f64::from(i) * 0.01).lit(k, 40) > 0.8)));
        // And they are of two colours, whatever the wave does.
        let [r, _, b, _] = ink(1.0).to_array();
        assert!(r > b && ink(0.0).b() > ink(0.0).r());
    }
}
