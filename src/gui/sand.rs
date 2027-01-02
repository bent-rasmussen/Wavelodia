//! The shapes of the theme Giza, which was called Drifting sand at first: a desert at night, where only the sand is light. All that measures is made of grains.
use super::colour::{self, oklch};
use super::drawn::{self, Sheet};
use super::lamp;
use super::theme::{self, Theme};
use eframe::egui::{Color32, Mesh, Painter, Pos2, Rangef, Rect, Stroke, pos2, vec2};
use std::f32::consts::{PI, TAU};
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::ops::RangeInclusive;
use std::sync::LazyLock;

pub fn on() -> bool {
    theme::now() == Theme::Sand
}

/// By day all is as at night, and only the light is another: the ground is haze in place of the dark, and the sun goes where the moon went.
pub fn day() -> bool {
    on() && theme::day()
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

/// By day they are darker than what is around them.
static RAMP_BY_DAY: LazyLock<[Color32; 33]> = LazyLock::new(|| std::array::from_fn(|i| {
    let t = i as f32 / 32.0;
    if t > 0.93 { oklch(0.46, 0.1, 58.0) } else { oklch(0.7 - 0.16 * t, 0.1, 76.0 - 12.0 * t).gamma_multiply(0.55 + 0.45 * t) }
}));

fn chance(i: usize) -> [f32; 3] {
    CHANCE[i % CHANCE.len()]
}

pub fn ink() -> Color32 {
    if day() { oklch(0.66, 0.1, 72.0) } else { oklch(0.86, 0.07, 82.0) }
}

/// A grain that the light falls on.
fn gleam() -> Color32 {
    if day() { oklch(0.985, 0.03, 90.0) } else { ink() }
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
        let ramp = if day() { &*RAMP_BY_DAY } else { &*RAMP };
        for k in 0..(r.height() * r.width() * 0.115) as usize {
            let [a, b, c] = chance(which * 131 + k);
            let high = a * (1.24 - 0.24 * a);
            // On a fine screen some are larger than others, and all of those at the top.
            let size = if high > 0.9 || c > 0.5 && self.pixels > 1.2 { self.size + 1.0 } else { self.size };
            self.sized(pos2(r.left() + b * r.width(), r.bottom() - high * r.height()), size, ramp[(high * 32.0) as usize % 33]);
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
    if day() {
        // Only a shade from the ground, as at night.
        p.rect_filled(r, 5.0, colour::card());
        return;
    }
    p.rect_filled(r, 5.0, colour::card());
    p.hline(r.left() + 5.0..=r.right() - 5.0, r.top() + 0.5, Stroke::new(1.0_f32, oklch(0.31, 0.03, 266.0)));
}

pub fn headed(p: &Painter, r: Rect, head: f32) {
    card(p, r);
    p.hline(r.left() + 13.0..=r.right() - 13.0, r.top() + head - 0.5, Stroke::new(1.0_f32, colour::line()));
}

/// What the display is made of.
pub fn glass(p: &Painter, r: Rect) {
    let [ground, edge] = if day() { [oklch(0.99, 0.01, 238.0).gamma_multiply(0.26), oklch(0.99, 0.01, 238.0).gamma_multiply(0.4)] } else { [oklch(0.115, 0.02, 264.0), oklch(0.3, 0.03, 266.0)] };
    p.rect_filled(r, 5.0, ground);
    p.hline(r.left() + 5.0..=r.right() - 5.0, r.bottom() - 0.5, Stroke::new(1.0_f32, edge));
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

/// A row of dunes: how wide each is, where the first begins, how far its foot is above the lower edge of the window, how high it is, and
/// which part of it is the long side towards the wind. The other side is short, with a sharp crest between them.
struct Dunes {
    wide: f32,
    off: f32,
    foot: f32,
    high: f32,
    long: f32,
}

const DUNES: [Dunes; 3] = [
    Dunes { wide: 560.0, off: -235.0, foot: 15.0, high: 42.0, long: 0.6 },
    Dunes { wide: 720.0, off: -390.0, foot: -3.0, high: 44.0, long: 0.57 },
    Dunes { wide: 500.0, off: -110.0, foot: -16.0, high: 36.0, long: 0.6 },
];

impl Dunes {
    /// How far up its side that is, from 0 to 1, and whether it is the one towards the wind.
    fn side(&self, x: f32) -> (f32, bool) {
        let u = ((x - self.off) / self.wide).rem_euclid(1.0);
        if u < self.long { (u / self.long, true) } else { ((u - self.long) / (1.0 - self.long), false) }
    }

    /// How far its top is above the lower edge of the window. `calm` is how much lower they are there than elsewhere.
    fn crest(&self, x: f32, calm: f32) -> f32 {
        let (t, wind) = self.side(x);
        let own = 0.78 + 0.3 * drawn::chance(((x - self.off) / self.wide).floor() as i32 as u32, self.wide as u32);
        let part = if wind { 0.9 * (t * PI * 0.5).sin().powf(1.7) + 0.1 * t.powi(6) } else { 0.9 * (1.0 - t).powf(1.35) * (1.0 + 0.35 * t) + 0.1 * (1.0 - t).powi(6) };
        self.foot + self.high * own * calm * part
    }
}

/// How much lower the dunes are below the timeline, so that they leave it alone, and to the left of it, so that one sees the pyramids.
fn calm(x: f32, low: &RangeInclusive<f32>) -> f32 {
    let beside = if x < *low.start() { 0.58 } else { 1.0 };
    beside + (0.32 - beside) * theme::smooth((x - low.start()).min(low.end() - x) / 90.0 + 1.0)
}

/// Dunes along the lower edge of the window, and what the wind takes from their crests. They are lower at `low`, where the timeline is.
pub fn dunes(p: &Painter, r: Rect, low: RangeInclusive<f32>) {
    let mut key = DefaultHasher::new();
    [r.left(), *low.start(), *low.end()].map(|v| v.round() as i32).hash(&mut key);
    drawn::show(p, if day() { "dunes by day" } else { "dunes" }, key.finish(), r, |s| lay(s, r, &low));
    let (mut g, t) = (Grains::new(p, 300 + (r.width() * DRIFTS) as usize), theme::turned());
    // When another song begins, a gust goes over it all once.
    let storm = 1.0 + 0.8 * theme::smooth(theme::since() / 0.5) * (1.0 - theme::smooth((theme::since() - 0.7) / 3.0));
    let inks: [Color32; 32] = std::array::from_fn(|i| ink().gamma_multiply((i as f32 + 0.5) / 32.0));
    drifting(r, &low, p.clip_rect().x_range(), t, |at, strong| g.put(at, inks[((strong * storm * 32.0) as usize).min(31)]));
    let some = (r.width() * 0.19) as usize;
    let all = (r.width() / 500.0).ceil() + 1.0;
    for i in 0..some {
        let (d, [a, b, k]) = (&DUNES[i % DUNES.len()], chance(i * 3 + 11));
        let far = (a + t * (0.05 + 0.05 * b)).fract();
        let top = d.off + ((chance(i * 5 + 2)[0] * (all + 1.0)).floor() - 1.0 + d.long) * d.wide;
        let x = top - 12.0 + far * 74.0;
        let y = r.bottom() - d.crest(top - 1.0, calm(top - 1.0, &low)) - 11.0 * k * far + far * far * 9.0;
        let at = pos2(r.left() + x, y);
        g.put(at, ink().gamma_multiply(0.6 * (1.0 - far) * (far * 9.0).min(1.0)));
    }
    g.done(&p.with_clip_rect(r));
}

/// So many grains drift over each point of the width.
const DRIFTS: f32 = 3.4;

/// Sand that the wind carries low over the ground, in long thin veils that come and go. It rises with each dune, and beyond the crest it
/// comes down only slowly. `put` gets the place of each grain that lies in `seen`, and how strong it is.
fn drifting(r: Rect, low: &RangeInclusive<f32>, seen: Rangef, t: f32, mut put: impl FnMut(Pos2, f32)) {
    /// How many veils lie one above the other.
    const VEILS: usize = 6;
    const STEP: f32 = 6.0;
    /// Beside the window it goes on for so long, that nothing begins at its edge.
    const BESIDE: f32 = 120.0;
    let mut air = 0.0_f32;
    let ground: Vec<f32> = (0..((r.width() + 2.0 * BESIDE) / STEP) as usize + 2).map(|i| {
        let x = i as f32 * STEP - BESIDE;
        air = DUNES.iter().map(|d| d.crest(x, calm(r.left() + x, low))).fold(air - 0.17 * STEP, f32::max);
        air
    }).collect();
    // How strong each veil is and how high it flies, at every so many points, for that is the same for all its grains there.
    let speed = |veil: usize| 38.0 + 11.0 * veil as f32;
    let veils: [Vec<[f32; 2]>; VEILS] = std::array::from_fn(|n| (0..ground.len()).map(|i| {
        let (x, veil) = (i as f32 * STEP - BESIDE, n as f32);
        if !seen.expand(STEP).contains(r.left() + x) {
            return [0.0; 2];
        }
        // It goes with the wind, and gets stronger and weaker on its way.
        let along = x - t * speed(n);
        let gust = (along * 0.017 + veil * 2.1).sin() + 0.7 * (along * 0.043 + veil * 4.4).sin() + 0.5 * (t * 0.31 + veil * 1.3 + x * 0.002).sin();
        [theme::smooth((gust - 0.1) / 1.5) * (1.0 - 0.12 * veil), ground[i] + 1.0 + veil * 2.8 + 1.5 * (x * 0.021 - t * 0.8 + veil * 1.7).sin()]
    }).collect());
    let all = r.width() + BESIDE;
    for i in 0..(r.width() * DRIFTS) as usize {
        let (n, [a, b, k]) = (i % VEILS, chance(i * 5 + 3));
        let x = (a * all + t * speed(n)) % all - BESIDE * 0.5;
        if !seen.contains(r.left() + x) {
            continue;
        }
        let place = (x + BESIDE) / STEP;
        let (at, part) = (place as usize, place.fract());
        let [from, to] = [veils[n][at], veils[n][at + 1]];
        let [gust, up] = [0, 1].map(|v| from[v] + (to[v] - from[v]) * part);
        if gust < 0.02 {
            continue;
        }
        let up = up + 3.0 * b * b;
        // It leaves the timeline alone, and is not cut off at the upper edge.
        let most = if low.contains(&(r.left() + x)) { 29.0 } else { r.height() - 4.0 };
        let clear = theme::smooth((most - up) / 6.0);
        if clear > 0.0 {
            put(pos2(r.left() + x, r.bottom() - up), gust * clear * (0.3 + 0.6 * k));
        }
    }
}

fn lay(s: &mut Sheet, r: Rect, low: &RangeInclusive<f32>) {
    /// So many grains might lie on each square point; the light decides which of them are seen.
    const EACH: f32 = 2.0;
    let [wide, high] = s.size;
    let (fine, high_) = (s.fine, high as f32);
    let place = |x: usize| (x as f32 + 0.5) / fine;
    // From the farthest to the nearest, each column by itself: where its crest is, and which side of it this is.
    let tops: Vec<[f32; 3]> = (0..wide).map(|x| DUNES.each_ref().map(|d| high_ - d.crest(place(x), calm(r.left() + place(x), low)) * fine)).collect();
    let sides: Vec<[(f32, bool); 3]> = (0..wide).map(|x| DUNES.each_ref().map(|d| d.side(place(x)))).collect();
    // How a crest shines and how the light gets less below it, for each half point.
    let deeper: Vec<[f32; 2]> = (0..=(high_ / fine) as usize * 2 + 2).map(|i| [2.2, 34.0].map(|far| (-(i as f32) / 2.0 / far).exp())).collect();
    for (n, d) in DUNES.iter().enumerate() {
        let near = n as f32;
        let from = high_ - (d.foot + d.high) * fine;
        let inks: Vec<Color32> = (0..high).map(|y| {
            let t = ((y as f32 - from) / (high_ - from)).clamp(0.0, 1.0);
            if day() { oklch(0.885 - 0.014 * near - 0.035 * t, 0.045 + 0.008 * near + 0.012 * t, 84.0 - 4.0 * t) } else { oklch(0.19 + 0.012 * near - (0.045 + 0.02 * near) * t, 0.026 - 0.004 * t, 262.0 + 2.0 * t) }
        }).collect();
        for (x, tops) in tops.iter().enumerate() {
            for y in tops[n].max(0.0) as usize..high {
                s.put(x, y, inks[y].gamma_multiply((y as f32 + 1.0 - tops[n]).clamp(0.0, 1.0)));
            }
        }
    }
    let grain = (fine * 0.8).round().max(1.0) as usize;
    // Column by column of whole points, so that they stay where they are when the window gets wider.
    let tall = high_ / fine;
    for column in 0..(wide as f32 / fine).ceil() as u32 {
        for i in 0..(tall * EACH) as u32 {
            // Nowhere are there more than so many, and it is the quickest to ask that first.
            let k = drawn::chance(column, i * 3 + 2);
            if k > 0.87 {
                continue;
            }
            let [x, y] = [0, 1].map(|n| drawn::chance(column, i * 3 + n));
            let (px, py) = (((column as f32 + x) * fine) as usize, (y * high_) as usize);
            let Some(tops) = tops.get(px) else { continue };
            // The nearest dune that covers this place.
            let Some(n) = (0..DUNES.len()).rev().find(|n| py as f32 >= tops[*n]) else { continue };
            let (d, deep, x) = (&DUNES[n], (py as f32 - tops[n]) / fine, place(px));
            let [rim, dim] = deeper[(deep * 2.0) as usize];
            if k > 0.46 + 0.42 * rim {
                continue;
            }
            let (t, wind) = d.side(x + deep * 3.4 + 9.0 * (deep * 0.19 + n as f32).sin());
            let (up, windward) = sides[px][n];
            let lit = if wind { 0.1 + 0.34 * t.powf(1.3) } else { 0.035 } * (0.6 + 0.2 * n as f32) * dim
                + 0.42 * rim * if windward { 0.25 + 0.75 * up } else { 0.5 * (1.0 - up) };
            if k < lit {
                s.grain(px, py, grain, gleam().gamma_multiply((0.36 + 0.62 * lit + 0.3 * rim).min(0.95)));
            } else if day() && !wind && k < 0.8 * (1.0 - t).powf(0.7) * dim {
                // The side away from the sun lies in the shade.
                s.grain(px, py, grain, oklch(0.64, 0.075, 66.0).gamma_multiply(0.55));
            }
        }
    }
}

/// A pyramid far away. We look at one of its corners: where that is on the ground, from -1 at its left end to 1 at its right one, tells how
/// much one sees of the two sides.
struct Pyramid {
    /// How far its middle is from the left edge, or with a minus from the right one, and how high it is. Both are parts of the highest, so that
    /// they stand as they did beside the buttons when all of them get larger.
    at: f32,
    high: f32,
    corner: f32,
}

/// Half as wide as it is high, as those at Giza are.
const SLOPE: f32 = 0.786;

/// Those on both sides of the buttons, from the farthest to the nearest.
const PYRAMIDS: [Pyramid; 3] = [Pyramid { at: -1.02, high: 0.38, corner: 0.25 }, Pyramid { at: -0.55, high: 0.66, corner: 0.3 }, Pyramid { at: 0.5, high: 1.0, corner: 0.34 }];

/// Pyramids side by side, on the lower edge of the sheet. `high` is how high the highest is, in points. The light comes from the left, as it
/// does on the dunes. They fade out down to the ground, as what is far away does at night.
fn build(s: &mut Sheet, high: f32) {
    /// How much light falls on the left and the right side.
    const LIT: [f32; 2] = [0.95, 0.12];
    /// So many grains might lie on each square point, and so high are the steps of stone.
    const EACH: f32 = 0.85;
    const STEP: f32 = 2.7;
    let (fine, [wide, tall]) = (s.fine, s.size.map(|v| v as f32 / s.fine));
    let grain = (fine * 0.8).round().max(1.0) as usize;
    let (ground, body) = if day() {
        // Far away in the haze: the side to the sun is hardly darker than the sky, and the other one is in the shade.
        (oklch(0.95, 0.011, 240.0), [oklch(0.885, 0.05, 84.0), oklch(0.73, 0.055, 68.0)])
    } else {
        (oklch(0.215, 0.027, 264.0), LIT.map(|l| ink().gamma_multiply(0.05 + 0.13 * l)))
    };
    for (n, one) in PYRAMIDS.iter().enumerate() {
        let (c, up) = (one.at * high + if one.at < 0.0 { wide } else { 0.0 }, one.high * high);
        let top = tall - up;
        // How far down that is, from 0 to 1, how far it is within its edges, in points, and on which side of the corner.
        let place = |x: f32, y: f32| {
            let down = (y - top) / up;
            let half = down * up * SLOPE;
            (down, half - (x - c).abs(), x - c - one.corner * half)
        };
        let [from, to] = [c - up * SLOPE, c + up * SLOPE].map(|x| (x * fine).clamp(0.0, s.size[0] as f32) as usize);
        for y in (top.max(0.0) * fine) as usize..s.size[1] {
            for x in from..(to + 1).min(s.size[0]) {
                let (down, within, side) = place((x as f32 + 0.5) / fine, (y as f32 + 0.5) / fine);
                let much = (within * fine * 0.8 + 0.5).clamp(0.0, 1.0) * (1.0 - 0.6 * down * down);
                if down > 0.0 && much > 0.0 {
                    let right = (side * fine + 0.5).clamp(0.0, 1.0);
                    s.put(x, y, ground.gamma_multiply(much));
                    s.put(x, y, body[0].gamma_multiply(much * (1.0 - right)));
                    s.put(x, y, body[1].gamma_multiply(much * right));
                }
            }
        }
        for i in 0..(up * up * SLOPE * 2.0 * EACH) as u32 {
            let [a, b, k] = [0, 1, 2].map(|v| drawn::chance(i * 3 + v, n as u32 + 77));
            let (x, y) = (c + (a * 2.0 - 1.0) * up * SLOPE, top + b * up);
            let (down, within, side) = place(x, y);
            if within < 0.5 || x < 0.0 {
                continue;
            }
            let light = LIT[usize::from(side > 0.0)];
            // The upper edge of each step catches the light, and so does the corner.
            let step = if (y - top).rem_euclid(STEP) < 1.0 { 1.0 } else { 0.45 };
            let edge = (-side.abs() / 1.3).exp() * LIT[0];
            let seen = (0.62 * light * step + 0.6 * edge) * (1.0 - 0.75 * down);
            if k < seen {
                s.grain((x * fine) as usize, (y * fine) as usize, grain, gleam().gamma_multiply((0.2 + 0.55 * seen).min(0.8)));
            }
        }
    }
}

/// Pyramids behind the buttons, and the dunes lie in front of them. Where there is more room above, they are higher, and one sees stars.
pub fn pyramids(p: &Painter, r: Rect) {
    let high = (r.height() * 0.6 + 25.0).min(150.0) * (r.width() / 412.0).min(1.0);
    drawn::show(p, if day() { "pyramids by day" } else { "pyramids" }, (r.width().round() as u64) << 16 | r.height().round() as u64, r, |s| {
        let (fine, wide, tall) = (s.fine, r.width(), r.height() - 80.0);
        let grain = (fine * 0.8).round().max(1.0) as usize;
        for i in 0..if day() { 0 } else { (wide * tall.max(0.0) * 0.0022) as u32 } {
            let [x, y, k] = [0, 1, 2].map(|v| drawn::chance(i * 3 + v, 91));
            // They fade out towards the list above.
            let much = (0.15 + 0.5 * k * k) * theme::smooth(y * tall / 26.0);
            s.grain((x * wide * fine) as usize, (y * tall * fine) as usize, grain, oklch(0.9, 0.02, if k > 0.5 { 260.0 } else { 85.0 }).gamma_multiply(much));
        }
        build(s, high);
    });
}

/// The sky over the spectrum: by night with stars and the moon, and by day with the sun. They go over it once while the song plays, in an arc:
/// up from behind the hill that the sound heaps up, and down behind it again. `hill` is where that is highest.
pub fn sky(p: &Painter, r: Rect, hill: &[Pos2]) {
    // By day it goes to the very edge of the plate, or that would be a bright line around it.
    let p = p.with_clip_rect(p.clip_rect().intersect(if day() { r } else { r.shrink(1.0) }));
    // Where there is little room, all of it is a little smaller.
    let (size, high) = ((r.height() / 230.0).clamp(0.6, 1.0), r.height().min(260.0));
    if day() {
        // Its upper corners are round, as those of the plate are. At the top it comes softly out of the ground.
        p.rect_filled(r.with_max_y(r.top() + 12.0), 5.0, oklch(0.942, 0.0165, 238.0));
        let mut m = Mesh::default();
        for (i, (down, ink)) in [(0.0, oklch(0.942, 0.0165, 238.0)), (0.16, oklch(0.931, 0.0245, 239.0)), (0.55, oklch(0.947, 0.018, 238.0)), (1.0, colour::card())].into_iter().enumerate() {
            let y = r.top() + 6.0 + (r.height() - 6.0) * down;
            m.colored_vertex(pos2(r.left(), y), ink);
            m.colored_vertex(pos2(r.right(), y), ink);
            if let Some(n) = (2 * i as u32).checked_sub(2) {
                m.add_triangle(n, n + 1, n + 2);
                m.add_triangle(n + 1, n + 2, n + 3);
            }
        }
        p.add(m);
    }
    let mut g = Grains::new(&p, 400);
    let large = (g.pixels * 1.35).round();
    for i in 0..if day() { 0 } else { (r.width() * 0.25) as usize } {
        let [a, b, k] = chance(i * 3 + 5);
        let low = b.powf(1.5);
        let ink = oklch(0.9, 0.02, if k > 0.5 { 260.0 } else { 85.0 }).gamma_multiply((0.2 + 0.6 * k * k) * (1.0 - 0.75 * low));
        g.sized(r.min + vec2(a * r.width(), 2.0 + low * high * 0.66), if k > 0.93 { large } else { g.size }, ink);
    }
    g.done(&p);
    let t = theme::place().clamp(0.0, 1.0);
    let c = pos2(r.left() + 28.0 + (r.width() - 57.0) * t, r.top() + r.height() * way(t));
    if day() { sun(&p, c, 9.5 * size) } else { moon(&p, c, 9.5 * size) }
    // The hill hides it. By night only where it is, for all else is as it was.
    let near = if day() { f32::INFINITY } else { 9.5 * size * 9.0 };
    let [top, foot] = if day() { [oklch(0.915, 0.05, 86.0), oklch(0.895, 0.06, 80.0)] } else { [colour::card(); 2] };
    let mut m = Mesh::default();
    for at in hill.iter().filter(|at| (at.x - c.x).abs() < near) {
        let n = m.vertices.len() as u32;
        m.colored_vertex(*at, top);
        m.colored_vertex(pos2(at.x, r.bottom()), foot);
        if n > 0 {
            m.add_triangle(n - 2, n - 1, n);
            m.add_triangle(n - 1, n, n + 1);
        }
    }
    p.add(m);
}

/// How far down in the sky the moon or the sun is, from 0 at its upper edge to 1 at its lower one, when so much of the song has been heard.
/// It rises soon, and is high for most of it.
fn way(t: f32) -> f32 {
    0.64 - 0.545 * (PI * t).sin().max(0.0).powf(0.75)
}

fn sun(p: &Painter, c: Pos2, r: f32) {
    let mut m = Mesh::default();
    lamp::Light::new(r * 10.0, false, [(0.0, [0.96, 0.07, 88.0, 0.9]), (0.12, [0.96, 0.07, 88.0, 0.6]), (0.35, [0.97, 0.05, 90.0, 0.24]), (1.0, [0.97, 0.04, 92.0, 0.0])]).alone(&mut m, c, 48);
    p.add(m);
    p.circle_filled(c, r, oklch(0.905, 0.115, 86.0));
}

fn moon(p: &Painter, c: Pos2, r: f32) {
    const PARTS: u32 = 40;
    let mut m = Mesh::default();
    lamp::Light::new(r * 9.0, true, [(0.0, [0.86, 0.07, 82.0, 0.17]), (0.2, [0.86, 0.07, 82.0, 0.075]), (1.0, [0.86, 0.07, 82.0, 0.0])]).alone(&mut m, c, 48);
    p.add(m);
    p.circle_filled(c, r, oklch(0.21, 0.025, 262.0));
    // What is lit of it: all that lies outside of another disc that is as large.
    let (off, ink) = (vec2(0.42, -0.274) * r, oklch(0.94, 0.045, 88.0));
    let (way, half) = (off.angle(), (off.length() / (2.0 * r)).acos());
    let mut m = Mesh::default();
    for i in 0..=PARTS {
        let t = i as f32 / PARTS as f32;
        let out = eframe::egui::Vec2::angled(way + half + t * (TAU - 2.0 * half));
        let inner = eframe::egui::Vec2::angled(way + PI - half + t * 2.0 * half);
        for (at, ink) in [(c + out * (r + 0.4), Color32::TRANSPARENT), (c + out * (r - 0.4), ink), (c + off + inner * (r + 0.4), ink), (c + off + inner * (r - 0.4), Color32::TRANSPARENT)] {
            m.colored_vertex(at, ink);
        }
        if i > 0 {
            for k in 0..3 {
                let n = 4 * i + k;
                m.add_triangle(n, n + 1, n - 4);
                m.add_triangle(n + 1, n - 4, n - 3);
            }
        }
    }
    p.add(m);
}

/// What is chosen among several, with a line below it.
pub fn chosen(p: &Painter, r: Rect, round: f32, more: f32, ink: Color32) {
    p.rect_filled(r, round, if day() { oklch(0.925 - more, 0.042, 86.0) } else { oklch(0.27 + more, 0.03, 268.0) });
    let away = (r.width() * 0.12).min(12.0);
    p.hline(r.left() + away..=r.right() - away, r.bottom() - 1.0, Stroke::new(1.4_f32, ink));
}

/// The line of what plays, in a list. The Egyptians set the name of a king apart by an oval ring with a bar at its end, and so is this one:
/// the bar is the mark that such a line has in each theme.
pub fn line(p: &Painter, r: Rect) {
    let mut m = Mesh::default();
    let [from, to] = [if day() { oklch(0.9, 0.055, 86.0) } else { oklch(0.33, 0.035, 82.0) }, Color32::TRANSPARENT];
    for (at, ink) in [(r.left_top(), from), (r.right_top(), to), (r.right_bottom(), to), (r.left_bottom(), from)] {
        m.colored_vertex(at, ink);
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(m);
    p.rect_stroke(r.with_min_x(r.left() + 4.0).shrink(0.5), r.height() * 0.5, Stroke::new(1.0_f32, colour::accent().gamma_multiply(0.3)));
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
    fn the_dunes_stay_below_the_buttons_and_the_timeline() {
        for low in [380.0..=1036.0, 190.0..=762.0, 380.0..=2300.0] {
            for x in 0..3000 {
                let x = x as f32;
                let top = DUNES.iter().map(|d| d.crest(x, calm(x, &low))).fold(0.0, f32::max);
                // The marks of its parts begin 30 points above the lower edge.
                assert!(top < if low.contains(&x) { 30.0 } else { 62.0 }, "{top} at {x}");
            }
        }
    }

    #[test]
    fn sand_drifts_all_the_time_and_leaves_the_timeline_alone() {
        let r = Rect::from_min_max(pos2(0.0, 780.0), pos2(1366.0, 860.0));
        let low = 380.0..=1036.0;
        let mut before = 0.0;
        for i in 0..240 {
            let (mut seen, mut middle) = (0.0, 0.0);
            drifting(r, &low, r.x_range(), i as f32 * 0.7, |at, strong| {
                assert!((0.0..=0.9).contains(&strong), "{strong}");
                let up = r.bottom() - at.y;
                // The marks of its parts begin 30 points above the lower edge, and further up than the strip it would be cut off.
                assert!(up < if low.contains(&at.x) { 29.5 } else { 77.0 }, "{up} at {}", at.x);
                (seen, middle) = (seen + strong, middle + strong * at.x);
            });
            // Never none, and never a storm.
            assert!((150.0..1500.0).contains(&seen), "{seen} at {i}");
            assert!(i == 0 || before != middle);
            before = middle;
        }
    }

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
