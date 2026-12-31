//! The shapes of the theme Glenz. In the demos around 1991 a glenz was a figure of see-through triangles, where those behind shine
//! through those in front. Here all is made of them.
use super::colour::{self, oklch};
use super::theme::{self, Theme};
use eframe::egui::{Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, Vec2, pos2, vec2};
use std::f32::consts::PI;
use std::ops::RangeInclusive;

pub fn on() -> bool {
    theme::now() == Theme::Glenz
}

fn cyan() -> Color32 {
    oklch(0.82, 0.13, 215.0)
}

fn blue() -> Color32 {
    oklch(0.62, 0.19, 262.0)
}

fn pink() -> Color32 {
    oklch(0.68, 0.2, 330.0)
}

fn white() -> Color32 {
    oklch(0.98, 0.01, 230.0)
}

/// It adds its light to what is behind it, and hides nothing.
fn light(ink: Color32, much: f32) -> Color32 {
    ink.gamma_multiply(much).additive()
}

fn facet(p: &Painter, points: &[Pos2], ink: Color32) {
    match *points {
        [a, b, c] => {
            if let Some(m) = triangle([a, b, c], ink, p.ctx().pixels_per_point().recip()) {
                p.add(m);
            }
        }
        _ => drop(p.add(Shape::convex_polygon(points.to_vec(), ink, Stroke::NONE))),
    }
}

/// One triangle whose edges fade out over a pixel. egui does that as well, but where a corner is very sharp it draws a line that reaches
/// far out of it, and here such corners are everywhere.
fn triangle(at: [Pos2; 3], ink: Color32, pixel: f32) -> Option<Mesh> {
    let [a, b, c] = at;
    let around = a.distance(b) + b.distance(c) + c.distance(a);
    let twice = ((b - a).x * (c - a).y - (b - a).y * (c - a).x).abs();
    if around <= 0.0 || twice / around < pixel * 0.02 {
        return None;
    }
    // The largest circle in it tells how far its edges can go inwards. In a thin one that is less than half a pixel, and it is seen less.
    let within = twice / around;
    let (soft, ink) = (pixel * 0.5, ink.gamma_multiply((within / (pixel * 0.5)).min(1.0)));
    let mut m = Mesh::default();
    for i in 0..3 {
        let (here, one, other) = (at[i], (at[(i + 1) % 3] - at[i]).normalized(), (at[(i + 2) % 3] - at[i]).normalized());
        let inwards = (one + other).normalized();
        // As far along the middle of the corner as takes one so far from both edges.
        let steep = (one.x * inwards.y - one.y * inwards.x).abs().max(1e-3);
        m.colored_vertex(here + inwards * (soft.min(within * 0.99) / steep), ink);
        m.colored_vertex(here - inwards * (soft / steep).min(pixel), Color32::TRANSPARENT);
    }
    m.add_triangle(0, 2, 4);
    for [i, j] in [[0, 2], [2, 4], [4, 0]] {
        m.add_triangle(i, j, i + 1);
        m.add_triangle(j, i + 1, j + 1);
    }
    Some(m)
}

/// A plate whose upper left and lower right corners are cut off.
pub fn corners(r: Rect, cut: f32) -> Vec<Pos2> {
    let k = cut.min(r.height() * 0.45);
    vec![pos2(r.left() + k, r.top()), r.right_top(), pos2(r.right(), r.bottom() - k), pos2(r.right() - k, r.bottom()), r.left_bottom(), pos2(r.left(), r.top() + k)]
}

/// How much of a corner is missing where a picture or a group of things lies on it.
fn missing(r: Rect) -> f32 {
    (r.height() * 0.1).clamp(5.0, 12.0)
}

pub fn card(p: &Painter, r: Rect) {
    facet(p, &corners(r, missing(r)), colour::card());
    p.add(Shape::closed_line(corners(r.shrink(0.5), missing(r)), Stroke::new(1.0_f32, colour::line())));
}

/// The same with a head as high as `head`.
pub fn headed(p: &Painter, r: Rect, head: f32) {
    card(p, r);
    let (k, top) = (missing(r), r.with_max_y(r.top() + head));
    facet(p, &[pos2(r.left() + k, r.top()), top.right_top(), top.right_bottom(), top.left_bottom(), pos2(r.left(), r.top() + k)], oklch(0.26, 0.08, 266.0));
    shards(p, top, 65.0, 2.0, 0.1, k);
    p.hline(r.x_range(), top.bottom() - 0.5, Stroke::new(1.0_f32, colour::line()));
    p.add(Shape::closed_line(corners(r.shrink(0.5), k), Stroke::new(1.0_f32, colour::line())));
}

/// Large triangles across `r`, each `wide`, which move slowly while there is music. Where they are depends on the place in the window, so
/// that they go on from one panel to the next. `cut` is what is missing of the upper left corner.
pub fn shards(p: &Painter, r: Rect, wide: f32, seed: f32, much: f32, cut: f32) {
    let r = r.intersect(p.clip_rect());
    if !r.is_positive() {
        return;
    }
    let p = p.with_clip_rect(r);
    let t = theme::turned();
    let along = |j: i32, off: f32, speed: f32, apart: f32| (j as f32 + off + 0.35 * (t * speed + j as f32 * apart + seed).sin()) * wide;
    let top = |j: i32| pos2(along(j, 0.0, 0.23, 1.7), r.top());
    let low = |j: i32| pos2(along(j, 0.5, 0.19, 2.3), r.bottom());
    for j in (r.left() / wide).floor() as i32 - 2..=(r.right() / wide).ceil() as i32 + 1 {
        let odd = j & 1 == 1;
        let down = if odd { light(blue(), much) } else { light(cyan(), much * 0.55) };
        let up = if odd { light(pink(), much * 0.45) } else { light(blue(), much * 0.5) };
        for (points, ink) in [([top(j), top(j + 1), low(j)], down), ([low(j), low(j + 1), top(j + 1)], up)] {
            let kept = beyond(&points, r.left() + r.top() + cut);
            if kept.len() > 2 {
                facet(&p, &kept, ink);
            }
        }
    }
}

/// The line below the head of a window.
pub fn below(p: &Painter, r: Rect) {
    p.hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0_f32, cyan().gamma_multiply(0.5)));
}

/// What of it is on the lower right of a slanting line, where x and y together are `least`.
fn beyond(points: &[Pos2], least: f32) -> Vec<Pos2> {
    let over = |q: Pos2| q.x + q.y - least;
    let mut kept = Vec::with_capacity(points.len() + 1);
    for (i, &a) in points.iter().enumerate() {
        let b = points[(i + 1) % points.len()];
        if over(a) >= 0.0 {
            kept.push(a);
        }
        if (over(a) >= 0.0) != (over(b) >= 0.0) {
            kept.push(a.lerp(b, over(a) / (over(a) - over(b))));
        }
    }
    kept
}

/// What is chosen among several: a plate of `ground` with a facet of each of the two colours.
pub fn chosen(p: &Painter, r: Rect, cut: f32, ground: Color32, [first, second]: [Color32; 2], edge: Color32) {
    let k = cut.min(r.height() * 0.45);
    let at = |x: f32, y: f32| r.min + vec2(x * r.width(), y * r.height());
    facet(p, &corners(r, k), ground);
    facet(p, &[pos2(r.left() + k, r.top()), at(0.6, 0.0), at(0.35, 1.0), at(0.0, 1.0), pos2(r.left(), r.top() + k)], first);
    facet(p, &[at(0.6, 0.0), at(1.0, 0.0), pos2(r.right(), r.bottom() - k), at(0.8, 0.6)], second);
    p.add(Shape::closed_line(corners(r.shrink(0.5), k), Stroke::new(1.0_f32, edge)));
}

/// The same in the colours that most of it has.
pub fn lit(p: &Painter, r: Rect, cut: f32, more: f32) {
    chosen(p, r, cut, oklch(0.38 + more, 0.13, 270.0), [light(cyan(), 0.2), light(pink(), 0.26)], cyan().gamma_multiply(0.8));
}

/// One of the three ways to hear a song. Each has its own colours, from the first, which is blue alone, to the last.
pub fn way(p: &Painter, r: Rect, cut: f32, which: usize) {
    match which {
        0 => chosen(p, r, cut, oklch(0.34, 0.13, 272.0), [light(blue(), 0.3), light(cyan(), 0.1)], oklch(0.66, 0.15, 272.0)),
        1 => chosen(p, r, cut, oklch(0.36, 0.1, 238.0), [light(cyan(), 0.25), light(blue(), 0.28)], oklch(0.82, 0.12, 205.0)),
        _ => chosen(p, r, cut, oklch(0.38, 0.14, 278.0), [light(cyan(), 0.16), light(pink(), 0.38)], oklch(0.78, 0.15, 325.0)),
    }
}

/// The line of what plays, in a list.
pub fn line(p: &Painter, r: Rect) {
    let at = |x: f32, y: f32| r.min + vec2(x * r.width(), y * r.height());
    p.rect_filled(r, 0.0, oklch(0.36, 0.13, 266.0));
    facet(p, &[at(0.0, 0.0), at(0.45, 0.0), at(0.3, 1.0), at(0.0, 1.0)], light(cyan(), 0.14));
    facet(p, &[at(0.45, 0.0), at(1.0, 0.0), at(0.7, 1.0), at(0.3, 1.0)], light(blue(), 0.16));
}

/// Something small that is lit: a cut plate with one facet.
pub fn chip(p: &Painter, r: Rect, more: f32) {
    let at = |x: f32, y: f32| r.min + vec2(x * r.width(), y * r.height());
    let k = 5.0;
    facet(p, &corners(r, k), oklch(0.38 + more, 0.12, 262.0));
    facet(p, &[pos2(r.left() + k, r.top()), at(0.7, 0.0), at(0.3, 1.0), at(0.0, 1.0), pos2(r.left(), r.top() + k)], light(cyan(), 0.16));
}

/// A cut stone with four corners. The upper half takes the light.
pub fn gem(p: &Painter, c: Pos2, half: Vec2, top: Color32, low: Color32) {
    let [left, right] = [c - vec2(half.x, 0.0), c + vec2(half.x, 0.0)];
    facet(p, &[c - vec2(0.0, half.y), right, c + vec2(0.0, half.y), left], low);
    facet(p, &[c - vec2(0.0, half.y), right, left], top);
}

/// What one moves along a line.
pub fn grip(p: &Painter, c: Pos2, half: Vec2) {
    gem(p, c, half, white(), oklch(0.75, 0.14, 235.0));
}

/// A switch with such a stone in it, which goes from one end, at 0, to the other.
pub fn switch(p: &Painter, r: Rect, t: f32) {
    let k = r.height() * 0.36;
    facet(p, &corners(r, k), colour::well());
    facet(p, &corners(r, k), oklch(0.44, 0.12, 240.0).gamma_multiply(t));
    p.add(Shape::closed_line(corners(r.shrink(0.5), k), Stroke::new(1.0_f32, colour::line())));
    let half = r.height() * 0.5;
    let c = pos2(r.left() + half + t * (r.width() - 2.0 * half), r.center().y);
    let [top, low] = if t > 0.5 { [oklch(0.93, 0.08, 205.0), colour::accent()] } else { [colour::quiet(), oklch(0.62, 0.06, 252.0)] };
    gem(p, c, Vec2::splat(half - 0.5), top, low);
}

/// The part of a knob that one takes hold of: a stone with ten corners, which turns with it.
pub fn stone(p: &Painter, c: Pos2, r: f32, at: f32, hot: bool) {
    let out = |k: usize| { let a = at + k as f32 * PI / 5.0; c + vec2(a.cos(), a.sin()) * r };
    let mid = |k: usize| { let a = at + (k as f32 + 0.5) * PI / 5.0; c + vec2(a.cos(), a.sin()) * r * 0.56 };
    facet(p, &std::array::from_fn::<_, 10, _>(out), oklch(if hot { 0.35 } else { 0.3 }, 0.1, 266.0));
    for k in 0..10 {
        let odd = k & 1 == 1;
        facet(p, &[out(k), out(k + 1), mid(k)], if odd { light(blue(), 0.34) } else { light(cyan(), 0.2) });
        facet(p, &[mid(k), out(k + 1), mid(k + 1)], if odd { light(cyan(), 0.1) } else { light(blue(), 0.24) });
    }
}

/// A key with eight corners.
pub fn key(p: &Painter, c: Pos2, r: f32, more: f32) {
    let out = |k: usize| { let a = (k as f32 + 0.5) * PI / 4.0; c + vec2(a.cos(), a.sin()) * r };
    facet(p, &std::array::from_fn::<_, 8, _>(out), oklch(0.3 + more, 0.09, 266.0));
    for k in 0..8 {
        facet(p, &[c, out(k), out(k + 1)], if k & 1 == 1 { light(blue(), 0.2) } else { light(cyan(), 0.07) });
    }
}

/// The figure itself: a cube with a low pyramid on each side. That makes 24 triangles, and every other one is white. `size` is half
/// of an edge of the cube.
pub fn solid(p: &Painter, c: Pos2, size: f32, strong: f32) {
    /// How far the tip of a pyramid is from the middle, for a cube whose sides are at 1.
    const TIP: f32 = 1.62;
    let t = theme::turned() * 0.8 + 0.4;
    let ((sin, cos), (tilt, over)) = (t.sin_cos(), (t * 0.7 + 0.5).sin_cos());
    let turned = |v: [f32; 3]| {
        let (x, z) = (v[0] * cos + v[2] * sin, v[2] * cos - v[0] * sin);
        [x, v[1] * over - z * tilt, v[1] * tilt + z * over]
    };
    let mut faces = Vec::with_capacity(24);
    for axis in 0..3 {
        for side in [-1.0, 1.0] {
            let at = |far: f32, a: f32, b: f32| {
                let mut v = [0.0; 3];
                (v[axis], v[(axis + 1) % 3], v[(axis + 2) % 3]) = (far * side, a, b);
                turned(v)
            };
            let tip = at(TIP, 0.0, 0.0);
            let round = [at(1.0, -1.0, -1.0), at(1.0, 1.0, -1.0), at(1.0, 1.0, 1.0), at(1.0, -1.0, 1.0)];
            faces.extend((0..4).map(|k| ([tip, round[k], round[(k + 1) % 4]], k & 1 == 1)));
        }
    }
    let near = |f: &[[f32; 3]; 3]| f.iter().map(|v| v[2]).sum::<f32>();
    faces.sort_by(|a, b| near(&a.0).total_cmp(&near(&b.0)));
    for (face, bright) in faces {
        let front = near(&face) > 0.0;
        let ink = if bright { white().gamma_multiply(if front { 0.5 } else { 0.2 }) } else { blue().gamma_multiply(if front { 0.72 } else { 0.5 }) };
        facet(p, &face.map(|v| c + vec2(v[0], v[1]) * size), ink.gamma_multiply(strong));
    }
}

/// How far something is, along a line of triangles.
pub fn band(p: &Painter, r: Rect, to: f32) {
    const EACH: f32 = 24.0;
    let part = r.with_max_x(to.clamp(r.left(), r.right()));
    let p = p.with_clip_rect(p.clip_rect().intersect(part));
    p.rect_filled(part, 0.0, oklch(0.6, 0.17, 257.0));
    for k in 0..(part.width() / EACH).ceil() as usize {
        let x = r.left() + k as f32 * EACH;
        facet(&p, &[pos2(x, r.top()), pos2(x + EACH, r.top()), pos2(x, r.bottom())], cyan());
    }
}

/// How strong something is now: two triangles, which lie or stand.
pub fn level(p: &Painter, r: Rect, ink: Color32) {
    // The sharp corners would reach out of it.
    let p = &p.with_clip_rect(p.clip_rect().intersect(r));
    if r.width() > r.height() {
        facet(p, &[r.right_top(), r.right_bottom(), r.left_bottom()], oklch(0.6, 0.17, 257.0));
    } else {
        facet(p, &[r.right_top(), r.right_bottom(), r.left_bottom()], ink.gamma_multiply(0.55));
    }
    facet(p, &[r.left_top(), r.right_top(), r.left_bottom()], ink);
}

/// One of the bars of the spectrum, `t` from the deepest to the highest tone. Its sharp corners reach a little out of it below.
pub fn bar(p: &Painter, r: Rect, t: f32) {
    facet(p, &[r.left_top(), r.right_top(), r.left_bottom()], light(oklch(0.74 + 0.06 * t, 0.13, 262.0 - 50.0 * t), 0.62));
    facet(p, &[r.right_top(), r.right_bottom(), r.left_bottom()], light(oklch(0.5, 0.17, 280.0 - 22.0 * t), 0.62));
}

/// Mountains along the lower edge of a window, which stand still. They are lower between `low`, where the timeline is.
pub fn ridge(p: &Painter, r: Rect, low: RangeInclusive<f32>) {
    const WIDE: f32 = 40.0;
    let some = |k: i32| ((k as f32 * 12.9898).sin() * 43_758.547).rem_euclid(1.0);
    let n = (r.width() / WIDE).ceil() as i32;
    let at = |j: f32| r.left() + j * WIDE;
    // How high it is there, and not from one step to the next.
    let much = |x: f32| {
        let within = (x - low.start()).min(low.end() - x);
        1.0 - 0.5 * theme::smooth(within / WIDE + 1.5)
    };
    let high = |j: i32| {
        let k = j as f32;
        (14.0 + 27.0 * ((k * 0.83 + 1.0).sin() * (k * 0.37 + 0.4).sin()).abs() + 12.0 * some(j + 5)) * much(at(k))
    };
    let top = |j: i32| pos2(at(j as f32 + 0.3 * some(j + 31)), r.bottom() - high(j) * 1.25);
    let mid = |j: i32| pos2(at(j as f32 + 0.5 + 0.35 * (some(j + 71) - 0.5)), r.bottom() - high(j) * 0.5);
    let foot = |j: i32| pos2(at(j as f32), r.bottom() + 1.0);
    // The light comes from the left, so what rises to the right lies in it.
    let face = |points: [Pos2; 3], k: i32, near: f32| {
        let up = (points[1].y - points[0].y) * if points[1].x > points[0].x { 1.0 } else { -1.0 } / 30.0;
        let lit = (0.45 + up * 0.8 + (some(k) - 0.5) * 0.35).clamp(0.0, 1.0);
        // In 32 steps, for each colour has to be worked out.
        let lit = (lit * 32.0).round() / 32.0;
        facet(p, &points, oklch(0.2 + 0.15 * lit * near, 0.075 + 0.06 * lit, 268.0 - 22.0 * lit));
    };
    for j in -1..=n {
        face([top(j), top(j + 1), mid(j)], j, 1.0);
        face([mid(j - 1), top(j), mid(j)], j + 40, 0.9);
        face([top(j), mid(j), foot(j)], j + 90, 0.7);
        face([mid(j), foot(j), foot(j + 1)], j + 140, 0.5);
        face([mid(j - 1), mid(j), foot(j)], j + 190, 0.6);
    }
    p.add(Shape::line((-1..=n + 1).map(top).collect(), Stroke::new(0.8_f32, cyan().gamma_multiply(0.34))));
}

/// What was heard a moment ago, behind the bars. Between two of the `tops` there are three triangles.
pub fn hills(p: &Painter, tops: &[Pos2], base: f32) {
    for (i, w) in tops.windows(2).enumerate() {
        let ([a, b], odd) = ([w[0], w[1]], i & 1 == 1);
        let m = pos2((a.x + b.x) * 0.5, base);
        facet(p, &[a, b, m], if odd { light(pink(), 0.26) } else { light(blue(), 0.4) });
        facet(p, &[pos2(a.x, base), a, m], light(blue(), 0.22));
        facet(p, &[b, pos2(b.x, base), m], light(pink(), 0.14));
    }
}

/// The room between a curve and the line in its middle.
pub fn under(p: &Painter, points: &[Pos2], middle: f32, ink: Color32) {
    let mut m = Mesh::default();
    for (i, w) in points.windows(2).enumerate() {
        let (n, odd) = (m.vertices.len() as u32, i & 1 == 1);
        let [a, b] = [pos2(w[0].x, middle), pos2(w[1].x, middle)];
        for (at, much) in [(w[0], [0.34, 0.6]), (w[1], [0.34, 0.6]), (a, [0.34, 0.6]), (w[1], [0.42, 0.22]), (b, [0.42, 0.22]), (a, [0.42, 0.22])] {
            m.colored_vertex(at, light(ink, much[usize::from(odd)]));
        }
        m.add_triangle(n, n + 1, n + 2);
        m.add_triangle(n + 3, n + 4, n + 5);
    }
    p.add(m);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_left_beyond_a_cut_corner() {
        let whole = [pos2(0.0, 0.0), pos2(10.0, 0.0), pos2(0.0, 10.0)];
        assert_eq!(beyond(&whole, -1.0), whole);
        assert!(beyond(&whole, 11.0).is_empty());
        let kept = beyond(&whole, 4.0);
        let wanted = [pos2(4.0, 0.0), pos2(10.0, 0.0), pos2(0.0, 10.0), pos2(0.0, 4.0)];
        assert!(kept.len() == 4 && kept.iter().zip(wanted).all(|(a, b)| a.distance(b) < 1e-4), "{kept:?}");
    }

    #[test]
    fn a_sharp_corner_does_not_reach_far() {
        // From a bar of the spectrum, and nearly from the side.
        for at in [[pos2(0.0, 0.0), pos2(7.0, 0.0), pos2(0.0, 300.0)], [pos2(0.0, 0.0), pos2(40.0, 0.3), pos2(0.0, 0.9)]] {
            let m = triangle(at, Color32::WHITE, 1.0).unwrap();
            assert!(Rect::from_points(&at).expand(1.01).contains_rect(m.calc_bounds()));
        }
        assert!(triangle([pos2(0.0, 0.0), pos2(9.0, 0.0), pos2(20.0, 0.0)], Color32::WHITE, 1.0).is_none());
    }

    #[test]
    fn a_plate_keeps_its_place_however_low_it_is() {
        for r in [Rect::from_min_size(pos2(3.0, 4.0), vec2(80.0, 40.0)), Rect::from_min_size(pos2(3.0, 4.0), vec2(80.0, 6.0))] {
            let all = corners(r, 12.0);
            assert_eq!(Rect::from_points(&all), r);
            assert!(all[5].y < all[4].y && all[1].y < all[2].y);
        }
    }
}
