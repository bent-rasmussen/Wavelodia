//! Lines with hundreds of points, as triangles. They come out as egui would make them, but much faster: these are the lines
//! that change in every picture, and they took longer than all the rest of the window.
use eframe::egui::epaint::{Vertex, WHITE_UV};
use eframe::egui::{Color32, Mesh, Painter, Pos2, Shape, Stroke, Vec2};

/// What is left out of a line is no farther beside it than this, in pixels.
const OFF: f32 = 0.03;

/// Draws a line once for each stroke, the first one lowest.
pub fn draw(p: &Painter, points: impl Iterator<Item = Pos2>, strokes: &[Stroke]) {
    let (pixel, soft) = (p.ctx().pixels_per_point().recip(), p.ctx().options(|o| o.tessellation_options.feathering_size_in_pixels));
    p.add(Shape::Mesh(triangles(&fewer(points, OFF * pixel), strokes, soft * pixel)));
}

/// The same line with fewer points. What is left out was no farther than `off` beside it. A line of sound has many points that lie nearly
/// in a row.
fn fewer(points: impl Iterator<Item = Pos2>, off: f32) -> Vec<Pos2> {
    let cross = |a: Vec2, b: Vec2| a.x * b.y - a.y * b.x;
    let mut kept: Vec<Pos2> = Vec::new();
    // The last one that was left out, how far away it is, and between which two directions the line may go on past it.
    let mut last: Option<(Pos2, f32, [Vec2; 2])> = None;
    for p in points {
        // All directions that pass close by this one. If it lies too near, that is all there are.
        let seen = |from: Pos2| {
            let (to, far) = (p - from, p.distance(from));
            let side = to.rot90() * (off / far.max(1e-9));
            (far > off).then_some((p, far, [to + side, to - side]))
        };
        let Some(from) = kept.last().copied() else {
            kept.push(p);
            continue;
        };
        last = match (last, seen(from)) {
            (None, new) => new,
            (Some((_, before, [a, b])), Some((_, far, [c, d]))) if far >= before && cross(a, p - from) >= 0.0 && cross(p - from, b) >= 0.0 => {
                Some((p, far, [if cross(a, c) > 0.0 { c } else { a }, if cross(d, b) > 0.0 { d } else { b }]))
            }
            (Some((end, ..)), _) => {
                kept.push(end);
                seen(end)
            }
        };
    }
    kept.extend(last.map(|l| l.0));
    kept
}

/// The edges of the line are as `soft` as those of all else.
fn triangles(points: &[Pos2], strokes: &[Stroke], soft: f32) -> Mesh {
    let mut m = Mesh::default();
    if points.len() < 2 {
        return m;
    }
    let path = path(points);
    m.reserve_vertices(path.len() * 4 * strokes.len());
    m.reserve_triangles((path.len() * 6 + 4) * strokes.len());
    let none = Color32::TRANSPARENT;
    for Stroke { width, color } in strokes {
        if *width <= soft {
            beside(&mut m, &path, [(soft, none), (0.0, color.gamma_multiply(width / soft)), (-soft, none)]);
            continue;
        }
        let (inner, outer) = ((width - soft) * 0.5, (width + soft) * 0.5);
        // The ends of it are soft too.
        let end = |m: &mut Mesh, at: usize, out: Vec2| {
            m.vertices[at].pos += out;
            m.vertices[at + 3].pos += out;
        };
        let first = m.vertices.len();
        let cap = |at: usize| [0, 1, 2, 0, 2, 3].map(|i| (at + i) as u32);
        m.indices.extend(cap(first));
        beside(&mut m, &path, [(outer, none), (inner, *color), (-inner, *color), (-outer, none)]);
        let last = m.vertices.len() - 4;
        m.indices.extend(cap(last));
        end(&mut m, first, path[0].1.rot90() * soft);
        end(&mut m, last, -path[path.len() - 1].1.rot90() * soft);
    }
    m
}

/// Edges that run so far beside the path, and what is between them.
fn beside<const N: usize>(m: &mut Mesh, path: &[(Pos2, Vec2)], edges: [(f32, Color32); N]) {
    // To make the room first and then fill it takes half as long as to add one after the other.
    let (first, before) = (m.vertices.len(), m.indices.len());
    m.vertices.resize(first + path.len() * N, Vertex::default());
    m.indices.resize(before + (path.len() - 1) * (N - 1) * 6, 0);
    for (corners, (at, beside)) in m.vertices[first..].chunks_exact_mut(N).zip(path) {
        for (corner, (far, color)) in corners.iter_mut().zip(edges) {
            *corner = Vertex { pos: *at + *beside * far, uv: WHITE_UV, color };
        }
    }
    for (i, two) in m.indices[before..].chunks_exact_mut(6).enumerate() {
        // Each step has one pair less than there are edges.
        let a = (first + i + i / (N - 1)) as u32;
        let b = a + N as u32;
        two.copy_from_slice(&[a, a + 1, b, a + 1, b, b + 1]);
    }
}

/// The points, and at each of them the direction beside the line. A sharp corner is cut off and has two.
fn path(points: &[Pos2]) -> Vec<(Pos2, Vec2)> {
    let mut path = Vec::with_capacity(points.len() * 2);
    let next = |i: usize| (points[i + 1] - points[i]).normalized().rot90();
    let mut before = next(0);
    path.push((points[0], before));
    for i in 1..points.len() - 1 {
        let after = next(i);
        let middle = (before + after) / 2.0;
        if middle.length_sq() < 0.5 {
            let middle = middle.normalized();
            path.extend([before, after].map(|n| (n + middle) / 2.0).map(|n| (points[i], n / n.length_sq())));
        } else {
            path.push((points[i], middle / middle.length_sq()));
        }
        before = after;
    }
    path.push((points[points.len() - 1], before));
    path
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::epaint::{ClippedShape, Primitive};
    use eframe::egui::{Context, RawInput, Rect, pos2, vec2};

    /// A sound with a little of everything in it.
    fn sound(i: usize) -> f32 {
        let t = i as f32 / 48_000.0;
        (t * 700.0).sin() * 0.5 + (t * 9000.0).sin() * 0.1 + if i / 900 % 2 == 0 { 0.2 } else { -0.2 }
    }

    /// As it is drawn in the picture of a voice, and one that turns back in its own track, as in the picture of the stereo sound.
    fn lines() -> [Vec<Pos2>; 2] {
        [(0..480).map(|i| pos2(i as f32 * 0.4, sound(i * 2) * 40.0)).collect(), (0..1500).map(|i| pos2(sound(i) * 50.0, sound(i) * 50.0 + sound(i + 7) * 3.0)).collect()]
    }

    #[test]
    fn the_triangles_are_those_that_egui_makes() {
        for scale in [1.0, 1.5] {
            let ctx = Context::default();
            let screen = Rect::from_min_size(pos2(-1000.0, -1000.0), vec2(2000.0, 2000.0));
            let input = RawInput { screen_rect: Some(screen), viewports: std::iter::once((eframe::egui::ViewportId::ROOT, eframe::egui::ViewportInfo { native_pixels_per_point: Some(scale), ..Default::default() })).collect(), ..RawInput::default() };
            let _ = ctx.run(input, |_| {});
            assert_eq!(ctx.pixels_per_point(), scale);
            let sharp = vec![pos2(0.0, 0.0), pos2(10.0, 0.0), pos2(1.0, 1.0), pos2(9.0, 3.0)];
            for points in lines().into_iter().chain([sharp.clone(), sharp[..2].to_vec()]) {
                let strokes = [(4.0_f32, Color32::from_rgb(200, 100, 0).gamma_multiply(0.13)), (1.5, Color32::GOLD), (1.0, Color32::RED), (0.5, Color32::GREEN)].map(Stroke::from);
                let ours = triangles(&points, &strokes, 1.0 / scale);
                let theirs = ctx.tessellate(strokes.map(|s| ClippedShape { clip_rect: screen, shape: Shape::line(points.clone(), s) }).to_vec(), scale);
                let [Primitive::Mesh(theirs)] = &theirs.iter().map(|p| p.primitive.clone()).collect::<Vec<_>>()[..] else { unreachable!() };
                assert!(ours.indices == theirs.indices && ours.vertices.len() == theirs.vertices.len());
                assert!(ours.vertices.iter().zip(&theirs.vertices).all(|(a, b)| a.pos.distance(b.pos) < 1e-3 && a.color == b.color));
            }
        }
    }

    #[test]
    fn a_line_with_fewer_points_is_the_same_line() {
        // How far a point is from a line.
        let away = |p: Pos2, line: &[Pos2]| line.windows(2).map(|w| {
            let along = w[1] - w[0];
            p.distance(w[0] + along * ((p - w[0]).dot(along) / along.length_sq()).clamp(0.0, 1.0))
        }).fold(f32::MAX, f32::min);
        for (line, most) in lines().into_iter().zip([400, 1000]) {
            let less = fewer(line.iter().copied(), 0.03);
            assert!(less.len() < most && (less[0], less.last()) == (line[0], line.last()), "{}", less.len());
            assert!(line.iter().all(|p| away(*p, &less) < 0.04) && less.iter().all(|p| line.contains(p)));
        }
        let flat = fewer((0..480).map(|i| pos2(i as f32, 7.0)), 0.03);
        assert_eq!(flat, [pos2(0.0, 7.0), pos2(479.0, 7.0)]);
    }
}
