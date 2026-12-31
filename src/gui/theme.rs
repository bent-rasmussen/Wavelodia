//! How the window looks: which theme it has, and the shapes that only the A500 needs. Those of Glenz are in `glenz`, those of
//! Drifting sand in `sand`, those of Sandstone in `stone` and those of Lamplight in `lamp`. The colours are in `colour`, and whatever can be
//! pressed or turned is still drawn in `widgets`, which asks here.
use super::{colour, glenz, lamp, sand, stone, widgets};
use eframe::egui::{self, Color32, Mesh, Painter, Rect, Rounding, Shape, Stroke, Vec2, pos2, vec2};
use std::cell::Cell;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    #[default]
    Usual,
    /// The case of the machine: light plastic with keys, and dark glass for everything that measures.
    A500,
    /// See-through triangles, and cut corners in place of round ones.
    Glenz,
    /// Night, and grains of sand for all that measures.
    Sand,
    /// Stone in daylight, with everything cut into it or a little out of it.
    Stone,
    /// A dark room, lit by the place in the song.
    Lamp,
}

impl Theme {
    pub const ALL: [Self; 6] = [Self::Usual, Self::A500, Self::Glenz, Self::Sand, Self::Stone, Self::Lamp];
}

thread_local! {
    // All windows are drawn by one thread, and each test has a thread of its own.
    static NOW: Cell<Theme> = const { Cell::new(Theme::Usual) };
    static GLASS: Cell<bool> = const { Cell::new(false) };
    static TURNED: Cell<f32> = const { Cell::new(0.0) };
}

/// Lets what moves by itself go on for so many seconds. Nobody calls this in a pause, and then the window has nothing to draw.
pub fn turn(seconds: f32) {
    // After hours the steps would get coarse.
    TURNED.set((TURNED.get() + seconds) % 10_000.0);
}

/// For how long all that has moved.
pub fn turned() -> f32 {
    TURNED.get()
}

/// What lies on the band at the top of a window.
pub fn over_band(p: &Painter, r: Rect) {
    match now() {
        Theme::Glenz => glenz::shards(p, r, 123.0, 0.0, 0.13, 0.0),
        Theme::Sand => sand::drift(p, r),
        Theme::Stone => stone::band(p, r),
        Theme::Lamp => lamp::light(p, r),
        _ => {}
    }
}

/// Whether that band ends so clearly that nothing may stand across its lower edge.
pub fn banded() -> bool {
    matches!(now(), Theme::Glenz | Theme::Sand | Theme::Stone)
}

/// What a whole part of a window lies on, over its plain colour: the stone itself, or the light of the lamp.
pub fn ground(p: &Painter, r: Rect) {
    if stone::on() {
        stone::ground(p, r);
    } else if lamp::on() {
        lamp::light(p, r);
    }
}

/// Covers what lies there with the ground again.
pub fn cover(p: &Painter, r: Rect, ink: Color32) {
    if stone::on() {
        stone::ground(p, r);
    } else {
        p.rect_filled(r, 0.0, ink);
    }
}

/// The colour of the letters in the display.
pub fn letters() -> Color32 {
    if stone::on() { stone::letters() } else if lamp::on() { lamp::letters() } else { colour::accent() }
}

pub fn now() -> Theme {
    NOW.get()
}

pub fn set(theme: Theme) {
    NOW.set(theme);
}

/// Whether what is drawn now lies on the light case of the A500, and not on its dark glass.
pub fn case() -> bool {
    now() == Theme::A500 && !GLASS.get()
}

/// Whether what is drawn now lies on something light, so that it has to be dark.
pub fn light() -> bool {
    case() || now() == Theme::Stone
}

/// Until this goes, everything is drawn on that ground.
pub struct On(bool);

impl Drop for On {
    fn drop(&mut self) {
        GLASS.set(self.0);
    }
}

/// What follows lies on the glass, as pictures of the sound do. Only the A500 makes a difference.
#[must_use]
pub fn on_glass() -> On {
    On(GLASS.replace(true))
}

/// What follows lies on the case again, such as a menu that opens over the glass.
#[must_use]
pub fn on_case() -> On {
    On(GLASS.replace(false))
}

/// Plates with the corners that the theme has: round ones, and cut ones in Glenz.
pub trait Plates {
    fn filled(&self, r: Rect, round: f32, ink: Color32);
    fn edged(&self, r: Rect, round: f32, line: Stroke);
}

/// How much is cut off where another theme rounds so much.
const CUT: f32 = 1.2;

impl Plates for Painter {
    fn filled(&self, r: Rect, round: f32, ink: Color32) {
        if glenz::on() {
            self.add(Shape::convex_polygon(glenz::corners(r, round * CUT), ink, Stroke::NONE));
        } else {
            self.rect_filled(r, round, ink);
        }
    }

    fn edged(&self, r: Rect, round: f32, line: Stroke) {
        if glenz::on() {
            self.add(Shape::closed_line(glenz::corners(r, round * CUT), line));
        } else if !(sand::on() || stone::on() || lamp::on()) || line.color != colour::line() {
            // In Drifting sand, plates are only a little lighter or darker than what is around them, in Sandstone they have shadows, and in
            // Lamplight their edges are lit.
            self.rect_stroke(r, round, line);
        }
    }
}

/// The same for frames of egui, which cannot cut a corner. There they are nearly square.
pub fn round(usual: f32) -> f32 {
    if glenz::on() { 2.0 } else { usual }
}

/// What egui draws by itself: menus, hints, fields to write in and scroll bars.
pub fn dress(ctx: &egui::Context) {
    let _case = on_case();
    let light = light();
    ctx.style_mut(|s| {
        let margin = s.visuals.clip_rect_margin;
        s.visuals = if light { egui::Visuals::light() } else { egui::Visuals::dark() };
        let v = &mut s.visuals;
        v.clip_rect_margin = margin;
        v.panel_fill = colour::background();
        v.window_fill = colour::panel();
        v.override_text_color = Some(colour::text());
        v.extreme_bg_color = colour::field();
        v.selection.bg_fill = colour::lit(0.33, 0.035);
        v.selection.stroke = Stroke::new(1.0_f32, colour::accent());
        if now() != Theme::Usual {
            v.window_stroke = Stroke::new(1.0_f32, colour::line());
            v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, colour::line());
            for (w, fill) in [(&mut v.widgets.inactive, 0.3), (&mut v.widgets.hovered, 0.34), (&mut v.widgets.active, 0.38), (&mut v.widgets.open, 0.34)] {
                (w.weak_bg_fill, w.bg_fill) = (colour::shade(fill, 0.02), colour::shade(fill + 0.1, 0.02));
            }
        }
        if glenz::on() {
            (v.window_rounding, v.menu_rounding) = (Rounding::same(2.0), Rounding::same(2.0));
            for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
                w.rounding = Rounding::same(1.0);
            }
        }
    });
}

/// Whether what the system draws around a window is light or dark.
pub fn frame() -> egui::ViewportCommand {
    egui::ViewportCommand::SetTheme(match now() {
        Theme::Usual => egui::SystemTheme::SystemDefault,
        Theme::A500 | Theme::Stone => egui::SystemTheme::Light,
        Theme::Glenz | Theme::Sand | Theme::Lamp => egui::SystemTheme::Dark,
    })
}

/// The colours for the title bar, which belongs to the system: itself and its letters. Nothing where it is to stay as it is.
#[cfg(windows)]
pub fn title_bar() -> Option<[Color32; 2]> {
    let _case = on_case();
    (now() != Theme::Usual).then(|| [colour::band()[0], colour::text()])
}

/// How far the middle of a key's top is above the middle of all of it.
pub const RISE: f32 = 1.0;

/// Where a key in a row has to be so that its top has its middle where `r` has it. Then what stands on it is on one line with what
/// stands beside it, and in the middle of the key as well.
pub fn in_line(r: Rect) -> Rect {
    if case() { r.translate(vec2(0.0, RISE)) } else { r }
}

/// A key of the A500 as one sees it from the front: its top, and its side below that.
pub fn key(p: &Painter, r: Rect, top: Color32, side: Color32) {
    p.rect_filled(r.translate(vec2(0.0, 1.0)), 4.0, colour::oklch(0.5, 0.035, 75.0).gamma_multiply(0.5));
    p.rect_filled(r, 4.0, side);
    p.rect_filled(Rect::from_min_max(r.min + vec2(2.0, 1.0), r.max - vec2(2.0, 3.0)), 3.0, top);
}

/// Such a key in the colour that most of them have. `light` is as for the plates of the usual theme, where 0.255 is one at rest.
pub fn plain_key(p: &Painter, r: Rect, light: f32) {
    key(p, r, colour::oklch((0.93 + (light - 0.255) * 0.6).clamp(0.85, 0.965), 0.02, 90.0), colour::oklch(0.7, 0.035, 82.0));
}

/// The darker ones, as those around the letters.
pub fn grey_key(p: &Painter, r: Rect, more: f32) {
    key(p, r, colour::oklch(0.66 + more, 0.018, 75.0), colour::oklch(0.48, 0.02, 75.0));
}

/// A flat lamp behind plastic. It shines when it is on.
pub fn led(p: &Painter, r: Rect, ink: Color32, on: bool) {
    p.rect_filled(r.expand(1.0), 2.0, colour::oklch(0.35, 0.02, 70.0));
    if on {
        for (more, much) in [(2.0, 0.2), (4.0, 0.11), (7.0, 0.06)] {
            p.rect_filled(r.expand(more), 2.0 + more, ink.gamma_multiply(much));
        }
    }
    p.rect_filled(r, 1.0, if on { ink } else { colour::oklch(0.42, 0.06, 27.0) });
    if on {
        p.rect_filled(r.with_max_y(r.top() + r.height() * 0.35).shrink2(vec2(1.0, 0.0)), 0.8, Color32::from_white_alpha(90));
    }
}

pub fn red() -> Color32 {
    colour::oklch(0.62, 0.235, 27.0)
}

pub fn green() -> Color32 {
    colour::oklch(0.78, 0.22, 145.0)
}

/// A dark slot with something in it that slides from one end, at 0, to the other.
pub fn slider(p: &Painter, r: Rect, t: f32) {
    p.rect_filled(r, 2.0, colour::oklch(0.4, 0.025, 72.0));
    let wide = r.width() * 0.5;
    if t > 0.5 {
        let lamp = Rect::from_center_size(pos2(r.left() + wide * 0.5, r.center().y), vec2(wide * 0.45, r.height() * 0.36));
        p.rect_filled(lamp, 1.0, red());
    }
    let knob = Rect::from_min_size(r.min + vec2(1.0 + t * (r.width() - wide - 2.0), 1.0), vec2(wide, r.height() - 2.0));
    p.rect_filled(knob, 1.5, colour::oklch(0.93, 0.02, 90.0));
    for i in -1..=1 {
        p.vline(knob.center().x + i as f32 * wide * 0.17, knob.shrink(knob.height() * 0.2).y_range(), Stroke::new(1.0_f32, colour::oklch(0.7, 0.035, 82.0)));
    }
}

/// Where the glass is between the edges of such a frame, so that no line goes over them. `usual` is for the other themes.
pub fn inside(r: Rect, usual: f32) -> Rect {
    r.shrink2(vec2(if now() == Theme::A500 { 2.0 } else { usual }, 0.0))
}

/// Glass in a frame that takes the light at its lower edge.
pub fn pane(p: &Painter, r: Rect) {
    p.rect_filled(r, 6.0, colour::oklch(0.66, 0.035, 80.0));
    p.rect_filled(Rect::from_min_max(r.min + Vec2::splat(1.0), r.max), 6.0, colour::oklch(0.94, 0.02, 90.0));
    p.rect_filled(Rect::from_min_max(r.min + Vec2::splat(1.0), r.max - Vec2::splat(1.5)), 5.0, colour::oklch(0.13, 0.012, 250.0));
}

/// A plate that lies on the case, with a head of another shade as high as `head`.
pub fn plate(p: &Painter, r: Rect, head: f32) {
    p.rect_filled(r.translate(vec2(0.0, 1.0)), 6.0, colour::oklch(0.6, 0.035, 80.0));
    p.rect_filled(r, 6.0, colour::panel());
    p.rect_stroke(r.shrink(0.5), 6.0, Stroke::new(1.0_f32, colour::line()));
    let y = r.top() + head;
    p.rect_filled(r.with_max_y(y).shrink(1.0), Rounding { nw: 5.0, ne: 5.0, sw: 0.0, se: 0.0 }, colour::oklch(0.8, 0.03, 85.0));
    groove(p, [pos2(r.left() + 1.0, y - 0.5), pos2(r.right() - 1.0, y - 0.5)]);
}

/// Something set into the case.
pub fn sunk(p: &Painter, r: Rect, ground: Color32) {
    p.rect_filled(r, 6.0, colour::oklch(0.72, 0.035, 82.0));
    p.rect_filled(Rect::from_min_max(r.min + vec2(1.0, 1.5), r.max - vec2(0.5, 0.5)), 5.5, ground);
}

/// A line in the case, dark with a light one beside it.
pub fn groove(p: &Painter, [a, b]: [egui::Pos2; 2]) {
    let off = if a.x == b.x { vec2(1.0, 0.0) } else { vec2(0.0, 1.0) };
    p.line_segment([a, b], Stroke::new(1.0_f32, colour::oklch(0.7, 0.035, 82.0)));
    p.line_segment([a + off, b + off], Stroke::new(1.0_f32, colour::oklch(0.95, 0.02, 90.0)));
}

/// The slits that let the warm air out.
pub fn vents(p: &Painter, r: Rect) {
    const APART: f32 = 9.0;
    let n = (r.width() / APART).floor() as usize;
    for i in 0..n {
        let slit = Rect::from_min_size(pos2(r.left() + i as f32 * APART, r.top()), vec2(3.5, r.height()));
        p.rect_filled(slit.translate(vec2(1.0, 0.0)), 1.75, colour::oklch(0.95, 0.02, 90.0));
        p.rect_filled(slit, 1.75, colour::oklch(0.42, 0.03, 75.0));
    }
}

/// The dark between the lines of an old screen, over what is lit in it. All of it is on whole pixels, or it would be uneven.
pub fn lines(p: &Painter, r: Rect) {
    let pixels = p.ctx().pixels_per_point();
    let whole = |v: f32| (v * pixels).round().max(1.0);
    let (step, thick) = (whole(3.0), whole(1.0) / pixels);
    let (from, to) = ((r.top() * pixels).ceil(), r.bottom() * pixels);
    let mut m = Mesh::default();
    let mut y = from;
    while y < to {
        m.add_colored_rect(Rect::from_min_size(pos2(r.left(), y / pixels), vec2(r.width(), thick)), Color32::from_black_alpha(50));
        y += step;
    }
    p.add(m);
}

/// How far something is, in little lamps: green, and red for the last ones.
pub fn lamps(p: &Painter, r: Rect, part: f32) {
    p.rect_filled(r.expand2(vec2(1.0, 0.5)), 1.0, colour::oklch(0.3, 0.02, 72.0));
    let mut m = Mesh::default();
    let mut x = 0.0;
    while x + 3.0 <= r.width() {
        let ink = if x > r.width() * 0.85 { red() } else { green() };
        let ink = if x < r.width() * part { ink } else { ink.gamma_multiply(0.14) };
        m.add_colored_rect(Rect::from_min_max(pos2(r.left() + x, r.top() + 1.0), pos2(r.left() + x + 3.0, r.bottom() - 1.0)), ink);
        x += 4.0;
    }
    p.add(m);
}

/// What one moves along a line.
pub fn grip(p: &Painter, c: egui::Pos2, size: Vec2) {
    let r = Rect::from_center_size(c, size);
    plain_key(p, r, 0.27);
    p.vline(c.x, r.top() + 4.0..=r.bottom() - 6.0, Stroke::new(1.0_f32, colour::oklch(0.6, 0.035, 82.0)));
}

/// The choice of these, with what each of them looks like. Returns the one that was clicked, if it is another than now.
pub fn choose(ui: &mut egui::Ui, height: f32) -> Option<Theme> {
    let chosen = Theme::ALL.iter().position(|t| *t == now()).unwrap_or(0);
    let wide = ui.available_width();
    widgets::pieces(ui, &super::text::THEMES, chosen, wide, height, |_| "").filter(|i| *i != chosen).map(|i| Theme::ALL[i])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ground_comes_back() {
        set(Theme::A500);
        assert!(case());
        {
            let _glass = on_glass();
            assert!(!case());
            {
                let _case = on_case();
                assert!(case());
            }
            assert!(!case());
        }
        assert!(case());
        set(Theme::Usual);
        assert!(!case());
    }

    /// Relative luminance, and from it how well one stands out from the other.
    fn contrast(a: Color32, b: Color32) -> f32 {
        let light = |c: Color32| {
            let [r, g, b] = [c.r(), c.g(), c.b()].map(|v| f32::from(v) / 255.0).map(|v| if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) });
            0.2126 * r + 0.7152 * g + 0.0722 * b
        };
        let (a, b) = (light(a).max(light(b)), light(a).min(light(b)));
        (a + 0.05) / (b + 0.05)
    }

    #[test]
    fn everything_can_be_read_in_every_theme() {
        for theme in Theme::ALL {
            set(theme);
            let grounds = || [colour::background(), colour::panel(), colour::card(), colour::list(), colour::shade(0.265, 0.024)];
            for glass in [false, true] {
                let _on = if glass { on_glass() } else { on_case() };
                for (i, ground) in grounds().into_iter().enumerate() {
                    if glass && i != 2 {
                        continue;
                    }
                    for (name, ink, least) in [("text", colour::text(), 7.0), ("quiet", colour::quiet(), 4.0), ("accent", colour::accent(), 3.4)] {
                        let seen = contrast(ink, ground);
                        assert!(seen >= least, "{theme:?}, glass {glass}: {name} on ground {i} has only {seen:.2}");
                    }
                }
            }
        }
        set(Theme::Usual);
    }
}
