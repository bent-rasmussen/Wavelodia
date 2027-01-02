//! The page about the sounds of a song: one line for each, with what is known about it and what Enhanced finds to do in it.
use crate::better::{Better, REBUILT};
use crate::song_window::{INSIDE, Inside, View, line, wide};
use crate::{colour, text, widgets};
use eframe::egui::text::{LayoutJob, TextWrapping};
use eframe::egui::{Align, FontFamily, FontId, Painter, Pos2, Rect, ScrollArea, Sense, Stroke, Ui, UiBuilder, Vec2, pos2, vec2};
use wavelodia::engine::{Mode, work::Heard};
use wavelodia::listed::{COLUMNS, Kind, Listed};

const ROW: f32 = 31.0;
const FOOT: f32 = 36.0;
/// Between what is above and below in a line with two halves.
const HALF: f32 = 7.0;
/// Which of `PARTS` find what `Heard::finds` tells.
const FINDS: [usize; 7] = [8, 10, 11, 9, 6, 14, 15];

/// The letters for names: all are equally wide, for many composers drew something with them.
pub fn names(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("names".into()))
}

/// Where each column begins or, if there are numbers in it, ends: the names, the pictures, lengths, loops, rates and what Enhanced
/// does. `number` is how wide the longest number is, `named` the longest name, none if there are no names, and `all` how much room there
/// is for a line.
fn columns(number: f32, named: Option<f32>, all: f32) -> [f32; 6] {
    const LENGTH: f32 = 208.0;
    const FROM: f32 = 280.0;
    const RATE: f32 = 388.0;
    const DOES: f32 = 410.0;
    let names = (number + 15.0).max(40.0);
    let free = all - names - DOES;
    let picture = names + named.map_or(0.0, |w| (w + 14.0).clamp(90.0, (free * 0.5).max(free - 270.0).max(90.0)));
    [names, picture, picture + LENGTH, picture + FROM, picture + RATE, picture + DOES]
}

/// What Enhanced does to a sound or would do, and whether it is at work now.
fn does(h: &Heard, on: Better, enhanced: bool) -> Vec<(String, bool)> {
    let synth = h.synth.map(|(known, patch)| (text::made_anew(known, patch.as_ref()), enhanced && on.0[REBUILT]));
    // Nothing is left of a sample that a synthesizer plays from the beginning to the end.
    let gone = h.alone && on.0[REBUILT];
    // A synthesizer changes most, so it comes first.
    let finds = h.finds.iter().zip(FINDS).zip(text::FOUND_IN).filter(|((is, _), _)| **is && !gone);
    synth.into_iter().chain(finds.map(|((_, part), what)| (what.to_owned(), enhanced && on.0[part]))).collect()
}

/// What is at work in the upper line and the rest below. If it is all of one kind it goes on in the second line, where it does not
/// fit in one.
fn halves(does: &[(String, bool)], fits: impl Fn(&str) -> bool) -> Vec<(String, bool)> {
    let kinds = [true, false].map(|lit| does.iter().filter(|d| d.1 == lit).map(|d| &*d.0).collect::<Vec<_>>());
    let lines = |all: &[&str], lit| (!all.is_empty()).then(|| (all.join("  \u{b7}  "), lit));
    if let Some(all) = kinds.iter().find(|k| !k.is_empty() && k.len() == does.len()) {
        let first = (1..=all.len()).rev().find(|n| fits(&all[..*n].join("  \u{b7}  "))).unwrap_or(1);
        return [&all[..first], &all[first..]].into_iter().filter_map(|l| lines(l, does[0].1)).collect();
    }
    [lines(&kinds[0], true), lines(&kinds[1], false)].into_iter().flatten().collect()
}

/// What stands below the list, about its colours.
fn legend(all: &[(String, bool)], view: &View) -> [String; 2] {
    let (lit, grey) = (all.iter().any(|d| d.1), all.iter().any(|d| !d.1));
    let synths = !all.iter().any(|d| !d.1 && !text::is_synth(&d.0));
    match (view.work.is_some(), view.mode) {
        _ if !view.facts.listed.iter().any(|l| l.points > 0) && view.unlisted.is_empty() => [String::new(), view.facts.aside.to_owned()],
        (false, _) => [String::new(), text::LOOKING_THROUGH.to_owned()],
        (_, Mode::Enhanced) if !lit && !grey => [String::new(), text::NOTHING_IN_SAMPLES.to_owned()],
        (_, Mode::Enhanced) => [if lit { text::HIGHLIGHTED.to_owned() } else { String::new() }, text::highlighted(lit, grey, synths)],
        (_, m) => [String::new(), text::dimmed_is(m.title(), grey)],
    }
}

/// The sounds that have a line here. A waveform that nobody hears is left out.
fn shown<'a>(view: &'a View) -> Vec<(&'a Listed, Option<&'a Heard>)> {
    let all = if view.facts.listed.is_empty() { &view.unlisted } else { &view.facts.listed };
    let heard = |l: &Listed| view.work.as_ref()?.heard.iter().find(|h| l.id > 0 && h.id == l.id);
    all.iter().map(|l| (l, heard(l))).filter(|(l, h)| !l.spare || h.is_some()).collect()
}

/// How many samples there are, for the name of the page.
pub fn count(view: &View) -> Option<usize> {
    Some(shown(view).iter().filter(|(l, _)| matches!(l.kind, Kind::Sample | Kind::Waves(..))).count()).filter(|n| *n > 0)
}

pub fn page(ui: &mut Ui, r: Rect, view: &View, s: &mut Inside) {
    let all = shown(view);
    if all.is_empty() {
        let [head, why] = if view.facts.nothing[0].is_empty() { [text::LOOKING_THROUGH, ""] } else { view.facts.nothing };
        nothing(ui, r, head, why);
        return;
    }
    let found: Vec<Vec<(String, bool)>> = all.iter().map(|(_, h)| h.map_or(Vec::new(), |h| does(h, view.on, view.mode == Mode::Enhanced))).collect();
    let foot = foot(ui, r, view, &found.concat(), s);
    let table = r.with_max_y(foot.top() - 12.0);
    widgets::card(ui.painter(), table);
    match view.facts.letter.as_ref().filter(|l| s.letter && !l.is_empty()) {
        Some(letter) => read(ui, table, letter),
        None => list(ui, table, view, &all, &found),
    }
}

/// Where there is nothing to list, it is said why.
pub fn nothing(ui: &Ui, r: Rect, head: &str, why: &str) {
    let p = ui.painter();
    widgets::card(p, r);
    let mut job = LayoutJob::simple(why.to_owned(), FontId::proportional(13.0), colour::quiet(), 480.0);
    job.halign = Align::Center;
    widgets::level(p, r.center() - vec2(0.0, 16.0), Align::Center, head, 15.0, colour::text());
    p.galley(r.center() + vec2(0.0, 2.0), p.layout_job(job), colour::quiet());
}

/// What the colours mean, and what the format has no room for. Tells where it is.
fn foot(ui: &mut Ui, r: Rect, view: &View, found: &[(String, bool)], s: &mut Inside) -> Rect {
    const SIZE: f32 = 12.5;
    let p = ui.painter().clone();
    let letter = view.facts.letter.as_ref();
    let reads = s.letter && letter.is_some_and(|l| !l.is_empty());
    let [orange, rest] = if reads { [String::new(), text::THE_LETTER.to_owned()] } else { legend(found, view) };
    let button = letter.filter(|l| !l.is_empty()).map(|_| if s.letter { text::TO_SAMPLES } else { text::READ_LETTER });
    let aside = if letter.is_some_and(Vec::is_empty) { text::NO_LETTER } else if rest == view.facts.aside { "" } else { view.facts.aside };
    let first = if orange.is_empty() { 0.0 } else { wide(&p, &orange, SIZE) + 4.0 };
    let (left, right) = (first + wide(&p, &rest, SIZE), button.map_or(wide(&p, aside, SIZE), |b| wide(&p, b, 13.0) + 28.0));
    // Where both have no room in one line they get two.
    let two = left + right + 24.0 > r.width() - 2.0 * INSIDE;
    let high = if two { FOOT + 20.0 } else { FOOT };
    let foot = r.with_min_y(r.bottom() - high);
    widgets::card(&p, foot);
    let [upper, lower] = if two { [foot.center().y - 10.0, foot.center().y + 10.0] } else { [foot.center().y; 2] };
    let x = foot.left() + INSIDE;
    if !orange.is_empty() {
        widgets::level(&p, pos2(x, upper), Align::Min, &orange, SIZE, colour::accent());
    }
    line(&p, pos2(x + first, upper), &rest, &[SIZE, 12.0], colour::quiet(), foot.right() - INSIDE - x - first);
    if let Some(words) = button {
        let at = Rect::from_min_size(pos2(foot.right() - 5.0 - right, foot.bottom() - 31.0), vec2(right, 26.0));
        let clicked = ui.allocate_new_ui(UiBuilder::new().max_rect(at), |ui| widgets::button(ui, words, at.width(), at.height()).clicked()).inner;
        s.letter ^= clicked;
    } else if two {
        line(&p, pos2(x, lower), aside, &[SIZE, 12.0], colour::quiet(), foot.width() - 2.0 * INSIDE);
    } else {
        widgets::level(&p, pos2(foot.right() - INSIDE, lower), Align::Max, aside, SIZE, colour::quiet());
    }
    foot
}

/// A part of a page that can be moved up and down. One sees that there is more.
fn moving(ui: &mut Ui, r: Rect, id: &str, what: impl FnOnce(&mut Ui, ScrollArea)) {
    let mut inside = ui.new_child(UiBuilder::new().max_rect(r).id_salt(id));
    inside.set_clip_rect(r.intersect(ui.clip_rect()));
    let bar = &mut inside.spacing_mut().scroll;
    (bar.dormant_handle_opacity, bar.dormant_background_opacity, bar.floating_width) = (0.7, 0.4, 5.0);
    what(&mut inside, ScrollArea::vertical().id_salt(id).auto_shrink(false));
}

/// What the composer wrote, line by line and in letters that are equally wide.
fn read(ui: &mut Ui, r: Rect, letter: &[String]) {
    moving(ui, r.shrink2(vec2(5.0, 8.0)), "letter", |ui, area| {
        area.show(ui, |ui| {
            let room = ui.available_width() - 24.0;
            let laid = ui.painter().layout(letter.join("\n"), names(13.0), colour::text(), room);
            let (at, _) = ui.allocate_exact_size(vec2(ui.available_width(), laid.size().y + 12.0), Sense::hover());
            ui.painter().galley(at.min + vec2(INSIDE - 5.0, 6.0), laid, colour::text());
        });
    });
}

fn list(ui: &mut Ui, r: Rect, view: &View, all: &[(&Listed, Option<&Heard>)], found: &[Vec<(String, bool)>]) {
    let p = ui.painter().clone();
    let letter = p.layout_no_wrap("0".to_owned(), names(12.5), colour::text()).size().x;
    let named = all.iter().map(|(l, _)| if l.name.trim().is_empty() { 0 } else { l.name.chars().count() }).max().filter(|n| *n > 0).map(|n| n as f32 * letter);
    let number = all.iter().map(|(l, _)| wide(&p, &l.number, 12.5)).fold(0.0, f32::max);
    let row = Rect::from_min_max(pos2(r.left() + INSIDE, r.top()), pos2(r.right() - 16.0, r.top() + ROW));
    let at = columns(number, named, row.width());
    let made = all.iter().all(|(l, _)| matches!(l.kind, Kind::Made(_) | Kind::Words));
    let heads = if made { text::MADE_HEADS } else { text::LISTED_HEADS };
    let y = row.center().y + 1.0;
    widgets::level(&p, pos2(row.left(), y), Align::Min, heads[0], 12.0, colour::quiet());
    for ((x, side), head) in at.into_iter().zip([Align::Min, Align::Min, Align::Max, Align::Max, Align::Max, Align::Min]).zip(&heads[1..]).skip(usize::from(named.is_none())) {
        widgets::level(&p, pos2(row.left() + x, y), side, head, 12.0, colour::quiet());
    }
    p.hline(row.x_range(), row.bottom(), Stroke::new(1.0_f32, colour::line()));
    // It begins below its heads and ends within the frame.
    let below = Rect::from_min_max(pos2(r.left() + 1.0, row.bottom() + 0.5), pos2(r.right() - 5.0, r.bottom() - 2.0));
    moving(ui, below, "samples", |ui, area| {
        area.show_rows(ui, ROW, all.len(), |ui, rows| {
            for i in rows {
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
                let r = Rect::from_min_max(pos2(row.left(), r.top()), pos2(row.right(), r.bottom()));
                if i > 0 {
                    ui.painter().hline(r.x_range(), r.top(), Stroke::new(1.0_f32, colour::shade(0.255, 0.02)));
                }
                one(ui, r, &at, view, all[i], &found[i]);
            }
        });
    });
}

/// A line of the list.
fn one(ui: &Ui, r: Rect, at: &[f32; 6], view: &View, (l, heard): (&Listed, Option<&Heard>), found: &[(String, bool)]) {
    const SIZE: f32 = 12.5;
    let p = ui.painter();
    let [name, picture, length, from, rate, enhanced] = at.map(|x| r.left() + x);
    let y = r.center().y;
    if l.kind == Kind::Instruments {
        widgets::level(p, pos2(name, y), Align::Min, text::INSTRUMENTS, 12.0, colour::quiet());
        return;
    }
    // Until it is known what is heard, all of them may be.
    let silent = view.work.is_some() && heard.is_none() && l.id > 0;
    let ink = if silent { colour::quiet() } else { colour::text() };
    widgets::level(p, pos2(r.left(), y), Align::Min, &l.number, SIZE, colour::quiet());
    let nameless = l.name.trim().is_empty();
    // One that is all there is in its line may go on over the empty columns.
    let room = if l.kind == Kind::Words { r.right() } else { picture - 12.0 } - name;
    let words = written(p, if !nameless { &l.name } else if picture > name { "\u{2013}" } else { "" }, if nameless { colour::quiet() } else { ink }, room);
    let cut = words.elided;
    let spot = widgets::place(p, pos2(name, y), Align::Min, words, SIZE, ink);
    if cut {
        ui.interact(spot, ui.id().with(("name", &l.number, l.id)), Sense::hover()).on_hover_text(&l.name);
    }
    let long = match l.kind {
        Kind::Words | Kind::Instruments => return,
        Kind::Made(by) => {
            line(p, pos2(picture, y), &text::made_by(by), &[SIZE], ink, rate - 60.0 - picture);
            String::new()
        }
        Kind::Waves(n, each) if n > 1 => text::waves(n, each),
        _ => text::number(l.points),
    };
    if l.points > 0 {
        drawn(p, Rect::from_min_size(pos2(picture, y - 12.0), vec2(112.0, 24.0)), l, silent);
        widgets::count(p, pos2(length, y), &long, SIZE, ink);
        match l.around {
            Some([begin, _]) => widgets::count(p, pos2(from, y), &text::number(begin), SIZE, ink),
            None => drop(widgets::level(p, pos2(from, y), Align::Max, "\u{2013}", SIZE, colour::quiet())),
        }
    }
    match heard {
        Some(h) if h.rates[1] > 0.0 => widgets::count(p, pos2(rate, y), &text::played_at(h.rates), SIZE, ink),
        _ if silent => drop(widgets::level(p, pos2(rate, y), Align::Max, if view.tunes { text::NOT_IN_TUNE } else { text::NOT_HEARD }, SIZE, colour::quiet())),
        _ if view.work.is_none() && l.id > 0 => drop(widgets::level(p, pos2(rate, y), Align::Max, "\u{2026}", SIZE, colour::quiet())),
        _ => {}
    }
    let room = r.right() - enhanced;
    let lines = halves(found, |words| wide(p, words, 12.0) <= room);
    let sizes: &[f32] = if lines.len() == 1 { &[SIZE, 12.0] } else { &[11.5] };
    let mut cut = false;
    for (i, (words, lit)) in lines.iter().enumerate() {
        // A little higher, for letters like g go further down than any goes up.
        let y = if lines.len() == 1 { y } else { y - 1.0 + HALF * if i == 0 { -1.0 } else { 1.0 } };
        cut |= wide(p, words, sizes[sizes.len() - 1]) > room;
        line(p, pos2(enhanced, y), words, sizes, if *lit { colour::accent() } else { colour::quiet() }, room);
    }
    if cut {
        let all: Vec<&str> = found.iter().map(|f| &*f.0).collect();
        ui.interact(r.with_min_x(enhanced), ui.id().with(("does", l.id)), Sense::hover()).on_hover_text(all.join("\n"));
    }
}

/// A name in one line that ends in dots if it has too little room.
fn written(p: &Painter, name: &str, ink: eframe::egui::Color32, room: f32) -> std::sync::Arc<eframe::egui::Galley> {
    let mut job = LayoutJob::simple_singleline(name.to_owned(), names(12.5), ink);
    job.wrap = TextWrapping::truncate_at_width(room.max(0.0));
    p.layout_job(job)
}

/// A small picture of a sound, with what it goes round in on a warmer ground.
fn drawn(p: &Painter, r: Rect, l: &Listed, silent: bool) {
    let x = |point: usize| r.left() + r.width() * point as f32 / l.points.max(1) as f32;
    if let Some([begin, end]) = l.around {
        let round = Rect::from_x_y_ranges(x(begin)..=x(end), r.y_range());
        p.rect_filled(round, 1.5, colour::accent().gamma_multiply(if silent { 0.07 } else { 0.14 }));
        p.vline(round.left() + 0.5, r.y_range(), Stroke::new(1.0_f32, colour::accent().gamma_multiply(if silent { 0.4 } else { 0.8 })));
    }
    let ink = colour::shade(0.74, 0.03).gamma_multiply(if silent { 0.5 } else { 1.0 });
    let step = r.width() / COLUMNS as f32;
    for (i, [low, high]) in l.shape.iter().enumerate() {
        let y = |v: i8| r.center().y - f32::from(v) / 127.0 * 10.0;
        let (top, bottom) = (y(*high), y(*low));
        let more = (1.0 - (bottom - top)).max(0.0) * 0.5;
        let at = Pos2::new(r.left() + step * i as f32, top - more);
        p.rect_filled(Rect::from_min_size(at, Vec2::new(step * 0.72, bottom - top + 2.0 * more)), 0.0, ink);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::better::PARTS;
    use wavelodia::engine::restore::Recipe;

    fn heard(finds: [bool; 7], synth: bool, alone: bool) -> Heard {
        Heard { id: 1, rates: [8000.0; 2], lies: None, finds, synth: synth.then_some((Recipe::Numbers("DigDug", "Solid Bass"), None)), alone, ..Heard::default() }
    }

    #[test]
    fn what_finds_something_is_the_part_that_is_named() {
        assert_eq!(FINDS.map(|i| PARTS[i].key), ["clean loops", "less hiss", "fresh hiss", "flowing loops", "full tails", "both sides", "full peaks"]);
    }

    /// Orange is only what is heard now, and nothing is told of a sample that is not played any more.
    #[test]
    fn colours_tell_what_is_at_work() {
        let h = heard([true, true, false, false, false, false, false], true, true);
        let told = |on: Better, enhanced| does(&h, on, enhanced).into_iter().map(|d| d.1).collect::<Vec<_>>();
        let (usual, mut synths) = (Better::default(), Better::default());
        synths.0[REBUILT] = true;
        assert_eq!(told(usual, true), [false, true, false]);
        assert_eq!(told(usual, false), [false; 3]);
        assert_eq!(told(synths, true), [true]);
        assert_eq!(does(&heard([true; 7], true, false), synths, true).len(), 8);
        let lines = |on: bool, room: usize| halves(&does(&h, usual, on), |w| w.chars().count() < room).into_iter().map(|l| (l.0.split('\u{b7}').count(), l.1)).collect::<Vec<_>>();
        assert_eq!(lines(true, 1000), [(1, true), (2, false)]);
        assert_eq!(lines(false, 1000), [(3, false)]);
        // What has no room in one line goes on in the next, and nothing is lost.
        assert_eq!(lines(false, 50), [(1, false), (2, false)]);
        assert_eq!(lines(false, 3), [(1, false), (2, false)]);
        assert!(halves(&[], |_| true).is_empty());
    }

    /// Every song there is here, also those that were damaged on purpose, on the page as it is drawn at several sizes: no two words lie
    /// upon each other, and none goes over the edge. With the fonts of Windows and with those of Linux.
    #[test]
    fn everything_has_its_place_on_the_page() {
        use crate::details::Facts;
        use eframe::egui::{self, Shape};
        use wavelodia::{Song, engine::{struck::Struck, work::work}};
        let looks = crate::looks();
        let (mut rows, mut letters) = (0, 0);
        for f in std::fs::read_dir("testdata").unwrap() {
            let path = f.unwrap().path();
            let Ok(song) = Song::open(&path) else { continue };
            let found = std::sync::Arc::new(work(&song, 0, 3.0, &Struck::default(), &|| true));
            // It is held against the one before in each picture, and must be the same as itself.
            assert_eq!(found, found.clone());
            let mut facts = Facts::of(&path, &song, 0, 10.0, 4);
            if facts.letter.is_some() {
                facts.letter = Some((0..90).map(|i| format!("{i} {}", "as wide as it likes ".repeat(i / 4))).collect());
                letters += 1;
            }
            let unlisted = std::sync::Arc::new(if facts.listed.is_empty() { song.listed(&found.heard) } else { Vec::new() });
            // As long as names may be, and longer.
            facts.listed.iter_mut().step_by(3).for_each(|l| l.name = "a name that is much too long for its column".to_owned());
            let facts = std::sync::Arc::new(facts);
            let sizes = [(820.0, 600.0), (920.0, 670.0), (1600.0, 1000.0)].into_iter().enumerate();
            for ((n, (w, h)), ctx) in sizes.flat_map(|s| looks.iter().map(move |c| (s, c))) {
                for (mode, letter, work) in [(Mode::Enhanced, false, Some(found.clone())), (Mode::Original, true, Some(found.clone())), (Mode::Clean, false, None)] {
                    let mut on = Better::default();
                    on.0[REBUILT] = n == 1;
                    let view = View { mode, facts: facts.clone(), unlisted: if work.is_some() { unlisted.clone() } else { Default::default() }, work, on, ..View::nothing() };
                    let mut s = Inside::default();
                    s.letter = letter;
                    let window = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
                    let mut drawn = Vec::new();
                    // The second time it is known how much room everything takes.
                    for _ in 0..2 {
                        let raw = egui::RawInput { screen_rect: Some(window), ..egui::RawInput::default() };
                        drawn = ctx.run(raw, |ctx| {
                            egui::CentralPanel::default().frame(egui::Frame::none()).show(ctx, |ui| page(ui, window.shrink2(vec2(16.0, 14.0)), &view, &mut s));
                        }).shapes;
                    }
                    let words: Vec<(Rect, String)> = drawn.iter().filter_map(|c| match &c.shape {
                        Shape::Text(t) if !t.galley.text().trim().is_empty() => Some((t.visual_bounding_rect().intersect(c.clip_rect), t.galley.text().to_owned())),
                        _ => None,
                    }).filter(|(r, _)| r.is_positive()).collect();
                    assert!(!words.is_empty(), "{} {w}", path.display());
                    rows += words.len();
                    let clash = |all: &[(Rect, String)]| {
                        // A letter fills whole points, and so it may seem to touch the next one by one of them.
                        let small = |r: &Rect| r.shrink2(vec2(1.0, 1.5));
                        all.iter().enumerate().find_map(|(i, a)| all[i + 1..].iter().find(|b| small(&a.0).intersects(small(&b.0))).map(|b| (a.clone(), b.clone())))
                    };
                    assert_eq!(clash(&words), None, "{} {w} {mode:?}", path.display());
                    assert!(clash(&[words[0].clone(), (words[0].0.translate(vec2(words[0].0.width() - 3.0, 0.0)), String::new())]).is_some());
                    for (r, t) in &words {
                        assert!(window.shrink(16.0).x_range().contains(r.left()) && r.right() <= w - 16.0, "{} {w} {mode:?}: {t} at {r:?}", path.display());
                    }
                }
            }
        }
        println!("{rows} words, {letters} letters");
        assert!(rows > 10_000 && letters > 0, "{rows} {letters}");
    }

    /// At every width of the window and with names of every length, the columns follow each other and leave room for the last.
    #[test]
    fn columns_have_room() {
        for all in (758..2000).step_by(10) {
            for (number, named) in [15.0, 28.0, 50.0].into_iter().flat_map(|n| [None, Some(5.0), Some(60.0), Some(160.0), Some(240.0), Some(900.0)].map(|w| (n, w))) {
                let c = columns(number, named, all as f32);
                assert!(c[0] >= number + 12.0 && c[1] >= c[0] + named.map_or(0.0, |w| w.min(76.0)), "{all} {number} {named:?}: {c:?}");
                assert!(c[1..].windows(2).all(|w| w[1] > w[0] + 20.0), "{all} {number} {named:?}: {c:?}");
                assert!(all as f32 - c[5] >= 140.0, "{all} {number} {named:?}: {c:?}");
            }
        }
    }
}
