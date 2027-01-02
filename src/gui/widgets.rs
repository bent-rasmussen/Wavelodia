//! Knobs, lamps and plates.
use super::theme::{self, Plates as _, Theme};
use super::{colour, glenz, lamp, sand, stone, text};
use eframe::egui::text::{CCursor, CCursorRange, LayoutJob, TextWrapping};
use eframe::egui::style::ScrollStyle;
use eframe::egui::{Align, Event, Galley, Id, Layout, Margin, MouseWheelUnit, ScrollArea, TextEdit, UiBuilder, Vec2, Align2, Color32, CursorIcon, FontId, Mesh, Painter, Pos2, Rect, Response, Rounding, Sense, Shape, Stroke, Ui, pos2, vec2};
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

fn arc(c: Pos2, r: f32, from: f32, to: f32) -> Vec<Pos2> {
    let n = ((to - from).abs() * r / 2.0).ceil().max(2.0) as usize;
    (0..=n).map(|i| from + (to - from) * i as f32 / n as f32).map(|a| c + vec2(a.cos(), a.sin()) * r).collect()
}

/// A disc lit from above.
pub fn disc(p: &Painter, c: Pos2, r: f32, top: Color32, bottom: Color32) {
    const N: u32 = 48;
    let mut m = Mesh::default();
    let mix = |t: f32| Color32::from_rgb(
        (f32::from(top.r()) + (f32::from(bottom.r()) - f32::from(top.r())) * t) as u8,
        (f32::from(top.g()) + (f32::from(bottom.g()) - f32::from(top.g())) * t) as u8,
        (f32::from(top.b()) + (f32::from(bottom.b()) - f32::from(top.b())) * t) as u8,
    );
    m.colored_vertex(c, mix(0.5));
    for i in 0..N {
        let a = TAU * i as f32 / N as f32;
        m.colored_vertex(c + vec2(a.cos(), a.sin()) * r, mix((a.sin() + 1.0) * 0.5));
        m.add_triangle(0, 1 + i, 1 + (i + 1) % N);
    }
    p.add(m);
}

pub fn gradient(p: &Painter, r: Rect, top: Color32, bottom: Color32) {
    let mut m = Mesh::default();
    graded(&mut m, r, top, bottom);
    p.add(m);
}

/// The same, as one of several.
pub fn graded(m: &mut Mesh, r: Rect, top: Color32, bottom: Color32) {
    let n = m.vertices.len() as u32;
    m.colored_vertex(r.left_top(), top);
    m.colored_vertex(r.right_top(), top);
    m.colored_vertex(r.right_bottom(), bottom);
    m.colored_vertex(r.left_bottom(), bottom);
    m.add_triangle(n, n + 1, n + 2);
    m.add_triangle(n, n + 2, n + 3);
}

/// A plate that things to turn and press are on. In Giza, Sandstone and Nexus they lie on the ground itself.
pub fn raised(p: &Painter, r: Rect) {
    if sand::on() || stone::on() || lamp::on() {
        return;
    }
    if theme::case() {
        theme::sunk(p, r, colour::oklch(0.8, 0.032, 85.0));
        return;
    }
    if glenz::on() {
        p.filled(r, 6.0, colour::shade(0.22, 0.022).gamma_multiply(0.7));
    } else {
        gradient(p, r, colour::shade(0.265, 0.024), colour::shade(0.215, 0.022));
    }
    p.edged(r, 6.0, Stroke::new(1.0_f32, colour::line().gamma_multiply(0.7)));
}

/// The upper edge of what lies at the bottom, `r`, which can be drawn up and down. `high` is how high the user wants it. A double click
/// makes it as low as it can be. In a low window, where there is no room for more, there is nothing to take hold of.
pub fn edge(ui: &Ui, r: Rect, high: &mut f32, [least, most]: [f32; 2]) {
    if most <= least {
        return;
    }
    let near = Rect::from_x_y_ranges(r.x_range(), r.top() - 4.0..=r.top() + 5.0);
    let response = ui.interact(near, ui.id().with("edge"), Sense::click_and_drag()).on_hover_cursor(CursorIcon::ResizeVertical);
    let holds = response.is_pointer_button_down_on();
    let ink = if holds || response.hovered() { colour::accent() } else { colour::quiet().gamma_multiply(0.45) };
    ui.painter().rect_filled(Rect::from_center_size(pos2(r.center().x, r.top() + 0.5), vec2(26.0, 2.0)), 1.0, ink);
    if response.double_clicked() {
        *high = least;
    } else if response.dragged() {
        // It is taken where it was caught, so that it does not leap at the first touch.
        let caught = ui.input(|i| i.pointer.press_origin()).map_or(0.0, |at| at.y);
        let before = ui.data_mut(|d| *d.get_temp_mut_or(response.id, r.height()));
        if let Some(at) = response.interact_pointer_pos() {
            *high = (before + caught - at.y).clamp(least, most).round();
        }
    } else {
        ui.data_mut(|d| d.remove::<f32>(response.id));
    }
    if !holds {
        response.on_hover_text(text::EDGE_HINT);
    }
}

/// How high the name of a `headed` plate is.
pub const HEAD: f32 = 30.0;

/// The same with room for its name above, set apart by a line.
pub fn headed(p: &Painter, r: Rect) {
    if glenz::on() {
        glenz::headed(p, r, HEAD);
        return;
    }
    if sand::on() {
        sand::headed(p, r, HEAD);
        return;
    }
    if stone::on() {
        stone::headed(p, r, HEAD);
        return;
    }
    if lamp::on() {
        lamp::headed(p, r, HEAD);
        return;
    }
    if theme::case() {
        theme::plate(p, r, HEAD);
        return;
    }
    card(p, r);
    let round = Rounding { nw: 8.0, ne: 8.0, sw: 0.0, se: 0.0 };
    p.rect_filled(r.with_max_y(r.top() + HEAD).shrink(1.0), round, colour::shade(0.26, 0.026));
    p.hline(r.x_range(), r.top() + HEAD - 0.5, Stroke::new(1.0_f32, colour::line()));
}

/// What a picture or a group of things lies on.
pub fn card(p: &Painter, r: Rect) {
    if glenz::on() {
        glenz::card(p, r);
        return;
    }
    if sand::on() {
        sand::card(p, r);
        return;
    }
    if stone::on() {
        stone::hollow(p, r, 7.0, colour::card());
        return;
    }
    if lamp::on() {
        lamp::card(p, r);
        return;
    }
    if theme::now() == Theme::A500 {
        theme::pane(p, r);
        return;
    }
    p.filled(r, 8.0, colour::card());
    p.edged(r.shrink(0.5), 8.0, Stroke::new(1.0_f32, colour::line()));
}

/// The sign on what is switched on and off, there in the middle of a place to click.
pub fn power(ui: &mut Ui, c: Pos2, name: &str, on: bool, able: bool) -> Response {
    let sense = if able { Sense::click() } else { Sense::hover() };
    let response = ui.interact(Rect::from_center_size(c, vec2(24.0, 22.0)), ui.id().with(("power", name)), sense);
    let ink = if !able { colour::line() } else if on { colour::accent() } else if response.hovered() { colour::text() } else { colour::quiet() };
    let p = ui.painter();
    if theme::case() {
        let lamp = Rect::from_center_size(c, vec2(16.0, 6.0));
        theme::led(p, lamp, theme::red(), on && able);
        if able && response.hovered() {
            p.rect_stroke(lamp.expand(3.5), 3.0, Stroke::new(1.0_f32, colour::quiet()));
        }
        return if able { response.on_hover_cursor(CursorIcon::PointingHand) } else { response };
    }
    if on && able && glenz::on() {
        p.filled(Rect::from_center_size(c, vec2(23.0, 20.0)), 4.0, colour::oklch(if response.hovered() { 0.46 } else { 0.4 }, 0.12, 250.0));
    } else if on && able && (!lamp::on() || response.hovered()) {
        p.circle_filled(c, 10.5, ink.gamma_multiply(if response.hovered() { 0.26 } else { 0.14 }));
    }
    p.add(Shape::line(arc(c, 5.5, -0.5 * PI + 0.75, 1.5 * PI - 0.75), Stroke::new(1.6_f32, ink)));
    p.line_segment([c - vec2(0.0, 7.0), c - vec2(0.0, 1.0)], Stroke::new(1.6_f32, ink));
    if able { response.on_hover_cursor(CursorIcon::PointingHand) } else { response }
}

/// The turning of a knob that something else than the hand has set.
#[derive(Clone, Copy)]
struct Glide {
    from: f32,
    to: f32,
    start: f64,
}

/// Seconds that a knob takes to get to its new place.
const TURN: f64 = 0.28;

impl Glide {
    /// Sets off quickly and comes to rest softly.
    fn at(self, now: f64) -> f32 {
        let left = 1.0 - ((now - self.start) / TURN).clamp(0.0, 1.0) as f32;
        self.to + (self.from - self.to) * left.powi(3)
    }
}

/// Where to draw a knob whose value is `to`: right there when `held`, else on its way.
/// Something that can be on or off, with what that means below its name. The whole of it can be pressed.
pub fn setting(ui: &mut Ui, name: &str, what: &str, on: bool) -> Response {
    const EDGE: f32 = 13.0;
    let width = ui.available_width();
    let p = ui.painter().clone();
    let name = p.layout_no_wrap(name.into(), FontId::proportional(16.0), colour::text());
    let what = p.layout(what.into(), FontId::proportional(13.0), colour::quiet(), width - EDGE * 2.0 - 58.0);
    let (r, response) = ui.allocate_exact_size(vec2(width, name.size().y + what.size().y + 6.0 + EDGE * 2.0), Sense::click());
    if stone::on() {
        stone::lifted(&p, r, 7.0, if response.hovered() { 0.02 } else { 0.0 });
    } else {
        p.filled(r, 8.0, colour::setting(response.hovered()));
    }
    p.edged(r.shrink(0.5), 8.0, Stroke::new(1.0_f32, colour::line()));
    let at = r.min + vec2(EDGE, EDGE);
    let below = at + vec2(0.0, name.size().y + 6.0);
    p.galley(at, name, colour::text());
    p.galley(below, what, colour::quiet());
    let slot = Rect::from_min_size(pos2(r.right() - EDGE - 42.0, r.top() + EDGE - 2.0), vec2(42.0, 23.0));
    let t = ui.ctx().animate_bool_with_time(response.id, on, 0.12);
    if theme::case() {
        theme::slider(&p, slot.shrink2(vec2(0.0, 1.5)), t);
        return response.on_hover_cursor(CursorIcon::PointingHand);
    }
    if glenz::on() {
        glenz::switch(&p, slot.shrink2(vec2(0.0, 1.5)), t);
        return response.on_hover_cursor(CursorIcon::PointingHand);
    }
    if stone::on() {
        stone::switch(&p, slot, t);
        return response.on_hover_cursor(CursorIcon::PointingHand);
    }
    if lamp::on() {
        lamp::switch(&p, slot, t);
        return response.on_hover_cursor(CursorIcon::PointingHand);
    }
    p.rect_filled(slot, 11.5, colour::well());
    // Light sand on light sand would not be seen.
    p.rect_filled(slot, 11.5, colour::accent().gamma_multiply(if sand::on() { t * 0.45 } else { t }));
    p.rect_stroke(slot.shrink(0.5), 11.0, Stroke::new(1.0_f32, colour::line().gamma_multiply(1.0 - t)));
    let knob = pos2(slot.left() + 11.5 + t * (slot.width() - 23.0), slot.center().y);
    p.circle_filled(knob, 8.5, if on && sand::on() { colour::accent() } else if on { colour::text() } else { colour::quiet() });
    response.on_hover_cursor(eframe::egui::CursorIcon::PointingHand)
}

/// Several switches that belong together, in a frame like that of one. True when one of them was turned.
pub fn several(ui: &mut Ui, name: &str, what: &str, switches: &mut [bool], names: &[&str]) -> bool {
    const HIGH: f32 = 26.0;
    let mut turned = false;
    framed(ui, name, what, HIGH, |row| {
        let wide = row.available_width() / names.len() as f32;
        for (on, name) in switches.iter_mut().zip(names) {
            if small_toggle(row, name, *on, wide, HIGH).clicked() {
                *on ^= true;
                turned = true;
            }
        }
    });
    turned
}

/// What the settings below it are about.
pub fn group(ui: &mut Ui, name: &str, first: bool) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), if first { 24.0 } else { 46.0 }), Sense::hover());
    let line = r.bottom() - 15.0;
    let words = ui.painter().layout_no_wrap(name.to_owned(), FontId::proportional(14.0), colour::accent());
    let from = r.left() + 2.0 + words.size().x + 12.0;
    place(ui.painter(), pos2(r.left() + 2.0, line), Align::Min, words, 14.0, colour::accent());
    ui.painter().hline(from..=r.right(), line, Stroke::new(1.0_f32, colour::line()));
}

/// What may be higher than there is room for. Where there is more of it, it fades into the ground, and the bar beside it always stands
/// there, or nobody would look for the rest.
pub fn scrolls(ui: &mut Ui, name: &str, most: f32, inside: impl FnOnce(&mut Ui)) {
    /// The bar is in the margin, so that what is inside stays in line with what is above and below.
    const BESIDE: f32 = 17.0;
    const BAR: f32 = 6.0;
    const FADE: f32 = 30.0;
    let width = ui.available_width();
    let all = Rect::from_min_size(ui.cursor().min, vec2(width + BESIDE, most));
    let mut wide = ui.new_child(UiBuilder::new().max_rect(all).layout(Layout::top_down(Align::Min)));
    let bar = &mut wide.spacing_mut().scroll;
    *bar = ScrollStyle { bar_width: BAR, bar_inner_margin: BESIDE - BAR, bar_outer_margin: 0.0, handle_min_length: 36.0, ..ScrollStyle::solid() };
    let shown = ScrollArea::vertical().id_salt(name).max_height(most).auto_shrink([false, true]).show(&mut wide, |ui| {
        ui.set_width(width);
        ui.spacing_mut().item_spacing.y = 0.0;
        inside(ui);
    });
    let (r, above, below) = (shown.inner_rect, shown.state.offset.y, shown.content_size.y - shown.inner_rect.height() - shown.state.offset.y);
    // What is inside is seen a little beyond the edge, as far as its shadows go.
    let beyond = ui.visuals().clip_rect_margin;
    for (edge, to, more) in [(r.top() - beyond, r.top() + FADE, above), (r.bottom() + beyond, r.bottom() - FADE, below)] {
        // It comes with the first few points.
        let much = (more / FADE).clamp(0.0, 1.0);
        if much > 0.0 {
            let mut m = Mesh::default();
            for (y, ink) in [(edge, colour::panel().gamma_multiply(much)), (to, Color32::TRANSPARENT)] {
                [r.left() - 1.0, r.left() + width + 1.0].into_iter().for_each(|x| m.colored_vertex(pos2(x, y), ink));
            }
            m.add_triangle(0, 1, 2);
            m.add_triangle(1, 2, 3);
            ui.painter().add(m);
        }
    }
    ui.allocate_exact_size(vec2(width, r.height()), Sense::hover());
}

/// Such a frame with something `high` in its last line.
pub fn framed(ui: &mut Ui, name: &str, what: &str, high: f32, inside: impl FnOnce(&mut Ui)) {
    const EDGE: f32 = 13.0;
    let width = ui.available_width();
    let p = ui.painter().clone();
    let name = p.layout_no_wrap(name.into(), FontId::proportional(16.0), colour::text());
    let what = p.layout(what.into(), FontId::proportional(13.0), colour::quiet(), width - EDGE * 2.0);
    let (r, _) = ui.allocate_exact_size(vec2(width, name.size().y + what.size().y + 6.0 + 9.0 + high + EDGE * 2.0), Sense::hover());
    p.filled(r, 8.0, colour::setting(false));
    p.edged(r.shrink(0.5), 8.0, Stroke::new(1.0_f32, colour::line()));
    let at = r.min + vec2(EDGE, EDGE);
    let below = at + vec2(0.0, name.size().y + 6.0);
    p.galley(at, name, colour::text());
    p.galley(below, what, colour::quiet());
    let line = Rect::from_min_max(pos2(at.x, r.bottom() - EDGE - high), pos2(r.right() - EDGE, r.bottom() - EDGE));
    // A child of its own, which leaves the place after the frame where it is.
    let mut row = ui.new_child(eframe::egui::UiBuilder::new().max_rect(line).layout(eframe::egui::Layout::left_to_right(Align::Center)));
    row.spacing_mut().item_spacing.x = 0.0;
    inside(&mut row);
}

/// Two numbers that belong together, in a frame like that of a switch. They can be written, or pulled to the side.
pub fn numbers(ui: &mut Ui, name: &str, what: &str, between: &str, numbers: [(&mut f32, [f32; 2], &str); 2]) {
    const EDGE: f32 = 13.0;
    const FIELD: Vec2 = vec2(62.0, 26.0);
    let width = ui.available_width();
    let p = ui.painter().clone();
    let name = p.layout_no_wrap(name.into(), FontId::proportional(16.0), colour::text());
    let between = p.layout_no_wrap(between.into(), FontId::proportional(14.0), colour::quiet());
    let what = p.layout(what.into(), FontId::proportional(13.0), colour::quiet(), width - EDGE * 2.0);
    let (r, _) = ui.allocate_exact_size(vec2(width, FIELD.y + what.size().y + 8.0 + EDGE * 2.0), Sense::hover());
    p.filled(r, 8.0, colour::setting(false));
    p.edged(r.shrink(0.5), 8.0, Stroke::new(1.0_f32, colour::line()));
    // All in one line.
    let middle = r.top() + EDGE + FIELD.y * 0.5;
    let mut x = r.left() + EDGE;
    let word = |x: &mut f32, words: Arc<Galley>| {
        let wide = words.size().x;
        p.galley(pos2(*x, centred(&words, pos2(0.0, middle)).y), words, colour::text());
        *x += wide + 12.0;
    };
    word(&mut x, name);
    for (i, (value, range, unit)) in numbers.into_iter().enumerate() {
        if i > 0 {
            word(&mut x, between.clone());
        }
        number(ui, i, Rect::from_min_size(pos2(x, middle - FIELD.y * 0.5), FIELD), value, range, unit);
        x += FIELD.x + 12.0;
    }
    p.galley(pos2(r.left() + EDGE, r.top() + EDGE + FIELD.y + 8.0), what, colour::quiet());
}

/// One of them. It looks the same whether somebody writes in it or not.
fn number(ui: &mut Ui, which: usize, r: Rect, value: &mut f32, [least, most]: [f32; 2], unit: &str) {
    let id = ui.id().with(("number", which));
    let written = ui.data(|d| d.get_temp::<String>(id));
    let response = ui.interact(r, id.with("face"), if written.is_some() { Sense::hover() } else { Sense::click_and_drag() });
    let edge = if written.is_some() { colour::accent() } else if response.hovered() { colour::quiet() } else { colour::line() };
    ui.painter().filled(r, 5.0, colour::field());
    ui.painter().edged(r.shrink(0.5), 5.0, Stroke::new(1.0_f32, edge));
    let font = FontId::proportional(14.0);
    let Some(mut text) = written else {
        let shown = ui.painter().layout_no_wrap(format!("{value:.0} {unit}"), font, colour::text());
        ui.painter().galley(centred(&shown, r.center()), shown, colour::text());
        if response.dragged() {
            // Little steps add up.
            let pulled = ui.data(|d| d.get_temp::<f32>(id)).filter(|_| !response.drag_started()).unwrap_or(*value) + response.drag_delta().x * 0.25;
            let pulled = pulled.clamp(least, most);
            ui.data_mut(|d| d.insert_temp(id, pulled));
            *value = pulled.round();
        }
        // One for each notch of the wheel, and nothing behind it rolls along. A touch pad sends many small ones, which add up.
        if response.hovered() {
            let rolled = ui.input_mut(|i| {
                i.smooth_scroll_delta = Vec2::ZERO;
                i.events.iter().map(|e| if let Event::MouseWheel { unit, delta, .. } = e { if *unit == MouseWheelUnit::Point { delta.y / 40.0 } else { delta.y } } else { 0.0 }).sum::<f32>()
            });
            let rolled = rolled + ui.data(|d| d.get_temp::<f32>(id.with("rolled"))).unwrap_or(0.0);
            ui.data_mut(|d| d.insert_temp(id.with("rolled"), rolled.fract()));
            *value = (*value + rolled.trunc()).clamp(least, most);
        }
        if response.clicked() {
            ui.data_mut(|d| d.insert_temp(id, format!("{value:.0}")));
        }
        response.on_hover_cursor(CursorIcon::ResizeHorizontal);
        return;
    };
    let field = Rect::from_center_size(r.center() + vec2(0.0, 3.2), vec2(r.width() - 12.0, 18.0));
    let line = TextEdit::singleline(&mut text).id(id).frame(false).font(font).margin(Margin::ZERO).horizontal_align(Align::Center).vertical_align(Align::Center).char_limit(format!("{most:.0}").len());
    let line = line.show(&mut ui.new_child(UiBuilder::new().max_rect(field)));
    // Nothing else can be written, and what is too much becomes the most there is.
    text.retain(|c| c.is_ascii_digit());
    if !line.response.has_focus() && !line.response.lost_focus() {
        // It has just opened, with all of it chosen.
        line.response.request_focus();
        let mut state = line.state;
        state.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(0), CCursor::new(text.chars().count()))));
        state.store(ui.ctx(), id);
    }
    if line.response.lost_focus() {
        if let Ok(n) = text.parse::<f32>() {
            *value = n.clamp(least, most);
        }
        ui.data_mut(|d| d.remove::<String>(id));
    } else {
        ui.data_mut(|d| d.insert_temp(id, text));
    }
}

/// A small key with a letter, as on a mixing desk. `tight` is for where there is little room.
pub fn key(ui: &Ui, c: Pos2, id: (&str, usize), letter: &str, lit: Option<Color32>, tight: bool) -> Response {
    let (response, ink, c) = blank_key(ui, c, id, lit, if tight { vec2(15.0, 13.0) } else { vec2(21.0, 17.0) });
    let letter = ui.painter().layout_no_wrap(letter.into(), FontId::proportional(if tight { 9.5 } else { 11.5 }), ink);
    ui.painter().galley(centred(&letter, c), letter, ink);
    response
}

/// Words in one line that must not be wider than `room`: in the first of the sizes that lets all of them in, or else in the last,
/// ending in three dots. Letters are never cut through.
pub fn fitted(p: &Painter, words: &str, sizes: &[f32], ink: Color32, room: f32) -> Arc<Galley> {
    let whole = |size: &f32| p.layout_no_wrap(words.to_owned(), FontId::proportional(*size), ink);
    if let Some(g) = sizes.iter().map(whole).find(|g| g.size().x <= room) {
        return g;
    }
    let mut job = LayoutJob::simple_singleline(words.to_owned(), FontId::proportional(sizes[sizes.len() - 1]), ink);
    job.wrap = TextWrapping::truncate_at_width(room.max(0.0));
    p.layout_job(job)
}

/// Where words have to be put so that the middle of what is seen of them is at `c`. The room that a font keeps above and
/// below its letters is not the same, so in the middle of that they look too high or too low.
pub fn centred(words: &eframe::egui::Galley, c: Pos2) -> Pos2 {
    c - if words.mesh_bounds.is_positive() { words.mesh_bounds.center().to_vec2() } else { words.size() * 0.5 }
}

/// Writes one line with the middle of its capitals at the height of `at`, whatever letters it has: words in a row then
/// stand on one line, and in the middle of their buttons. `side` says which end of it is at `at`.
pub fn level(p: &Painter, at: Pos2, side: Align, words: &str, size: f32, ink: Color32) -> Rect {
    place(p, at, side, p.layout_no_wrap(words.to_owned(), FontId::proportional(size), ink), size, ink)
}

/// How wide a line with numbers that change is, when all digits are given the same room.
pub fn counted_width(p: &Painter, words: &str, size: f32) -> f32 {
    counted(p, words, size).iter().map(|c| c.1).sum()
}

/// Writes such a line with its end at `end`. What comes after a number then stands still while it grows.
pub fn count(p: &Painter, end: Pos2, words: &str, size: f32, ink: Color32) {
    let mut x = end.x - counted_width(p, words, size);
    for (part, wide) in counted(p, words, size) {
        // A narrow digit stands in the middle of its room.
        level(p, pos2(x + wide * 0.5, end.y), Align::Center, &part, size, ink);
        x += wide;
    }
}

fn counted(p: &Painter, words: &str, size: f32) -> Vec<(String, f32)> {
    let wide = |s: &str| p.layout_no_wrap(s.to_owned(), FontId::proportional(size), Color32::WHITE).size().x;
    let digit = ('0'..='9').map(|c| wide(&c.to_string())).fold(0.0, f32::max);
    let mut parts: Vec<(String, f32)> = Vec::new();
    for c in words.chars() {
        match parts.last_mut() {
            Some((last, _)) if !c.is_ascii_digit() && !last.ends_with(|c: char| c.is_ascii_digit()) => last.push(c),
            _ => parts.push((c.to_string(), digit)),
        }
    }
    for (part, room) in parts.iter_mut().filter(|p| !p.0.starts_with(|c: char| c.is_ascii_digit())) {
        *room = wide(part);
    }
    parts
}

/// The same for words that are laid out already.
pub fn place(p: &Painter, at: Pos2, side: Align, words: std::sync::Arc<eframe::egui::Galley>, size: f32, ink: Color32) -> Rect {
    let capital = p.layout_no_wrap("H".to_owned(), FontId::proportional(size), ink);
    let left = side.align_size_within_range(words.size().x, at.x..=at.x).min;
    let r = Rect::from_min_size(pos2(left, centred(&capital, at).y), words.size());
    p.galley(r.min, words, ink);
    r
}

/// The same with the keys of a synthesizer on it.
pub fn synth_key(ui: &Ui, c: Pos2, id: (&str, usize), lit: Option<Color32>, tight: bool) -> Response {
    let (response, ink, c) = blank_key(ui, c, id, lit, synth_key_size(tight));
    keys(ui.painter(), c, if tight { 7.0 } else { 9.0 }, ink);
    response
}

pub fn synth_key_size(tight: bool) -> Vec2 {
    if tight { vec2(17.0, 13.0) } else { vec2(25.0, 17.0) }
}

/// A key with nothing on it yet, the colour for that, and where its middle is.
fn blank_key(ui: &Ui, c: Pos2, id: (&str, usize), lit: Option<Color32>, size: Vec2) -> (Response, Color32, Pos2) {
    let r = Rect::from_center_size(c, size);
    let response = ui.interact(r, ui.id().with(id), Sense::click()).on_hover_cursor(eframe::egui::CursorIcon::PointingHand);
    let p = ui.painter();
    // Lit ones are flat. The others of the A500 have a side below their top.
    let middle = if lit.is_none() && theme::now() == Theme::A500 { c - vec2(0.0, theme::RISE) } else { c };
    let ink = match lit {
        Some(ink) => {
            p.filled(r, 3.0, ink);
            if stone::on() { stone::pale() } else { colour::well() }
        }
        None if theme::now() == Theme::A500 => {
            theme::grey_key(p, r, if response.hovered() { 0.1 } else { 0.0 });
            colour::oklch(0.22, 0.02, 70.0)
        }
        None if stone::on() => {
            stone::lifted(p, r, 4.0, if response.hovered() { 0.02 } else { 0.0 });
            if response.hovered() { colour::text() } else { colour::quiet() }
        }
        None => {
            let more = if response.hovered() { 0.075 } else { 0.0 };
            p.filled(r, 3.0, if sand::day() { colour::oklch(0.94 - more, 0.014, 240.0) } else { colour::shade(0.235 + more, 0.024) });
            p.edged(r.shrink(0.5), 3.0, Stroke::new(1.0_f32, colour::line()));
            if response.hovered() { colour::text() } else { colour::quiet() }
        }
    };
    (response, ink, middle)
}

fn turning(ui: &Ui, response: &Response, to: f32, held: bool) -> f32 {
    let now = ui.input(|i| i.time);
    let mut g = ui.data(|d| d.get_temp(response.id)).unwrap_or(Glide { from: to, to, start: now });
    if held {
        g = Glide { from: to, to, start: now };
    } else if g.to != to {
        g = Glide { from: g.at(now), to, start: now };
    }
    ui.data_mut(|d| d.insert_temp(response.id, g));
    let at = g.at(now);
    if at != to {
        ui.ctx().request_repaint();
    }
    at
}

/// Room for one knob with its name.
pub const KNOB: Vec2 = vec2(62.0, 88.0);

/// The ring around a knob, how thick it is, and the part one takes hold of.
const RING: f32 = 24.5;
const THICK: f32 = 4.0;
const CAP: f32 = 18.0;

/// A soft shadow of something round.
pub fn shade(p: &Painter, c: Pos2, r: f32, soft: f32, dark: u8) {
    const N: u32 = 48;
    let mut m = Mesh::default();
    m.colored_vertex(c, Color32::from_black_alpha(dark));
    for i in 0..N {
        let a = TAU * i as f32 / N as f32;
        let d = vec2(a.cos(), a.sin());
        m.colored_vertex(c + d * r, Color32::from_black_alpha(dark));
        m.colored_vertex(c + d * (r + soft), Color32::TRANSPARENT);
        let [a, b] = [1 + 2 * i, 1 + 2 * ((i + 1) % N)];
        m.add_triangle(0, a, b);
        m.add_triangle(a, b, a + 1);
        m.add_triangle(b, a + 1, b + 1);
    }
    p.add(m);
}

fn cap(p: &Painter, c: Pos2, at: f32, hot: bool, ink: Color32) {
    let d = vec2(at.cos(), at.sin());
    if glenz::on() {
        glenz::stone(p, c, CAP + 1.0, at, hot);
        p.line_segment([c + d * CAP * 0.4, c + d * CAP * 0.88], Stroke::new(3.0_f32, if ink == colour::quiet() { ink } else { colour::text() }));
        return;
    }
    if stone::on() {
        stone::cap(p, c, CAP, at, hot, ink);
        return;
    }
    if lamp::on() {
        lamp::cap(p, c, CAP, at, hot, ink);
        return;
    }
    let case = theme::case();
    shade(p, c + vec2(0.0, 3.0), CAP - 3.0, 7.0, if case { 80 } else if sand::day() { 45 } else { 130 });
    let hover = if hot { 0.035 } else { 0.0 };
    // Its top, its lower side and a thin edge that takes the light.
    let [top, bottom, edge] = if case {
        [colour::oklch(0.95 + hover, 0.016, 90.0), colour::oklch(0.8 + hover, 0.032, 85.0), colour::oklch(0.7, 0.035, 82.0)]
    } else if sand::day() {
        [0.995, 0.95, 0.85].map(|l| colour::oklch(l - hover, 0.008, 242.0))
    } else {
        if sand::on() { [0.33, 0.23, 0.36] } else { [0.37, 0.285, 0.42] }.map(|l| colour::shade(l + hover, 0.026))
    };
    disc(p, c, CAP, top, bottom);
    p.circle_stroke(c, CAP - 0.5, Stroke::new(1.0_f32, edge));
    if case {
        p.circle_stroke(c, CAP * 0.78, Stroke::new(1.0_f32, colour::oklch(0.84, 0.028, 87.0)));
    }
    p.line_segment([c + d * CAP * 0.42, c + d * CAP * 0.84], Stroke::new(if sand::on() { 2.0_f32 } else { 3.0 }, ink));
}

/// A switch that turns from one position to the next. Click for the next, right-click for
/// the one before, or scroll. The name of the position stands below it.
pub fn switch(ui: &mut Ui, names: &[&str], chosen: &mut usize) -> (Response, bool) {
    let (r, response) = ui.allocate_exact_size(vec2(KNOB.x + 18.0, KNOB.y), Sense::click());
    let before = *chosen;
    let turned = if response.hovered() { ui.input(|i| i.raw_scroll_delta.y) } else { 0.0 };
    if response.clicked() {
        *chosen = (*chosen + 1) % names.len();
    } else if response.secondary_clicked() {
        *chosen = (*chosen + names.len() - 1) % names.len();
    } else if turned > 0.0 {
        *chosen = (*chosen + 1).min(names.len() - 1);
    } else if turned < 0.0 {
        *chosen = chosen.saturating_sub(1);
    }
    let p = ui.painter();
    let c = pos2(r.center().x, r.top() + 34.0);
    let place = |i: usize| 1.1 * PI + 0.8 * PI * i as f32 / (names.len() - 1).max(1) as f32;
    for i in 0..names.len() {
        let d = vec2(place(i).cos(), place(i).sin());
        if glenz::on() {
            let ink = if i == *chosen { colour::accent() } else { colour::shade(0.5, 0.02) };
            glenz::gem(p, c + d * (RING + 1.5), Vec2::splat(if i == *chosen { 4.4 } else { 3.0 }), ink, ink);
            continue;
        }
        if i == *chosen && !lamp::on() {
            p.circle_filled(c + d * (RING + 1.5), 6.0, colour::accent().gamma_multiply(0.18));
        }
        p.circle_filled(c + d * (RING + 1.5), if lamp::on() { 2.0 } else { 2.6 }, if i == *chosen { if lamp::on() { lamp::bright() } else { colour::accent() } } else { colour::shade(0.42, 0.02) });
    }
    cap(p, c, 1.1 * PI + 0.8 * PI * turning(ui, &response, *chosen as f32, false) / (names.len() - 1).max(1) as f32, response.hovered(), colour::accent());
    p.text(pos2(c.x, r.bottom() - 6.0), Align2::CENTER_BOTTOM, names[*chosen], FontId::proportional(13.0), colour::text());
    (response.on_hover_cursor(CursorIcon::PointingHand), *chosen != before)
}

/// Drag up and down, scroll, or double-click for the default. True when the value has settled. A dot tells where the
/// default is once the knob is somewhere else.
pub fn knob(ui: &mut Ui, (name, lit): (&str, Color32), value: &mut f32, range: std::ops::RangeInclusive<f32>, default: f32, show: impl Fn(f32) -> String) -> (Response, bool) {
    let (r, mut response) = ui.allocate_exact_size(KNOB, Sense::click_and_drag());
    let (lo, hi) = (*range.start(), *range.end());
    let before = *value;
    if response.dragged() {
        let fine = if ui.input(|i| i.modifiers.shift) { 0.2 } else { 1.0 };
        *value = (*value - response.drag_delta().y * (hi - lo) / 160.0 * fine).clamp(lo, hi);
    }
    if response.hovered() {
        let turned = ui.input(|i| i.raw_scroll_delta.y);
        if turned != 0.0 {
            *value = (*value + turned.signum() * (hi - lo) * 0.04).clamp(lo, hi);
        }
    }
    if response.double_clicked() {
        *value = default;
    }
    response = response.on_hover_cursor(CursorIcon::ResizeVertical);
    let settled = response.drag_stopped() || (*value != before && !response.dragged());
    let p = ui.painter();
    let c = pos2(r.center().x, r.top() + 34.0);
    let (from, to) = (0.75 * PI, 2.25 * PI);
    // Under the hand it follows at once; presets and double clicks turn it.
    let t = turning(ui, &response, (*value - lo) / (hi - lo), response.dragged());
    let at = from + (to - from) * t;
    let active = response.hovered() || response.dragged();
    let thick = if sand::on() { 2.2 } else if stone::on() { 2.8 } else if lamp::on() { 1.8 } else { THICK };
    let lit = if lamp::on() && lit == colour::accent() { lamp::bright() } else { lit };
    p.add(Shape::line(arc(c, RING, from, to), Stroke::new(thick, colour::track())));
    let on = t > 0.002;
    if on {
        if !sand::on() && !stone::on() && !lamp::on() {
            p.add(Shape::line(arc(c, RING, from, at), Stroke::new(thick * 2.2, lit.gamma_multiply(0.1))));
        }
        p.add(Shape::line(arc(c, RING, from, at), Stroke::new(thick, lit)));
    }
    if (*value - default).abs() > (hi - lo) * 0.004 {
        let usual = from + (to - from) * (default - lo) / (hi - lo);
        p.circle_filled(c + vec2(usual.cos(), usual.sin()) * (RING + THICK + 2.0), 1.8, lit);
    }
    cap(p, c, at, active, if on { lit } else { colour::quiet() });
    let below = pos2(c.x, r.bottom() - 6.0);
    if active {
        let g = p.layout_no_wrap(show(*value), FontId::proportional(13.0), lit);
        let words = Align2::CENTER_BOTTOM.anchor_size(below, g.size());
        p.filled(words.expand2(vec2(6.0, 1.0)), 4.0, lit.gamma_multiply(0.16));
        p.galley(words.min, g, lit);
    } else {
        p.text(below, Align2::CENTER_BOTTOM, name, FontId::proportional(13.0), colour::quiet());
    }
    (response, settled)
}

/// The flat plate that buttons are made of, and where it is now.
fn plate(ui: &mut Ui, on: bool, width: f32, height: f32) -> (eframe::egui::Rect, Response) {
    let (r, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let p = ui.painter();
    let hover = if response.hovered() { 0.03 } else { 0.0 };
    let press = if response.is_pointer_button_down_on() { 1.0 } else { 0.0 };
    let face = r.translate(vec2(0.0, press));
    face_of(p, face, if on { 0.33 } else { 0.255 } + hover - 0.03 * press, 6.0);
    // What stands on it stands in the middle of its top.
    let top = if theme::case() { face.translate(vec2(0.0, -theme::RISE)) } else { face };
    (top, response.on_hover_cursor(CursorIcon::PointingHand))
}

/// What is as light as this is the chosen one of several, and not only near the mouse.
const CHOSEN: f32 = 0.295;

fn face_of(p: &Painter, r: Rect, light: f32, round: f32) {
    if theme::case() {
        theme::plain_key(p, r, light);
        return;
    }
    if glenz::on() && light > CHOSEN {
        glenz::lit(p, r, round * 1.2, light - 0.33);
        return;
    }
    if sand::on() && light > CHOSEN {
        sand::chosen(p, r, round, light - 0.33, colour::accent());
        return;
    }
    if stone::on() {
        // The chosen one of several stands out of a hollow, and so does all that can be pressed.
        stone::lifted(p, r, round, if light > CHOSEN { 0.01 } else { (light - 0.255) * 0.6 });
        return;
    }
    if lamp::on() {
        if light > CHOSEN {
            lamp::chosen(p, r, light - 0.33);
        } else {
            lamp::key(p, r, light - 0.255);
        }
        return;
    }
    if sand::day() {
        // As the round ones: what is behind it is seen through it. What cannot be pressed is dimmed by egui, but it turns what is half
        // see-through into white, so there only the words on it are dimmed.
        let (p, more) = (p.ctx().layer_painter(p.layer_id()).with_clip_rect(p.clip_rect()), light - 0.255);
        p.filled(r, round, colour::oklch(0.985 - more.abs(), 0.008, 238.0).gamma_multiply(0.55 + 3.0 * more.abs()));
        p.edged(r.shrink(0.5), round, Stroke::new(1.0_f32, colour::oklch(0.99, 0.006, 238.0).gamma_multiply(0.5)));
        return;
    }
    p.filled(r, round, colour::shade(light, 0.025));
    p.edged(r.shrink(0.5), round, Stroke::new(1.0_f32, if glenz::on() || sand::on() { colour::line() } else { colour::shade(light + 0.09, 0.025) }));
}

/// How far the pieces are from the frame around them. Their corners are as much rounder than its own, so that both run side by side.
pub const RIM: f32 = 3.0;
const FRAME_ROUND: f32 = 7.0;
pub const PIECE_ROUND: f32 = FRAME_ROUND - RIM;

/// Pieces in one frame, of which one is chosen. Returns the one that was clicked.
pub fn pieces(ui: &mut Ui, names: &[&str], chosen: usize, width: f32, height: f32, hint: impl Fn(usize) -> &'static str) -> Option<usize> {
    pieces_with(ui, names, &[], chosen, vec2(width, height), hint)
}

/// The same with something quiet after some of the names.
pub fn pieces_with(ui: &mut Ui, names: &[&str], notes: &[&str], chosen: usize, size: Vec2, hint: impl Fn(usize) -> &'static str) -> Option<usize> {
    let wide = vec![(size.x - 2.0 * RIM) / names.len() as f32; names.len()];
    pick(ui, &wide, chosen, size.y, hint, |p, i, piece, on, near| {
        if on {
            face_of(p, theme::in_line(piece), 0.34, PIECE_ROUND);
        }
        let ink = if on || near { colour::text() } else { colour::quiet() };
        match notes.get(i).filter(|n| !n.is_empty()) {
            Some(note) => {
                let after = p.layout_no_wrap((*note).to_owned(), FontId::proportional(12.0), colour::quiet());
                let name = level(p, piece.center() - vec2((after.size().x + 7.0) * 0.5, 0.0), Align::Center, names[i], 14.0, ink);
                place(p, pos2(name.right() + 7.0, piece.center().y), Align::Min, after, 12.0, colour::quiet());
            }
            None => drop(level(p, piece.center(), Align::Center, names[i], 14.0, ink)),
        }
    })
}

/// The frame, and the pieces in it that can be pressed, each as wide as `wide` says. `draw` draws each of them, and is told whether it is the chosen one and
/// whether the mouse is on it.
pub fn pick(ui: &mut Ui, wide: &[f32], chosen: usize, height: f32, hint: impl Fn(usize) -> &'static str, draw: impl Fn(&Painter, usize, Rect, bool, bool)) -> Option<usize> {
    let (r, _) = ui.allocate_exact_size(vec2(wide.iter().sum::<f32>() + 2.0 * RIM, height), Sense::hover());
    let p = ui.painter().clone();
    if stone::on() {
        stone::hollow(&p, r, FRAME_ROUND, colour::oklch(0.865, 0.025, 78.0));
    } else if lamp::on() {
        lamp::sunk(&p, r);
    } else {
        p.filled(r, FRAME_ROUND, if theme::case() { colour::oklch(0.8, 0.033, 84.0) } else { colour::card() });
    }
    p.edged(r.shrink(0.5), FRAME_ROUND, Stroke::new(1.0_f32, colour::line()));
    let id = ui.next_auto_id();
    ui.skip_ahead_auto_ids(1);
    let mut at = r.min + Vec2::splat(RIM);
    let mut clicked = None;
    for (i, wide) in wide.iter().enumerate() {
        let piece = Rect::from_min_size(at, vec2(*wide, height - 2.0 * RIM));
        at.x += wide;
        let response = ui.interact(piece, id.with(i), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        draw(&p, i, piece, i == chosen, response.hovered());
        let hint = hint(i);
        let response = if hint.is_empty() { response } else { response.on_hover_text(hint) };
        if response.clicked() {
            clicked = Some(i);
        }
    }
    clicked
}

/// One line of a menu, as wide as the menu is.
pub fn entry(ui: &mut Ui, name: &str) -> Response {
    let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), 25.0), Sense::click());
    let p = ui.painter();
    if response.hovered() {
        p.filled(r, 5.0, colour::shade(0.33, 0.026));
    }
    level(p, pos2(r.left() + INDENT, r.center().y), Align::Min, name, 14.0, colour::text());
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// The same for one of several, of which one is chosen.
pub fn one_of(ui: &mut Ui, name: &str, on: bool) -> Response {
    let response = entry(ui, "");
    level(ui.painter(), pos2(response.rect.left() + INDENT, response.rect.center().y), Align::Min, name, 14.0, if on { colour::accent() } else { colour::text() });
    response
}

/// The same with stars before the words.
pub fn so_many_stars(ui: &mut Ui, n: u8, words: &str, on: bool) -> Response {
    let response = entry(ui, "");
    let (p, r) = (ui.painter(), response.rect);
    for i in 0..n {
        star(p, pos2(r.left() + INDENT + 6.0 + 14.0 * f32::from(i), r.center().y), 5.5, colour::accent(), true);
    }
    level(p, pos2(r.left() + INDENT + 76.0, r.center().y), Align::Min, words, 13.0, if on { colour::accent() } else { colour::text() });
    response
}

/// What the lines below it in a menu are. The first has nothing above it to keep away from.
pub fn heading(ui: &mut Ui, name: &str, first: bool) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), if first { 20.0 } else { 32.0 }), Sense::hover());
    ui.painter().text(pos2(r.left() + INDENT, r.bottom() - 11.0), Align2::LEFT_CENTER, name, FontId::proportional(11.0), colour::quiet());
}

/// Where the words in a menu begin.
const INDENT: f32 = 9.0;

/// A push button with a small picture before the words.
pub fn pictured(ui: &mut Ui, picture: fn(&Painter, Pos2, Color32), text: &str, width: f32, height: f32) -> Response {
    let (face, response) = plate(ui, false, width, height);
    let p = ui.painter();
    let words = p.layout_no_wrap(text.to_owned(), FontId::proportional(14.0), colour::text());
    let left = face.center().x - (words.size().x + 23.0) / 2.0;
    picture(p, pos2(left + 8.0, face.center().y), colour::quiet());
    level(p, pos2(left + 23.0, face.center().y), Align::Min, text, 14.0, colour::text());
    response
}

/// A folder.
pub fn folder(p: &Painter, c: Pos2, ink: Color32) {
    p.rect_filled(Rect::from_min_max(c + vec2(-7.5, -6.0), c + vec2(-0.5, 0.0)), 1.5, ink);
    p.rect_filled(Rect::from_min_max(c + vec2(-7.5, -4.0), c + vec2(7.5, 6.0)), 1.5, ink);
    p.hline(c.x - 7.5..=c.x + 7.5, c.y - 1.5, Stroke::new(1.0_f32, colour::face()));
}

/// A floppy disk, with its shutter and its label.
pub fn disk(p: &Painter, c: Pos2, ink: Color32) {
    let hole = colour::face();
    let part = |from: (f32, f32), to: (f32, f32), round: f32, ink: Color32| p.rect_filled(Rect::from_min_max(c + vec2(from.0, from.1), c + vec2(to.0, to.1)), round, ink);
    p.add(Shape::convex_polygon([(-6.0, -6.5), (4.0, -6.5), (6.5, -4.0), (6.5, 6.0), (6.0, 6.5), (-6.0, 6.5), (-6.5, 6.0), (-6.5, -6.0)].map(|(x, y)| c + vec2(x, y)).to_vec(), ink, Stroke::NONE));
    part((-3.5, -6.5), (3.0, -2.0), 0.0, hole);
    part((0.5, -5.8), (2.0, -2.8), 0.0, ink);
    part((-4.5, 0.5), (4.5, 6.5), 0.0, hole);
    part((-3.0, 2.0), (3.0, 3.0), 0.0, ink);
    part((-3.0, 4.2), (3.0, 5.2), 0.0, ink);
}

/// A push button.
pub fn button(ui: &mut Ui, text: &str, width: f32, height: f32) -> Response {
    let (face, response) = plate(ui, false, width, height);
    let p = ui.painter();
    if text.chars().count() == 1 {
        // A sign alone, such as an arrow, is lower than capitals and stands on no line with others.
        let sign = p.layout_no_wrap(text.to_owned(), FontId::proportional(14.0), colour::text());
        p.galley(centred(&sign, face.center()), sign, colour::text());
    } else {
        level(p, face.center(), Align::Center, text, 14.0, colour::text());
    }
    response
}

/// A small display that opens a list when clicked.
pub fn field(ui: &mut Ui, text: &str, width: f32, height: f32, lit: bool) -> Response {
    let (r, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let p = ui.painter();
    let r = if theme::case() {
        theme::plain_key(p, r, if response.hovered() { 0.285 } else { 0.255 });
        r.translate(vec2(0.0, -theme::RISE))
    } else if stone::on() {
        stone::hollow(p, r, 6.0, colour::oklch(if response.hovered() { 0.885 } else { 0.865 }, 0.025, 78.0));
        r
    } else if lamp::on() {
        lamp::sunk(p, r);
        if response.hovered() {
            p.rect_filled(r, 4.0, lamp::cold().gamma_multiply(0.06));
        }
        r
    } else if sand::day() {
        // As the keys beside it.
        face_of(p, r, if response.hovered() { 0.285 } else { 0.255 }, 6.0);
        r
    } else {
        p.filled(r, 5.0, colour::lit(if response.hovered() { 0.16 } else { 0.12 }, 0.03));
        p.edged(r, 5.0, Stroke::new(1.0_f32, colour::line()));
        r
    };
    let ink = if !lit { colour::quiet() } else if theme::light() || lamp::on() { colour::text() } else { colour::accent() };
    let name = fitted(p, text, &[14.0], ink, r.width() - 48.0);
    place(p, r.center(), Align::Center, name, 14.0, ink);
    let c = pos2(r.right() - 14.0, r.center().y);
    p.add(Shape::convex_polygon(vec![c + vec2(-4.0, -2.0), c + vec2(4.0, -2.0), c + vec2(0.0, 3.0)], ink, Stroke::NONE));
    response.on_hover_cursor(CursorIcon::PointingHand)
}

fn slot(p: &Painter, at: Pos2, on: bool) {
    let slot = eframe::egui::Rect::from_center_size(at, vec2(24.0, 12.0));
    if theme::case() {
        theme::slider(p, slot, f32::from(u8::from(on)));
        return;
    }
    if glenz::on() {
        glenz::switch(p, slot, f32::from(u8::from(on)));
        return;
    }
    if stone::on() {
        stone::switch(p, slot, f32::from(u8::from(on)));
        return;
    }
    if lamp::on() {
        lamp::switch(p, slot, f32::from(u8::from(on)));
        return;
    }
    p.rect_filled(slot, 6.0, if on { colour::accent().gamma_multiply(0.45) } else if sand::on() { colour::track() } else { colour::well() });
    let knob = pos2(if on { slot.right() - 6.0 } else { slot.left() + 6.0 }, at.y);
    p.circle_filled(knob, 5.0, if on { colour::accent() } else { colour::quiet() });
}

/// Words that end at `right`, tell how things stand and open a list when clicked.
pub fn told(ui: &mut Ui, right: Pos2, text: &str, state: &str, lit: bool) -> Response {
    let ink = if lit { colour::accent() } else { colour::quiet() };
    let [name, state] = [(text, colour::text()), (state, ink)].map(|(t, ink)| ui.painter().layout_no_wrap(t.into(), FontId::proportional(13.0), ink));
    let wide = name.size().x + state.size().x + 40.0;
    let response = ui.allocate_rect(Rect::from_min_size(right - vec2(wide, 11.0), vec2(wide, 22.0)), Sense::click());
    let (p, r) = (ui.painter(), response.rect);
    if response.hovered() {
        p.filled(r, 5.0, colour::shade(0.33, 0.026));
    }
    let y = r.center().y - name.size().y / 2.0 + 1.0;
    let at = r.left() + 9.0 + name.size().x + 8.0;
    p.galley(pos2(r.left() + 9.0, y), name, ink);
    let end = at + state.size().x;
    p.galley(pos2(at, y), state, ink);
    arrow(p, pos2(end + 12.0, r.center().y), true);
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// One, two or three of three steps, as those that show how strong a signal is; from their lower left corner.
fn steps(p: &Painter, at: Pos2, lit: u8, on: bool) {
    for i in 0..3 {
        let left = at + vec2(5.0 * f32::from(i), 0.0);
        let colour = if i >= lit { colour::shade(0.36, 0.02) } else if on { colour::accent() } else { colour::quiet() };
        p.rect_filled(Rect::from_min_max(left - vec2(0.0, 4.0 + 3.0 * f32::from(i)), left + vec2(3.0, 0.0)), 1.0, colour);
    }
}

/// What the steps of a `choice` mean, as wide and high as one.
pub fn meaning(ui: &mut Ui, text: &str, width: f32) {
    let (r, _) = ui.allocate_exact_size(vec2(width, 42.0), Sense::hover());
    steps(ui.painter(), pos2(r.left() + 13.0, r.center().y + 5.0), 3, false);
    ui.painter().text(pos2(r.left() + 42.0, r.center().y), Align2::LEFT_CENTER, text, FontId::proportional(12.0), colour::quiet());
}

/// A line of its own at the end of a list of `choice`s, as wide and high as one.
pub fn remark(ui: &mut Ui, text: &str, width: f32) {
    let (r, _) = ui.allocate_exact_size(vec2(width, 42.0), Sense::hover());
    ui.painter().text(pos2(r.left() + 42.0, r.center().y), Align2::LEFT_CENTER, text, FontId::proportional(12.0), colour::text());
}

/// Something to turn on or off in a list, with a line about what it does and how much of three that is, if that can be said.
/// `note` tells how it stands with it here, and whether that is anything; if not, all of it is dim.
pub fn choice(ui: &mut Ui, text: &str, hint: &str, weight: u8, on: bool, width: f32, note: Option<(&str, bool)>) -> Response {
    let (r, response) = ui.allocate_exact_size(vec2(width, 42.0), Sense::click());
    let p = &mut ui.painter().clone();
    if response.hovered() {
        p.filled(r, 5.0, colour::shade(0.3, 0.024));
    }
    if let Some((note, lit)) = note {
        p.text(pos2(r.right() - 12.0, r.top() + 15.0), Align2::RIGHT_CENTER, note, FontId::proportional(12.0), if on && lit { colour::accent() } else { colour::quiet() });
        p.multiply_opacity(if lit { 1.0 } else { 0.55 });
    }
    slot(p, pos2(r.left() + 20.0, r.center().y), on);
    let name = p.text(pos2(r.left() + 42.0, r.top() + 14.0), Align2::LEFT_CENTER, text, FontId::proportional(14.0), if on { colour::text() } else { colour::quiet() });
    if weight > 0 {
        steps(p, pos2(name.right() + 10.0, r.top() + 18.0), weight, on);
    }
    p.text(pos2(r.left() + 42.0, r.top() + 31.0), Align2::LEFT_CENTER, hint, FontId::proportional(12.0), colour::quiet());
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// Something to press for more about what a `choice` in `r` has in its `note`, to the left of that.
pub fn more(ui: &Ui, r: Rect, note: &str, lit: bool) -> Response {
    let wide = ui.fonts(|f| f.layout_no_wrap(note.to_owned(), FontId::proportional(12.0), colour::text()).size().x);
    let c = pos2(r.right() - 12.0 - wide - 14.0, r.top() + 14.5);
    let response = ui.interact(Rect::from_center_size(c, vec2(24.0, 24.0)), ui.id().with("more"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    let ink = if response.hovered() { colour::text() } else if lit { colour::accent() } else { colour::quiet() };
    know(ui.painter(), c, ink);
    response
}

/// The sign for more about something: an i in a ring.
pub fn know(p: &Painter, c: Pos2, ink: Color32) {
    p.circle_stroke(c, 7.0, Stroke::new(1.2_f32, ink));
    p.circle_filled(c - vec2(0.0, 3.2), 1.0, ink);
    p.line_segment([c - vec2(0.0, 0.9), c + vec2(0.0, 3.7)], Stroke::new(1.5_f32, ink));
}

/// Whether something is at work, before its name: lit if it is, and an empty ring if not.
pub fn light(p: &Painter, c: Pos2, on: bool) {
    if on && glenz::on() {
        glenz::gem(p, c, Vec2::splat(5.5), colour::text(), colour::accent());
        return;
    }
    if on {
        p.circle_filled(c, 8.0, colour::accent().gamma_multiply(0.1));
        p.circle_filled(c, 6.0, colour::accent().gamma_multiply(0.18));
        p.circle_filled(c, 4.0, colour::accent());
    } else {
        p.circle_stroke(c, 3.4, Stroke::new(1.3_f32, colour::quiet()));
    }
}

/// A few keys of a keyboard, `size` high, around `c`: a synthesizer.
fn keys(p: &Painter, c: Pos2, size: f32, ink: Color32) {
    let r = Rect::from_center_size(c, vec2(size * 1.5, size));
    p.rect_stroke(r.shrink(0.5), 1.5, Stroke::new(1.0_f32, ink));
    for k in [1.0, 2.0, 3.0] {
        let x = r.left() + r.width() * k / 4.0;
        p.vline(x, r.y_range(), Stroke::new(0.8_f32, ink));
        p.rect_filled(Rect::from_min_max(pos2(x - size * 0.11, r.top()), pos2(x + size * 0.11, r.top() + size * 0.58)), 0.0, ink);
    }
}

/// How strong the overtones of a sound are, the lowest on the left. `below` is dB under the strongest.
pub fn overtones(p: &Painter, r: Rect, below: &[u8], ink: Color32) {
    const DEEP: f32 = 54.0;
    let wide = r.width() / below.len() as f32;
    p.hline(r.x_range(), r.bottom(), Stroke::new(1.0_f32, colour::line()));
    for (k, b) in below.iter().enumerate().filter(|(_, b)| f32::from(**b) < DEEP) {
        let x = r.left() + wide * k as f32;
        p.rect_filled(Rect::from_min_max(pos2(x, r.bottom() - r.height() * (1.0 - f32::from(*b) / DEEP)), pos2(x + wide - 1.0, r.bottom())), 0.5, ink);
    }
}

/// The same without a plate of its own.
pub fn small_toggle(ui: &mut Ui, text: &str, on: bool, width: f32, height: f32) -> Response {
    let (r, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let p = ui.painter();
    slot(p, pos2(r.left() + 14.0, r.center().y), on);
    level(p, pos2(r.left() + 33.0, r.center().y), Align::Min, text, 13.0, if on || response.hovered() { colour::text() } else { colour::quiet() });
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// One of several buttons of which one is lit.
pub fn lamp(ui: &mut Ui, text: &str, on: bool, width: f32, height: f32) -> Response {
    let (face, response) = plate(ui, on, width, height);
    let p = ui.painter();
    let led = pos2(face.left() + 13.0, face.center().y);
    if on {
        p.circle_filled(led, 8.0, colour::accent().gamma_multiply(0.18));
        p.circle_filled(led, 3.5, colour::accent());
    } else {
        p.circle_filled(led, 3.5, colour::well());
    }
    level(p, pos2(face.left() + 25.0, face.center().y), Align::Min, text, 14.0, if on { colour::text() } else { colour::quiet() });
    response
}

/// An arrow that goes round, for looking once more. While that goes on it is turned further and further.
pub fn again(p: &Painter, c: Pos2, size: f32, turned: f32, ink: Color32) {
    let at = |a: f32, r: f32| c + vec2((a + turned).sin(), -(a + turned).cos()) * r;
    let end = TAU * 0.86;
    p.add(Shape::line((0..=24).map(|i| at(TAU * 0.12 + (end - TAU * 0.12) * i as f32 / 24.0, size)).collect(), Stroke::new(1.3_f32, ink)));
    let head = size * 0.62;
    p.add(Shape::convex_polygon(vec![at(end, size - head), at(end, size + head), at(end + 0.85, size)], ink, Stroke::NONE));
}

/// An arrow that points up.
pub fn up(p: &Painter, c: Pos2, size: f32, ink: Color32) {
    let line = Stroke::new(1.3_f32, ink);
    let top = c - vec2(0.0, size);
    p.line_segment([top, c + vec2(0.0, size)], line);
    p.add(Shape::line(vec![top + vec2(-0.75 * size, 0.75 * size), top, top + vec2(0.75 * size, 0.75 * size)], line));
}

/// Something more, or with `turn` nothing more of it: a cross that lies on its side.
pub fn cross(p: &Painter, c: Pos2, size: f32, turn: bool, ink: Color32) {
    let arms = if turn { [vec2(0.72, 0.72), vec2(0.72, -0.72)] } else { [vec2(1.0, 0.0), vec2(0.0, 1.0)] };
    for a in arms {
        p.line_segment([c - a * size, c + a * size], Stroke::new(1.4_f32, ink));
    }
}

/// A pencil: the words beside it can be changed.
pub fn pencil(p: &Painter, c: Pos2, size: f32, ink: Color32) {
    // Along the pencil from its point, and across it.
    let (along, across) = (vec2(0.707, -0.707) * size, vec2(0.707, 0.707) * size);
    let at = |a: f32, b: f32| c + along * (a - 1.15) + across * b;
    let line = Stroke::new(1.2_f32, ink);
    p.add(Shape::closed_line(vec![at(0.0, 0.0), at(0.7, -0.36), at(2.3, -0.36), at(2.3, 0.36), at(0.7, 0.36)], line));
    p.line_segment([at(1.8, -0.36), at(1.8, 0.36)], line);
}

/// A window with a small one in its corner.
pub fn small_one(p: &Painter, c: Pos2, size: f32, ink: Color32) {
    let whole = Rect::from_center_size(c, vec2(2.0, 1.56) * size);
    p.rect_stroke(whole, 2.0, Stroke::new(1.3_f32, ink));
    p.rect_filled(Rect::from_min_max(whole.max - vec2(1.12, 0.84) * size, whole.max - vec2(0.3, 0.3) * size), 1.0, ink);
}

/// Two arrows away from each other: something becomes larger.
pub fn apart(p: &Painter, c: Pos2, size: f32, ink: Color32) {
    let line = Stroke::new(1.3_f32, ink);
    for turn in [1.0, -1.0] {
        let at = |x: f32, y: f32| c + vec2(x, -y) * size * turn;
        p.line_segment([at(0.2, 0.2), at(1.0, 1.0)], line);
        p.add(Shape::line(vec![at(0.3, 1.0), at(1.0, 1.0), at(1.0, 0.3)], line));
    }
}

/// A drawing pin. It stands when it holds something, and lies on its side when it does not.
pub fn pin(p: &Painter, c: Pos2, size: f32, holds: bool, ink: Color32) {
    let (sin, cos) = if holds { (0.0, 1.0) } else { (TAU / 8.0).sin_cos() };
    let at = |x: f32, y: f32| c + vec2(x * cos - y * sin, x * sin + y * cos) * size;
    let full = |half: [f32; 2], from: f32, to: f32| p.add(Shape::convex_polygon(vec![at(-half[0], from), at(half[0], from), at(half[1], to), at(-half[1], to)], ink, Stroke::NONE));
    // Its head, its neck and the collar that keeps it from going in too far.
    full([0.56, 0.56], -1.0, -0.74);
    full([0.34, 0.34], -0.76, -0.1);
    full([0.36, 0.7], -0.12, 0.18);
    full([0.7, 0.7], 0.17, 0.3);
    p.line_segment([at(0.0, 0.3), at(0.0, 1.0)], Stroke::new(1.3_f32, ink));
}

/// How loud it is, on a short line behind a loudspeaker. The wheel turns it as well. Tells whether it was changed.
pub fn volume(ui: &Ui, r: Rect, value: &mut f32) -> bool {
    let response = ui.interact(r, ui.id().with("volume"), Sense::click_and_drag());
    let track = Rect::from_min_max(pos2(r.left() + 22.0, r.center().y - 2.0), pos2(r.right(), r.center().y + 2.0));
    let was = *value;
    if let Some(at) = response.interact_pointer_pos().filter(|_| response.is_pointer_button_down_on() || response.clicked()) {
        *value = ((at.x - track.left()) / track.width()).clamp(0.0, 1.0);
    } else if response.hovered() {
        *value = (*value + ui.input(|i| i.smooth_scroll_delta.y) * 0.001).clamp(0.0, 1.0);
    }
    let near = response.hovered() || response.dragged();
    let (p, ink, x) = (ui.painter(), if near { colour::text() } else { colour::quiet() }, track.left() + track.width() * *value);
    let at = |x: f32, y: f32| pos2(r.left() + x, r.center().y + y);
    p.rect_filled(Rect::from_min_max(at(0.0, -2.2), at(3.4, 2.2)), 0.5, ink);
    p.add(Shape::convex_polygon(vec![at(2.8, -2.2), at(7.0, -5.4), at(7.0, 5.4), at(2.8, 2.2)], ink, Stroke::NONE));
    // One wave when it is soft, and two when it is loud.
    for (far, from) in [(3.2, 0.0), (6.0, 0.5)] {
        if *value > from {
            p.add(Shape::line(arc(at(7.4, 0.0), far, -TAU / 8.0, TAU / 8.0), Stroke::new(1.3_f32, ink)));
        }
    }
    if stone::on() {
        stone::groove(p, track.expand2(vec2(0.0, 0.5)), x);
    } else if lamp::on() {
        lamp::thread(p, track, x);
        p.circle_filled(pos2(x, track.center().y), if near { 4.5 } else { 3.4 }, colour::text());
    } else if sand::on() {
        p.rect_filled(track.shrink2(vec2(0.0, 1.2)), 0.8, colour::track());
        p.rect_filled(track.shrink2(vec2(0.0, 0.8)).with_max_x(x), 1.2, colour::accent());
    } else {
        p.rect_filled(track, 2.0, colour::well());
        p.rect_filled(track.with_max_x(x), 2.0, colour::accent());
    }
    if glenz::on() {
        glenz::band(p, track, x);
        glenz::grip(p, pos2(x, track.center().y), if near { vec2(6.0, 8.0) } else { vec2(5.0, 7.0) });
    } else if theme::case() {
        theme::grip(p, pos2(x, track.center().y + 0.5), vec2(9.0, 15.0));
    } else if stone::on() {
        stone::grip(p, pos2(x, track.center().y), if near { 6.0 } else { 5.0 });
    } else if near {
        p.circle_filled(pos2(x, track.center().y), 5.0, colour::text());
    }
    response.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(format!("{}  {:.0} %", super::text::VOLUME, *value * 100.0));
    *value != was
}

/// Lines of text and an arrow that puts them down somewhere: a list that is saved.
pub fn keep(p: &Painter, c: Pos2, size: f32, ink: Color32) {
    let at = |x: f32, y: f32| c + vec2(x, y) * size;
    let line = |a, b| p.line_segment([a, b], Stroke::new(1.4_f32, ink));
    line(at(0.0, -1.1), at(0.0, 0.3));
    line(at(-1.05, 0.55), at(-1.05, 1.0));
    line(at(1.05, 0.55), at(1.05, 1.0));
    line(at(-1.05, 1.0), at(1.05, 1.0));
    p.add(Shape::convex_polygon(vec![at(-0.55, -0.1), at(0.55, -0.1), at(0.0, 0.55)], ink, Stroke::NONE));
}

/// The time it was, for what is past.
pub fn past(p: &Painter, c: Pos2, size: f32, ink: Color32) {
    p.circle_stroke(c, size, Stroke::new(1.3_f32, ink));
    p.add(Shape::line(vec![c - vec2(0.0, size * 0.62), c, c + vec2(size * 0.45, size * 0.25)], Stroke::new(1.3_f32, ink)));
}

/// A ring with a dot in it and four marks around: here it is.
pub fn target(p: &Painter, c: Pos2, size: f32, ink: Color32) {
    let line = Stroke::new(1.3_f32, ink);
    p.circle_stroke(c, size * 0.72, line);
    p.circle_filled(c, size * 0.24, ink);
    for way in [vec2(0.0, 1.0), vec2(0.0, -1.0), vec2(1.0, 0.0), vec2(-1.0, 0.0)] {
        p.line_segment([c + way * size * 0.72, c + way * size * 1.15], line);
    }
}

/// A funnel with a line through it: what a filter has left out.
pub fn left_out(p: &Painter, c: Pos2, size: f32, ink: Color32) {
    let at = |x: f32, y: f32| c + vec2(x, y) * size;
    let line = Stroke::new(1.2_f32, ink);
    p.add(Shape::closed_line(vec![at(-1.0, -0.85), at(1.0, -0.85), at(0.25, 0.1), at(0.25, 0.95), at(-0.25, 0.7), at(-0.25, 0.1)], line));
    p.line_segment([at(-1.0, 1.0), at(1.0, -1.0) + vec2(0.0, size * 0.1)], line);
}

/// Something is not as it should be.
pub fn warning(p: &Painter, c: Pos2, size: f32, ink: Color32) {
    let line = Stroke::new(1.3_f32, ink);
    p.add(Shape::closed_line([(-1.0, 0.8), (0.0, -1.0), (1.0, 0.8)].map(|(x, y)| c + vec2(x, y) * size).to_vec(), line));
    p.vline(c.x, c.y - size * 0.35..=c.y + size * 0.25, line);
    p.circle_filled(c + vec2(0.0, size * 0.52), 0.8, ink);
}

/// A wheel with teeth, for settings.
pub fn gear(p: &Painter, c: Pos2, size: f32, ink: Color32) {
    const TEETH: usize = 8;
    let at = |a: f32, r: f32| c + vec2(a.sin(), -a.cos()) * r * size;
    let points = (0..TEETH).flat_map(|i| [(-0.29, 0.76), (-0.2, 1.0), (0.2, 1.0), (0.29, 0.76)].map(|(a, r)| at(TAU * (i as f32 + a) / TEETH as f32, r))).collect();
    p.add(Shape::closed_line(points, Stroke::new(1.3_f32, ink)));
    p.circle_stroke(c, size * 0.34, Stroke::new(1.3_f32, ink));
}

/// The sign of a favourite, or its outline.
pub fn star(p: &Painter, c: Pos2, size: f32, ink: Color32, full: bool) {
    let points: Vec<Pos2> = (0..10).map(|i| (TAU * i as f32 / 10.0, if i % 2 == 0 { size } else { size * 0.45 })).map(|(a, r)| c + vec2(a.sin(), -a.cos()) * r).collect();
    if full {
        let mut m = Mesh::default();
        m.colored_vertex(c, ink);
        points.iter().for_each(|q| m.colored_vertex(*q, ink));
        (0..10).for_each(|i| m.add_triangle(0, 1 + i, 1 + (i + 1) % 10));
        p.add(m);
    }
    p.add(Shape::closed_line(points, Stroke::new(1.0_f32, ink)));
}

/// A small one of several that may each be on or off.
pub fn chip(ui: &mut Ui, text: &str, on: bool) -> Response {
    let ink = on_pill(on, colour::quiet());
    let words = ui.painter().layout_no_wrap(text.into(), FontId::proportional(12.0), ink);
    let (r, response) = pill(ui, words.size().x, on);
    place(ui.painter(), r.center(), Align::Center, words, 12.0, ink);
    response
}

/// The same with a star before the text, if there is any.
pub fn stars(ui: &mut Ui, text: &str, on: bool) -> Response {
    let ink = on_pill(on, colour::quiet());
    let words = ui.painter().layout_no_wrap(text.into(), FontId::proportional(12.0), ink);
    let beside = if text.is_empty() { 0.0 } else { words.size().x + 4.0 };
    let (r, response) = pill(ui, 12.0 + beside, on);
    star(ui.painter(), pos2(r.left() + 13.0, r.center().y + 0.5), 5.5, ink, on);
    place(ui.painter(), pos2(r.left() + 23.0, r.center().y), Align::Min, words, 12.0, ink);
    response
}

/// The same with three lines before the text, each shorter than the one above it: for how a list is arranged.
pub fn arranged(ui: &mut Ui, text: &str, on: bool) -> Response {
    let ink = on_pill(on, colour::quiet());
    let words = ui.painter().layout_no_wrap(text.into(), FontId::proportional(12.0), ink);
    let beside = if text.is_empty() { 0.0 } else { words.size().x + 4.0 };
    let (r, response) = pill(ui, 12.0 + beside, on);
    for (y, wide) in [(-4.0, 11.0), (0.0, 7.5), (4.0, 4.0)] {
        let left = pos2(r.left() + 7.5, r.center().y + y);
        ui.painter().line_segment([left, left + vec2(wide, 0.0)], Stroke::new(1.5_f32, ink));
    }
    place(ui.painter(), pos2(r.left() + 23.0, r.center().y), Align::Min, words, 12.0, ink);
    response
}

/// What is written on such a button. In Sandstone it is itself of clay when it is on.
fn on_pill(on: bool, off: Color32) -> Color32 {
    if !on { off } else if stone::on() { stone::pale() } else { colour::accent() }
}

fn pill(ui: &mut Ui, wide: f32, on: bool) -> (Rect, Response) {
    let (r, response) = ui.allocate_exact_size(vec2(wide + 14.0, 22.0), Sense::click());
    let down = sinking(ui, &response, response.is_pointer_button_down_on() || response.clicked());
    let (r, light) = (r.translate(vec2(0.0, down)), if response.hovered() { 0.045 } else { 0.0 } - 0.09 * down);
    let r = if theme::case() {
        theme::plain_key(ui.painter(), r, if on { 0.3 } else { 0.2 } + light);
        r.translate(vec2(0.0, -theme::RISE))
    } else if on && glenz::on() {
        glenz::chip(ui.painter(), r, light);
        r
    } else if stone::on() {
        if on {
            stone::chip(ui.painter(), r, light);
        } else {
            stone::lifted(ui.painter(), r, 4.0, light * 0.5);
        }
        r
    } else {
        ui.painter().filled(r, 4.0, if on { colour::lit(0.33 + light, 0.035) } else { colour::shade(0.265 + light, 0.024) });
        r
    };
    (r, response.on_hover_cursor(CursorIcon::PointingHand))
}

/// The dot that stands before songs that were not heard, on a small button.
pub fn dot(ui: &mut Ui, on: bool) -> Response {
    let (r, response) = pill(ui, 12.0, on);
    ui.painter().circle_filled(r.center(), 3.5, on_pill(on, colour::quiet()));
    response
}

/// A small one that opens something below it and closes it again. It is lit when what is in there is at work.
pub fn fold(ui: &mut Ui, text: &str, open: bool, lit: bool) -> Response {
    let ink = on_pill(lit, colour::text());
    let words = ui.painter().layout_no_wrap(text.into(), FontId::proportional(12.0), ink);
    let (r, response) = pill(ui, words.size().x + 13.0, lit);
    let (p, c) = (ui.painter(), pos2(r.left() + 11.0, r.center().y));
    pointer(p, c, open, on_pill(lit && stone::on(), colour::quiet()));
    place(p, pos2(c.x + 9.0, c.y), Align::Min, words, 12.0, ink);
    response
}

/// Down for what is open, and to the right for what is not.
pub fn arrow(p: &Painter, c: Pos2, open: bool) {
    pointer(p, c, open, colour::quiet());
}

fn pointer(p: &Painter, c: Pos2, open: bool, ink: Color32) {
    let points = if open { [vec2(-4.0, -2.5), vec2(4.0, -2.5), vec2(0.0, 3.0)] } else { [vec2(-2.5, -4.0), vec2(3.0, 0.0), vec2(-2.5, 4.0)] };
    p.add(Shape::convex_polygon(points.map(|a| c + a).to_vec(), ink, Stroke::NONE));
}

/// Two handles on one line, for what lies between them. They stand on one of so many places each.
pub fn span(ui: &mut Ui, width: f32, places: usize, ends: &mut [usize; 2]) -> Response {
    let (r, response) = ui.allocate_exact_size(vec2(width, 20.0), Sense::click_and_drag());
    let track = Rect::from_center_size(r.center(), vec2(width - 14.0, 4.0));
    let last = places.saturating_sub(1).max(1) as f32;
    let x = |i: usize| track.left() + track.width() * i as f32 / last;
    let id = response.id.with("held");
    let down = response.is_pointer_button_down_on() || response.dragged() || response.clicked();
    if let Some(at) = response.interact_pointer_pos().filter(|_| down) {
        // The nearer one, until it is let go.
        let held = ui.data(|d| d.get_temp::<usize>(id)).unwrap_or_else(|| nearer([x(ends[0]), x(ends[1])], at.x));
        ui.data_mut(|d| d.insert_temp(id, held));
        let place = ((at.x - track.left()) / track.width() * last).round().clamp(0.0, last) as usize;
        ends[held] = if held == 0 { place.min(ends[1]) } else { place.max(ends[0]) };
    }
    if !response.is_pointer_button_down_on() && !response.dragged() {
        ui.data_mut(|d| d.remove::<usize>(id));
    }
    let p = ui.painter();
    if stone::on() {
        stone::hollow(p, track.expand2(vec2(0.0, 0.5)), 2.5, colour::well());
    } else if lamp::on() {
        lamp::thread(p, track, track.left());
    } else {
        p.rect_filled(track, 2.0, colour::well());
    }
    p.rect_filled(Rect::from_x_y_ranges(x(ends[0])..=x(ends[1]), track.y_range()).shrink2(vec2(0.0, if lamp::on() { 1.1 } else { 0.0 })), 2.0, colour::accent());
    for e in *ends {
        if glenz::on() {
            glenz::grip(p, pos2(x(e), track.center().y), vec2(6.0, 8.0));
            continue;
        }
        if stone::on() {
            stone::grip(p, pos2(x(e), track.center().y), 6.5);
            continue;
        }
        p.circle_filled(pos2(x(e), track.center().y), if lamp::on() { 4.5 } else { 6.0 }, colour::text());
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// Which of two handles a click is for. Where both stand on one spot, it is the one that can go there.
fn nearer(ends: [f32; 2], at: f32) -> usize {
    let [a, b] = ends.map(|e| (e - at).abs());
    usize::from(if a == b { at > ends[0] } else { b < a })
}

#[derive(Clone, Copy)]
pub enum Sign {
    Play,
    Pause,
    Back,
    Forward,
    /// To what was heard before.
    Return,
    /// The same song over and over, and whether that is on.
    Repeat(bool),
    /// Songs in no order, and whether that is on.
    Shuffle(bool),
    /// What waits to be played, and how many songs that are.
    Queue(usize),
}

/// How far down a button is a while after it was pressed: all the way for so long that a quick click is seen too, and
/// then softly up again.
fn sunk(since: f64) -> f32 {
    ((0.3 - since) / 0.2).clamp(0.0, 1.0) as f32
}

/// How far down this one is now. `now` tells that it is pressed.
fn sinking(ui: &Ui, response: &Response, now: bool) -> f32 {
    let (time, id) = (ui.input(|i| i.time), response.id.with("pressed"));
    if now {
        ui.data_mut(|d| d.insert_temp(id, time));
    }
    let down = ui.data(|d| d.get_temp::<f64>(id)).map_or(0.0, |t| sunk(time - t));
    if down > 0.0 {
        ui.ctx().request_repaint();
    }
    down
}

/// A sign that is a button. There is a plate below it when the mouse is there, and it goes down when it is pressed.
/// One that is not `able` to do anything now is dim, and only tells why.
pub fn icon(ui: &Ui, zone: Rect, id: Id, able: bool, draw: impl Fn(&Painter, Pos2, Color32)) -> Response {
    let response = ui.interact(zone, id, Sense::click());
    if !able {
        draw(ui.painter(), zone.center(), colour::line());
        return response;
    }
    let down = sinking(ui, &response, response.is_pointer_button_down_on() || response.clicked());
    let (p, move_by) = (ui.painter(), vec2(0.0, down));
    if response.hovered() || down > 0.0 {
        face_of(p, Rect::from_center_size(zone.center(), vec2(24.0, 24.0)).translate(move_by), 0.3 - 0.07 * down, 6.0);
    }
    draw(p, zone.center() + move_by, if response.hovered() || down > 0.0 { colour::accent() } else { colour::quiet() });
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// A round button for the transport. `tapped` is for a key that does the same.
pub fn round(ui: &mut Ui, sign: Sign, size: f32, active: bool, tapped: bool) -> Response {
    let (r, response) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    let down = sinking(ui, &response, active && (tapped || response.is_pointer_button_down_on() || response.clicked()));
    let (p, mut c) = (ui.painter(), r.center() + vec2(0.0, 1.5 * down));
    let light = if response.hovered() && active { 0.05 } else { 0.0 } - 0.12 * down;
    // The one in the middle has a ring, which shines while there is music.
    let ring: f32 = match sign {
        Sign::Pause if active => 1.0,
        Sign::Play if active => 0.7,
        _ => 0.0,
    };
    let case = theme::case();
    let middle = matches!(sign, Sign::Play | Sign::Pause);
    if case {
        let key = r.translate(vec2(0.0, 1.5 * down));
        theme::soft_key(p, key.center(), size * 0.5, middle, light * 0.6);
        c.y -= 1.3;
        if middle {
            // It has a lamp, which is lit while there is music.
            c.y -= size * 0.036;
            theme::led(p, Rect::from_center_size(pos2(c.x, key.center().y + size * 0.29), vec2(size * 0.29, 3.0)), theme::green(), ring == 1.0);
        }
    } else if glenz::on() {
        if middle {
            // The figure is a little larger than the key, and stands still in a pause.
            glenz::solid(p, c, size * 0.35, if active { 1.0 } else { 0.35 });
        } else {
            glenz::key(p, c, size * 0.5, light);
        }
    } else if stone::on() {
        stone::key(p, c, size * 0.5 - if middle { 0.0 } else { 1.0 }, middle, active, light * 0.4);
    } else if lamp::on() {
        lamp::round(p, c, size * 0.5, middle, light);
    } else if sand::on() {
        if sand::day() {
            // The pyramids and the dunes are seen through it.
            p.circle_filled(c, size * 0.5, colour::oklch(0.985 - light.abs(), 0.008, 238.0).gamma_multiply(if middle { 0.6 } else { 0.5 } + 2.0 * light.abs()));
            p.circle_stroke(c, size * 0.5 - 0.5, Stroke::new(1.0_f32, colour::oklch(0.99, 0.006, 238.0).gamma_multiply(0.5)));
        } else {
            p.circle_filled(c, size * 0.5, colour::shade(if middle { 0.28 } else { 0.25 } + light, 0.027));
        }
        if middle && active {
            sand::ring(p, c, size * 0.5, if ring == 1.0 { 1.0 } else { 0.55 });
        }
    } else {
        shade(p, r.center() + vec2(0.0, 2.0), size * 0.5 - 3.0, 6.0, 110);
        if ring == 1.0 {
            for (more, much) in [(2.0, 0.16), (4.0, 0.09), (6.5, 0.05)] {
                p.circle_filled(c, size * 0.5 + more, colour::accent().gamma_multiply(much));
            }
        }
        disc(p, c, size * 0.5, colour::shade(0.315 + light, 0.025), colour::shade(0.255 + light, 0.025));
        p.circle_stroke(c, size * 0.5 - 0.5, Stroke::new(1.0_f32, colour::shade(0.38, 0.025)));
        p.circle_stroke(c, size * 0.5 - 1.0, Stroke::new(2.0_f32, colour::accent().gamma_multiply(ring.max(0.8 * down))));
    }
    let switch = match sign {
        Sign::Repeat(on) | Sign::Shuffle(on) => Some(on),
        Sign::Queue(n) => Some(n > 0),
        _ => None,
    };
    let tint = if let Some(on) = switch { if on { colour::accent() } else { colour::quiet() } } else if case && middle { Color32::from_white_alpha(if active { 255 } else { 110 }) } else if stone::on() && middle { stone::pale() } else if (case || stone::on() || lamp::on() || glenz::on() || sand::day()) && active { colour::text() } else if active { colour::oklch(0.93 - 0.13 * down, 0.012 + 0.133 * down, 85.0 - 13.0 * down) } else { colour::shade(0.42, 0.02) };
    let s = size * 0.17;
    let triangle = |x: f32, turn: f32| Shape::convex_polygon(vec![pos2(x + s * turn, c.y), pos2(x - s * 0.7 * turn, c.y - s), pos2(x - s * 0.7 * turn, c.y + s)], tint, Stroke::NONE);
    let bar = |x: f32, w: f32| Rect::from_center_size(pos2(x, c.y), vec2(w, s * 2.0));
    // On the figure of Glenz it needs something dark around it.
    let around = Stroke::new(if glenz::on() { size * 0.09 } else { 0.0 }, colour::well());
    // One that is on shines a little.
    if switch == Some(true) && !case && !glenz::on() && !stone::on() && !lamp::on() {
        p.circle_filled(c, size * 0.5 + 3.0, colour::accent().gamma_multiply(0.12));
    }
    match sign {
        Sign::Play => {
            if !around.is_empty() {
                p.add(Shape::closed_line(vec![pos2(c.x + s * 1.25, c.y), pos2(c.x - s * 0.7, c.y + s), pos2(c.x - s * 0.7, c.y - s)], around));
            }
            p.add(triangle(c.x + s * 0.1, 1.15));
        }
        Sign::Pause => {
            if !around.is_empty() {
                p.rect_filled(bar(c.x - s * 0.55, s * 0.6).expand(around.width * 0.5), 1.0, around.color);
                p.rect_filled(bar(c.x + s * 0.55, s * 0.6).expand(around.width * 0.5), 1.0, around.color);
            }
            p.rect_filled(bar(c.x - s * 0.55, s * 0.6), 1.0, tint);
            p.rect_filled(bar(c.x + s * 0.55, s * 0.6), 1.0, tint);
        }
        Sign::Back | Sign::Forward => {
            let turn = if matches!(sign, Sign::Back) { -1.0 } else { 1.0 };
            p.add(triangle(c.x - s * 0.15 * turn, turn));
            p.rect_filled(bar(c.x + s * 1.05 * turn, s * 0.4), 1.0, tint);
        }
        Sign::Shuffle(_) => {
            // Two ways that cross, one of them above the other.
            let (s, line) = (s * 1.3, Stroke::new(size * 0.055, tint));
            for turn in [1.0, -1.0] {
                let at = |x: f32, y: f32| c + vec2(x, y * turn) * s;
                let way: Vec<Pos2> = [at(-1.15, -0.55)].into_iter().chain((0..=16).map(|i| i as f32 / 16.0).map(|t| at(-0.6 + 1.1 * t, -0.55 * (t * PI).cos()))).chain([at(1.1, 0.55)]).collect();
                if turn > 0.0 {
                    p.add(Shape::line(way, line));
                } else {
                    p.add(Shape::line(way[..7].to_vec(), line));
                    p.add(Shape::line(way[12..].to_vec(), line));
                }
                p.add(Shape::line(vec![at(0.72, 0.13), at(1.14, 0.55), at(0.72, 0.97)], line));
            }
        }
        Sign::Queue(n) => {
            // Lines of a list, and the first of them is played next.
            let (s, line) = (s * 1.3, Stroke::new(size * 0.055, tint));
            let at = |x: f32, y: f32| c + vec2(x, y) * s;
            p.add(Shape::convex_polygon(vec![at(-1.05, -1.05), at(-0.35, -0.65), at(-1.05, -0.25)], tint, Stroke::NONE));
            p.line_segment([at(0.0, -0.65), at(1.05, -0.65)], line);
            for y in [0.12, 0.85] {
                p.line_segment([at(-1.05, y), at(1.05, y)], line);
            }
            if n > 0 {
                let ink = if theme::light() { colour::card() } else { colour::well() };
                let words = p.layout_no_wrap(n.to_string(), FontId::proportional(10.0), ink);
                let plate = Rect::from_center_size(c + vec2(0.4, -0.42) * size, vec2((words.size().x + 7.0).max(14.0), 14.0));
                p.rect_filled(plate, 7.0, colour::accent());
                p.galley(centred(&words, plate.center()), words, ink);
            }
        }
        Sign::Repeat(_) => {
            // Two arrows, each around a corner and on to the tail of the other.
            let (s, line) = (s * 1.35, Stroke::new(size * 0.055, tint));
            for turn in [1.0, -1.0] {
                let at = |x: f32, y: f32| c + vec2(x, y) * s * turn;
                let corner = (0..=6).map(|i| TAU * (0.5 + i as f32 / 24.0)).map(|a| at(-0.6 + 0.5 * a.cos(), -0.2 + 0.5 * a.sin()));
                p.add(Shape::line([at(-1.1, 0.1)].into_iter().chain(corner).chain([at(1.0, -0.7)]).collect(), line));
                p.add(Shape::line(vec![at(0.6, -1.15), at(1.05, -0.7), at(0.6, -0.25)], line));
            }
        }
        Sign::Return => {
            // Around a bend and back to the left.
            let (s, line) = (s * 1.25, Stroke::new(size * 0.055, tint));
            let bend = c + vec2(s * 0.45, s * 0.15);
            let around = (0..=12).map(|i| TAU * (i as f32 / 24.0 - 0.25)).map(|a| bend + vec2(a.cos(), a.sin()) * s * 0.75);
            let tip = pos2(c.x - s * 1.1, bend.y - s * 0.75);
            p.add(Shape::line([tip].into_iter().chain(around).chain([pos2(c.x - s * 0.5, bend.y + s * 0.75)]).collect(), line));
            p.add(Shape::line(vec![tip + vec2(s * 0.6, -s * 0.6), tip, tip + vec2(s * 0.6, s * 0.6)], line));
        }
    }
    if active { response.on_hover_cursor(CursorIcon::PointingHand) } else { response }
}

/// How much room there is at both ends of the timeline, for what one takes hold of.
pub const ASIDE: f32 = 6.0;

/// Returns where to go, 0..=1, when let go or clicked. `marks` are places in it, and `named` tells about one of them. A click
/// close to one goes there.
pub fn seek(ui: &mut Ui, width: f32, now: f32, held: &mut Option<f32>, (warm, hint): (&[f32], &str), marks: &[f32], named: impl Fn(f32) -> String) -> Option<f32> {
    const NEAR: f32 = 4.0;
    let (r, response) = ui.allocate_exact_size(vec2(width, 26.0), Sense::click_and_drag());
    let track = Rect::from_center_size(r.center(), vec2(width - 2.0 * ASIDE, 5.0));
    let pointed = response.interact_pointer_pos().map(|p| ((p.x - track.left()) / track.width()).clamp(0.0, 1.0));
    let mark = |x: f32| marks.iter().copied().map(|m| (m, (track.left() + track.width() * m - x).abs())).filter(|m| m.1 <= NEAR).min_by(|a, b| a.1.total_cmp(&b.1)).map(|m| m.0);
    let pointed = if response.dragged() { pointed } else { response.interact_pointer_pos().and_then(|p| mark(p.x)).or(pointed) };
    if response.dragged() || response.is_pointer_button_down_on() {
        *held = pointed.or(*held);
    }
    let t = held.unwrap_or(now).clamp(0.0, 1.0);
    let p = ui.painter();
    let x = track.left() + track.width() * t;
    if stone::on() {
        stone::groove(p, track.expand2(vec2(0.0, 0.5)), x);
    } else if lamp::on() {
        // Its line is drawn below, together with the lamp.
    } else if sand::on() {
        p.rect_filled(track.shrink2(vec2(0.0, 1.7)), 0.8, if sand::day() { colour::track() } else { colour::shade(0.35, 0.026) });
    } else {
        p.rect_filled(track, 2.5, colour::well());
    }
    // Under it are the parts one goes back to. Once is little, and many times are not too much.
    let most = warm.iter().copied().fold(3.0, f32::max);
    if warm.iter().any(|w| *w > 0.0) && sand::on() {
        sand::drifts(p, track, warm, most);
    } else if warm.iter().any(|w| *w > 0.0) {
        let mut band = Mesh::default();
        for i in 0..=warm.len() {
            // Without steps from one part to the next.
            let [a, b] = [i.checked_sub(1), Some(i)].map(|i| i.and_then(|i| warm.get(i)).copied().unwrap_or(0.0));
            let ink = colour::warm().gamma_multiply(((a + b) * 0.5 / most).sqrt());
            let x = track.left() + track.width() * i as f32 / warm.len() as f32;
            let [top, bottom] = if lamp::on() { [4.6, 6.0] } else { [3.5, 6.5] };
            band.colored_vertex(pos2(x, track.bottom() + top), ink);
            band.colored_vertex(pos2(x, track.bottom() + bottom), ink);
            if let Some(n) = (2 * i as u32).checked_sub(2) {
                band.add_triangle(n, n + 1, n + 2);
                band.add_triangle(n + 1, n + 2, n + 3);
            }
        }
        p.add(Shape::mesh(band));
    }
    let over = response.hover_pos().and_then(|p| mark(p.x));
    for m in marks {
        let at = pos2(track.left() + track.width() * m, track.bottom() + 2.5);
        p.rect_filled(Rect::from_min_size(at - vec2(0.75, 0.0), vec2(1.5, 5.5)), 0.0, if over == Some(*m) { colour::accent() } else { colour::quiet() });
    }
    if !stone::on() && !lamp::on() {
        p.rect_filled(Rect::from_min_max(track.min, pos2(x, track.bottom())).shrink2(vec2(0.0, if sand::on() { 1.3 } else { 0.0 })), 2.5, colour::accent());
    }
    if glenz::on() {
        glenz::band(p, track, x);
        glenz::grip(p, pos2(x, track.center().y), vec2(8.0, 10.0));
    } else if theme::case() {
        theme::grip(p, pos2(x, track.center().y + 0.5), vec2(15.0, 21.0));
    } else if stone::on() {
        stone::grip(p, pos2(x, track.center().y), 8.0);
    } else if lamp::on() {
        lamp::timeline(p, track, x, t);
    } else {
        p.circle_filled(pos2(x, track.center().y), 11.0, colour::accent().gamma_multiply(0.15));
        p.circle_filled(pos2(x, track.center().y), 6.5, colour::text());
    }
    let done = response.drag_stopped() || response.clicked();
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    if let Some(m) = over {
        response.on_hover_text(named(m));
    } else if warm.iter().any(|w| *w > 0.0) {
        response.on_hover_text(hint);
    }
    if done { held.take().or(pointed) } else { None }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Context, Key, Modifiers, PointerButton, RawInput};

    #[test]
    fn a_click_takes_the_handle_that_can_go_there() {
        assert_eq!([10.0, 40.0, 60.0, 95.0].map(|at| nearer([20.0, 90.0], at)), [0, 0, 1, 1]);
        assert_eq!([10.0, 40.0].map(|at| nearer([20.0; 2], at)), [0, 1]);
    }

    #[test]
    fn a_quick_click_can_be_seen() {
        assert_eq!((sunk(0.0), sunk(0.09), sunk(0.31)), (1.0, 1.0, 0.0));
        assert!((0..30).all(|i| sunk(f64::from(i) / 100.0) >= sunk(f64::from(i + 1) / 100.0)));
    }

    #[test]
    fn a_knob_turns_without_jumps_and_arrives() {
        let g = Glide { from: 0.9, to: 0.2, start: 5.0 };
        let path: Vec<f32> = (0..=30).map(|i| g.at(5.0 + f64::from(i) / 100.0)).collect();
        assert_eq!((path[0], path[30]), (0.9, 0.2));
        assert!(path.windows(2).all(|w| w[1] <= w[0] && w[0] - w[1] < 0.1));
        // Another preset while it still turns: it goes on from where it is.
        let next = Glide { from: g.at(5.1), to: 1.0, start: 5.1 };
        assert!((next.at(5.1) - g.at(5.1)).abs() < 1e-5);
    }

    /// A number as somebody at the computer gets it: what happens in each picture after the other.
    fn after(events: &[Vec<Event>]) -> f32 {
        let (ctx, mut value) = (Context::default(), 30.0);
        let at = Rect::from_min_size(pos2(50.0, 50.0), vec2(62.0, 26.0));
        for (i, events) in std::iter::once(&Vec::new()).chain(events).chain([&Vec::new(), &Vec::new()]).enumerate() {
            let input = RawInput { time: Some(i as f64 * 0.1), events: events.clone(), focused: true, ..RawInput::default() };
            let _ = ctx.run(input, |ctx| {
                eframe::egui::CentralPanel::default().show(ctx, |ui| number(ui, 0, at, &mut value, [0.0, 100.0], "%"));
            });
        }
        value
    }

    fn click(at: Pos2) -> Vec<Vec<Event>> {
        let button = |pressed| vec![Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }];
        vec![vec![Event::PointerMoved(at)], button(true), button(false), Vec::new()]
    }

    #[test]
    fn an_edge_goes_where_it_is_drawn_and_stays_there() {
        // How high it is after the mouse has gone from one place to the next with the button down, and then somewhere else without it.
        let drawn = |from: f32, ways: &[f32], clicks: usize| {
            let (ctx, mut high) = (Context::default(), from);
            let button = |y, pressed| Event::PointerButton { pos: pos2(100.0, y), button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
            let edge = 600.0 - from + 2.0;
            let mut all = vec![vec![], vec![Event::PointerMoved(pos2(100.0, edge))]];
            all.extend((0..clicks).flat_map(|_| [vec![button(edge, true)], vec![button(edge, false)]]));
            if !ways.is_empty() {
                all.push(vec![button(edge, true)]);
                all.extend(ways.iter().map(|way| vec![Event::PointerMoved(pos2(100.0, edge - way))]));
                all.push(vec![button(edge - ways[ways.len() - 1], false)]);
            }
            all.extend([vec![Event::PointerMoved(pos2(100.0, 40.0))], vec![]]);
            for (i, events) in all.into_iter().enumerate() {
                let input = RawInput { time: Some(i as f64 * 0.05), screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 600.0))), events, focused: true, ..RawInput::default() };
                let _ = ctx.run(input, |ctx| {
                    eframe::egui::CentralPanel::default().show(ctx, |ui| edge_of(ui, &mut high));
                });
            }
            high
        };
        fn edge_of(ui: &Ui, high: &mut f32) {
            edge(ui, Rect::from_min_max(pos2(0.0, 600.0 - *high), pos2(300.0, 600.0)), high, [80.0, 260.0]);
        }
        assert_eq!(drawn(80.0, &[20.0, 45.0, 70.0], 0), 150.0);
        assert_eq!(drawn(150.0, &[30.0, -40.0], 0), 110.0);
        // No higher and no lower than there is room for, and back again without a rest of what was too much.
        assert_eq!(drawn(150.0, &[400.0], 0), 260.0);
        assert_eq!(drawn(150.0, &[-300.0], 0), 80.0);
        assert_eq!(drawn(150.0, &[400.0, 20.0], 0), 170.0);
        // One click does nothing, and two make it low.
        assert_eq!(drawn(150.0, &[], 1), 150.0);
        assert_eq!(drawn(150.0, &[], 2), 80.0);
    }

    #[test]
    fn a_number_takes_nothing_but_numbers() {
        let write = |text: &str| {
            let enter = |pressed| Event::Key { key: Key::Enter, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
            let mut all = click(pos2(80.0, 60.0));
            all.extend([vec![Event::Text(text.into())], vec![enter(true), enter(false)]]);
            after(&all)
        };
        assert_eq!(["45", "0", "7x", "abc", "", "-5", "999", "1e9"].map(write), [45.0, 0.0, 7.0, 30.0, 30.0, 5.0, 100.0, 19.0]);
        // A click beside it is as good as Enter.
        let mut all = click(pos2(80.0, 60.0));
        all.push(vec![Event::Text("12".into())]);
        all.extend(click(pos2(300.0, 300.0)));
        assert_eq!(after(&all), 12.0);
    }

    #[test]
    fn the_wheel_turns_a_number_when_it_is_over_it() {
        let roll = |at: Pos2, unit, delta: &[f32]| {
            let mut all = vec![vec![Event::PointerMoved(at)], Vec::new()];
            all.extend(delta.iter().map(|y| vec![Event::MouseWheel { unit, delta: vec2(0.0, *y), modifiers: Modifiers::NONE }]));
            after(&all)
        };
        let (over, beside) = (pos2(80.0, 60.0), pos2(300.0, 300.0));
        assert_eq!(roll(over, MouseWheelUnit::Line, &[1.0, 1.0, -1.0, 1.0]), 32.0);
        assert_eq!(roll(over, MouseWheelUnit::Line, &[-20.0, -20.0]), 0.0);
        assert_eq!(roll(over, MouseWheelUnit::Line, &[90.0]), 100.0);
        assert_eq!(roll(beside, MouseWheelUnit::Line, &[1.0, 1.0]), 30.0);
        // A touch pad.
        assert_eq!(roll(over, MouseWheelUnit::Point, &[15.0; 8]), 33.0);
    }

    /// Everything that is drawn there, in its order.
    fn drawn(ctx: &Context, add: impl Fn(&mut Ui)) -> Vec<Shape> {
        let draw = || ctx.run(RawInput::default(), |ctx| drop(eframe::egui::CentralPanel::default().show(ctx, |ui| add(ui))));
        // The first time the fonts are not there yet.
        draw();
        draw().shapes.into_iter().map(|s| s.shape).collect()
    }

    #[test]
    fn words_stand_in_the_middle_of_the_key_they_are_on() {
        let add = |ui: &mut Ui| {
            for text in ["Save", "\u{2039}", "\u{203a}"] {
                button(ui, text, 60.0, 32.0);
            }
            field(ui, "Neutral", 200.0, 32.0, true);
            pieces(ui, &["Half", "Medium"], 1, 200.0, 34.0, |_| "");
            super::super::ways::show(ui, wavelodia::engine::Mode::Enhanced, vec2(318.0, 34.0), |_| "");
            let _glass = theme::on_glass();
            key(ui, pos2(500.0, 500.0), ("S", 0), "S", None, false);
            key(ui, pos2(600.0, 500.0), ("M", 0), "M", None, true);
        };
        for (ctx, (theme, side)) in crate::looks().iter().flat_map(|ctx| theme::looks().map(move |t| (ctx, t))) {
            theme::set(theme);
            theme::set_side(side);
            let (shapes, mut seen) = (drawn(ctx, add), 0);
            for (i, shape) in shapes.iter().enumerate() {
                let Shape::Text(words) = shape else { continue };
                // Its first letter, which goes neither below the line nor above the capitals.
                let first = &words.galley.rows[0].glyphs[0];
                let middle = words.pos + first.pos.to_vec2() + first.uv_rect.offset + first.uv_rect.size * 0.5;
                // What was drawn there last is the top of the key.
                let top = shapes[..i].iter().rev().find_map(|s| match s {
                    Shape::Rect(r) if r.fill.a() > 128 && r.rect.contains(middle) => Some(r.rect),
                    _ => None,
                });
                let Some(top) = top.filter(|r| r.height() < 40.0) else { continue };
                let off = middle.y - top.center().y;
                assert!(off.abs() < 0.6, "{theme:?}, {side:?}: {:?} is {off:+.2} below the middle", words.galley.text());
                seen += 1;
            }
            // Only the A500 draws all its keys as plain rectangles.
            assert!(theme != Theme::A500 || seen >= 10, "only {seen} were looked at");
        }
        theme::set(Theme::Usual);
    }
}
