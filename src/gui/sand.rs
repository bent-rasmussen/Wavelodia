//! The shapes of the theme Drifting sand: a desert at night, where only the sand is light. All that measures is made of grains.
use super::colour::{self, oklch};
use super::drawn::{self, Sheet};
use super::lamp;
use super::theme::{self, Theme};
use eframe::egui::{Color32, Mesh, Painter, Pos2, Rect, Stroke, pos2, vec2};
use std::f32::consts::{PI, TAU};
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::ops::RangeInclusive;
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

/// How much lower the dunes are below the timeline, so that they leave it alone.
fn calm(x: f32, low: &RangeInclusive<f32>) -> f32 {
    1.0 - 0.68 * theme::smooth((x - low.start()).min(low.end() - x) / 90.0 + 1.0)
}

/// How much of the plate that swings is here: 1 at its edge, and more outside it.
fn beside(at: Pos2, plate: Pos2, size: f32) -> f32 {
    let (x, y) = ((at.x - plate.x) / (size * PLATE + 12.0), (at.y - plate.y) / (size * PLATE * FLAT + 5.0));
    (x * x + y * y).sqrt()
}

/// Dunes along the lower edge of the window, and what the wind takes from their crests. They are lower at `low`, and leave room for
/// the plate that swings, which has its middle at `plate`.
pub fn dunes(p: &Painter, r: Rect, low: RangeInclusive<f32>, plate: Pos2, size: f32) {
    let mut key = DefaultHasher::new();
    [r.left(), *low.start(), *low.end(), plate.x - r.left(), r.bottom() - plate.y, size].map(|v| v.round() as i32).hash(&mut key);
    drawn::show(p, "dunes", key.finish(), r, |s| lay(s, r, &low, plate, size));
    let (mut g, t) = (Grains::new(p, 300), theme::turned());
    let some = (r.width() * 0.19) as usize;
    let all = (r.width() / 500.0).ceil() + 1.0;
    for i in 0..some {
        let (d, [a, b, k]) = (&DUNES[i % DUNES.len()], chance(i * 3 + 11));
        let far = (a + t * (0.05 + 0.05 * b)).fract();
        let top = d.off + ((chance(i * 5 + 2)[0] * (all + 1.0)).floor() - 1.0 + d.long) * d.wide;
        let x = top - 12.0 + far * 74.0;
        let y = r.bottom() - d.crest(top - 1.0, calm(top - 1.0, &low)) - 11.0 * k * far + far * far * 9.0;
        let at = pos2(r.left() + x, y);
        if beside(at, plate, size) > 1.07 {
            g.put(at, ink().gamma_multiply(0.6 * (1.0 - far) * (far * 9.0).min(1.0)));
        }
    }
    g.done(&p.with_clip_rect(r));
}

fn lay(s: &mut Sheet, r: Rect, low: &RangeInclusive<f32>, plate: Pos2, size: f32) {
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
            oklch(0.19 + 0.012 * near - (0.045 + 0.02 * near) * t, 0.026 - 0.004 * t, 262.0 + 2.0 * t)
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
                s.grain(px, py, grain, ink().gamma_multiply((0.36 + 0.62 * lit + 0.3 * rim).min(0.95)));
            }
        }
    }
    // Room for the plate, with a soft edge.
    let [from, to] = [-1.0, 1.0].map(|side| ((plate.x - r.left() + side * 1.18 * (size * PLATE + 12.0)) * fine).clamp(0.0, wide as f32) as usize);
    for y in 0..high {
        for x in from..to {
            let way = beside(r.min + vec2(place(x), place(y)), plate, size);
            if way < 1.18 {
                s.fade(x, y, 1.0 - ((way - 0.944) / 0.236).clamp(0.0, 1.0));
            }
        }
    }
}

/// How large the plate is, in points from its middle to its edge, and how flat it is seen from the side.
const PLATE: f32 = 172.0;
const FLAT: f32 = 0.212;

/// The figures that sand makes on a round plate that swings. It is shaken away from where the plate moves, and comes to rest on the lines that
/// stand still. Two ways of swinging at once, J(n, k r) cos(n a) and J(0, k r), make rings near the middle and petals farther out. The
/// three numbers are n, k and how strong the second is.
const SWINGS: [(f32, f32, f32); theme::FIGURES] = [(8.0, 23.0, 0.5), (12.0, 27.0, 0.55), (6.0, 20.0, 0.42), (10.0, 27.0, 0.5), (7.0, 22.0, 0.45), (14.0, 31.0, 0.55)];
const GRAINS: usize = 5200;

/// The grains of one of them, each with its direction and how far out it is. Those that lie in the same direction come after each other, so
/// that none has far to go to its place in the next figure.
static FIGURES: [LazyLock<Vec<[f32; 2]>>; theme::FIGURES] = [
    LazyLock::new(|| figure(0)), LazyLock::new(|| figure(1)), LazyLock::new(|| figure(2)), LazyLock::new(|| figure(3)), LazyLock::new(|| figure(4)), LazyLock::new(|| figure(5)),
];

/// The function of Bessel that a round plate swings by.
fn bessel(n: f32, x: f32) -> f32 {
    (0..48).map(|i| (i as f32 + 0.5) / 48.0 * PI).map(|t| (n * t - x * t.sin()).cos()).sum::<f32>() / 48.0
}

fn figure(which: usize) -> Vec<[f32; 2]> {
    const STEPS: usize = 400;
    const NEAR: f32 = 0.003;
    let (n, k, second) = SWINGS[which];
    let table = |n: f32| -> Vec<f32> { (0..STEPS + 2).map(|i| bessel(n, k * i as f32 / STEPS as f32)).collect() };
    let (first, rings) = (table(n), table(0.0));
    let swings = |far: f32, turn: f32| {
        let (i, part) = ((far * STEPS as f32) as usize, (far * STEPS as f32).fract());
        let at = |t: &[f32]| t[i] + (t[i + 1] - t[i]) * part;
        at(&first) * (n * turn).cos() + second * at(&rings)
    };
    let mut all = Vec::with_capacity(GRAINS);
    for i in 0..600_000 {
        if all.len() == GRAINS {
            break;
        }
        let [a, b, c] = [0, 1, 2].map(|k| drawn::chance(i * 3 + k, which as u32 + 41));
        let (far, turn) = (a.sqrt() * 0.996, b * TAU);
        if far < 0.15 {
            continue;
        }
        // How far it is to the nearest line that stands still, so that all of them are equally wide.
        let steep = ((swings(far + NEAR, turn) - swings(far - NEAR, turn)) / (2.0 * NEAR)).hypot((swings(far, turn + NEAR) - swings(far, turn - NEAR)) / (2.0 * NEAR * far));
        let way = swings(far, turn) / steep / 0.0105;
        if c < (-way * way).exp() {
            all.push([turn, far]);
        }
    }
    all.sort_by(|a, b| ((a[0] / TAU * 150.0) as u32).cmp(&((b[0] / TAU * 150.0) as u32)).then(a[1].total_cmp(&b[1])));
    all
}

/// The figure that belongs to the song, on a plate around `c`. It stands as long as that is heard, and trembles on a beat. When the next song
/// begins, the grains go to its figure.
pub fn cymatics(p: &Painter, c: Pos2, size: f32) {
    let [now, before] = theme::picks().map(|n| &FIGURES[n % theme::FIGURES]);
    let (on, t) = ((theme::since() / 1.1).min(1.0), theme::turned());
    let (shake, step) = (0.35 + 0.9 * lamp::beat(), (t * 26.0) as u32);
    let inks: [Color32; 32] = std::array::from_fn(|i| ink().gamma_multiply((i as f32 + 0.5) / 32.0));
    let mut g = Grains::new(p, GRAINS);
    for (i, to) in now.iter().enumerate() {
        let [a, b, k] = chance(i);
        let (mut turn, mut far, mut leap) = (to[0], to[1], 0.0);
        if on < 1.0 {
            // Each of them starts when it is shaken, and not all at once.
            let way = (on * 1.6 - 0.6 * a).clamp(0.0, 1.0);
            let (from, part) = (before.get(i).unwrap_or(to), theme::smooth(way));
            (turn, far, leap) = (from[0] + (turn - from[0]) * part, from[1] + (far - from[1]) * part, (PI * way).sin());
        }
        let (sin, cos) = turn.sin_cos();
        let [x, y] = [0, 1].map(|n| (drawn::chance(i as u32, step * 2 + n) - 0.5) * (shake + 2.4 * leap));
        let out = far * PLATE * size;
        let ink = (0.6 + 0.28 * sin) * (0.35 + 0.65 * ((1.0 - far) * 9.0).min(1.0)) * (0.65 + 0.5 * b);
        g.put(c + vec2(cos * out + x, sin * out * FLAT + y * 0.5 - leap * 5.0 * k), inks[((ink * 32.0) as usize).min(31)]);
    }
    g.done(p);
}

/// The night over the spectrum, with stars and the moon, which goes over it once while the song plays.
pub fn sky(p: &Painter, r: Rect) {
    let p = p.with_clip_rect(p.clip_rect().intersect(r.shrink(1.0)));
    // Where there is little room, all of it is a little smaller.
    let (size, high) = ((r.height() / 230.0).clamp(0.6, 1.0), r.height().min(260.0));
    let mut g = Grains::new(&p, 400);
    let large = (g.pixels * 1.35).round();
    for i in 0..(r.width() * 0.25) as usize {
        let [a, b, k] = chance(i * 3 + 5);
        let low = b.powf(1.5);
        let ink = oklch(0.9, 0.02, if k > 0.5 { 260.0 } else { 85.0 }).gamma_multiply((0.2 + 0.6 * k * k) * (1.0 - 0.75 * low));
        g.sized(r.min + vec2(a * r.width(), 2.0 + low * high * 0.66), if k > 0.93 { large } else { g.size }, ink);
    }
    g.done(&p);
    let t = theme::place().clamp(0.0, 1.0);
    let c = pos2(r.left() + 28.0 + (r.width() - 57.0) * t, r.top() + (56.0 - 34.0 * (PI * t).sin()) * high / 257.0);
    moon(&p, c, 9.5 * size);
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
    fn each_figure_has_all_its_grains_and_is_another_one() {
        let begins = std::time::Instant::now();
        // How many of them lie so far out, as far as rings can tell.
        let rings: Vec<[usize; 20]> = FIGURES.iter().map(|f| {
            assert_eq!(f.len(), GRAINS);
            let mut rings = [0; 20];
            f.iter().for_each(|g| rings[(g[1] * 20.0) as usize] += 1);
            rings
        }).collect();
        for (i, a) in rings.iter().enumerate() {
            for b in &rings[..i] {
                let other: usize = a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).sum();
                assert!(other > GRAINS / 10, "{i}: {other}");
            }
        }
        // They are made when a song begins, and nothing is to stand still for that.
        let each = begins.elapsed().as_secs_f64() / FIGURES.len() as f64;
        assert!(each < 0.1, "{each:.3} s for each");
    }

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
    fn the_grains_lie_everywhere() {
        // As many in each tenth, or the sand would have stripes.
        for way in 0..3 {
            let mut parts = [0; 10];
            CHANCE.iter().for_each(|c| parts[(c[way] * 10.0) as usize] += 1);
            assert!(parts.iter().all(|n| (340..480).contains(n)), "{parts:?}");
        }
    }
}
