//! What is seen in a picture until its curve is there: dots that go with the music as it is measured, which is much faster than it plays.
//! When all is measured they fall into place, from left to right, and leave the curve behind.
use crate::colour;
use crate::portraits::Found;
use crate::song_sound::MODES;
use eframe::egui::{Color32, Painter, Rect, Vec2, pos2};
use std::collections::HashMap;
use std::f32::consts::TAU;
use std::sync::Arc;
use wavelodia::engine::portrait::{Glimpse, PLACES};

/// How far below the upper edge of the picture each dot is, as a share of its height.
pub type Heights = [f32; PLACES];

/// Seconds from the first dot that falls to the last.
const ONE_BY_ONE: f32 = 0.5;
/// How long each of them falls, and how long it is seen after that.
const FALLS: f32 = 0.4;
const FADES: f32 = 0.2;
/// Whoever was not seen for so many seconds is not on its way any more.
const AWAY: f64 = 0.5;

pub enum Goal<'a> {
    /// Nothing is known. They wave calmly.
    Waits,
    /// What is heard at the moment, and how many of them it tells about, counted from the left.
    Hears(&'a Heights, usize),
    Curve(&'a Heights),
}

#[derive(Clone)]
struct Dots {
    at: Heights,
    /// Those that come after them.
    behind: [Heights; 2],
    seen: f64,
    /// Since when they are there, and since when they fall.
    since: f64,
    falls: Option<f64>,
    done: bool,
}

/// Of all pictures in the window. Each has a name and a number for each of its curves.
#[derive(Default)]
pub struct Dance {
    all: HashMap<(&'static str, usize), Dots>,
    /// Whether anything goes on.
    pub moves: bool,
}

/// All that is needed to let them dance in one picture of the window.
pub struct Floor<'a> {
    pub dance: &'a mut Dance,
    pub curves: &'a [Found; 3],
    /// What is heard at the moment in the song that is measured.
    pub glimpse: Option<Arc<Glimpse>>,
    pub now: f64,
    /// Nothing moves if this is off.
    pub on: bool,
}

impl Floor<'_> {
    /// The dots of the curves in `which`, and how much of each curve can be seen by now, from left to right. `curve` tells where it is once it
    /// is known, and `hears` where it is in what is heard at the moment, and how many places of it are known.
    pub fn dance(&mut self, p: &Painter, r: Rect, name: &'static str, which: &[usize], curve: impl Fn(usize) -> Heights, hears: impl Fn(&Glimpse) -> (Heights, usize)) -> [f32; 3] {
        let mut seen = [1.0; 3];
        if !self.on || self.curves.contains(&Found::All(None)) {
            return seen;
        }
        // They are measured one after the other, and those that wait for their turn have no dots.
        let going = (0..3).find(|i| which.contains(i) && !matches!(self.curves[*i], Found::All(_)));
        for i in which.iter().copied() {
            let ink = colour::mode(MODES[i]);
            if matches!(self.curves[i], Found::All(_)) {
                seen[i] = self.dance.step(p, r, (name, i), self.now, &Goal::Curve(&curve(i)), ink);
            } else if going == Some(i) {
                let heard = self.glimpse.as_deref().filter(|_| matches!(self.curves[i], Found::So(_))).map(&hears);
                self.dance.step(p, r, (name, i), self.now, &heard.as_ref().map_or(Goal::Waits, |(h, known)| Goal::Hears(h, *known)), ink);
            }
        }
        seen
    }
}

/// Three waves of different length that go at different speeds, so that it never looks the same twice.
fn wave(i: usize, now: f64) -> f32 {
    let (x, t) = (i as f32 / (PLACES - 1) as f32, (now % 1000.0) as f32);
    0.5 + 0.13 * (TAU * (1.35 * x - 0.23 * t)).sin() + 0.06 * (TAU * (2.9 * x + 0.17 * t) + 1.3).sin() + 0.035 * (TAU * (5.3 * x - 0.41 * t)).sin()
}

/// Slow at both ends.
fn gently(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Dance {
    /// Draws the dots of one curve in `r`, and tells how much of the curve can be seen, from left to right.
    pub fn step(&mut self, p: &Painter, r: Rect, name: (&'static str, usize), now: f64, goal: &Goal, ink: Color32) -> f32 {
        let mut d = match self.all.remove(&name) {
            // Closed and opened again, the window has another clock.
            Some(d) if (d.seen..d.seen + AWAY).contains(&now) => d,
            _ => {
                let at = std::array::from_fn(|i| wave(i, now));
                Dots { at, behind: [at; 2], seen: now, since: now, falls: None, done: matches!(goal, Goal::Curve(_)) }
            }
        };
        let past = (now - d.seen) as f32;
        d.seen = now;
        let near = |after: f32| 1.0 - (-past / after).exp();
        let mut shown = 1.0;
        if let Goal::Curve(to) = goal {
            if d.done {
                d.at = **to;
                self.all.insert(name, d);
                return shown;
            }
            let begun = *d.falls.get_or_insert(now);
            let t = (now - begun) as f32;
            shown = ((t - FALLS) / ONE_BY_ONE).clamp(0.0, 1.0);
            d.done = t > ONE_BY_ONE + FALLS + FADES;
            for i in 0..PLACES {
                let own = t - ONE_BY_ONE * i as f32 / (PLACES - 1) as f32;
                // As far as it has to go in this step of what is left of its way.
                let [before, after] = [own - past, own].map(|t| gently(t / FALLS));
                d.at[i] += (to[i] - d.at[i]) * if after >= 1.0 { 1.0 } else { (after - before) / (1.0 - before) };
            }
        } else {
            if d.done || d.falls.is_some() {
                // The curve is not true any more, and becomes dots again.
                (d.done, d.falls, d.since) = (false, None, now);
                d.behind = [d.at; 2];
            }
            for i in 0..PLACES {
                let (to, up, down) = match goal {
                    Goal::Hears(h, known) if i < *known => (h[i], 0.03, 0.18),
                    _ => (wave(i, now), 0.25, 0.25),
                };
                d.at[i] += (to - d.at[i]) * near(if to < d.at[i] { up } else { down });
            }
        }
        for (after, speed) in [0.05, 0.14].into_iter().enumerate() {
            for i in 0..PLACES {
                d.behind[after][i] += (d.at[i] - d.behind[after][i]) * near(speed);
            }
        }
        self.moves = true;
        let comes = ((now - d.since) as f32 / 0.3).clamp(0.0, 1.0);
        let t = d.falls.map_or(0.0, |f| (now - f) as f32);
        for (heights, size, strong) in [(&d.behind[1], 2.0, 0.16), (&d.behind[0], 2.5, 0.32), (&d.at, 3.0, 1.0)] {
            for (i, h) in heights.iter().enumerate() {
                let x = i as f32 / (PLACES - 1) as f32;
                let goes = 1.0 - ((t - ONE_BY_ONE * x - FALLS) / FADES).clamp(0.0, 1.0);
                let at = pos2(r.left() + r.width() * x, r.top() + r.height() * h.clamp(0.0, 1.0));
                p.rect_filled(Rect::from_center_size(at, Vec2::splat(size)), 0.0, ink.gamma_multiply(strong * comes * goes));
            }
        }
        self.all.insert(name, d);
        shown
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{self, Shape, vec2};

    /// Where the dots are after each step of a thirtieth of a second, and how much of the curve is seen.
    fn watch(dance: &mut Dance, from: usize, goals: &[Goal]) -> Vec<(Vec<[f32; 2]>, f32)> {
        let ctx = egui::Context::default();
        let r = Rect::from_min_size(pos2(10.0, 20.0), vec2(590.0, 100.0));
        goals.iter().enumerate().map(|(i, goal)| {
            let mut seen = 0.0;
            let shapes = ctx.run(egui::RawInput::default(), |ctx| {
                seen = dance.step(&ctx.debug_painter(), r, ("test", 0), (from + i) as f64 / 30.0, goal, Color32::WHITE);
            }).shapes;
            let dots = shapes.iter().filter_map(|s| if let Shape::Rect(d) = &s.shape { Some(d.rect.center()) } else { None }).map(|c| [c.x, (c.y - r.top()) / r.height()]).collect();
            (dots, seen)
        }).collect()
    }

    #[test]
    fn they_fall_into_place_and_leave_the_curve() {
        let curve: Heights = std::array::from_fn(|i| i as f32 / PLACES as f32);
        let mut dance = Dance::default();
        let waits = watch(&mut dance, 0, &[const { Goal::Waits }; 30]);
        // Never still, never outside, and nothing leaps.
        for w in waits.windows(2) {
            let last = |d: &Vec<[f32; 2]>| d[d.len() - PLACES..].to_vec();
            let far = last(&w[0].0).iter().zip(last(&w[1].0)).map(|(a, b)| (a[1] - b[1]).abs()).fold(0.0, f32::max);
            assert!(far > 0.001 && far < 0.05, "{far}");
        }
        assert!(waits.iter().flat_map(|w| &w.0).all(|d| (0.2..0.8).contains(&d[1])));
        let all = (ONE_BY_ONE + FALLS + FADES) * 30.0;
        let falls = watch(&mut dance, 30, &std::array::from_fn::<_, 60, _>(|_| Goal::Curve(&curve)));
        assert!(falls[0].1 == 0.0 && falls.windows(2).all(|w| w[1].1 >= w[0].1));
        // Where the curve can be seen, the dot of that place lies on it.
        for (dots, seen) in falls.iter().take(all as usize - 1) {
            for (i, d) in dots[dots.len() - PLACES..].iter().enumerate().filter(|(i, _)| (*i as f32) < seen * (PLACES - 1) as f32) {
                assert!((d[1] - curve[i]).abs() < 1e-3, "{i} at {seen}: {} for {}", d[1], curve[i]);
            }
        }
        assert!(falls[all as usize + 2..].iter().all(|f| f.0.is_empty() && f.1 == 1.0));
        // A curve that is there when the window opens has nothing to wait for.
        assert_eq!(watch(&mut Dance::default(), 0, &[Goal::Curve(&curve)])[0], (Vec::new(), 1.0));
        // Another song: from the curve they rise again.
        let again = watch(&mut dance, 90, &[const { Goal::Waits }; 2]);
        assert!(again[0].0.iter().zip(&curve).all(|(d, c)| (d[1] - c).abs() < 0.12), "{:?}", again[0].0);
    }

    #[test]
    fn what_is_not_heard_yet_waves_on() {
        let heard = [0.0; PLACES];
        let mut dance = Dance::default();
        let seen = watch(&mut dance, 0, &std::array::from_fn::<_, 30, _>(|_| Goal::Hears(&heard, 20)));
        let last = &seen[29].0[seen[29].0.len() - PLACES..];
        assert!(last[..20].iter().all(|d| d[1] < 0.01) && last[20..].iter().all(|d| d[1] > 0.2));
    }
}
