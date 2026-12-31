//! The shapes of the theme Drifting sand: a desert at night, where only the sand is light. All that measures is made of grains.
use super::colour::{self, oklch};
use super::theme::{self, Theme};
use eframe::egui::{Color32, Mesh, Painter, Pos2, Rect, Stroke, pos2, vec2};
use std::f32::consts::TAU;
use std::sync::LazyLock;

pub fn on() -> bool {
    theme::now() == Theme::Sand
}

/// Where each grain lies, from 0 to 1. It looks like chance, and is the same each time, or they would flicker.
static CHANCE: LazyLock<[[f32; 3]; 4096]> = LazyLock::new(|| {
    let mut seed = 0x9e37_79b9_u32;
    std::array::from_fn(|_| std::array::from_fn(|_| {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        (seed >> 8) as f32 / (1 << 24) as f32
    }))
});

/// The colours of the grains in a bar, from its foot to its top.
static RAMP: LazyLock<[Color32; 33]> = LazyLock::new(|| std::array::from_fn(|i| {
    let t = i as f32 / 32.0;
    if t > 0.93 { oklch(0.96, 0.04, 86.0) } else { oklch(0.56 + 0.34 * t, 0.105 - 0.03 * t, 60.0 + 24.0 * t).gamma_multiply(0.5 + 0.5 * t) }
}));

fn chance(i: usize) -> [f32; 3] {
    CHANCE[i % CHANCE.len()]
}

pub fn ink() -> Color32 {
    oklch(0.86, 0.07, 82.0)
}

/// Many grains at once. Each of them is a pixel, or on a finer screen a few.
pub struct Grains {
    m: Mesh,
    pixels: f32,
    size: f32,
}

impl Grains {
    pub fn new(p: &Painter, about: usize) -> Self {
        let (mut m, pixels) = (Mesh::default(), p.ctx().pixels_per_point());
        m.reserve_vertices(about * 4);
        m.reserve_triangles(about * 2);
        Self { m, pixels, size: (pixels * 0.8).round().max(1.0) }
    }

    pub fn put(&mut self, at: Pos2, ink: Color32) {
        self.sized(at, self.size, ink);
    }

    /// `size` is in pixels.
    fn sized(&mut self, at: Pos2, size: f32, ink: Color32) {
        let [x, y] = [at.x, at.y].map(|v| (v * self.pixels).round());
        let n = self.m.vertices.len() as u32;
        let mut corner = |a: f32, b: f32| self.m.colored_vertex(pos2(x + a, y + b) / self.pixels, ink);
        if size < 1.5 {
            // This covers the middle of one pixel and of no other, and takes less than a square.
            corner(0.0, 0.0);
            corner(1.9, 0.0);
            corner(0.0, 1.9);
            self.m.add_triangle(n, n + 1, n + 2);
        } else {
            corner(0.0, 0.0);
            corner(size, 0.0);
            corner(size, size);
            corner(0.0, size);
            self.m.add_triangle(n, n + 1, n + 2);
            self.m.add_triangle(n, n + 2, n + 3);
        }
    }

    /// One of the bars of the spectrum. The grains keep their places in it, so that they rise and fall with the bar.
    pub fn bar(&mut self, which: usize, r: Rect) {
        for k in 0..(r.height() * r.width() * 0.115) as usize {
            let [a, b, c] = chance(which * 131 + k);
            let high = a * (1.24 - 0.24 * a);
            // On a fine screen some are larger than others, and all of those at the top.
            let size = if high > 0.9 || c > 0.5 && self.pixels > 1.2 { self.size + 1.0 } else { self.size };
            self.sized(pos2(r.left() + b * r.width(), r.bottom() - high * r.height()), size, RAMP[(high * 32.0) as usize % 33]);
        }
    }

    /// What the wind takes from the top of a hill.
    pub fn blown(&mut self, tops: &[Pos2]) {
        let t = theme::turned();
        for i in 0..420 {
            let [a, b, k] = chance(i * 7 + 3);
            let at = tops[((a * tops.len() as f32) as usize).min(tops.len() - 1)];
            self.put(at + vec2((b - 0.5) * 9.0 + 5.0 * (t * 0.7 + i as f32).sin(), -k * k * 15.0), ink().gamma_multiply(0.55 * (1.0 - k)));
        }
    }

    /// What falls from a curve towards the line in its middle.
    pub fn falls(&mut self, points: &[Pos2], middle: f32, high: f32, ink: Color32) {
        let wide = points[points.len() - 1].x - points[0].x;
        // Eight shades are enough.
        let inks: [Color32; 8] = std::array::from_fn(|i| ink.gamma_multiply(0.1 + 0.5 * (i as f32 + 0.5) / 8.0));
        for i in 0..((wide * high * 0.03) as usize).min(620) {
            let [a, b, k] = chance(i * 3 + 1);
            let at = points[(a * points.len() as f32) as usize % points.len()];
            let down = b.sqrt();
            self.put(pos2(at.x, middle + (at.y - middle) * down + (k - 0.5) * 5.0), inks[(down * 8.0) as usize % 8]);
        }
    }

    pub fn done(self, p: &Painter) {
        p.add(self.m);
    }
}

/// What a picture or a group of things lies on. It has no edge, only a little light above.
pub fn card(p: &Painter, r: Rect) {
    p.rect_filled(r, 5.0, colour::card());
    p.hline(r.left() + 5.0..=r.right() - 5.0, r.top() + 0.5, Stroke::new(1.0_f32, oklch(0.31, 0.03, 266.0)));
}

pub fn headed(p: &Painter, r: Rect, head: f32) {
    card(p, r);
    p.hline(r.left() + 13.0..=r.right() - 13.0, r.top() + head - 0.5, Stroke::new(1.0_f32, colour::line()));
}

/// What the display is made of.
pub fn glass(p: &Painter, r: Rect) {
    p.rect_filled(r, 5.0, oklch(0.115, 0.02, 264.0));
    p.hline(r.left() + 5.0..=r.right() - 5.0, r.bottom() - 0.5, Stroke::new(1.0_f32, oklch(0.3, 0.03, 266.0)));
}

/// Sand that drifts along the lower edge of the head of a window. Where it is depends on the place in the window, so that it goes on from
/// one panel to the next.
pub fn drift(p: &Painter, r: Rect) {
    let all = p.ctx().screen_rect().width().max(1.0);
    let seen = r.intersect(p.clip_rect());
    let (n, t) = ((all * 0.66) as usize, theme::turned());
    let mut g = Grains::new(p, n);
    for i in 0..n {
        let [a, b, k] = chance(i);
        let x = (a * all + t * (1.0 + 5.0 * k)) % all;
        if seen.x_range().contains(x) {
            g.put(pos2(x, r.bottom() - 1.5 - b.powi(3) * 30.0), ink().gamma_multiply((0.12 + 0.4 * k) * (1.0 - b)));
        }
    }
    g.done(&p.with_clip_rect(seen));
}

/// What is chosen among several, with a line below it.
pub fn chosen(p: &Painter, r: Rect, round: f32, more: f32, ink: Color32) {
    p.rect_filled(r, round, oklch(0.27 + more, 0.03, 268.0));
    let away = (r.width() * 0.12).min(12.0);
    p.hline(r.left() + away..=r.right() - away, r.bottom() - 1.0, Stroke::new(1.4_f32, ink));
}

/// The line of what plays, in a list.
pub fn line(p: &Painter, r: Rect) {
    let mut m = Mesh::default();
    let [from, to] = [oklch(0.33, 0.035, 82.0), Color32::TRANSPARENT];
    for (at, ink) in [(r.left_top(), from), (r.right_top(), to), (r.right_bottom(), to), (r.left_bottom(), from)] {
        m.colored_vertex(at, ink);
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(m);
}

/// Grains that go round the button in the middle, and rest in a pause.
pub fn ring(p: &Painter, c: Pos2, r: f32, strong: f32) {
    let (mut g, t) = (Grains::new(p, 260), theme::turned());
    for i in 0..(r * 11.0) as usize {
        let [a, b, k] = chance(i * 5 + 2);
        let (sin, cos) = (a * TAU + t * 0.25 * (1.0 + k)).sin_cos();
        g.put(c + vec2(cos, sin) * (r + 0.5 + b.powi(3) * r * 0.36), colour::accent().gamma_multiply(strong * (0.9 - 0.8 * b.powf(1.6))));
    }
    g.done(p);
}

/// Small drifts below the timeline, where one goes back to in the song. `warm` tells how often, for parts that are as long as each other.
pub fn drifts(p: &Painter, track: Rect, warm: &[f32], most: f32) {
    let n = (track.width() * 3.4) as usize;
    let mut g = Grains::new(p, n);
    for i in 0..n {
        let [a, b, k] = chance(i * 3 + 7);
        let often = warm[((a * warm.len() as f32) as usize).min(warm.len() - 1)];
        if b < (often / most).sqrt() {
            g.put(pos2(track.left() + a * track.width(), track.center().y + 3.5 + k * k * 6.0), ink().gamma_multiply(0.95 - 0.65 * k));
        }
    }
    g.done(p);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_grains_lie_everywhere() {
        // As many in each tenth, or the sand would have stripes.
        for way in 0..3 {
            let mut parts = [0; 10];
            CHANCE.iter().for_each(|c| parts[(c[way] * 10.0) as usize] += 1);
            assert!(parts.iter().all(|n| (340..480).contains(n)), "{parts:?}");
        }
    }
}
