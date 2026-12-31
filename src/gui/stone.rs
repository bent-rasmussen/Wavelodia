//! The shapes of the theme Sandstone: all of the window is one stone in daylight. What shows something is cut into it, and what can be
//! pressed stands a little out of it. The light comes from above.
use super::colour::{self, oklch};
use super::drawn::{self, Sheet};
use super::theme::{self, Theme};
use super::ways::between;
use super::{line, widgets};
use eframe::egui::epaint::Shadow;
use eframe::egui::{Color32, ColorImage, Id, Mesh, Painter, Pos2, Rect, Stroke, TextureHandle, TextureOptions, TextureWrapMode, Vec2, pos2, vec2};
use std::f32::consts::PI;
use std::hash::{DefaultHasher, Hash as _, Hasher as _};

pub fn on() -> bool {
    theme::now() == Theme::Stone
}

fn dark(much: f32) -> Color32 {
    oklch(0.42, 0.045, 55.0).gamma_multiply(much)
}

/// Where an edge takes the light.
fn bright(much: f32) -> Color32 {
    oklch(0.99, 0.015, 90.0).gamma_multiply(much)
}

/// Letters on burnt clay.
pub fn pale() -> Color32 {
    oklch(0.96, 0.02, 82.0)
}

/// The letters of the display, which are cut into it.
pub fn letters() -> Color32 {
    oklch(0.36, 0.05, 46.0)
}

/// Points around a plate, each with the way out from there.
pub fn around(r: Rect, round: f32) -> impl Iterator<Item = (Pos2, Vec2)> {
    const EACH: usize = 6;
    let round = round.min(r.width() * 0.5).min(r.height() * 0.5);
    let inner = r.shrink(round);
    [(inner.right_top(), -0.5), (inner.right_bottom(), 0.0), (inner.left_bottom(), 0.5), (inner.left_top(), 1.0)].into_iter().flat_map(move |(c, from)| {
        (0..=EACH).map(move |i| {
            let (sin, cos) = ((from + 0.5 * i as f32 / EACH as f32) * PI).sin_cos();
            (c + vec2(cos, sin) * round, vec2(cos, sin))
        })
    })
}

/// A plate that is `top` above and `bottom` below.
pub fn graded(p: &Painter, r: Rect, round: f32, [top, bottom]: [Color32; 2]) {
    // This one has the soft edge, which a mesh has not.
    p.rect_filled(r, round, between(top, bottom, 0.5));
    let inner = r.shrink(0.5);
    let mut m = Mesh::default();
    around(inner, round).for_each(|(at, _)| m.colored_vertex(at, between(top, bottom, (at.y - inner.top()) / inner.height().max(1.0))));
    (2..m.vertices.len() as u32).for_each(|i| m.add_triangle(0, i - 1, i));
    p.add(m);
}

/// A shadow from each point to the one it ends at, and how dark it begins.
fn strip(m: &mut Mesh, edge: impl Iterator<Item = (Pos2, Pos2, f32)>) {
    let first = m.vertices.len() as u32;
    for (from, to, much) in edge {
        m.colored_vertex(from, dark(much.max(0.0)));
        m.colored_vertex(to, Color32::TRANSPARENT);
    }
    for i in (first..m.vertices.len() as u32 - 2).step_by(2) {
        m.add_triangle(i, i + 1, i + 2);
        m.add_triangle(i + 1, i + 2, i + 3);
    }
}

/// Something cut into the stone. The edge above throws a shadow into it, and the one below is in the light.
pub fn hollow(p: &Painter, r: Rect, round: f32, ground: Color32) {
    p.rect_filled(r, round, ground);
    let all: Vec<Pos2> = around(r, round).map(|(at, _)| at).collect();
    let deep = (r.height() * 0.3).min(7.0);
    let aside = (r.width() * 0.3).min(5.0);
    let mut m = Mesh::default();
    // Straight down from the edge above, and straight in from the one to the left, or it would lie over itself in a small corner.
    let corner = all.len() / 4;
    strip(&mut m, all[3 * corner..].iter().chain(&all[..corner]).map(|at| (*at, pos2(at.x, at.y.max(r.top() + deep)), 0.27 * (1.0 - (at.y - r.top()) / deep))));
    strip(&mut m, all[2 * corner..].iter().map(|at| (*at, pos2(at.x.max(r.left() + aside), at.y), 0.12 * (1.0 - (at.x - r.left()) / aside))));
    p.add(m);
    p.hline(r.left() + round..=r.right() - round, r.bottom() + 0.5, Stroke::new(1.0_f32, bright(0.8)));
}

fn shadow(p: &Painter, r: Rect, round: f32, [down, blur, much]: [f32; 3]) {
    p.add(Shadow { offset: vec2(0.0, down), blur, spread: 0.0, color: dark(much) }.as_shape(r, round));
}

/// Something that stands out of the stone. `more` is how much lighter it is than at rest.
pub fn lifted(p: &Painter, r: Rect, round: f32, more: f32) {
    let r = r.with_max_y(r.bottom() - 1.0);
    shadow(p, r, round, [2.0, 5.0, 0.42]);
    graded(p, r, round, [oklch((0.945 + more).min(0.985), 0.016, 84.0), oklch((0.88 + more).min(0.96), 0.023, 78.0)]);
}

/// The large plate that the knobs are on, with a line below its name.
pub fn headed(p: &Painter, r: Rect, head: f32) {
    shadow(p, r, 7.0, [2.0, 8.0, 0.32]);
    graded(p, r, 7.0, [oklch(0.93, 0.017, 84.0), oklch(0.887, 0.022, 79.0)]);
    grain(p, r.shrink(2.0));
    cut(p, [pos2(r.left() + 14.0, r.top() + head - 1.0), pos2(r.right() - 14.0, r.top() + head - 1.0)]);
}

/// A thin line in the stone, dark with a light one beside it.
pub fn cut(p: &Painter, [a, b]: [Pos2; 2]) {
    let off = if a.x == b.x { vec2(1.0, 0.0) } else { vec2(0.0, 1.0) };
    p.line_segment([a, b], Stroke::new(1.0_f32, dark(0.32)));
    p.line_segment([a + off, b + off], Stroke::new(1.0_f32, bright(0.75)));
}

/// The stone itself. It is a little darker down to the right, over the whole window and not in each panel for itself.
pub fn ground(p: &Painter, r: Rect) {
    let all = p.ctx().screen_rect();
    let mut m = Mesh::default();
    for at in [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()] {
        let t = ((at.x - all.left()) / all.width().max(1.0) * 0.4 + (at.y - all.top()) / all.height().max(1.0) * 0.6).clamp(0.0, 1.0);
        m.colored_vertex(at, between(oklch(0.92, 0.018, 84.0), oklch(0.862, 0.025, 77.0), t));
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(m);
    grain(p, r);
}

/// The fine specks that sandstone has: a small picture side by side with itself.
pub fn grain(p: &Painter, r: Rect) {
    const SIDE: usize = 96;
    let id = Id::new("sandstone");
    let ctx = p.ctx();
    let picture = ctx.data(|d| d.get_temp::<TextureHandle>(id)).unwrap_or_else(|| {
        let mut image = ColorImage::new([SIDE; 2], Color32::TRANSPARENT);
        let mut seed = 0x2545_f491_u32;
        for i in 0..1500 {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            image.pixels[seed as usize % (SIDE * SIDE)] = match i % 3 { 0 => dark(0.12), 1 => bright(0.22), _ => dark(0.06) };
        }
        let made = ctx.load_texture("sandstone", image, TextureOptions { wrap_mode: TextureWrapMode::Repeat, ..TextureOptions::NEAREST });
        ctx.data_mut(|d| d.insert_temp(id, made.clone()));
        made
    });
    let part = |at: Pos2| (at.to_vec2() * ctx.pixels_per_point() / SIDE as f32).to_pos2();
    let mut m = Mesh::with_texture(picture.id());
    m.add_rect_with_uv(r, Rect::from_min_max(part(r.min), part(r.max)), Color32::WHITE);
    p.add(m);
}

/// The band at the top of a window, which is the same stone up to a line.
pub fn band(p: &Painter, r: Rect) {
    let r = r.intersect(p.clip_rect());
    ground(p, r);
    cut(p, [pos2(r.left(), r.bottom() - 1.5), pos2(r.right(), r.bottom() - 1.5)]);
}

/// Something round that stands out, such as a knob or what one moves along a line.
pub fn dome(p: &Painter, c: Pos2, r: f32, more: f32) {
    widgets::shade(p, c + vec2(0.0, r * 0.17), r * 0.85, r * 0.42, 62);
    widgets::disc(p, c, r, oklch((0.965 + more).min(0.99), 0.012, 86.0), oklch(0.845 + more, 0.029, 75.0));
}

/// The part of a knob that one takes hold of, with a dish in it.
pub fn cap(p: &Painter, c: Pos2, r: f32, at: f32, hot: bool, ink: Color32) {
    dome(p, c, r, if hot { 0.02 } else { 0.0 });
    widgets::disc(p, c, r * 0.76, oklch(0.888, 0.021, 79.0), oklch(0.938, 0.016, 84.0));
    let d = vec2(at.cos(), at.sin());
    p.line_segment([c + d * r * 0.34, c + d * r * 0.68], Stroke::new(2.4_f32, ink));
}

/// A round key. The one in the middle is of burnt clay.
pub fn key(p: &Painter, c: Pos2, r: f32, middle: bool, able: bool, more: f32) {
    if middle {
        widgets::shade(p, c + vec2(0.0, 3.0), r * 0.9, r * 0.36, 80);
        let [top, bottom] = [oklch(0.62 + more, 0.135, 42.0), oklch(0.47 + more, 0.12, 36.0)].map(|k| if able { k } else { between(colour::panel(), k, 0.4) });
        widgets::disc(p, c, r, top, bottom);
    } else {
        dome(p, c, r, more.min(0.02));
    }
}

/// `t` is 0 when it is off and 1 when it is on, and between them on its way.
pub fn switch(p: &Painter, r: Rect, t: f32) {
    let round = r.height() * 0.5;
    hollow(p, r, round, between(colour::well(), oklch(0.6, 0.12, 42.0), t));
    dome(p, pos2(r.left() + round + t * (r.width() - 2.0 * round), r.center().y), round * 0.8, 0.0);
}

/// A groove with clay in it up to `x`: the timeline, the volume and the meters.
pub fn groove(p: &Painter, r: Rect, x: f32) {
    let round = r.height() * 0.5;
    hollow(p, r, round, colour::well());
    if x > r.left() + 1.0 {
        graded(p, r.with_max_x(x), round, [oklch(0.49, 0.12, 38.0), oklch(0.58, 0.125, 42.0)]);
    }
}

/// How loud a voice is.
pub fn level(p: &Painter, r: Rect, top: f32, ink: Color32) {
    let r = r.expand2(vec2(0.0, 0.5));
    hollow(p, r, 2.0, colour::well());
    p.rect_filled(r.with_min_y(top), 2.0, ink);
}

/// What one moves along a line, with a dot of clay.
pub fn grip(p: &Painter, c: Pos2, r: f32) {
    dome(p, c, r, 0.0);
    p.circle_filled(c, r * 0.3, colour::accent());
}

/// The line of what plays, in a list.
pub fn row(p: &Painter, r: Rect) {
    hollow(p, r.with_max_y(r.bottom() - 1.0), 4.0, oklch(0.845, 0.045, 62.0));
}

/// A chip that is on.
pub fn chip(p: &Painter, r: Rect, more: f32) {
    p.rect_filled(r, 4.0, oklch(0.52 + more, 0.125, 38.0));
    p.hline(r.left() + 4.0..=r.right() - 4.0, r.top() + 0.5, Stroke::new(1.0_f32, oklch(0.68, 0.12, 42.0)));
}

/// One of the bars of the spectrum, `t` from the deepest to the highest tone.
pub fn bar(m: &mut Mesh, r: Rect, t: f32) {
    widgets::graded(m, r, oklch(0.5 + 0.06 * t, 0.13 - 0.02 * t, 34.0 + 22.0 * t), oklch(0.75, 0.065, 58.0 + 10.0 * t));
    if r.width() > 3.0 {
        let [left, right] = [oklch(0.35, 0.07, 40.0).gamma_multiply(0.35), bright(0.6)];
        widgets::graded(m, r.with_max_x(r.left() + 1.0), left, left);
        widgets::graded(m, r.with_min_x(r.right() - 0.8), right, right);
    }
}

/// The line over what was heard a moment ago.
pub fn crest() -> Color32 {
    dark(0.62)
}

/// How many furrows lie on each side of a wave. Where there are many voices there is neither room nor time for them.
pub fn furrows(voices: usize, high: f32) -> usize {
    if high < 40.0 || voices > 16 { 0 } else if voices > 8 { 1 } else if voices > 4 { 2 } else { 3 }
}

/// A wave as it is drawn into sand with a rake: beside it are furrows, each a little softer than the one before.
pub fn raked(p: &Painter, points: &[Pos2], middle: f32, furrows: usize) {
    // Every fourth point is enough, for none of them has sharp corners.
    const EACH: usize = 4;
    let mut sums = vec![0.0; points.len() + 1];
    (0..points.len()).for_each(|i| sums[i + 1] = sums[i] + points[i].y - middle);
    for k in 1..=furrows {
        let (wide, soft) = (k * 9, 0.8_f32.powi(k as i32));
        let mean = |i: usize| {
            let (a, b) = (i.saturating_sub(wide), (i + wide + 1).min(points.len()));
            (sums[b] - sums[a]) / (b - a) as f32 * soft
        };
        for side in [-1.0, 1.0] {
            let off = middle + side * k as f32 * 6.2;
            let along = |more: f32| (0..points.len()).step_by(EACH).map(move |i| pos2(points[i].x, off + more + mean(i)));
            line::draw(p, along(1.0), &[Stroke::new(1.0_f32, bright(0.75))]);
            line::draw(p, along(0.0), &[Stroke::new(1.0_f32, dark(0.34 - 0.06 * k as f32))]);
        }
    }
}

/// The large round keys below the list as stones: how far each is from the one in the middle, and how large it is.
const STONES: [(f32, f32); 3] = [(0.0, 24.0), (-54.0, 18.0), (54.0, 18.0)];
/// The small ones beside them.
const PEBBLE: f32 = 14.0;
/// How far the furrows are from each other where nothing is in their way.
const APART: f32 = 5.4;

/// How far the furrows are from the middle line at `x`, from the nearest of so many to the farthest. They go around the stones as water would.
fn around_stones(x: f32, rows: usize, small: [f32; 2]) -> Vec<f32> {
    const STEP: f32 = 0.5;
    let pebbles = small.into_iter().flat_map(|at| [(-at, PEBBLE), (at, PEBBLE)]);
    let flow = |y: f32| STONES.into_iter().chain(pebbles.clone()).fold(y, |sum, (at, r)| sum - (r + 3.0).powi(2) * y / ((x - at).powi(2) + y * y));
    let far = rows as f32 * APART + 42.0;
    let (mut y, mut now, mut found) = (far, flow(far), vec![0.0; rows]);
    // From far out inwards, for behind the edge of a stone it goes on in another way.
    for (k, place) in found.iter_mut().enumerate().rev() {
        let level = (k as f32 + 0.5) * APART;
        while y > STEP {
            let next = flow(y - STEP);
            if next <= level {
                break;
            }
            (y, now) = (y - STEP, next);
        }
        let next = flow(y - STEP);
        *place = y - STEP * ((now - level) / (now - next).max(1e-3)).clamp(0.0, 1.0);
    }
    found
}

/// Sand around the keys below the list, drawn with a rake, as beside the waves. Each song has furrows of its own, and when one begins, the
/// rake goes over the sand once. `c` is the middle of the keys, and `small` how far the small ones are from it.
pub fn garden(p: &Painter, r: Rect, c: Pos2, small: [f32; 2]) {
    let t = (theme::since() / 1.9).min(1.0);
    let edge = r.left() - 30.0 + (r.width() + 68.0) * theme::smooth(t);
    let [now, before] = theme::picks();
    for (pick, part) in [(before, r.with_min_x(edge.max(r.left()))), (now, r.with_max_x(edge.min(r.right())))] {
        if part.width() > 0.0 {
            let mut key = DefaultHasher::new();
            (pick, (c.x - r.left()).round() as i32, (c.y - r.top()).round() as i32, small[1] as i32).hash(&mut key);
            drawn::show(&p.with_clip_rect(p.clip_rect().intersect(part)), "furrows", key.finish(), r, |s| rake(s, c - r.min, pick, small));
        }
    }
}

fn rake(s: &mut Sheet, c: Vec2, pick: usize, small: [f32; 2]) {
    let [long, from] = [0, 1].map(|n| drawn::chance(pick as u32, n));
    let long = 84.0 + 246.0 * long;
    let much = 0.5 + long / 60.0;
    let fine = s.fine;
    let wide = s.size[0] as f32 / fine;
    // As many as there is room for, and one more, for they swing.
    let rows = (c.y / APART + 0.5).ceil() as usize + 1;
    let columns: Vec<Vec<f32>> = (0..=s.size[0]).map(|px| {
        let x = px as f32 / fine - c.x;
        let (found, swing) = (around_stones(x, rows, small), much * ((x / long + from) * 2.0 * PI).sin());
        // Close to the stones they hardly swing, or they would run into them.
        found.iter().enumerate().flat_map(|(k, y)| [-1.0, 1.0].map(|side| c.y + side * y + swing * (0.35 + 0.65 * theme::smooth(k as f32 / 5.0)))).collect()
    }).collect();
    for (off, much) in [(0.95, 0.8), (0.0, 0.27)] {
        for px in 0..s.size[0] {
            for (y, next) in columns[px].iter().zip(&columns[px + 1]) {
                // They fade out towards the line at the right, and below the list.
                let seen = ((wide - px as f32 / fine) / 90.0).clamp(0.0, 1.0) * theme::smooth((y + 2.0) / 13.0);
                let steep = ((next - y) * fine).hypot(1.0);
                let ink = if off > 0.0 { bright(much * seen) } else { dark(much * seen) };
                s.across(px, (y + off) * fine, 0.95 * fine * steep, ink);
            }
        }
    }
}

/// The light on the lower side of a wave.
pub fn lower(points: impl Iterator<Item = Pos2> + Clone, p: &Painter) {
    line::draw(p, points.map(|at| at + vec2(0.0, 1.3)), &[Stroke::new(1.6_f32, bright(0.95))]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    #[test]
    fn no_furrow_goes_through_a_key_or_another_furrow() {
        // Where the list is wide, and where it is narrow.
        const SMALL: [f32; 2] = [98.0, 138.0];
        for small in [SMALL, [91.0, 124.0]] {
            for x in -240..=240 {
                let rows = around_stones(x as f32, 9, small);
                assert!(rows.windows(2).all(|w| w[1] - w[0] > 0.8), "{x}: {rows:?}");
                for (at, r) in STONES.into_iter().chain(small.into_iter().flat_map(|at| [(at, PEBBLE), (-at, PEBBLE)])) {
                    assert!(rows[0].hypot(x as f32 - at) > r + 1.0, "{x}: {} at {at}", rows[0]);
                }
            }
        }
        // Far from them they lie as far apart as they were drawn.
        let far = around_stones(-900.0, 9, SMALL);
        assert!((far[8] - 8.5 * APART).abs() < 0.3 && (far[0] - 0.5 * APART).abs() < 0.1, "{far:?}");
    }

    #[test]
    fn a_plate_goes_once_around() {
        let r = Rect::from_min_size(pos2(10.0, 20.0), vec2(100.0, 30.0));
        for round in [0.0, 6.0, 15.0, 80.0] {
            let all: Vec<_> = around(r, round).collect();
            assert!(all.iter().all(|(at, _)| r.expand(0.01).contains(*at)), "{round}");
            // Seen from the middle they all follow each other the same way, or parts of it would be drawn twice.
            let turned: f32 = all.iter().zip(all.iter().cycle().skip(1)).map(|((a, _), (b, _))| {
                let [a, b] = [a, b].map(|at| (*at - r.center()).angle());
                (b - a + PI).rem_euclid(TAU) - PI
            }).sum();
            assert!((turned - TAU).abs() < 1e-3, "{round}: {turned}");
        }
    }
}
