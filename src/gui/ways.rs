//! The buttons for the three ways to hear a song. Each has the same tone on it, drawn as that way plays it: in steps, smooth,
//! and in the colours of the logo.
use super::{colour, line, widgets};
use eframe::egui::epaint::Tessellator;
use eframe::egui::{Align, Color32, FontId, Mesh, Painter, Pos2, Rect, Shape, Stroke, Ui, Vec2, pos2, vec2};
use std::f32::consts::TAU;
use wavelodia::engine::Mode;

/// How wide the wave is, how far it goes up and down, and the room between it and the name.
const WIDE: f32 = 22.0;
const HIGH: f32 = 6.0;
const GAP: f32 = 6.5;
/// The least room between two things in a button, and between them and its edge.
const LEAST: f32 = 4.0;

/// Returns the one that was chosen, if it is another than now.
pub fn show(ui: &mut Ui, now: Mode, size: Vec2, hint: impl Fn(usize) -> &'static str) -> Option<Mode> {
    let chosen = Mode::ALL.iter().position(|m| *m == now).unwrap_or(0);
    let draw = |p: &Painter, i: usize, r: Rect, on: bool, near: bool| button(p, Mode::ALL[i], r, on, near);
    widgets::pick(ui, Mode::ALL.len(), chosen, size, hint, draw).filter(|i| *i != chosen).map(|i| Mode::ALL[i])
}

fn button(p: &Painter, mode: Mode, r: Rect, on: bool, near: bool) {
    if on {
        face(p, mode, r);
    }
    let lit = on || near;
    let ink = if lit { colour::text() } else { colour::quiet() };
    let name = p.layout_no_wrap(mode.title().to_owned(), FontId::proportional(14.0), ink);
    let (left, gap) = places(r, name.size().x);
    wave(p, mode, pos2(left, r.center().y), on, lit);
    widgets::place(p, pos2(left + WIDE + gap, r.center().y), Align::Min, name, 14.0, ink);
}

/// Where the wave begins in the button, and how far from it the name is. What is seen of both stands in the middle: the line
/// begins a little before the wave does, for it is thick, and a name has some room behind its last letter.
fn places(r: Rect, name: f32) -> (f32, f32) {
    const BEFORE: f32 = 0.8;
    let gap = (r.width() - WIDE - name - 2.0 * LEAST).clamp(LEAST, GAP);
    (r.center().x - (WIDE + gap + name) * 0.5 + BEFORE, gap)
}

/// What lies behind the chosen one.
fn face(p: &Painter, mode: Mode, r: Rect) {
    let [fill, edge] = match mode {
        Mode::Original => [[colour::oklch(0.31, 0.055, 275.0); 2], [colour::oklch(0.52, 0.1, 275.0); 2]],
        Mode::Clean => [[colour::oklch(0.3, 0.05, 195.0); 2], [colour::oklch(0.5, 0.085, 190.0); 2]],
        Mode::Enhanced => [
            [colour::oklch(0.3, 0.07, 318.0), colour::oklch(0.35, 0.06, 45.0)],
            [colour::oklch(0.52, 0.13, 318.0), colour::oklch(0.66, 0.12, 65.0)],
        ],
    };
    let across = |[a, b]: [Color32; 2]| move |x: f32| between(a, b, (x - r.left()) / r.width());
    shaded(p, Shape::rect_filled(r, 6.0, Color32::WHITE), across(fill));
    shaded(p, Shape::rect_stroke(r.shrink(0.5), 6.0, Stroke::new(1.0_f32, Color32::WHITE)), across(edge));
}

/// The tone from `from` to the right. It is a little brighter than the lines in the window about the song, for it is small.
fn wave(p: &Painter, mode: Mode, from: Pos2, on: bool, lit: bool) {
    let seen = |ink: Color32| if lit { ink } else { between(colour::card(), ink, 0.68) };
    let smooth = || (0..=44).map(|i| i as f32 / 44.0).map(|t| from + vec2(t * WIDE, -HIGH * (t * TAU).sin()));
    match mode {
        Mode::Original => {
            let (points, thick) = steps(from, p.ctx().pixels_per_point());
            line::draw(p, points.into_iter(), &[Stroke::new(thick, seen(colour::oklch(0.68, 0.14, 275.0)))]);
        }
        Mode::Clean => round(p, smooth().collect(), 1.8, |_| seen(colour::oklch(0.72, 0.12, 190.0))),
        Mode::Enhanced => {
            let ink = |x: f32| seen(logo((x - from.x) / WIDE));
            if on {
                glow(p, smooth().step_by(2), ink);
            }
            round(p, smooth().collect(), 2.5, ink);
        }
    }
}

/// The colours of the logo, from its left end to its right.
fn logo(t: f32) -> Color32 {
    const MIDDLE: f32 = 0.45;
    let [left, middle, right] = [colour::oklch(0.64, 0.18, 312.0), colour::oklch(0.7, 0.18, 8.0), colour::oklch(0.82, 0.145, 74.0)];
    if t < MIDDLE { between(left, middle, t / MIDDLE) } else { between(middle, right, (t - MIDDLE) / (1.0 - MIDDLE)) }
}

/// The tone in steps, and how thick its line is. All of it lies on whole pixels, or some steps would look softer than others.
fn steps(from: Pos2, pixels: f32) -> (Vec<Pos2>, f32) {
    const LEVELS: [f32; 8] = [1.0, 2.0, 2.0, 1.0, -1.0, -2.0, -2.0, -1.0];
    let whole = |v: f32| (v * pixels).round().max(1.0);
    let (wide, high, thick) = (whole(WIDE / LEVELS.len() as f32), whole(HIGH / 2.0 - 0.1), whole(1.7));
    // A line of three pixels has its middle in the middle of a pixel, one of two between them.
    let on = |v: f32| (v * pixels - thick * 0.5).round() + thick * 0.5;
    let (left, middle) = (on(from.x + WIDE * 0.5 - wide * LEVELS.len() as f32 * 0.5 / pixels), on(from.y));
    let mut points: Vec<Pos2> = Vec::new();
    for (i, level) in LEVELS.into_iter().enumerate() {
        let y = middle - level * high;
        points.extend([i, i + 1].map(|i| pos2(left + i as f32 * wide, y) / pixels));
    }
    points.dedup();
    (points, thick / pixels)
}

/// A line with round ends, whose colour depends on how far to the right it is.
fn round(p: &Painter, points: Vec<Pos2>, thick: f32, ink: impl Fn(f32) -> Color32) {
    let ends = [points[0], points[points.len() - 1]].map(|at| Shape::circle_filled(at, thick * 0.5, Color32::WHITE));
    shaded(p, Shape::line(points, Stroke::new(thick, Color32::WHITE)), &ink);
    shaded(p, Shape::Vec(ends.into()), &ink);
}

/// The light that a line throws on what is behind it: soft spots close to each other.
fn glow(p: &Painter, points: impl Iterator<Item = Pos2>, ink: impl Fn(f32) -> Color32) {
    const FAR: f32 = 6.0;
    const CORNERS: u32 = 12;
    let mut m = Mesh::default();
    for at in points {
        let middle = m.vertices.len() as u32;
        m.colored_vertex(at, ink(at.x).gamma_multiply(0.1));
        for i in 0..CORNERS {
            m.colored_vertex(at + Vec2::angled(TAU * i as f32 / CORNERS as f32) * FAR, Color32::TRANSPARENT);
            m.add_triangle(middle, middle + 1 + i, middle + 1 + (i + 1) % CORNERS);
        }
    }
    p.add(m);
}

/// A white shape in colours that depend on how far to the right they are. egui has one colour for each shape.
fn shaded(p: &Painter, shape: Shape, ink: impl Fn(f32) -> Color32) {
    let mut m = Mesh::default();
    let options = p.ctx().tessellation_options(|o| *o);
    Tessellator::new(p.ctx().pixels_per_point(), options, [1, 1], Vec::new()).tessellate_shape(shape, &mut m);
    for v in &mut m.vertices {
        v.color = ink(v.pos.x).gamma_multiply(f32::from(v.color.a()) / 255.0);
    }
    p.add(m);
}

fn between(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round() as u8;
    Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::RawInput;

    #[test]
    fn wave_and_name_have_room_in_their_button() {
        for ctx in crate::looks() {
            let _ = ctx.run(RawInput::default(), |ctx| {
                let r = Rect::from_min_size(pos2(3.0, 3.0), vec2(crate::MODE + 2.0, 26.0));
                for m in Mode::ALL {
                    let name = ctx.fonts(|f| f.layout_no_wrap(m.title().to_owned(), FontId::proportional(14.0), Color32::WHITE)).size().x;
                    let (left, gap) = places(r, name);
                    assert!(left >= r.left() + LEAST - 0.01 && gap >= LEAST, "{}: {name} wide, begins at {left} with {gap} between", m.title());
                }
            });
        }
    }

    #[test]
    fn the_steps_lie_on_whole_pixels() {
        for pixels in [1.0, 1.25, 1.5, 1.75, 2.0, 3.0] {
            let (points, thick) = steps(pos2(910.3, 29.7), pixels);
            let edges = points.iter().flat_map(|p| [p.x, p.y]).map(|v| (v - thick * 0.5) * pixels);
            assert!(edges.clone().all(|e| (e - e.round()).abs() < 0.01), "{pixels}: {:?}", edges.collect::<Vec<_>>());
            let wide = points[points.len() - 1].x - points[0].x;
            assert!((wide - WIDE).abs() < 3.0, "{pixels}: {wide} wide");
        }
    }
}
