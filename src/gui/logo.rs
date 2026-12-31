//! The program's name and its mark, made for exactly as many pixels as they get. The name is drawn, so that every
//! straight edge meets a whole pixel.
use crate::oklch::rgb;
use crate::{colour, stone, theme};
use eframe::egui::{Color32, ColorImage, Painter, Rect, TextureHandle, TextureOptions, pos2, vec2};

/// The clef on its wave as it is in the taskbar, and the same with threads for where there is more room.
const ICON: &[u8] = include_bytes!("../../packaging/wavelodia.png");
const MARK: &[u8] = include_bytes!("../../packaging/mark.png");
/// How wide the mark is for its height.
pub const WIDE: f32 = 640.0 / 376.0;

/// Something to be shown, and how it was last drawn.
pub struct Picture {
    make: fn([usize; 2]) -> ColorImage,
    drawn: Option<TextureHandle>,
    /// Whether it has no colours of its own, and is as dark as letters on a light ground.
    letters: bool,
}

impl Picture {
    pub fn icon() -> Self {
        Self { make: |size| fitted(ICON, size), drawn: None, letters: false }
    }

    pub fn mark() -> Self {
        Self { make: |size| fitted(MARK, size), drawn: None, letters: false }
    }

    pub fn name() -> Self {
        Self { make: |size| ColorImage::from_rgba_unmultiplied(size, &name(size[0], size[1])), drawn: None, letters: true }
    }

    /// Drawn anew when the size changes, or when the window moves to a screen with other pixels.
    pub fn show(&mut self, p: &Painter, r: Rect) {
        let dots = p.ctx().pixels_per_point();
        let size = [r.width(), r.height()].map(|v| (v * dots).round().max(1.0) as usize);
        if self.drawn.as_ref().is_none_or(|t| t.size() != size) {
            self.drawn = Some(p.ctx().load_texture("logo", (self.make)(size), TextureOptions::NEAREST));
        }
        if let Some(t) = &self.drawn {
            let at = pos2((r.left() * dots).round(), (r.top() * dots).round()) / dots;
            if self.letters && stone::on() {
                // They are cut into the stone, and the light falls on their lower edge.
                p.image(t.id(), Rect::from_min_size(at + vec2(0.0, 1.0), vec2(size[0] as f32, size[1] as f32) / dots), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), colour::oklch(0.99, 0.015, 90.0));
            }
            p.image(t.id(), Rect::from_min_size(at, vec2(size[0] as f32, size[1] as f32) / dots), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), if self.letters && theme::light() { colour::text() } else { Color32::WHITE });
        }
    }
}

fn fitted(png: &[u8], to: [usize; 2]) -> ColorImage {
    // They are part of the program, and a test opens them.
    let Ok(i) = eframe::icon_data::from_png_bytes(png) else { return ColorImage::new(to, Color32::TRANSPARENT) };
    ColorImage::from_rgba_premultiplied(to, &fit(&i.rgba, [i.width as usize, i.height as usize], to))
}

/// A picture in another size. It goes in as colour beside alpha, and comes out with alpha multiplied in.
fn fit(rgba: &[u8], from: [usize; 2], to: [usize; 2]) -> Vec<u8> {
    let first: Vec<_> = rgba.chunks_exact(4).map(|p| {
        let a = f32::from(p[3]) / 255.0;
        [f32::from(p[0]) * a, f32::from(p[1]) * a, f32::from(p[2]) * a, f32::from(p[3])]
    }).collect();
    let all = squeeze(&squeeze(&first, from[0], to[0]), from[1], to[1]);
    all.iter().flat_map(|p| {
        let a = p[3].clamp(0.0, 255.0);
        [p[0].clamp(0.0, a), p[1].clamp(0.0, a), p[2].clamp(0.0, a), a].map(|v| v.round() as u8)
    }).collect()
}

/// Makes every row `to` pixels long, by cubic interpolation over as many of the old ones as go into a new one, and
/// swaps rows and columns.
fn squeeze(pixels: &[[f32; 4]], wide: usize, to: usize) -> Vec<[f32; 4]> {
    let scale = wide as f32 / to as f32;
    let reach = scale.max(1.0);
    let cubic = |x: f32| match x.abs() {
        x if x < 1.0 => (1.5 * x - 2.5) * x * x + 1.0,
        x if x < 2.0 => ((2.5 - 0.5 * x) * x - 4.0) * x + 2.0,
        _ => 0.0,
    };
    (0..to).flat_map(|n| {
        let middle = (n as f32 + 0.5) * scale - 0.5;
        let near: Vec<(usize, f32)> = ((middle - 2.0 * reach).ceil().max(0.0) as usize..wide).map(|i| (i, (i as f32 - middle) / reach)).take_while(|&(_, d)| d < 2.0).map(|(i, d)| (i, cubic(d))).collect();
        let sum: f32 = near.iter().map(|w| w.1).sum();
        pixels.chunks_exact(wide).map(move |row| {
            let mut out = [0.0; 4];
            for &(i, w) in &near {
                out.iter_mut().zip(row[i]).for_each(|(o, v)| *o += v * w / sum);
            }
            out
        }).collect::<Vec<_>>()
    }).collect()
}

type Point = [f64; 2];

/// The corners of a line `thick` wide along a path of absolute M, L, H, V, C and Z, written as in SVG with a space
/// between everything. Its ends are cut off square.
fn stroke(path: &str, thick: f64, into: &mut Vec<Vec<Point>>) {
    let mut words = path.split_whitespace().peekable();
    let (mut lines, mut closed): (Vec<Vec<Point>>, Vec<bool>) = Default::default();
    while let Some(command) = words.next() {
        let mut number = || words.next().and_then(|w| w.parse::<f64>().ok()).expect("a number");
        if command == "M" {
            lines.push(vec![[number(), number()]]);
            closed.push(false);
            continue;
        }
        let line = lines.last_mut().expect("M first");
        let at = line[line.len() - 1];
        match command {
            "L" => line.push([number(), number()]),
            "H" => line.push([number(), at[1]]),
            "V" => line.push([at[0], number()]),
            "C" => {
                let p = [at, [number(), number()], [number(), number()], [number(), number()]];
                line.extend((1..=24).map(|i| {
                    let t = f64::from(i) / 24.0;
                    let u = 1.0 - t;
                    [0, 1].map(|k| u * u * u * p[0][k] + 3.0 * u * u * t * p[1][k] + 3.0 * u * t * t * p[2][k] + t * t * t * p[3][k])
                }));
            }
            "Z" => *closed.last_mut().expect("M first") = true,
            other => panic!("{other} in a path"),
        }
    }
    for (mut line, closed) in lines.into_iter().zip(closed) {
        line.dedup_by(|a, b| (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-6);
        if closed && (line[0][0] - line[line.len() - 1][0]).hypot(line[0][1] - line[line.len() - 1][1]) < 1e-6 {
            line.pop();
        }
        let n = line.len();
        // Straight out from the line between two points.
        let out = |a: Point, b: Point| {
            let long = (b[0] - a[0]).hypot(b[1] - a[1]);
            [(b[1] - a[1]) / long, (a[0] - b[0]) / long]
        };
        let side = |sign: f64| -> Vec<Point> {
            (0..n).map(|i| {
                let before = (closed || i > 0).then(|| out(line[(i + n - 1) % n], line[i]));
                let after = (closed || i + 1 < n).then(|| out(line[i], line[(i + 1) % n]));
                let (a, b) = (before.or(after).unwrap_or_default(), after.or(before).unwrap_or_default());
                let far = sign * thick / 2.0 / (1.0 + a[0] * b[0] + a[1] * b[1]);
                [line[i][0] + (a[0] + b[0]) * far, line[i][1] + (a[1] + b[1]) * far]
            }).collect()
        };
        // All go the same way round, so that where two lines cross they add up. The hole of a ring goes the other way.
        let area = |p: &[Point]| (0..p.len()).map(|i| { let (a, b) = (p[i], p[(i + 1) % p.len()]); a[0] * b[1] - a[1] * b[0] }).sum::<f64>();
        let (mut one, mut two) = (side(1.0), side(-1.0));
        if closed {
            let hole = if area(&one).abs() < area(&two).abs() { &mut one } else { &mut two };
            hole.reverse();
            if area(&one) + area(&two) < 0.0 {
                one.reverse();
                two.reverse();
            }
            into.extend([one, two]);
        } else {
            two.reverse();
            one.append(&mut two);
            if area(&one) < 0.0 {
                one.reverse();
            }
            into.push(one);
        }
    }
}

/// How much of each pixel the outlines cover.
fn cover(width: usize, height: usize, outlines: &[Vec<Point>]) -> Vec<f64> {
    const FINE: usize = 16;
    let mut all = vec![0.0; width * height];
    for row in 0..height * FINE {
        let y = (row as f64 + 0.5) / FINE as f64;
        let mut met: Vec<(f64, i32)> = Vec::new();
        for p in outlines {
            for (a, b) in p.iter().zip(p.iter().cycle().skip(1)) {
                if (a[1] <= y) != (b[1] <= y) {
                    met.push((a[0] + (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]), if a[1] < b[1] { 1 } else { -1 }));
                }
            }
        }
        met.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut inside = 0;
        for pair in met.windows(2) {
            inside += pair[0].1;
            if inside == 0 {
                continue;
            }
            let (from, to) = (pair[0].0.clamp(0.0, width as f64), pair[1].0.clamp(0.0, width as f64));
            for x in from as usize..(to.ceil() as usize).min(width) {
                all[row / FINE * width + x] += (to.min(x as f64 + 1.0) - from.max(x as f64)).max(0.0) / FINE as f64;
            }
        }
    }
    all
}

/// So that shapes that cross each other add up.
fn same_way(mut p: Vec<Point>) -> Vec<Point> {
    if (0..p.len()).map(|i| { let (a, b) = (p[i], p[(i + 1) % p.len()]); a[0] * b[1] - a[1] * b[0] }).sum::<f64>() < 0.0 {
        p.reverse();
    }
    p
}

/// The letters were drawn this tall, and their lines this thick.
const TALL: f64 = 132.0;
const THICK: f64 = 26.0;
/// Each letter's left side and width.
const LETTERS: [(char, f64, f64); 9] =
    [('W', 0.0, 218.0), ('A', 213.0, 165.0), ('V', 363.0, 160.0), ('E', 533.0, 128.0), ('L', 685.0, 118.0), ('O', 818.0, 150.0), ('D', 991.0, 142.0), ('I', 1156.0, 27.0), ('A', 1201.0, 165.0)];
const NAME: f64 = 1366.0;

/// How thick the lines are, and where each letter begins and ends, all in whole pixels.
fn places(width: usize, height: usize) -> (f64, [(char, f64, f64); 9]) {
    let thick = (THICK / TALL * height as f64).round().max(1.0);
    let scale = width as f64 / NAME;
    (thick, LETTERS.map(|(letter, left, wide)| {
        let from = (left * scale).round();
        (letter, from, if letter == 'I' { from + thick } else { ((left + wide) * scale).round() })
    }))
}

/// WAVELODIA in capitals, `width` by `height` pixels: red, green, blue and alpha of each, not multiplied together.
fn name(width: usize, height: usize) -> Vec<u8> {
    let (thick, letters) = places(width, height);
    let half = thick / 2.0;
    let tall = height as f64;
    // Lines along a letter's sides stay there, and what lies between is spread out evenly.
    let to = |v: f64, drawn: f64, wide: f64| {
        let edge = THICK / 2.0;
        if v <= edge {
            v / edge * half
        } else if v >= drawn - edge {
            wide - (drawn - v) / edge * half
        } else {
            half + (v - edge) / (drawn - THICK) * (wide - thick)
        }
    };
    let mut shapes = Vec::new();
    for ((letter, from, till), (_, _, drawn)) in letters.into_iter().zip(LETTERS) {
        let wide = till - from;
        let path = match letter {
            'W' => "M 10.5 -10 L 45 105 C 51 125 55 125 63 105 L 100 27 C 107 7 111 7 118 27 L 155 105 C 163 125 167 125 173 105 L 207.5 -10",
            'A' => "M 9 142 L 73 27 C 81 7 84 7 92 27 L 156 142",
            'V' => "M 7.5 -10 L 70 105 C 78 125 82 125 90 105 L 152.5 -10",
            'E' => "M 128 13 H 48 C 23 13 13 23 13 45 V 87 C 13 109 23 119 48 119 H 128",
            'L' => "M 13 0 V 87 C 13 109 23 119 45 119 H 118",
            'O' => "M 13 55 C 13 23 23 13 57 13 H 93 C 127 13 137 23 137 55 V 77 C 137 109 127 119 93 119 H 57 C 23 119 13 109 13 77 Z",
            'D' => "M 0 13 H 85 C 119 13 129 23 129 55 V 77 C 129 109 119 119 85 119 H 13 V 50",
            _ => "M 13.5 0 V 132",
        };
        // H and V have one number, all others two and two.
        let (mut upright, mut out) = (false, String::new());
        for word in path.split(' ') {
            match word.parse::<f64>() {
                Ok(v) => {
                    out += &(if upright { to(v, TALL, tall) } else { to(v, drawn, wide) }).to_string();
                    upright = !upright;
                }
                Err(_) => {
                    upright = word == "V";
                    out += word;
                }
            }
            out.push(' ');
        }
        let mut letter_shapes = Vec::new();
        stroke(&out, thick, &mut letter_shapes);
        // The bars in the middle lie on whole pixels too.
        let y = |v: f64| to(v, TALL, tall);
        match letter {
            'E' => {
                let top = (y(66.0) - half).round();
                letter_shapes.push(same_way(vec![[half, top], [wide * 0.98, top], [wide * 0.98, top + thick], [half, top + thick]]));
            }
            'A' => {
                let top = (y(93.0) - half).round();
                let x = |v: f64| to(v, drawn, wide);
                letter_shapes.push(same_way(vec![[x(76.0), top], [x(124.0), top], [x(138.0), top + thick], [x(62.0), top + thick]]));
            }
            _ => {}
        }
        shapes.extend(letter_shapes.into_iter().map(|s| s.into_iter().map(|p| [p[0] + from, p[1]]).collect()));
    }
    let [r, g, b] = rgb(0.97, 0.004, 265.0);
    cover(width, height, &shapes).into_iter().flat_map(|ink| [r, g, b, (ink.min(1.0) * 255.0).round() as u8]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// In the header at 100, 125, 150, 175, 200, 250 and 300 %, and about twice that wide beside it.
    const SIZES: [(usize, usize); 13] =
        [(150, 15), (188, 19), (225, 23), (263, 26), (300, 30), (375, 38), (450, 45), (260, 26), (325, 33), (390, 39), (455, 46), (520, 52), (780, 78)];

    #[test]
    fn the_name_fills_its_width_and_height() {
        for (width, height) in SIZES {
            let p = name(width, height);
            let inked = |x: usize, y: usize| p[(y * width + x) * 4 + 3] > 60;
            assert!([0, width - 1].iter().all(|&x| (0..height).any(|y| inked(x, y))), "{width} by {height}");
            assert!([0, height - 1].iter().all(|&y| (0..width).any(|x| inked(x, y))), "{width} by {height}");
        }
    }

    /// E, L, O, D and I stand on whole pixels at every size, and no letter runs into the next.
    #[test]
    fn upright_lines_are_sharp() {
        for (width, height) in SIZES {
            let p = name(width, height);
            let (thick, letters) = places(width, height);
            // In the middle the sides of O and D are straight, and E has its bar.
            let y = height / 2;
            for (letter, from, till) in letters.into_iter().filter(|l| "ELODI".contains(l.0)) {
                let (from, thick) = (from as usize, thick as usize);
                let ink: Vec<u8> = (from - 1..=from + thick).map(|x| p[(y * width + x) * 4 + 3]).collect();
                assert!(ink[0] == 0 && ink[1..=thick].iter().all(|&a| a == 255), "{letter}, {width} by {height}: {ink:?}");
                assert!(ink[thick + 1] == 0 || letter == 'E', "{letter}, {width} by {height}: {ink:?}");
                assert!(till as usize <= width);
            }
        }
    }

    #[test]
    fn a_smaller_mark_keeps_its_place_and_colours() {
        for (png, wide) in [(ICON, 1.0), (MARK, WIDE)] {
            for height in [41, 63, 95, 189] {
                let size = [(height as f32 * wide).round() as usize, height];
                let i = fitted(png, size);
                assert_eq!(i.size, size);
                // Clear in the corners, orange on the left and violet on the right.
                assert!([i[(0, 0)], i[(size[0] - 1, height - 1)]].iter().all(|c| c.a() < 8));
                let side = |from: usize, to: usize| (0..height).flat_map(|y| (from..to).map(move |x| (x, y))).fold([0u32; 3], |s, at| {
                    let c = i[at];
                    [s[0] + u32::from(c.r()), s[1] + u32::from(c.g()), s[2] + u32::from(c.b())]
                });
                let (left, right) = (side(0, size[0] / 3), side(size[0] * 2 / 3, size[0]));
                assert!(left[0] > left[2] * 2 && right[2] > right[1] * 2, "{left:?} {right:?}");
            }
        }
        // Nothing changes when there is nothing to change.
        let p: Vec<u8> = (0..5 * 4).flat_map(|i| [i * 9, 200 - i, i, 255]).collect();
        assert_eq!(fit(&p, [5, 4], [5, 4]), p);
        assert_eq!(fit(&[70, 80, 90, 255].repeat(48), [8, 6], [3, 2]), [70, 80, 90, 255].repeat(6));
    }

    /// Windows picks the picture of the right size for each place, and must not have to scale one.
    #[test]
    fn the_icon_has_every_size() {
        let file = include_bytes!("../../packaging/wavelodia.ico");
        let number = |at: usize, bytes: usize| (0..bytes).fold(0, |n, i| n | usize::from(file[at + i]) << (8 * i));
        let mut end = 6 + 16 * number(4, 2);
        for size in [16, 20, 24, 28, 30, 32, 36, 40, 42, 48, 56, 60, 64, 72, 80, 96, 256] {
            let at = (0..number(4, 2)).map(|i| 6 + 16 * i).find(|&at| number(at, 1) == size % 256 && number(at + 1, 1) == size % 256).unwrap_or_else(|| panic!("{size}"));
            assert_eq!((number(at + 6, 2), number(at + 12, 4)), (32, end), "{size}");
            if size < 256 {
                assert_eq!([number(end, 4), number(end + 4, 4), number(end + 8, 4)], [40, size, 2 * size]);
                assert_eq!(number(at + 8, 4), 40 + 4 * size * size + size.div_ceil(32) * 4 * size);
            }
            end += number(at + 8, 4);
        }
        assert_eq!(end, file.len());
    }
}
