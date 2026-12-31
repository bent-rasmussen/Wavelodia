//! What a theme draws once and then only shows, such as dunes of many thousand grains. It has the pixels of the screen, and is drawn anew
//! only when it gets another size or is to be another picture.
use eframe::egui::{Color32, ColorImage, Id, Mesh, Painter, Rect, TextureHandle, TextureOptions, pos2, vec2};

/// A picture to draw on. Everything in it is in pixels, from its upper left corner.
pub struct Sheet {
    pub size: [usize; 2],
    /// How many pixels a point has.
    pub fine: f32,
    pixels: Vec<Color32>,
}

/// So many of each kind are kept: when one gives way to another, both are seen.
const KEPT: usize = 2;

type Kept = Vec<(u64, TextureHandle)>;

impl Sheet {
    fn new(size: [usize; 2], fine: f32) -> Self {
        Self { size, fine, pixels: vec![Color32::TRANSPARENT; size[0] * size[1]] }
    }

    /// Lays an ink over what is there. Beside the picture there is nothing to do.
    pub fn put(&mut self, x: usize, y: usize, ink: Color32) {
        if x < self.size[0] && y < self.size[1] {
            let at = &mut self.pixels[y * self.size[0] + x];
            *at = over(*at, ink);
        }
    }

    /// A grain that is so many pixels wide and high.
    pub fn grain(&mut self, x: usize, y: usize, size: usize, ink: Color32) {
        (0..size * size).for_each(|i| self.put(x + i % size, y + i / size, ink));
    }

    /// The part of a line in one column. The middle of the line is at `y`, and it is `thick` from edge to edge there.
    pub fn across(&mut self, x: usize, y: f32, thick: f32, ink: Color32) {
        let (from, to) = (y - thick * 0.5, y + thick * 0.5);
        for row in from.floor().max(0.0) as usize..(to.ceil().max(0.0) as usize).min(self.size[1]) {
            let part = (to.min(row as f32 + 1.0) - from.max(row as f32)).clamp(0.0, 1.0);
            self.put(x, row, ink.gamma_multiply(part));
        }
    }

    /// Takes away so much of what is there, from 0 to 1.
    pub fn fade(&mut self, x: usize, y: usize, much: f32) {
        let at = &mut self.pixels[y * self.size[0] + x];
        *at = at.gamma_multiply(1.0 - much);
    }
}

fn over(below: Color32, ink: Color32) -> Color32 {
    let rest = 255 - u16::from(ink.a());
    let [r, g, b, a] = std::array::from_fn(|i| (u16::from(ink[i]) + (u16::from(below[i]) * rest + 127) / 255).min(255) as u8);
    Color32::from_rgba_premultiplied(r, g, b, a)
}

/// Shows the picture in `r`. `key` tells which one of its kind it is, and `draw` makes it when it is needed.
pub fn show(p: &Painter, kind: &str, key: u64, r: Rect, draw: impl FnOnce(&mut Sheet)) {
    let (ctx, screen) = (p.ctx(), p.ctx().pixels_per_point());
    // Whole pixels, or it would be blurred.
    let [left, top, right, bottom] = [r.left(), r.top(), r.right(), r.bottom()].map(|v| (v * screen).round());
    let (wide, high) = (right - left, bottom - top);
    if wide < 1.0 || high < 1.0 || !r.intersects(p.clip_rect()) {
        return;
    }
    // Hardly any graphics card has a smaller limit than such a window needs, but then it is a little coarser.
    let coarser = (ctx.input(|i| i.max_texture_side) as f32 / wide.max(high)).min(1.0);
    let size = [wide, high].map(|v| (v * coarser).floor().max(1.0) as usize);
    let id = Id::new(("drawn", kind, ctx.viewport_id()));
    let mut kept: Kept = ctx.data(|d| d.get_temp(id)).unwrap_or_default();
    let at = kept.iter().position(|(k, t)| *k == key && t.size() == size);
    // The one that was used last is the last.
    let shown = if let Some(at) = at { kept.remove(at) } else {
        let mut sheet = Sheet::new(size, screen * coarser);
        draw(&mut sheet);
        let image = ColorImage { size, pixels: sheet.pixels };
        let options = if coarser < 1.0 { TextureOptions::LINEAR } else { TextureOptions::NEAREST };
        if kept.len() < KEPT {
            (key, ctx.load_texture(kind, image, options))
        } else {
            let mut old = kept.remove(0).1;
            old.set(image, options);
            (key, old)
        }
    };
    let mut m = Mesh::with_texture(shown.1.id());
    let there = Rect::from_min_size(pos2(left, top) / screen, vec2(wide, high) / screen);
    m.add_rect_with_uv(there, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    p.add(m);
    kept.push(shown);
    ctx.data_mut(|d| d.insert_temp(id, kept));
}

/// Looks like chance, from 0 to 1, and is the same each time for the same two numbers.
pub fn chance(a: u32, b: u32) -> f32 {
    let mut v = a.wrapping_mul(0x9e37_79b1) ^ b.wrapping_mul(0x85eb_ca77).rotate_left(13);
    v = (v ^ v >> 15).wrapping_mul(0x2c1b_3c6d);
    v = (v ^ v >> 12).wrapping_mul(0x297a_2d39);
    ((v ^ v >> 15) >> 8) as f32 / (1 << 24) as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Context, LayerId, RawInput};
    use std::cell::Cell;

    #[test]
    fn it_is_drawn_once_and_anew_for_another_size() {
        let (ctx, drawn) = (Context::default(), Cell::new(0));
        let frame = |keys: &[u64], wide: f32| {
            drawn.set(0);
            let _ = ctx.run(RawInput::default(), |ctx| {
                let p = Painter::new(ctx.clone(), LayerId::background(), ctx.screen_rect());
                keys.iter().for_each(|k| show(&p, "test", *k, Rect::from_min_size(pos2(3.0, 4.0), vec2(wide, 20.0)), |s| {
                    assert_eq!(s.size, [wide as usize, 20]);
                    drawn.set(drawn.get() + 1);
                }));
            });
            drawn.get()
        };
        assert_eq!([frame(&[1], 50.0), frame(&[1], 50.0), frame(&[1], 60.0), frame(&[1], 60.0)], [1, 0, 1, 0]);
        // One gives way to another, and then that one to a third.
        assert_eq!([frame(&[1, 2], 60.0), frame(&[1, 2], 60.0), frame(&[2, 3], 60.0), frame(&[2, 3], 60.0)], [1, 0, 1, 0]);
    }

    #[test]
    fn a_line_has_the_same_strength_wherever_it_lies() {
        for y in [3.0, 3.25, 3.5, 3.9] {
            let mut s = Sheet::new([1, 8], 1.0);
            s.across(0, y, 1.4, Color32::WHITE);
            let all: u32 = s.pixels.iter().map(|c| u32::from(c.a())).sum();
            assert!((355..=359).contains(&all), "{y}: {all}");
        }
    }

    #[test]
    fn chance_is_even() {
        let mut parts = [[0; 10]; 2];
        for i in 0..10_000 {
            parts[0][(chance(i, 7) * 10.0) as usize] += 1;
            parts[1][(chance(7, i) * 10.0) as usize] += 1;
        }
        assert!(parts.iter().flatten().all(|n| (880..1120).contains(n)), "{parts:?}");
    }
}
