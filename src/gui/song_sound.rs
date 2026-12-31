//! The page about how a whole song measures, played in each of the three ways. It tells what is different and never which is better.
use crate::dots::{Floor, Heights};
use crate::portraits::Found;
use crate::song_window::{GAP, INSIDE, View, floor, line, named, wide};
use crate::theme::Plates as _;
use crate::{clock, colour, text, theme, widgets};
use eframe::egui::{Align, Color32, Painter, Pos2, Rect, Sense, Shape, Stroke, Ui, pos2, vec2};
use wavelodia::engine::Mode;
use wavelodia::engine::loudness::STEP;
use wavelodia::engine::portrait::{DEEPEST, Glimpse, HIGHEST, PLACES, Portrait, frequency};

/// In the order in which they are measured, and with that in `View::curves`.
pub const MODES: [Mode; 3] = [Mode::Original, Mode::Enhanced, Mode::Clean];
/// In the order in which one reads them: as places in the one above.
const READ: [usize; 3] = [0, 2, 1];
const FOOT: f32 = 24.0;
const SMALL: f32 = 10.5;

type Ready<'a> = [Option<&'a Portrait>; 3];

/// Where something is drawn, and what its edges stand for: from the left to the right, and from below to above.
#[derive(Clone, Copy)]
struct Plot {
    r: Rect,
    across: [f64; 2],
    up: [f32; 2],
    /// Equal steps of the ear from left to right, and not equal steps of the numbers.
    octaves: bool,
    /// Whether something lies below and above it. It is drawn at the edge then, and the number there says so.
    beyond: [bool; 2],
}

impl Plot {
    fn x(&self, v: f64) -> f32 {
        let [a, b] = self.across;
        let share = if self.octaves { (v / a).ln() / (b / a).ln() } else { (v - a) / (b - a).max(1e-9) };
        self.r.left() + self.r.width() * share.clamp(0.0, 1.0) as f32
    }

    fn y(&self, v: f32) -> f32 {
        self.r.bottom() - self.r.height() * ((v - self.up[0]) / (self.up[1] - self.up[0])).clamp(0.0, 1.0)
    }

    /// Knows what of this lies outside.
    fn holding<'a>(mut self, all: impl IntoIterator<Item = &'a f32>) -> Self {
        for v in all {
            self.beyond = [self.beyond[0] || *v < self.up[0] - 0.05, self.beyond[1] || *v > self.up[1] + 0.05];
        }
        self
    }

    /// A number to read, or that it lies outside.
    fn number(&self, v: f32) -> String {
        let [low, high] = self.up;
        if v < low - 0.05 { text::beyond(&text::whole(low, false), true) } else if v > high + 0.05 { text::beyond(&text::whole(high, false), false) } else { text::decibels(v) }
    }

    /// Lines at these heights and places, each with its number. A place without a name is only a line.
    fn grid(&self, p: &Painter, heights: &[f32], places: &[(f64, String)], ups: bool) {
        let ink = Stroke::new(1.0_f32, colour::shade(0.27, 0.02));
        for v in heights {
            p.hline(self.r.x_range(), self.y(*v), ink);
            let edge = (0..2).find(|i| self.beyond[*i] && *v == self.up[*i]);
            let name = text::whole(*v, ups);
            widgets::level(p, pos2(self.r.left() - 7.0, self.y(*v)), Align::Max, &edge.map_or(name.clone(), |i| text::beyond(&name, i == 0)), SMALL, colour::quiet());
        }
        for (v, name) in places {
            if ups || self.octaves {
                p.vline(self.x(*v), self.r.y_range(), ink);
            }
            // Those at the edges end there.
            let side = if self.x(*v) < self.r.left() + 4.0 { Align::Min } else if self.x(*v) > self.r.right() - 14.0 { Align::Max } else { Align::Center };
            widgets::level(p, pos2(self.x(*v), self.r.bottom() + 11.0), side, name, SMALL, colour::quiet());
        }
    }

    /// Where somebody points, if there is anything to tell.
    fn pointed(&self, ui: &Ui, name: &str, known: bool) -> Option<Pos2> {
        ui.interact(self.r, ui.id().with(name), Sense::hover()).hover_pos().filter(|_| known)
    }

    /// The numbers at one place, on the side where nobody points.
    fn tell(&self, p: &Painter, at: f32, head: &str, rows: &[(Color32, String, f32)]) {
        const LINE: f32 = 17.0;
        p.vline(at, self.r.y_range(), Stroke::new(1.0_f32, colour::quiet()));
        for (ink, _, y) in rows {
            p.circle(pos2(at, *y), 3.5, *ink, Stroke::new(1.5_f32, colour::card()));
        }
        // As wide as the widest that may stand here, so that it does not change while one moves along.
        let widest = rows.iter().map(|r| widgets::counted_width(p, &r.1, 12.0)).fold(widgets::counted_width(p, &text::decibels(-88.8), 12.0), f32::max);
        let size = vec2((widest + 24.0).max(widgets::counted_width(p, "88.8 kHz", 12.0)) + 18.0, 12.0 + LINE * (rows.len() + 1) as f32);
        let left = if at < self.r.center().x { self.r.right() - size.x - 6.0 } else { self.r.left() + 6.0 };
        let r = Rect::from_min_size(pos2(left, self.r.top() + 6.0), size);
        p.filled(r, 6.0, colour::panel());
        p.edged(r.shrink(0.5), 6.0, Stroke::new(1.0_f32, colour::line()));
        let y = |i: usize| r.top() + 6.0 + LINE * (i as f32 + 0.5);
        widgets::count(p, pos2(r.right() - 9.0, y(0)), head, 12.0, colour::quiet());
        for (i, (ink, words, _)) in rows.iter().enumerate() {
            dash(p, pos2(r.left() + 9.0, y(i + 1)), *ink);
            widgets::count(p, pos2(r.right() - 9.0, y(i + 1)), words, 12.0, colour::text());
        }
    }
}

/// Tells more about a picture to whoever points at its name.
fn explained(ui: &Ui, r: Rect, name: &str, hint: &str) {
    let long = wide(ui.painter(), name, 14.0);
    ui.interact(Rect::from_min_size(r.min, vec2(INSIDE + long + 6.0, 40.0)), ui.id().with(name), Sense::hover()).on_hover_text(hint);
}

/// What a curve looks like, before its name.
fn dash(p: &Painter, at: Pos2, ink: Color32) {
    p.rect_filled(Rect::from_min_size(at - vec2(0.0, 1.5), vec2(14.0, 3.0)), 1.5, ink);
}

/// The names of the curves in the line of the title, up to `right`. Those that are not measured yet are weaker.
fn legend(p: &Painter, right: Pos2, ready: &Ready, which: &[usize]) {
    let mut end = right.x;
    for i in which.iter().rev() {
        let known = ready[*i].is_some();
        let name = widgets::level(p, pos2(end, right.y), Align::Max, MODES[*i].title(), 12.5, colour::quiet().gamma_multiply(if known { 1.0 } else { 0.7 }));
        dash(p, pos2(name.left() - 21.0, right.y), shade(*i, known));
        end = name.left() - 21.0 - 15.0;
    }
}

fn shade(i: usize, known: bool) -> Color32 {
    colour::mode(MODES[i]).gamma_multiply(if known { 1.0 } else { 0.35 })
}

pub fn page(ui: &mut Ui, r: Rect, view: &View, floor: &mut Floor) {
    let ready: Ready = std::array::from_fn(|i| if let Found::All(Some(p)) = &view.curves[i] { Some(&**p) } else { None });
    let foot = r.with_min_y(r.bottom() - FOOT);
    let cards = r.with_max_y(foot.top() - 8.0);
    let upper = cards.with_max_y(cards.top() + ((cards.height() - GAP) * 0.607).round());
    let lower = cards.with_min_y(upper.bottom() + GAP);
    // The numbers need so much, and curves are glad of the rest.
    let split = r.right() - (r.width() * 0.4235).clamp(376.0, 460.0).round();
    spectrum(ui, upper.with_max_x(split - GAP), view, &ready, floor);
    numbers(ui, upper.with_min_x(split), &ready, view.curves.contains(&Found::All(None)));
    through(ui, lower.with_max_x(split - GAP), view, &ready, floor);
    width(ui, lower.with_min_x(split), view, &ready, floor);
    state(ui, foot, view);
}

/// Where the values of a curve are in its picture, as a share of its height from above, for the dots.
pub fn shares(v: impl Fn(usize) -> f32, up: [f32; 2]) -> Heights {
    std::array::from_fn(|i| ((up[1] - v(i)) / (up[1] - up[0])).clamp(0.0, 1.0))
}

/// From the middle of the first place in a spectrum to the middle of the last.
pub fn places(r: Rect) -> Rect {
    r.shrink2(vec2(r.width() / PLACES as f32 * 0.5, 0.0))
}

/// What is heard at the moment, below its strongest place.
pub fn heard(g: &Glimpse, down: f32) -> (Heights, usize) {
    let top = g.strength.iter().copied().fold(f32::MIN, f32::max);
    (shares(|i| g.strength.get(i).map_or(-down, |v| v - top), [-down, 0.0]), PLACES)
}

/// As much of a picture as can be seen of its curve.
pub fn part(p: &Painter, r: Rect, seen: f32) -> Painter {
    // A line may be a little over the edge, where nothing is hidden.
    p.with_clip_rect(if seen < 1.0 { r.expand(3.0).with_max_x(r.left() + r.width() * seen) } else { p.clip_rect() })
}

/// Says in a picture that some of the curves in `which` are still to come, and tells where: in the middle of it, or near its lower edge
/// if there is something in it already.
pub fn analyzing(p: &Painter, plot: Rect, curves: &[Found; 3], which: &[usize], empty: bool) -> Option<Rect> {
    if curves.contains(&Found::All(None)) || which.iter().all(|i| matches!(curves[*i], Found::All(_))) {
        return None;
    }
    let size = vec2(wide(p, text::ANALYZING, 13.0) + 20.0, 24.0);
    let y = if empty { plot.center().y } else { plot.bottom() - 8.0 - size.y * 0.5 };
    let r = Rect::from_center_size(pos2(plot.center().x, y).round(), size);
    p.filled(r, 6.0, colour::card());
    widgets::level(p, r.center(), Align::Center, text::ANALYZING, 13.0, colour::text());
    Some(r)
}

/// How far the measuring is, or how it was done.
fn state(ui: &Ui, r: Rect, view: &View) {
    // This lies on no plate.
    let _case = theme::on_case();
    let p = ui.painter();
    let (x, y) = (r.left() + 4.0, r.center().y + 3.0);
    let going = view.curves.iter().position(|c| !matches!(c, Found::All(_)));
    if view.curves.contains(&Found::All(None)) {
        line(p, pos2(x, y), text::NOTHING_HEARD, &[12.5], colour::quiet(), r.width() - 8.0);
        return;
    }
    let Some(i) = going else {
        p.circle_filled(pos2(x + 4.0, y), 4.0, colour::oklch(0.72, 0.13, 150.0));
        let room = r.width() - 26.0;
        line(p, pos2(x + 18.0, y), text::MEASURED, &[12.5], colour::quiet(), room);
        return;
    };
    let words = match view.curves[i] {
        Found::So(at) => text::measuring(MODES[i].title(), &clock(at.min(view.seconds)), &clock(view.seconds)),
        _ => text::MEASURE_SOON.to_owned(),
    };
    // One bar for all three of them.
    let bar = Rect::from_min_size(pos2(x, y - 1.5), vec2(120.0, 3.0));
    p.rect_filled(bar, 1.5, colour::well());
    let part = if let Found::So(at) = view.curves[i] { (at / view.seconds.max(1.0)).clamp(0.0, 1.0) as f32 } else { 0.0 };
    p.rect_filled(bar.with_max_x(bar.left() + bar.width() * (i as f32 + part) / MODES.len() as f32), 1.5, colour::accent());
    line(p, pos2(bar.right() + 14.0, y), &words, &[12.5], colour::quiet(), r.right() - bar.right() - 18.0);
}

fn hertz() -> [(f64, String); 5] {
    [(100.0, "100 Hz"), (300.0, ""), (1000.0, "1 kHz"), (3000.0, ""), (10_000.0, "10 kHz")].map(|(v, n)| (v, n.to_owned()))
}

/// The place nearest to where somebody points.
fn nearest(plot: &Plot, x: f32) -> usize {
    (0..PLACES).min_by(|a, b| (plot.x(frequency(*a)) - x).abs().total_cmp(&(plot.x(frequency(*b)) - x).abs())).unwrap_or(0)
}

fn spectrum(ui: &mut Ui, r: Rect, view: &View, ready: &Ready, dots: &mut Floor) {
    const STRIP: f32 = 42.0;
    named(ui, r, text::SPECTRUM, "");
    explained(ui, r, text::SPECTRUM, text::SPECTRUM_HINT);
    let p = ui.painter().clone();
    legend(&p, pos2(r.right() - INSIDE, r.top() + 22.0), ready, &READ);
    // Each is held against its own loudness, and the strongest place of all is nought.
    let heights: Vec<Vec<f32>> = ready.iter().map(|p| p.map_or(Vec::new(), |p| p.strength.iter().map(|s| s - p.level.loud).collect())).collect();
    let top = heights.iter().flatten().copied().fold(f32::MIN, f32::max);
    let heights: Vec<Vec<f32>> = heights.into_iter().map(|h| h.into_iter().map(|v| v - top).collect()).collect();
    let known = ready.iter().any(Option::is_some);
    let (down, step) = floor(if known { heights.iter().flatten().copied().fold(0.0, f32::min) } else { -24.0 });
    let (left, right) = (r.left() + INSIDE + 34.0, r.right() - INSIDE - 4.0);
    let strip = Plot { r: Rect::from_min_max(pos2(left, r.bottom() - 16.0 - STRIP), pos2(right, r.bottom() - 16.0)), across: [DEEPEST, HIGHEST], up: [-3.0, 3.0], octaves: true, beyond: [false; 2] };
    let plot = Plot { r: Rect::from_min_max(pos2(left, r.top() + 47.0), pos2(right, strip.r.top() - 48.0)), up: [-down as f32, 0.0], ..strip }.holding(heights.iter().flatten());
    plot.grid(&p, &(0..=down).step_by(step as usize).map(|v| -v as f32).collect::<Vec<_>>(), &hertz(), false);
    let seen = dots.dance(&p, places(plot.r), "spectrum", &READ, |i| shares(|n| heights[i][n], plot.up), |g| heard(g, down as f32));
    let at = plot.pointed(ui, "spectrum", known).or(strip.pointed(ui, "strip", known)).map(|c| nearest(&plot, c.x));
    for (i, h) in heights.iter().enumerate().filter(|h| !h.1.is_empty()) {
        let points: Vec<Pos2> = h.iter().enumerate().map(|(n, v)| pos2(plot.x(frequency(n)), plot.y(*v))).collect();
        part(&p, plot.r, seen[i]).add(Shape::line(points, Stroke::new(2.0_f32, colour::mode(MODES[i]))));
    }
    analyzing(&p, plot.r, &view.curves, &READ, !known && !dots.on);
    // What is above and what is below nought, place by place.
    let y = strip.r.top() - 17.0;
    let name = widgets::level(&p, pos2(r.left() + INSIDE, y), Align::Min, text::AGAINST, 12.5, colour::quiet());
    let [old, new, _] = &heights[..] else { return };
    // Where there is nothing, one is not stronger than the other: what is below the picture above counts as its lower edge.
    let apart: Vec<f32> = new.iter().zip(old).map(|(n, o)| n.max(plot.up[0]) - o.max(plot.up[0])).collect();
    let most = apart.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    let high = [3.0, 6.0, 12.0, 24.0].into_iter().find(|h| most <= *h).unwrap_or(72.0);
    let strip = Plot { up: [-high, high], ..strip };
    strip.grid(&p, &[high, 0.0, -high], &[], true);
    let both = matches!(view.curves[..2], [Found::All(_), Found::All(_)]);
    let seen = dots.dance(&p, places(strip.r), "strip", if both { &[1] } else { &[0, 1] }, |_| shares(|n| apart.get(n).copied().unwrap_or(0.0), strip.up), |_| ([0.5; PLACES], 0))[1];
    if dots.on && !both && !view.curves.contains(&Found::All(None)) {
        // It would cover too much of so low a picture.
        widgets::level(&p, pos2(right, y), Align::Max, text::ANALYZING, 12.5, colour::quiet());
    } else {
        analyzing(&p, strip.r, &view.curves, &[0, 1], true);
    }
    let wide = strip.r.width() / PLACES as f32;
    for (n, v) in apart.iter().enumerate() {
        let (x, a, b) = (strip.r.left() + wide * (n as f32 + 0.5), strip.y(v.max(0.0)), strip.y(v.min(0.0)));
        let ink = colour::accent().gamma_multiply(if Some(n) == at { 1.0 } else if *v > 0.0 { 0.85 } else { 0.5 });
        part(&p, strip.r, seen).rect_filled(Rect::from_min_max(pos2(x - wide * 0.36, a), pos2(x + wide * 0.36, b.max(a + 1.0))), 1.0, ink);
    }
    let Some(n) = at else { return };
    if let Some(v) = apart.get(n) {
        widgets::count(&p, pos2(right, y), &text::apart(*v), 12.5, colour::text());
    }
    // Above what the samples hold, Original has only what its steps add.
    if let Some(top) = view.false_above.filter(|top| frequency(n) > f64::from(*top) * 1000.0) {
        let words = text::false_above(top);
        let room = right - name.right() - widgets::counted_width(&p, &text::apart(-88.8), 12.5) - 28.0;
        line(&p, pos2(name.right() + 14.0, y), &words, &[12.5, 11.5], colour::quiet(), room);
    }
    let rows: Vec<_> = READ.iter().filter_map(|i| heights[*i].get(n).map(|v| (colour::mode(MODES[*i]), plot.number(*v), plot.y(*v)))).collect();
    plot.tell(&p, plot.x(frequency(n)), &text::at_frequency(frequency(n)), &rows);
}

fn numbers(ui: &mut Ui, r: Rect, ready: &Ready, silent: bool) {
    named(ui, r, text::IN_NUMBERS, "");
    let p = ui.painter().clone();
    let y = r.top() + 52.0;
    let mut ends = [0.0; 3];
    let mut x = r.right() - INSIDE;
    for i in READ.into_iter().rev() {
        ends[i] = x;
        let name = widgets::level(&p, pos2(x, y), Align::Max, MODES[i].title(), 12.5, colour::text());
        dash(&p, pos2(name.left() - 20.0, y), colour::mode(MODES[i]));
        x = name.left() - 20.0 - 14.0;
    }
    // The room is shared among the rows, and the words below them are left out before anything is pressed together.
    let first = y + 20.0;
    let note = p.layout(text::NO_MARKS.to_owned(), eframe::egui::FontId::proportional(12.0), colour::quiet(), r.width() - 2.0 * INSIDE);
    let room = r.bottom() - 12.0 - first;
    let with = room - note.size().y - 6.0;
    let (row, told) = if with >= 4.0 * 35.0 { (with / 4.0, true) } else { (room / 4.0, false) };
    let row = row.min(60.0);
    for (n, [name, unit, hint]) in text::NUMBERS.into_iter().enumerate() {
        let y = first + row * (n as f32 + 0.5);
        widgets::level(&p, pos2(r.left() + INSIDE, y - 8.0), Align::Min, name, 13.0, colour::text());
        widgets::level(&p, pos2(r.left() + INSIDE, y + 8.5), Align::Min, unit, 11.5, colour::quiet());
        for i in READ {
            let words = match ready[i] {
                None => if silent { "\u{2013}" } else { "\u{2026}" }.to_owned(),
                Some(p) => match n {
                    0 => text::decibels(p.level.loud),
                    1 => text::apart(p.level.peak),
                    2 => text::decibels(p.level.peak - p.level.loud),
                    _ => p.alike.map_or("\u{2013}".to_owned(), text::alike),
                },
            };
            widgets::level(&p, pos2(ends[i], y), Align::Max, &words, 15.0, if ready[i].is_some() { colour::text() } else { colour::quiet() });
        }
        ui.interact(Rect::from_x_y_ranges(r.x_range(), y - row * 0.5..=y + row * 0.5), ui.id().with(name), Sense::hover()).on_hover_text(hint);
    }
    if told {
        // Near to what it is about, also where there is room below.
        p.galley(pos2(r.left() + INSIDE, (first + 4.0 * row + 12.0).min(r.bottom() - 12.0 - note.size().y)), note, colour::quiet());
    }
}

/// Seconds from one name of a time to the next, so that there are not more than `most`.
fn times(long: f64, most: usize) -> f64 {
    let steps = [1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0, 600.0, 900.0, 1800.0, 3600.0, 7200.0];
    steps.into_iter().find(|s| long / s <= most as f64).unwrap_or(4.0 * 3600.0)
}

/// The scale for loudness between these two: where it ends below and above, and the step from one line to the next. Silence is not
/// followed all the way down, for that would press everything else together.
fn levels(low: f32, high: f32) -> [f32; 3] {
    let round = |step: f32| {
        let high = (high / step).ceil() * step;
        [((low / step).floor() * step).clamp(high - 40.0, high - 2.0 * step), high, step]
    };
    let fine = round(5.0);
    if fine[1] - fine[0] <= 20.0 { fine } else { round(10.0) }
}

/// Not more than so many numbers: each is the average power of as many as it takes, and stands in the middle of them.
fn fewer(all: &[f32], most: usize) -> Vec<(f64, f32)> {
    let each = all.len().div_ceil(most.max(1)).max(1);
    all.chunks(each).enumerate().map(|(i, c)| {
        let power = c.iter().map(|v| 10f64.powf(f64::from(*v) / 10.0)).sum::<f64>() / c.len() as f64;
        ((i * each) as f64 + (c.len() - 1) as f64 / 2.0, 10.0 * power.log10() as f32)
    }).collect()
}

fn through(ui: &mut Ui, r: Rect, view: &View, ready: &Ready, floor: &mut Floor) {
    const SHOWN: [usize; 2] = [0, 1];
    named(ui, r, text::THROUGH, "");
    explained(ui, r, text::THROUGH, text::THROUGH_HINT);
    let p = ui.painter().clone();
    legend(&p, pos2(r.right() - INSIDE, r.top() + 22.0), ready, &SHOWN);
    let curves: Vec<&[f32]> = SHOWN.iter().map(|i| ready[*i].map_or(&[][..], |p| &p.through)).collect();
    let known = curves.iter().any(|c| c.len() > 1);
    let (low, high) = curves.iter().copied().flatten().fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
    let [low, high] = if known { [low, high] } else { [-30.0, -10.0] };
    let [low, high, step] = levels(low, high);
    let long = curves.iter().map(|c| c.len().saturating_sub(1) as f64 * STEP).fold(0.0, f64::max).max(if known { 0.0 } else { view.seconds }).max(1.0);
    let plot = Plot { r: Rect::from_min_max(pos2(r.left() + INSIDE + 34.0, r.top() + 47.0), pos2(r.right() - INSIDE - 4.0, r.bottom() - 25.0)), across: [0.0, long], up: [low, high], octaves: false, beyond: [false; 2] }.holding(curves.iter().copied().flatten());
    let every = times(long, (plot.r.width() / 62.0) as usize);
    let names: Vec<(f64, String)> = (0..=(long / every) as usize).map(|i| (i as f64 * every, clock(i as f64 * every))).collect();
    plot.grid(&p, &(0..=((high - low) / step).round() as usize).map(|i| low + step * i as f32).collect::<Vec<_>>(), &names, false);
    // At equal steps through the song.
    let along = |c: &[f32], i: usize| c.get((i as f64 / (PLACES - 1) as f64 * long / STEP).round() as usize).copied();
    let seen = floor.dance(&p, plot.r, "through", &SHOWN, |i| shares(|n| along(curves[i], n).unwrap_or(low), plot.up), |g| {
        (shares(|n| along(&g.through, n).unwrap_or(low), plot.up), (0..PLACES).filter(|n| along(&g.through, *n).is_some()).count())
    });
    for (i, c) in SHOWN.iter().zip(&curves).filter(|c| c.1.len() > 1) {
        // They need not be equally long, for a room rings on after the last note.
        let points = fewer(c, plot.r.width() as usize).into_iter().map(|(at, v)| pos2(plot.x(at * STEP), plot.y(v))).collect();
        part(&p, plot.r, seen[*i]).add(Shape::line(points, Stroke::new(1.8_f32, colour::mode(MODES[*i]))));
    }
    analyzing(&p, plot.r, &view.curves, &SHOWN, !known && !floor.on);
    if let Some(c) = plot.pointed(ui, "through", known) {
        let at = (f64::from((c.x - plot.r.left()) / plot.r.width()).clamp(0.0, 1.0) * long / STEP).round();
        let rows: Vec<_> = SHOWN.iter().zip(&curves).filter_map(|(i, c)| c.get(at as usize).map(|v| (colour::mode(MODES[*i]), plot.number(*v), plot.y(*v)))).collect();
        plot.tell(&p, plot.x(at * STEP), &clock(at * STEP), &rows);
    }
}

fn width(ui: &mut Ui, r: Rect, view: &View, ready: &Ready, floor: &mut Floor) {
    named(ui, r, text::ACROSS, text::ACROSS_WHAT);
    explained(ui, r, text::ACROSS, text::ACROSS_HINT);
    let p = ui.painter().clone();
    let known = ready.iter().any(Option::is_some);
    let widest = ready.iter().flatten().flat_map(|p| p.width.iter().flatten()).copied().fold(0.0, f32::max);
    let up = if widest > 1.0 { ((widest / 12.0).ceil() * 12.0).min(24.0) } else { 0.0 };
    let plot = Plot { r: Rect::from_min_max(pos2(r.left() + INSIDE + 28.0, r.top() + 47.0), pos2(r.right() - INSIDE - 4.0, r.bottom() - 25.0)), across: [DEEPEST, HIGHEST], up: [-36.0, up], octaves: true, beyond: [false; 2] }.holding(ready.iter().flatten().flat_map(|p| p.width.iter().flatten()));
    let heights: Vec<f32> = (0..=((up + 36.0) / 12.0) as usize).map(|i| -36.0 + 12.0 * i as f32).collect();
    plot.grid(&p, &heights, &hertz(), false);
    // A place where nothing is heard is a gap in the curve.
    let lines: Vec<Vec<Vec<Pos2>>> = ready.iter().map(|one| {
        let all = one.map_or(&[][..], |p| &p.width);
        let points: Vec<Option<Pos2>> = all.iter().enumerate().map(|(i, w)| w.map(|w| pos2(plot.x(frequency(i)), plot.y(w)))).collect();
        points.split(Option::is_none).filter(|l| l.len() > 1).map(|l| l.iter().flatten().copied().collect()).collect()
    }).collect();
    let of = |w: &[Option<f32>]| shares(|i| w.get(i).copied().flatten().unwrap_or(-36.0), plot.up);
    let seen = floor.dance(&p, places(plot.r), "width", &READ, |i| of(ready[i].map_or(&[], |p| &p.width)), |g| (of(&g.width), PLACES));
    for i in READ {
        for l in &lines[i] {
            part(&p, plot.r, seen[i]).add(Shape::line(l.clone(), Stroke::new(2.0_f32, colour::mode(MODES[i]))));
        }
    }
    let words = analyzing(&p, plot.r, &view.curves, &READ, !known && !floor.on);
    let Some(at) = plot.pointed(ui, "width", known) else {
        for (i, at) in names(&plot, &lines, words, |i| MARK + wide(&p, MODES[i].title(), 12.0)) {
            dash(&p, pos2(at.left() + 3.0, at.center().y), colour::mode(MODES[i]));
            widgets::level(&p, pos2(at.left() + 3.0 + MARK, at.center().y), Align::Min, MODES[i].title(), 12.0, colour::text());
        }
        return;
    };
    let n = nearest(&plot, at.x);
    let rows: Vec<_> = READ.iter().filter_map(|i| ready[*i].and_then(|p| p.width[n]).map(|w| (colour::mode(MODES[*i]), plot.number(w), plot.y(w)))).collect();
    plot.tell(&p, plot.x(frequency(n)), &text::at_frequency(frequency(n)), &rows);
}

/// The dash before a name in a picture, and the room after it.
const MARK: f32 = 20.0;

/// Where the names of the curves stand, each as long as `long` says. Those that find no room beside their own curve stand where nothing
/// else is, for each has the colour of its curve before it.
fn names(plot: &Plot, lines: &[Vec<Vec<Pos2>>], not_there: Option<Rect>, long: impl Fn(usize) -> f32) -> Vec<(usize, Rect)> {
    let mut all: Vec<(usize, Rect)> = Vec::new();
    for anywhere in [false, true] {
        for i in READ {
            let taken: Vec<Rect> = all.iter().map(|n| n.1).chain(not_there).collect();
            if let Some(r) = (!all.iter().any(|n| n.0 == i)).then(|| beside(plot, lines, i, long(i), &taken, anywhere)).flatten() {
                all.push((i, r));
            }
        }
    }
    all
}

/// Where the name of a curve can stand: near to it, clearly further from the others, and on no other name. As far from them as there is
/// room for. Or `anywhere` where no curve goes, as near to its own as can be.
fn beside(plot: &Plot, lines: &[Vec<Vec<Pos2>>], which: usize, long: f32, taken: &[Rect], anywhere: bool) -> Option<Rect> {
    let size = vec2(long + 6.0, 15.0);
    // How high each curve is at every few points from left to right, where there is one.
    const STEP: f32 = 4.0;
    let heights: Vec<Vec<Option<f32>>> = lines.iter().map(|line| {
        let mut all = vec![None; (plot.r.width() / STEP) as usize + 1];
        for w in line.iter().flat_map(|l| l.windows(2)) {
            let [from, to] = [w[0].x, w[1].x].map(|x| (x - plot.r.left()) / STEP);
            for i in from.ceil().max(0.0) as usize..=(to.floor().max(0.0) as usize).min(all.len() - 1) {
                all[i] = Some(w[0].y + (w[1].y - w[0].y) * (i as f32 - from) / (to - from).max(1e-3));
            }
        }
        all
    }).collect();
    let half = (size.x / STEP / 2.0).ceil() as usize;
    // How near a curve comes to it; below nought if it goes through, and above it if it is between two points of the curve.
    let near = |line: &[Option<f32>], i: usize, r: Rect| {
        let there = || line[i - half..=i + half].iter().flatten();
        let (above, below) = (there().copied().fold(f32::INFINITY, f32::min), there().copied().fold(f32::NEG_INFINITY, f32::max));
        if above < r.bottom() && below > r.top() { -1.0 } else { (r.top() - below).max(above - r.bottom()) }
    };
    let mut best: Option<(f32, Rect)> = None;
    let away: Vec<f32> = if anywhere { (4..(plot.r.height() / 3.0) as usize).map(|i| 3.0 * i as f32).collect() } else { vec![11.5] };
    for (i, y) in (half..heights[which].len().saturating_sub(half)).step_by(2).filter_map(|i| Some((i, heights[which][i]?))) {
        for y in away.iter().flat_map(|a| [y - a, y + a]) {
            let r = Rect::from_center_size(pos2(plot.r.left() + STEP * i as f32, y), size);
            let own = near(&heights[which], i, r);
            let others = heights.iter().enumerate().filter(|l| l.0 != which).map(|l| near(l.1, i, r)).fold(30.0, f32::min);
            let free = if anywhere { own >= 3.0 && others >= 3.0 } else { own >= 1.0 && others >= own + 5.0 };
            if !free || !plot.r.contains_rect(r) || taken.iter().any(|t| t.expand(4.0).intersects(r)) {
                continue;
            }
            let good = if anywhere { -own } else { others };
            if best.is_none_or(|b| good > b.0 + 0.5) {
                best = Some((good, r));
            }
        }
    }
    best.map(|b| b.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dots::Dance;
    use eframe::egui::{self, Pos2, Shape};
    use std::sync::Arc;
    use wavelodia::engine::{loudness::Level, portrait::NARROW};

    /// One that nobody measured, for all sorts of songs: so loud, falling so fast to the treble, so wide in the bass and in the treble.
    fn made(loud: f32, falls: f32, wide: [f32; 2], long: usize) -> Portrait {
        Portrait {
            level: Level { loud, peak: loud + 17.0 },
            strength: (0..PLACES).map(|i| loud - 8.0 - falls * i as f32 / PLACES as f32).collect(),
            width: (0..PLACES).map(|i| Some((wide[0] + (wide[1] - wide[0]) * i as f32 / PLACES as f32).clamp(NARROW, -NARROW))).collect(),
            alike: Some(0.5),
            through: (0..long).map(|i| loud + 6.0 * (i as f32 * 0.3).sin()).collect(),
        }
    }

    /// All sorts of measurements, also half done and strange ones, at several sizes, with the pointer on each of the four pictures: no two
    /// words lie upon each other, and none goes over the edge. A curve stays in its picture.
    #[test]
    fn everything_has_its_place_on_the_page() {
        let looks = crate::looks();
        let all = |p: Portrait| Found::All(Some(Arc::new(p)));
        let usual = |long| [all(made(-14.7, 25.0, [0.5, 0.0], long)), all(made(-14.6, 21.0, [-36.0, -4.0], long)), all(made(-14.4, 22.0, [-4.0, -4.5], long))];
        let holes = {
            let mut p = made(-40.0, 90.0, [-60.0, 60.0], 40);
            p.width.iter_mut().step_by(7).for_each(|w| *w = None);
            (p.alike, p.through[7]) = (None, -70.0);
            p
        };
        let mut bare = made(-23.0, 0.0, [0.0, 0.0], 1);
        bare.width.fill(None);
        let songs: Vec<([Found; 3], f64)> = vec![
            (usual(490), 245.0), (usual(8000), 4000.0), (usual(3), 1.0), (std::array::from_fn(|_| all(made(-18.0, 20.0, [NARROW; 2], 50))), 25.0),
            (Default::default(), 245.0), ([Found::So(91.0), Found::Nothing, Found::Nothing], 245.0), ([usual(490)[0].clone(), Found::So(3599.0), Found::Nothing], 36_000.0),
            ([Found::All(None), Found::All(None), Found::All(None)], 10.0), (std::array::from_fn(|_| all(holes.clone())), 20.0), (std::array::from_fn(|_| all(bare.clone())), 0.5),
        ];
        let (mut words, mut boxes) = (0, 0);
        // What is heard in the middle of the work, and nothing at all.
        let glimpse = Arc::new(Glimpse { strength: made(-9.0, 60.0, [0.0; 2], 0).strength, width: vec![None; PLACES], through: vec![-70.0; 30] });
        for ((n, (curves, seconds)), on) in songs.into_iter().enumerate().flat_map(|s| [(s.clone(), false), (s, true)]) {
            let glimpse = Some(glimpse.clone()).filter(|_| curves.iter().any(|c| matches!(c, Found::So(_))));
            let sizes = [(820.0, 600.0), (920.0, 670.0), (1300.0, 860.0), (2200.0, 1300.0)];
            for ((w, h), ctx) in sizes.into_iter().flat_map(|s| looks.iter().map(move |c| (s, c))) {
                let window = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
                let body = window.shrink2(vec2(16.0, 14.0)).with_min_y(82.0);
                let view = View { curves: curves.clone(), seconds, false_above: Some(8), ..View::nothing() };
                let points = [None, Some((0.2, 0.3)), Some((0.5, 0.3)), Some((0.3, 0.53)), Some((0.07, 0.8)), Some((0.5, 0.8)), Some((0.7, 0.8)), Some((0.95, 0.8))];
                for at in points.map(|p| p.map(|(x, y)| body.min + body.size() * vec2(x, y))) {
                    let (mut drawn, mut dance) = (Vec::new(), Dance::default());
                    // The second time it is known where the pointer is.
                    for now in [0.0, 0.1, 0.2] {
                        let events = at.map(egui::Event::PointerMoved).into_iter().collect();
                        let raw = egui::RawInput { screen_rect: Some(window), events, ..egui::RawInput::default() };
                        drawn = ctx.run(raw, |ctx| {
                            egui::CentralPanel::default().frame(egui::Frame::none()).show(ctx, |ui| page(ui, body, &view, &mut Floor { dance: &mut dance, curves: &view.curves, glimpse: glimpse.clone(), now, on }));
                        }).shapes;
                    }
                    let seen: Vec<(Rect, String)> = drawn.iter().filter_map(|c| match &c.shape {
                        Shape::Text(t) if !t.galley.text().trim().is_empty() => Some((t.visual_bounding_rect(), t.galley.text().to_owned())),
                        _ => None,
                    }).collect();
                    words += seen.len();
                    // What is told where somebody points lies in a box upon the grid, never on a name or a number of the scales.
                    boxes += drawn.iter().filter(|c| matches!(&c.shape, Shape::Rect(r) if r.fill == colour::panel())).count();
                    let small = |r: &Rect| r.shrink2(vec2(0.4, 1.5));
                    let clash = |all: &[(Rect, String)]| all.iter().enumerate().find_map(|(i, a)| all[i + 1..].iter().find(|b| small(&a.0).intersects(small(&b.0))).map(|b| (a.clone(), b.clone())));
                    assert_eq!(clash(&seen), None, "{n} {w} {at:?}");
                    assert!(clash(&[seen[0].clone(), (seen[0].0.translate(vec2(1.0, 0.0)), String::new())]).is_some());
                    for (r, t) in &seen {
                        assert!(body.expand(1.0).contains_rect(*r), "{n} {w} {at:?}: {t} at {r:?}");
                    }
                    for c in &drawn {
                        if let Shape::Path(p) = &c.shape {
                            assert!(p.points.iter().all(|p| p.is_finite() && body.contains(*p)), "{n} {w} {at:?}");
                        }
                    }
                }
            }
        }
        println!("{words} words, {boxes} boxes");
        assert!(words > 5000 && boxes > 80, "{words} {boxes}");
    }

    #[test]
    fn dots_stand_where_the_curve_goes() {
        let plot = Plot { r: Rect::from_min_size(pos2(40.0, 0.0), vec2(300.0, 100.0)), across: [DEEPEST, HIGHEST], up: [0.0, 1.0], octaves: true, beyond: [false; 2] };
        let r = places(plot.r);
        assert!((0..PLACES).all(|i| (plot.x(frequency(i)) - (r.left() + r.width() * i as f32 / (PLACES - 1) as f32)).abs() < 0.01));
    }

    /// The room of Enhanced rings on after the last note. Original was once drawn as if it did so too.
    #[test]
    fn each_curve_ends_with_its_song() {
        let ctx = egui::Context::default();
        crate::style(&ctx);
        let all = |long| Found::All(Some(Arc::new(made(-15.0, 20.0, [0.0; 2], long))));
        let view = View { curves: [all(41), all(81), all(81)], seconds: 20.0, ..View::nothing() };
        let window = Rect::from_min_size(Pos2::ZERO, vec2(920.0, 670.0));
        let drawn = ctx.run(egui::RawInput { screen_rect: Some(window), ..egui::RawInput::default() }, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| through(ui, window, &view, &std::array::from_fn(|i| if let Found::All(Some(p)) = &view.curves[i] { Some(&**p) } else { None }), &mut Floor { dance: &mut Dance::default(), curves: &view.curves, glimpse: None, now: 0.0, on: false }));
        }).shapes;
        let ends: Vec<[f32; 2]> = drawn.iter().filter_map(|c| if let Shape::Path(p) = &c.shape { Some([p.points[0].x, p.points[p.points.len() - 1].x]) } else { None }).collect();
        let [[a, b], [c, d]] = ends[..] else { panic!("{ends:?}") };
        assert!(a == c && ((b - a) / (d - c) - 0.5).abs() < 1e-3, "{ends:?}");
    }

    /// What has no room in a picture is not told to lie at its edge.
    #[test]
    fn what_lies_outside_is_told_to() {
        let plot = Plot { r: Rect::from_min_size(Pos2::ZERO, vec2(100.0, 100.0)), across: [0.0, 1.0], up: [-36.0, 12.0], octaves: false, beyond: [false; 2] };
        assert_eq!([-36.0, 12.0, 0.0, -60.0, 13.0].map(|v| plot.number(v)), ["\u{2013}36.0", "12.0", "0.0", "< \u{2013}36", "> 12"]);
        assert_eq!([&[-36.0, 12.0][..], &[-40.0], &[0.0, 13.0], &[]].map(|v| plot.holding(v).beyond), [[false; 2], [true, false], [false, true], [false; 2]]);
        assert_eq!((plot.y(-60.0), plot.y(60.0)), (100.0, 0.0));
    }

    #[test]
    fn a_name_stands_beside_its_own_curve() {
        let plot = Plot { r: Rect::from_min_size(Pos2::ZERO, vec2(300.0, 130.0)), across: [DEEPEST, HIGHEST], up: [-36.0, 12.0], octaves: true, beyond: [false; 2] };
        let flat = |v: f32| vec![(0..PLACES).map(|i| pos2(plot.x(frequency(i)), plot.y(v))).collect::<Vec<_>>()];
        let all = [flat(6.0), flat(-24.0), flat(-9.0)];
        let mut taken = Vec::new();
        for i in 0..3 {
            let r = beside(&plot, &all, i, 50.0, &taken, false).unwrap();
            let far = |l: &[Vec<Pos2>]| (l[0][0].y - r.center().y).abs();
            assert!((0..3).all(|o| o == i || far(&all[o]) > far(&all[i]) + 5.0), "{i}: {r:?}");
            taken.push(r);
        }
        // Where one ends, its name does not stand beside another that goes on in the same line.
        let mut short = flat(0.0);
        short[0].truncate(20);
        assert_eq!(beside(&plot, &[short, flat(0.0), flat(-30.0)], 0, 50.0, &[], false), None);
        // Where they are the same, a name would say too much.
        assert_eq!(beside(&plot, &[flat(0.0), flat(0.0), flat(0.0)], 0, 50.0, &[], false), None);
        assert_eq!(beside(&plot, &[Vec::new(), flat(0.0), flat(0.0)], 0, 50.0, &[], false), None);
    }

    /// Two that lie close together all the way leave no room beside one of them, and it is named all the same.
    #[test]
    fn every_curve_that_is_there_has_its_name() {
        let plot = Plot { r: Rect::from_min_size(Pos2::ZERO, vec2(320.0, 132.0)), across: [DEEPEST, HIGHEST], up: [-36.0, 12.0], octaves: true, beyond: [false; 2] };
        let curve = |f: &dyn Fn(f32) -> f32| vec![(0..PLACES).map(|i| pos2(plot.x(frequency(i)), plot.y(f(i as f32 / PLACES as f32)))).collect::<Vec<_>>()];
        let wave = |x: f32| -24.0 * (1.0 - x) + 6.0 * (12.0 * x).sin();
        for all in [[curve(&|_| 0.0), curve(&|x| wave(x) - 1.0), curve(&wave)], [curve(&|_| 0.0), curve(&|_| 0.0), curve(&|_| 0.0)], [curve(&|x| -36.0 * x), curve(&|x| -36.0 * x), curve(&|x| -36.0 + 48.0 * x)]] {
            let found = names(&plot, &all, None, |_| 70.0);
            assert_eq!(found.len(), 3, "{found:?}");
            for (n, (_, r)) in found.iter().enumerate() {
                assert!(plot.r.contains_rect(*r) && found[..n].iter().all(|o| !o.1.intersects(*r)), "{found:?}");
                // No curve goes through it, also not between two of its points.
                assert!(all.iter().flatten().all(|l| l.windows(2).all(|w| (0..=20).all(|i| !r.contains(w[0].lerp(w[1], i as f32 / 20.0))))), "{found:?}");
            }
        }
        // What is not measured has no curve and no name.
        assert_eq!(names(&plot, &[curve(&|_| 0.0), Vec::new(), Vec::new()], None, |_| 70.0).len(), 1);
    }

    #[test]
    fn numbers_and_times_are_as_one_reads_them() {
        assert_eq!([0.5, -0.5, 0.04, -0.04, 0.0].map(text::apart), ["+0.5", "\u{2013}0.5", "0.0", "0.0", "0.0"]);
        assert_eq!([0.824, -0.3, -0.004, 1.0].map(text::alike), ["0.82", "\u{2013}0.30", "0.00", "1.00"]);
        assert_eq!([(3.0, true), (3.0, false), (-3.0, true), (0.0, true)].map(|(v, s)| text::whole(v, s)), ["+3", "3", "\u{2013}3", "0"]);
        for long in [0.3, 5.0, 61.0, 245.0, 3600.0, 36_000.0, 86_400.0] {
            let n = long / times(long, 7);
            assert!((0.0..=7.0).contains(&n) && (n >= 2.0 || long < 3.0), "{long}: {n}");
        }
        for (low, high, right) in [(-24.0, -13.4, [-25.0, -10.0, 5.0]), (-70.0, -6.4, [-40.0, 0.0, 10.0]), (-18.0, -18.0, [-25.0, -15.0, 5.0]), (-38.0, -10.0, [-40.0, -10.0, 10.0]), (-70.0, -70.0, [-80.0, -70.0, 5.0])] {
            assert_eq!(levels(low, high), right, "{low} {high}");
        }
        // Nine soft moments and one loud: the average is that of the power.
        let few = fewer(&[&[-30.0; 9][..], &[-20.0]].concat(), 1);
        assert!(few.len() == 1 && few[0].0 == 4.5 && (few[0].1 - (0.9f32 * 0.001 + 0.1 * 0.01).log10() * 10.0).abs() < 0.01);
        assert_eq!(fewer(&[1.0, 2.0, 3.0], 3).iter().map(|v| v.0).collect::<Vec<_>>(), [0.0, 1.0, 2.0]);
        assert_eq!(fewer(&[1.0; 5], 3).iter().map(|v| v.0).collect::<Vec<_>>(), [0.5, 2.5, 4.0]);
        assert!(fewer(&[], 100).is_empty());
    }
}
