//! The page with the notes of a song, as its tracker showed them: the row that is heard stands in the middle, and the others roll
//! past it.
use crate::song_samples::names;
use crate::song_window::{INSIDE, View};
use crate::theme::Plates as _;
use crate::{colour, text, theme, widgets};
use eframe::egui::{Align, Color32, Id, LayerId, Order, Painter, Pos2, Rect, Rounding, Stroke, Ui, Vec2, pos2, vec2};
use std::sync::Arc;
use wavelodia::Song;
use wavelodia::engine::Place;
use wavelodia::score::{Cell, Note, Score};

const FOOT: f32 = 36.0;
/// The line with the order, that with the names of the channels, and a row of notes.
const ORDER: f32 = 38.0;
const HEAD: f32 = 29.0;
const ROW: f32 = 22.0;
/// Room for the number of the row, on both sides.
const NUMBER: f32 = 46.0;
const LETTERS: f32 = 14.0;
/// Between note, sample and command.
const APART: f32 = 10.0;
/// How well the outermost rows are seen, from the edge on.
const FADES: [f32; 3] = [0.34, 0.56, 0.78];
/// Those of the pattern before and of the next one.
const OTHER: f32 = 0.45;

/// The song that is shown. It never changes, so that it is the same one tells enough.
#[derive(Clone)]
pub struct Written(pub Arc<Song>);

impl PartialEq for Written {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// What the mouse was moved to last. That is told until it is moved again, for the row rolls away before one has read it.
#[derive(Clone, Copy)]
pub struct Pointed {
    at: Pos2,
    what: Option<(Place, usize, Part)>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Part {
    Sample,
    Command,
}

pub fn note(n: Note) -> Option<String> {
    const NAMES: [&str; 12] = ["C-", "C#", "D-", "D#", "E-", "F-", "F#", "G-", "G#", "A-", "A#", "B-"];
    match n {
        Note::None => None,
        Note::Key(k) => Some(format!("{}{}", NAMES[usize::from(k % 12)], k / 12)),
        Note::Unknown => Some("???".into()),
    }
}

fn command((command, value): (u8, u8)) -> String {
    format!("{command:X}{value:02X}")
}

/// Where everything goes.
struct Plan {
    /// Below the names of the channels.
    roll: Rect,
    /// Rows above and below the one in the middle.
    beside: isize,
    column: f32,
    letter: f32,
}

impl Plan {
    fn new(r: Rect, voices: usize, letter: f32) -> Self {
        let roll = r.with_min_y(r.top() + ORDER + HEAD);
        let beside = ((roll.height() / ROW - 1.0) / 2.0).floor().max(0.0) as isize;
        Self { roll, beside, column: (roll.width() - NUMBER * 2.0) / voices.max(1) as f32, letter }
    }

    fn row(&self, by: isize) -> Rect {
        Rect::from_center_size(pos2(self.roll.center().x, self.roll.center().y + by as f32 * ROW), vec2(self.roll.width(), ROW))
    }

    fn middle(&self, voice: usize) -> f32 {
        self.roll.left() + NUMBER + (voice as f32 + 0.5) * self.column
    }

    /// Where note, sample and command of a voice begin and end.
    fn parts(&self, voice: usize) -> [[f32; 2]; 3] {
        let mut x = self.middle(voice) - (self.letter * 8.0 + APART * 2.0) / 2.0;
        [3.0, 2.0, 3.0].map(|letters| {
            let from = x;
            x += letters * self.letter + APART;
            [from, from + letters * self.letter]
        })
    }

    /// What lies there: so many rows from the middle, in which voice, and what of it.
    fn at(&self, p: Pos2, voices: usize) -> Option<(isize, usize, Part)> {
        let by = ((p.y - self.roll.center().y) / ROW).round() as isize;
        let near = |[from, to]: [f32; 2]| (from - APART * 0.5..to + APART * 0.5).contains(&p.x);
        let voice = (0..voices).find(|v| (p.x - self.middle(*v)).abs() < self.column * 0.5)?;
        let [_, sample, command] = self.parts(voice);
        let part = if near(command) { Part::Command } else if near(sample) { Part::Sample } else { return None };
        (self.roll.contains(p) && by.abs() <= self.beside).then_some((by, voice, part))
    }
}

/// A line in the letters of the notes, with the middle of its capitals at the height of `at`.
fn write(p: &Painter, at: Pos2, side: Align, words: String, size: f32, ink: Color32) -> Rect {
    let capital = p.layout_no_wrap("H".into(), names(size), ink);
    let words = p.layout_no_wrap(words, names(size), ink);
    let left = side.align_size_within_range(words.size().x, at.x..=at.x).min;
    let r = Rect::from_min_size(pos2(left, widgets::centred(&capital, at).y), words.size());
    p.galley(r.min, words, ink);
    r
}

/// Which places of the order are shown if there is room for so many of them, with the one that plays in the middle as far as can be.
fn strip(now: usize, all: usize, room: usize) -> std::ops::Range<usize> {
    let shown = room.min(all);
    let from = now.saturating_sub(shown / 2).min(all - shown);
    from..from + shown
}

pub fn page(ui: &mut Ui, r: Rect, view: &View, pointed: &mut Option<Pointed>) {
    let (Some(Written(song)), Some(now)) = (&view.song, view.place) else { return };
    let Some(score) = song.score() else {
        *pointed = None;
        let _case = theme::on_case();
        let words = if song.recorded() { text::NO_PATTERNS.to_owned() } else { text::patterns_later(song.format(0)) };
        widgets::level(ui.painter(), r.center(), Align::Center, &words, 14.0, colour::quiet());
        return;
    };
    let (card, foot) = (r.with_max_y(r.bottom() - FOOT - crate::song_window::GAP), r.with_min_y(r.bottom() - FOOT));
    let p = ui.painter().clone();
    widgets::card(&p, card);
    widgets::card(&p, foot);
    widgets::level(&p, pos2(foot.left() + INSIDE, foot.center().y), Align::Min, text::ROLLS, 12.5, colour::quiet());
    widgets::level(&p, pos2(foot.right() - INSIDE, foot.center().y), Align::Max, text::POINT_AT_COMMAND, 12.5, colour::quiet());
    let letter = p.layout_no_wrap("0".into(), names(LETTERS), Color32::WHITE).size().x;
    let voices = score.voices();
    let plan = Plan::new(card.shrink(1.0), voices, letter);
    order(&p, card.with_max_y(card.top() + ORDER), &score, now.position);
    let line = Stroke::new(1.0_f32, colour::line());
    for y in [card.top() + ORDER, card.top() + ORDER + HEAD] {
        p.hline(theme::inside(card, 0.0).x_range(), y - 0.5, line);
    }
    for v in 0..voices {
        widgets::level(&p, pos2(plan.middle(v), card.top() + ORDER + HEAD * 0.5), Align::Center, &format!("{} {}", text::CHANNEL, v + 1), 13.0, colour::voice(v, voices));
    }
    let hover = ui.input(|i| i.pointer.hover_pos()).filter(|at| plan.roll.contains(*at));
    *pointed = hover.map(|at| match *pointed {
        Some(old) if old.at == at => old,
        _ => {
            let what = plan.at(at, voices).and_then(|(by, voice, part)| {
                let (position, row) = score.beside(now.position, now.row, by)?;
                Some((Place { position, row }, voice, part))
            });
            Pointed { at, what }
        }
    });
    rows(&p, &plan, &score, now, pointed.and_then(|p| p.what));
    if let Some((at, (place, voice, part))) = pointed.and_then(|p| Some((p.at, p.what?))) {
        let cell = score.cell(place.position, place.row, voice);
        if let Some((code, words)) = told(&cell, part, &score, view) {
            tip(ui, at, plan.roll, &code, &words);
        }
    }
}

/// What is said about something that the mouse points at.
fn told(cell: &Cell, part: Part, score: &Score, view: &View) -> Option<(String, String)> {
    match part {
        Part::Command => {
            let c = cell.command?;
            let to = c.does.map_or(0, |d| score.target(d.1));
            Some((command(c.written), text::mod_command(c.does, cell.note != Note::None, score.made_with(), to)))
        }
        Part::Sample => {
            let number = format!("{:02}", cell.sample?);
            let name = view.facts.listed.iter().find(|l| l.number == number).map(|l| l.name.trim()).filter(|n| !n.is_empty())?;
            Some((number, name.to_owned()))
        }
    }
}

/// The patterns one after the other, and where in them the song is.
fn order(p: &Painter, r: Rect, score: &Score, now: usize) {
    const SIZE: f32 = 12.5;
    /// Before a number.
    const SPACE: f32 = 6.0;
    let y = r.center().y;
    let all = score.positions();
    let say = |x: f32, side: Align, words: &str| widgets::level(p, pos2(x, y), side, words, SIZE, colour::quiet());
    // Numbers that count get the room of the widest, so that what is beside them stands still.
    let number = |n: usize| format!("{n:02}");
    let room = |n: usize| widgets::counted_width(p, &number(n), SIZE);
    let x = say(r.left() + INSIDE, Align::Min, text::AT_POSITION).right() + SPACE + room(all.max(now));
    widgets::count(p, pos2(x, y), &number(now), SIZE, colour::text());
    let left = say(x, Align::Min, &text::in_all(all)).right();
    let highest = (0..all).filter_map(|i| score.pattern(i)).max().unwrap_or(0);
    let right = r.right() - INSIDE;
    if let Some(pattern) = score.pattern(now) {
        widgets::count(p, pos2(right, y), &number(pattern), SIZE, colour::text());
    }
    let right = say(right - room(highest) - SPACE, Align::Max, text::AT_PATTERN).left();
    let wide = p.layout_no_wrap(number(highest), names(12.0), Color32::WHITE).size().x + 11.0;
    // In the middle of the plate, whatever is on both sides.
    let half = (r.center().x - left).min(right - r.center().x) - 16.0;
    let shown = strip(now, all, (half * 2.0 / wide).max(0.0) as usize);
    let from = r.center().x - shown.len() as f32 * wide * 0.5;
    for (i, at) in shown.enumerate() {
        let Some(pattern) = score.pattern(at) else { continue };
        let c = pos2(from + (i as f32 + 0.5) * wide, y);
        let ink = match at.cmp(&now) {
            std::cmp::Ordering::Less => colour::shade(0.5, 0.02),
            std::cmp::Ordering::Equal => colour::lit(0.16, 0.03),
            std::cmp::Ordering::Greater => colour::text(),
        };
        if at == now {
            p.filled(Rect::from_center_size(c, vec2(wide - 2.0, 20.0)), 4.0, colour::accent());
        }
        write(p, c, Align::Center, number(pattern), 12.0, ink);
    }
}

fn rows(p: &Painter, plan: &Plan, score: &Score, now: Place, marked: Option<(Place, usize, Part)>) {
    let voices = score.voices();
    for by in -plan.beside..=plan.beside {
        let Some((position, row)) = score.beside(now.position, now.row, by) else { continue };
        let (r, here) = (plan.row(by), by == 0);
        let seen = FADES.get((plan.beside - by.abs()) as usize).copied().unwrap_or(1.0) * if position == now.position { 1.0 } else { OTHER };
        let lit = theme::inside(r, 0.0);
        if here {
            p.rect_filled(lit, Rounding::ZERO, colour::lit(0.33, 0.06));
            p.rect_filled(lit.with_max_x(lit.left() + 3.0), Rounding::ZERO, colour::accent());
        } else if row % 4 == 0 {
            p.rect_filled(lit, Rounding::ZERO, colour::shade(0.225, 0.022).gamma_multiply(seen.max(0.6)));
        }
        if row == 0 && !here {
            p.hline(lit.x_range(), r.top(), Stroke::new(1.0_f32, colour::line()));
        }
        let y = r.center().y;
        let quiet = if here { colour::text() } else { colour::quiet() }.gamma_multiply(seen);
        let nothing = if here { colour::lit(0.56, 0.04) } else { colour::shade(0.38, 0.02) }.gamma_multiply(seen);
        for x in [r.left() + NUMBER * 0.5, r.right() - NUMBER * 0.5] {
            write(p, pos2(x, y), Align::Center, format!("{row:02}"), LETTERS, quiet);
        }
        for v in 0..voices {
            let cell = score.cell(position, row, v);
            let parts = plan.parts(v);
            let words = [note(cell.note), cell.sample.map(|s| if s > 99 { "??".to_owned() } else { format!("{s:02}") }), cell.command.map(|c| command(c.written))];
            let inks = [colour::voice(v, voices).gamma_multiply(seen), colour::text().gamma_multiply(seen), quiet];
            for (i, ((words, ink), [from, to])) in words.into_iter().zip(inks).zip(parts).enumerate() {
                let part = [None, Some(Part::Sample), Some(Part::Command)][i];
                if words.is_some() && part.is_some_and(|part| marked == Some((Place { position, row }, v, part))) {
                    p.edged(Rect::from_x_y_ranges(from - 4.0..=to + 4.0, r.shrink(1.5).y_range()), 3.0, Stroke::new(1.0_f32, colour::accent().gamma_multiply(seen)));
                }
                let dots = || "\u{b7}".repeat(if i == 1 { 2 } else { 3 });
                match words {
                    Some(words) => write(p, pos2(from, y), Align::Min, words, LETTERS, ink),
                    None => write(p, pos2(from, y), Align::Min, dots(), LETTERS, nothing),
                };
            }
        }
    }
}

/// A small sign below the mouse, or above it where there is no room.
fn tip(ui: &Ui, at: Pos2, within: Rect, code: &str, words: &str) {
    const EDGE: Vec2 = vec2(11.0, 7.0);
    let p = ui.ctx().layer_painter(LayerId::new(Order::Tooltip, Id::new("what a command does")));
    let before = p.layout_no_wrap(code.to_owned(), names(13.0), colour::accent()).size().x + 8.0;
    let room = within.width() - EDGE.x * 2.0 - before;
    let words = widgets::fitted(&p, words, &[12.5], colour::text(), room);
    let size = vec2(before + words.size().x, 16.0) + EDGE * 2.0;
    let x = (at.x - 20.0).min(within.right() - size.x - 4.0).max(within.left() + 4.0);
    let y = if at.y + 18.0 + size.y < within.bottom() { at.y + 18.0 } else { at.y - 12.0 - size.y };
    let r = Rect::from_min_size(pos2(x, y), size);
    p.filled(r, 6.0, colour::shade(0.26, 0.026));
    p.edged(r, 6.0, Stroke::new(1.0_f32, colour::shade(0.42, 0.03)));
    let at = pos2(r.left() + EDGE.x, r.center().y);
    write(&p, at, Align::Min, code.to_owned(), 13.0, colour::accent());
    widgets::place(&p, at + vec2(before, 0.0), Align::Min, words, 12.5, colour::text());
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{self, Event, RawInput, Shape};
    use wavelodia::formats::pt::Tracker;

    fn card(width: f32, height: f32) -> Rect {
        Rect::from_min_size(pos2(16.0, 92.0), vec2(width, height))
    }

    #[test]
    fn the_row_that_is_heard_stands_in_the_middle() {
        for (width, height) in [(788.0, 430.0), (888.0, 516.0), (2400.0, 1300.0)] {
            let plan = Plan::new(card(width, height), 4, 7.7);
            assert_eq!(plan.row(0).center(), plan.roll.center());
            let [first, last] = [-plan.beside, plan.beside].map(|by| plan.row(by));
            assert!(first.top() >= plan.roll.top() && last.bottom() <= plan.roll.bottom() && first.top() - plan.roll.top() < ROW, "{width} x {height}");
            // The channels do not touch each other, nor the numbers of the rows.
            let ends: Vec<f32> = (0..4).flat_map(|v| plan.parts(v)).flatten().collect();
            assert!(ends.windows(2).all(|w| w[0] < w[1]) && ends[0] > plan.roll.left() + NUMBER && ends[23] < plan.roll.right() - NUMBER, "{ends:?}");
        }
    }

    #[test]
    fn the_mouse_finds_what_it_points_at() {
        let plan = Plan::new(card(888.0, 516.0), 4, 7.7);
        for (by, voice) in (-plan.beside..=plan.beside).flat_map(|by| (0..4).map(move |v| (by, v))) {
            let y = plan.row(by).center().y;
            let [note, sample, command] = plan.parts(voice).map(|[a, b]| pos2((a + b) * 0.5, y));
            assert_eq!([note, sample, command].map(|p| plan.at(p, 4)), [None, Some((by, voice, Part::Sample)), Some((by, voice, Part::Command))]);
        }
        assert_eq!(plan.at(plan.roll.left_top() - vec2(0.0, 1.0), 4), None);
    }

    #[test]
    fn the_order_shows_where_the_song_is() {
        assert_eq!([strip(0, 36, 20), strip(12, 36, 20), strip(35, 36, 20)], [0..20, 2..22, 16..36]);
        assert_eq!([strip(1, 3, 20), strip(0, 1, 1), strip(5, 9, 0)], [0..3, 0..1, 5..5]);
        assert!((0..128).all(|now| (1..40).all(|room| strip(now, 128, room).contains(&now))));
    }

    /// Nothing is said that is not finished, and every value of every command is spoken of.
    #[test]
    fn every_command_is_explained() {
        for made_with in [Tracker::ProTracker, Tracker::NoiseTracker, Tracker::StarTrekker, Tracker::Early] {
            for (c, value) in (0..16).flat_map(|c| (0..=255).map(move |v| (c, v))) {
                let words = [false, true].map(|note| text::mod_command(Some((c, value)), note, made_with, 7));
                assert!(words.iter().all(|w| w.len() > 9 && !w.contains(['{', '}']) && w.starts_with(char::is_uppercase)), "{c:X}{value:02X}: {words:?}");
            }
        }
        let say = |c, value, note| text::mod_command(Some((c, value)), note, Tracker::ProTracker, 12);
        assert_eq!(say(9, 6, true), "Starts 1,536 points into the sample");
        assert_eq!([say(0xa, 0x40, false), say(5, 3, false), say(4, 0x82, false)], ["Volume up 4 per tick", "Keeps sliding to the target note, volume down 3 per tick", "Vibrato, speed 8, depth 2"]);
        assert_eq!([say(0xb, 40, false), say(0xf, 6, false), say(0xf, 125, false), say(0xe, 0x5f, false)], ["Jumps to position 12", "Speed: 6 ticks per row", "Tempo: 125 BPM", "Sets the finetune to \u{2212}1"]);
        assert_eq!(text::mod_command(None, true, Tracker::ProTracker, 0), "Does nothing here");
    }

    /// Two patterns, with something to see in them.
    fn song() -> Arc<Song> {
        let mut b = vec![0u8; 1084 + 2 * 1024 + 64];
        b[1080..1084].copy_from_slice(b"M.K.");
        (b[950], b[953]) = (2, 1);
        b[20..28].copy_from_slice(b"bassdrum");
        (b[43], b[45], b[49]) = (32, 64, 1);
        for row in 0..128 {
            b[1084 + 16 * row..][..4].copy_from_slice(&[0x01, 0xac, 0x19, 0x06]);
        }
        Arc::new(Song::load(&b).unwrap())
    }

    /// All words on the page, with where they are.
    fn seen(size: Vec2, looks: usize, place: Place, mouse: &[Pos2], pointed: &mut Option<Pointed>) -> Vec<(String, Rect)> {
        let ctx = &crate::looks()[looks];
        let song = song();
        let mut view = View { song: Some(Written(song.clone())), place: Some(place), ..View::nothing() };
        let mut facts = crate::details::Facts::default();
        facts.listed = song.listed(&[]);
        view.facts = Arc::new(facts);
        let mut shapes = Vec::new();
        for at in mouse.iter().map(|m| Some(*m)).chain(mouse.is_empty().then_some(None)) {
            let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), events: at.map(Event::PointerMoved).into_iter().collect(), ..RawInput::default() };
            shapes = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| page(ui, Rect::from_min_max(pos2(16.0, 92.0), (size - vec2(16.0, 14.0)).to_pos2()), &view, pointed));
            }).shapes;
        }
        shapes.into_iter().filter_map(|s| if let Shape::Text(t) = s.shape { Some((t.galley.text().to_owned(), t.galley.rect.translate(t.pos.to_vec2()))) } else { None }).collect()
    }

    #[test]
    fn everything_has_its_place_on_the_page() {
        for (size, looks) in [vec2(820.0, 600.0), vec2(920.0, 670.0), vec2(1600.0, 1000.0)].into_iter().flat_map(|s| [(s, 0), (s, 1)]) {
            for place in [Place { position: 0, row: 0 }, Place { position: 1, row: 30 }, Place { position: 1, row: 63 }] {
                let words = seen(size, looks, place, &[], &mut None);
                assert!(words.iter().filter(|w| w.0 == "C-2").count() >= 7 && words.iter().any(|w| w.0 == "906"), "{size:?} {place:?}");
                let page = Rect::from_min_max(pos2(16.0, 92.0), (size - vec2(16.0, 14.0)).to_pos2());
                for (i, (a, r)) in words.iter().enumerate() {
                    assert!(page.contains_rect(*r), "{size:?}: {a} at {r:?}");
                    let over = words[i + 1..].iter().find(|(_, o)| r.shrink2(vec2(0.5, 5.0)).intersects(o.shrink2(vec2(0.5, 5.0))));
                    assert!(over.is_none(), "{size:?} {looks}: {a} lies over {over:?}");
                }
            }
        }
    }

    /// The row rolls away long before one has read what is said about it.
    #[test]
    fn what_was_pointed_at_is_told_until_the_mouse_moves() {
        let size = vec2(920.0, 670.0);
        let place = |row| Place { position: 0, row };
        let words = seen(size, 0, place(20), &[], &mut None);
        let spot = |what: &str, words: &[(String, Rect)]| words.iter().filter(|w| w.0 == what).map(|w| w.1.center()).min_by(|a, b| (a.y - 390.0).abs().total_cmp(&(b.y - 390.0).abs())).unwrap();
        let (command, sample) = (spot("906", &words), spot("01", &words));
        let mut pointed = None;
        let tells = |words: &[(String, Rect)], what: &str| words.iter().any(|w| w.0 == what);
        assert!(tells(&seen(size, 0, place(20), &[command], &mut pointed), "Starts 1,536 points into the sample"));
        let was = pointed.unwrap().what;
        assert!(tells(&seen(size, 0, place(23), &[command], &mut pointed), "Starts 1,536 points into the sample") && pointed.unwrap().what == was);
        let moved = command + vec2(1.0, 0.0);
        seen(size, 0, place(23), &[moved], &mut pointed);
        assert!(pointed.unwrap().what != was);
        assert!(tells(&seen(size, 0, place(20), &[sample], &mut pointed), "bassdrum"));
        // Away from the notes nothing is told.
        assert!(!tells(&seen(size, 0, place(20), &[pos2(400.0, 20.0)], &mut pointed), "bassdrum") && pointed.is_none());
    }
}
