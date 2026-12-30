//! What stands still in the window is worked out once. egui makes every line, rounded corner and letter into triangles again for each
//! picture, though most of them are where they were in the picture before. Here all that has not changed for a moment is kept as
//! triangles, and only what moves is left for egui. What is seen is the same.
use eframe::egui::epaint::{ClippedShape, Mesh, Primitive, Shape};
use eframe::egui::layers::{GraphicLayers, PaintList};
use eframe::egui::{Context, LayerId, Rect};
use std::sync::Arc;

/// Something has to be the same in so many pictures before it is kept. The sound comes in larger pieces than the pictures, so that
/// what follows it stands still for one now and then.
const CALM: u8 = 8;
/// So far away a shape is looked for among those before, when some have come or gone.
const NEAR: isize = 8;
/// What consists of more triangles already is not worth to be compared and copied. It moves, or it would not be made so.
const LARGE: usize = 100;
/// Edges are softened a little outside of a shape.
const SOFT: f32 = 2.0;

struct Old {
    /// As it was asked for.
    shape: ClippedShape,
    /// Where it may be seen. One that lies within its limits needs none, and the card gets all those in one piece.
    clip: Rect,
    /// In how many pictures it was there, up to `CALM`.
    age: u8,
}

/// Shapes in a row that stand still.
struct Run {
    from: usize,
    len: usize,
    clip: Rect,
    mesh: Mesh,
}

#[derive(Default)]
pub struct Still {
    old: Vec<Old>,
    runs: Vec<Run>,
    /// What else the triangles depend on: the size of a point and of the picture with all letters, and the size of the window.
    of: Option<(f32, [usize; 2], Rect)>,
}

/// Whether both look alike. Letters are not compared one by one: a text that is the same is also the same object.
fn same(a: &Shape, b: &Shape) -> bool {
    match (a, b) {
        (Shape::Text(a), Shape::Text(b)) => {
            Arc::ptr_eq(&a.galley, &b.galley) && (a.pos, a.underline, a.fallback_color, a.override_text_color, a.opacity_factor, a.angle) == (b.pos, b.underline, b.fallback_color, b.override_text_color, b.opacity_factor, b.angle)
        }
        (Shape::Vec(a), Shape::Vec(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b)),
        (Shape::Text(_) | Shape::Vec(_) | Shape::Callback(_), _) | (_, Shape::Text(_) | Shape::Vec(_) | Shape::Callback(_)) => false,
        (a, b) => a == b,
    }
}

/// Where this may be seen, if all of the window is `whole`.
fn limits(s: &ClippedShape, whole: Rect) -> Rect {
    let turned = matches!(&s.shape, Shape::Text(t) if t.angle != 0.0) || matches!(s.shape, Shape::Callback(_));
    let bounds = s.shape.visual_bounding_rect().expand(SOFT);
    if !turned && s.clip_rect.contains_rect(bounds) { whole } else { s.clip_rect }
}

impl Still {
    /// To be called when all of the window has been drawn.
    pub fn keep(&mut self, ctx: &Context) {
        let layer = LayerId::background();
        let mut drawn = GraphicLayers::default();
        ctx.graphics_mut(|g| *drawn.entry(layer) = std::mem::take(g.entry(layer)));
        let drawn = drawn.drain(&[layer], &Default::default());
        let list = self.fewer(drawn, ctx);
        ctx.graphics_mut(|g| *g.entry(layer) = list);
    }

    fn fewer(&mut self, drawn: Vec<ClippedShape>, ctx: &Context) -> PaintList {
        let of = (ctx.pixels_per_point(), ctx.fonts(|f| f.font_image_size()), ctx.screen_rect());
        if self.of != Some(of) {
            *self = Self { of: Some(of), ..Self::default() };
        }
        // Which one before is the same as each of these. They are in the same order.
        let (mut shift, mut next) = (0, 0);
        let places: Vec<Option<usize>> = drawn.iter().enumerate().map(|(i, s)| {
            let is = |at: &usize| *at >= next && self.old.get(*at).is_some_and(|o| o.shape.clip_rect == s.clip_rect && same(&o.shape.shape, &s.shape));
            let near = std::iter::once(0).chain((1..=NEAR).flat_map(|n| [n, -n]));
            let found = near.filter_map(|n| i.checked_add_signed(shift + n)).find(is)?;
            (shift, next) = (found as isize - i as isize, found + 1);
            Some(found)
        }).collect();
        let mut old: Vec<Old> = drawn.into_iter().zip(&places).map(|(shape, place)| match place {
            Some(p) => Old { shape, clip: self.old[*p].clip, age: (self.old[*p].age + 1).min(CALM) },
            None => Old { clip: limits(&shape, of.2), shape, age: 0 },
        }).collect();

        let mut before = std::mem::take(&mut self.runs).into_iter().peekable();
        let mut at = 0;
        while at < old.len() {
            let Some(place) = places[at].filter(|_| old[at].age == CALM) else {
                at += 1;
                continue;
            };
            while before.peek().is_some_and(|r| r.from < place) {
                before.next();
            }
            let whole = |r: &Run| r.from == place && places.get(at..at + r.len).is_some_and(|p| p.iter().enumerate().all(|(k, p)| *p == Some(place + k)));
            let run = if let Some(r) = before.next_if(whole) {
                Run { from: at, ..r }
            } else {
                let (clip, texture) = (old[at].clip, old[at].shape.shape.texture_id());
                let more = (at + 1..old.len()).take_while(|i| {
                    let o = &old[*i];
                    o.age == CALM && o.clip == clip && o.shape.shape.texture_id() == texture && before.peek().is_none_or(|r| r.from <= place || Some(r.from) != places[*i])
                }).count();
                let shapes = old[at..=at + more].iter().map(|o| ClippedShape { clip_rect: clip, shape: o.shape.shape.clone() }).collect();
                let mut mesh = Mesh::with_texture(texture);
                for p in ctx.tessellate(shapes, of.0) {
                    if let Primitive::Mesh(m) = p.primitive {
                        mesh.append(m);
                    }
                }
                Run { from: at, len: more + 1, clip, mesh }
            };
            at += run.len;
            match self.runs.last_mut() {
                Some(r) if r.from + r.len == run.from && r.clip == run.clip && r.mesh.texture_id == run.mesh.texture_id => {
                    r.len += run.len;
                    r.mesh.append(run.mesh);
                }
                _ => self.runs.push(run),
            }
        }

        let (mut shapes, mut runs, mut at) = (Vec::new(), self.runs.iter().peekable(), 0);
        while let Some(o) = old.get_mut(at) {
            if let Some(r) = runs.next_if(|r| r.from == at) {
                if !r.mesh.is_empty() {
                    shapes.push((r.clip, Shape::Mesh(r.mesh.clone())));
                }
                at += r.len;
            } else {
                let large = matches!(&o.shape.shape, Shape::Mesh(m) if m.indices.len() > 3 * LARGE);
                shapes.push((o.clip, if large { std::mem::replace(&mut o.shape.shape, Shape::Noop) } else { o.shape.shape.clone() }));
                at += 1;
            }
        }
        // egui adds all shapes with the same limits to the first of them. With room for them from the beginning it need not move them to a
        // larger place again and again.
        for group in shapes.chunk_by_mut(|a, b| a.0 == b.0 && a.1.texture_id() == b.1.texture_id()) {
            let (first, rest) = group.split_at_mut(1);
            if let Shape::Mesh(m) = &mut first[0].1 {
                let room = rest.iter().map(|s| if let Shape::Mesh(m) = &s.1 { [m.vertices.len(), m.indices.len()] } else { [50, 200] });
                let [corners, indices] = room.fold([0, 0], |a, b| [a[0] + b[0], a[1] + b[1]]);
                m.vertices.reserve(corners);
                m.indices.reserve(indices);
            }
        }
        let mut list = PaintList::default();
        for (clip, s) in shapes {
            list.add(clip, s);
        }
        self.old = old;
        list
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{self, Align2, Color32, FontId, RawInput, Stroke, pos2, vec2};

    /// All corners of all triangles in the order in which they are drawn, and what limits them.
    fn corners(ctx: &Context, shapes: Vec<ClippedShape>) -> Vec<([f32; 4], Color32, Option<Rect>)> {
        let (all, whole) = (ctx.tessellate(shapes, 1.0), ctx.screen_rect());
        all.into_iter().flat_map(|p| {
            let Primitive::Mesh(m) = p.primitive else { unreachable!() };
            m.indices.iter().map(|i| {
                let v = m.vertices[*i as usize];
                // A limit that does nothing may be left out.
                let cut = !p.clip_rect.contains_rect(m.calc_bounds()) && p.clip_rect != whole;
                ([v.pos.x, v.pos.y, v.uv.x, v.uv.y], v.color, cut.then_some(p.clip_rect))
            }).collect::<Vec<_>>()
        }).collect()
    }

    /// Something of everything, in the picture with this number.
    fn draw(ctx: &Context, n: usize) {
        egui::CentralPanel::default().show(ctx, |ui| {
            let p = ui.painter();
            let part = Rect::from_min_size(pos2(20.0, 20.0), vec2(100.0, 50.0));
            for i in 0..30 {
                let at = pos2(10.0 + i as f32 * 9.0, 30.0);
                p.rect(Rect::from_min_size(at, vec2(7.0, 20.0)), 3.0, Color32::RED, Stroke::new(1.0_f32, Color32::WHITE));
                // Some letters are cut off at the edge.
                p.with_clip_rect(part).text(at, Align2::LEFT_CENTER, format!("Voice {i}"), FontId::proportional(12.0), Color32::GREEN);
                // One of them moves always, one now and then, and one is there only sometimes.
                p.circle_filled(at + vec2(0.0, if i == 7 { n as f32 } else if i == 12 { (n / 20) as f32 } else { 0.0 }), 4.0, Color32::BLUE);
                if i == 20 && n / 15 % 2 == 0 {
                    p.add(Shape::line((0..9).map(|k| pos2(k as f32 * 20.0, 90.0 + (k * k % 7) as f32)).collect(), Stroke::new(3.0_f32, Color32::GOLD)));
                }
            }
            // Later it takes more room in the picture with all letters, and they all lie elsewhere in it.
            if n > 60 {
                p.text(pos2(10.0, 100.0), Align2::LEFT_TOP, (33..=126u8).map(char::from).collect::<String>(), FontId::proportional((n / 4 * 4) as f32), Color32::WHITE);
            }
        });
    }

    #[test]
    fn the_window_looks_the_same_when_what_stands_still_is_kept() {
        let [plain, kept] = [(); 2].map(|()| Context::default());
        let (mut still, mut parts) = (Still::default(), Vec::new());
        for n in 0..120 {
            let input = RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(300.0, 200.0))), time: Some(n as f64), ..RawInput::default() };
            let before = plain.run(input.clone(), |ctx| draw(ctx, n)).shapes;
            let after = kept.run(input, |ctx| {
                draw(ctx, n);
                still.keep(ctx);
            }).shapes;
            parts.push((before.len(), after.len()));
            let (before, after) = (corners(&plain, before), corners(&kept, after));
            let other = before.iter().zip(&after).position(|(a, b)| a != b);
            assert!(before.len() == after.len() && other.is_none(), "picture {n}: {} and {} corners, {other:?}", before.len(), after.len());
        }
        assert!(parts[2].1 == parts[2].0 && parts[14].1 * 2 < parts[14].0, "{parts:?}");
    }
}
