//! The shapes of the theme Nexus, which was called Lamplight at first: a dark room with one lamp in it, which is the place in the song. It lights the edges that are near
//! it, and the knobs throw their shadows away from it, so that the light wanders through the window while a song goes on. A little cold
//! light comes from above, or nothing could be seen far from the lamp.
use super::colour::{self, oklch};
use super::theme::{self, Theme};
use super::{stone, widgets};
use eframe::egui::epaint::Shadow;
use eframe::egui::layers::ShapeIdx;
use eframe::egui::{Color32, Context, LayerId, Mesh, Painter, Pos2, Rect, Shape, Stroke, Vec2, ViewportId, pos2, vec2};
use std::cell::{Cell, RefCell};
use std::f32::consts::{PI, TAU};
use std::sync::LazyLock;

/// Where the shadows of the knobs come in the picture: below all of them, though each is only known when its knob is drawn.
struct Shadows {
    layer: LayerId,
    at: ShapeIdx,
    within: Rect,
    all: Mesh,
}

thread_local! {
    static AT: Cell<Option<Pos2>> = const { Cell::new(None) };
    static SHARE: Cell<f32> = const { Cell::new(0.0) };
    static FLASH: Cell<f32> = const { Cell::new(0.0) };
    static USUAL: Cell<f32> = const { Cell::new(0.0) };
    static SHADOWS: RefCell<Option<Shadows>> = const { RefCell::new(None) };
}

pub fn on() -> bool {
    theme::now() == Theme::Lamp
}

/// Puts the lamp there, which is so far into the song.
fn put(ctx: &Context, at: Pos2, share: f32) {
    // What was drawn before this in the same picture had it at its old place.
    if AT.replace(Some(at)).is_none_or(|was| was.distance(at) > 0.5) {
        ctx.request_repaint();
    }
    SHARE.set(share);
}

/// Where it stands. The window about the song has no line for it: there it goes along below the lower edge.
fn at(ctx: &Context) -> Pos2 {
    let all = ctx.screen_rect();
    AT.get().filter(|_| ctx.viewport_id() == ViewportId::ROOT).unwrap_or(pos2(all.left() + all.width() * SHARE.get(), all.bottom() + 36.0))
}

/// It flares up a little when the sound gets louder at once, as it does on a beat. `loud` is from 0 to 1.
pub fn hear(loud: f32, seconds: f32) {
    let usual = USUAL.get();
    let hit = ((loud / usual.max(0.01) - 1.12) * 2.2).clamp(0.0, 1.0);
    USUAL.set(usual + (loud - usual) * (seconds * 2.0).min(1.0));
    FLASH.set((FLASH.get() * (-seconds * 6.0).exp()).max(hit));
}

/// How much of a beat there is now, from 0 to 1.
pub fn beat() -> f32 {
    FLASH.get()
}

fn strong() -> f32 {
    0.8 + 0.2 * FLASH.get()
}

/// How far the light goes, against a window of usual size.
fn wide(ctx: &Context) -> f32 {
    (ctx.screen_rect().height() / 830.0).clamp(0.42, 1.15)
}

/// The cold light from above.
pub fn cold() -> Color32 {
    oklch(0.66, 0.045, 275.0)
}

/// The letters of the display, and what plays in the list.
pub fn letters() -> Color32 {
    oklch(0.94, 0.028, 75.0)
}

/// What the lamp lights fully.
pub fn bright() -> Color32 {
    oklch(0.92, 0.04, 75.0)
}

type Ink = [f32; 4];

fn ink([l, c, h, much]: [f32; 4], adds: bool) -> Ink {
    let k = oklch(l, c, h);
    let much = much.clamp(0.0, 1.0);
    [f32::from(k.r()) * much, f32::from(k.g()) * much, f32::from(k.b()) * much, if adds { 0.0 } else { 255.0 * much }]
}

fn seen(k: Ink) -> Color32 {
    let [r, g, b, a] = k.map(|v| (v + 0.5) as u8);
    Color32::from_rgba_premultiplied(r, g, b, a)
}

/// Light that gets weaker with the way from its middle: how it is at some parts of its radius, of which the first is 0.
pub struct Light<const N: usize> {
    radius: f32,
    stops: [(f32, Ink); N],
}

impl<const N: usize> Light<N> {
    pub fn new(radius: f32, adds: bool, stops: [(f32, [f32; 4]); N]) -> Self {
        Self { radius, stops: stops.map(|(at, k)| (at, ink(k, adds))) }
    }

    fn after(&self, way: f32) -> Color32 {
        let t = way / self.radius;
        let Some(i) = self.stops.iter().position(|s| s.0 > t) else { return seen(self.stops[N - 1].1) };
        let ([(from, a), (to, b)], f) = ([self.stops[i.max(1) - 1], self.stops[i]], |from: f32, to: f32| (t - from) / (to - from));
        let f = f(from, to);
        seen(std::array::from_fn(|k| a[k] + (b[k] - a[k]) * f))
    }

    /// Lets it fall on a surface.
    fn on(&self, p: &Painter, r: Rect, c: Pos2, step: f32) {
        let r = r.intersect(Rect::from_center_size(c, Vec2::splat(2.0 * self.radius)));
        if !r.is_positive() {
            return;
        }
        let [nx, ny] = [r.width(), r.height()].map(|w| (w / step).ceil().max(1.0) as u32);
        let mut m = Mesh::default();
        for y in 0..=ny {
            for x in 0..=nx {
                let at = r.min + vec2(r.width() * x as f32 / nx as f32, r.height() * y as f32 / ny as f32);
                m.colored_vertex(at, self.after(at.distance(c)));
                if x > 0 && y > 0 {
                    let n = y * (nx + 1) + x;
                    m.add_triangle(n, n - 1, n - nx - 1);
                    m.add_triangle(n - 1, n - nx - 1, n - nx - 2);
                }
            }
        }
        p.add(m);
    }

    /// It by itself, with nothing around it.
    pub fn alone(&self, m: &mut Mesh, c: Pos2, parts: u32) {
        self.flat(m, c, parts, 1.0);
    }

    /// The same as something round that is seen from the side: it is `high` times as high as it is wide.
    fn flat(&self, m: &mut Mesh, c: Pos2, parts: u32, high: f32) {
        let first = m.vertices.len() as u32;
        m.colored_vertex(c, seen(self.stops[0].1));
        for (ring, (far, k)) in self.stops.iter().enumerate().skip(1) {
            let from = first + 1 + (ring as u32 - 1) * parts;
            for i in 0..parts {
                let (sin, cos) = (TAU * i as f32 / parts as f32).sin_cos();
                m.colored_vertex(c + vec2(cos, sin * high) * self.radius * *far, seen(*k));
                let next = (i + 1) % parts;
                if ring == 1 {
                    m.add_triangle(first, from + i, from + next);
                } else {
                    m.add_triangle(from + i, from + next, from + i - parts);
                    m.add_triangle(from + next, from + i - parts, from + next - parts);
                }
            }
        }
    }
}

/// What falls on the walls of the room.
pub fn light(p: &Painter, r: Rect) {
    let s = strong();
    let light = Light::new(520.0 * wide(p.ctx()), true, [(0.0, [0.5, 0.09, 56.0, 0.36 * s]), (0.14, [0.4, 0.08, 46.0, 0.2]), (0.42, [0.28, 0.05, 20.0, 0.1]), (1.0, [0.28, 0.05, 20.0, 0.0])]);
    light.on(p, r, at(p.ctx()), if r.height() < 150.0 { 12.0 } else { 24.0 });
}

/// The edge of a plate, which shines where the lamp is near.
pub fn edge(p: &Painter, r: Rect, round: f32, much: f32) {
    edge_until(p, r, round, much, f32::MAX);
}

/// The same, but from `end` downwards it fades out.
fn edge_until(p: &Painter, r: Rect, round: f32, much: f32, end: f32) {
    let step = if end < r.bottom() { 12.0 } else { 34.0 };
    let a = much * strong();
    let light = Light::new(640.0 * wide(p.ctx()), false, [(0.0, [0.93, 0.09, 66.0, a]), (0.14, [0.8, 0.13, 52.0, a * 0.8]), (0.4, [0.55, 0.1, 25.0, a * 0.36]), (0.75, [0.4, 0.07, 330.0, a * 0.16]), (1.0, [0.35, 0.05, 310.0, a * 0.07])]);
    let (c, corners) = (at(p.ctx()), stone::around(r.shrink(0.5), round).collect::<Vec<_>>());
    let mut m = Mesh::default();
    for (i, (from, out)) in corners.iter().enumerate() {
        let to = corners[(i + 1) % corners.len()].0;
        let n = (from.distance(to) / step).ceil().max(1.0);
        // Along a side, all points have the same way out.
        for k in 0..n as usize {
            let at = *from + (to - *from) * (k as f32 / n);
            m.colored_vertex(at + *out * 0.9, Color32::TRANSPARENT);
            m.colored_vertex(at, light.after(at.distance(c)).gamma_multiply(1.0 - ((at.y - end) / FADES).clamp(0.0, 1.0)));
            m.colored_vertex(at - *out * 0.9, Color32::TRANSPARENT);
        }
    }
    let n = m.vertices.len() as u32;
    for i in (0..n).step_by(3) {
        for k in i..i + 2 {
            m.add_triangle(k, k + 1, (k + 3) % n);
            m.add_triangle(k + 1, (k + 3) % n, (k + 4) % n);
        }
    }
    p.add(m);
}

/// A plate. `lit` is how much light falls on it, and `much` how much of it its edge takes.
fn plate(p: &Painter, r: Rect, ground: Color32, lit: f32, much: f32) {
    const ROUND: f32 = 4.0;
    p.rect_filled(r, ROUND, ground);
    if lit > 0.0 {
        let a = lit * strong();
        let light = Light::new(470.0 * wide(p.ctx()), false, [(0.0, [0.52, 0.075, 58.0, a]), (0.2, [0.4, 0.07, 46.0, a * 0.6]), (0.55, [0.28, 0.045, 20.0, lit * 0.22]), (1.0, [0.28, 0.045, 20.0, 0.0])]);
        light.on(p, r.shrink(0.5), at(p.ctx()), 22.0);
    }
    let all = p.ctx().screen_rect();
    let far = ((r.center().x - all.left()) / all.width().max(1.0)).clamp(0.0, 1.0);
    p.hline(r.left() + ROUND..=r.right() - ROUND, r.top() + 0.5, Stroke::new(1.0_f32, cold().gamma_multiply(0.3 - 0.18 * far)));
    edge(p, r, ROUND, much);
}

/// What a picture is on. The lamp is below, so its shadow falls upwards.
pub fn card(p: &Painter, r: Rect) {
    let shadow = Shadow { offset: vec2(0.0, -3.5), blur: 6.0, spread: 0.0, color: Color32::from_black_alpha(200) };
    p.add(shadow.as_shape(Rect::from_min_max(r.min + vec2(1.0, 0.0), pos2(r.right() - 1.0, r.top() + 12.0)), 4.0));
    plate(p, r, colour::card(), 0.3, 0.8);
    let cold = |much: f32| cold().gamma_multiply(much);
    // The cold light falls a little way in from above.
    let high = r.height().min(46.0);
    let mut m = Mesh::default();
    for (from, to, a, b) in [(0.0, 0.35, 0.13, 0.05), (0.35, 1.0, 0.05, 0.0)] {
        widgets::graded(&mut m, Rect::from_x_y_ranges(r.shrink(1.0).x_range(), r.top() + 1.0 + (high - 1.0) * from..=r.top() + 1.0 + (high - 1.0) * to), cold(a), cold(b));
    }
    let along = |t: f32| r.left() + 4.0 + (r.width() - 8.0) * t;
    across(&mut m, [0.0, 0.18, 0.6, 1.0].map(along), r.top() + 0.5, 1.0, [0.0, 0.5, 0.26, 0.0].map(cold));
    p.add(m);
    if r.height() > 60.0 {
        p.rect_stroke(r.shrink(3.0), 2.6, Stroke::new(0.7_f32, cold(0.1)));
    }
}

/// What sounds in a card lights its floor and its lower edge. `much` is from 0 to 1, and `flat` how high the light is against its width.
pub fn floor(p: &Painter, r: Rect, ink: Color32, much: f32, flat: f32) {
    const PARTS: u32 = 48;
    let c = r.center_bottom();
    let mut m = Mesh::default();
    m.colored_vertex(c, ink.gamma_multiply(0.24 * much).additive());
    // It falls off softly to all sides, and only its upper half is in the card.
    for (ring, (far, part)) in [(0.35, 0.6), (0.7, 0.22), (1.0, 0.0)].into_iter().enumerate() {
        for i in 0..=PARTS {
            let (sin, cos) = (PI * i as f32 / PARTS as f32).sin_cos();
            m.colored_vertex(c + vec2(cos, -sin * flat) * r.width() * 0.56 * far, ink.gamma_multiply(0.24 * much * part).additive());
            if i > 0 {
                let n = 1 + ring as u32 * (PARTS + 1) + i;
                if ring == 0 {
                    m.add_triangle(0, n - 1, n);
                } else {
                    m.add_triangle(n, n - 1, n - PARTS - 1);
                    m.add_triangle(n - 1, n - PARTS - 1, n - PARTS - 2);
                }
            }
        }
    }
    let line = ink.gamma_multiply(if flat > 0.2 { 0.66 } else { 1.0 } * (0.45 + 0.55 * much));
    let half = r.width() * 0.44;
    across(&mut m, [-1.0, -0.5, 0.0, 0.5, 1.0].map(|t| c.x + half * t), c.y - 0.6, 1.0, [0.0, 0.42, 1.0, 0.42, 0.0].map(|t| line.gamma_multiply(t)));
    p.with_clip_rect(p.clip_rect().intersect(r)).add(m);
}

/// The light on the floor of a card that belongs to no voice.
pub fn glow() -> Color32 {
    oklch(0.8, 0.08, 58.0)
}

/// So far below the last song the ground of the list goes over into that of the window.
const FADES: f32 = 46.0;

/// What the list of songs lies on. It fades out below the last song, which ends at `end`: an empty box would only be a black hole.
pub fn shelf(p: &Painter, r: Rect, end: f32) {
    let mut m = Mesh::default();
    if end + FADES < r.bottom() {
        p.rect_filled(r.with_max_y(end), eframe::egui::Rounding { nw: 4.0, ne: 4.0, sw: 0.0, se: 0.0 }, colour::list());
        widgets::graded(&mut m, Rect::from_x_y_ranges(r.x_range(), end..=end + FADES), colour::list(), Color32::TRANSPARENT);
    } else {
        p.rect_filled(r, 4.0, colour::list());
    }
    let along = |t: f32| r.left() + 4.0 + (r.width() - 8.0) * t;
    across(&mut m, [0.0, 0.2, 1.0].map(along), r.top() + 0.5, 1.0, [0.0, 0.34, 0.05].map(|t| cold().gamma_multiply(t)));
    p.add(m);
    edge_until(p, r, 4.0, 0.7, if end + FADES < r.bottom() { end } else { f32::MAX });
}

/// The thin line below the name of a folder.
pub fn under(p: &Painter, r: Rect) {
    let mut m = Mesh::default();
    let along = |t: f32| r.left() + 6.0 + (r.width() - 12.0) * t;
    across(&mut m, [0.0, 0.7, 1.0].map(along), r.bottom() + 0.5, 0.8, [0.15, 0.06, 0.0].map(|t| cold().gamma_multiply(t)));
    p.add(m);
}

/// The list gets a little darker with the way from the song that plays, which is between `plays`, and its end fades out as far as there
/// is more below it: `more` is from 0 to 1. The last song ends at `end`, and so does this.
pub fn dusk(p: &Painter, view: Rect, plays: Option<[f32; 2]>, more: f32, end: f32) {
    let mut m = Mesh::default();
    let (whole, view) = (view, view.with_max_y(view.bottom().min(end)));
    if let Some([top, bottom]) = plays {
        // It is as dark at the end that is farthest away, wherever that song stands.
        let most = (top - view.top()).max(view.bottom() - bottom).max(1.0);
        let dark = |way: f32| Color32::from_black_alpha((38.0 * (way / most).clamp(0.0, 1.0)) as u8);
        if top > view.top() {
            widgets::graded(&mut m, view.with_max_y(top.min(view.bottom())), dark(top - view.top()), dark(top - view.bottom()));
        }
        if bottom < view.bottom() {
            widgets::graded(&mut m, view.with_min_y(bottom.max(view.top())), dark(view.top() - bottom), dark(view.bottom() - bottom));
        }
        if view.bottom() < whole.bottom() {
            widgets::graded(&mut m, Rect::from_x_y_ranges(view.x_range(), view.bottom()..=view.bottom() + FADES), dark(view.bottom() - bottom), Color32::TRANSPARENT);
        }
    }
    if more > 0.0 {
        let ground = colour::list().gamma_multiply(more.min(1.0));
        widgets::graded(&mut m, view.with_min_y(view.bottom() - 26.0), Color32::TRANSPARENT, ground);
    }
    p.add(m);
}

/// What shows words and numbers.
pub fn glass(p: &Painter, r: Rect) {
    plate(p, r, colour::well(), 0.0, 0.7);
}

/// Something to press. `more` is how much lighter it is than at rest.
pub fn key(p: &Painter, r: Rect, more: f32) {
    plate(p, r, oklch(0.18 + more, 0.013, 288.0), 0.2, 0.7);
}

/// Something that lies a little deeper, with the cold light on its lower edge.
pub fn sunk(p: &Painter, r: Rect) {
    p.rect_filled(r, 4.0, colour::well());
    p.hline(r.left() + 4.0..=r.right() - 4.0, r.bottom() - 0.5, Stroke::new(1.0_f32, cold().gamma_multiply(0.16)));
}

/// The plate with the knobs. It is lighter than others and more light goes across it, so that their shadows are seen. But it is evenly lit,
/// for it is the largest plate next to the lamp and would stand out too much there, and be too dark at its other end.
pub fn headed(p: &Painter, r: Rect, head: f32) {
    plate(p, r, oklch(0.152, 0.013, 305.0), 0.3, 0.62);
    let more = Light::new(1050.0 * wide(p.ctx()), true, [(0.0, [0.32, 0.045, 46.0, 0.24]), (0.3, [0.28, 0.035, 36.0, 0.22]), (0.65, [0.24, 0.025, 350.0, 0.14]), (1.0, [0.24, 0.025, 350.0, 0.0])]);
    more.on(p, r.shrink(0.5), at(p.ctx()), 24.0);
    SHADOWS.set(Some(Shadows { layer: p.layer_id(), at: p.add(Shape::Noop), within: Rect::from_min_max(pos2(r.left(), r.top() + head), r.max).shrink(1.0), all: Mesh::default() }));
    p.hline(r.left() + 14.0..=r.right() - 14.0, r.top() + head - 0.5, Stroke::new(1.0_f32, colour::line()));
}

/// The shadow of something round, away from the lamp. It is the longer the farther away that is.
fn shadow(p: &Painter, c: Pos2, r: f32) {
    // Across it: soft on both sides, and full between them.
    const ACROSS: [(f32, f32); 6] = [(-1.18, 0.0), (-0.86, 0.75), (-0.6, 1.0), (0.6, 1.0), (0.86, 0.75), (1.18, 0.0)];
    const ALONG: [(f32, f32); 5] = [(0.0, 0.8), (0.4, 0.5), (0.7, 0.25), (0.9, 0.08), (1.1, 0.0)];
    let way = c - at(p.ctx());
    let far = way.length().max(1.0);
    let (d, long) = (way / far, r * 2.1 + r * 1.6 * (far / 400.0).min(1.0));
    SHADOWS.with_borrow_mut(|s| {
        let Some(s) = s.as_mut().filter(|s| s.layer == p.layer_id() && s.within.contains(c)) else { return };
        for (i, (t, dark)) in ALONG.iter().enumerate() {
            for (k, (side, much)) in ACROSS.iter().enumerate() {
                let n = s.all.vertices.len() as u32;
                s.all.colored_vertex(c + d * long * *t + d.rot90() * r * *side * (1.0 - 0.12 * t), Color32::from_black_alpha((255.0 * dark * much * p.opacity()) as u8));
                if i > 0 && k > 0 {
                    let up = ACROSS.len() as u32;
                    s.all.add_triangle(n, n - 1, n - up);
                    s.all.add_triangle(n - 1, n - up, n - up - 1);
                }
            }
        }
        // Not with the painter of the knob: one that is switched off is dimmed, and would dim all of them.
        Painter::new(p.ctx().clone(), s.layer, s.within).set(s.at, s.all.clone());
    });
}

/// Something round that takes the light on the side towards the lamp.
fn face(p: &Painter, c: Pos2, r: f32, light: f32) {
    const N: u32 = 48;
    let way = at(p.ctx()) - c;
    let far = way.length().max(1.0);
    let (d, near) = (way / far, (1.0 - far / (560.0 * wide(p.ctx()))).max(0.12) * strong());
    widgets::disc(p, c, r, oklch(light + 0.05, 0.016, 285.0), oklch(light - 0.02, 0.014, 288.0));
    // From the side away from the lamp to the one towards it.
    let part = |stops: [[f32; 4]; 3], t: f32| {
        let [a, b, c] = stops.map(|k| ink(k, false));
        let (from, to, f) = if t < 0.5 { (a, b, t * 2.0) } else { (b, c, t * 2.0 - 1.0) };
        seen(std::array::from_fn(|k| from[k] + (to[k] - from[k]) * f))
    };
    let fall = [[0.45, 0.06, 40.0, 0.0], [0.45, 0.06, 40.0, 0.12 * near], [0.78, 0.09, 60.0, 0.62 * near]];
    let rim = [[0.66, 0.045, 275.0, 0.16], [0.7, 0.05, 330.0, 0.08], [0.95, 0.07, 70.0, 0.95 * near]];
    let mut m = Mesh::default();
    m.colored_vertex(c, part(fall, 0.5));
    for i in 0..N {
        let (sin, cos) = (TAU * i as f32 / N as f32).sin_cos();
        let out = vec2(cos, sin);
        let t = 0.5 + 0.5 * out.dot(d);
        m.colored_vertex(c + out * r, part(fall, t));
        for (at, k) in [(0.6, Color32::TRANSPARENT), (-0.4, part(rim, t)), (-1.4, Color32::TRANSPARENT)] {
            m.colored_vertex(c + out * (r + at), k);
        }
        let [a, b] = [1 + 4 * i, 1 + 4 * ((i + 1) % N)];
        m.add_triangle(0, a, b);
        for k in 1..3 {
            m.add_triangle(a + k, a + k + 1, b + k);
            m.add_triangle(a + k + 1, b + k, b + k + 1);
        }
    }
    p.add(m);
}

/// The part of a knob that one takes hold of.
pub fn cap(p: &Painter, c: Pos2, r: f32, turned: f32, hot: bool, ink: Color32) {
    shadow(p, c, r);
    face(p, c, r - 1.0, if hot { 0.235 } else { 0.2 });
    let d = vec2(turned.cos(), turned.sin());
    p.line_segment([c + d * r * 0.46, c + d * r * 0.78], Stroke::new(1.9_f32, ink));
}

/// A round key. Only the one in the middle has a face of its own.
pub fn round(p: &Painter, c: Pos2, r: f32, middle: bool, more: f32) {
    if middle {
        widgets::shade(p, c, r * 0.9, r * 0.4, 140);
        face(p, c, r - 0.5, 0.16 + more * 0.6);
    } else if more > 0.0 {
        p.circle_filled(c, r, cold().gamma_multiply(more * 1.6));
    }
}

/// `t` is 0 when it is off and 1 when it is on.
pub fn switch(p: &Painter, r: Rect, t: f32) {
    let r = r.shrink(r.height() * 0.08);
    let round = r.height() * 0.5;
    let mix = |a: [f32; 3], b: [f32; 3]| super::ways::between(oklch(a[0], a[1], a[2]), oklch(b[0], b[1], b[2]), t);
    p.rect_filled(r, round, mix([0.215, 0.014, 288.0], [0.4, 0.05, 60.0]));
    p.circle_filled(pos2(r.left() + round + t * (r.width() - 2.0 * round), r.center().y), round * 0.76, mix([0.5, 0.016, 290.0], [0.94, 0.045, 74.0]));
}

/// The chosen one of several, with a thin light below it.
pub fn chosen(p: &Painter, r: Rect, more: f32) {
    p.rect_filled(r, 3.0, oklch(0.24 + more, 0.019, 292.0));
    let mut m = Mesh::default();
    let (y, warm) = (r.bottom() - 1.0, oklch(0.93, 0.065, 70.0));
    across(&mut m, [r.left() + 8.0, r.center().x, r.right() - 8.0], y, 1.5, [Color32::TRANSPARENT, warm, Color32::TRANSPARENT]);
    p.add(m);
}

/// A line so thick, soft above and below, with these colours at these places.
fn across<const N: usize>(m: &mut Mesh, xs: [f32; N], y: f32, thick: f32, inks: [Color32; N]) {
    for i in 0..N {
        let n = m.vertices.len() as u32;
        for (dy, k) in [(-thick * 0.5 - 0.35, Color32::TRANSPARENT), (-thick * 0.5 + 0.35, inks[i]), (thick * 0.5 - 0.35, inks[i]), (thick * 0.5 + 0.35, Color32::TRANSPARENT)] {
            m.colored_vertex(pos2(xs[i], y + dy), k);
        }
        if i > 0 {
            for k in 0..3 {
                m.add_triangle(n + k, n + k + 1, n + k - 4);
                m.add_triangle(n + k + 1, n + k - 4, n + k - 3);
            }
        }
    }
}

/// The line of what plays, in a list.
pub fn row(p: &Painter, r: Rect) {
    let mut m = Mesh::default();
    let inks = [[0.4, 0.05, 55.0, 0.62], [0.3, 0.03, 30.0, 0.3], [0.3, 0.03, 30.0, 0.0]].map(|k| seen(ink(k, false)));
    across(&mut m, [r.left(), r.center().x, r.right()], r.center().y, r.height(), inks);
    p.add(m);
}

/// A thin line that is lit up to `x`, for how loud something is. The lamp alone glows, so this has no light of its own.
pub fn thread(p: &Painter, r: Rect, x: f32) {
    let y = r.center().y;
    let mut m = Mesh::default();
    let track = colour::track();
    across(&mut m, [r.left(), r.right()], y, 1.6, [track; 2]);
    if x > r.left() + 1.0 {
        across(&mut m, [r.left(), x], y, 1.8, [oklch(0.42, 0.05, 305.0), oklch(0.94, 0.04, 74.0)]);
    }
    p.add(m);
}

/// The timeline, and the lamp on it. `share` is how far into the song that is.
pub fn timeline(p: &Painter, track: Rect, x: f32, share: f32) {
    let c = pos2(x, track.center().y);
    put(p.ctx(), c, share);
    let s = strong();
    let mut m = Mesh::default();
    across(&mut m, [track.left(), track.right()], c.y, 1.3, [oklch(0.3, 0.016, 288.0); 2]);
    across(&mut m, [track.left(), track.left() + (x - track.left()) * 0.7, x], c.y, 1.8, [seen(ink([0.45, 0.04, 310.0, 0.55], false)), oklch(0.7, 0.08, 50.0), oklch(0.97, 0.04, 75.0)]);
    let size = if track.height() < 5.0 { 0.8 } else { 1.0 };
    Light::new(34.0 * size, true, [(0.0, [0.97, 0.05, 74.0, 0.85 * s]), (0.14, [0.82, 0.1, 58.0, 0.42 * s]), (0.5, [0.55, 0.09, 42.0, 0.1 * s]), (1.0, [0.55, 0.09, 42.0, 0.0])]).alone(&mut m, c, 40);
    // It is drawn out to both sides, as on old glass.
    let ray = seen(ink([0.93, 0.065, 70.0, 0.55 * s], true));
    let ends = |far: f32| [x - far * size, x + far * size].map(|x| x.clamp(track.left(), track.right()));
    let ([a, e], [b, d]) = (ends(118.0), ends(30.0));
    across(&mut m, [a, b, x, d, e], c.y, 2.6, [Color32::TRANSPARENT, ray.gamma_multiply(0.3), ray, ray.gamma_multiply(0.3), Color32::TRANSPARENT]);
    // Its light goes on past the ends of the line, but the ray does not, or it would cross the clock.
    p.add(m);
    p.circle_filled(c, 4.0 * size, oklch(0.99, 0.015, 82.0));
}

/// How loud a voice is: a thin line that is brightest at its top.
pub fn level(p: &Painter, bar: Rect, top: f32, ink: Color32) {
    let x = bar.center().x;
    let line = |top: f32| Rect::from_min_max(pos2(x - 0.8, top), pos2(x + 0.8, bar.bottom()));
    p.rect_filled(line(bar.top()), 0.0, colour::track());
    if top < bar.bottom() - 0.5 {
        widgets::gradient(p, line(top), ink, ink.gamma_multiply(0.25));
        p.hline(bar.expand(1.5).x_range(), top, Stroke::new(1.4_f32, ink));
    }
}

/// The inks of a bar from its foot to its top, and at which parts of it.
static BAR: LazyLock<[(f32, Color32); 4]> = LazyLock::new(|| [(0.0, [0.42, 0.05, 300.0, 0.12]), (0.5, [0.56, 0.055, 350.0, 0.42]), (0.86, [0.78, 0.07, 55.0, 0.8]), (1.0, [0.95, 0.04, 75.0, 1.0])].map(|(t, k)| (t, seen(ink(k, true)))));

/// One of the bars of the spectrum, which is a thin line with a bright end. `strong` is how high it is, 0 to 1.
pub fn bar(m: &mut Mesh, r: Rect, strong: f32) {
    let (x, w) = (r.center().x, (r.width() * 0.2).clamp(0.55, 0.9));
    let first = m.vertices.len() as u32;
    for (i, (t, k)) in BAR.iter().enumerate() {
        let y = r.bottom() - r.height() * t;
        for (dx, k) in [(-w - 0.4, Color32::TRANSPARENT), (-w + 0.3, *k), (w - 0.3, *k), (w + 0.4, Color32::TRANSPARENT)] {
            m.colored_vertex(pos2(x + dx, y), k);
        }
        if i > 0 {
            let n = first + 4 * i as u32;
            for k in 0..3 {
                m.add_triangle(n + k, n + k + 1, n + k - 4);
                m.add_triangle(n + k + 1, n + k - 4, n + k - 3);
            }
        }
    }
    if strong > 0.62 {
        Light::new(10.0, true, [(0.0, [0.85, 0.1, 58.0, (strong - 0.62) * 2.2]), (1.0, [0.85, 0.1, 58.0, 0.0])]).alone(m, pos2(x, r.top()), 12);
    }
    let cap = (r.width() * 0.36).clamp(0.9, 1.7);
    across(m, [x - cap, x + cap], r.top(), 1.7, [bright(); 2]);
}

static MIRROR: LazyLock<[Color32; 2]> = LazyLock::new(|| [[0.62, 0.06, 20.0, 0.22], [0.42, 0.05, 300.0, 0.0]].map(|k| seen(ink(k, true))));

/// Its foot in the polished floor.
pub fn mirrored(m: &mut Mesh, r: Rect) {
    let [near, far] = *MIRROR;
    let x = r.center().x;
    widgets::graded(m, Rect::from_min_max(pos2(x - 0.8, r.bottom() + 1.2), pos2(x + 0.8, r.bottom() + 1.2 + (r.height() * 0.11).min(13.0))), near, far);
}

/// A veil of light behind them, with a soft upper edge. `tops` go from left to right.
pub fn veil(p: &Painter, tops: &[Pos2], foot: f32, much: f32) {
    let inks = [[0.3, 0.05, 300.0, 0.0], [0.34, 0.05, 330.0, 0.34], [0.55, 0.06, 40.0, 0.42], [0.5, 0.06, 40.0, 0.0]].map(|[l, c, h, a]| seen(ink([l, c, h, a * much], true)));
    let mut m = Mesh::default();
    for (i, top) in tops.iter().enumerate() {
        let high = foot - top.y;
        for (y, k) in [foot, foot - high * 0.45, top.y + high.min(8.0), top.y - high.min(12.0)].into_iter().zip(inks) {
            m.colored_vertex(pos2(top.x, y), k);
        }
        if i > 0 {
            let n = 4 * i as u32;
            for k in 0..3 {
                m.add_triangle(n + k, n + k + 1, n + k - 4);
                m.add_triangle(n + k + 1, n + k - 4, n + k - 3);
            }
        }
    }
    p.add(m);
}

/// How many earlier moments of a wave are seen behind it, as when something moves before a camera. With many voices there is neither room
/// nor time for them.
pub fn echoes(voices: usize) -> usize {
    match voices { 0..=4 => 3, 5..=8 => 2, 9..=16 => 1, _ => 0 }
}

/// One of them, of which 0 is the latest: a soft band from the lowest to the highest point at each place, or steep parts would come out
/// ragged. `points` go from left to right.
pub fn echo(p: &Painter, points: &[Pos2], i: usize, ink: Color32) {
    const EACH: usize = 6;
    let (soft, much) = ([3.0, 4.5, 6.0][i.min(2)], [0.26, 0.16, 0.1][i.min(2)]);
    let mut m = Mesh::default();
    for k in (0..points.len()).step_by(EACH).chain([points.len() - 1]) {
        let near = &points[k.saturating_sub(EACH)..(k + EACH + 1).min(points.len())];
        let (low, high) = near.iter().fold((f32::MIN, f32::MAX), |(low, high), at| (low.max(at.y), high.min(at.y)));
        // The same light on more room is weaker.
        let ink = ink.gamma_multiply(much * (7.0 / (low - high + 1.0)).clamp(0.3, 1.0)).additive();
        let n = m.vertices.len() as u32;
        let x = points[k].x;
        for (y, ink) in [(high - soft, Color32::TRANSPARENT), (high * 0.8 + low * 0.2, ink), (high * 0.2 + low * 0.8, ink), (low + soft, Color32::TRANSPARENT)] {
            m.colored_vertex(pos2(x, y), ink);
        }
        if n > 0 {
            for k in 0..3 {
                m.add_triangle(n + k, n + k + 1, n + k - 4);
                m.add_triangle(n + k + 1, n + k - 4, n + k - 3);
            }
        }
    }
    p.add(m);
}

/// A grain of dust or a small cloud: how far out it is, where in its turn, how large, and its light.
struct Dust {
    out: f32,
    turn: f32,
    size: f32,
    ink: Color32,
}

/// The two arms of the galaxy, first the clouds and then the grains.
static GALAXY: LazyLock<[Vec<Dust>; 2]> = LazyLock::new(|| {
    let some = |x: f32| ((x * 12.9898).sin() * 43_758.547).rem_euclid(1.0);
    let arm = |i: usize, seed: [f32; 3], power: f32| {
        let i_ = i as f32;
        let (a, b, k) = (some(i_ * 1.3 + seed[0]).powf(power), some(i_ * 2.1 + seed[1]), some(i_ * 3.7 + seed[2]));
        let out = 27.0 + 150.0 * a;
        (a, out, (i % 2) as f32 * PI + 1.75 * (out / 18.0).ln() + (b + k - 1.0) * (1.05 - 0.5 * a))
    };
    let clouds = (0..260).map(|i| {
        let (a, out, turn) = arm(i, [0.0, 4.0, 8.0], 1.1);
        Dust { out, turn, size: 14.0, ink: seen(ink(if a < 0.3 { [0.6, 0.05, 50.0, 0.17 * (1.0 - a)] } else { [0.5, 0.06, 290.0, 0.14 * (1.0 - a)] }, true)) }
    });
    let grains = (0..1500).map(|i| {
        let (a, out, turn) = arm(i, [2.0, 9.0, 5.0], 1.15);
        Dust { out, turn, size: if i % 23 == 0 { 0.6 } else { 0.36 }, ink: seen(ink(if i % 3 > 0 { [0.75, 0.05, 285.0, 0.5 * (1.0 - a)] } else { [0.93, 0.065, 70.0, 0.55 * (1.0 - a)] }, true)) }
    });
    [clouds.collect(), grains.collect()]
});

/// A galaxy of dust, seen from the side, that turns around `c` while there is music: once in three minutes, so that one hardly sees it.
/// When another song begins, its heart lights up once. With `more` room above and below than usual it is seen more from above.
pub fn galaxy(p: &Painter, c: Pos2, scale: f32, more: f32) {
    let flat = (0.24 * more).min(0.9);
    let turned = theme::turned() * 0.035;
    let (sin, cos) = (-0.06_f32).sin_cos();
    let place = |d: &Dust| {
        let (y, x) = (d.turn - turned).sin_cos();
        let (x, y) = (x * d.out * scale, y * d.out * scale * flat);
        c + vec2(x * cos - y * sin, x * sin + y * cos)
    };
    const ROUND: u32 = 8;
    let mut m = Mesh::default();
    for d in &GALAXY[0] {
        let (at, first) = (place(d), m.vertices.len() as u32);
        m.colored_vertex(at, d.ink);
        for i in 0..ROUND {
            let (sin, cos) = (TAU * i as f32 / ROUND as f32).sin_cos();
            m.colored_vertex(at + vec2(cos, sin * (flat * 1.4).min(1.0)) * d.size * scale, Color32::TRANSPARENT);
            m.add_triangle(first, first + 1 + i, first + 1 + (i + 1) % ROUND);
        }
    }
    // In a small one there are fewer, or they would run together.
    let every = if scale < 0.8 { 2 } else { 1 };
    for d in GALAXY[1].iter().step_by(every) {
        m.add_colored_rect(Rect::from_center_size(place(d), Vec2::splat(2.0 * d.size)), d.ink);
    }
    let time = theme::since();
    if time < QUASAR {
        quasar(&mut m, c, scale, time);
        // The wave goes out through the dust and lights it up.
        let wave = 22.0 + 165.0 * ((time / 2.5).min(1.0) * PI * 0.5).sin();
        let left = 1.0 - theme::smooth(time / 2.6);
        for d in GALAXY[1].iter().step_by(every) {
            let near = (d.out - wave) / 15.0;
            if near.abs() < 2.2 {
                m.add_colored_rect(Rect::from_center_size(place(d), Vec2::splat(0.85)), lit().gamma_multiply(0.5 * left * (-near * near).exp()).additive());
            }
        }
    }
    p.add(m);
}

/// For how long it is seen.
const QUASAR: f32 = 2.8;

fn lit() -> Color32 {
    oklch(0.9, 0.055, 68.0)
}

/// The light of its heart, and two narrow beams that come and fade.
fn quasar(m: &mut Mesh, c: Pos2, scale: f32, time: f32) {
    let a = theme::smooth(time / 0.5) * (1.0 - theme::smooth((time - 0.5) / (QUASAR - 0.5)));
    Light::new(122.0 * scale, true, [(0.0, [0.93, 0.065, 70.0, 0.42 * a]), (0.3, [0.72, 0.1, 52.0, 0.2 * a]), (0.62, [0.5, 0.08, 330.0, 0.08 * a]), (1.0, [0.5, 0.08, 330.0, 0.0])]).flat(m, c, 48, 0.3);
    let long = 60.0 + 52.0 * theme::smooth(time / 0.9);
    let inks = [[0.93, 0.065, 70.0, 0.38 * a], [0.8, 0.06, 60.0, 0.16 * a], [0.8, 0.06, 60.0, 0.0]].map(|k| seen(ink(k, true)));
    for way in [0.0, PI] {
        let along = Vec2::angled(-0.48 - 0.1 * theme::smooth(time / QUASAR) + way);
        for (i, (t, ink)) in [0.0, 0.45, 1.0].into_iter().zip(inks).enumerate() {
            let (at, half) = (c + along * (20.0 + (long - 20.0) * t) * scale, (0.8 + 3.4 * t) * scale);
            let n = m.vertices.len() as u32;
            for (side, ink) in [(-half - 1.2, Color32::TRANSPARENT), (-half * 0.4, ink), (half * 0.4, ink), (half + 1.2, Color32::TRANSPARENT)] {
                m.colored_vertex(at + along.rot90() * side, ink);
            }
            if i > 0 {
                for k in 0..3 {
                    m.add_triangle(n + k, n + k + 1, n + k - 4);
                    m.add_triangle(n + k + 1, n + k - 4, n + k - 3);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_gets_weaker_with_the_way() {
        let light = Light::new(100.0, true, [(0.0, [0.9, 0.05, 70.0, 1.0]), (0.2, [0.7, 0.05, 60.0, 0.6]), (1.0, [0.7, 0.05, 60.0, 0.0])]);
        let all: Vec<u32> = (0..=120).map(|way| u32::from(light.after(way as f32).r())).collect();
        assert!(all.windows(2).all(|w| w[1] <= w[0]), "{all:?}");
        assert!(all[0] > 200 && all[100] == 0 && all[120] == 0, "{all:?}");
        // It adds to what is there and covers nothing.
        assert_eq!(light.after(30.0).a(), 0);
    }

    #[test]
    fn the_lamp_flares_up_on_a_beat_and_not_on_a_steady_tone() {
        let seconds = 1.0 / 60.0;
        (0..240).for_each(|_| hear(0.3, seconds));
        assert!(strong() < 0.805, "{}", strong());
        hear(0.6, seconds);
        assert!(strong() > 0.95, "{}", strong());
        (0..60).for_each(|_| hear(0.0, seconds));
        assert!(strong() < 0.805, "{}", strong());
    }
}
