//! A window of its own about the song that plays. It is drawn only when something in it changes, and all that takes time is done
//! elsewhere: what it shows is put together by the main window, which also does what is asked for here.
use crate::better::{Better, Does, PARTS};
use crate::details::Facts;
use crate::dots::{Dance, Floor};
use crate::portraits::{Found, Seen};
use crate::song_patterns::{Pointed, Written};
use crate::{clock, colour, glenz, song_patterns, song_samples, song_sound, text, theme, widgets};
use eframe::egui::{self, Align, Color32, ColorImage, FontId, Key, Layout, Painter, Pos2, Rect, Sense, Shape, Stroke, Ui, UiBuilder, Vec2, ViewportCommand, ViewportId, pos2, vec2};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;
use wavelodia::engine::portrait::{DEEPEST, HIGHEST, PLACES, Portrait, frequency};
use wavelodia::engine::{Mode, Place, sounds::Sounds, work::Work};
use wavelodia::listed::Listed;

/// How large it is at first, and at least.
const SIZE: Vec2 = vec2(920.0, 670.0);
const LEAST: Vec2 = vec2(820.0, 600.0);
const HEADER: f32 = 78.0;
/// Around the plates, between them, and within them.
const EDGE: Vec2 = vec2(16.0, 14.0);
pub const GAP: f32 = 12.0;
pub const INSIDE: f32 = 14.0;
/// Where the name of a plate stands below its upper end.
const NAME: f32 = 22.0;

/// Keys that do the same here as in the main window.
const KEYS: [Key; 8] = [Key::Space, Key::Num1, Key::Num2, Key::Num3, Key::B, Key::F, Key::ArrowLeft, Key::ArrowRight];

/// Something that Enhanced does to a song, or would do.
#[derive(Clone, Debug, PartialEq)]
pub struct Deed {
    pub name: &'static str,
    pub what: String,
    pub found: String,
    /// In how many samples.
    pub count: Option<usize>,
    pub on: bool,
}

/// All there is to see.
#[derive(Clone, PartialEq)]
pub struct View {
    pub title: String,
    pub artist: Option<String>,
    pub line: String,
    pub mode: Mode,
    pub preset: String,
    /// Nothing as long as the song is looked through.
    pub deeds: Option<Vec<Deed>>,
    /// Of Original and of Enhanced.
    pub curves: [Found; 3],
    /// What is heard in the one that is measured, and whether dots go with it.
    pub seen: Option<Arc<Seen>>,
    pub dots: bool,
    /// Where the samples end, in kHz, if there are any.
    pub false_above: Option<u32>,
    pub seconds: f64,
    pub facts: Arc<Facts>,
    /// How many samples are heard; none as long as that is not known.
    pub sounds: usize,
    /// What was found in the song, and its sounds if only that tells them. Nothing as long as it is looked through.
    pub work: Option<Arc<Work>>,
    pub unlisted: Arc<Vec<Listed>>,
    /// Which enhancements are on.
    pub on: Better,
    /// Whether there are others in the same file.
    pub tunes: bool,
    /// The song itself, and what is heard of it now. That is only told where somebody looks at the notes.
    pub song: Option<Written>,
    pub place: Option<Place>,
}

#[cfg(test)]
impl View {
    /// For tests, which fill in what they are about.
    pub fn nothing() -> Self {
        Self {
            title: String::new(), artist: None, line: String::new(), mode: Mode::Enhanced, preset: String::new(), deeds: None, curves: Default::default(), seen: None, dots: false,
            false_above: None, seconds: 0.0, facts: Default::default(), sounds: 0, work: None, unlisted: Default::default(), on: Better::default(), tunes: false, song: None, place: None,
        }
    }
}

/// What the main window is to do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ask {
    Close,
    Copy,
    Press(Key),
}

#[derive(Default)]
pub struct Inside {
    view: Option<View>,
    /// Whether there will be one soon.
    opening: bool,
    page: usize,
    /// Whether the page with the samples shows what the composer wrote instead.
    pub letter: bool,
    asks: Vec<Ask>,
    dance: Dance,
    pointed: Option<Pointed>,
    /// When the details were copied last. Not by the time of egui, for each window has its own.
    copied: Option<Instant>,
    /// Whether it has been drawn, where it is, and a picture of it if one was asked for.
    drawn: bool,
    place: Option<(Pos2, Vec2)>,
    picture: Option<Arc<ColorImage>>,
}

#[derive(Default)]
pub struct SongWindow {
    pub open: bool,
    inside: Arc<Mutex<Inside>>,
    /// Where it is to open, if anybody has said so.
    place: Option<(Pos2, Vec2)>,
    /// Whether the main window has taken it for its own.
    #[cfg(windows)]
    pub owned: bool,
    /// The theme its title bar has now. None before one is put on: then it is as Windows makes it.
    pub dressed: Option<(theme::Theme, bool)>,
}

pub fn id() -> ViewportId {
    ViewportId::from_hash_of("song")
}

fn lock(inside: &Mutex<Inside>) -> MutexGuard<'_, Inside> {
    inside.lock().unwrap_or_else(|e| e.into_inner())
}

impl SongWindow {
    /// Opens it over the middle of `around`, or where it was, or closes it.
    pub fn turn(&mut self, around: Option<Rect>) {
        self.open = !self.open;
        if self.open {
            self.place = self.place.or_else(|| around.map(|r| ((r.center() - SIZE * 0.5).max(pos2(0.0, 0.0)), SIZE)));
        } else {
            let mut s = lock(&self.inside);
            self.place = s.place.or(self.place);
            (s.drawn, s.view, s.copied) = (false, None, None);
            drop(s);
            #[cfg(windows)]
            {
                self.owned = false;
            }
        }
    }

    pub fn sized(&mut self, size: Vec2) {
        self.place = Some((pos2(0.0, 0.0), size));
    }

    /// How many of `song_sound::MODES` it shows something about that whole songs are measured for.
    pub fn measures(&self) -> usize {
        if self.open { [2, 0, 3, 0].get(lock(&self.inside).page).copied().unwrap_or(0) } else { 0 }
    }

    /// Whether it shows the notes, which go with the music.
    pub fn rolls(&self) -> bool {
        self.open && lock(&self.inside).page == 3
    }

    /// Whether all of that is known.
    pub fn measured(&self) -> bool {
        let shown = self.measures();
        lock(&self.inside).view.as_ref().is_some_and(|v| v.curves[..shown].iter().all(|c| matches!(c, Found::All(_))))
    }

    pub fn asks(&self) -> Vec<Ask> {
        std::mem::take(&mut lock(&self.inside).asks)
    }

    pub fn drawn(&self) -> bool {
        lock(&self.inside).drawn
    }

    /// Whether it is there, and belongs to the main window where that has to be told.
    pub fn settled(&self) -> bool {
        #[cfg(windows)]
        let owned = self.owned;
        #[cfg(not(windows))]
        let owned = true;
        owned && self.drawn()
    }

    /// The button tells it for a moment.
    pub fn copied(&self, ctx: &egui::Context) {
        lock(&self.inside).copied = Some(Instant::now());
        ctx.request_repaint_of(id());
    }

    pub fn picture(&self) -> Option<Arc<ColorImage>> {
        lock(&self.inside).picture.take()
    }

    /// Has to be told each time as long as it is open. `unseen` is for trying it while somebody does something else.
    pub fn show(&self, ctx: &egui::Context, view: Option<View>, opening: bool, unseen: bool) {
        let mut b = egui::ViewportBuilder::default().with_title(Self::title(view.as_ref())).with_min_inner_size(LEAST).with_icon(crate::icon());
        let (at, size) = self.place.map_or((None, SIZE), |(at, size)| (Some(at), size));
        b = b.with_inner_size(size.max(LEAST));
        if unseen {
            b = b.with_active(false).with_position([-20_000.0, 0.0]);
        } else if let Some(at) = at {
            b = b.with_position(at);
        }
        let mut s = lock(&self.inside);
        if !s.drawn && cfg!(windows) {
            b = hidden(b);
        }
        if s.view != view || s.opening != opening {
            if s.view.as_ref().map(|v| &v.song) != view.as_ref().map(|v| &v.song) {
                // What the mouse pointed at was in another song.
                s.pointed = None;
            }
            (s.view, s.opening) = (view, opening);
            if !s.dance.moves {
                ctx.request_repaint_of(id());
            }
        }
        if s.dance.moves {
            // The two take turns. If this window asked for itself, the one behind it would never be drawn, for Windows takes the one in
            // front first. Without a delay it would be drawn twice.
            ctx.request_repaint_after_for(std::time::Duration::from_millis(1), id());
            ctx.request_repaint();
        }
        drop(s);
        let inside = self.inside.clone();
        ctx.show_viewport_deferred(id(), b, move |ctx, _| draw(ctx, &inside));
    }

    pub fn title(view: Option<&View>) -> String {
        view.map_or("Wavelodia".to_owned(), |v| text::titled(&v.title))
    }
}

/// Windows fills a window with white until there is something in it, which takes a third of a second. `draw` shows it.
fn hidden(b: egui::ViewportBuilder) -> egui::ViewportBuilder {
    // This is asked for again with every picture until the main window has drawn itself anew. egui looks whether it is `active` to see
    // whether it is hidden already, and would hide it once more after `draw` has shown it. `taskbar::belongs` makes it the active one.
    b.with_visible(false).with_active(false)
}

/// Which of `PARTS` come first: those that tell most about this very song, and last those that find something in nearly all.
const FIRST: [usize; PARTS.len()] = [16, 13, 18, 17, 10, 8, 15, 9, 6, 11, 14, 12, 4, 5, 0, 7, 2, 3, 1];

/// What there is to tell about a song. `better` is what is on. What finds nothing to do is left out.
pub fn deeds(s: &Sounds, edge: f32, does: &[Does; PARTS.len()], better: Better, recorded: bool) -> Vec<Deed> {
    let mut all = Vec::new();
    if let Some(top) = ends(s, recorded) {
        // It belongs to how samples are read, and has no switch.
        all.push(Deed { name: text::TREBLE_MADE, what: text::treble_made(top), found: text::above(top), count: None, on: true });
    }
    for i in FIRST {
        let (part, on) = (&PARTS[i], better.0[i]);
        let (found, count) = match does[i] {
            _ if Better::idle(i, recorded).is_some() => continue,
            Does::Nothing => continue,
            Does::Waits => (text::NEEDS_SYNTHS.to_owned(), None),
            Does::Something => (text::WORKS.to_owned(), None),
            Does::In(some, all) => (text::in_samples(some, all), Some(some)),
        };
        all.push(if (part.name, part.hint) == text::TREBLE {
            let top = (edge / 1000.0).round() as u32;
            Deed { name: part.name, what: text::treble_regrown(top), found: text::above(top), count, on }
        } else {
            Deed { name: part.name, what: part.hint.to_owned(), found, count, on }
        });
    }
    all
}

/// Where the treble of the samples ends, in kHz, if there is room for more above it.
pub fn ends(s: &Sounds, recorded: bool) -> Option<u32> {
    let top = (s.top / 1000.0).round().max(1.0) as u32;
    (!recorded && s.top > 0.0 && s.rates[1] > 0.0 && top < 18).then_some(top)
}

fn draw(ctx: &egui::Context, inside: &Mutex<Inside>) {
    let mut s = lock(inside);
    if !s.drawn {
        // It is done when this picture is there.
        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
    }
    s.drawn = true;
    let (shut, pressed, picture, place) = ctx.input(|i| {
        let v = i.viewport();
        let picture = i.raw.events.iter().find_map(|e| if let egui::Event::Screenshot { image, .. } = e { Some(image.clone()) } else { None });
        let place = v.outer_rect.zip(v.inner_rect).filter(|_| v.minimized != Some(true)).map(|(o, i)| (o.min, i.size()));
        (v.close_requested() || i.key_pressed(Key::Escape), KEYS.into_iter().filter(|k| i.key_pressed(*k)).collect::<Vec<_>>(), picture, place)
    });
    s.picture = picture.or(s.picture.take());
    s.place = place.or(s.place);
    if shut {
        s.asks.push(Ask::Close);
    }
    s.asks.extend(pressed.into_iter().map(Ask::Press));
    egui::CentralPanel::default().frame(egui::Frame::none().fill(colour::background())).show(ctx, |ui| {
        theme::ground(ui.painter(), ui.max_rect());
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        let r = ui.max_rect();
        let Some(view) = s.view.clone() else {
            widgets::level(ui.painter(), r.center(), Align::Center, if s.opening { text::OPENING } else { text::NO_SONG }, 15.0, colour::quiet());
            return;
        };
        let before = s.page;
        header(ui, r.with_max_y(r.top() + HEADER), &view, &mut s.page);
        if s.page != before {
            // The main window tells what the other page needs.
            ctx.request_repaint_of(ViewportId::ROOT);
        }
        let body = Rect::from_min_max(pos2(r.left(), r.top() + HEADER), r.max).shrink2(EDGE);
        let mut dance = std::mem::take(&mut s.dance);
        dance.moves = false;
        let glimpse = view.seen.as_ref().filter(|_| view.dots).and_then(|s| s.last());
        let mut floor = Floor { dance: &mut dance, curves: &view.curves, glimpse, now: ctx.input(|i| i.time), on: view.dots };
        // All of it lies on plates like those around the pictures of the sound.
        let _glass = theme::on_glass();
        match s.page {
            0 => overview(ui, body, &view, &mut s, &mut floor),
            1 => song_samples::page(ui, body, &view, &mut s),
            2 => song_sound::page(ui, body, &view, &mut floor),
            _ => song_patterns::page(ui, body, &view, &mut s.pointed),
        }
        s.dance = dance;
    });
    if !s.asks.is_empty() {
        ctx.request_repaint_of(ViewportId::ROOT);
    }
}

fn header(ui: &mut Ui, r: Rect, view: &View, page: &mut usize) {
    const PAGE: f32 = 112.0;
    let [top, bottom] = if theme::now() != theme::Theme::Usual { colour::band() } else { [colour::shade(0.265, 0.024), colour::shade(0.205, 0.022)] };
    widgets::gradient(ui.painter(), r, top, bottom);
    theme::over_band(ui.painter(), r);
    if glenz::on() {
        glenz::below(ui.painter(), r);
    }
    let pages = Rect::from_min_size(pos2(r.right() - EDGE.x - PAGE * 4.0 - 6.0, r.center().y - 19.0), vec2(PAGE * 4.0 + 6.0, 38.0));
    let lcd = Rect::from_min_max(pos2(r.left() + EDGE.x, r.top() + 9.0), pos2((r.left() + EDGE.x + 396.0).min(pages.left() - 20.0), r.bottom() - 9.0));
    let p = ui.painter().clone();
    crate::glass(&p, lcd);
    let on = theme::on_glass();
    let (glow, dim) = (theme::letters(), theme::letters().gamma_multiply(0.7));
    let (left, right) = (lcd.left() + INSIDE, lcd.right() - INSIDE);
    let [upper, lower] = [lcd.top() + 20.5, lcd.top() + 43.5];
    // The artist gives way first, and then the title ends in dots.
    let beside = view.artist.as_deref().map_or(0.0, |a| wide(&p, a, 15.0) + 12.0);
    let long = wide(&p, &view.title, 18.0);
    let artist = view.artist.as_deref().filter(|_| left + long + beside <= right);
    let title = line(&p, pos2(left, upper), &view.title, &[18.0, 16.0], glow, right - left);
    if let Some(a) = artist {
        widgets::level(&p, pos2(title.right() + 12.0, upper), Align::Min, a, 15.0, dim);
    }
    let below = match view.artist.as_deref().filter(|_| artist.is_none()) {
        Some(a) => format!("{a}  \u{b7}  {}", view.line),
        None => view.line.clone(),
    };
    let second = line(&p, pos2(left, lower), &below, &[13.0], dim, right - left);
    if long > right - left || second.width() >= right - left - 1.0 {
        ui.interact(lcd, ui.id().with("called"), Sense::hover()).on_hover_text(format!("{}\n{below}", view.title));
    }
    drop(on);
    ui.allocate_new_ui(UiBuilder::new().max_rect(pages), |ui| {
        let samples = song_samples::count(view).map_or(String::new(), text::number);
        if let Some(i) = widgets::pieces_with(ui, &text::PAGES, &["", &samples, "", ""], *page, pages.size(), |_| "") {
            *page = i;
        }
    });
}

pub fn wide(p: &Painter, words: &str, size: f32) -> f32 {
    p.layout_no_wrap(words.to_owned(), FontId::proportional(size), Color32::WHITE).size().x
}

/// One line that begins at `at` and has so much room, with the middle of its capitals there.
pub fn line(p: &Painter, at: Pos2, words: &str, sizes: &[f32], ink: Color32, room: f32) -> Rect {
    let size = sizes.iter().copied().find(|s| wide(p, words, *s) <= room).unwrap_or(sizes[sizes.len() - 1]);
    widgets::place(p, at, Align::Min, widgets::fitted(p, words, &[size], ink, room), size, ink)
}

fn overview(ui: &mut Ui, r: Rect, view: &View, s: &mut Inside, floor: &mut Floor) {
    const LINE: f32 = 24.5;
    let lines = view.facts.left.len().max(view.facts.right.len() + 1);
    let details = r.with_min_y(r.bottom() - 48.0 - LINE * lines as f32 - 9.0);
    let above = r.with_max_y(details.top() - GAP);
    let left = above.with_max_x(above.left() + ((above.width() - GAP) * 0.604).round());
    done(ui, left, view);
    curves(ui, above.with_min_x(left.right() + GAP), view, floor);
    known(ui, details, LINE, view, s);
}

/// The name of a plate, and something quiet at the other end of that line.
pub fn named(ui: &Ui, r: Rect, name: &str, beside: &str) {
    let p = ui.painter();
    widgets::card(p, r);
    let y = r.top() + NAME;
    let title = widgets::level(p, pos2(r.left() + INSIDE, y), Align::Min, name, 14.0, colour::text());
    let room = r.right() - INSIDE - title.right() - 16.0;
    let words = widgets::fitted(p, beside, &[12.5], colour::quiet(), room);
    widgets::place(p, pos2(r.right() - INSIDE, y), Align::Max, words, 12.5, colour::quiet());
}

const ROW: f32 = 42.0;
/// Below the name of the plate, for the line with those that have no row of their own, and around the line between the two halves.
const TOP: f32 = 38.0;
const ALSO: f32 = 19.0;
const BETWEEN: f32 = 41.0;
const BOTTOM: f32 = 9.0;

/// How many of those that are on, and of those that are off, get a row of their own. The first are told first, and a few of
/// both halves as long as there is room. `lines` tells how many lines the names of all others take.
fn share(on: usize, off: usize, room: f32, lines: &dyn Fn(bool, usize) -> usize) -> [usize; 2] {
    let needs = |[a, b]: [usize; 2]| {
        let also = |half: bool, rows: usize, all: usize| if rows < all { lines(half, rows) as f32 * ALSO + 6.0 } else { 0.0 };
        let first = if on == 0 { ROW } else { a as f32 * ROW + also(true, a, on) };
        TOP + first + if off == 0 { 0.0 } else { BETWEEN + b as f32 * ROW + also(false, b, off) } + BOTTOM
    };
    let mut rows = [0, 0];
    let wanted = [0, 0, 1, 0, 1].into_iter().chain((0..2 * on.max(off)).map(|i| i % 2));
    for half in wanted {
        let mut more = rows;
        more[half] += 1;
        if more[0] <= on && more[1] <= off && needs(more) <= room {
            rows = more;
        }
    }
    rows
}

/// What each of the names that follow each other in a line is called, with a dot before the next one.
fn names<'a>(all: &'a [&'a Deed], counted: bool) -> Vec<(String, &'a Deed)> {
    all.iter().map(|d| (d.count.filter(|_| counted).map_or(d.name.to_owned(), |n| format!("{} {n}", d.name)), *d)).collect()
}

/// Where each of these words goes, one after the other with a dot between them, and how many lines that takes.
fn flowing(widths: &[f32], first: f32, room: f32, dot: f32) -> (Vec<(usize, f32)>, usize) {
    let (mut at, mut x) = (Vec::new(), first);
    let mut line = 0;
    for (i, w) in widths.iter().enumerate() {
        if i > 0 && x + w > room {
            (line, x) = (line + 1, 0.0);
        }
        at.push((line, x));
        x += w + dot;
    }
    (at, line + 1)
}

fn done(ui: &mut Ui, r: Rect, view: &View) {
    let heard = view.mode == Mode::Enhanced;
    let beside = if heard { text::with_preset(&view.preset) } else { text::you_hear(view.mode.title()) };
    named(ui, r, if heard { text::DOES_NOW } else { text::WOULD_DO }, &beside);
    let p = ui.painter().with_clip_rect(r.shrink(1.0));
    let (left, right) = (r.left() + INSIDE, r.right() - INSIDE);
    let words = left + 20.0;
    let Some(deeds) = &view.deeds else {
        widgets::level(&p, pos2(left, r.top() + TOP + ROW * 0.5), Align::Min, text::LOOKING_THROUGH, 12.5, colour::quiet());
        return;
    };
    let (on, off): (Vec<&Deed>, Vec<&Deed>) = deeds.iter().partition(|d| d.on);
    let dot = wide(&p, "  \u{b7}  ", 12.5);
    let before = |half: bool| wide(&p, if half { text::ALSO_AT_WORK } else { text::ALSO_THERE }, 12.5) + 10.0;
    let widths = |half: bool, from: usize| names(if half { &on[from..] } else { &off[from..] }, !half).iter().map(|n| wide(&p, &n.0, 12.5)).collect::<Vec<_>>();
    let [a, b] = share(on.len(), off.len(), r.height(), &|half, from| flowing(&widths(half, from), before(half), right - words, dot).1);
    let mut y = r.top() + TOP;
    let half = |ui: &Ui, y: &mut f32, all: &[&Deed], rows: usize, lit: bool| {
        for d in &all[..rows] {
            let row = Rect::from_min_max(pos2(left, *y), pos2(right, *y + ROW));
            let at_work = lit && heard;
            widgets::light(&p, pos2(left + 4.0, row.center().y), at_work);
            let found = widgets::level(&p, pos2(right, row.center().y), Align::Max, &d.found, 13.0, if at_work { colour::accent() } else { colour::quiet() });
            let room = found.left() - 16.0 - words;
            widgets::level(&p, pos2(words, row.center().y - 8.5), Align::Min, d.name, 13.5, if at_work { colour::text() } else { colour::quiet() });
            line(&p, pos2(words, row.center().y + 9.0), &d.what, &[12.5, 12.0], colour::quiet(), room);
            if wide(&p, &d.what, 12.0) > room {
                ui.interact(row, ui.id().with(("deed", d.name)), Sense::hover()).on_hover_text(&d.what);
            }
            *y += ROW;
        }
        if rows < all.len() {
            let rest = names(&all[rows..], !lit);
            let widths: Vec<f32> = rest.iter().map(|n| wide(&p, &n.0, 12.5)).collect();
            let (at, lines) = flowing(&widths, before(lit), right - words, dot);
            let middle = |line: usize| *y + 6.0 + ALSO * (line as f32 + 0.5);
            widgets::level(&p, pos2(words, middle(0)), Align::Min, if lit { text::ALSO_AT_WORK } else { text::ALSO_THERE }, 12.5, if lit && heard { colour::text() } else { colour::quiet() });
            for (i, ((name, d), (row, x))) in rest.iter().zip(&at).enumerate() {
                let spot = Rect::from_min_size(pos2(words + x, middle(*row) - ALSO * 0.5), vec2(widths[i], ALSO));
                let over = ui.interact(spot, ui.id().with(("deed", d.name)), Sense::hover());
                let shown = widgets::level(&p, spot.left_center(), Align::Min, name, 12.5, if over.hovered() { colour::text() } else { colour::quiet() });
                if at.get(i + 1).is_some_and(|next| next.0 == *row) {
                    widgets::level(&p, pos2(shown.right() + dot * 0.5, middle(*row)), Align::Center, "\u{b7}", 12.5, colour::quiet());
                }
                over.on_hover_text(match d.count {
                    Some(_) => format!("{} ({})", d.what, d.found),
                    None => d.what.clone(),
                });
            }
            *y += 6.0 + ALSO * lines as f32;
        }
    };
    if on.is_empty() {
        let none = if off.is_empty() { text::NONE_AT_ALL } else { text::NONE_AT_WORK };
        line(&p, pos2(left, y + ROW * 0.5), none, &[12.5, 12.0, 11.5], colour::quiet(), right - left);
        y += ROW;
    }
    half(ui, &mut y, &on, a, true);
    if !off.is_empty() {
        p.hline(theme::inside(r, 1.0).x_range(), y + 10.0, Stroke::new(1.0_f32, colour::line()));
        widgets::level(&p, pos2(left, y + 26.0), Align::Min, text::OFF_NOW, 12.0, colour::quiet());
        y += BETWEEN;
        half(ui, &mut y, &off, b, false);
    }
}

/// How far down the lines go, in steps of 6 or 12 dB below the strongest place.
pub fn floor(lowest: f32) -> (i32, i32) {
    let down = (-lowest).clamp(12.0, 72.0);
    let step = if down <= 30.0 { 6 } else { 12 };
    (step * (down / step as f32).ceil() as i32, step)
}

fn curves(ui: &mut Ui, r: Rect, view: &View, dots: &mut Floor) {
    named(ui, r, text::TWO_CURVES, "");
    let p = ui.painter().clone();
    let (left, right) = (r.left() + INSIDE, r.right() - INSIDE);
    let modes = [Mode::Original, Mode::Enhanced];
    let ready: [Option<&Portrait>; 2] = std::array::from_fn(|i| if let Found::All(Some(p)) = &view.curves[i] { Some(&**p) } else { None });
    let silent = view.curves[..2].contains(&Found::All(None));
    // Whichever is not known yet is what the words below are about.
    let going = view.curves[..2].iter().position(|c| !matches!(c, Found::All(_)));
    let words = match going {
        _ if silent => text::NOTHING_HEARD.to_owned(),
        Some(i) => match view.curves[i] {
            Found::So(at) => text::measuring(modes[i].title(), &clock(at.min(view.seconds)), &clock(view.seconds)),
            _ => text::MEASURE_SOON.to_owned(),
        },
        None => text::curves(view.false_above),
    };
    // They have the room of the longest, so that nothing moves when they change.
    let laid = |words: String| p.layout(words, FontId::proportional(12.5), colour::quiet(), right - left);
    let (all, words) = (laid(text::curves(view.false_above)), laid(words));
    let below = r.bottom() - 12.0 - all.size().y;
    p.galley(pos2(left, below), words, colour::quiet());
    let legend = below - 16.0;
    let plot = Rect::from_min_max(pos2(left + 34.0, r.top() + 46.0), pos2(right - 10.0, legend - 34.0));
    if plot.height() < 40.0 {
        return;
    }
    // Both are held against their own loudness, and the strongest place of the two is nought.
    let heights: Vec<Vec<f32>> = ready.iter().map(|p| p.map_or(Vec::new(), |p| p.strength.iter().map(|s| s - p.level.loud).collect())).collect();
    let top = heights.iter().flatten().copied().fold(f32::MIN, f32::max);
    let heights: Vec<Vec<f32>> = heights.into_iter().map(|h| h.into_iter().map(|v| v - top).collect()).collect();
    let (down, step) = floor(if ready.iter().any(Option::is_some) { heights.iter().flatten().copied().fold(0.0, f32::min) } else { -24.0 });
    let x = |hz: f64| plot.left() + plot.width() * ((hz / DEEPEST).ln() / (HIGHEST / DEEPEST).ln()) as f32;
    let y = |v: f32| plot.top() + plot.height() * (-v / down as f32).clamp(0.0, 1.0);
    let grid = Stroke::new(1.0_f32, colour::shade(0.27, 0.02));
    for v in (0..=down).step_by(step as usize) {
        let y = y(-v as f32);
        p.hline(plot.x_range(), y, grid);
        widgets::level(&p, pos2(plot.left() - 7.0, y), Align::Max, &if v == 0 { "0".to_owned() } else { format!("{}{v}", text::MINUS) }, 10.5, colour::quiet());
    }
    for (hz, name) in [(100.0, "100 Hz"), (300.0, ""), (1000.0, "1 kHz"), (3000.0, ""), (10_000.0, "10 kHz")] {
        p.vline(x(hz), plot.y_range(), grid);
        widgets::level(&p, pos2(x(hz), plot.bottom() + 11.0), Align::Center, name, 10.5, colour::quiet());
    }
    let points: Vec<Vec<Pos2>> = heights.iter().map(|h| h.iter().enumerate().map(|(i, v)| pos2(x(frequency(i)), y(*v))).collect()).collect();
    let seen = dots.dance(&p, song_sound::places(plot), "both", &[0, 1], |i| song_sound::shares(|n| heights[i][n], [-down as f32, 0.0]), |g| song_sound::heard(g, down as f32));
    if let [a, b] = &points[..] {
        // What lies between them, in strips, for the two cross each other.
        let mut between = egui::Mesh::default();
        for (a, b) in a.windows(2).zip(b.windows(2)) {
            let n = between.vertices.len() as u32;
            for at in [a[0], b[0], a[1], b[1]] {
                between.colored_vertex(at, colour::accent().gamma_multiply(0.16));
            }
            between.add_triangle(n, n + 1, n + 2);
            between.add_triangle(n + 1, n + 2, n + 3);
        }
        song_sound::part(&p, plot, seen[0].min(seen[1])).add(between);
    }
    for (i, points) in points.iter().enumerate().filter(|p| !p.1.is_empty()) {
        song_sound::part(&p, plot, seen[i]).add(Shape::line(points.clone(), Stroke::new(2.0_f32, colour::mode(modes[i]))));
    }
    song_sound::analyzing(&p, plot, &view.curves, &[0, 1], !dots.on && !ready.iter().any(Option::is_some));
    let at = ui.interact(plot, ui.id().with("curves"), Sense::hover()).hover_pos().filter(|_| ready.iter().any(Option::is_some));
    let at = at.map(|c| (0..PLACES).min_by(|a, b| (x(frequency(*a)) - c.x).abs().total_cmp(&(x(frequency(*b)) - c.x).abs())).unwrap_or(0));
    if let Some(i) = at {
        p.vline(x(frequency(i)), plot.y_range(), Stroke::new(1.0_f32, colour::quiet()));
        for (points, m) in points.iter().zip(modes).filter(|p| !p.0.is_empty()) {
            p.circle(points[i], 3.5, colour::mode(m), Stroke::new(1.5_f32, colour::card()));
        }
        widgets::level(&p, pos2(right, legend), Align::Max, &text::at_frequency(frequency(i)), 12.5, colour::text());
    }
    // The numbers have their room also when there are none, so that nothing moves.
    let mut from = left;
    for (i, m) in modes.into_iter().enumerate() {
        let known = ready[i].is_some();
        p.rect_filled(Rect::from_center_size(pos2(from + 7.0, legend), vec2(14.0, 3.0)), 1.5, colour::mode(m).gamma_multiply(if known { 1.0 } else { 0.35 }));
        let name = widgets::level(&p, pos2(from + 21.0, legend), Align::Min, m.title(), 12.5, colour::quiet());
        let number = widgets::counted_width(&p, &text::decibels(-88.8), 12.5);
        if let Some(v) = at.and_then(|at| heights[i].get(at)) {
            widgets::count(&p, pos2(name.right() + 7.0 + number, legend), &text::decibels(*v), 12.5, colour::text());
        }
        from = name.right() + 7.0 + number + 14.0;
    }
    if let Some(Found::So(at)) = going.map(|i| &view.curves[i]) {
        let bar = Rect::from_min_size(pos2(left, r.bottom() - 11.0), vec2(right - left, 3.0));
        p.rect_filled(bar, 1.5, colour::well());
        let share = (at / view.seconds.max(1.0)).clamp(0.0, 1.0) as f32;
        p.rect_filled(bar.with_max_x(bar.left() + bar.width() * share), 1.5, colour::accent());
    }
}

fn known(ui: &mut Ui, r: Rect, high: f32, view: &View, s: &mut Inside) {
    named(ui, r, text::DETAILS, "");
    let button = Rect::from_min_size(pos2(r.right() - INSIDE - 110.0, r.top() + 10.0), vec2(110.0, 26.0));
    let fresh = s.copied.is_some_and(|t| t.elapsed().as_secs_f32() < 2.0);
    if fresh {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
    }
    ui.allocate_new_ui(UiBuilder::new().max_rect(button).layout(Layout::left_to_right(Align::Min)), |ui| {
        if widgets::button(ui, if fresh { text::COPIED_NOW } else { text::COPY }, button.width(), button.height()).clicked() {
            s.asks.push(Ask::Copy);
        }
    });
    // The words of a fact one after the other, and whether they are only said beside it.
    type Told<'a> = (&'a str, Vec<(String, bool)>, String);
    let told = |all: &'_ [crate::details::Fact]| all.iter().map(|f| {
        let mut words = vec![(f.is.clone(), false)];
        words.extend(Some((f.note.clone(), true)).filter(|n| !n.0.is_empty()));
        (f.what, words, f.whole.clone())
    }).collect::<Vec<Told>>();
    let (facts, mut right) = (told(&view.facts.left), told(&view.facts.right));
    if let Some((_, words, _)) = right.iter_mut().find(|f| f.0 == text::FILE_SIZE).filter(|_| (1..view.facts.samples).contains(&view.sounds)) {
        words.push((text::samples_heard(view.sounds), true));
    }
    right.insert(right.len().min(1), (text::LOUDNESS, loudness(&view.curves), text::LOUDNESS_WHAT.to_owned()));
    let column = (r.width() - INSIDE * 2.0 - 28.0) * 0.5;
    let p = ui.painter().clone();
    for (x, facts) in [(r.left() + INSIDE, facts), (r.left() + INSIDE + column + 28.0, right)] {
        for (i, (what, words, whole)) in facts.into_iter().enumerate() {
            let y = r.top() + 48.0 + high * (i as f32 + 0.5);
            widgets::level(&p, pos2(x, y), Align::Min, what, 13.0, colour::quiet());
            let (mut from, end) = (x + 84.0, x + column);
            let mut cut = false;
            for (i, (word, aside)) in words.iter().enumerate() {
                let (size, ink) = if *aside { (12.0, colour::quiet()) } else { (13.0, colour::text()) };
                // Only the first is ever cut. What does not fit after it is left out.
                let fits = wide(&p, word, size) <= end - from;
                cut |= !fits;
                if fits || i == 0 {
                    from = line(&p, pos2(from, y), word, &[size], ink, end - from).right() + if *aside { 14.0 } else { 7.0 };
                }
            }
            let whole = if cut && whole.is_empty() { words.iter().map(|w| &*w.0).collect::<Vec<_>>().join(" ") } else { whole };
            if !whole.is_empty() {
                let spot = Rect::from_min_max(pos2(x, y - high * 0.5), pos2(end, y + high * 0.5));
                ui.interact(spot, ui.id().with(("fact", what)), Sense::hover()).on_hover_text(whole);
            }
        }
    }
}

/// Of both, as far as they are measured.
fn loudness(curves: &[Found; 3]) -> Vec<(String, bool)> {
    let of = |f: &Found| match f {
        Found::All(Some(p)) => text::decibels(p.level.loud),
        Found::All(None) => "\u{2013}".to_owned(),
        Found::Nothing | Found::So(_) => "\u{2026}".to_owned(),
    };
    let [a, b] = [of(&curves[0]), of(&curves[1])];
    vec![(format!("{a} {}", text::LUFS), false), (Mode::Original.title().to_owned(), true), (b, false), (Mode::Enhanced.title().to_owned(), true)]
}

/// Asks for a picture of the window, which comes to `picture`.
pub fn picture(ctx: &egui::Context) {
    ctx.send_viewport_cmd_to(id(), ViewportCommand::Screenshot);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// It was seen for a moment and then gone, while the main window took it for open.
    #[test]
    fn once_shown_it_is_not_hidden_again() {
        let plain = || egui::ViewportBuilder::default().with_title("a song").with_inner_size(SIZE);
        let mut window = hidden(plain());
        assert_eq!(window.visible, Some(false));
        for next in [hidden(plain()), hidden(plain()), plain(), plain()] {
            let (commands, anew) = window.patch(next);
            assert!(commands.is_empty() && !anew, "{commands:?}, made anew: {anew}");
        }
    }

    #[test]
    fn each_part_has_its_place() {
        let mut all = FIRST;
        all.sort_unstable();
        assert_eq!(all, std::array::from_fn(|i| i));
    }

    #[test]
    fn only_what_finds_something_is_told() {
        let mut does = [Does::Nothing; PARTS.len()];
        let s = Sounds { top: 8200.0, rates: [4000.0, 16_000.0], ..Sounds::default() };
        let told = |s: &Sounds, edge, does: &_, better, recorded| deeds(s, edge, does, better, recorded).iter().map(|d| format!("{}{}: {}", if d.on { "" } else { "off " }, d.name, d.found)).collect::<Vec<_>>();
        assert_eq!(told(&s, 0.0, &does, Better::default(), false), ["Treble: above 8 kHz"]);
        assert!(told(&Sounds { synths: true, ..Sounds::default() }, 0.0, &does, Better::default(), false).is_empty(), "a synthesizer has no samples that end");
        assert!(told(&Sounds { top: 19_000.0, ..s }, 0.0, &does, Better::default(), false).is_empty(), "nothing is missing above that");
        for (name, finds) in [("Balance", Does::Something), ("Click-free loops", Does::In(2, 22)), ("Less hiss", Does::In(4, 22)), ("Rebuilt synths", Does::In(3, 22)), ("New treble", Does::Something)] {
            does[PARTS.iter().position(|p| p.name == name).unwrap()] = finds;
        }
        assert_eq!(told(&s, 0.0, &does, Better::default(), false), ["Treble: above 8 kHz", "off Rebuilt synths: in 3 of 22 samples", "off Less hiss: in 4 of 22 samples", "Click-free loops: in 2 of 22 samples", "Balance: applies"]);
        assert!(told(&s, 0.0, &does, Better([false; PARTS.len()]), false)[1..].iter().all(|d| d.starts_with("off ")));
        assert_eq!(told(&s, 15_700.0, &does, Better::default(), true), ["New treble: above 16 kHz", "Balance: applies"]);
    }

    /// Whatever there is to tell and however little room, nothing goes over the edge that could be left out, and what has no row
    /// is told in the line below.
    #[test]
    fn as_much_is_told_as_has_room() {
        let lines = |_: bool, from: usize| if from == 0 { 2 } else { 1 };
        assert_eq!(share(8, 6, 358.0, &lines), [3, 2]);
        assert_eq!(share(2, 0, 358.0, &lines), [2, 0]);
        assert_eq!(share(0, 3, 358.0, &lines), [0, 3]);
        assert_eq!(share(3, 2, 1000.0, &lines), [3, 2]);
        for on in 0..=16 {
            for off in 0..=16 - on {
                let mut before = [0, 0];
                for room in (200..1200).step_by(7) {
                    let [a, b] = share(on, off, room as f32, &lines);
                    assert!(a <= on && b <= off);
                    assert!(a + b >= before[0] + before[1], "{on} {off} {room}");
                    before = [a, b];
                }
                assert_eq!(before, [on, off]);
            }
        }
    }

    #[test]
    fn names_go_on_in_the_next_line() {
        assert_eq!(flowing(&[30.0, 30.0, 30.0], 20.0, 100.0, 5.0), (vec![(0, 20.0), (0, 55.0), (1, 0.0)], 2));
        assert_eq!(flowing(&[300.0], 20.0, 100.0, 5.0).1, 1);
        assert_eq!(flowing(&[], 20.0, 100.0, 5.0), (vec![], 1));
    }

    #[test]
    fn the_scale_fits_what_is_shown() {
        assert_eq!([-3.0, -20.0, -24.0, -30.0, -31.0, -55.0, -200.0].map(floor), [(12, 6), (24, 6), (24, 6), (30, 6), (36, 12), (60, 12), (72, 12)]);
    }

    #[test]
    fn numbers_are_written_as_they_are_read() {
        assert_eq!([-14.72, -0.04, 0.0, 2.66].map(text::decibels), ["\u{2013}14.7", "0.0", "0.0", "2.7"]);
        assert_eq!([31.6, 440.0, 1234.0, 19_000.0].map(text::at_frequency), ["30 Hz", "440 Hz", "1.2 kHz", "19.0 kHz"]);
    }
}
