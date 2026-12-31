//! The buttons for the three ways to hear a song. Each has the same tone on it, drawn as that way plays it: in steps, smooth,
//! and in the colours of the logo.
use super::{colour, glenz, line, lamp, sand, stone, theme, widgets};
use eframe::egui::epaint::Tessellator;
use eframe::egui::{Align, Color32, FontId, Mesh, Painter, Pos2, Rect, Shape, Stroke, Ui, Vec2, pos2, vec2};
use std::f32::consts::TAU;
use wavelodia::engine::Mode;

/// How wide the wave is, how far it goes up and down, how thick it is, and the room between it and the name.
const WIDE: f32 = 22.0;
const HIGH: f32 = 6.0;
const THICK: f32 = 1.9;
const GAP: f32 = 6.5;

/// Returns the one that was chosen, if it is another than now.
pub fn show(ui: &mut Ui, now: Mode, size: Vec2, hint: impl Fn(usize) -> &'static str) -> Option<Mode> {
    let chosen = Mode::ALL.iter().position(|m| *m == now).unwrap_or(0);
    let names = Mode::ALL.map(|m| ui.painter().layout_no_wrap(m.title().to_owned(), FontId::proportional(14.0), Color32::WHITE).size().x);
    let wide = widths(names, size.x - 2.0 * widgets::RIM, ui.ctx().pixels_per_point());
    let draw = |p: &Painter, i: usize, r: Rect, on: bool, near: bool| button(p, Mode::ALL[i], r, on, near);
    widgets::pick(ui, &wide, chosen, size.y, hint, draw).filter(|i| *i != chosen).map(|i| Mode::ALL[i])
}

/// How large all three are without their names.
pub const SMALL: Vec2 = vec2(108.0, 32.0);

/// The same without names, for where there is little room.
pub fn small(ui: &mut Ui, now: Mode, hint: impl Fn(usize) -> &'static str) -> Option<Mode> {
    let chosen = Mode::ALL.iter().position(|m| *m == now).unwrap_or(0);
    let draw = |p: &Painter, i: usize, r: Rect, on: bool, near: bool| {
        if on {
            face(p, Mode::ALL[i], r);
        }
        wave(p, Mode::ALL[i], pos2(r.center().x - WIDE * 0.5, r.center().y), on || near);
    };
    widgets::pick(ui, &[(SMALL.x - 2.0 * widgets::RIM) / 3.0; 3], chosen, SMALL.y, hint, draw).filter(|i| *i != chosen).map(|i| Mode::ALL[i])
}

/// How wide each button is: what is in it, and the same room at both ends of all of them. They end on whole pixels, or their edges
/// would be blurred.
fn widths(names: [f32; 3], room: f32, pixels: f32) -> [f32; 3] {
    let spare = (room - names.iter().map(|n| WIDE + GAP + n).sum::<f32>()) / 3.0;
    let [first, second, _] = names.map(|n| ((WIDE + GAP + n + spare) * pixels).round() / pixels);
    [first, second, room - first - second]
}

fn button(p: &Painter, mode: Mode, r: Rect, on: bool, near: bool) {
    if on {
        face(p, mode, r);
    }
    let lit = on || near;
    let ink = if on && theme::light() { colour::accent() } else if lit { colour::text() } else { colour::quiet() };
    let name = p.layout_no_wrap(mode.title().to_owned(), FontId::proportional(14.0), ink);
    // What is seen of both stands in the middle: the line begins a little before the wave does, for it is thick, and a name has some
    // room behind its last letter.
    let left = r.center().x - (WIDE + GAP + name.size().x) * 0.5 + 0.8;
    wave(p, mode, pos2(left, r.center().y), lit);
    widgets::place(p, pos2(left + WIDE + GAP, r.center().y), Align::Min, name, 14.0, ink);
}

/// What lies behind the chosen one. All three are equally strong.
fn face(p: &Painter, mode: Mode, r: Rect) {
    if theme::case() {
        theme::plain_key(p, theme::in_line(r), 0.29);
        return;
    }
    if glenz::on() {
        glenz::way(p, r, widgets::PIECE_ROUND * 1.2, Mode::ALL.iter().position(|m| *m == mode).unwrap_or(0));
        return;
    }
    if stone::on() {
        stone::lifted(p, r, widgets::PIECE_ROUND + 1.0, 0.01);
        return;
    }
    if lamp::on() {
        lamp::chosen(p, r, 0.0);
        return;
    }
    if sand::on() {
        sand::chosen(p, r, widgets::PIECE_ROUND, 0.0, colour::mode(mode));
        return;
    }
    let (fill, edge) = match mode {
        Mode::Original => (colour::oklch(0.31, 0.055, 275.0), colour::oklch(0.52, 0.1, 275.0)),
        Mode::Clean => (colour::oklch(0.3, 0.05, 195.0), colour::oklch(0.5, 0.085, 190.0)),
        Mode::Enhanced => (colour::oklch(0.31, 0.055, 340.0), colour::oklch(0.53, 0.1, 345.0)),
    };
    p.rect_filled(r, widgets::PIECE_ROUND, fill);
    p.rect_stroke(r.shrink(0.5), widgets::PIECE_ROUND, Stroke::new(1.0_f32, edge));
}

/// The tone from `from` to the right. It is a little brighter than the lines in the window about the song, for it is small.
fn wave(p: &Painter, mode: Mode, from: Pos2, lit: bool) {
    // On light plastic they have to be darker.
    let ink = |l: f32, c: f32, h: f32| if sand::on() || stone::on() || lamp::on() { colour::mode(mode) } else { colour::oklch(if theme::case() { l - 0.16 } else { l }, c, h) };
    let seen = |ink: Color32| if lit { ink } else { between(colour::card(), ink, 0.68) };
    let smooth = || (0..=44).map(|i| i as f32 / 44.0).map(|t| from + vec2(t * WIDE, -HIGH * (t * TAU).sin()));
    match mode {
        Mode::Original => {
            let (points, thick) = steps(from, p.ctx().pixels_per_point());
            line::draw(p, points.into_iter(), &[Stroke::new(thick, seen(ink(0.68, 0.14, 275.0)))]);
        }
        Mode::Clean => round(p, smooth().collect(), |_| seen(ink(0.72, 0.12, 190.0))),
        Mode::Enhanced => round(p, smooth().collect(), |x| seen(if sand::on() || stone::on() || lamp::on() { colour::mode(mode) } else { logo((x - from.x) / WIDE) })),
    }
}

/// The colours of the logo, from its left end to its right.
fn logo(t: f32) -> Color32 {
    const MIDDLE: f32 = 0.45;
    let [left, middle, right] = if theme::case() {
        [colour::oklch(0.5, 0.2, 312.0), colour::oklch(0.58, 0.21, 8.0), colour::oklch(0.68, 0.16, 60.0)]
    } else {
        [colour::oklch(0.64, 0.18, 312.0), colour::oklch(0.7, 0.18, 8.0), colour::oklch(0.82, 0.145, 74.0)]
    };
    if t < MIDDLE { between(left, middle, t / MIDDLE) } else { between(middle, right, (t - MIDDLE) / (1.0 - MIDDLE)) }
}

/// The tone in steps, and how thick its line is. All of it lies on whole pixels, or some steps would look softer than others.
fn steps(from: Pos2, pixels: f32) -> (Vec<Pos2>, f32) {
    const LEVELS: [f32; 8] = [1.0, 2.0, 2.0, 1.0, -1.0, -2.0, -2.0, -1.0];
    let whole = |v: f32| (v * pixels).round().max(1.0);
    let (wide, high, thick) = (whole(WIDE / LEVELS.len() as f32), whole(HIGH / 2.0 - 0.1), whole(THICK - 0.2));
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
fn round(p: &Painter, points: Vec<Pos2>, ink: impl Fn(f32) -> Color32) {
    let ends = [points[0], points[points.len() - 1]].map(|at| Shape::circle_filled(at, THICK * 0.5, Color32::WHITE));
    shaded(p, Shape::line(points, Stroke::new(THICK, Color32::WHITE)), &ink);
    shaded(p, Shape::Vec(ends.into()), &ink);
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

pub fn between(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round() as u8;
    Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::RawInput;

    #[test]
    fn all_three_have_the_same_room_around_what_is_in_them() {
        for ctx in crate::looks() {
            let _ = ctx.run(RawInput::default(), |ctx| {
                let names = Mode::ALL.map(|m| ctx.fonts(|f| f.layout_no_wrap(m.title().to_owned(), FontId::proportional(14.0), Color32::WHITE)).size().x);
                for pixels in [1.0, 1.25, 1.5, 2.0] {
                    let room = crate::MODES - 2.0 * widgets::RIM;
                    let wide = widths(names, room, pixels);
                    assert!((wide.iter().sum::<f32>() - room).abs() < 0.01);
                    let around: Vec<f32> = wide.iter().zip(names).map(|(w, n)| (w - WIDE - GAP - n) * 0.5).collect();
                    assert!(around.iter().all(|a| *a > 9.0 && (a - around[0]).abs() <= 1.0 / pixels), "{pixels}: {around:?} around {names:?}");
                }
            });
        }
    }

    /// The field is narrower than it was. Names of our own are never cut short in it, also when a knob was turned.
    #[test]
    fn the_names_of_our_presets_fit_their_field() {
        for ctx in crate::looks() {
            let _ = ctx.run(RawInput::default(), |ctx| {
                for p in wavelodia::preset::built_in() {
                    let name = format!("{}{}", p.name, crate::text::EDITED);
                    let wide = ctx.fonts(|f| f.layout_no_wrap(name.clone(), FontId::proportional(14.0), Color32::WHITE)).size().x;
                    assert!(wide < crate::MODES - 2.0 * 34.0 - 48.0, "{name} is {wide} wide");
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
