//! How the window looks: which theme it has, and the shapes that only the A500 needs. Those of Glenz are in `glenz`, those of
//! Giza in `sand`, those of Sandstone in `stone` and those of Nexus in `lamp`. The colours are in `colour`, and whatever can be
//! pressed or turned is still drawn in `widgets`, which asks here.
use super::{colour, glenz, lamp, sand, stone, widgets};
use eframe::egui::epaint::Shadow;
use eframe::egui::{self, Color32, Mesh, Painter, Pos2, Rect, Rounding, Shape, Stroke, Vec2, pos2, vec2};
use std::cell::Cell;
use std::f32::consts::TAU;
use std::hash::{Hash as _, Hasher as _};
use std::ops::RangeInclusive;
use std::sync::LazyLock;
use wavelodia::day::{self, DAY};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    /// The dark one that it had before there were others.
    Usual,
    /// The case of the machine: light plastic with keys, and dark glass for everything that measures.
    A500,
    /// See-through triangles, and cut corners in place of round ones.
    Glenz,
    /// Night, and grains of sand for all that measures.
    Sand,
    /// Stone in daylight, with everything cut into it or a little out of it. Whoever has chosen none gets this one.
    #[default]
    Stone,
    /// A dark room, lit by the place in the song.
    Lamp,
}

impl Theme {
    pub const ALL: [Self; 6] = [Self::Usual, Self::A500, Self::Glenz, Self::Sand, Self::Stone, Self::Lamp];

    /// Whether it has a dark side and a light one.
    pub fn two_sided(self) -> bool {
        self.place().is_some()
    }

    /// The place whose sun turns it round, and how far north and east that is.
    fn place(self) -> Option<(&'static str, [f64; 2])> {
        (self == Self::Sand).then_some(("Giza", [29.979, 31.134]))
    }
}

/// Which side is shown of a theme that has two.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Side {
    #[default]
    Dark,
    Light,
    /// As the computer is set.
    System,
    /// Light while the sun is up where the theme comes from.
    Sun,
}

impl Side {
    pub const ALL: [Self; 4] = [Self::Dark, Self::Light, Self::System, Self::Sun];
}


thread_local! {
    // All windows are drawn by one thread, and each test has a thread of its own.
    static NOW: Cell<Theme> = const { Cell::new(Theme::Stone) };
    static GLASS: Cell<bool> = const { Cell::new(false) };
    static SIDE: Cell<Side> = const { Cell::new(Side::Dark) };
    /// Whether the computer is set to light, if it tells, what time it is in Greenwich, as seconds since 1970, and whether the sun is up where the theme comes from.
    static AROUND: Cell<(Option<bool>, i64, bool)> = const { Cell::new((None, 0, false)) };
    static TURNED: Cell<f32> = const { Cell::new(0.0) };
    static SONG: Cell<Song> = const { Cell::new(Song { pick: 0, before: 0, began: None, place: 0.0 }) };
}

/// What a theme has to know about the song that plays.
#[derive(Clone, Copy)]
struct Song {
    /// A number that belongs to it, and that of the one before. What a theme draws for a song depends on it.
    pick: usize,
    before: usize,
    /// When it took the place of another one, in the time of `turned`. The first one takes no place.
    began: Option<f32>,
    place: f32,
}

/// How many figures there are in themes that have one for each song.
pub const FIGURES: usize = 6;

/// Another song plays from now on. It keeps its figure when it is heard again, unless the one before it has the same.
pub fn plays(name: &str, tune: usize) {
    let mut hash = std::hash::DefaultHasher::new();
    (name, tune).hash(&mut hash);
    let (pick, was) = ((hash.finish() >> 32) as usize, SONG.get());
    let pick = pick + usize::from(was.began.is_some() && pick % FIGURES == was.pick % FIGURES);
    SONG.set(Song { pick, before: if was.began.is_some() { was.pick } else { pick }, began: Some(if was.began.is_some() { turned() } else { turned() - 100.0 }), place: 0.0 });
}

/// The number of the song that plays, and that of the one before.
pub fn picks() -> [usize; 2] {
    [SONG.get().pick, SONG.get().before]
}

/// For how many seconds it has been heard since it took the place of another one.
pub fn since() -> f32 {
    SONG.get().began.map_or(100.0, |b| (turned() - b).rem_euclid(ROUND))
}

/// How far into the song it is, from 0 to 1.
pub fn follow(place: f32) {
    SONG.set(Song { place, ..SONG.get() });
}

pub fn place() -> f32 {
    SONG.get().place
}

/// From 0 to 1 without a jerk at either end.
pub fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// After hours the steps of the time would get coarse, so it begins again.
const ROUND: f32 = 10_000.0;

/// Lets what moves by itself go on for so many seconds. Nobody calls this in a pause, and then the window has nothing to draw.
pub fn turn(seconds: f32) {
    TURNED.set((TURNED.get() + seconds) % ROUND);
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

/// Whether the theme shows its light side.
pub fn day() -> bool {
    let (light, _, sun) = AROUND.get();
    now().two_sided() && match side() {
        Side::Dark => false,
        Side::Light => true,
        Side::System => light == Some(true),
        Side::Sun => sun,
    }
}

/// The days around this moment, for it can be another date there.
fn suns(utc: i64, place: [f64; 2]) -> [[i64; 2]; 3] {
    let today = utc.div_euclid(DAY);
    [today - 1, today, today + 1].map(|d| day::sun(d, place))
}

/// Where the sun turns it round, and when it rises and sets there these days, by the clock here.
pub fn sunny() -> Option<(&'static str, [i64; 2])> {
    let (name, place) = now().place()?;
    Some((name, day::sun(AROUND.get().1.div_euclid(DAY), place).map(|t| day::local(t).rem_euclid(DAY))))
}

/// Tells it how the computer is set and what time it is. Both can change while the player runs.
pub fn around(light: Option<bool>, utc: i64) {
    let sun = now().place().is_some_and(|(_, place)| suns(utc, place).iter().any(|[up, down]| (*up..*down).contains(&utc)));
    AROUND.set((light, utc, sun));
}

/// Seconds until the sun turns it round.
pub fn turns_in() -> Option<u64> {
    let (_, place) = now().place().filter(|_| side() == Side::Sun)?;
    let utc = AROUND.get().1;
    suns(utc, place).iter().flatten().filter(|t| **t > utc).min().map(|t| (t - utc) as u64)
}

pub fn side() -> Side {
    SIDE.get()
}

pub fn set_side(side: Side) {
    SIDE.set(side);
}

/// What everything looks like now. When this is another one, all that was drawn before has to be drawn anew.
pub fn look() -> (Theme, bool) {
    (now(), day())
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
    case() || now() == Theme::Stone || sand::day()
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
            // In Giza, plates are only a little lighter or darker than what is around them, in Sandstone they have shadows, and in
            // Nexus their edges are lit.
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
            // What cannot be used fades into this. By itself it is nearly white or black, and then it stands out.
            v.widgets.noninteractive.weak_bg_fill = colour::panel();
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
        // Otherwise some computers would tell us what we told them.
        t if t.two_sided() && side() == Side::System => egui::SystemTheme::SystemDefault,
        Theme::Sand if day() => egui::SystemTheme::Light,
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

/// One of the keys below the list: softer at its corners, and its top is a little hollow for the finger. `half` is half as wide as it is.
pub fn soft_key(p: &Painter, c: Pos2, half: f32, grey: bool, more: f32) {
    let at = |down: f32, half: f32| (Rect::from_center_size(c + vec2(0.0, down), Vec2::splat(2.0 * half)), half * 0.44);
    let ink = |[l, c, h]: [f32; 3]| colour::oklch((l + more).min(0.985), c, h);
    let [side, edge_top, edge_low, rim, top, low] = if grey {
        [[0.45, 0.02, 75.0], [0.58, 0.02, 75.0], [0.42, 0.02, 75.0], [0.74, 0.018, 78.0], [0.62, 0.018, 75.0], [0.69, 0.018, 75.0]]
    } else {
        [[0.68, 0.035, 82.0], [0.8, 0.032, 84.0], [0.64, 0.037, 80.0], [0.975, 0.012, 92.0], [0.945, 0.02, 90.0], [0.895, 0.02, 90.0]]
    }.map(ink);
    let (r, round) = at(0.6, half);
    p.add(Shadow { offset: vec2(0.0, 2.2), blur: 4.0, spread: 0.0, color: colour::oklch(0.4, 0.035, 75.0).gamma_multiply(0.5) }.as_shape(r, round));
    p.rect_filled(r, round, side);
    let (r, round) = at(0.0, half);
    stone::graded(p, r, round, [edge_top, edge_low]);
    let (r, round) = at(-1.5, half - 1.9);
    p.rect_filled(r, round, rim);
    let (r, round) = at(-1.1, half - 2.6);
    stone::graded(p, r, round, [top, low]);
}

/// A flat lamp behind plastic. It shines when it is on.
pub fn led(p: &Painter, r: Rect, ink: Color32, on: bool) {
    lamp_behind(p, r, if on { ink } else { colour::oklch(0.42, 0.06, 27.0) }, on);
}

/// The two that the machine has beside its slits. As there, the one for the power is not dark but dimmer while the filter is off.
pub fn power_and_disk(p: &Painter, [power, disk]: [Rect; 2], filter: bool, reads: bool) {
    lamp_behind(p, power, if filter { colour::oklch(0.66, 0.24, 27.0) } else { colour::oklch(0.47, 0.165, 27.0) }, filter);
    lamp_behind(p, disk, if reads { green() } else { colour::oklch(0.4, 0.06, 145.0) }, reads);
}

fn lamp_behind(p: &Painter, r: Rect, ink: Color32, on: bool) {
    p.rect_filled(r.expand(1.0), 2.0, colour::oklch(0.35, 0.02, 70.0));
    if on {
        for (more, much) in [(2.0, 0.2), (4.0, 0.11), (7.0, 0.06)] {
            p.rect_filled(r.expand(more), 2.0 + more, ink.gamma_multiply(much));
        }
    }
    p.rect_filled(r, 1.0, ink);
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

/// The colours of the copper, as it goes round: its three lines, of which the one in the middle is brightest.
static COPPER: LazyLock<[[Color32; 3]; 64]> = LazyLock::new(|| std::array::from_fn(|i| {
    let turn = i as f32 / 64.0 * TAU;
    let (bright, hue) = (0.5 + 0.5 * turn.cos(), 300.0 + 65.0 * (1.0 + (turn + 1.0).sin()));
    [[0.2, 0.4, 0.13], [0.3, 0.52, 0.15], [0.18, 0.36, 0.12]].map(|[l, more, c]| colour::oklch(l + more * bright, c, hue))
}));

/// Thin lines along the edges of the glass whose colours run, the upper one to the right and the lower one to the left, as the copper of
/// the Amiga could do between two lines of the screen. `lower` is whether there is room for that one.
pub fn copper(p: &Painter, r: Rect, lower: bool) {
    const STEP: f32 = 6.0;
    let pixels = p.ctx().pixels_per_point();
    let thick = pixels.round().max(1.0) / pixels;
    let long = r.width() - 14.0;
    let n = (long / STEP) as u32;
    let mut m = Mesh::default();
    for (top, way) in [(r.top() + 2.4, 1.0), (r.bottom() - 3.1 - 3.0 * thick, -1.0)].into_iter().take(1 + usize::from(lower)) {
        let top = (top * pixels).round() / pixels;
        let first = m.vertices.len() as u32;
        for i in 0..=n {
            let along = long * i as f32 / n.max(1) as f32;
            let end = (along / 60.0).min((long - along) / 60.0).clamp(0.0, 1.0);
            let inks = COPPER[((along * way / 330.0 - turned() * 0.16).rem_euclid(1.0) * 64.0) as usize % 64];
            for (k, ink) in inks.into_iter().enumerate() {
                for y in [k, k + 1] {
                    m.colored_vertex(pos2(r.left() + 7.0 + along, top + y as f32 * thick), ink.gamma_multiply(end));
                }
            }
            if i > 0 {
                for k in [0, 2, 4] {
                    let at = first + 6 * i + k;
                    m.add_triangle(at, at + 1, at - 6);
                    m.add_triangle(at + 1, at - 6, at - 5);
                }
            }
        }
    }
    p.add(m);
}

/// The colours of the spectrum by height, as if the copper changed them from line to line.
static HEIGHTS: LazyLock<[Color32; 65]> = LazyLock::new(|| std::array::from_fn(|i| {
    let t = i as f32 / 64.0;
    colour::oklch(0.52 + 0.33 * t, 0.19 - 0.04 * t, 330.0 + 118.0 * t)
}));

/// The colour of what is so high in a picture, from 0 to 1.
fn at_height(t: f32) -> Color32 {
    // It is there a little before the top, which hardly anything reaches.
    HEIGHTS[(t * 1.07 * 64.0).clamp(0.0, 64.0) as usize]
}

/// One of the bars of the spectrum in `plot`. It grows by whole lines of the old screen.
pub fn copper_bar(m: &mut Mesh, r: Rect, plot: Rect) {
    const PARTS: usize = 6;
    let part = |y: f32| (plot.bottom() - y) / plot.height();
    let top = plot.bottom() - stepped(r.height());
    let mut low = plot.bottom();
    for i in 1..=PARTS {
        let high = (plot.bottom() - plot.height() * i as f32 / PARTS as f32).max(top);
        widgets::graded(m, Rect::from_x_y_ranges(r.x_range(), high..=low), at_height(part(high)), at_height(part(low)));
        if high <= top {
            break;
        }
        low = high;
    }
}

/// What it was a moment ago stands above it as a short line.
pub fn copper_cap(m: &mut Mesh, xs: RangeInclusive<f32>, high: f32, plot: Rect) {
    let y = plot.bottom() - stepped(high);
    m.add_colored_rect(Rect::from_x_y_ranges(xs, y..=y + 1.5), at_height(high / plot.height()));
}

fn stepped(high: f32) -> f32 {
    (high / 3.0).round() * 3.0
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

/// What can be chosen. Linux does not tell how it is set, and there the player cannot follow it.
fn offered() -> impl Iterator<Item = (Side, &'static str)> {
    Side::ALL.into_iter().zip(super::text::DARK_OR_LIGHT).filter(|(s, _)| *s != Side::System || side() == *s || AROUND.get().0.is_some())
}

/// The choice of the side, in the same way.
pub fn choose_side(ui: &mut egui::Ui, height: f32) -> Option<Side> {
    let (sides, names): (Vec<Side>, Vec<&str>) = offered().unzip();
    let chosen = sides.iter().position(|s| *s == side()).unwrap_or(0);
    let wide = ui.available_width();
    widgets::pieces(ui, &names, chosen, wide, height, |_| "").filter(|i| *i != chosen).map(|i| sides[i])
}

/// All looks that there are.
#[cfg(test)]
pub fn looks() -> impl Iterator<Item = (Theme, Side)> {
    Theme::ALL.into_iter().flat_map(|t| [Side::Dark, Side::Light].into_iter().take(if t.two_sided() { 2 } else { 1 }).map(move |s| (t, s)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_song_has_a_figure_of_its_own_and_never_that_of_the_one_before() {
        plays("first.mod", 0);
        // Nothing changes when the program begins.
        assert!(since() > 50.0 && picks()[0] == picks()[1]);
        let first = picks()[0];
        for i in 0..200 {
            turn(2.0);
            let was = picks()[0];
            plays(&format!("{i}.mod"), 0);
            let [now, before] = picks();
            assert!(before == was && now % FIGURES != was % FIGURES && since() == 0.0, "{i}");
            turn(1.5);
            assert!((since() - 1.5).abs() < 1e-3);
        }
        plays("first.mod", 0);
        assert!([first, first + 1].contains(&picks()[0]));
    }

    #[test]
    fn a_theme_shows_the_side_that_was_chosen() {
        // In Giza the sun rises at 4:51 and sets at 15:06 in the beginning of January, and at 2:54 and 16:59 at midsummer, by the clock in Greenwich.
        let at = |m: i64, d: i64, h: i64, min: i64| day::of(2027, m, d) * DAY + h * 3600 + min * 60;
        for theme in Theme::ALL {
            set(theme);
            for (side, light, utc, day) in [
                (Side::Dark, true, at(6, 21, 12, 0), false), (Side::Light, false, at(6, 21, 0, 0), true), (Side::System, true, at(1, 2, 0, 0), true), (Side::System, false, at(1, 2, 12, 0), false),
                (Side::Sun, true, at(1, 2, 4, 50), false), (Side::Sun, false, at(1, 2, 4, 53), true), (Side::Sun, false, at(1, 2, 15, 5), true), (Side::Sun, true, at(1, 2, 15, 8), false),
                (Side::Sun, true, at(6, 21, 2, 53), false), (Side::Sun, false, at(6, 21, 2, 56), true), (Side::Sun, false, at(6, 21, 16, 58), true), (Side::Sun, true, at(6, 21, 17, 1), false),
            ] {
                set_side(side);
                around(Some(light), utc);
                assert_eq!(self::day(), day && theme.two_sided(), "{theme:?}, {side:?} at {utc}");
                // When the sun turns it round, it is the other side a moment later, and it was not a moment before.
                let Some(left) = turns_in() else { assert!(side != Side::Sun || !theme.two_sided()); continue };
                let was = look();
                around(Some(light), utc + left as i64 - 1);
                assert_eq!(look(), was);
                around(Some(light), utc + left as i64);
                assert!(look() != was && left > 0);
            }
        }
        // It is not offered where nothing tells how the computer is set.
        set_side(Side::Dark);
        for (told, count) in [(None, 3), (Some(false), 4), (Some(true), 4)] {
            around(told, 0);
            assert_eq!(offered().count(), count);
        }
        // What follows the computer must not tell it what to be.
        set(Theme::Sand);
        set_side(Side::System);
        assert!(matches!(frame(), egui::ViewportCommand::SetTheme(egui::SystemTheme::SystemDefault)));
    }

    #[test]
    fn what_cannot_be_used_fades_into_the_ground() {
        let ctx = egui::Context::default();
        for (theme, side) in looks() {
            set(theme);
            set_side(side);
            dress(&ctx);
            let _case = on_case();
            let ([from, to], name) = ([ctx.style().visuals.fade_out_to_color(), colour::panel()].map(|c| c.to_array()), theme as usize);
            assert!(from.iter().zip(to).all(|(a, b)| a.abs_diff(b) < 20), "{name}: {from:?} and {to:?}");
        }
    }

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
        for (theme, side) in looks() {
            set(theme);
            set_side(side);
            let grounds = || [colour::background(), colour::panel(), colour::card(), colour::list(), colour::shade(0.265, 0.024)];
            for glass in [false, true] {
                let _on = if glass { on_glass() } else { on_case() };
                for (i, ground) in grounds().into_iter().enumerate() {
                    if glass && i != 2 {
                        continue;
                    }
                    for (name, ink, least) in [("text", colour::text(), 7.0), ("quiet", colour::quiet(), 4.0), ("accent", colour::accent(), 3.4)] {
                        let seen = contrast(ink, ground);
                        assert!(seen >= least, "{theme:?}, {side:?}, glass {glass}: {name} on ground {i} has only {seen:.2}");
                    }
                }
            }
        }
        set(Theme::Usual);
    }
}
