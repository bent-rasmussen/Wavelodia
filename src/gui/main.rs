#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! The window.
mod ahead;
mod better;
mod colour;
mod details;
mod dots;
mod drawn;
mod ears;
mod even;
mod favourites;
mod gaps;
mod glenz;
mod groups;
mod history;
mod keeper;
mod knobs;
mod lamp;
mod last;
mod line;
mod loading;
mod logo;
mod mini;
mod newer;
mod oklch;
mod playlist;
mod portraits;
mod rack;
mod rest;
mod sand;
mod scan;
mod scope;
#[cfg(windows)]
mod shelf;
mod sieve;
mod solo;
mod song_patterns;
mod song_samples;
mod song_sound;
mod song_window;
mod songs;
mod still;
mod stone;
#[cfg(windows)]
mod taskbar;
mod text;
mod theme;
mod trail;
mod visuals;
mod waiting;
mod ways;
mod widgets;

use eframe::egui::{self, Align, Align2, Color32, FontFamily, FontId, Key, Layout, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use wavelodia::preset::{self, Preset, Sound};
use wavelodia::tags::{Made, Tags};
use wavelodia::engine::{restore::Recipe, work::{Rebuilt, Work}, Amiga, Mode, Stage, Options, Player, Block, Quality, file_gain, loudness::Level};
use wavelodia::live::{Beside, FULL_RATE, Live, Order, State};
use wavelodia::{Audible, file, guarded};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use ahead::{Ahead, Coming};
use better::{Better, Does, PARTS};
use groups::{Group, Groups};
use theme::Plates as _;
use ears::Ears;
use even::{Job, Levels};
use favourites::{Change, Favourites, Known, Mark, Scribe};
use history::{Historian, History, Listening};
use trail::{Stop, Trail};
use keeper::Keeper;
use knobs::Knobs;
use loading::{Loaded, Loading, Outcome, Working};
use playlist::Entry;
use portraits::Portraits;
use rack::Rack;
use logo::Picture;
use mini::Mini;
use newer::News;
use solo::Solo;
use song_window::{Ask, SongWindow, View};
use songs::{Arranged, Line, Played, Reading, Root, Row, Songs, Sort, TOPS, Under, Watch};
use widgets::Sign;

#[cfg(windows)]
#[global_allocator]
static MEMORY: shelf::Shelf = shelf::Shelf::new();

/// Where it is written down what played last, which enhancements are on, for whom the voices are around the head, and how
/// the knobs stand.
const KEPT: [&str; 5] = ["last", "enhancements", "filter", "headphones", "knobs"];

/// What was found out about a song, which of its tunes was meant, and what is to happen to its stars. The last is its name.
type Marking = (Result<Known, String>, Option<usize>, Change, String);

/// What to do with a chosen file.
enum Wish {
    Song,
    /// It takes the place of all that is open.
    Folder,
    /// It lies beside what is open.
    More,
    Save(Box<Render>),
    /// The songs that are shown, as a playlist.
    Keep,
}

/// What a click in the list is for.
#[derive(Clone, Copy)]
enum Act {
    /// The keys are to go on from this line, and + and - are for it.
    Select(Row),
    /// Opens a folder or closes it.
    Turn(usize),
    /// One of those that are open is to go from the list.
    Close(usize),
    /// Nothing of this folder is to be in the list any more.
    Leave(usize),
    Play(usize),
    Tune(usize),
    /// A song is a favourite, or this tune of it, or no longer.
    Star(usize, Option<usize>),
    /// What is known about a song goes to the clipboard.
    Copy(usize),
    /// A song, or one of its tunes, is to be played next, or after all others that wait.
    Queue(usize, Option<usize>, bool),
}

/// The name of a song, and what is known about it.
type Copied = (String, Result<String, String>);

/// What a song is called, and which tune of it.
fn named(s: &Stop) -> String {
    let name = wavelodia::title(&s.path);
    if s.tune > 0 { format!("{name}  #{}", s.tune + 1) } else { name }
}

/// Dialogs run beside the window. On some desktops it is taken for dead if it stops for one.
struct Asked {
    /// Nothing if there could be no dialog.
    answer: std::sync::mpsc::Receiver<Option<Option<PathBuf>>>,
    wish: Wish,
}

/// What an export will be of, whatever has begun to play since.
struct Render {
    /// The type of file that was asked for.
    kind: &'static str,
    song: Arc<wavelodia::Song>,
    from: PathBuf,
    mode: Mode,
    seconds: f64,
    bits: u16,
    options: Options,
}

#[derive(Default)]
struct Export {
    /// Thousandths done.
    done: AtomicU32,
    stop: AtomicBool,
    result: Mutex<Option<Result<PathBuf, String>>>,
}

struct App {
    live: Result<Live, String>,
    loaded: Option<Loaded>,
    /// The one that comes when it is ready, and the one after this, made ready in good time.
    loading: Option<Loading>,
    /// Which enhancements find something to do in the song that plays.
    work: Option<Working>,
    next: Option<Loading>,
    songs: Songs,
    /// What comes after this song, and before it.
    ahead: Ahead,
    /// When to look next whether that is still what is read already.
    peeked: f64,
    /// What `next` is read for.
    coming: Vec<Coming>,
    /// For how many seconds two songs are heard together when one ends and the next begins. None if this is nought.
    crossfade: f32,
    /// The one that is to come in over the end of this one, and how many have come in that way since `play`.
    crossing: Option<Crossing>,
    followed: u32,
    /// When it can be asked for again, for somebody may be turning a knob.
    ask_again: f64,
    /// The one of the queue that is held by the mouse.
    carried: Option<usize>,
    /// Tells when files come or go there.
    watch: Option<Watch>,
    /// What is read now was asked for by nobody: something came or went in the folders.
    unasked: bool,
    /// A folder that is being looked through.
    reading: Option<Reading>,
    /// Finds out what the songs are made of, while somebody looks for that.
    scan: Option<scan::Scan>,
    /// What was opened last and is being looked through, and whether to play the first song in it.
    fresh: Vec<PathBuf>,
    then_play: bool,
    /// The folder that was open before the one above it, and where the list goes on.
    came: Option<PathBuf>,
    /// What was asked for when the program was started: which song of the list, which tune of it, and whether to play it.
    called: Option<String>,
    tune: Option<usize>,
    go: Option<bool>,
    /// Where to play the first song that is let through, once one is known.
    then_first: Option<PathBuf>,
    /// How far down the list is, and whether to go to the song that plays.
    list: f32,
    reveal: bool,
    /// Where it is to be next.
    jump: Option<f32>,
    /// The keys are used in the list, so where they are has to be seen.
    keys: bool,
    /// Space was pressed, which the button shows.
    tapped: bool,
    loved: Favourites,
    history: History,
    /// How much was heard of the song that plays.
    listening: Option<Listening>,
    historian: Option<Historian>,
    /// Whether what is played is written down, and whether it is shown now.
    remembers: bool,
    past: bool,
    /// How many stars the button for them asks for, and the songs that were heard before this one.
    many: u8,
    trail: Trail,
    /// Where one goes back to in the song that plays, and for which song and how much of the history that is.
    warm: [f32; history::PARTS],
    warmed: Option<(favourites::Print, usize, usize)>,
    /// Songs whose stars are to change.
    marks: (Sender<Marking>, Receiver<Marking>),
    /// What is known about songs that somebody asked for, and what each is called.
    copies: (Sender<Copied>, Receiver<Copied>),
    /// Writes that down.
    scribe: Option<Scribe>,
    /// Tells that the sound waits for the computer.
    waiting: waiting::Waiting,
    /// To look at that: what of it is said to be ready.
    waits: Option<f32>,
    gaps: gaps::Gaps,
    visuals: visuals::Visuals,
    /// The theme that egui and the title bar have now. None before one is put on: then the bar is as Windows makes it.
    dressed: Option<(theme::Theme, bool)>,
    mode: Mode,
    options: Options,
    /// Those that came with the program, then the user's own.
    presets: Vec<Preset>,
    preset: usize,
    /// What is typed as the name of a new one.
    name: String,
    /// One of the user's own that gets another name, and what is typed.
    renaming: Option<(usize, String)>,
    /// The logo in the header, and in larger size where there is room.
    icon: Picture,
    title: Picture,
    mark: Picture,
    large_title: Picture,
    /// Whether the dialog about the program is open.
    about: bool,
    /// Write down what plays and what is chosen, unless this window is only here for a picture.
    keepers: Option<[Keeper; 5]>,
    /// Which songs the list is to show, as it was written down.
    sieve: String,
    /// The knobs as they are written down.
    stood: Option<Knobs>,
    /// The song that is on its way is not to play before someone asks for it.
    quiet: bool,
    /// How far into the last song the program was left.
    last_at: f64,
    /// Whether it goes on from there by itself.
    resume: bool,
    /// Whether the old sound plays on until the new one is ready.
    steady: bool,
    /// Whether it takes two clicks to play a song in the list. One only selects it then.
    twice: bool,
    /// Which of `text::PANELS` are shown.
    panels: [bool; 3],
    /// Whether something moves in the diagrams until their curves are there.
    dots: bool,
    /// Whether the line that is selected can be seen, and is not somewhere else in the list.
    in_sight: bool,
    /// Whether something simpler may play while the computer is too busy.
    simpler: bool,
    /// Whether the pictures of the sound stand still while it needs the processor itself.
    gives_way: bool,
    newer: newer::Newer,
    /// Whether all songs are brought to the same loudness, how loud they are, what the one that plays is multiplied by for
    /// that, and when to look again for what there is to measure.
    even: bool,
    levels: Levels,
    evened: f32,
    measured: f64,
    /// Whether the settings are open.
    settings: bool,
    /// The window about the song that plays, what is measured for it, and what was pressed in it.
    song_window: SongWindow,
    portraits: Portraits,
    pressed: Vec<Key>,
    /// The scale of the screen that the window's icons were made for.
    #[cfg(windows)]
    scale: f32,
    better: Better,
    /// Which groups of knobs count.
    groups: Groups,
    /// The sound to compare with, which is not heard, and whether what is heard is B rather than A.
    beside: Option<Choice>,
    second: bool,
    /// To go to the other as soon as it is ready.
    turn: bool,
    /// Whether the list of enhancements was open, and whether it is to stay so although something outside it was clicked.
    listed: [bool; 2],
    /// The list shows what a synthesizer can play, and not the enhancements.
    rebuilt: bool,
    ears: Ears,
    repeat: bool,
    /// How many times a recording had been all through when Repeat was turned off. The time it is on is its last.
    passes: u32,
    volume: f32,
    /// Whether there is more bass when it is down.
    fuller: bool,
    playing: bool,
    held: Option<f32>,
    scopes: scope::Scopes,
    /// Which voices of this song are heard.
    solo: Solo,
    export: Option<Arc<Export>>,
    /// The quality of files.
    finish: Quality,
    /// And of how many bits.
    bits: u16,
    message: Option<(String, f64)>,
    /// A file dialog to be opened when the window is at hand, and the one that is open.
    wish: Option<(rfd::FileDialog, Wish)>,
    asked: Option<Asked>,
    /// When to look for a sound card again, and where in the song it went away.
    again: f64,
    left_at: f64,
    /// Writes a picture of itself here and closes; for testing.
    shot: Option<(PathBuf, f64)>,
    /// Whether that is of the window about the song, which is tried then; for testing.
    inside: bool,
    /// Clicks to make by itself, one a second, and whether they are for that window; for testing.
    clicks: Vec<(egui::Pos2, f32, bool, Option<egui::Pos2>)>,
    /// The key that is held down meanwhile.
    shift: bool,
    beat: u32,
    /// How many pictures of the window there were since the last of these.
    drawn: u32,
    /// Typed just before the last click; for testing.
    typed: Option<String>,
    /// Keys to press after the clicks; for testing.
    presses: Vec<(Key, bool)>,
    /// Where to save what the list shows before the picture is taken.
    keep: Option<PathBuf>,
    /// Seconds from the last click to the picture, and whether to wait as well until the window about the song has measured
    /// everything; for testing.
    wait: f64,
    until_measured: bool,
    /// How many pictures there were, whether the one before was to be followed by the next at once, and the longest the window stood
    /// still then, in seconds; for testing.
    pictures: u32,
    runs: bool,
    still: f32,
    /// When it is drawn again, and what of it need not be worked out for that.
    rest: rest::Rest,
    stands: still::Still,
    /// Where the pictures begin, right of the song list.
    left: f32,
    mini: Mini,
    /// How wide the song list is to be, if the window has room for it.
    side: f32,
    /// How high the place with the keys is. In a low window it may be lower than that.
    high: f32,
}

/// A song that comes in over the end of the one before.
struct Crossing {
    songs: Vec<Coming>,
    loaded: Loaded,
    /// How it was asked to sound.
    sound: (Mode, String, f32),
}

impl Crossing {
    /// What tells one sound from another.
    fn sound(o: &Order) -> (Mode, String, f32) {
        (o.mode, format!("{:?}", Options { loops: 0, max_seconds: 0.0, ..o.options }), o.gain)
    }
}

/// All that is chosen about how songs sound.
#[derive(Clone, Copy)]
struct Choice {
    mode: Mode,
    options: Options,
    better: Better,
    groups: Groups,
    preset: usize,
}

/// Lines that everything in the window keeps to: text on the left, the outer edge,
/// and the width of the song list, which the name above it shares.
const TEXT: f32 = 20.0;
/// What one can choose of when a song was played, as in `text::PLAYED`.
const PLAYED: [Played; 4] = [Played::Within(0), Played::Within(6), Played::Within(29), Played::Never];
/// How far apart the signs above the list are.
const SIGN: f32 = 24.0;
const EDGE: f32 = 14.0;
/// Beside the lines of the list, whose text begins a little further in.
const LIST: f32 = TEXT - 8.0;
const SIDE: f32 = 380.0;
/// How far down the letters of a line stand. Two sizes and two fonts beside each other only look right on one line.
fn foot(g: &egui::Galley) -> f32 {
    g.rows.first().and_then(|r| r.glyphs.first()).map_or(g.size().y, |c| c.pos.y)
}

/// The button and the menu for how the list is arranged.
fn arrangement(ui: &mut Ui, now: &mut Arranged, lists: bool) {
    let (under, sort) = (now.under as usize, now.sort as usize);
    let words: Vec<&str> = [text::UNDER[under].1, text::SORTED[sort][usize::from(now.turned)]].into_iter().filter(|w| !w.is_empty()).collect();
    let words = words.join(" \u{b7} ");
    // In a narrow list they would need a line of their own. It can be seen by its light then.
    let fits = widgets::counted_width(ui.painter(), &words, 12.0) + 32.0 <= ui.available_size_before_wrap().x;
    let menu = ui.make_persistent_id("arranged");
    let mut button = widgets::arranged(ui, if fits { &words } else { "" }, *now != Arranged::default());
    if button.clicked() {
        ui.memory_mut(|m| m.toggle_popup(menu));
    }
    if !ui.memory(|m| m.is_popup_open(menu)) {
        button = button.on_hover_text(if fits { text::ARRANGE.to_owned() } else { format!("{}: {words}", text::ARRANGE) });
    }
    const WIDE: f32 = 196.0;
    // It is wider than the button, and stays within the list.
    button.rect.min.x = button.rect.left().min(ui.max_rect().right() - WIDE);
    button.rect.max.x = button.rect.left() + WIDE;
    egui::popup::popup_below_widget(ui, menu, &button, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
        ui.set_min_width(WIDE - 14.0);
        ui.spacing_mut().item_spacing.y = 0.0;
        widgets::heading(ui, text::GROUP, true);
        for ((name, _), it) in text::UNDER.into_iter().zip([Under::Folders, Under::Artists, Under::Nothing]) {
            if widgets::one_of(ui, name, now.under == it).clicked() {
                now.under = it;
            }
        }
        widgets::heading(ui, text::SORT, false);
        for (names, it) in text::SORTS.into_iter().zip([Sort::Name, Sort::Newest, Sort::Format, Sort::Largest]) {
            let on = now.sort == it;
            let mut line = widgets::one_of(ui, names[usize::from(on && now.turned)], on);
            if on {
                line = line.on_hover_text(text::TURN_ROUND);
            }
            if line.clicked() {
                (now.sort, now.turned) = (it, on && !now.turned);
            }
        }
        if lists && now.under == Under::Folders {
            ui.add_space(4.0);
            ui.label(RichText::new(text::OWN_ORDER).size(12.0).color(colour::quiet()));
        }
    });
}

/// Whether this button was clicked. Holding it down for a moment, or the right button, opens a menu instead if there is one:
/// while it is down still, and letting go of it is no click then.
fn pressed(ui: &Ui, button: &egui::Response, menu: Option<egui::Id>) -> bool {
    const HOLD: f64 = 0.4;
    let (down, long) = ui.input(|i| (i.pointer.any_down(), i.pointer.press_start_time().is_some_and(|t| i.time - t >= HOLD)));
    let opened = button.id.with("held");
    let before = ui.data(|d| d.get_temp::<bool>(opened)).unwrap_or(false);
    let held = button.is_pointer_button_down_on() && long && !before;
    let menu = menu.filter(|_| held || button.secondary_clicked());
    if let Some(menu) = menu {
        ui.memory_mut(|m| m.open_popup(menu));
    }
    ui.data_mut(|d| d.insert_temp(opened, down && (before || held && menu.is_some())));
    let clicked = menu.is_none() && button.clicked() && !before;
    if clicked {
        ui.memory_mut(|m| m.close_popup());
    }
    clicked
}

/// What a click in the list does to the song that plays.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Again {
    Nothing,
    /// It goes on after a pause, or begins once more after its end.
    Go,
    Beginning,
}

/// A click leaves it alone and two bring it back to its beginning, unless the first of them has only just begun it.
fn again(twice: bool, comes: bool, plays: bool, place: f64) -> Again {
    if comes {
        Again::Nothing
    } else if twice && place > 1.0 {
        Again::Beginning
    } else if plays {
        Again::Nothing
    } else {
        Again::Go
    }
}

/// Whether the button for the song before goes to the beginning of this one instead: after three seconds of it, or if there
/// is no song before. `plays` is false while another song is on its way.
fn to_beginning(plays: bool, place: f64, before: bool) -> bool {
    plays && (place > 3.0 || !before)
}

/// The keys below the list, and how far they are apart. All of them together are so wide.
const SIZES: [f32; 3] = [36.0, 48.0, 36.0];
const BETWEEN: f32 = 12.0;
const KEYS: f32 = SIZES[0] + SIZES[1] + SIZES[2] + BETWEEN * 2.0;
/// The two small ones beside them.
const BEFORE: f32 = 28.0;
/// How far the small keys are from the others, if the list is too narrow for more.
const CLOSE: f32 = 5.0;

/// All the keys with two small ones on each side, so far from each other.
fn whole_keys(gap: f32) -> f32 {
    KEYS + 4.0 * (BEFORE + gap) + 2.0 * BETWEEN
}

/// From where to where the timeline and its two times go, in the strip at the bottom, for what a theme has below it. `left` is where
/// it begins.
fn timeline(left: f32, r: Rect) -> std::ops::RangeInclusive<f32> {
    // The meter is only there when there is room for it.
    left - EDGE..=r.right() - if r.right() - left > 800.0 { 324.0 } else { 238.0 }
}

/// What the display is made of.
fn glass(p: &egui::Painter, r: Rect) {
    if theme::now() == theme::Theme::A500 {
        theme::pane(p, r);
        return;
    }
    if sand::on() {
        sand::glass(p, r);
        return;
    }
    if stone::on() {
        stone::hollow(p, r, 6.0, colour::oklch(0.862, 0.026, 78.0));
        return;
    }
    if lamp::on() {
        lamp::glass(p, r);
        return;
    }
    p.filled(r, 7.0, colour::lit(0.12, 0.03));
    p.edged(r, 7.0, Stroke::new(1.0_f32, colour::line()));
}

/// What is at the top is a little lighter than what is below it.
fn shade(p: &egui::Painter, r: Rect) {
    let [top, bottom] = colour::band();
    widgets::gradient(p, r, top, bottom);
    theme::over_band(p, r);
}

/// Knobs of the panel beside each other, with room for a title above them.
fn row(ui: &mut Ui, enabled: bool, lit: bool, add: &mut dyn FnMut(&mut Ui)) {
    ui.add_enabled_ui(enabled, |ui| ui.vertical(|ui| {
        if enabled && !lit {
            ui.multiply_opacity(0.4);
        }
        ui.add_space(16.0);
        ui.horizontal(|ui| add(ui));
    }));
}

/// Above the knobs from `from` to here: what they are, and what switches them off together.
fn title(ui: &mut Ui, [from, top]: [f32; 2], name: &str, on: Option<(bool, bool)>) -> bool {
    let (to, y) = (ui.cursor().left(), top + 7.0);
    ui.painter().text(pos2((from + to) / 2.0, y), Align2::CENTER_CENTER, name, FontId::proportional(11.5), colour::quiet());
    on.is_some_and(|(on, able)| widgets::power(ui, pos2(to - 13.0, y - 0.5), name, on, able).on_hover_text(if on { text::GROUP_OFF } else { text::GROUP_ON }).clicked())
}

/// How wide the buttons for the three ways to hear a song are together, and what is beside them: the comparing, and below it the button
/// that saves a preset. The two rows have the same heights and the same edges.
const MODES: f32 = 318.0;
const COMPARE: f32 = 108.0;
const BESIDE: f32 = 12.0;
const ROW: f32 = 32.0;
/// How high all above it is, with room for three lines in the display.
const HEADER: f32 = 108.0;
/// How large the window is at first, and how small it can be made by hand.
const USUAL: egui::Vec2 = vec2(1360.0, 800.0);
const SMALLEST: egui::Vec2 = vec2(1000.0, 640.0);
/// How high the logo above the list is.
const CROWN: f32 = 76.0;
/// Narrower than this, there is no room for the name of the folder beside the signs.
const TIGHT: f32 = 290.0;
/// Where the name of the folder stands below the logo.
const HEAD_LINE: f32 = 9.0;
/// How narrow and how wide it may be.
const SIDES: [f32; 2] = [160.0, 600.0];
/// How low and how high the place with the keys is below the list. The lowest is as high as the strip with the timeline.
const HIGH: [f32; 2] = [80.0, 260.0];
/// Not all is taken from the list: so much of the window stays above that place.
const ABOVE: f32 = 330.0;
/// How wide the mark is where there is room for it.
const MARK: f32 = 290.0;
/// What the ten knobs of the panel need, and the switches beside them. Between two groups there is always so much room, or
/// more, with a line in the middle of it.
const KNOBS: f32 = widgets::KNOB.x * 10.0 + 18.0;
const LAMPS: f32 = 110.0;
/// How much of it the last stage takes, which gives way first.
const STAGE: f32 = widgets::KNOB.x * 2.0 + 18.0;
const APART: f32 = 24.0;
/// What the knobs and switches need beside the list.
const CONTROLS: f32 = 811.0;

/// The library for dialogs tells nobody but the log when there can be none.
#[cfg(target_os = "linux")]
mod failures {
    use std::sync::atomic::{AtomicBool, Ordering};
    static FAILED: AtomicBool = AtomicBool::new(false);
    struct Log;
    impl log::Log for Log {
        fn enabled(&self, m: &log::Metadata) -> bool {
            m.level() == log::Level::Error && m.target().starts_with("rfd")
        }
        fn log(&self, r: &log::Record) {
            if self.enabled(r.metadata()) {
                FAILED.store(true, Ordering::Relaxed);
            }
        }
        fn flush(&self) {}
    }
    /// Since the last time this was asked.
    pub fn any() -> bool {
        // It is only refused if it is already there.
        log::set_logger(&Log).map(|()| log::set_max_level(log::LevelFilter::Error)).ok();
        FAILED.swap(false, Ordering::Relaxed)
    }
}
#[cfg(not(target_os = "linux"))]
mod failures {
    pub fn any() -> bool {
        false
    }
}

/// Something that lies over everything else, which goes on behind it. Tells whether it is to be closed.
fn dialog(ctx: &egui::Context, name: &'static str, width: f32, inside: impl FnOnce(&mut Ui)) -> bool {
    sheet(ctx, name, width, |ui| {
        inside(ui);
        widgets::button(ui, text::CLOSE, 110.0, 30.0).clicked()
    })
}

/// The same with nothing in it yet. `inside` tells whether it is to be closed.
fn sheet(ctx: &egui::Context, name: &'static str, width: f32, inside: impl FnOnce(&mut Ui) -> bool) -> bool {
    let screen = ctx.screen_rect();
    let area = egui::Area::new(name.into()).order(egui::Order::Foreground).fixed_pos(screen.min).constrain(false);
    let close = area.show(ctx, |ui| {
        // Whatever is clicked outside the dialog closes it, and nothing below it is meant.
        let outside = ui.allocate_rect(screen, Sense::click()).clicked();
        ui.painter().rect_filled(screen, 0.0, Color32::from_black_alpha(150));
        let height = ui.ctx().data(|d| d.get_temp(ui.id())).unwrap_or(500.0_f32);
        let r = Rect::from_center_size(screen.center(), vec2(width, height) + vec2(60.0, 48.0)).intersect(screen.shrink(4.0));
        // Within the dialog nothing happens.
        ui.interact(r, ui.id().with("dialog"), Sense::click());
        let p = ui.painter();
        p.filled(r.expand(1.0), 11.0, colour::line());
        p.filled(r, 10.0, colour::panel());
        if stone::on() {
            stone::grain(p, r.shrink(3.0));
        }
        if lamp::on() {
            lamp::edge(p, r, 10.0, 0.7);
        }
        let shown = ui.allocate_new_ui(egui::UiBuilder::new().max_rect(r.shrink2(vec2(30.0, 24.0))).layout(Layout::top_down(Align::Center)), |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            inside(ui)
        });
        // As tall as it turned out, from the next picture on.
        let needed = shown.response.rect.height();
        if needed != height {
            ui.ctx().data_mut(|d| d.insert_temp(ui.id(), needed));
            ui.ctx().request_repaint();
        }
        outside || shown.inner
    });
    close.inner || ctx.input(|i| i.key_pressed(Key::Escape))
}

fn clock(seconds: f64) -> String {
    let s = seconds.max(0.0) as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

impl App {
    fn new(cc: &eframe::CreationContext) -> Self {
        style(&cc.egui_ctx);
        let live = Live::new().map_err(|e| e.to_string());
        let rate = live.as_ref().map_or(48_000, |l| l.rate);
        let (history, mut loved) = (History::load(), Favourites::load());
        loved.played = Arc::new(history.names());
        let mut app = Self {
            live,
            loaded: None,
            loading: None,
            work: None,
            next: None,
            songs: Songs::default(),
            ahead: Ahead::default(),
            peeked: 0.0,
            coming: Vec::new(),
            crossfade: 0.0,
            crossing: None,
            followed: 0,
            ask_again: 0.0,
            carried: None,
            watch: None,
            unasked: false,
            reading: None,
            scan: None,
            fresh: Vec::new(),
            then_play: false,
            came: None,
            called: None,
            tune: None,
            go: None,
            then_first: None,
            list: 0.0,
            reveal: false,
            jump: None,
            keys: false,
            tapped: false,
            loved,
            trail: Trail::new(history.plays.iter().map(|p| Stop { path: p.path.clone(), tune: p.tune })),
            many: 1,
            history,
            listening: None,
            historian: None,
            remembers: true,
            past: false,
            warm: [0.0; history::PARTS],
            warmed: None,
            marks: std::sync::mpsc::channel(),
            copies: std::sync::mpsc::channel(),
            scribe: None,
            waiting: waiting::Waiting::default(),
            waits: None,
            gaps: gaps::Gaps::default(),
            visuals: visuals::Visuals::default(),
            dressed: None,
            mode: Mode::Enhanced,
            options: preset::first(Options { rate, ..Options::default() }),
            presets: preset::built_in().into_iter().chain(preset::load()).collect(),
            preset: 0,
            name: String::new(),
            renaming: None,
            icon: Picture::icon(),
            title: Picture::name(),
            mark: Picture::mark(),
            large_title: Picture::name(),
            about: false,
            keepers: Some(KEPT.map(Keeper::new)),
            sieve: String::new(),
            stood: None,
            quiet: false,
            last_at: 0.0,
            resume: false,
            steady: false,
            simpler: true,
            gives_way: true,
            newer: newer::Newer::default(),
            twice: true,
            // The spectrum. The others cost the channels room, and are there for who wants them.
            panels: [false, true, false],
            dots: true,
            in_sight: false,
            even: false,
            levels: Levels::default(),
            evened: 1.0,
            measured: 0.0,
            settings: false,
            song_window: SongWindow::default(),
            portraits: Portraits::default(),
            pressed: Vec::new(),
            #[cfg(windows)]
            scale: 0.0,
            better: Better::default(),
            groups: Groups::default(),
            beside: None,
            second: false,
            turn: false,
            listed: [false; 2],
            rebuilt: false,
            ears: Ears::default(),
            repeat: false,
            passes: 0,
            volume: 0.8,
            fuller: false,
            playing: false,
            held: None,
            scopes: scope::Scopes::new(4, rate, false),
            solo: Solo::default(),
            export: None,
            finish: Quality::Best,
            bits: 24,
            message: None,
            wish: None,
            asked: None,
            again: 3.0,
            left_at: 0.0,
            shot: None,
            inside: false,
            clicks: Vec::new(),
            shift: false,
            beat: 0,
            drawn: 0,
            typed: None,
            presses: Vec::new(),
            keep: None,
            wait: 1.0,
            until_measured: false,
            pictures: 0,
            runs: false,
            still: 0.0,
            rest: rest::Rest::default(),
            stands: still::Still::default(),
            left: SIDE + EDGE,
            mini: Mini::default(),
            side: SIDE,
            high: HIGH[0],
        };
        // To try the window without hands: --shot FILE saves a picture of it (PPM) and tells how often it was drawn and how long it stood still,
        // --click X,Y (or X,Y,SECONDS to hold it, or X,Y,-1 for the right button, and with Shift held down if there is --shift), --drag X,Y,X2,Y2, --type TEXT and --press KEY do as a user would, --size WxH sets its size, --export FILE writes a FLAC, and
        // --wait SECONDS, after --shot and --click, is how long to wait before the picture, and --measured does not play and waits until the
        // window about the song has measured all that it shows. --last, after --shot, opens
        // what was played last and remembers what is played now, as without all these. --keep FILE saves the songs that
        // are shown as a playlist before the picture. After --inside, which opens the window about the song, clicks, keys, the
        // size and the picture are of that window. --gaps N shows what is said when the sound dropped out so many times,
        // and --busy how it looks when the visuals are paused. --waits N shows the bar that says how much of the sound is ready, in percent, and --high N makes the place with the keys so high. --theme NAME shows one of `knobs::THEMES`, and --side NAME one of `knobs::TWO_SIDES`.
        // --newer VERSION shows what is said when that is the newest release.
        let mut given = false;
        let mut args = std::env::args_os().skip(1);
        while let Some(a) = args.next() {
            if a == "--shot" {
                app.shot = args.next().map(|p| (p.into(), 9.0));
                app.keepers = None;
                given = true;
            } else if a == "--last" {
                app.keepers = Some(KEPT.map(Keeper::new));
                app.recall(&cc.egui_ctx);
            } else if a == "--click" {
                let at: Vec<f32> = args.next().and_then(|s| s.into_string().ok()).unwrap_or_default().split(',').filter_map(|v| v.parse().ok()).collect();
                if let [x, y, ref long @ ..] = at[..] {
                    app.clicks.push((pos2(x, y), long.first().copied().unwrap_or(0.0), app.inside, None));
                }
            } else if a == "--shift" {
                app.shift = true;
            } else if a == "--drag" {
                let at: Vec<f32> = args.next().and_then(|s| s.into_string().ok()).unwrap_or_default().split(',').filter_map(|v| v.parse().ok()).collect();
                if let [x, y, to_x, to_y] = at[..] {
                    app.clicks.push((pos2(x, y), 0.0, app.inside, Some(pos2(to_x, to_y))));
                }
            } else if a == "--export" {
                if let Some(l) = app.loading.take() {
                    app.arrive(l.wait(), &cc.egui_ctx);
                }
                if let (Some(p), Some(r)) = (args.next(), app.render("flac", 96_000, 24, true)) {
                    app.export_to(p.into(), r, &cc.egui_ctx);
                }
            } else if a == "--measured" {
                // While it plays, a short song is over and the next one there before all is measured.
                (app.until_measured, app.go) = (true, Some(false));
            } else if a == "--wait" {
                app.wait = args.next().and_then(|s| s.to_str()?.parse().ok()).unwrap_or(1.0);
                app.shot = app.shot.take().map(|(p, _)| (p, 0.0));
            } else if a == "--type" {
                app.typed = args.next().and_then(|s| s.into_string().ok());
            } else if a == "--press" {
                app.presses.extend(args.next().and_then(|s| Some((Key::from_name(s.to_str()?)?, app.inside))));
            } else if a == "--inside" {
                app.inside = true;
                app.song_window.open = true;
            } else if a == "--size" {
                let size: Vec<f32> = args.next().and_then(|s| s.into_string().ok()).unwrap_or_default().split('x').filter_map(|v| v.parse().ok()).collect();
                if let ([w, h], true) = (&size[..], app.inside) {
                    app.song_window.sized(vec2(*w, *h));
                } else if let [w, h] = size[..] {
                    cc.egui_ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(vec2(w, h)));
                }
            } else if a == "--waits" {
                app.waits = args.next().and_then(|s| s.to_str()?.parse::<f32>().ok()).map(|part| part / 100.0);
            } else if a == "--high" {
                app.high = args.next().and_then(|s| s.to_str()?.parse().ok()).unwrap_or(HIGH[0]).clamp(HIGH[0], HIGH[1]);
            } else if a == "--gaps" {
                app.gaps.pretend(args.next().and_then(|s| s.to_str()?.parse().ok()).unwrap_or(1));
            } else if a == "--newer" {
                app.newer.pretend(args.next().and_then(|s| s.into_string().ok()).unwrap_or_default());
            } else if a == "--busy" {
                // Once there is something in them.
                app.visuals.pretend(6.0);
            } else if a == "--theme" {
                let name = args.next().and_then(|s| s.into_string().ok()).unwrap_or_default();
                if let Some((_, t)) = knobs::THEMES.into_iter().find(|t| t.0 == name) {
                    theme::set(t);
                }
            } else if a == "--side" {
                let name = args.next().and_then(|s| s.into_string().ok()).unwrap_or_default();
                if let Some((_, s)) = knobs::TWO_SIDES.into_iter().find(|s| s.0 == name) {
                    theme::set_side(s);
                }
            } else if a == "--keep" {
                app.keep = args.next().map(PathBuf::from);
            } else if a == "--song" {
                app.called = args.next().map(|s| s.to_string_lossy().into_owned());
            } else if a == "--tune" {
                app.tune = args.next().and_then(|s| s.to_str()?.parse::<usize>().ok()?.checked_sub(1));
            } else if a == "--play" || a == "--no-play" {
                app.go = Some(a == "--play");
            } else if a.to_string_lossy().starts_with('-') && !Path::new(&a).exists() {
                // What can be asked for is told where the program comes from, and the way there is in the dialog about it.
                if a == "--help" || a == "-h" {
                    app.about = true;
                } else {
                    app.message = Some((format!("{} {}", text::NO_OPTION, a.display()), 12.0));
                }
            } else {
                given = true;
                app.take(vec![a.into()], &cc.egui_ctx);
            }
        }
        if !given {
            app.recall(&cc.egui_ctx);
        }
        if app.keepers.is_some() {
            app.levels = Levels::load();
            app.portraits = Portraits::kept();
            app.better = preset::kept(KEPT[1]).map(|t| Better::read(&t)).unwrap_or_default();
            app.ears = preset::kept(KEPT[3]).map(|t| Ears::read(&t)).unwrap_or_default();
            // The songs that are on their way are looked at with these.
            if let Ok(t) = preset::kept(KEPT[2]) {
                sieve::read(&t, &mut app.songs);
            }
            app.sieve = sieve::write(&app.songs);
            if let Ok(t) = preset::kept(KEPT[4]) {
                app.turn(app.knobs().read(&t));
            }
            app.stood = Some(app.knobs());
            app.newer.follow();
            if app.shot.is_none() {
                app.newer.begin(&cc.egui_ctx);
            }
        }
        app.listen();
        if let Ok(l) = &app.live {
            let news = cc.egui_ctx.clone();
            rest::listen(l, move || news.request_repaint());
            l.volume(app.loudness());
            l.fuller_bass(app.fuller);
            l.keep_quality(!app.simpler);
            if l.rate < FULL_RATE {
                app.message = Some((text::LOW_RATE.into(), 30.0));
            }
        }
        app
    }

    fn say(&mut self, ctx: &egui::Context, text: impl Into<String>) {
        self.message = Some((text.into(), ctx.input(|i| i.time) + 6.0));
    }

    /// Which tune of a song is the favourite.
    fn best(&self) -> impl Fn(&Path) -> Option<usize> + Send + 'static {
        let loved = self.loved.clone();
        move |path| loved.best(path)
    }

    /// Opens what was played last, and waits, unless it is to go on by itself.
    fn recall(&mut self, ctx: &egui::Context) {
        let Some(last) = last::Last::load() else { return };
        if !last.roots.is_empty() {
            self.look(last.roots, false, ctx);
        }
        self.reveal = true;
        if self.called.is_some() {
            return;
        }
        let repaint = ctx.clone();
        let song = Entry { path: last.song, tune: self.tune.take().or(Some(last.tune)) };
        self.loading = Some(Loading::files(vec![song], |_| None, move || repaint.request_repaint()));
        (self.quiet, self.last_at) = (true, last.at);
    }

    /// How the knobs and switches stand now.
    fn knobs(&self) -> Knobs {
        let o = &self.options;
        Knobs { mode: self.mode, preset: self.presets[self.preset].name.clone(), sound: Sound::of(o), amiga: o.amiga, amiga_width: o.amiga_width, best: o.quality == Quality::Best, repeat: self.repeat, shuffle: self.ahead.by_chance(), crossfade: self.crossfade, volume: self.volume, finish: self.finish, bits: self.bits, enough: self.history.enough, list: self.side, player: self.high, arranged: self.songs.arranged, resume: self.resume, remember: self.remembers, steady: self.steady, simpler: self.simpler, gives_way: self.gives_way, daily: self.newer.daily, twice: self.twice, panels: self.panels, dots: self.dots, even: self.even, fuller: self.fuller, small_in_front: self.mini.front, groups: self.groups, theme: theme::now(), side: theme::side() }
    }

    fn turn(&mut self, k: Knobs) {
        theme::set(k.theme);
        theme::set_side(k.side);
        self.options = k.on(self.options);
        self.mix(k.shuffle);
        self.crossfade = k.crossfade;
        self.preset = k.place(&self.presets);
        (self.mode, self.repeat, self.volume, self.finish, self.bits, self.history.enough, self.side, self.high, self.resume, self.remembers, self.steady, self.simpler, self.gives_way, self.newer.daily, self.twice, self.panels, self.dots, self.even, self.fuller, self.mini.front, self.groups, self.songs.arranged) = (k.mode, k.repeat, k.volume, k.finish, k.bits, k.enough, k.list, k.player, k.resume, k.remember, k.steady, k.simpler, k.gives_way, k.daily, k.twice, k.panels, k.dots, k.even, k.fuller, k.small_in_front, k.groups, k.arranged);
    }

    /// Writes down how the knobs stand, when no hand is on them any more.
    fn note(&mut self, ctx: &egui::Context) {
        if self.keepers.is_none() || ctx.input(|i| i.pointer.any_down()) {
            return;
        }
        let now = Some(self.knobs());
        if let (true, Some(now), Some([.., k])) = (now != self.stood, &now, &mut self.keepers) {
            k.keep(now.write());
        }
        self.stood = now;
        let sieve = sieve::write(&self.songs);
        if let (true, Some([_, _, k, ..])) = (sieve != self.sieve, &mut self.keepers) {
            k.keep(sieve.clone());
            self.sieve = sieve;
        }
    }

    /// Writes down what plays, for the next time.
    fn remember(&mut self) {
        let last = self.last();
        if let (Some([k, ..]), Some(last)) = (&mut self.keepers, last) {
            k.keep(last);
        }
    }

    fn last(&self) -> Option<String> {
        let l = self.loaded.as_ref()?;
        last::Last::new(&self.songs.open(), &l.path, l.tune, self.place())?.write()
    }

    fn chosen(&self) -> Choice {
        Choice { mode: self.mode, options: self.options, better: self.better, groups: self.groups, preset: self.preset }
    }

    /// The knobs without the groups that are off.
    fn turned(&self) -> Sound {
        Sound::of(&self.groups.heard(self.options, self.better).0)
    }

    fn order(&self, s: Choice) -> Option<Order> {
        let l = self.loaded.as_ref()?;
        Some(self.order_of(l, s, self.passes, if self.even { self.evened } else { l.analysis.gain }))
    }

    fn order_of(&self, l: &Loaded, s: Choice, passes: u32, gain: f32) -> Order {
        let options = Options { loops: if self.repeat { u32::MAX } else { passes }, max_seconds: if self.repeat || l.song.recorded() { f64::MAX } else { 3600.0 }, ..self.sound(l, s) };
        Order { song: l.song.clone(), mode: s.mode, options, gain }
    }

    /// A song as it is to be measured.
    fn job(&self, l: &Loaded) -> Option<Job> {
        let s = self.chosen();
        Job::new(l, s.mode, Options { max_seconds: if l.song.recorded() { f64::MAX } else { 3600.0 }, ..self.sound(l, s) })
    }

    /// What the song that plays is multiplied by. It stays so for as long as the song plays, so that what is turned meanwhile can
    /// be heard.
    fn even_out(&mut self) {
        if let Some(l) = self.loaded.as_ref().filter(|_| self.even) {
            self.evened = self.levels.gain(self.job(l).as_ref(), l.analysis.gain);
        }
    }

    /// Measures the song that plays and the one after it.
    fn measure(&mut self, now: f64) {
        if self.even && self.playing && now >= self.measured {
            self.measured = now + 0.5;
            let jobs: Vec<Job> = [self.loaded.as_ref(), self.next.as_ref().and_then(Loading::ahead)].into_iter().flatten().filter_map(|l| self.job(l)).collect();
            self.levels.work(jobs);
        }
    }

    fn sound(&self, l: &Loaded, s: Choice) -> Options {
        // What is played, and on what, is the same for all.
        let (heard, better) = s.groups.heard(s.options, s.better);
        // In another song the voices are something else.
        let heard_ones = if self.loaded.as_ref().is_none_or(|now| now.path == l.path) { self.solo.heard() } else { Audible::ALL };
        let o = Options { rate: self.options.rate, subsong: l.tune, level: l.analysis.level, tuned: l.analysis.tuned, max_seconds: if l.song.recorded() { f64::MAX } else { self.options.max_seconds }, heard: heard_ones, ..heard };
        better.on(o, &l.analysis)
    }

    /// Makes the sound to compare with, from here on.
    fn prepare_beside(&self) {
        if let Ok(l) = &self.live {
            l.beside(self.beside.and_then(|s| self.order(s)));
        }
    }

    /// Begins to compare. A is the sound as it is, and what is changed from now on is B.
    fn compare(&mut self, on: bool) {
        (self.beside, self.second, self.turn) = (on.then(|| self.chosen()), on, false);
        self.prepare_beside();
    }

    /// To the other sound at once, or if the computer has no time for two, as fast as it can.
    fn swap(&mut self) {
        let Some(other) = self.beside else { return };
        let playing = self.live.as_ref().ok().filter(|_| self.loaded.is_some());
        let slow = match playing.map(|l| (l.swap(), l.state())) {
            Some((false, s)) if matches!(s.beside, Beside::Coming | Beside::Ready) && !s.finished => {
                self.turn = true;
                return;
            }
            done => done.is_some_and(|d| !d.0),
        };
        (self.beside, self.second, self.turn) = (Some(self.chosen()), !self.second, false);
        let Choice { mode, options, better, groups, preset } = other;
        (self.mode, self.better, self.groups, self.preset) = (mode, better, groups, preset.min(self.presets.len() - 1));
        self.options = Options { rate: self.options.rate, subsong: self.options.subsong, ..options };
        if slow {
            self.change();
        }
        if let Some([_, k, ..]) = &mut self.keepers {
            k.keep(self.better.write());
        }
    }

    /// Plays the first of these files that is a song, as soon as it is ready. What plays now goes on until then.
    fn open(&mut self, mut songs: Vec<Entry>, ctx: &egui::Context) {
        self.hold(ctx);
        let Some(first) = songs.first_mut() else { return };
        first.tune = self.tune.take().or(first.tune);
        (self.reveal, self.quiet, self.then_first) = (true, false, None);
        self.ahead.elsewhere(true);
        let next = self.next.take().filter(|n| n.first == *first);
        let ctx = ctx.clone();
        self.loading = Some(next.unwrap_or_else(|| Loading::files(songs, self.best(), move || ctx.request_repaint())));
    }

    /// The same for these in the list. The first of them is shown as the one that plays at once.
    fn open_from(&mut self, songs: Vec<usize>, ctx: &egui::Context) {
        if let Some(i) = songs.first() {
            self.songs.set(Some(*i));
            self.open(self.entries(songs), ctx);
        }
    }

    fn entries(&self, songs: Vec<usize>) -> Vec<Entry> {
        songs.into_iter().map(|i| self.songs.entry(i)).collect()
    }

    /// Another tune of the same song.
    fn choose(&mut self, tune: usize, ctx: &egui::Context) {
        self.hold(ctx);
        self.quiet = false;
        self.ahead.elsewhere(false);
        let ctx = ctx.clone();
        self.loading = self.loaded.as_ref().map(|l| Loading::tune(l, tune, move || ctx.request_repaint()));
    }

    /// A song is ready, or it turned out not to be one.
    fn arrive(&mut self, o: Outcome, ctx: &egui::Context) {
        self.loading = None;
        let quiet = std::mem::take(&mut self.quiet);
        // That the last song is gone is nothing to begin with.
        if let Some(t) = o.trouble.filter(|_| !quiet) {
            self.say(ctx, t);
        }
        if let Some(l) = o.loaded {
            self.enter(l, quiet, ctx);
            self.even_out();
            let go = self.go.take();
            let resume = quiet && go.unwrap_or(self.resume);
            // There is no point in the last moments of it.
            let at = if resume && self.last_at < self.loaded.as_ref().map_or(0.0, |l| l.seconds) - 5.0 { self.last_at } else { 0.0 };
            self.play(at);
            if let Ok(l) = &self.live {
                // The last moments of the song before would be taken for voices of this one.
                l.take_shown();
            }
            if quiet && !resume || go == Some(false) {
                self.toggle();
            }
            self.remember();
        } else {
            if let Some(l) = &self.loaded {
                self.songs.play(&l.path, l.tune);
            }
            self.ahead.fails(self.loaded.as_ref().map(|l| Entry { path: l.path.clone(), tune: Some(l.tune) }));
        }
    }

    /// The window goes over to this song. `quiet` tells that nobody asked for it.
    fn enter(&mut self, l: Loaded, quiet: bool, ctx: &egui::Context) {
        self.scopes = scope::Scopes::new(l.song.channels(l.tune), self.options.rate, l.song.recorded());
        if self.loaded.as_ref().is_none_or(|old| old.path != l.path) {
            // In another song the voices are something else.
            self.solo = Solo::default();
        }
        self.options.subsong = l.tune;
        let listed = self.songs.play(&l.path, l.tune);
        let ahead = self.ahead.begins(&l.path, l.tune, self.songs.now.map(|i| self.songs.line_at(i)));
        self.peeked = 0.0;
        // One from the queue may have left the list since.
        if !listed && !quiet && !ahead {
            // Those beside it. They take the place of those beside another one.
            let beside = Root { path: l.path.parent().unwrap_or(Path::new("")).into(), ..Root::default() };
            let kept: Vec<Root> = self.roots().into_iter().filter(|r| r.deep).collect();
            self.look(songs::with(&kept, &[beside]), false, ctx);
        }
        self.reveal = true;
        if let Some(last) = self.stop() {
            self.trail.leave(last, self.heard(), &Stop { path: l.path.clone(), tune: l.tune });
        }
        self.leave();
        self.listening = self.remembers.then(|| Listening::new(&l.path, l.tune, l.seconds));
        let news = ctx.clone();
        self.work = Some(Working::begin(&l, move || news.request_repaint()));
        theme::plays(&l.path.file_name().unwrap_or_default().to_string_lossy(), l.tune);
        self.loaded = Some(l);
        self.gaps.new_song(self.live.as_ref().map_or(0, |l| l.state().drops));
        self.visuals.new_song();
    }

    /// Whether the song that was to come in over the end of this one is heard by now, and the window knows nothing of it yet.
    fn passed(&self) -> bool {
        self.live.as_ref().is_ok_and(|l| l.state().followed > self.followed)
    }

    /// No other song comes in over this one any more, whatever comes now. If one has, the window goes over to it first.
    fn hold(&mut self, ctx: &egui::Context) {
        if let (Some(_), Ok(l)) = (&self.crossing, &self.live) {
            l.stay();
            if self.passed() {
                self.follow(ctx);
            }
            self.crossing = None;
        }
    }

    /// Another song is heard by now, without having been asked for. The window goes over to it, and the sound stays as it is.
    fn follow(&mut self, ctx: &egui::Context) {
        let Ok(state) = self.live.as_ref().map(Live::state) else { return };
        self.followed = state.followed;
        let Some(c) = self.crossing.take() else { return };
        if let (Some(l), Some(old)) = (&mut self.listening, &self.loaded) {
            // The rest of it is heard as well.
            l.hear(old.seconds);
        }
        let left = self.songs.now.map(|i| self.songs.line_at(i));
        self.songs.set(self.songs.find_spot(&c.songs[0].line));
        self.ahead.goes(c.songs, 1, left);
        self.next = None;
        self.enter(c.loaded, false, ctx);
        (self.evened, self.passes) = (if self.even { c.sound.2 } else { self.evened }, 0);
        if let Ok(l) = &self.live {
            l.take_shown();
        }
        // Something may have been turned since it was asked for.
        if self.order(self.chosen()).is_some_and(|o| Crossing::sound(&o) != c.sound) {
            self.change();
        }
        self.prepare_beside();
        self.remember();
    }

    /// Lets the next song come in over the end of this one, when that is near, if somebody wants it so.
    fn cross(&mut self, now: f64, ctx: &egui::Context) {
        let Ok(state) = self.live.as_ref().map(Live::state) else { return };
        if !self.playing || self.loading.is_some() || state.finished || state.followed > self.followed {
            return;
        }
        let free = !self.repeat && self.beside.is_none();
        let next = self.next.as_ref().filter(|_| free && self.crossfade > 0.0).and_then(|n| n.ahead().map(|l| (n.first.clone(), l.clone())));
        if let Some(c) = &self.crossing {
            if next.as_ref().map(|n| &n.0) != Some(&c.songs[0].entry) {
                // The queue is another one by now, or this song is to repeat.
                self.hold(ctx);
                return;
            }
            // It is off again after something was turned. What was too much stays so.
            if state.next != Beside::Off {
                return;
            }
            self.crossing = None;
        }
        let (Some((_, next)), Some(l)) = (next, &self.loaded) else { return };
        if state.next != Beside::Off || now < self.ask_again || self.coming.is_empty() {
            return;
        }
        if let Some((end, together)) = ahead::meeting(state.time, f64::from(self.passes) + 1.0, [l.seconds, next.seconds], f64::from(self.crossfade)) {
            let gain = if self.even { self.levels.gain(self.job(&next).as_ref(), next.analysis.gain) } else { next.analysis.gain };
            let order = self.order_of(&next, self.chosen(), 0, gain);
            let sound = Crossing::sound(&order);
            if let Ok(live) = &self.live {
                live.follow(order, end, together);
            }
            (self.crossing, self.ask_again) = (Some(Crossing { songs: self.coming.clone(), loaded: next, sound }), now + 0.7);
        }
    }

    /// Those from here on in the list, in case the first is no song after all.
    fn from(&self, i: usize, by: isize) -> Vec<usize> {
        self.songs.from(i, by, &self.loved).take(100).collect()
    }

    /// Those from the first on that is let through in this folder or list.
    fn first_in(&self, path: &Path) -> Vec<usize> {
        let Some(within) = self.songs.within(path) else { return Vec::new() };
        self.songs.from(within[0], 1, &self.loved).filter(|i| within.binary_search(i).is_ok()).take(100).collect()
    }

    /// Whether this one of the list plays, or is about to.
    fn is_on(&self, i: usize) -> bool {
        self.songs.now == Some(i) && (self.loading.is_some() || self.loaded.as_ref().is_some_and(|l| l.path == self.songs.files[i].path))
    }

    /// How far into the song we are.
    fn place(&self) -> f64 {
        let Ok(live) = &self.live else { return self.left_at };
        let time = live.state().time;
        let seconds = self.loaded.as_ref().map_or(0.0, |l| l.seconds).max(0.1);
        // Past the end it is fading out, or on its next time round.
        if self.repeat { time % seconds } else { (time - f64::from(self.passes) * seconds).clamp(0.0, seconds) }
    }

    /// Opens the sound output again if it went away, if there was none, or if the system has another by now.
    fn mend(&mut self, ctx: &egui::Context) {
        if let Ok(l) = &self.live {
            // The old one still plays, so there is no hurry if we have only just moved.
            if !l.lost() && !(l.moved() && ctx.input(|i| i.time) >= self.again) {
                return;
            }
        }
        if let Ok(l) = &self.live {
            // One that is over begins again.
            self.left_at = if l.state().finished { 0.0 } else { self.place() };
            // Closed before the next one is opened, for some cards have room for one only.
            self.live = Err(text::GONE.into());
        }
        let now = ctx.input(|i| i.time);
        ctx.request_repaint_after(std::time::Duration::from_secs(1));
        if now < self.again {
            return;
        }
        self.again = now + 3.0;
        let playing = self.playing;
        self.live = Live::new().map_err(|e| e.to_string());
        if let Ok(l) = &self.live {
            let news = ctx.clone();
            rest::listen(l, move || news.request_repaint());
            l.volume(self.loudness());
            l.fuller_bass(self.fuller);
            l.keep_quality(!self.simpler);
            self.options.rate = l.rate;
            let low = l.rate < FULL_RATE;
            if self.listen() && self.mode != Mode::Original {
                self.message = Some((if self.options.headphones { text::AROUND } else { text::AHEAD }.into(), now + 6.0));
            }
            if low {
                self.message = Some((text::LOW_RATE.into(), now + 30.0));
            }
            if let Some(l) = &self.loaded {
                self.scopes = scope::Scopes::new(l.song.channels(l.tune), self.options.rate, l.song.recorded());
                let at = std::mem::take(&mut self.left_at);
                self.play(at);
                if !playing {
                    self.toggle();
                }
            }
        }
    }

    /// Places the voices around the head if the sound comes out of headphones, or as was chosen the last time it did.
    /// Tells whether that is a change.
    fn listen(&mut self) -> bool {
        let Ok(Live { worn: Some(worn), .. }) = &self.live else { return false };
        let on = self.ears.on(*worn);
        if let Some(s) = &mut self.beside {
            s.options.headphones = on;
        }
        std::mem::replace(&mut self.options.headphones, on) != on
    }

    fn play(&mut self, from: f64) {
        self.passes = 0;
        (self.crossing, self.followed) = (None, 0);
        if let Some(l) = &mut self.listening {
            l.jump(from);
        }
        if let (Ok(l), Some(order)) = (&self.live, self.order(self.chosen())) {
            l.play(order, from);
            self.playing = true;
            self.prepare_beside();
        } else if self.loaded.is_some() {
            // As soon as there is a sound card.
            (self.left_at, self.playing) = (from, true);
        }
    }

    /// The sound has been changed; go on from here with it.
    fn change(&self) {
        if let (Ok(l), Some(order)) = (&self.live, self.order(self.chosen())) {
            if self.steady {
                l.go_over(order);
            } else {
                l.change(order);
            }
        }
    }

    fn toggle(&mut self) {
        let Ok(l) = &self.live else {
            self.playing = !self.playing && self.loaded.is_some();
            return;
        };
        if l.state().finished {
            // This is another time.
            self.once_more();
            self.play(0.0);
        } else if self.loaded.is_some() {
            self.playing = !self.playing;
            l.pause(!self.playing);
        }
    }

    /// What plays now, for the way back.
    fn stop(&self) -> Option<Stop> {
        self.loaded.as_ref().map(|l| Stop { path: l.path.clone(), tune: l.tune })
    }

    /// Whether it has been heard long enough to come back to it. Where nothing is written down, nobody counts.
    fn heard(&self) -> bool {
        self.listening.as_ref().is_none_or(Listening::noticed)
    }

    /// To the song that was heard before this one.
    fn go_back(&mut self, ctx: &egui::Context) {
        let (now, heard) = (self.stop(), self.heard());
        if let Some(to) = self.trail.back(now.as_ref(), heard) {
            self.revisit(to, ctx);
        }
    }

    /// Plays something again, wherever it is.
    fn revisit(&mut self, s: Stop, ctx: &egui::Context) {
        self.tune = Some(s.tune);
        if let Some(i) = self.songs.files.iter().position(|f| f.path == s.path && f.tune.is_none_or(|t| t == s.tune)) {
            self.open_from(vec![i], ctx);
        } else if s.path.is_file() {
            self.take(vec![s.path], ctx);
        } else {
            self.tune = None;
            self.trail.forget(&s);
            self.say(ctx, format!("{} {}", text::LOST, s.path.display()));
        }
    }

    /// Writes down what was heard of the song that ends now.
    fn leave(&mut self) {
        if let Some(l) = self.listening.take().filter(|l| l.matters(self.history.enough)) {
            let print = self.playing_now().and_then(|i| self.songs.files[i].print);
            let keep = self.keepers.is_some();
            self.historian.get_or_insert_with(|| Historian::new(keep)).write(l, print);
        }
    }

    fn once_more(&mut self) {
        let again = self.listening.as_ref().map(Listening::again);
        self.leave();
        self.listening = again;
    }

    /// Notes what is heard, and what has been written down.
    fn listen_on(&mut self) {
        if self.playing && self.live.is_ok() {
            let at = self.place();
            if self.passed() {
                // That was the time of the next song.
                return;
            }
            if self.listening.as_mut().is_some_and(|l| l.hear(at)) {
                self.once_more();
                self.listening.iter_mut().for_each(|l| l.jump(at));
            }
        }
        for p in self.historian.as_mut().map(Historian::news).unwrap_or_default() {
            history::name(Arc::make_mut(&mut self.loved.played), &p);
            self.songs.files.iter_mut().filter(|f| f.path == p.path).for_each(|f| f.print = Some(p.print));
            self.history.add(p);
            self.songs.told(&self.history);
        }
        // Where one goes back to, now and before.
        let Some(l) = &self.loaded else { return };
        let which = self.playing_now().and_then(|i| self.songs.files[i].print).map(|p| (p, l.tune, self.history.plays.len()));
        if which != self.warmed {
            self.warm = which.map_or([0.0; history::PARTS], |(p, tune, _)| self.history.warm(p, tune));
            self.warmed = which;
        }
    }

    fn step(&mut self, by: isize, ctx: &egui::Context) {
        // The next one may just have come in by itself, and then it goes on from there.
        self.hold(ctx);
        self.go_to(self.ahead.coming(by, &self.songs, &self.loved), by, ctx);
    }

    /// Goes to the first of these, and if that is no song, to the next one that is.
    fn go_to(&mut self, songs: Vec<Coming>, by: isize, ctx: &egui::Context) {
        let Some(first) = songs.first() else { return };
        let left = self.songs.now.map(|i| self.songs.line_at(i));
        self.songs.set(self.songs.find_spot(&first.line));
        self.open(songs.iter().map(|c| c.entry.clone()).collect(), ctx);
        self.ahead.goes(songs, by, left);
    }

    /// Whether the songs come in no order from now on.
    fn mix(&mut self, on: bool) {
        if on != self.ahead.by_chance() {
            let now = self.loaded.as_ref().zip(self.songs.now).map(|(l, i)| (Entry { path: l.path.clone(), tune: Some(l.tune) }, self.songs.line_at(i)));
            self.ahead.mix(on, now);
            self.peeked = 0.0;
        }
    }

    /// This song is to be played after those that wait already, or before them.
    fn enqueue(&mut self, song: Entry, first: bool, ctx: &egui::Context) {
        let name = named(&Stop { path: song.path.clone(), tune: song.tune.unwrap_or(0) });
        self.ahead.add(song, first);
        self.peeked = 0.0;
        self.say(ctx, format!("{} {name}", if first { text::COMES_NEXT } else { text::QUEUED }));
    }

    /// Songs, folders with everything below them, and playlists. The last two lie beside what is open already.
    fn take(&mut self, paths: Vec<PathBuf>, ctx: &egui::Context) {
        let (songs, more): (Vec<_>, Vec<_>) = paths.into_iter().map(|p| std::path::absolute(&p).unwrap_or(p)).partition(|p| !p.is_dir() && !playlist::is(p));
        let play = songs.is_empty();
        self.open(songs.into_iter().map(|path| Entry { path, tune: None }).collect(), ctx);
        if !more.is_empty() {
            self.add(self.roots(), more, play, ctx);
        }
    }

    /// Opens these beside the others, and maybe plays the first song in them.
    fn add(&mut self, roots: Vec<Root>, more: Vec<PathBuf>, play: bool, ctx: &egui::Context) {
        let new: Vec<Root> = more.iter().map(|p| Root { path: p.clone(), deep: true, ..Root::default() }).collect();
        self.look(songs::with(&roots, &new), play, ctx);
        self.fresh.extend(more);
    }

    /// What is open, or will be as soon as it has been looked through.
    fn roots(&self) -> Vec<Root> {
        self.reading.as_ref().map_or_else(|| self.songs.open(), |r| r.roots.clone())
    }

    /// Looks for songs in all of these.
    fn look(&mut self, roots: Vec<Root>, play: bool, ctx: &egui::Context) {
        let ctx = ctx.clone();
        (self.then_play, self.watch, self.came, self.unasked) = (play, None, None, false);
        self.reading = Some(self.songs.look(roots, self.loved.clone(), move || ctx.request_repaint()));
    }

    /// Opens the folder that this one lies in instead of it.
    fn go_up(&mut self, ctx: &egui::Context) {
        let Some(path) = self.songs.above().filter(|_| self.reading.is_none()).map(Path::to_path_buf) else { return };
        let Root { path: from, out, .. } = self.songs.roots[0].root.clone();
        self.look(vec![Root { path, deep: true, out }], false, ctx);
        self.came = Some(from);
    }

    /// Takes one of those that are open from the list. The files stay, and a song that plays goes on to its end.
    fn close(&mut self, root: usize, ctx: &egui::Context) {
        let path = self.songs.roots[root].root.path.clone();
        self.songs = self.songs.without(root);
        // The places in the list are others now.
        (self.scan, self.next) = (None, None);
        self.fresh.retain(|p| *p != path);
        match self.reading.take() {
            Some(r) => self.look(r.roots.into_iter().filter(|r| r.path != path).collect(), self.then_play, ctx),
            None => self.keep_watch(ctx),
        }
        self.remember();
    }

    /// Takes a folder below one of those that are open from the list, until somebody wants it back.
    fn leave_out(&mut self, folder: usize, ctx: &egui::Context) {
        let Some(path) = self.songs.path_of(folder) else { return };
        self.songs = self.songs.leave_out(&path);
        (self.scan, self.next) = (None, None);
        match self.reading.take() {
            Some(mut r) => {
                r.roots.iter_mut().for_each(|r| r.leave_out(&path));
                self.look(r.roots, self.then_play, ctx);
            }
            None => self.keep_watch(ctx),
        }
        self.remember();
    }

    /// Shows this folder again, and goes to it.
    fn bring_back(&mut self, path: PathBuf, ctx: &egui::Context) {
        let mut roots = self.roots();
        roots.iter_mut().for_each(|r| r.out.retain(|o| *o != path));
        self.look(roots, false, ctx);
        self.came = Some(path);
    }

    /// Something was read of what is open, or `None` if nothing of it can be.
    fn found(&mut self, songs: Option<Songs>, ctx: &egui::Context) {
        let Some(mut songs) = songs else {
            if self.then_play {
                let what = self.fresh.first().map(|p| p.display().to_string()).unwrap_or_default();
                self.say(ctx, format!("{} {what}", text::NO_FOLDER));
            }
            (self.then_play, self.fresh) = (false, Vec::new());
            // It may come back.
            self.keep_watch(ctx);
            return;
        };
        // Most of what comes and goes in a folder is no music. The list stays as it is then, and so does the next song.
        if self.unasked && self.called.is_none() && self.fresh.is_empty() && self.songs.renew(&songs) {
            self.keep_watch(ctx);
            return;
        }
        let fresh = if songs.all { std::mem::take(&mut self.fresh) } else { self.fresh.clone() };
        if songs.all {
            for path in &fresh {
                // One without songs is not opened at all.
                if let Some(n) = songs.roots.iter().position(|r| r.root.is(path) && r.files.is_empty()) {
                    let why = if songs.roots[n].gone() { text::NO_FOLDER } else { text::NO_SONGS };
                    self.say(ctx, format!("{why} {}", path.display()));
                    songs = songs.without(n);
                }
            }
            if songs.roots.is_empty() {
                self.then_play = false;
                self.keep_watch(ctx);
                return;
            }
        }
        // The first of them is the one to play, but if there is nothing in it, the next.
        let first = fresh.iter().take(if songs.all { usize::MAX } else { 1 }).find(|p| songs.within(p).is_some()).filter(|_| self.then_play).cloned();
        let same = songs.open() == self.songs.open() && !self.songs.files.is_empty();
        if !songs.all && (same || self.then_play && first.is_none() || self.called.is_some()) {
            return;
        }
        if songs.roots.iter().any(|r| self.songs.roots.iter().any(|o| o.root.path == r.root.path)) {
            songs.follow(&self.songs);
        } else {
            songs.choose_like(&self.songs);
            (self.list, self.reveal) = (0.0, true);
        }
        if let Some(from) = &self.came {
            songs.stand_on(from);
            self.keys = true;
        }
        self.songs = songs;
        self.songs.told(&self.history);
        // The places in the list are others now.
        (self.scan, self.next) = (None, None);
        if let Some(what) = self.called.take() {
            self.then_play = false;
            match self.songs.called(&what, &self.loved) {
                Some(i) => self.open_from(self.from(i, 1), ctx),
                None => self.say(ctx, format!("{} {what}", text::NOT_CALLED)),
            }
        } else if let Some(path) = first {
            self.then_play = false;
            let all = self.first_in(&path);
            if all.is_empty() && !self.songs.filter.asks() {
                self.say(ctx, format!("{} {}", text::ALL_HIDDEN, path.display()));
            } else if all.is_empty() {
                // What they are made of may not be known yet.
                self.then_first = Some(path);
            }
            self.open_from(all, ctx);
        } else if let Some(l) = &self.loaded {
            self.songs.play(&l.path, l.tune);
        }
        if self.songs.all {
            self.then_play = false;
            self.keep_watch(ctx);
            self.remember();
        }
    }

    /// Looks again at all that is open. The list stays as it is until all of the new one is there.
    fn refresh(&mut self, ctx: &egui::Context) {
        if self.reading.is_none() && self.songs.is_open() {
            self.look(self.songs.open(), false, ctx);
        }
    }

    /// Shows the list in another order. Whoever sorts all songs wants to see which come first; otherwise it goes to the one that
    /// plays, wherever that stands now.
    fn arrange(&mut self, arranged: Arranged) {
        let first = self.songs.now.is_none() || arranged.under == Under::Nothing && self.songs.arranged.under == Under::Nothing;
        self.songs.arrange(arranged);
        // The places in the list are others now.
        (self.scan, self.next) = (None, None);
        (self.jump, self.reveal) = (first.then_some(0.0), !first);
    }

    /// Notices what happens in the folders from now on.
    fn keep_watch(&mut self, ctx: &egui::Context) {
        let ctx = ctx.clone();
        self.watch = self.songs.is_open().then(|| Watch::new(&self.songs, move || ctx.request_repaint()));
    }

    fn ask(&mut self, wish: Wish) {
        let title = match wish {
            Wish::Folder => text::OPEN_FOLDER_TITLE,
            Wish::More => text::ADD_FOLDER_TITLE,
            _ => text::OPEN_TITLE,
        };
        let dialog = rfd::FileDialog::new().set_title(title).set_directory(self.songs.near());
        self.wish = Some(if matches!(wish, Wish::Folder | Wish::More) {
            (dialog, wish)
        } else {
            #[cfg(windows)]
            let dialog = dialog.add_filter(text::SONG_FILES, &[&songs::FORMATS[..], &playlist::TYPES].concat()).add_filter(text::ALL_FILES, &["*"]);
            // Elsewhere SONG.MOD is no .mod. And "all files" would be those with a dot in their name, so it is better
            // not to hide any: Amiga songs often have none.
            (dialog, Wish::Song)
        });
    }

    fn ask_list(&mut self) {
        let name = if let [one] = &self.songs.roots[..] { one.root.name() } else { text::SEVERAL.to_owned() };
        let dialog = rfd::FileDialog::new().set_title(text::KEEP_TITLE).set_directory(self.songs.near());
        self.wish = Some((dialog.add_filter(playlist::TYPES[0].to_uppercase(), &playlist::TYPES).set_file_name(format!("{name}.{}", playlist::TYPES[0])), Wish::Keep));
    }

    /// Writes a playlist of just the songs that are shown, and tells how it went.
    fn keep_list(&mut self, mut path: PathBuf, ctx: &egui::Context) {
        if !playlist::is(&path) {
            path.as_mut_os_string().push(format!(".{}", playlist::TYPES[0]));
            if path.exists() {
                self.say(ctx, format!("{} {}", path.file_name().unwrap_or_default().display(), text::EXISTS));
                return;
            }
        }
        let songs: Vec<_> = self.songs.shown(&self.loved).into_iter().map(|i| {
            let f = &self.songs.files[i];
            // One that is here for the stars of a tune is here for that tune.
            let best = || Some(()).filter(|_| self.loved.most(f.print) > 0).and_then(|_| self.loved.best(&f.path));
            playlist::Named { song: Entry { path: f.path.clone(), tune: f.tune.or_else(best) }, title: self.songs.title(i).0 }
        }).collect();
        let mut folders: Vec<PathBuf> = self.songs.roots.iter().flat_map(|r| r.folders.clone()).collect();
        folders.dedup();
        match playlist::write(&path, &songs, &folders) {
            Ok(0) => self.say(ctx, format!("{}: {}", text::SAVED, path.display())),
            Ok(n) => self.say(ctx, format!("{}: {}, {} {n}", text::SAVED, path.display(), text::NOT_KEPT)),
            Err(e) => self.say(ctx, format!("{}: {e}", path.display())),
        }
    }

    fn start_export(&mut self, kind: &'static str, rate: u32, bits: u16, headphones: bool) {
        let (Some(l), Some(render)) = (&self.loaded, self.render(kind, rate, bits, headphones)) else { return };
        let stem = wavelodia::title(&l.path);
        let voices = self.solo.named(&self.scopes.shown(l.analysis.used)).map_or(String::new(), |v| format!(", {v}"));
        let name = format!("{stem} ({}{}{voices}).{kind}", self.mode.title(), if headphones { text::FOR_HEADPHONES } else { "" });
        self.wish = Some((rfd::FileDialog::new().set_title(text::EXPORT_TITLE).add_filter(kind.to_uppercase(), &[kind]).set_file_name(name), Wish::Save(Box::new(render))));
    }

    /// Opens the dialog that was asked for, and does what the last one was for.
    fn dialogs(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        if let Some((dialog, wish)) = self.wish.take().filter(|_| self.asked.is_none()) {
            let dialog = dialog.set_parent(frame);
            let (send, answer) = std::sync::mpsc::channel();
            let how = match wish {
                Wish::Song => rfd::FileDialog::pick_file,
                Wish::Folder | Wish::More => rfd::FileDialog::pick_folder,
                Wish::Save(_) | Wish::Keep => rfd::FileDialog::save_file,
            };
            self.asked = Some(Asked { answer, wish });
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                failures::any();
                let chosen = how(dialog);
                let there = chosen.is_some() || !failures::any();
                send.send(there.then_some(chosen)).ok();
                ctx.request_repaint();
            });
        }
        let answer = match self.asked.as_ref().map(|a| a.answer.try_recv()) {
            None | Some(Err(std::sync::mpsc::TryRecvError::Empty)) => return,
            Some(a) => a.unwrap_or(None),
        };
        let Some(asked) = self.asked.take() else { return };
        match (answer, asked.wish) {
            (Some(Some(path)), Wish::Save(render)) => self.export_to(path, *render, ctx),
            (Some(Some(path)), Wish::Keep) => self.keep_list(path, ctx),
            (Some(Some(path)), Wish::Folder) => self.add(Vec::new(), vec![path], true, ctx),
            (Some(Some(path)), _) => self.take(vec![path], ctx),
            (Some(None), _) => {}
            (None, _) => self.say(ctx, text::NO_DIALOG),
        }
    }

    fn render(&self, kind: &'static str, rate: u32, bits: u16, headphones: bool) -> Option<Render> {
        let l = self.loaded.as_ref()?;
        let options = Options { quality: self.finish, rate, headphones, loops: 0, ..self.sound(l, self.chosen()) };
        Some(Render { kind, song: l.song.clone(), from: l.path.clone(), mode: self.mode, seconds: l.seconds, bits, options })
    }

    fn export_to(&mut self, mut path: PathBuf, r: Render, ctx: &egui::Context) {
        // Not every desktop adds the type to a name without one. It has not asked about the longer name either.
        if !path.extension().is_some_and(|e| ["wav", "flac"].iter().any(|k| e.eq_ignore_ascii_case(k))) {
            path.as_mut_os_string().push(format!(".{}", r.kind));
            if path.exists() {
                self.say(ctx, format!("{} {}", path.file_name().unwrap_or_default().display(), text::EXISTS));
                return;
            }
        }
        // It is read as it plays, and would be gone.
        if path.canonicalize().ok().is_some_and(|p| r.from.canonicalize().ok() == Some(p)) {
            self.say(ctx, text::SAME_FILE);
            return;
        }
        if let Some(e) = r.song.recorded().then(|| file::fits(r.seconds, r.options.rate).err()).flatten() {
            self.say(ctx, e);
            return;
        }
        let Render { song, from, mode, seconds, bits, options, .. } = r;
        let (export, even) = (Arc::new(Export::default()), self.even);
        self.export = Some(export.clone());
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            wavelodia::urgent::give_way();
            let made = guarded(|| {
                let mut player = Player::new(&song, mode, &options);
                let (mut all, mut block) = (Vec::new(), Block::default());
                while player.next_block(&mut block) && !export.stop.load(Ordering::Relaxed) {
                    all.extend_from_slice(&block.frames);
                    let done = (player.time() / (seconds + 5.0) * 950.0) as u32;
                    // Only per cents are shown, and a new picture for each block would take more time than the sound.
                    if (export.done.swap(done, Ordering::Relaxed) + 5) / 10 != (done + 5) / 10 {
                        ctx.request_repaint();
                    }
                }
                all
            });
            let result = made.and_then(|mut all| if export.stop.load(Ordering::Relaxed) {
                Err(text::STOPPED.into())
            } else {
                let level = Level::of(options.rate, &all);
                let gain = level.filter(|_| even).map_or_else(|| file_gain(&song, mode, &all), Level::gain);
                all.iter_mut().flatten().for_each(|s| *s *= gain);
                let loud = level.map(|l| l.loud + 20.0 * gain.log10());
                let tags = Tags::of(&Made { song: &song, path: &from, mode, options: &options, kind: file::kind(&path), bits, seconds, loud });
                file::write_told(&path, options.rate, bits, &all, &tags).map(|()| path).map_err(|e| e.to_string())
            });
            *export.result.lock().unwrap_or_else(|e| e.into_inner()) = Some(result);
            ctx.request_repaint();
        });
    }

    /// The logo, and beside it what belongs to the whole program. Above the list it is low, so that there is room for more songs.
    fn logo(&mut self, ui: &mut Ui, r: Rect, low: bool) {
        const APART: f32 = 28.0;
        // For the one that tells of a newer version, and the distance to it.
        const SIGN: f32 = 22.5;
        // The mark, where the name begins and how wide it is.
        let [clef, name, wide] = if low { [54.0, 57.0, 145.0] } else { [66.0, 70.0, 150.0] };
        let past = self.remembers || !self.history.plays.is_empty();
        // In one column with the signs below it.
        let gear = r.right() - if low { LIST + 14.0 } else { 11.0 };
        let clock = gear - if past { APART } else { 0.0 };
        let signs = clock - APART;
        // Beside a narrow list it is a little smaller, and if that is not enough, the mark stands alone.
        let room = signs - APART * 0.5 - 12.0 - TEXT;
        let scale = (room / (name + wide)).min(1.0);
        let (scale, wide, name) = if scale < 0.75 { ((room / clef).clamp(0.2, 1.0), 0.0, clef) } else { (scale, wide, name) };
        let logo = Rect::from_min_max(pos2(TEXT, r.top()), pos2(TEXT + (name + wide) * scale, r.bottom()));
        let p = &ui.painter().clone();
        self.icon.show(p, Rect::from_min_size(pos2(logo.left() - 1.0, logo.center().y - clef * scale / 2.0), egui::Vec2::splat(clef * scale)));
        let tagline = !low && wide > 0.0 && scale > 0.9;
        let (from, high) = (logo.left() + name * scale, wide * scale / 20.0);
        let middle = logo.center().y - if tagline { 9.0 } else { 0.0 };
        if wide > 0.0 {
            self.title.show(p, Rect::from_min_max(pos2(from, middle - high), pos2(logo.right(), middle + high)));
            // On the line that the letters of the name stand on, where there is room for it.
            let version = p.layout_no_wrap(text::version(), FontId::proportional(12.0), colour::quiet());
            let (end, mut x) = (signs - APART * 0.5 - 4.0, logo.right() + 5.0);
            let out = if let News::Out(n) = self.newer.news() { Some(n) } else { None };
            let sign = if out.is_some() { SIGN } else { 0.0 };
            let fine = ui.ctx().pixels_per_point();
            let top = ((middle + high) * fine).round() / fine - foot(&version);
            // The middle of the digits, as they are seen.
            let level = top + version.mesh_bounds.center().y;
            // If there is not room for both, a newer one is what has to be told.
            if x + version.size().x + sign < end + if sign > 0.0 { 3.0 } else { 0.0 } {
                let wide = version.size().x;
                p.galley(pos2(x, top), version, colour::quiet());
                x += wide + SIGN - 15.0;
            }
            if let Some(n) = out.filter(|_| x + 15.0 < end + 3.0) {
                let zone = Rect::from_center_size(pos2(x + 7.5, level), egui::Vec2::splat(20.0));
                let sign = ui.interact(zone, ui.id().with("newer"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(text::out_what(&n));
                widgets::know(ui.painter(), zone.center(), if sign.hovered() { colour::text() } else { colour::accent() });
                if sign.clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(newer::page()));
                }
            }
        }
        if tagline {
            p.text(pos2(from, logo.center().y + 6.0), Align2::LEFT_TOP, text::TAGLINE, FontId::proportional(13.0), colour::quiet());
        }
        self.about |= ui.interact(logo, ui.id().with("logo"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(text::ABOUT).clicked();
        let sign = |ui: &mut Ui, x: f32, name: &str, hint: &str, draw: &dyn Fn(&egui::Painter, egui::Pos2, Color32)| {
            let zone = Rect::from_center_size(pos2(x, logo.center().y), egui::Vec2::splat(APART));
            widgets::icon(ui, zone, ui.id().with(name), true, draw).on_hover_text(hint).clicked()
        };
        self.mini.turns |= sign(ui, signs, "small", text::SMALL, &|p, c, ink| widgets::small_one(p, c, 7.5, ink));
        self.settings |= sign(ui, gear, "settings", text::SETTINGS, &|p, c, ink| widgets::gear(p, c, 8.0, ink));
        if past {
            self.past |= sign(ui, clock, "past", text::HISTORY_HINT, &|p, c, ink| widgets::past(p, c, 7.0, ink));
        }
    }

    /// What is above the pictures. Without a list beside it there is still a logo to make room for.
    fn header(&mut self, ui: &mut Ui, list: bool) {
        let r = ui.max_rect();
        shade(ui.painter(), r.expand2(vec2(20.0, 12.0)));
        if glenz::on() {
            glenz::below(ui.painter(), r.expand2(vec2(20.0, 10.0)));
        }
        let left = if list { r.left() } else { SIDE + EDGE };
        if !list {
            self.logo(ui, r.with_max_x(left - EDGE), false);
        }
        let p = ui.painter();

        // The display.
        let modes = MODES + BESIDE + COMPARE;
        let lcd = Rect::from_min_max(pos2(left, r.top() + 2.0), pos2(r.right() - modes - 20.0, r.bottom() - 2.0));
        glass(p, lcd);
        if let Some((path, tune)) = self.loaded.as_ref().map(|l| (l.path.clone(), l.tune)) {
            ui.interact(lcd, ui.id().with("display"), Sense::click()).context_menu(|ui| {
                if ui.button(text::COPY).clicked() {
                    self.copy(path, tune, ui.ctx());
                    ui.close_menu();
                }
            });
        }
        let on = theme::on_glass();
        let glow = theme::letters();
        let (state, waits, trouble) = self.hitches(ui);
        let now = self.playing_now();
        let p = ui.painter();
        if theme::now() == theme::Theme::A500 {
            // The bar that tells how much is ready has the place of the lower one.
            theme::copper(p, lcd, waits.is_none());
        }
        let clip = p.with_clip_rect(lcd.shrink(8.0));
        if let Some(l) = &self.loaded {
            let name = l.called();
            // Where the letters of the three lines stand, on whole points of the screen, or they would be rounded each on its
            // own. The bar has its place below them, so that nothing moves when it comes and goes.
            let fine = ui.ctx().pixels_per_point();
            let lines = [29.5, 50.0, 66.5].map(|y| ((lcd.top() + y) * fine).round() / fine);
            let dim = glow.gamma_multiply(0.65);
            let write = |x: f32, line: usize, words: &str, sizes: &[f32], ink: Color32, end: f32| {
                let g = widgets::fitted(&clip, words, sizes, ink, end - x);
                let r = Rect::from_min_size(pos2(x, lines[line] - foot(&g)), g.size());
                clip.galley(r.min, g, ink);
                r
            };
            // Before the clock, however long the song is, with the star and its number between them.
            let right = lcd.right() - 16.0;
            let clock_at = right - 66.0 - 12.0;
            let last = clock_at - 64.0;
            let title = write(lcd.left() + 16.0, 0, &name, &[22.0, 20.0, 18.0], glow, last);
            if clip.layout_no_wrap(name.clone(), FontId::proportional(18.0), glow).size().x > last - title.left() {
                ui.interact(title, ui.id().with("title"), Sense::hover()).on_hover_text(name);
            }
            let mut end = title.right();
            // Beside it if there is room for all of it, and below it if there is not.
            let mut below = l.artist.as_deref();
            if let Some(artist) = below {
                let font = FontId::proportional(15.0);
                let long = clip.layout_no_wrap(artist.to_owned(), font.clone(), dim).size().x;
                if end + 12.0 + long < last {
                    end = write(end + 12.0, 0, artist, &[15.0], dim, clock_at).right();
                    below = None;
                }
            }
            // What comes after the star, or stands in its place.
            let mut after = end + 6.0;
            if let Some(i) = now {
                let c = pos2(end + 18.0, lcd.top() + 23.0);
                let stars = self.star(ui, &clip, c, i);
                after = c.x + 12.0;
                if stars > 1 {
                    after = write(after, 0, &stars.to_string(), &[15.0], glow, clock_at).right() + 2.0;
                }
            }
            let zone = Rect::from_center_size(pos2(after + 12.0, lcd.top() + 23.0), vec2(24.0, 24.0));
            let about = ui.interact(zone, ui.id().with("about the song"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            widgets::know(&clip, zone.center(), glow.gamma_multiply(if self.song_window.open { 1.0 } else if about.hovered() { 0.9 } else { 0.4 }));
            if about.on_hover_text(if self.song_window.open { text::SONG_WINDOW_CLOSE } else { text::SONG_WINDOW }).clicked() {
                self.song_window.turn(ui.input(|i| i.viewport().outer_rect));
            }
            let kind = l.song.format(self.options.subsong);
            let kind = below.map_or_else(|| kind.to_owned(), |artist| format!("{artist}  ·  {kind}"));
            write(lcd.left() + 16.0, 1, &kind, &[13.0], dim, right);
            // A recording has neither.
            let place = if l.song.recorded() {
                // Worth knowing that this is not from the recording.
                if self.mode == Mode::Enhanced && l.analysis.edge[0] > 0.0 { format!("{} {:.0} kHz", text::NEW_TREBLE, l.analysis.edge[0] / 1000.0) } else { String::new() }
            } else { format!("{} {:02}  {} {:02}", text::POSITION, state.place.position, text::ROW, state.place.row) };
            let place = clip.layout_no_wrap(place, FontId::monospace(12.0), dim);
            // While one waits, that is what one wants to read.
            let waiting = waits.as_ref().and_then(|w| w.words.clone());
            let place_at = right - if place.is_empty() || waiting.is_some() { 0.0 } else { place.size().x + 12.0 };
            let [short, long] = match &self.live {
                Ok(live) => {
                    text::sounds(&l.analysis.sounds, l.song.recorded(), live.rate)
                }
                Err(_) => Default::default(),
            };
            let calm = waiting.is_none();
            match waiting {
                // It is said while the sound is gone as well. The bar tells how much is ready again.
                _ if let Some((short, long, loud)) = trouble => {
                    let ink = if loud { glow } else { dim };
                    let shown = write(lcd.left() + 35.0, 2, short, &[13.0, 12.0], ink, place_at);
                    widgets::warning(&clip, pos2(lcd.left() + 23.0, shown.center().y), 6.5, glow);
                    let whole = shown.with_min_x(lcd.left() + 16.0).expand2(vec2(4.0, 1.0));
                    ui.interact(whole, ui.id().with("trouble"), Sense::hover()).on_hover_text(long);
                }
                Some(words) => drop(write(lcd.left() + 16.0, 2, &words, &[13.0], glow, place_at)),
                None => {
                    let shown = write(lcd.left() + 16.0, 2, &short, &[13.0], dim, place_at);
                    if !long.is_empty() {
                        ui.interact(shown.expand2(vec2(4.0, 1.0)), ui.id().with("sounds"), Sense::hover()).on_hover_text(long);
                    }
                }
            }
            let write = |line: usize, g: std::sync::Arc<egui::Galley>, ink: Color32| clip.galley(pos2(right - g.size().x, lines[line] - foot(&g)), g, ink);
            // While somebody holds the timeline, it tells where that would go.
            let time = self.held.zip(self.loaded.as_ref()).map_or(if self.live.is_ok() { state.time } else { self.left_at }, |(h, l)| f64::from(h) * l.seconds.max(0.1));
            write(0, clip.layout_no_wrap(clock(time), FontId::monospace(22.0), glow), glow);
            if calm {
                write(2, place, dim);
            }
            if let Some(w) = &waits {
                w.show(p, Rect::from_min_max(pos2(lcd.left() + 16.0, lcd.bottom() - 8.0), pos2(lcd.right() - 16.0, lcd.bottom() - 3.0)));
                ui.ctx().request_repaint();
            }
        } else {
            // What was open last time is on its way.
            let words = if self.reading.is_some() { text::LOOKING } else { text::EMPTY };
            clip.text(lcd.center(), Align2::CENTER_CENTER, words, FontId::proportional(18.0), glow.gamma_multiply(0.8));
        }

        drop(on);
        let area = Rect::from_min_max(pos2(r.right() - modes, r.top() + 3.0), r.max);
        let mut changed = false;
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(area).layout(Layout::left_to_right(Align::Min)), |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let recorded = self.loaded.as_ref().is_some_and(|l| l.song.recorded());
            let hint = |i: usize| match Mode::ALL[i] {
                m if recorded => text::RECORDED[m as usize],
                Mode::Original => text::ORIGINAL,
                Mode::Clean => text::CLEAN,
                Mode::Enhanced => text::ENHANCED,
            };
            if let Some(m) = ways::show(ui, self.mode, vec2(MODES, ROW), hint) {
                self.mode = m;
                changed = true;
            }
            ui.add_space(BESIDE);
            self.comparing(ui, COMPARE);
        });
        let area = Rect::from_min_max(pos2(r.right() - modes, r.top() + 3.0 + ROW + 8.0), r.max);
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(area).layout(Layout::left_to_right(Align::Min)), |ui| changed |= self.preset_bar(ui));
        if changed {
            self.change();
        }
    }

    /// What the sound waits for, and what went wrong with it.
    fn hitches(&mut self, ui: &Ui) -> (State, Option<waiting::Look>, Option<(&'static str, String, bool)>) {
        let (state, now) = (self.live.as_ref().map(Live::state).unwrap_or_default(), ui.input(|i| i.time));
        let waits = self.waiting.look(self.waits.or(state.waiting.filter(|_| self.playing)), state.stops + u32::from(self.waits.is_some()), || self.loaded.as_ref().map_or([0; 2], |l| l.song.prepared()), now);
        theme::follow((self.place() / self.loaded.as_ref().map_or(0.0, |l| l.seconds).max(0.1)) as f32);
        let how = gaps::How { mode: self.mode, quality: self.options.quality, simpler: self.simpler };
        let trouble = self.gaps.look(&state, self.playing, &how, now);
        // What one hears comes before what one sees.
        let still = self.visuals.look(state.supply, self.gives_way && self.playing && !state.finished, now);
        (self.scopes.still, self.scopes.down) = (still, self.visuals.down(now));
        if self.playing && !still && state.waiting.is_none() {
            theme::turn(ui.input(|i| i.stable_dt).min(0.1));
        }
        (state, waits, trouble.or_else(|| still.then(|| (text::VISUALS_SHORT, text::VISUALS_LONG.to_owned(), false))))
    }

    /// The star of a song in the display, which a click gives and takes. Tells how many it has.
    fn star(&self, ui: &Ui, clip: &egui::Painter, c: egui::Pos2, song: usize) -> u8 {
        let (stars, glow) = (self.stars(song, None), colour::accent());
        let loved = stars > 0;
        let star = ui.interact(Rect::from_center_size(c, vec2(24.0, 24.0)), ui.id().with("star"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        widgets::star(clip, c, 7.0, if loved { glow } else { glow.gamma_multiply(if star.hovered() { 0.9 } else { 0.4 }) }, loved);
        if star.on_hover_text(if loved { text::NO_FAVOURITE } else { text::FAVOURITE }).clicked() {
            self.mark(song, None, Change::Turn, ui.ctx());
        }
        stars
    }

    /// Which one this is, and whether there is a newer one.
    fn version(&self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let words = |t: &str| RichText::new(t).size(13.0);
        let quiet = |t: &str| words(t).color(colour::quiet());
        let own = format!("{} {}  \u{b7}  ", text::VERSION, env!("CARGO_PKG_VERSION"));
        let look = |ui: &mut Ui| {
            if ui.link(words(text::LOOK).color(colour::accent())).on_hover_text(text::LOOK_WHAT).clicked() {
                self.newer.look(&ctx);
            }
        };
        let told = match self.newer.news() {
            News::None => text::THE_NEWEST.to_owned(),
            News::Ahead(latest) => text::ahead(&latest),
            News::Asking => text::ASKING.to_owned(),
            News::Failed => text::NO_ANSWER.to_owned(),
            News::Unknown | News::Out(_) => String::new(),
        };
        // In the middle, which a row of several things does not find by itself.
        let id = ui.id().with("version");
        let wide = ui.data(|d| d.get_temp::<f32>(id)).unwrap_or(0.0);
        let row = ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(((ui.available_width() - wide) / 2.0).max(0.0));
            let from = ui.cursor().left();
            ui.label(quiet(&(own + &told)));
            match self.newer.news() {
                News::Out(n) => {
                    ui.hyperlink_to(words(&text::out(&n)).color(colour::accent()), newer::page()).on_hover_text(text::out_what(&n));
                }
                News::Unknown => look(ui),
                News::Failed => {
                    ui.label(quiet("  \u{b7}  "));
                    look(ui);
                }
                _ => {}
            }
            ui.min_rect().right() - from
        });
        if (row.inner - wide).abs() > 0.5 {
            ui.data_mut(|d| d.insert_temp(id, row.inner));
            ctx.request_repaint();
        }
    }

    /// What this program is, and whose work is in it. It lies over everything else, which goes on behind it.
    fn about(&mut self, ctx: &egui::Context) {
        const NAME: egui::Vec2 = vec2(260.0, 26.0);
        if !self.about {
            return;
        }
        let mark = if ctx.screen_rect().height() < 700.0 { MARK * 0.7 } else { MARK };
        self.about = !dialog(ctx, "about", 440.0, |ui| {
            let quiet = |t: &str| RichText::new(t).size(13.0).color(colour::quiet());
            let (r, _) = ui.allocate_exact_size(vec2(mark, mark / logo::WIDE), Sense::hover());
            self.mark.show(ui.painter(), r);
            ui.add_space(6.0);
            let (r, _) = ui.allocate_exact_size(NAME, Sense::hover());
            self.large_title.show(ui.painter(), r);
            ui.add_space(12.0);
            self.version(ui);
            ui.add_space(8.0);
            ui.label(RichText::new(text::ABOUT_WHAT).size(14.0));
            ui.add_space(8.0);
            ui.label(quiet(text::RIGHTS));
            ui.add_space(8.0);
            ui.hyperlink_to(RichText::new(text::HOME.trim_start_matches("https://")).size(14.0).color(colour::accent()), text::HOME).on_hover_text(text::HOME_WHAT);
            ui.add_space(18.0);
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                ui.label(RichText::new(text::THANKS).size(10.5).color(colour::quiet()));
                for (who, what) in text::THANKED {
                    ui.add_space(7.0);
                    ui.label(RichText::new(who).size(14.0));
                    ui.label(quiet(what));
                }
                ui.add_space(12.0);
                ui.label(quiet(text::LICENCES));
            });
            ui.add_space(16.0);
        });
    }

    fn settings(&mut self, ctx: &egui::Context) {
        const WIDTH: f32 = 560.0;
        // Of what is above and below what can be set. That goes by if there is not room for all of it.
        const AROUND: f32 = 190.0;
        /// Between two of the same group.
        const GAP: f32 = 7.0;
        if !self.settings {
            return;
        }
        self.settings = !sheet(ctx, "settings", WIDTH, |ui| {
            // From edge to edge, above and below what can be set.
            let line = |ui: &Ui| ui.painter().hline(ui.max_rect().x_range().expand(29.0), ui.cursor().top(), Stroke::new(1.0_f32, colour::line()));
            let (r, _) = ui.allocate_exact_size(vec2(WIDTH, 26.0), Sense::hover());
            widgets::gear(ui.painter(), r.left_center() + vec2(12.0, 0.0), 11.0, colour::quiet());
            ui.painter().text(r.left_center() + vec2(34.0, 1.5), Align2::LEFT_CENTER, text::SETTINGS, FontId::proportional(20.0), colour::text());
            let cross = r.right_center() - vec2(8.0, 0.0);
            let shut = ui.interact(Rect::from_center_size(cross, vec2(28.0, 28.0)), ui.id().with("cross"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            widgets::cross(ui.painter(), cross, 8.0, true, if shut.hovered() { colour::text() } else { colour::quiet() });
            ui.add_space(15.0);
            line(ui);
            ui.add_space(15.0);
            let most = ui.ctx().screen_rect().height() - AROUND;
            widgets::scrolls(ui, "settings", most, |ui| {
                let [appearance, playback, performance, heard, updates] = text::SETTING_GROUPS;
                widgets::group(ui, appearance, true);
                widgets::framed(ui, text::THEME, text::THEME_WHAT, 32.0, |ui| if let Some(t) = theme::choose(ui, 32.0) {
                    theme::set(t);
                });
                ui.add_space(GAP);
                if let Some((place, sun)) = theme::sunny() {
                    let [up, down] = sun.map(|t| clock((t / 60) as f64));
                    widgets::framed(ui, text::SIDE, &text::side_what(place, &up, &down), 32.0, |ui| if let Some(s) = theme::choose_side(ui, 32.0) {
                        theme::set_side(s);
                    });
                    ui.add_space(GAP);
                }
                widgets::several(ui, text::PANELS_ABOVE, text::PANELS_WHAT, &mut self.panels, &text::PANELS);
                ui.add_space(GAP);
                self.dots ^= widgets::setting(ui, text::DOTS, text::DOTS_WHAT, self.dots).clicked();
                widgets::group(ui, playback, false);
                self.twice ^= widgets::setting(ui, text::TWICE, text::TWICE_WHAT, self.twice).clicked();
                ui.add_space(GAP);
                self.resume ^= widgets::setting(ui, text::RESUME, text::RESUME_WHAT, self.resume).clicked();
                ui.add_space(GAP);
                widgets::framed(ui, text::CROSSFADE, text::CROSSFADE_WHAT, 28.0, |ui| {
                    let names = knobs::CROSSFADES.map(|s| if s > 0.0 { format!("{s} s") } else { text::NO_CROSSFADE.to_owned() });
                    let at = knobs::CROSSFADES.iter().rposition(|s| *s <= self.crossfade).unwrap_or(0);
                    let width = ui.available_width();
                    if let Some(i) = widgets::pieces(ui, &names.each_ref().map(String::as_str), at, width, 28.0, |_| "") {
                        self.crossfade = knobs::CROSSFADES[i];
                    }
                });
                ui.add_space(GAP);
                self.steady ^= widgets::setting(ui, text::STEADY, text::STEADY_WHAT, self.steady).clicked();
                widgets::group(ui, performance, false);
                if widgets::setting(ui, text::SIMPLER, text::SIMPLER_WHAT, self.simpler).clicked() {
                    self.simpler ^= true;
                    if let Ok(l) = &self.live {
                        l.keep_quality(!self.simpler);
                    }
                    self.change();
                }
                ui.add_space(GAP);
                self.gives_way ^= widgets::setting(ui, text::GIVES_WAY, text::GIVES_WAY_WHAT, self.gives_way).clicked();
                widgets::group(ui, heard, false);
                if widgets::setting(ui, text::REMEMBER, text::REMEMBER_WHAT, self.remembers).clicked() {
                    self.remembers ^= true;
                    self.listening = None;
                }
                ui.add_space(GAP);
                let mut enough = self.history.enough;
                widgets::numbers(ui, text::ENOUGH, text::ENOUGH_WHAT, text::OR, [(&mut enough.seconds, knobs::SECONDS, "s"), (&mut enough.percent, knobs::PERCENT, "%")]);
                if enough != self.history.enough {
                    self.history.enough = enough;
                    self.songs.told(&self.history);
                }
                widgets::group(ui, updates, false);
                self.newer.daily ^= widgets::setting(ui, text::DAILY, text::DAILY_WHAT, self.newer.daily).clicked();
            });
            ui.add_space(15.0);
            line(ui);
            ui.add_space(14.0);
            widgets::button(ui, text::CLOSE, 120.0, 34.0).clicked() || shut.clicked()
        });
    }

    /// What was played, the last first. A click plays it again.
    fn history(&mut self, ctx: &egui::Context) {
        const WIDTH: f32 = 520.0;
        const ROW: f32 = 26.0;
        if !self.past {
            return;
        }
        /// A day, or one of the plays.
        enum Entry {
            Day(i64),
            Play(usize, String),
        }
        let mut wanted = None;
        let height = (ctx.screen_rect().height() - 220.0).clamp(120.0, 520.0);
        self.past = !dialog(ctx, "history", WIDTH, |ui| {
            ui.label(RichText::new(text::HISTORY).size(18.0));
            ui.add_space(14.0);
            let plays = &self.history.plays;
            let (mut rows, mut before) = (Vec::new(), None);
            for (i, p) in plays.iter().enumerate().rev().filter(|p| self.history.counts(p.1)) {
                let (day, time) = history::when(p.begun);
                if before != Some(day) {
                    rows.push(Entry::Day(day));
                    before = Some(day);
                }
                rows.push(Entry::Play(i, time));
            }
            if rows.is_empty() {
                ui.label(RichText::new(text::NO_HISTORY).color(colour::quiet()));
            }
            ui.visuals_mut().clip_rect_margin = 0.0;
            egui::ScrollArea::vertical().max_height(height).auto_shrink([false, true]).show_rows(ui, ROW, rows.len(), |ui, range| {
                for row in &rows[range] {
                    let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
                    let mid = r.center().y;
                    match row {
                        Entry::Day(day) => {
                            ui.painter().text(pos2(r.left() + 4.0, mid + 2.0), Align2::LEFT_CENTER, history::day_text(*day), FontId::proportional(13.0), colour::accent());
                            ui.painter().hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0_f32, colour::line()));
                        }
                        Entry::Play(i, time) => {
                            let p = &plays[*i];
                            if response.hovered() {
                                ui.painter().filled(r, 4.0, colour::shade(0.26, 0.022));
                            }
                            let s = Stop { path: p.path.clone(), tune: p.tune };
                            // The time is written in another font, whose middle lies elsewhere.
                            let painter = ui.painter().with_clip_rect(r.with_max_x(r.right() - 12.0));
                            let name = widgets::fitted(&painter, &named(&s), &[14.0], colour::text(), r.width() - 54.0 - 12.0);
                            let time = painter.layout_no_wrap(time.clone(), FontId::monospace(12.0), colour::quiet());
                            let top = mid - name.size().y / 2.0;
                            painter.galley(pos2(r.left() + 4.0, top + foot(&name) - foot(&time)), time, colour::quiet());
                            painter.galley(pos2(r.left() + 54.0, top), name, colour::text());
                            if response.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(p.path.display().to_string()).clicked() {
                                wanted = Some(s);
                            }
                        }
                    }
                }
            });
            ui.add_space(18.0);
        });
        if let Some(s) = wanted {
            self.past = false;
            self.revisit(s, ctx);
        }
    }

    /// The small button for the queue, with the songs that wait behind it. They can be put in another order there.
    fn waiting(&mut self, ui: &mut Ui, at: egui::Pos2) {
        const LINE: f32 = 26.0;
        const MOST: usize = 10;
        let ctx = ui.ctx().clone();
        let mut place = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_center_size(at, vec2(BEFORE, BEFORE))));
        let n = self.ahead.queue().len();
        let button = widgets::round(&mut place, Sign::Queue(n), BEFORE, true, false);
        let menu = ui.make_persistent_id("queue");
        // Holding it opens the queue too, as with the button on the other side.
        let open = ui.memory(|m| m.is_popup_open(menu));
        if pressed(ui, &button, Some(menu)) && !open {
            ui.memory_mut(|m| m.open_popup(menu));
        }
        if !ui.memory(|m| m.is_popup_open(menu)) {
            self.carried = None;
            button.on_hover_text(if n > 0 { text::QUEUE_HINT } else { text::QUEUE_EMPTY });
            return;
        }
        let (mut wanted, mut gone, mut clear) = (None, None, false);
        // How many they are is to be seen meanwhile.
        let mut anchor = button.clone();
        anchor.rect.min.y -= 8.0;
        egui::popup::popup_above_or_below_widget(ui, menu, &anchor, egui::AboveOrBelow::Above, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
            ui.set_width(300.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            widgets::heading(ui, text::QUEUE, true);
            if n == 0 {
                egui::Frame::none().inner_margin(egui::Margin { left: 9.0, right: 9.0, top: 2.0, bottom: 8.0 }).show(ui, |ui| ui.with_layout(Layout::top_down(Align::Min), |ui| ui.label(RichText::new(text::QUEUE_EMPTY).size(13.0))));
                return;
            }
            if ui.input(|i| !i.pointer.any_down()) {
                self.carried = None;
            }
            egui::ScrollArea::vertical().max_height(LINE * MOST as f32).auto_shrink([false, true]).show_rows(ui, LINE, n, |ui, range| {
                let top = ui.cursor().top() - range.start as f32 * LINE;
                for i in range {
                    let (r, line) = ui.allocate_exact_size(vec2(ui.available_width(), LINE), Sense::click_and_drag());
                    let song = &self.ahead.queue()[i];
                    let cross = Rect::from_center_size(pos2(r.right() - 13.0, r.center().y), vec2(22.0, LINE));
                    let on = |zone: Rect| line.hover_pos().is_some_and(|h| zone.contains(h));
                    let held = self.carried == Some(i);
                    if held || self.carried.is_none() && line.hovered() {
                        ui.painter().filled(r.shrink2(vec2(0.0, 0.5)), 5.0, colour::shade(if held { 0.38 } else { 0.33 }, 0.026));
                    }
                    widgets::level(ui.painter(), pos2(r.left() + 24.0, r.center().y), Align::Max, &(i + 1).to_string(), 11.0, colour::quiet());
                    let name = widgets::fitted(ui.painter(), &named(&Stop { path: song.path.clone(), tune: song.tune.unwrap_or(0) }), &[14.0], colour::text(), cross.left() - r.left() - 38.0);
                    widgets::place(ui.painter(), pos2(r.left() + 34.0, r.center().y), Align::Min, name, 14.0, colour::text());
                    if held || line.hovered() {
                        widgets::cross(ui.painter(), cross.center(), 5.0, true, if on(cross) { colour::accent() } else { colour::quiet() });
                    }
                    if line.drag_started() {
                        self.carried = Some(i);
                    }
                    let clicked = line.clicked().then(|| line.interact_pointer_pos()).flatten();
                    line.on_hover_cursor(if held { egui::CursorIcon::Grabbing } else { egui::CursorIcon::PointingHand }).on_hover_text(text::QUEUE_LINE);
                    match clicked {
                        Some(p) if cross.contains(p) => gone = Some(i),
                        Some(_) => wanted = Some(i),
                        None => {}
                    }
                }
                // The others make room for the one that is held as it comes to them.
                if let (Some(from), Some(p)) = (self.carried, ui.input(|i| i.pointer.interact_pos())) {
                    let to = (((p.y - top) / LINE).max(0.0) as usize).min(n - 1);
                    if to != from {
                        self.ahead.shift(from, to);
                        (self.carried, self.peeked) = (Some(to), 0.0);
                    }
                }
            });
            ui.add_space(3.0);
            ui.separator();
            ui.add_space(3.0);
            clear = widgets::entry(ui, text::CLEAR_QUEUE).clicked();
        });
        if let Some(i) = gone {
            self.ahead.remove(i);
        }
        if clear {
            self.ahead.clear();
        }
        if clear || gone.is_some() {
            self.peeked = 0.0;
        }
        if let Some(i) = wanted {
            ui.memory_mut(egui::Memory::close_popup);
            self.go_to(self.ahead.waiting(i, &self.songs), 1, &ctx);
        }
    }

    /// The small button that goes back to what was heard before, with the last ones behind it.
    fn before(&mut self, ui: &mut Ui, at: egui::Pos2) {
        const SIZE: f32 = BEFORE;
        let ctx = ui.ctx().clone();
        let now = self.stop();
        let before = self.trail.before(now.as_ref()).map(|s| format!("{}: {}\n", text::BEFORE, named(s)));
        let latest = self.trail.latest(now.as_ref(), 10);
        let r = Rect::from_center_size(at, vec2(SIZE, SIZE));
        let mut place = ui.new_child(egui::UiBuilder::new().max_rect(r));
        let mut button = widgets::round(&mut place, Sign::Return, SIZE, before.is_some(), false);
        let menu = ui.make_persistent_id("before");
        let shown = ui.memory(|m| m.is_popup_open(menu));
        if !shown && !latest.is_empty() {
            button = button.on_hover_text(before.unwrap_or_default() + text::BEFORE_MORE);
        }
        if pressed(ui, &button, (!latest.is_empty()).then_some(menu)) {
            self.go_back(&ctx);
        }
        let (mut wanted, mut all) = (None, false);
        egui::popup::popup_above_or_below_widget(ui, menu, &button, egui::AboveOrBelow::Above, egui::PopupCloseBehavior::CloseOnClick, |ui| {
            ui.set_width(300.0);
            ui.label(RichText::new(text::LATEST).size(11.0).color(colour::quiet()));
            for s in latest {
                let line = ui.add_sized([ui.available_width(), 22.0], egui::SelectableLabel::new(false, "")).on_hover_text(s.path.display().to_string());
                let inside = line.rect.shrink2(vec2(4.0, 0.0));
                let name = widgets::fitted(ui.painter(), &named(&s), &[14.0], colour::text(), inside.width());
                ui.painter().galley(inside.left_center() - vec2(0.0, name.size().y * 0.5), name, colour::text());
                if line.clicked() {
                    wanted = Some(s);
                }
            }
            if !self.history.plays.is_empty() {
                ui.separator();
                all = ui.selectable_label(false, text::ALL_PLAYED).clicked();
            }
        });
        self.past |= all;
        if let Some(s) = wanted {
            self.revisit(s, &ctx);
        }
    }

    /// Two sounds beside each other: a button to begin, and then one for each and a cross to end it, in the same room.
    fn comparing(&mut self, ui: &mut Ui, width: f32) {
        const HEIGHT: f32 = ROW;
        const END: f32 = 20.0;
        let slow = self.live.as_ref().is_ok_and(|l| l.state().beside == Beside::TooMuch);
        let mut clicked = false;
        if self.beside.is_none() {
            if widgets::button(ui, text::AB, width, HEIGHT).on_hover_text(text::AB_HINT).clicked() {
                self.compare(true);
                clicked = true;
            }
        } else {
            ui.spacing_mut().item_spacing.x = 4.0;
            let hint = |_| if slow { text::AB_SLOW } else { text::SIDE_HINT };
            if let Some(i) = widgets::pieces(ui, &text::SIDES, usize::from(self.second), width - END - 4.0, HEIGHT, hint) {
                clicked = true;
                if i != usize::from(self.second) {
                    self.swap();
                }
            }
            let (r, end) = ui.allocate_exact_size(vec2(END, HEIGHT), Sense::click());
            widgets::cross(ui.painter(), r.center(), 5.0, true, if end.hovered() { colour::accent() } else { colour::quiet() });
            if end.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(text::AB_END).clicked() {
                self.compare(false);
                clicked = true;
            }
        }
        // The list of enhancements stays open for this, since that is where one wants to go next.
        self.listed[1] |= clicked && self.listed[0];
    }

    /// Whether the song begins again when it is over.
    fn turn_repeat(&mut self) {
        self.passes = match (&self.loaded, &self.live) {
            (Some(l), Ok(live)) if self.repeat && l.song.recorded() => (live.state().time / l.seconds.max(0.1)) as u32,
            _ => 0,
        };
        self.repeat ^= true;
        self.change();
        self.prepare_beside();
    }

    /// The name of the preset between two arrows, a list of all behind it, and a button to keep what is set now.
    fn preset_bar(&mut self, ui: &mut Ui) -> bool {
        const GAP: f32 = 6.0;
        const STEP: f32 = 28.0;
        ui.spacing_mut().item_spacing.x = GAP;
        let own = preset::built_in().len();
        let edited = self.turned() != self.presets[self.preset].sound;
        let count = self.presets.len();
        let mut wanted = None;
        if widgets::button(ui, "\u{2039}", STEP, ROW).on_hover_text(text::PRESET_BACK).clicked() {
            wanted = Some((self.preset + count - 1) % count);
        }
        let name = format!("{}{}", self.presets[self.preset].name, if edited { text::EDITED } else { "" });
        let shown = widgets::field(ui, &name, MODES - 2.0 * (STEP + GAP), ROW, self.mode == Mode::Enhanced);
        if widgets::button(ui, "\u{203a}", STEP, ROW).on_hover_text(text::PRESET_NEXT).clicked() {
            wanted = Some((self.preset + 1) % count);
        }
        let list = ui.make_persistent_id("presets");
        if shown.clicked() {
            ui.memory_mut(|m| m.toggle_popup(list));
        }
        let (mut gone, mut begun, mut named) = (None, None, false);
        // As wide as the whole bar.
        let mut anchor = shown.clone();
        (anchor.rect.min.x, anchor.rect.max.x) = (ui.min_rect().left(), ui.max_rect().right());
        egui::popup::popup_above_or_below_widget(ui, list, &anchor, egui::AboveOrBelow::Below, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
            for (i, p) in self.presets.iter().enumerate() {
                if i == own {
                    ui.add_space(4.0);
                    ui.label(RichText::new(text::OWN_PRESETS).size(11.0).color(colour::quiet()));
                }
                ui.horizontal(|ui| {
                    if let Some((_, name)) = self.renaming.as_mut().filter(|r| r.0 == i) {
                        let line = ui.add(egui::TextEdit::singleline(name).desired_width(ui.available_width() - 8.0).char_limit(40));
                        named = line.lost_focus();
                        if !named && !line.has_focus() {
                            line.request_focus();
                        }
                        return;
                    }
                    let left = ui.cursor().left();
                    if ui.selectable_label(i == self.preset, &p.name).clicked() {
                        wanted = Some(i);
                    }
                    if !p.hint.is_empty() {
                        ui.add_space(left + 96.0 - ui.cursor().left());
                        ui.label(RichText::new(p.hint).size(13.0).color(colour::quiet()));
                    }
                    if i >= own {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            let mut sign = |what: &str, draw: fn(&egui::Painter, egui::Pos2, Color32)| {
                                let (zone, _) = ui.allocate_exact_size(vec2(24.0, ui.available_height()), Sense::hover());
                                widgets::icon(ui, zone, ui.id().with((what, i)), true, draw).on_hover_text(what).clicked()
                            };
                            if sign(text::DELETE, |p, c, ink| widgets::cross(p, c - vec2(0.0, 1.0), 6.0, true, ink)) {
                                gone = Some(i);
                            }
                            if sign(text::RENAME, |p, c, ink| widgets::pencil(p, c - vec2(0.0, 1.0), 6.0, ink)) {
                                begun = Some((i, p.name.clone()));
                            }
                        });
                    }
                });
            }
        });
        if wanted.is_some() || gone.is_some() {
            ui.memory_mut(|m| if m.is_popup_open(list) { m.close_popup() });
        }
        // A click anywhere else keeps the name, as Enter does.
        let open = ui.memory(|m| m.is_popup_open(list));
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.renaming = None;
        } else if named || !open {
            self.rename(ui.ctx(), own, open && gone.is_none());
        }
        if begun.is_some() {
            self.renaming = begun;
        }
        ui.add_space(BESIDE - GAP);
        // As it is, it would only be the same once more under another name.
        let keep = ui.add_enabled_ui(edited, |ui| widgets::button(ui, text::SAVE, COMPARE, ROW)).inner;
        let keep = keep.on_disabled_hover_text(text::nothing_to_save(&self.presets[self.preset].name));
        let form = ui.make_persistent_id("save preset");
        if keep.clicked() {
            self.name = if self.preset >= own { self.presets[self.preset].name.clone() } else { String::new() };
            ui.memory_mut(|m| m.toggle_popup(form));
        }
        let mut anchor = keep.clone();
        anchor.rect.min.x = anchor.rect.right() - 250.0;
        let mut save = false;
        egui::popup::popup_above_or_below_widget(ui, form, &anchor, egui::AboveOrBelow::Below, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
            ui.label(RichText::new(text::PRESET_NAME).size(13.0).color(colour::quiet()));
            ui.horizontal(|ui| {
                let line = ui.add(egui::TextEdit::singleline(&mut self.name).desired_width(166.0).char_limit(40));
                save = line.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                save |= widgets::button(ui, text::SAVE, 56.0, 26.0).clicked();
                if keep.clicked() {
                    line.request_focus();
                }
            });
        });
        if !ui.memory(|m| m.is_popup_open(form)) {
            keep.on_hover_text(text::SAVE_HINT);
        }

        let ctx = ui.ctx().clone();
        let name = preset::tidy(&self.name);
        if save && !name.is_empty() {
            let new = Preset { name, hint: "", sound: self.turned() };
            let same = self.presets.iter().position(|p| p.name.to_lowercase() == new.name.to_lowercase());
            if same.is_some_and(|i| i < own) {
                self.say(&ctx, text::NAME_TAKEN);
            } else {
                self.preset = same.unwrap_or(count);
                match same {
                    Some(i) => self.presets[i] = new,
                    None => self.presets.push(new),
                }
                self.keep_presets(&ctx, own);
                ctx.memory_mut(|m| m.close_popup());
            }
        }
        if let Some(i) = gone {
            self.presets.remove(i);
            if self.preset == i {
                // The sound stays as it is, now as a change of the standard one.
                self.preset = 0;
            } else if self.preset > i {
                self.preset -= 1;
            }
            self.keep_presets(&ctx, own);
            return false;
        }
        let Some(i) = wanted else { return false };
        self.preset = i;
        self.options = self.presets[i].sound.on(self.options);
        self.groups = self.groups.for_preset();
        // Presets are about the knobs that only this mode has.
        self.mode = Mode::Enhanced;
        true
    }

    /// Gives one of the user's own presets the name that was typed. If it is taken, it can be typed again while the list is `open`.
    fn rename(&mut self, ctx: &egui::Context, own: usize, open: bool) {
        let Some((which, name)) = self.renaming.take() else { return };
        match preset::rename(&mut self.presets, which, &name) {
            Ok(true) => self.keep_presets(ctx, own),
            Ok(false) => {}
            Err(other) => {
                self.say(ctx, if other < own { text::NAME_TAKEN } else { text::OWN_NAME_TAKEN });
                self.renaming = open.then_some((which, name));
            }
        }
    }

    fn keep_presets(&mut self, ctx: &egui::Context, own: usize) {
        if let Err(e) = preset::save(&self.presets[own..]) {
            self.say(ctx, format!("{}: {e}", text::NOT_SAVED));
        }
    }

    /// The front panel: its name and the enhancements above, and below them groups of knobs that spread out over the width
    /// there is.
    fn controls(&mut self, ui: &mut Ui, plate: Rect) {
        let head = plate.with_max_y(plate.top() + widgets::HEAD);
        widgets::headed(ui.painter(), plate);
        ui.painter().text(head.left_center() + vec2(14.0, 1.0), Align2::LEFT_CENTER, text::PANEL, FontId::proportional(13.0), colour::text());
        let around = self.options.headphones;
        let was_even = self.even;
        let body = Rect::from_min_max(head.left_bottom() + vec2(10.0, 9.0), plate.max - vec2(12.0, 5.0));
        // Rather than press everything together, the last stage moves up into the head, behind a button.
        let wide = body.width() >= KNOBS + LAMPS + 4.0 * APART;
        let mut changed = ui.allocate_new_ui(egui::UiBuilder::new().max_rect(head), |ui| {
            let mut free = head.right() - 38.0;
            let mut changed = self.enhancements(ui, &mut free);
            if !wide {
                let (original, menu) = (self.mode == Mode::Original, ui.make_persistent_id("stage"));
                let at = Stage::ALL.iter().position(|s| *s == self.options.stage).unwrap_or(0);
                let lit = original || self.mode == Mode::Enhanced && self.groups.has(Group::Stage) && self.options.stage != Stage::Off;
                let state = if original { self.options.amiga.name() } else if lit { text::STAGES[at] } else { text::ALL_OFF };
                let button = widgets::told(ui, pos2(free - 6.0, head.center().y), text::STAGE_TOO, state, lit);
                if button.clicked() {
                    ui.memory_mut(|m| m.toggle_popup(menu));
                }
                egui::popup::popup_above_or_below_widget(ui, menu, &button, egui::AboveOrBelow::Above, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                        ui.set_min_width(STAGE);
                        changed |= self.stage(ui);
                    });
                });
            }
            changed
        }).inner;
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(body), |ui| changed |= self.knob_groups(ui, wide));
        if self.even != was_even {
            self.even_out();
        }
        if let Ok(l) = &self.live {
            l.volume(self.loudness());
            l.fuller_bass(self.fuller);
        }
        let now = self.options.headphones;
        if let (true, Ok(Live { worn: Some(worn), .. })) = (now != around, &self.live) {
            self.ears.choose(*worn, now);
            if let Some([.., k, _]) = &mut self.keepers {
                k.keep(self.ears.write());
            }
        }
        if changed {
            self.change();
        }
    }

    /// The switches for how one listens.
    fn listening(&mut self, ui: &mut Ui, wide: f32) -> bool {
        let mut changed = false;
        let o = &mut self.options;
        let switch = |ui: &mut Ui, enabled: bool, name: &str, hint: &str, on: &mut bool| {
            ui.add_enabled_ui(enabled, |ui| {
                let r = widgets::small_toggle(ui, name, *on, wide, 20.0);
                let clicked = if hint.is_empty() { r } else { r.on_hover_text(hint) }.clicked();
                *on ^= clicked;
                clicked
            }).inner
        };
        changed |= switch(ui, self.mode != Mode::Original, text::HEADPHONES, text::HEADPHONES_HINT, &mut o.headphones);
        let mut best = o.quality == Quality::Best;
        let eased = self.live.as_ref().is_ok_and(|l| l.state().eased.is_some());
        changed |= switch(ui, true, text::BEST, if eased { text::EASED } else { text::BEST_HINT }, &mut best);
        o.quality = if best { Quality::Best } else { Quality::Live };
        changed |= switch(ui, true, text::EVEN, text::EVEN_WHAT, &mut self.even);
        // This is done on the way out, and nothing has to be calculated anew.
        switch(ui, true, text::FULLER, text::FULLER_WHAT, &mut self.fuller);
        changed
    }

    /// What the sound passes through at the end, and how hard.
    fn stage(&mut self, ui: &mut Ui) -> bool {
        let mut changed = false;
        let percent = |v: f32| format!("{:.0} %", v * 100.0);
        let usual = self.presets[self.preset].sound.on(Options::default());
        let (original, enhanced) = (self.mode == Mode::Original, self.mode == Mode::Enhanced);
        // Its music never went through an Amiga.
        let pc = self.loaded.as_ref().is_some_and(|l| l.song.level().is_some() || l.song.recorded());
        let top = ui.cursor().top();
        let o = &mut self.options;
        let (from, before) = (ui.cursor().left(), *o);
        // Which Amiga it is cannot be switched off.
        let lit = self.groups.has(Group::Stage) || original;
        // With the switch at nothing, it is as good as off.
        let sounds = lit && o.stage != Stage::Off;
        row(ui, original && !pc || enhanced, lit, &mut |ui| {
            if original {
                let mut chosen = Amiga::ALL.iter().position(|a| *a == o.amiga).unwrap_or(0);
                let (r, turned) = widgets::switch(ui, &Amiga::ALL.map(Amiga::name), &mut chosen);
                r.on_hover_text(text::AMIGA_HINTS[chosen]);
                o.amiga = Amiga::ALL[chosen];
                changed |= turned;
                ui.add_enabled_ui(false, |ui| widgets::knob(ui, (text::WARMTH, colour::force()), &mut o.warmth, 0.0..=1.0, usual.warmth, percent));
                return;
            }
            let mut chosen = Stage::ALL.iter().position(|s| *s == o.stage).unwrap_or(0);
            let (r, turned) = widgets::switch(ui, &text::STAGES, &mut chosen);
            r.on_hover_text(text::STAGE_HINTS[chosen]);
            o.stage = Stage::ALL[chosen];
            changed |= turned;
            ui.add_enabled_ui(o.stage != Stage::Off, |ui| changed |= widgets::knob(ui, (text::WARMTH, colour::force()), &mut o.warmth, 0.0..=1.0, usual.warmth, percent).1);
        });
        if (o.stage, o.warmth) != (before.stage, before.warmth) {
            self.groups.set(Group::Stage, true);
        }
        if title(ui, [from, top], text::STAGE, enhanced.then_some((sounds, true))) {
            self.groups.set(Group::Stage, !sounds);
            if o.stage == Stage::Off {
                o.stage = Options::default().stage;
            }
            changed = true;
        }
        changed
    }

    fn knob_groups(&mut self, ui: &mut Ui, wide: bool) -> bool {
        let mut changed = false;
        let percent = |v: f32| format!("{:.0} %", v * 100.0);
        // A double click takes a knob back to where the preset has it.
        let usual = self.presets[self.preset].sound.on(Options::default());
        let (original, enhanced) = (self.mode == Mode::Original, self.mode == Mode::Enhanced);
        let recorded = self.loaded.as_ref().is_some_and(|l| l.song.recorded());
        let gap = ((ui.available_width() - KNOBS - LAMPS + if wide { 0.0 } else { STAGE }) / if wide { 4.0 } else { 3.0 }).max(APART);
        let (top, bottom) = (ui.max_rect().top(), ui.max_rect().bottom());
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            let between = |ui: &mut Ui, wide: f32| {
                let x = (ui.cursor().left() + wide / 2.0).round() + 0.5;
                ui.painter().vline(x, top..=bottom, Stroke::new(1.0_f32, colour::line()));
                ui.add_space(wide);
            };
            let o = &mut self.options;
            let has = self.groups;

            let from = ui.cursor().left();
            row(ui, true, true, &mut |ui| {
                widgets::knob(ui, (text::VOLUME, colour::accent()), &mut self.volume, 0.0..=1.0, 0.8, percent);
            });
            title(ui, [from, top], text::OUTPUT, None);
            between(ui, gap);

            let (from, before) = (ui.cursor().left(), *o);
            let lit = has.has(Group::Space);
            row(ui, !(original && recorded), lit, &mut |ui| {
                // The Amiga puts two voices hard left and two hard right.
                let (width, usual) = if original { (&mut o.amiga_width, usual.amiga_width) } else { (&mut o.width, usual.width) };
                changed |= widgets::knob(ui, (text::WIDTH, colour::accent()), width, 0.0..=1.0, usual, percent).1;
            });
            row(ui, enhanced, lit, &mut |ui| {
                ui.add_enabled_ui(!recorded, |ui| changed |= widgets::knob(ui, (text::DEPTH, colour::accent()), &mut o.depth, 0.0..=1.0, usual.depth, percent).1).response.on_disabled_hover_text(text::VOICES_ONLY);
                changed |= widgets::knob(ui, (text::ROOM, colour::accent()), &mut o.room, 0.0..=2.0, usual.room, percent).1;
            });
            // Whoever turns a knob wants to hear it.
            if [o.width, o.amiga_width, o.depth, o.room] != [before.width, before.amiga_width, before.depth, before.room] {
                self.groups.set(Group::Space, true);
            }
            if title(ui, [from, top], text::SPACE, Some((lit, !(original && recorded)))) {
                self.groups.set(Group::Space, !lit);
                changed = true;
            }
            between(ui, gap);

            let (from, before) = (ui.cursor().left(), *o);
            let lit = has.has(Group::Tone);
            row(ui, enhanced, lit, &mut |ui| {
                changed |= widgets::knob(ui, (text::BASS, colour::accent()), &mut o.bass, 0.0..=1.0, usual.bass, percent).1;
                ui.add_enabled_ui(!recorded, |ui| changed |= widgets::knob(ui, (text::BODY, colour::accent()), &mut o.body, 0.0..=1.0, usual.body, percent).1).response.on_disabled_hover_text(text::VOICES_ONLY);
                ui.add_enabled_ui(!recorded, |ui| {
                    let (r, turned) = widgets::knob(ui, (text::STRINGS, colour::soft()), &mut o.strings, 0.0..=1.0, usual.strings, percent);
                    r.on_hover_text(text::STRINGS_HINT);
                    changed |= turned;
                }).response.on_disabled_hover_text(text::VOICES_ONLY);
                changed |= widgets::knob(ui, (text::PUNCH, colour::force()), &mut o.punch, 0.0..=1.0, usual.punch, percent).1;
            });
            if [o.bass, o.body, o.strings, o.punch] != [before.bass, before.body, before.strings, before.punch] {
                self.groups.set(Group::Tone, true);
            }
            if title(ui, [from, top], text::TONE, Some((lit, enhanced))) {
                self.groups.set(Group::Tone, !lit);
                changed = true;
            }
            between(ui, if wide { gap } else { ui.available_width() - LAMPS });

            if wide {
                changed |= self.stage(ui);
                between(ui, ui.available_width() - LAMPS);
            }

            let from = ui.cursor().left();
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.add_space(17.0);
                changed |= self.listening(ui, LAMPS);
            });
            title(ui, [from, top], text::LISTENING, None);
        });
        changed
    }

    /// How many of them are on, the list to choose from behind that, and what switches them off together.
    /// Where what stands left of them has to end goes into `free`.
    fn enhancements(&mut self, ui: &mut Ui, free: &mut f32) -> bool {
        let mut changed = false;
        let (r, enhanced) = (ui.max_rect(), self.mode == Mode::Enhanced);
        let recorded = self.loaded.as_ref().is_some_and(|l| l.song.recorded());
        let menu = ui.make_persistent_id("enhancements");
        let lit = self.groups.has(Group::Better);
        let room = self.groups.heard(self.options, self.better).0.room;
        ui.add_enabled_ui(enhanced, |ui| {
            if widgets::power(ui, pos2(r.right() - 20.0, r.center().y), text::ENHANCEMENTS, lit, enhanced).on_hover_text(if lit { text::GROUP_OFF } else { text::GROUP_ON }).clicked() {
                self.groups.set(Group::Better, !lit);
                changed = true;
            }
            let (on, of) = self.better.count(recorded);
            let does = self.work.as_ref().and_then(Working::found).zip(self.loaded.as_ref()).map(|(w, l)| better::does(&l.analysis, w, room, self.better.0[better::REBUILT]));
            let busy = does.as_ref().map(|d| self.better.busy(recorded, d));
            let state = if lit { text::on_of(on, of, busy) } else { text::ALL_OFF.to_owned() };
            let button = widgets::told(ui, pos2(*free, r.center().y), text::ENHANCEMENTS, &state, lit);
            // With room for the longest text, for that comes later, and nothing may move away from under the mouse.
            *free = button.rect.left().min(*free - 234.0);
            if button.clicked() {
                ui.memory_mut(|m| m.toggle_popup(menu));
            }
            if !enhanced {
                button.on_disabled_hover_text(text::ENHANCED_ONLY);
                return;
            }
            let mut anchor = button.clone();
            let synths = self.work.as_ref().and_then(Working::found).zip(self.loaded.as_ref()).filter(|(w, _)| w.rebuilt > 0);
            self.listed[0] = ui.memory(|m| m.is_popup_open(menu));
            self.rebuilt &= self.listed[0] && synths.is_some();
            anchor.rect.min.x = anchor.rect.right() - 2.0 * WIDE - GAP - 14.0;
            egui::popup::popup_above_or_below_widget(ui, menu, &anchor, egui::AboveOrBelow::Above, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
                if let Some((w, l)) = synths.filter(|_| self.rebuilt) {
                    self.rebuilt = !rebuilt_list(ui, w, l);
                    return;
                }
                let order = better::shown();
                let before = self.better;
                if widgets::choice(ui, text::ALL.0, text::ALL.1, 0, on > 0, WIDE, None).clicked() {
                    self.better.turn_all(recorded);
                }
                ui.add(egui::Separator::default().spacing(7.0));
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = GAP;
                    for column in order.chunks(order.len().div_ceil(2)) {
                        ui.vertical(|ui| {
                            for &i in column {
                                let (part, idle) = (&PARTS[i], Better::idle(i, recorded));
                                ui.add_enabled_ui(idle.is_none(), |ui| {
                                    let does = does.filter(|_| idle.is_none()).map(|d| d[i]);
                                    let note = does.map(|d| match d {
                                        Does::Nothing if (part.name, part.hint) == text::TREBLE => (text::NOT_CUT.to_owned(), false),
                                        Does::Nothing => (text::NOTHING_HERE.to_owned(), false),
                                        Does::Waits => (text::NEEDS_SYNTHS.to_owned(), false),
                                        Does::Something => (text::WORKS.to_owned(), true),
                                        Does::In(some, all) => (text::in_samples(some, all), true),
                                    });
                                    let note = note.as_ref().map(|n| (&*n.0, n.1));
                                    let r = widgets::choice(ui, part.name, part.hint, part.weight, self.better.0[i] && idle.is_none(), WIDE, note);
                                    if let (Some(Does::In(..)), Some(n), text::REBUILT) = (does, note, (part.name, part.hint)) {
                                        self.rebuilt |= widgets::more(ui, r.rect, n.0, self.better.0[i]).on_hover_text(text::REBUILT_SHOW).clicked();
                                    }
                                    if r.clicked() {
                                        self.better.0[i] ^= true;
                                    }
                                    r.on_disabled_hover_text(idle.unwrap_or_default());
                                });
                            }
                        });
                    }
                });
                if before != self.better {
                    changed = true;
                    self.groups.set(Group::Better, true);
                    if let Some([_, k, ..]) = &mut self.keepers {
                        k.keep(self.better.write());
                    }
                }
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = GAP;
                    widgets::meaning(ui, text::WEIGHT, WIDE);
                    if recorded {
                        widgets::remark(ui, text::NO_VOICES, WIDE);
                    } else if does.is_some_and(|d| (0..PARTS.len()).any(|i| Better::idle(i, false).is_none() && d[i] == Does::Nothing)) {
                        widgets::remark(ui, text::DIM_ONES, WIDE);
                    }
                });
            });
            if std::mem::take(&mut self.listed[1]) {
                ui.memory_mut(|m| m.open_popup(menu));
            }
            if !ui.memory(|m| m.is_popup_open(menu)) {
                button.on_hover_text(text::ENHANCEMENTS_HINT);
            }
        });
        changed
    }

    /// To the song before, play or pause, and on to the next.
    fn keys_of_transport(&mut self, ui: &mut Ui, sizes: [f32; 3]) {
        let more = |by| self.ahead.any(by, &self.songs, &self.loved);
        let (back, on) = (more(-1), more(1));
        let state = self.live.as_ref().map(Live::state).unwrap_or_default();
        let sign = if self.playing && !state.finished { Sign::Pause } else { Sign::Play };
        let tapped = std::mem::take(&mut self.tapped);
        // Once the song is under way this goes to its beginning first, as in other players.
        let again = to_beginning(self.loaded.is_some() && self.loading.is_none(), self.place(), back);
        let signs = [(Sign::Back, back || again), (sign, self.loaded.is_some()), (Sign::Forward, on)];
        let [back, play, on] = std::array::from_fn(|i| {
            let r = widgets::round(ui, signs[i].0, sizes[i], signs[i].1, i == 1 && tapped);
            if i == 0 { r.on_hover_text(text::TO_BEGINNING[usize::from(self.ahead.by_chance())]) } else { r }.clicked()
        });
        if back && again {
            self.play(0.0);
        } else if back {
            self.step(-1, ui.ctx());
        }
        if play {
            self.toggle();
        }
        if on {
            self.step(1, ui.ctx());
        }
    }

    /// What the case of the A500 has below the timeline: slits for the warm air, and its two lamps.
    fn slits(&self, ui: &Ui, line: Rect) {
        const LAMP: egui::Vec2 = vec2(12.0, 4.0);
        let (y, p) = (line.center().y + 27.0, ui.painter());
        if line.width() < 130.0 {
            return;
        }
        let state = self.live.as_ref().map(Live::state).unwrap_or_default();
        let mut right = line.right();
        let [disk, power] = [("DISK", text::DISK), ("POWER", text::POWER)].map(|(name, hint)| {
            let lamp = Rect::from_center_size(pos2(right - 1.0 - LAMP.x * 0.5, y), LAMP);
            let name = widgets::level(p, pos2(lamp.left() - 7.0, y), Align::Max, name, 8.2, colour::quiet());
            ui.interact(name.union(lamp).expand(3.0), ui.id().with(hint), Sense::hover()).on_hover_text(hint);
            right = name.left() - 13.0;
            lamp
        });
        theme::power_and_disk(p, [power, disk], state.filter, self.loading.is_some() || state.waiting.is_some_and(|_| self.playing));
        if right - line.left() > 60.0 {
            theme::vents(p, Rect::from_min_max(pos2(line.left(), y - 5.5), pos2(right - 6.0, y + 5.5)));
        }
    }

    /// Where the song is, with its parts and those one goes back to.
    fn seek(&mut self, ui: &mut Ui, width: f32) {
        let seconds = self.loaded.as_ref().map_or(0.0, |l| l.seconds).max(0.1);
        let mut warm = self.warm;
        if let Some(l) = &self.listening {
            history::warmth(&mut warm, &l.parts());
        }
        let marks: Vec<f32> = self.loaded.iter().flat_map(|l| l.analysis.sections.iter()).map(|s| s / seconds as f32).filter(|m| *m < 1.0).collect();
        if let Some(t) = widgets::seek(ui, width, (self.place() / seconds) as f32, &mut self.held, (&warm, text::WARM_HINT), &marks, |m| format!("{} {}", text::PART_HINT, clock(f64::from(m) * seconds))) {
            self.play(f64::from(t) * seconds);
        }
    }

    /// The plate with the keys. It is as wide as the lines of the list above it, or where there is no list, as it needs to be.
    fn plate(&self, bottom: f32, high: f32) -> Rect {
        let width = (self.left - EDGE - LIST * 2.0).max(whole_keys(CLOSE));
        Rect::from_min_max(pos2(LIST, bottom - high + 16.0), pos2(LIST + width, bottom))
    }

    /// What is below the list: the keys, and what the theme has around them. It goes over the strip that lies there already.
    fn player(&mut self, ui: &mut Ui, high: f32) {
        let area = ui.max_rect();
        let plate = self.plate(area.bottom(), high);
        // It has the width of the list, and ends where that does.
        let there = plate.expand2(vec2(LIST, 8.0));
        if high > HIGH[0] {
            // The ground of the strip goes on up to its edge, or one would see where the strip ends behind it.
            let strip = there.with_min_y(there.bottom() - HIGH[0]);
            if stone::on() {
                stone::ground(ui.painter(), there);
                stone::cut(ui.painter(), [there.left_top() + vec2(0.0, 0.5), there.right_top() + vec2(-2.0, 0.5)]);
                stone::cut(ui.painter(), [there.right_top() - vec2(2.0, 0.0), strip.right_top() - vec2(2.0, 0.0)]);
            }
            if glenz::on() {
                ui.painter().rect_filled(there, 0.0, colour::panel());
                glenz::shards(ui.painter(), there, 105.0, 4.0, 0.07, 0.0);
                let r = strip.with_max_x(ui.ctx().screen_rect().right());
                glenz::ridge(&ui.painter().with_clip_rect(there), r, timeline(self.left, r));
            }
        }
        widgets::raised(ui.painter(), plate);
        let more = high / HIGH[0];
        let gap = if plate.width() < whole_keys(BETWEEN) { CLOSE } else { BETWEEN };
        // Where the small keys are, from the middle.
        let small = [1.0, 3.0].map(|n: f32| KEYS / 2.0 + BEFORE * n * 0.5 + gap * (n * 0.5 + 0.5));
        if stone::on() {
            stone::garden(ui.painter(), there, plate.center(), small);
        }
        if sand::on() {
            let p = ui.painter().with_clip_rect(there);
            sand::pyramids(&p, there);
            let r = there.with_min_y(there.bottom() - HIGH[0]).with_max_x(ui.ctx().screen_rect().right());
            sand::dunes(&p, r, timeline(self.left.max(plate.right() + EDGE), r));
        }
        if lamp::on() {
            lamp::galaxy(&ui.painter().with_clip_rect(there), plate.center(), 1.0, more);
        }
        let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_center_size(plate.center(), vec2(KEYS, SIZES[1]))).layout(egui::Layout::left_to_right(egui::Align::Center)));
        inside.spacing_mut().item_spacing.x = BETWEEN;
        // On the outside is what was heard before, and what comes. Within are the two ways to go on.
        let [near, far] = small.map(|x| [-x, x].map(|x| plate.center() + vec2(x, 0.0)));
        self.before(ui, far[0]);
        self.waiting(ui, far[1]);
        let mut small_key = |at, sign, hint| {
            let mut place = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_center_size(at, vec2(BEFORE, BEFORE))));
            widgets::round(&mut place, sign, BEFORE, true, false).on_hover_text(hint).clicked()
        };
        let by_chance = self.ahead.by_chance();
        if small_key(near[0], Sign::Shuffle(by_chance), text::SHUFFLE[usize::from(by_chance)]) {
            self.mix(!by_chance);
        }
        if small_key(near[1], Sign::Repeat(self.repeat), text::REPEAT[usize::from(self.repeat)]) {
            self.turn_repeat();
        }
        self.keys_of_transport(&mut inside, SIZES);
    }

    /// The strip with the timeline. `high` is how high the place with the keys is, if that is drawn later, together with the list.
    fn transport(&mut self, ui: &mut Ui, high: Option<f32>) {
        let ctx = ui.ctx().clone();
        if stone::on() {
            let r = ui.max_rect().expand2(vec2(EDGE, 8.0));
            stone::ground(ui.painter(), r);
            stone::cut(ui.painter(), [r.left_top() + vec2(0.0, 0.5), r.right_top() + vec2(0.0, 0.5)]);
        }
        if lamp::on() {
            lamp::light(ui.painter(), ui.max_rect().expand2(vec2(EDGE, 8.0)));
        }
        if glenz::on() {
            let r = ui.max_rect().expand2(vec2(EDGE, 8.0));
            glenz::shards(ui.painter(), r, 105.0, 4.0, 0.07, 0.0);
            glenz::ridge(ui.painter(), r, timeline(self.left, r));
        }
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let area = ui.max_rect();
            let plate = self.plate(area.bottom(), high.unwrap_or(HIGH[0]));
            if sand::on() {
                let r = area.expand2(vec2(EDGE, 8.0));
                // Those below the list come later, for there are pyramids behind them.
                let clip = ui.clip_rect();
                sand::dunes(&ui.painter().with_clip_rect(clip.with_min_x(plate.right() + LIST)), r, timeline(self.left.max(plate.right() + EDGE), r));
            }
            if high.is_none() {
                self.player(ui, HIGH[0]);
            }
            let seconds = self.loaded.as_ref().map_or(0.0, |l| l.seconds).max(0.1);
            // The line begins where the pictures do, and leaves just enough for what follows it. Where the song is now stands in the
            // display.
            let end = ui.painter().layout_no_wrap(clock(seconds), egui::TextStyle::Monospace.resolve(ui.style()), colour::quiet()).size().x;
            ui.add_space((self.left.max(plate.right() + EDGE) - widgets::ASIDE - ui.cursor().left()).max(0.0));
            // How loud it is stands at the end, where there is room for it.
            const METER: f32 = 76.0;
            let room = ui.available_width() - end - 248.0;
            let meter = room > 460.0;
            let width = (room - if meter { METER + 10.0 } else { 0.0 }).max(80.0);
            let line = Rect::from_min_size(pos2(ui.cursor().left(), area.top()), vec2(width, area.height())).shrink2(vec2(widgets::ASIDE, 0.0));
            self.seek(ui, width);
            if theme::case() {
                self.slits(ui, line);
            }
            ui.label(RichText::new(clock(seconds)).monospace().color(colour::quiet()));
            ui.add_space(8.0);
            // One dialog at a time.
            let free = self.asked.is_none();
            let button = ui.add_enabled_ui(free, |ui| widgets::pictured(ui, widgets::folder, text::OPEN, 92.0, 34.0)).inner;
            let menu = ui.make_persistent_id("open");
            if button.clicked() {
                ui.memory_mut(|m| m.toggle_popup(menu));
            }
            let mut wish = None;
            let mut anchor = button.clone();
            anchor.rect.min.x = anchor.rect.right() - 230.0;
            egui::popup::popup_above_or_below_widget(ui, menu, &anchor, egui::AboveOrBelow::Above, egui::PopupCloseBehavior::CloseOnClick, |ui| {
                ui.set_min_width(216.0);
                ui.spacing_mut().item_spacing.y = 0.0;
                let more = self.songs.is_open().then_some((Wish::More, text::ADD_FOLDER));
                for (what, name) in [(Wish::Song, text::OPEN_SONG), (Wish::Folder, text::OPEN_FOLDER)].into_iter().chain(more) {
                    if widgets::entry(ui, name).clicked() {
                        wish = Some(what);
                    }
                }
            });
            if let Some(wish) = wish {
                self.ask(wish);
            }
            match self.export.clone() {
                None => {
                    ui.add_enabled_ui(free && self.loaded.is_some(), |ui| {
                        let button = widgets::pictured(ui, widgets::disk, text::EXPORT, 118.0, 34.0);
                        let menu = ui.make_persistent_id("export");
                        if button.clicked() {
                            ui.memory_mut(|m| m.toggle_popup(menu));
                        }
                        let mut chosen = None;
                        // The menu ends where the button does.
                        let mut anchor = button.clone();
                        anchor.rect.min.x = anchor.rect.right() - 230.0;
                        egui::popup::popup_above_or_below_widget(ui, menu, &anchor, egui::AboveOrBelow::Above, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
                            const WIDE: f32 = 216.0;
                            ui.set_min_width(WIDE);
                            ui.spacing_mut().item_spacing.y = 0.0;
                            if let Some(v) = self.loaded.as_ref().and_then(|l| self.solo.named(&self.scopes.shown(l.analysis.used))) {
                                ui.label(RichText::new(format!("{} {v}", text::ONLY_HEARD)).size(12.0).color(colour::accent()));
                                ui.add_space(4.0);
                            }
                            // It stays open for this one, since a file is chosen next.
                            const FINISHES: [Quality; 3] = [Quality::Live, Quality::Best, Quality::Utmost];
                            widgets::heading(ui, text::QUALITY, true);
                            let at = FINISHES.iter().position(|q| *q == self.finish).unwrap_or(1);
                            if let Some(i) = widgets::pieces(ui, &text::QUALITIES.map(|q| q.0), at, WIDE, 30.0, |i| text::QUALITIES[i].1) {
                                self.finish = FINISHES[i];
                            }
                            widgets::heading(ui, text::BITS, false);
                            let at = text::DEPTHS.iter().position(|d| d.0 == self.bits).unwrap_or(0);
                            if let Some(i) = widgets::pieces(ui, &text::DEPTHS.map(|d| d.1), at, WIDE, 30.0, |i| text::DEPTHS[i].2) {
                                self.bits = text::DEPTHS[i].0;
                            }
                            // The Amiga's own sound is not placed around the head.
                            let ways: &[_] = if self.mode == Mode::Original { &[(false, text::FILE)] } else { &[(false, text::SPEAKERS), (true, text::HEADPHONES_ON)] };
                            for &(headphones, title) in ways {
                                widgets::heading(ui, title, false);
                                // A recording that stays as it is keeps its rate too.
                                let own = self.loaded.as_ref().and_then(|l| if self.mode == Mode::Original { l.song.rate() } else { None });
                                let own = own.map(|r| [("flac", r, text::AS_RECORDED[0]), ("wav", r, text::AS_RECORDED[1])]);
                                // It may have had more than 16 bits, and is to lose nothing.
                                let own = own.into_iter().flatten().map(|(kind, rate, name)| (kind, rate, name, 24));
                                for (kind, rate, name, bits) in own.chain(text::EXPORTS.map(|(kind, rate, name)| (kind, rate, name, self.bits))) {
                                    if widgets::entry(ui, name).clicked() {
                                        chosen = Some((kind, rate, bits, headphones));
                                    }
                                }
                            }
                        });
                        if let Some((kind, rate, bits, headphones)) = chosen {
                            ui.memory_mut(egui::Memory::close_popup);
                            self.start_export(kind, rate, bits, headphones);
                        } else if !ui.memory(|m| m.is_popup_open(menu)) {
                            button.on_hover_text(text::EXPORT_HINT);
                        }
                    });
                }
                Some(e) => {
                    let done = e.done.load(Ordering::Relaxed).min(1000) as f32 / 10.0;
                    if widgets::lamp(ui, &format!("{done:.0} %  {}", text::STOP), true, 118.0, 34.0).clicked() {
                        e.stop.store(true, Ordering::Relaxed);
                    }
                    let result = e.result.lock().unwrap_or_else(|e| e.into_inner()).take();
                    if let Some(r) = result {
                        self.export = None;
                        self.say(&ctx, r.map_or_else(|e| e, |p| format!("{}: {}", text::SAVED, p.display())));
                    }
                }
            }
            if meter {
                let (r, about) = ui.allocate_exact_size(vec2(METER, 20.0), Sense::hover());
                self.scopes.output(ui.painter(), r);
                about.on_hover_text(text::OUTPUT_WHAT);
            }
        });
    }

    fn song_list(&mut self, ui: &mut Ui) {
        const ROW: f32 = 28.0;
        let whole = ui.max_rect().expand2(vec2(LIST, 0.0));
        if stone::on() {
            let r = whole.with_max_y(ui.clip_rect().bottom().max(whole.bottom() + 10.0));
            stone::ground(ui.painter(), r);
            stone::cut(ui.painter(), [pos2(r.right() - 2.0, r.top() + HEADER), pos2(r.right() - 2.0, r.bottom())]);
        }
        if lamp::on() {
            lamp::light(ui.painter(), whole.with_max_y(ui.clip_rect().bottom().max(whole.bottom() + 10.0)));
        }
        let crown = whole.with_max_y(whole.top() + CROWN);
        // One band goes across the whole window, and what stands in it follows the same lines on both sides: the logo
        // begins where the display does, and the folder ends where that ends.
        // Its lower edge is not to go through the signs, which stand lower in a narrow list.
        let band = whole.with_max_y(whole.top() + HEADER + if theme::banded() && ui.available_width() < TIGHT { 9.0 } else { 0.0 });
        shade(ui.painter(), band);
        if glenz::on() {
            glenz::below(ui.painter(), band);
        }
        self.logo(ui, crown, true);
        ui.add_space(CROWN);
        // The search begins at the height of the panels beside the list.
        let high = HEADER + EDGE - ui.spacing().item_spacing.y - ui.cursor().top();
        let (head, about) = ui.allocate_exact_size(vec2(ui.available_width(), high), Sense::hover());
        about.on_hover_text(self.songs.roots.iter().map(|r| r.root.path.display().to_string()).collect::<Vec<_>>().join("\n"));
        // They stand beside the name of the folder. In a narrow list they are below it.
        let tight = head.width() < TIGHT;
        let sign = |ui: &mut Ui, n: usize, able: bool, hint: &str, draw: &dyn Fn(&egui::Painter, egui::Pos2, Color32)| {
            let zone = Rect::from_center_size(pos2(head.right() - 14.0 - SIGN * n as f32, head.top() + HEAD_LINE + if tight { 21.0 } else { 0.0 }), vec2(22.0, 22.0));
            widgets::icon(ui, zone, ui.id().with(("sign", n)), able, draw).on_hover_text(hint).clicked()
        };
        let (hint, busy) = self.at_work(ui);
        let turned = if busy { ui.input(|i| i.time * 4.0 % std::f64::consts::TAU) as f32 } else { 0.0 };
        if sign(ui, 0, true, &hint, &|p, c, ink| widgets::again(p, c, 5.0, turned, if busy { colour::accent() } else { ink })) {
            let ctx = ui.ctx().clone();
            self.refresh(&ctx);
        }
        if sign(ui, 1, true, text::ADD, &|p, c, ink| widgets::cross(p, c, 5.0, false, ink)) && self.asked.is_none() {
            self.ask(Wish::More);
        }
        if !self.songs.files.is_empty() && sign(ui, 2, true, text::KEEP, &|p, c, ink| widgets::keep(p, c, 5.0, ink)) && self.asked.is_none() {
            self.ask_list();
        }
        if self.loaded.is_some() {
            let here = self.playing_now().is_some();
            if sign(ui, 3, here, if here { text::SHOW_NOW } else { text::NOT_IN_LIST }, &|p, c, ink| widgets::target(p, c, 6.0, ink)) && here {
                self.songs.show_now();
                self.reveal = true;
            }
        }
        let (mut wanted, mut up) = (None, false);
        if let Some(over) = self.songs.above() {
            let name = over.file_name().map_or_else(|| over.display().to_string(), |n| n.to_string_lossy().into_owned());
            up = sign(ui, 4, true, &format!("{} {name}", text::UP), &|p, c, ink| widgets::up(p, c, 5.0, ink));
        }
        // What is typed into a field is not for the list, but down leads from the search to what it found.
        let (typing, mut found) = (ui.ctx().wants_keyboard_input(), false);
        if self.songs.files.len() > 20 {
            // It looks as the panels beside it, for their edges are in one line. A dark field there disagreed with the dark
            // background, which begins a little higher.
            let line = ui.scope(|ui| {
                let v = ui.visuals_mut();
                (v.extreme_bg_color, v.widgets.inactive.bg_stroke) = (colour::card(), Stroke::new(1.0_f32, colour::line()));
                for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active] {
                    w.rounding = 7.0.into();
                }
                ui.add(egui::TextEdit::singleline(&mut self.songs.find).hint_text(RichText::new(text::FIND).color(colour::quiet())).desired_width(f32::INFINITY).margin(egui::Margin { left: 8.0, right: 8.0, top: 7.3, bottom: 2.7 }))
            }).inner;
            if line.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                wanted = self.songs.rows(&[], &self.loved).into_iter().find_map(|l| if let Row::Song(i) = l.row { Some(Act::Play(i)) } else { None });
            }
            if ui.memory(|m| m.has_focus(line.id)) && ui.input(|i| i.key_pressed(Key::ArrowDown)) {
                line.surrender_focus();
                found = true;
            }
            ui.add_space(6.0);
        }
        if self.songs.formats.len() > 1 || self.songs.files.len() > 20 || self.songs.filtered() || self.songs.arranged != Arranged::default() || self.songs.files.iter().any(|f| self.loved.most(f.print) > 0) {
            self.filters(ui);
        }

        self.songs.sought();
        let tunes = self.loaded.as_ref().map_or(&[][..], |l| &l.tunes);
        let rows = self.songs.rows(&tunes.iter().map(|t| t.0).collect::<Vec<_>>(), &self.loved);
        self.list_head(ui, head, &rows);
        if !typing && ui.input(|i| i.modifiers.alt && i.key_pressed(Key::ArrowUp)) {
            up = true;
        }
        self.reads(ui);
        if rows.is_empty() && self.reading.is_none() {
            ui.painter().text(pos2(TEXT, ui.cursor().top() + 8.0), Align2::LEFT_TOP, text::NOTHING, FontId::proportional(13.0), colour::quiet());
        }
        // Only so many folders stay at the top that there is room for songs.
        let most = |height: f32| ((height * 0.4 / ROW) as usize).min(6);
        let height = ui.available_height();
        let mut moved = None;
        if found && !rows.is_empty() {
            (self.songs.at, self.keys, moved) = (Some(rows[0].row), true, Some(0));
        } else if !typing {
            let (by, enter, open) = ui.input(|i| {
                if i.modifiers.alt {
                    return (0, false, 0);
                }
                let n = |k| i.num_presses(k) as isize;
                let page = ((height / ROW) as isize - 1).max(1);
                let ends = (n(Key::End) - n(Key::Home)) * rows.len() as isize;
                (n(Key::ArrowDown) - n(Key::ArrowUp) + (n(Key::PageDown) - n(Key::PageUp)) * page + ends, n(Key::Enter) > 0, n(Key::ArrowRight) - n(Key::ArrowLeft))
            });
            if by != 0 {
                (moved, self.keys) = (self.songs.go(by, &rows), true);
            } else if let Some(line) = self.songs.at.filter(|_| self.keys).and_then(|r| self.songs.line(r, &rows)) {
                // The folder it was in may have been closed.
                self.songs.at = Some(rows[line].row);
                match rows[line].row {
                    Row::Folder(n, _) if open != 0 => self.songs.turn(n, open > 0),
                    row if enter => wanted = self.act(row, tunes),
                    _ => {}
                }
            }
        }
        let mut area = egui::ScrollArea::vertical().auto_shrink(false);
        if let Some(n) = moved {
            // No further than it takes to see it, and not under the folders that stay at the top.
            let at = n as f32 * ROW;
            let to = self.list.min(at - self.songs.depth(&rows[n]).min(most(height)) as f32 * ROW).max(at + ROW - height).max(0.0);
            area = area.vertical_scroll_offset(to);
        } else if let Some(to) = self.jump.take() {
            area = area.vertical_scroll_offset(to);
        } else if std::mem::take(&mut self.reveal) {
            let plays = rows.iter().position(|l| matches!(l.row, Row::Song(i) if self.songs.now == Some(i)));
            let line = plays.or_else(|| self.songs.line(self.songs.at.filter(|_| self.keys)?, &rows));
            if let Some((i, l)) = line.map(|i| (i, &rows[i])) {
                // Not under the folders that stay at the top.
                let (at, above) = (i as f32 * ROW, self.songs.depth(l) as f32 * ROW);
                let top = self.list;
                if at < top + above || at + ROW > top + height {
                    let to = (at - height * 0.4).max(0.0);
                    area = area.vertical_scroll_offset(to);
                    // The keys go on from what one sees, and not from where they were before.
                    if self.songs.at.and_then(|a| self.songs.line(a, &rows)).is_some_and(|n| !(to..to + height).contains(&(n as f32 * ROW))) {
                        self.songs.at = None;
                    }
                }
            }
        }
        ui.spacing_mut().item_spacing.y = 2.0;
        // Otherwise the lines would be seen a little above and below their place.
        ui.visuals_mut().clip_rect_margin = 0.0;
        let by_key = wanted.is_some();
        let (view, mut stays) = (ui.available_rect_before_wrap(), None);
        if theme::case() {
            theme::sunk(ui.painter(), view.expand2(vec2(3.0, 3.0)), colour::list());
        }
        if lamp::on() {
            lamp::shelf(ui.painter(), view.expand2(vec2(3.0, 3.0)), view.top() + rows.len() as f32 * ROW - self.list);
        }
        // Only what is in sight is drawn: there can be thousands.
        let seen = area.show_rows(ui, ROW - 2.0, rows.len(), |ui, range| {
            // A list at its very beginning is not to seem a trifle further down.
            let top = ((view.top() - ui.max_rect().top() + range.start as f32 * ROW) * 64.0).round() / 64.0;
            for line in &rows[range] {
                let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW - 2.0), Sense::click());
                wanted = self.list_line(ui, r, response, line, tunes).or(wanted);
            }
            // The folders that the first of them is in stay above it. They are drawn in here, for the scroll bar comes after
            // this and is to lie on them.
            let held = self.songs.held(&rows, top / ROW, most(view.height()));
            // All of it at once: between two of them the lines below would shine through.
            let low = held.iter().map(|h| h.down + 1.0).fold(0.0, f32::max);
            theme::cover(ui.painter(), view.with_max_y(view.top() + low * ROW), colour::list());
            for h in held.iter().rev() {
                let r = Rect::from_min_size(pos2(view.left(), view.top() + h.down * ROW), vec2(view.width(), ROW));
                theme::cover(ui.painter(), r, colour::list());
                if h.line == held[held.len() - 1].line {
                    ui.painter().hline(r.x_range(), r.bottom(), Stroke::new(1.0_f32, colour::line()));
                    // What goes under it fades, and is not cut off.
                    widgets::gradient(ui.painter(), Rect::from_min_size(r.left_bottom() + vec2(0.0, 0.5), vec2(r.width(), 9.0)), colour::list(), Color32::TRANSPARENT);
                }
                let response = ui.interact(r.intersect(view), ui.id().with(("held", h.line)), Sense::click());
                if let Some(act) = self.list_line(ui, r.with_max_y(r.bottom() - 2.0), response, &rows[h.line], tunes) {
                    wanted = Some(act);
                    // It stays where it is when what is in it goes away.
                    stays = Some((h.line as f32 - h.down) * ROW);
                }
            }
        });
        self.list = seen.state.offset.y;
        if lamp::on() {
            let plays = rows.iter().position(|l| matches!(l.row, Row::Song(i) if self.songs.now == Some(i))).map(|n| view.top() + n as f32 * ROW - self.list);
            let more = rows.len() as f32 * ROW - 2.0 - self.list - view.height();
            lamp::dusk(&ui.painter().with_clip_rect(view), view, plays.map(|y| [y, y + ROW - 2.0]), more / 26.0, view.top() + rows.len() as f32 * ROW - self.list);
        }
        self.jump = stays.or(self.jump);
        let ctx = ui.ctx().clone();
        if wanted.is_some() && !by_key {
            // The mouse shows by itself where it is. The keys go on from there.
            (self.songs.at, self.keys) = match wanted {
                Some(Act::Turn(n)) => (Some(Row::Folder(n, 0)), false),
                Some(Act::Select(row)) => (Some(row), true),
                // A star changes nothing about what is selected.
                Some(Act::Star(..) | Act::Copy(_) | Act::Queue(..)) => (self.songs.at, self.keys),
                _ => (None, false),
            };
        }
        let line = self.songs.at.and_then(|a| self.songs.line(a, &rows)).map(|n| n as f32 * ROW);
        self.in_sight = line.is_some_and(|y| y + ROW * 0.5 > self.list && y + ROW * 0.5 < self.list + height);
        match wanted {
            Some(Act::Turn(n)) => self.songs.turn(n, !self.songs.unfolded(n)),
            Some(Act::Tune(n)) => self.choose(n, &ctx),
            Some(Act::Close(n)) => self.close(n, &ctx),
            Some(Act::Leave(n)) => self.leave_out(n, &ctx),
            Some(Act::Play(i)) if !by_key && self.is_on(i) => {
                let twice = ctx.input(|i| i.pointer.button_double_clicked(egui::PointerButton::Primary));
                let runs = self.playing && !self.live.as_ref().is_ok_and(|l| l.state().finished);
                match again(twice, self.loading.is_some(), runs, self.place()) {
                    Again::Nothing => {}
                    Again::Go => self.toggle(),
                    Again::Beginning => self.play(0.0),
                }
            }
            Some(Act::Play(i)) => self.open_from(vec![i], &ctx),
            Some(Act::Star(i, tune)) => self.mark(i, tune, Change::Turn, &ctx),
            Some(Act::Select(_)) | None => {}
            Some(Act::Queue(i, tune, first)) => {
                let song = self.songs.entry(i);
                self.enqueue(Entry { tune: tune.or(song.tune), ..song }, first, &ctx);
            }
            Some(Act::Copy(i)) => self.copy(self.songs.files[i].path.clone(), self.songs.files[i].tune.unwrap_or_default(), &ctx),
        }
        if up {
            self.go_up(&ctx);
        }
    }

    /// Which songs are shown. All that one can choose is in a panel that opens; otherwise only what is chosen is seen.
    fn filters(&mut self, ui: &mut Ui) {
        let tells = self.tells();
        let songs = &mut self.songs;
        let (mut clear, mut back, mut arranged) = (false, None, songs.arranged);
        let out: Vec<PathBuf> = songs.roots.iter().flat_map(|r| r.root.out.iter().cloned()).collect();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
            songs.filter.open ^= widgets::fold(ui, text::FILTER, songs.filter.open, songs.filtered()).on_hover_text(text::FILTER_HINT).clicked();
            // This one is always at hand, for so many stars as were asked for the last time.
            let menu = ui.make_persistent_id("how many stars");
            let mut button = widgets::stars(ui, if songs.stars > 1 { text::STARS[usize::from(songs.stars) - 1].0 } else { "" }, songs.stars > 0);
            if !ui.memory(|m| m.is_popup_open(menu)) {
                button = button.on_hover_text(if songs.stars > 0 { text::ALL_STARS } else { text::ONLY_STARS });
            }
            if pressed(ui, &button, Some(menu)) {
                songs.stars = if songs.stars > 0 { 0 } else { self.many };
            }
            button.rect.max.x = button.rect.left() + 160.0;
            egui::popup::popup_below_widget(ui, menu, &button, egui::PopupCloseBehavior::CloseOnClick, |ui| {
                ui.set_min_width(146.0);
                ui.spacing_mut().item_spacing.y = 0.0;
                for n in 1..=5 {
                    if widgets::so_many_stars(ui, n, text::OR_MORE[usize::from(n) - 1], songs.stars == n).clicked() {
                        songs.stars = n;
                    }
                }
            });
            if songs.stars > 0 {
                self.many = songs.stars;
            }
            // Beside it the songs that are still to be found out about.
            let new = songs.filter.played == Played::Never;
            if (tells || new) && widgets::dot(ui, new).on_hover_text(if new { text::ALL_HEARD } else { text::ONLY_NEW }).clicked() {
                songs.filter.played = if new { Played::Any } else { Played::Never };
            }
            arrangement(ui, &mut arranged, songs.roots.iter().any(|r| r.root.list()));
            if !songs.filter.open {
                songs.only.retain(|format| !widgets::chip(ui, format, true).on_hover_text(text::NOT_THIS).clicked());
                for ((name, _), on) in text::KINDS.into_iter().zip(&mut songs.filter.kinds).filter(|k| *k.1) {
                    *on = !widgets::chip(ui, name, true).on_hover_text(text::NOT_THIS).clicked();
                }
                let played = PLAYED.iter().position(|p| *p == songs.filter.played).filter(|n| PLAYED[*n] != Played::Never);
                if played.is_some_and(|n| widgets::chip(ui, text::PLAYED[n].1, true).on_hover_text(text::NOT_THIS).clicked()) {
                    songs.filter.played = Played::Any;
                }
                for ((_, name, _), on) in text::CHIPS.into_iter().zip(&mut songs.filter.chips).chain(text::SIZES.into_iter().zip(&mut songs.filter.sizes)).chain(text::VOICE_COUNTS.into_iter().zip(&mut songs.filter.voices)).filter(|k| *k.1) {
                    *on = !widgets::chip(ui, name, true).on_hover_text(text::NOT_THIS).clicked();
                }
                songs.filter.rebuilt = songs.filter.rebuilt && !widgets::chip(ui, text::REBUILDABLE.0, true).on_hover_text(text::NOT_THIS).clicked();
                if songs.filter.span() != [None; 2] && widgets::chip(ui, &text::span(songs.filter.span()), true).on_hover_text(text::NOT_THIS).clicked() {
                    songs.filter.tops = songs::Filter::default().tops;
                }
            }
            if songs.filtered() {
                clear = widgets::chip(ui, text::CLEAR, false).on_hover_text(text::CLEAR_HINT).clicked();
            }
            if !out.is_empty() {
                let menu = ui.make_persistent_id("left out");
                let mut button = widgets::chip(ui, &text::left_out(out.len()), false);
                if !ui.memory(|m| m.is_popup_open(menu)) {
                    button = button.on_hover_text(text::LEFT_OUT);
                }
                if button.clicked() {
                    ui.memory_mut(|m| m.toggle_popup(menu));
                }
                // It is wider than the button, and stays within the list.
                button.rect.min.x = button.rect.left().min(ui.max_rect().right() - 250.0);
                button.rect.max.x = button.rect.left() + 250.0;
                egui::popup::popup_below_widget(ui, menu, &button, egui::PopupCloseBehavior::CloseOnClick, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.label(RichText::new(text::BRING_BACK).size(12.0).color(colour::quiet()));
                    egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                        for path in &out {
                            let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy();
                            if widgets::entry(ui, &name).on_hover_text(path.to_string_lossy()).clicked() {
                                back = Some(path.clone());
                            }
                        }
                    });
                });
            }
        });
        ui.add_space(6.0);
        if clear {
            songs.show_all();
        }
        if arranged != songs.arranged {
            self.arrange(arranged);
        }
        if let Some(path) = back {
            let ctx = ui.ctx().clone();
            self.bring_back(path, &ctx);
        }
        if self.songs.filter.open {
            egui::Frame::none().fill(colour::sieve()).rounding(theme::round(6.0)).inner_margin(8.0).show(ui, |ui| self.filter(ui));
            ui.add_space(6.0);
        }
    }

    /// What the arrow for looking again says, and whether it turns, for something is being looked through. A line of its own
    /// for that would push the songs down each time and let them up again.
    fn at_work(&self, ui: &Ui) -> (String, bool) {
        const SOON: std::time::Duration = std::time::Duration::from_millis(500);
        // What nobody asked for is no news, and what takes no time is none either.
        let reading = self.reading.as_ref().filter(|_| !self.unasked && !self.songs.files.is_empty());
        let hint = match (reading, &self.scan) {
            (Some(r), _) if r.since.elapsed() < SOON => {
                ui.ctx().request_repaint_after(SOON);
                return (text::REFRESH.to_owned(), false);
            }
            (Some(r), _) => {
                let (words, count, _) = r.how_far();
                format!("{words} {count}").trim_end().to_owned()
            }
            (None, Some(s)) => format!("{} {}", text::part_of(s.done, s.of), text::GONE_THROUGH),
            (None, None) => return (text::REFRESH.to_owned(), false),
        };
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
        (hint, true)
    }

    /// How far the first reading of the folders is, while there is nothing else to show.
    fn reads(&self, ui: &mut Ui) {
        let Some(reading) = self.reading.as_ref().filter(|_| self.songs.files.is_empty()) else { return };
        let (words, count, part) = reading.how_far();
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
        let p = ui.painter();
        let (left, right) = (r.left() + TEXT - LIST, r.right() - 8.0);
        let room = right - left - widgets::counted_width(p, &count, 12.0) - 10.0;
        if p.layout_no_wrap(words.to_owned(), FontId::proportional(12.0), colour::text()).size().x <= room {
            widgets::level(p, pos2(left, r.top() + 10.0), Align::Min, words, 12.0, colour::text());
        }
        widgets::count(p, pos2(right, r.top() + 10.0), &count, 12.0, colour::quiet());
        let bar = Rect::from_min_max(pos2(left, r.top() + 21.0), pos2(right, r.top() + 24.0));
        p.rect_filled(bar, 1.5, colour::well());
        // Before it is known how much there is, a short piece goes to and fro.
        let (from, to) = part.map_or_else(|| {
            let at = 0.5 - 0.5 * (reading.since.elapsed().as_secs_f32() * 2.0).cos();
            (at * 0.75, at * 0.75 + 0.25)
        }, |part| (0.0, part));
        p.rect_filled(Rect::from_x_y_ranges(bar.left() + bar.width() * from..=bar.left() + bar.width() * to, bar.y_range()), 1.5, colour::accent());
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    }

    /// How many songs have been gone through, while that goes on.
    fn scanned(&self, ui: &Ui, at: egui::Pos2) {
        if let Some(s) = &self.scan {
            let words = |done| format!("{} {}", text::part_of(done, s.of), text::GONE_THROUGH);
            let end = at + vec2(widgets::counted_width(ui.painter(), &words(s.of), 11.0), 0.0);
            widgets::count(ui.painter(), end, &words(s.done), 11.0, colour::quiet());
        }
    }

    /// All that one can choose.
    fn filter(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        let songs = &mut self.songs;
        ui.horizontal(|ui| {
            for ((name, hint), n) in text::STARS.into_iter().zip(1..) {
                if widgets::stars(ui, name, songs.stars == n).on_hover_text(hint).clicked() {
                    songs.stars = if songs.stars == n { 0 } else { n };
                }
            }
        });
        ui.add_space(4.0);
        if songs.formats.len() > 1 {
            ui.horizontal_wrapped(|ui| {
                for (format, count) in &songs.formats {
                    let at = songs.only.iter().position(|k| k == format);
                    if widgets::chip(ui, format, at.is_some()).on_hover_text(format!("{} {}", text::number(*count), text::SONGS)).clicked() {
                        match at {
                            Some(i) => drop(songs.only.remove(i)),
                            None => songs.only.push(format),
                        }
                    }
                }
            });
            ui.add_space(4.0);
        }
        let f = &mut songs.filter;
        // All that stand under each other begin at the same place.
        let head = |ui: &mut Ui, text: &str| {
            let (r, _) = ui.allocate_exact_size(vec2(44.0, 22.0), Sense::hover());
            ui.painter().text(r.left_center() + vec2(1.0, 1.0), Align2::LEFT_CENTER, text, FontId::proportional(12.0), colour::quiet());
        };
        ui.horizontal_wrapped(|ui| {
            head(ui, text::WHEN);
            for ((name, _, hint), what) in text::PLAYED.into_iter().zip(PLAYED) {
                if widgets::chip(ui, name, f.played == what).on_hover_text(hint).clicked() {
                    f.played = if f.played == what { Played::Any } else { what };
                }
            }
        });
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            head(ui, text::SIZE);
            for ((name, _, hint), on) in text::SIZES.into_iter().zip(&mut f.sizes) {
                *on ^= widgets::chip(ui, name, *on).on_hover_text(hint).clicked();
            }
        });
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            head(ui, text::VOICES);
            for ((name, _, hint), on) in text::VOICE_COUNTS.into_iter().zip(&mut f.voices) {
                *on ^= widgets::chip(ui, name, *on).on_hover_text(hint).clicked();
            }
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            head(ui, text::CHIP);
            for ((name, _, hint), on) in text::CHIPS.into_iter().zip(&mut f.chips) {
                *on ^= widgets::chip(ui, name, *on).on_hover_text(hint).clicked();
            }
        });
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            for ((name, hint), on) in text::KINDS.into_iter().zip(&mut f.kinds) {
                *on ^= widgets::chip(ui, name, *on).on_hover_text(hint).clicked();
            }
            f.rebuilt ^= widgets::chip(ui, text::REBUILDABLE.0, f.rebuilt).on_hover_text(text::REBUILDABLE.1).clicked();
        });
        ui.add_space(6.0);
        let (words, about) = ui.allocate_exact_size(vec2(ui.available_width(), 15.0), Sense::hover());
        about.on_hover_text(text::TOPS_HINT);
        let ink = if f.span() == [None; 2] { colour::quiet() } else { colour::accent() };
        ui.painter().text(words.left_center() + vec2(1.0, 0.0), Align2::LEFT_CENTER, text::span(f.span()), FontId::proportional(12.0), ink);
        widgets::span(ui, ui.available_width(), TOPS.len(), &mut f.tops).on_hover_text(text::TOPS_HINT);
        if self.scan.is_some() {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 13.0), Sense::hover());
            self.scanned(ui, r.left_center() + vec2(1.0, 0.0));
        }
    }

    /// Goes through the songs while somebody wants to know what they are made of.
    fn look_into(&mut self, ctx: &egui::Context) {
        if !self.songs.filter.asks() || !self.songs.all {
            self.scan = None;
            return;
        }
        let rebuilt = self.songs.filter.rebuilt;
        if self.scan.as_ref().is_some_and(|s| rebuilt && !s.rebuilt) {
            // It does not look for that yet. What it found until now is known all the same.
            let news = self.scan.take().map(|mut s| s.news());
            news.into_iter().flatten().for_each(|(i, what)| self.songs.files[i].sounds = Some(what));
        }
        if let Some(s) = &mut self.scan {
            for (i, what) in s.news() {
                self.songs.files[i].sounds = Some(what);
            }
            let more = s.done < s.of;
            if let Some(path) = self.then_first.take() {
                let first = self.first_in(&path);
                if first.is_empty() && more {
                    self.then_first = Some(path);
                } else if first.is_empty() {
                    self.say(ctx, format!("{} {}", text::ALL_HIDDEN, path.display()));
                }
                self.open_from(first, ctx);
            }
            if more {
                return;
            }
        }
        let left: Vec<_> = self.songs.files.iter().enumerate().filter(|(_, f)| f.sounds.as_ref().is_none_or(|t| !scan::enough(t, rebuilt))).map(|(i, f)| (i, f.path.clone())).collect();
        let ctx = ctx.clone();
        self.scan = (!left.is_empty()).then(|| scan::Scan::start(left, rebuilt, self.keepers.is_some(), move || ctx.request_repaint()));
    }

    /// Which folder it is or how many there are, and how many songs are shown.
    fn list_head(&self, ui: &Ui, r: Rect, rows: &[Line]) {
        let p = ui.painter().with_clip_rect(r);
        let right = r.right() - 8.0;
        let all = self.songs.files.len();
        let shown: usize = rows.iter().filter(|l| l.inside.is_none()).map(|l| match l.row { Row::Folder(_, n) => n, Row::Song(_) => 1, Row::Tune(_) => 0 }).sum();
        let count = if all == 0 { String::new() } else if shown < all { text::part_of(shown, all) } else { text::number(all) };
        // Nobody is to miss a song without seeing why.
        let count = p.layout_no_wrap(count, FontId::proportional(13.0), if shown < all { colour::accent() } else { colour::quiet() });
        // Those that are being read for the first time have a name already.
        let roots = if self.songs.roots.is_empty() { self.roots() } else { self.songs.open() };
        let lists = roots.iter().filter(|r| r.list()).count();
        let name = if let [one] = &roots[..] { one.name() } else { text::open(roots.len() - lists, lists) };
        let tight = r.width() < TIGHT;
        let signs = right - SIGN * if self.songs.above().is_some() { 5.0 } else { 4.0 } - 6.0;
        let name = widgets::fitted(&p, &name, &[15.0], colour::text(), if tight { right } else { signs } - count.size().x - 8.0 - TEXT);
        let (line, wide) = (foot(&name), name.size().x);
        let top = widgets::place(&p, pos2(TEXT, r.top() + HEAD_LINE), Align::Min, name, 15.0, colour::text()).top();
        p.galley(pos2(if tight { right - count.size().x } else { TEXT + wide + 8.0 }, top + line - foot(&count)), count, colour::text());
    }

    /// Draws one line of the list, and tells what a click on it is for.
    fn list_line(&self, ui: &Ui, r: Rect, response: egui::Response, line: &Line, tunes: &[(usize, String)]) -> Option<Act> {
        const STEP: f32 = 13.0;
        let inside = r.shrink2(vec2(6.0, 0.0)).intersect(ui.clip_rect());
        let p = ui.painter().with_clip_rect(inside);
        // However deep it is, there must be room for the name.
        let depth = self.songs.depth(line).min(8);
        let left = TEXT + depth as f32 * STEP;
        // Room for the arrows, and for the dots of songs that were not heard.
        let beside = if self.songs.folders.is_empty() && !self.tells() { 0.0 } else { 12.0 };
        let (name, indent, size, now) = match line.row {
            Row::Folder(n, _) => (self.songs.folders[n].name.clone(), 12.0, 13.0, false),
            Row::Song(i) => (self.songs.line_of(i), beside, 14.0, self.songs.now == Some(i)),
            Row::Tune(i) => {
                let (n, name) = &tunes[i];
                (if name.is_empty() { format!("{} {}", text::TUNE, n + 1) } else { name.clone() }, beside + 14.0, 13.0, *n == self.options.subsong)
            }
        };
        let song = matches!(line.row, Row::Song(_));
        // One that was opened by itself and can be closed again.
        let top = if let Row::Folder(n, _) = line.row { Some(&self.songs.folders[n]).filter(|f| f.top).map(|f| f.root) } else { None };
        let here = self.keys && self.songs.at == Some(line.row);
        let guest = matches!(line.row, Row::Song(i) if self.songs.is_guest(i, &self.loved));
        let folder = matches!(line.row, Row::Folder(..));
        if song && now || here || folder || response.hovered() {
            // Folders are a little lighter than what is in them.
            let light = if folder { 0.245 } else { 0.225 } + if response.hovered() || here { 0.035 } else { 0.0 };
            if song && now && !guest && theme::case() {
                // A key among the lines.
                theme::plain_key(ui.painter(), r, 0.31);
            } else if song && now && !guest && glenz::on() {
                glenz::line(ui.painter(), r);
            } else if song && now && !guest && sand::on() {
                sand::line(ui.painter(), r);
            } else if song && now && !guest && stone::on() {
                stone::row(ui.painter(), r);
            } else if song && now && !guest && lamp::on() {
                lamp::row(ui.painter(), r);
            } else if folder && lamp::on() && !response.hovered() && !here {
                lamp::under(ui.painter(), r);
            } else {
                ui.painter().filled(r, 4.0, if song && now && !guest { colour::lit(0.31, 0.04) } else { colour::shade(light + if theme::case() { 0.04 } else { 0.0 }, 0.024) });
            }
        }
        if song && now && theme::case() {
            ui.painter().rect_filled(Rect::from_min_size(r.min + vec2(3.5, 5.0), vec2(2.5, r.height() - 12.0)), 1.5, theme::red());
        } else if song && now {
            // What plays has an edge, to be found at a glance.
            ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(3.5, r.height())), egui::Rounding { nw: 2.0, sw: 2.0, ne: 0.0, se: 0.0 }, colour::accent());
        }
        if guest {
            // It does not belong with the others that are shown.
            let c = r.shrink(0.5);
            let round = [c.left_top(), c.right_top(), c.right_bottom(), c.left_bottom(), c.left_top()];
            ui.painter().extend(egui::Shape::dashed_line(&round, Stroke::new(1.0_f32, colour::accent().gamma_multiply(0.6)), 4.0, 3.0));
        }
        if here {
            ui.painter().edged(r.shrink(0.5), 4.0, Stroke::new(1.0_f32, colour::accent()));
        }
        for d in 0..depth {
            ui.painter().vline(TEXT + 3.0 + d as f32 * STEP, r.top() - 1.0..=r.bottom() + 1.0, Stroke::new(1.0_f32, colour::line()));
        }
        let ink = if guest { colour::accent().gamma_multiply(0.7) } else if now { colour::accent() } else if song || top.is_some() { colour::text() } else { colour::quiet() };
        let (mut end, mut star) = (inside.right(), None);
        // There is room for the cross of a folder always, so that the numbers stay where they are when it comes.
        let margin = if folder { 24.0 } else { 8.0 };
        let aside = |t: String, ink| p.text(pos2(r.right() - margin, r.center().y + 1.0), Align2::RIGHT_CENTER, t, FontId::proportional(11.0), ink).left() - 6.0;
        match line.row {
            Row::Folder(n, count) => {
                let c = pos2(left + 3.0, r.center().y);
                let open = self.songs.unfolded(n);
                widgets::arrow(&p, c, open);
                end = aside(text::number(count), colour::quiet());
            }
            Row::Song(i) => {
                // All as wide, so that they stand in a column.
                let badge = Rect::from_center_size(pos2(r.right() - 25.0, r.center().y), vec2(36.0, 16.0));
                if !sand::on() && !stone::on() && !lamp::on() {
                    p.filled(badge, 3.0, colour::shade(0.265, 0.024));
                }
                if now {
                    p.edged(badge.shrink(0.5), 3.0, Stroke::new(1.0_f32, ink.gamma_multiply(0.5)));
                }
                widgets::level(&p, badge.center(), Align::Center, self.songs.title(i).1, 10.0, if now { ink } else { colour::quiet() });
                end = badge.left() - 6.0;
            }
            Row::Tune(_) => {}
        }
        // Quietly, for there are many of them.
        let new = matches!(line.row, Row::Song(i) if self.unheard(i));
        let dot = pos2(left + 3.0, r.center().y);
        if new {
            p.circle_filled(dot, 1.8, if now { ink } else { colour::quiet() });
        }
        let whose = match line.row {
            Row::Folder(..) => None,
            Row::Song(i) => Some((i, None)),
            Row::Tune(t) => self.songs.now.map(|i| (i, Some(tunes[t].0))),
        };
        if let Some((i, tune)) = whose {
            let stars = self.stars(i, tune);
            let loved = stars > 0;
            // Not all of it, but something in it.
            let part = tune.is_none() && !loved && self.loved.most(self.songs.files[i].print) > 0;
            if loved || part || response.hovered() {
                // All of them in one column, whatever the format.
                let zone = Rect::from_center_size(pos2(r.right() - 62.0, r.center().y), vec2(20.0, r.height()));
                let at = response.hover_pos().is_some_and(|p| zone.contains(p));
                widgets::star(&p, zone.center(), if tune.is_some() { 5.5 } else { 6.0 }, if loved || part { colour::accent() } else if at { colour::text() } else { colour::quiet() }, loved);
                if stars > 1 {
                    p.text(pos2(zone.right() - 1.0, r.center().y + 1.0), Align2::LEFT_CENTER, stars, FontId::proportional(12.0), colour::accent());
                }
                end = zone.left();
                let hint = if loved { text::NO_FAVOURITE } else if part { text::TUNE_FAVOURITE } else { text::FAVOURITE };
                star = Some((zone, at, Act::Star(i, tune), if tune.is_none() { hint } else if loved { text::NO_TUNE } else { text::THIS_TUNE }));
            }
        }
        if guest {
            end = end.min(r.right() - 72.0) - 18.0;
            widgets::left_out(&p, pos2(end + 9.0, r.center().y), 5.0, ink);
        }
        let words = widgets::fitted(&p, &name, &[size], ink, end - 4.0 - left - indent);
        let shown = Rect::from_min_size(pos2(left + indent, r.center().y + 1.5 - words.size().y * 0.5), words.size());
        p.galley(shown.min, words, ink);
        if let Some(n) = top {
            let zone = Rect::from_center_size(pos2(r.right() - 13.0, r.center().y), vec2(20.0, r.height()));
            let at = response.hover_pos().is_some_and(|p| zone.contains(p));
            widgets::cross(ui.painter(), zone.center(), 5.0, true, if at { colour::accent() } else { colour::quiet() });
            star = Some((zone, at, Act::Close(n), if self.songs.roots[n].root.list() { text::CLOSE_LIST } else { text::CLOSE_FOLDER }));
        } else if let Row::Folder(n, _) = line.row && response.hovered() && self.songs.path_of(n).is_some() {
            let zone = Rect::from_center_size(pos2(r.right() - 13.0, r.center().y), vec2(20.0, r.height()));
            let at = response.hover_pos().is_some_and(|p| zone.contains(p));
            widgets::cross(ui.painter(), zone.center(), 5.0, true, if at { colour::accent() } else { colour::quiet() });
            star = Some((zone, at, Act::Leave(n), text::LEAVE_OUT));
        }
        if let Some((i, tune)) = whose {
            let mut chosen = None;
            response.context_menu(|ui| {
                ui.set_width(130.0);
                ui.spacing_mut().item_spacing.y = 0.0;
                for (what, name) in [(Act::Queue(i, tune, true), text::PLAY_NEXT), (Act::Queue(i, tune, false), text::TO_QUEUE), (Act::Copy(i), text::COPY)].into_iter().take(if song { 3 } else { 2 }) {
                    if widgets::entry(ui, name).clicked() {
                        chosen = Some(what);
                        ui.close_menu();
                    }
                }
            });
            if chosen.is_some() {
                return chosen;
            }
        }
        let mut response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
        if let Some((_, true, _, hint)) = star {
            response = response.on_hover_text(hint);
        } else if let Some(root) = top.map(|n| &self.songs.roots[n]) {
            let mut about = root.root.path.display().to_string();
            if root.gone() {
                about += &format!("\n{}", text::AWAY);
            } else if root.missing > 0 {
                about += &format!("\n{} {}", text::MISSING, root.missing);
            }
            response = response.on_hover_text(about);
        } else {
            // What there is no room for, and how often it was played.
            let days = if let Row::Song(i) = line.row { &self.songs.files[i].days[..] } else { &[] };
            let played = days.last().map(|d| text::times(days.len(), &history::day_text(*d)));
            let unheard = Some(text::UNHEARD.to_owned()).filter(|_| new && response.hover_pos().is_some_and(|h| (h.x - dot.x).abs() < 8.0));
            let about: Vec<String> = Some(name).filter(|_| shown.right() > end).into_iter().chain(played).chain(unheard).chain(guest.then(|| text::GUEST.to_owned())).collect();
            if !about.is_empty() {
                response = response.on_hover_text(about.join("\n"));
            }
        }
        if !response.clicked() {
            return None;
        }
        let star = star.filter(|s| response.interact_pointer_pos().is_some_and(|p| s.0.contains(p)));
        // The next one lies there as soon as this one is closed, and is not meant by the second click.
        if response.double_clicked() && (top.is_some() || folder && star.is_some()) {
            return None;
        }
        let only = self.twice && !folder && !response.double_clicked();
        star.map(|s| s.2).or_else(|| if only { Some(Act::Select(line.row)) } else { self.act(line.row, tunes) })
    }

    /// What a line of the list is for.
    fn act(&self, row: Row, tunes: &[(usize, String)]) -> Option<Act> {
        match row {
            Row::Folder(n, _) => Some(Act::Turn(n)),
            Row::Song(i) => Some(Act::Play(i)),
            Row::Tune(i) => (tunes[i].0 != self.options.subsong).then_some(Act::Tune(tunes[i].0)),
        }
    }

    /// Changes how many stars this song or one of its tunes has. To read what is in it may take a while.
    fn mark(&self, i: usize, tune: Option<usize>, change: Change, ctx: &egui::Context) {
        let (path, beside) = (self.songs.files[i].path.clone(), self.songs.like(i));
        let (send, ctx) = (self.marks.0.clone(), ctx.clone());
        std::thread::spawn(move || {
            let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            send.send((favourites::know(&path, beside), tune, change, name)).ok();
            ctx.request_repaint();
        });
    }

    /// Puts what is known about a song on the clipboard, as soon as it has been read.
    fn copy(&self, path: PathBuf, tune: usize, ctx: &egui::Context) {
        let (send, ctx) = (self.copies.0.clone(), ctx.clone());
        std::thread::spawn(move || {
            let known = guarded(|| details::of(&path, tune)).unwrap_or_else(|e| Err(e.to_string()));
            send.send((path.file_name().unwrap_or_default().to_string_lossy().into_owned(), known)).ok();
            ctx.request_repaint();
        });
    }

    fn copied(&mut self, ctx: &egui::Context) {
        while let Ok((name, known)) = self.copies.1.try_recv() {
            match known {
                Ok(all) => {
                    // Trying the window must not touch what somebody else has there.
                    if self.shot.is_some() { println!("{all}") } else { ctx.copy_text(all) }
                    self.song_window.copied(ctx);
                    self.say(ctx, format!("{} {name}", text::COPIED));
                }
                Err(e) => self.say(ctx, format!("{}: {e}", text::NOT_COPIED)),
            }
        }
    }

    /// Those that are known by now get their stars.
    fn marked(&mut self, ctx: &egui::Context) {
        while let Ok((known, tune, change, name)) = self.marks.1.try_recv() {
            match known {
                Ok(Known { print, same }) => {
                    let stars = change.on(self.loved.stars(Some(print), tune));
                    self.loved.mark(print, tune, stars);
                    self.songs.files.iter_mut().filter(|f| same.contains(&f.path)).for_each(|f| f.print = Some(print));
                    if self.keepers.is_some() {
                        let news = ctx.clone();
                        self.scribe.get_or_insert_with(|| Scribe::new(move || news.request_repaint())).write(Mark { print, tune, stars, name });
                    }
                }
                Err(e) => self.say(ctx, format!("{}: {e}", text::NOT_MARKED)),
            }
        }
        if let Some(e) = self.scribe.as_ref().and_then(|s| s.trouble.try_recv().ok()) {
            self.say(ctx, format!("{}: {e}", text::NOT_MARKED));
        }
    }

    /// Whether anybody writes down what is heard, or has done so.
    fn tells(&self) -> bool {
        self.remembers || !self.history.plays.is_empty()
    }

    /// Whether this one was never heard, or not enough of it to count.
    fn unheard(&self, i: usize) -> bool {
        self.tells() && self.songs.files[i].days.is_empty()
    }

    fn stars(&self, i: usize, tune: Option<usize>) -> u8 {
        self.loved.stars(self.songs.files[i].print, tune)
    }

    /// The song or tune that is selected, or else the song that plays. Nothing happens to one that nobody sees.
    fn meant(&self) -> Option<(usize, Option<usize>)> {
        match self.songs.at.filter(|_| self.keys && self.in_sight) {
            Some(Row::Folder(..)) => None,
            Some(Row::Song(i)) => Some((i, None)),
            Some(Row::Tune(t)) => Some((self.songs.now?, Some(self.loaded.as_ref()?.tunes.get(t)?.0))),
            None => Some((self.playing_now()?, None)),
        }
    }

    /// The song in the display, if it is in the list.
    fn playing_now(&self) -> Option<usize> {
        let path = &self.loaded.as_ref()?.path;
        self.songs.now.filter(|i| self.songs.files[*i].path == *path)
    }

    /// S and M in the corner of a voice. Where there is little room they come when the mouse does, unless they are on.
    fn solo_keys(&mut self, ui: &Ui, r: Rect, voice: usize) -> bool {
        let tight = scope::tight(r);
        let (near, roomy) = (ui.rect_contains_pointer(r), r.width() > 84.0 && r.height() > 44.0);
        let (inward, apart) = if tight { (11.0, 17.0) } else { (21.0, 25.0) };
        let last = pos2(r.right() - inward, scope::head_line(r));
        let mut pressed = false;
        for (k, (letter, hint, lit, ink)) in [("M", text::MUTE, self.solo.is_silent(voice), colour::warm()), ("S", text::SOLO, self.solo.is_alone(voice), colour::accent())].into_iter().enumerate() {
            if !roomy && !near && !lit {
                continue;
            }
            let key = widgets::key(ui, last - vec2(apart * k as f32, 0.0), (letter, voice), letter, lit.then_some(ink), tight);
            if key.clicked() {
                if k == 0 {
                    self.solo.mute(voice);
                } else {
                    // Ctrl was the key for it before, and it still does it.
                    self.solo.solo(voice, ui.input(|i| i.modifiers.shift || i.modifiers.command));
                }
                pressed = true;
            }
            key.on_hover_text(hint);
        }
        pressed
    }

    /// To hide and show the panels above the channels.
    fn panels_menu(&mut self, ui: &mut Ui) {
        for (i, on) in self.panels.iter_mut().enumerate() {
            if ui.button(text::hide_or_show(i, *on)).clicked() {
                *on ^= true;
                ui.close_menu();
            }
        }
    }

    fn pictures(&mut self, ui: &mut Ui) {
        let r = ui.max_rect();
        let glass = theme::on_glass();
        let gap = 10.0;
        // Those that the song never uses have nothing to show. The others keep their numbers.
        let shown = self.scopes.shown(self.loaded.as_ref().map_or(Audible::ALL, |l| l.analysis.used));
        let voices = shown.len();
        let bottom = widgets::HEAD + 118.0;
        let panels: Vec<usize> = (0..3).filter(|i| self.panels[*i]).collect();
        let rest = r.height() - bottom - gap * if panels.is_empty() { 1.0 } else { 2.0 };
        let Rack { across, rows, close, height: scopes, one: egui::Vec2 { x: w, y: h }, rolls } = Rack::new(voices, r.width(), rest, !panels.is_empty());
        let p = ui.painter().clone();
        let top = Rect::from_min_size(r.min, vec2(r.width(), rest - scopes));
        // All of them are as wide.
        let wide = (top.width() + gap) / panels.len().max(1) as f32 - gap;
        for (n, panel) in panels.iter().copied().enumerate() {
            let r = Rect::from_min_size(top.min + vec2(n as f32 * (wide + gap), 0.0), vec2(wide, top.height()));
            match panel {
                0 => self.scopes.spectrogram(&p, r),
                1 => self.scopes.spectrum(&p, r),
                _ => self.scopes.stereo(&p, r),
            }
            if n == 0 && self.loaded.is_none() && self.loading.is_none() && self.reading.is_none() {
                // There is nothing else to see yet.
                self.mark.show(&p, Rect::from_center_size(r.center(), vec2(1.0, 1.0 / logo::WIDE) * MARK.min(wide * 0.8)));
            }
            let over = ui.interact(r, ui.id().with(("panel", panel)), Sense::click());
            over.context_menu(|ui| self.panels_menu(ui));
            // The cross comes with the mouse, in the corner where nothing else is.
            let zone = Rect::from_center_size(r.min + vec2(17.0, 16.0), vec2(22.0, 22.0));
            if ui.rect_contains_pointer(r) && widgets::icon(ui, zone, ui.id().with(("hide", panel)), true, |p, c, ink| widgets::cross(p, c, 5.0, true, ink)).on_hover_text(text::hide_or_show(panel, true)).clicked() {
                self.panels[panel] = false;
                self.say(ui.ctx(), text::hidden(panel));
            } else if panel == 2 {
                over.on_hover_text(text::STEREO_WHAT);
            }
        }
        let y = if panels.is_empty() { r.top() } else { top.bottom() + gap };
        // Below the keys of the channels.
        let place = Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), scopes));
        ui.interact(place, ui.id().with("channels"), Sense::click()).context_menu(|ui| self.panels_menu(ui));
        let mut pressed = false;
        // Where a synthesizer plays in place of samples, if that is on.
        let on = self.mode == Mode::Enhanced && self.groups.heard(self.options, self.better).1.0[better::REBUILT];
        let (work, song) = (self.work.take(), self.loaded.as_ref().map(|l| (l.song.clone(), l.tune)));
        let synths = work.as_ref().and_then(Working::found).filter(|_| on).map_or(&[][..], |w| &w.synths);
        let some = synths.iter().fold(Audible::NONE, |all, s| all.or(s.voices));
        let mut rack = |ui: &Ui, from: egui::Pos2| for (i, voice) in shown.iter().copied().enumerate() {
            let r = Rect::from_min_size(from + vec2((i % across) as f32 * (w + close), (i / across) as f32 * (h + close)), vec2(w, h));
            if !ui.is_rect_visible(r) {
                continue;
            }
            let (name, hue) = self.scopes.voice(ui.painter(), r, voice, (i, voices), self.solo.has(voice));
            let now = on && self.scopes.synth(voice);
            if now || some.has(voice) {
                let tight = scope::tight(r);
                // In line with S and M.
                let at = pos2(name.right() + if tight { 4.0 } else { 9.0 } + widgets::synth_key_size(tight).x * 0.5, scope::head_line(r));
                let list = ui.make_persistent_id(("synths in", voice));
                let open = ui.memory(|m| m.is_popup_open(list));
                let key = widgets::synth_key(ui, at, ("synth", voice), now.then_some(hue), tight);
                if key.clicked() {
                    ui.memory_mut(|m| m.toggle_popup(list));
                }
                if let Some((song, tune)) = song.as_ref().filter(|_| open) {
                    egui::popup::popup_below_widget(ui, list, &key, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
                        let _case = theme::on_case();
                        synths_here(ui, synths, song, *tune, (voice, colour::voice(i, voices)));
                    });
                } else {
                    key.on_hover_text(text::synth_in_voice(now));
                }
            }
            pressed |= self.loaded.is_some() && self.solo_keys(ui, r, voice);
        };
        if rolls {
            let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(place));
            // One must see that there are more.
            let bar = &mut inside.spacing_mut().scroll;
            (bar.dormant_handle_opacity, bar.dormant_background_opacity, bar.floating_width) = (0.7, 0.4, 5.0);
            egui::ScrollArea::vertical().id_salt(("voices", voices)).auto_shrink(false).show(&mut inside, |ui| {
                let (all, _) = ui.allocate_exact_size(vec2(r.width() - Rack::BAR, rows as f32 * (h + close) - close), Sense::hover());
                rack(ui, all.min);
            });
        } else {
            rack(ui, place.min);
        }
        if self.scopes.down > 0.0 {
            scope::paused(&p, if panels.is_empty() { place } else { top }, self.scopes.down);
        }
        self.work = work;
        if pressed {
            self.change();
            self.prepare_beside();
        }
        drop(glass);
        let y = y + scopes + gap;
        let plate = Rect::from_min_max(pos2(r.left(), y), r.max);
        self.controls(ui, plate);
    }
}

/// How wide a column in the list of enhancements is.
const WIDE: f32 = 392.0;
/// Between the two columns of it.
const GAP: f32 = 36.0;

/// What the synthesizers are that play in a voice. `here` is which one it is, and its colour.
fn synths_here(ui: &mut Ui, all: &[Rebuilt], song: &wavelodia::Song, tune: usize, here: (usize, Color32)) {
    const ALL: f32 = 500.0;
    const HIGH: f32 = 48.0;
    const LEVELS: egui::Vec2 = vec2(112.0, 30.0);
    ui.set_width(ALL);
    let small = |size| FontId::proportional(size);
    let mine: Vec<&Rebuilt> = all.iter().filter(|s| s.voices.has(here.0)).collect();
    let (head, _) = ui.allocate_exact_size(vec2(ALL, 48.0), Sense::hover());
    let p = ui.painter();
    let name = p.text(head.min + vec2(10.0, 16.0), Align2::LEFT_CENTER, format!("{} {}", text::CHANNEL, here.0 + 1), small(14.0), here.1);
    p.text(pos2(name.right() + 9.0, name.center().y), Align2::LEFT_CENTER, text::SYNTHS_HERE, small(14.0), colour::text());
    p.text(head.min + vec2(10.0, 37.0), Align2::LEFT_CENTER, text::SYNTHS_WHAT, small(12.0), colour::quiet());
    let most = (HIGH * 5.0).min(ui.ctx().screen_rect().height() * 0.4);
    egui::ScrollArea::vertical().max_height(most).auto_shrink([false, true]).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for s in &mine {
            let (r, _) = ui.allocate_exact_size(vec2(ALL, HIGH), Sense::hover());
            let p = ui.painter();
            p.hline(r.x_range().shrink(10.0), r.top(), Stroke::new(1.0_f32, colour::line()));
            let line = |x: f32, y: f32, text: &str, size: f32, ink| {
                let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), small(size), ink);
                job.wrap = egui::text::TextWrapping::truncate_at_width(ALL - LEVELS.x - 24.0 - x);
                let galley = ui.fonts(|f| f.layout_job(job));
                p.galley(r.min + vec2(x, y - galley.size().y * 0.5), galley, ink);
            };
            // Its name is left out: often it is a line of a greeting, and says nothing about the sound.
            line(10.0, 15.0, &song.instrument(s.who).0, 13.0, colour::quiet());
            line(38.0, 15.0, &text::became(s), 13.0, if s.known == Recipe::Overtones { colour::text() } else { colour::accent() });
            line(38.0, 33.0, &text::also_in(s.voices, here.0, song.channels(tune)), 11.5, colour::quiet());
            if let Some(patch) = &s.patch {
                let levels = Rect::from_min_size(pos2(r.right() - LEVELS.x - 10.0, r.top() + 9.0), LEVELS);
                widgets::overtones(p, levels, &patch.below, here.1);
                ui.interact(levels, ui.id().with(("levels", s.who)), Sense::hover()).on_hover_text(text::OVERTONES_WHAT);
            }
        }
    });
    ui.separator();
    let what = |s: &Rebuilt| match s.known {
        Recipe::Overtones => text::ADDITIVE_WHAT,
        Recipe::Numbers(..) => text::FM_WHAT,
        Recipe::Oscillators(..) => text::ANALOGUE_WHAT,
    };
    for what in [text::ADDITIVE_WHAT, text::FM_WHAT, text::ANALOGUE_WHAT].iter().filter(|w| mine.iter().any(|s| what(s) == **w)) {
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            ui.add(egui::Label::new(RichText::new(*what).size(11.5).color(colour::quiet())).wrap());
        });
    }
    ui.add_space(4.0);
}

/// In the place of that list: what a synthesizer can play in a song. Whether to go back.
fn rebuilt_list(ui: &mut Ui, w: &Work, l: &Loaded) -> bool {
    const PLACES: [f32; 4] = [14.0, 66.0, 262.0, 650.0];
    const ALL: f32 = 2.0 * WIDE + GAP;
    const HIGH: f32 = 24.0;
    let small = |size| FontId::proportional(size);
    let (head, _) = ui.allocate_exact_size(vec2(ALL, 58.0), Sense::hover());
    let back = ui.interact(Rect::from_min_size(head.min + vec2(4.0, 3.0), vec2(28.0, 28.0)), ui.id().with("back"), Sense::click());
    let back = back.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(text::REBUILT_BACK);
    let p = ui.painter();
    let (c, ink) = (back.rect.center(), if back.hovered() { colour::text() } else { colour::quiet() });
    p.add(egui::Shape::line(vec![c + vec2(2.5, -5.0), c + vec2(-2.5, 0.0), c + vec2(2.5, 5.0)], Stroke::new(1.6_f32, ink)));
    p.text(pos2(head.left() + 40.0, c.y), Align2::LEFT_CENTER, text::REBUILT.0, small(14.0), colour::text());
    p.text(pos2(head.right() - 14.0, c.y), Align2::RIGHT_CENTER, text::in_samples(w.rebuilt, w.sounds), small(12.0), colour::accent());
    p.text(pos2(head.left() + 14.0, head.top() + 45.0), Align2::LEFT_CENTER, text::REBUILT_WHAT, small(12.0), colour::quiet());
    ui.add(egui::Separator::default().spacing(7.0));
    let line = |ui: &mut Ui, all: [(&str, Color32); 4]| {
        let (r, _) = ui.allocate_exact_size(vec2(ALL - 10.0, HIGH), Sense::hover());
        for (i, (text, ink)) in all.into_iter().enumerate() {
            // What is too long ends where the next column begins.
            let end = PLACES.get(i + 1).map_or(r.width(), |e| e - 8.0);
            let quote = text.starts_with(text::QUOTE);
            let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), small(if quote { 11.5 } else { 13.0 }), ink);
            job.sections[0].format.italics = quote;
            job.wrap = egui::text::TextWrapping::truncate_at_width(end - PLACES[i]);
            let galley = ui.fonts(|f| f.layout_job(job));
            ui.painter().galley(pos2(r.left() + PLACES[i], r.center().y - galley.size().y * 0.5), galley, ink);
        }
    };
    line(ui, text::REBUILT_HEADS.map(|h| (h, colour::quiet())));
    let voices = l.song.channels(l.tune);
    egui::ScrollArea::vertical().max_height((HIGH * 14.0).min(ui.ctx().screen_rect().height() * 0.4)).auto_shrink([false, true]).show(ui, |ui| {
        for s in &w.synths {
            let (number, name) = l.song.instrument(s.who);
            let name = if name.trim().is_empty() { text::NAMELESS.to_owned() } else { text::quoted(&name) };
            let how = if s.known == Recipe::Overtones { colour::text() } else { colour::accent() };
            line(ui, [(&number, colour::quiet()), (&name, colour::quiet()), (&text::became(s), how), (&text::voices(s.voices, voices), colour::text())]);
        }
    });
    back.clicked()
}

/// The fonts. Those in `folder` are part of Windows. Where they are missing, as on Linux, the ones that come with egui are used.
fn letters(ctx: &egui::Context, folder: &str) {
    let mut fonts = egui::FontDefinitions::default();
    // The lettering of front panels everywhere.
    if let Ok(b) = std::fs::read(format!("{folder}/bahnschrift.ttf")) {
        fonts.font_data.insert("panel".into(), egui::FontData::from_owned(b));
        fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "panel".into());
    }
    // For what composers have written. Many drew something with letters that are all equally wide.
    let plain = fonts.families.get(&FontFamily::Monospace).cloned().unwrap_or_default();
    let mut names = Vec::new();
    if let Ok(b) = std::fs::read(format!("{folder}/consola.ttf")) {
        fonts.font_data.insert("names".into(), egui::FontData::from_owned(b));
        names.push("names".to_owned());
    }
    names.extend(plain);
    fonts.families.insert(FontFamily::Name("names".into()), names);
    ctx.set_fonts(fonts);
}

/// For tests: the window as it looks on Windows, and with the fonts it has on Linux. Letters are not equally wide in both.
#[cfg(test)]
fn looks() -> [egui::Context; 2] {
    [FONTS, "nowhere"].map(|folder| {
        let ctx = egui::Context::default();
        style(&ctx);
        letters(&ctx, folder);
        ctx
    })
}

const FONTS: &str = "C:/Windows/Fonts";

fn style(ctx: &egui::Context) {
    letters(ctx, FONTS);
    ctx.set_theme(egui::Theme::Dark);
    theme::dress(ctx);
    ctx.style_mut(|s| {
        s.interaction.tooltip_delay = 0.5;
        // Otherwise a hint that lies over a button catches its clicks.
        s.interaction.selectable_labels = false;
    });
}

impl eframe::App for App {
    fn raw_input_hook(&mut self, _: &egui::Context, raw: &mut egui::RawInput) {
        let t = raw.time.unwrap_or_default() - 2.0;
        if self.shift {
            raw.modifiers = egui::Modifiers::SHIFT;
        }
        let here = |inside: bool| inside == (raw.viewport_id == song_window::id());
        if self.clicks.first().map(|c| c.2).or(self.presses.first().map(|p| p.1)).is_some_and(|inside| !here(inside) || inside && self.loading.is_some()) {
            // Nor is there anything to press in the window about the song before there is a song.
            return;
        }
        // What the last one opened is not there to be hit before it has been drawn, and a busy computer takes its time for that.
        self.drawn += 1;
        let seen = self.drawn > 3;
        let Some((at, long, _, to)) = self.clicks.first().copied() else {
            if !self.presses.is_empty() && seen && t > f64::from(self.beat) * 0.3 {
                self.drawn = 0;
                let (key, _) = self.presses.remove(0);
                raw.events.extend([true, false].map(|pressed| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE }));
                self.beat += 1;
            }
            return;
        };
        // Moves there first, presses a little later and then lets go.
        let beat = self.beat;
        let button = if long < 0.0 { egui::PointerButton::Secondary } else { egui::PointerButton::Primary };
        let click = |pressed| egui::Event::PointerButton { pos: at, button, pressed, modifiers: egui::Modifiers::NONE };
        let next = match beat % 3 {
            0 => egui::Event::PointerMoved(at),
            1 => click(true),
            _ => click(false),
        };
        if let Some(to) = to.filter(|_| beat % 3 == 2) {
            // It is drawn there in one picture, and let go in a later one.
            raw.events.push(egui::Event::PointerMoved(to));
            (self.clicks[0].0, self.clicks[0].3) = (to, None);
        } else if (seen || beat % 3 == 2) && t > f64::from(beat) * 0.3 {
            self.drawn = 0;
            raw.events.push(next);
            // Once the field has had time to open.
            if beat % 3 == 0 && self.clicks.len() == 1 {
                raw.events.extend(self.typed.take().map(egui::Event::Text));
            }
            // While it is held, the beats go by.
            self.beat += if beat % 3 == 1 { 1 + 3 * (long / 0.9).ceil() as u32 } else { 1 };
            if beat % 3 == 2 {
                self.clicks.remove(0);
            }
        }
    }

    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        #[cfg(windows)]
        if let Some(scale) = ctx.native_pixels_per_point().filter(|&s| s != self.scale) {
            self.scale = scale;
            taskbar::icons(frame, scale);
        }
        theme::around(ctx.input(|i| i.raw.system_theme).map(|t| t == egui::Theme::Light), wavelodia::day::utc());
        self.dress(ctx, frame);
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        if !dropped.is_empty() {
            self.take(dropped, ctx);
        }
        if self.watch.as_ref().is_some_and(Watch::changed) {
            self.refresh(ctx);
            self.unasked = self.reading.is_some();
        }
        if let Some(read) = self.reading.as_ref().and_then(|r| r.songs.try_recv().ok()) {
            if read.as_ref().is_none_or(|s| s.all) {
                self.reading = None;
            }
            self.found(read, ctx);
        }
        self.look_into(ctx);
        self.marked(ctx);
        self.copied(ctx);
        if self.passed() {
            self.follow(ctx);
        }
        self.listen_on();
        // Letters typed into a field are not commands.
        let typing = ctx.wants_keyboard_input();
        self.asked(ctx);
        let pressed = std::mem::take(&mut self.pressed);
        let key = |k| pressed.contains(&k) || !typing && ctx.input(|i| i.key_pressed(k));
        if key(Key::Space) {
            self.toggle();
            self.tapped = true;
        }
        if key(Key::Backspace) {
            self.go_back(ctx);
        }
        if ctx.input(|i| i.key_pressed(Key::F5)) {
            self.refresh(ctx);
        }
        if let Some(i) = self.playing_now().filter(|_| key(Key::F)) {
            self.mark(i, None, Change::Turn, ctx);
        }
        let more = i8::from(key(Key::Plus) || key(Key::Equals)) - i8::from(key(Key::Minus));
        // With Ctrl these make everything larger or smaller.
        if let Some((i, tune)) = self.meant().filter(|_| more != 0 && !ctx.input(|i| i.modifiers.command)) {
            self.mark(i, tune, Change::By(more), ctx);
        }
        for (k, m) in [Key::Num1, Key::Num2, Key::Num3].into_iter().zip(Mode::ALL) {
            if key(k) && self.mode != m {
                self.mode = m;
                self.change();
            }
        }
        self.mini.turns |= key(Key::M);
        // The small player has no room to show which of the two is heard.
        let compares = key(Key::B) && !self.mini.on;
        if compares && self.beside.is_none() {
            self.compare(true);
        } else if self.turn || compares {
            self.swap();
        }
        if self.turn {
            ctx.request_repaint();
        }
        // On a folder they open and close it.
        let folder = self.keys && matches!(self.songs.at, Some(Row::Folder(..)));
        let jump = if folder { 0.0 } else if key(Key::ArrowRight) { 5.0 } else if key(Key::ArrowLeft) { -5.0 } else { 0.0 };
        if jump != 0.0 {
            self.play((self.place() + jump).max(0.0));
        }
        if self.playing && self.loading.is_none() && self.live.as_ref().is_ok_and(|l| l.state().finished) {
            if self.live.as_ref().is_ok_and(|l| l.state().failed) {
                let name = self.loaded.as_ref().and_then(|l| l.path.file_name()).unwrap_or_default().to_string_lossy().into_owned();
                self.say(ctx, format!("{name}: {}", text::FAILED));
            }
            self.step(1, ctx);
            self.playing = self.loading.is_some();
        }
        if let Some(o) = self.loading.as_ref().and_then(Loading::ready) {
            let over = self.live.as_ref().is_ok_and(|l| l.state().finished);
            if o.loaded.is_none() && over {
                self.playing = false;
            }
            self.arrive(o, ctx);
        }
        self.measure(ctx.input(|i| i.time));
        // Once this song is under way, so that it does not get in the way of its beginning.
        let time = ctx.input(|i| i.time);
        if self.playing && self.loading.is_none() && time >= self.peeked && self.live.as_ref().is_ok_and(|l| l.state().time > 3.0) {
            // The queue may be another one by now, or the list.
            self.peeked = time + 1.0;
            let coming = self.ahead.coming(1, &self.songs, &self.loved);
            if coming.first().map(|c| &c.entry) != self.next.as_ref().map(|n| &n.first) {
                self.next = (!coming.is_empty()).then(|| Loading::files(coming.iter().map(|c| c.entry.clone()).collect(), self.best(), || {}));
                self.coming = coming;
            }
        }
        self.cross(time, ctx);

        if self.mini.on {
            self.small(ctx);
        } else {
            self.large(ctx);
        }
        self.newer.follow();
        self.note(ctx);
        self.mend(ctx);
        self.dialogs(ctx, frame);
        self.about_the_song(ctx, frame);
        self.screenshot(ctx);
        self.next_picture(ctx);
        self.stands.keep(ctx);
        self.resize(ctx, frame);
    }

    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.leave();
        self.historian = None;
        let last = self.last();
        if let (Some([k, ..]), Some(last)) = (&mut self.keepers, last) {
            k.keep_now(last);
        }
    }
}

impl App {
    /// Puts on another theme, if one was chosen.
    fn dress(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        if self.dressed == Some(theme::look()) {
            return;
        }
        self.dressed = Some(theme::look());
        theme::dress(ctx);
        ctx.send_viewport_cmd(theme::frame());
        #[cfg(windows)]
        taskbar::titled(frame, theme::title_bar());
        #[cfg(not(windows))]
        let _ = frame;
        ctx.request_repaint();
    }

    /// All of it, as long as it is not the small player.
    fn large(&mut self, ctx: &egui::Context) {
        let plain = |fill: Color32, x: f32, y: f32| egui::Frame::none().fill(fill).inner_margin(egui::Margin::symmetric(x, y));
        // Also while the folders are read for the first time, to show that something is going on.
        let first = self.songs.files.is_empty() && self.reading.as_ref().is_some_and(|r| r.roots.iter().any(|r| r.deep || r.list()) || r.since.elapsed().as_millis() > 300);
        let list = first || self.songs.files.len() > 1 || self.songs.roots.len() > 1 || self.loaded.as_ref().is_some_and(|l| l.tunes.len() > 1);
        // The place with the keys gives way in a low window too, and beside a list that is narrower than the keys it cannot be higher than
        // the strip that it reaches into.
        let below = self.plate(0.0, HIGH[0]).right() + LIST;
        let highest = if below > self.left - EDGE + 1.0 { HIGH[0] } else { (ctx.screen_rect().height() - ABOVE).clamp(HIGH[0], HIGH[1]) };
        let high = list.then_some(self.high.min(highest));
        egui::TopBottomPanel::bottom("transport").exact_height(HIGH[0]).show_separator_line(false).frame(plain(colour::panel(), EDGE, 8.0)).show(ctx, |ui| self.transport(ui, high));
        if let Some(high) = high {
            // It gives way when the window gets narrow and comes back after, but how wide it is otherwise is the user's.
            let most = (ctx.screen_rect().width() - CONTROLS).clamp(SIDES[0], SIDES[1]);
            let dragged = ctx.read_response(egui::Id::new("songs").with("__resize")).is_some_and(|r| r.dragged());
            let least = if dragged { SIDES[0] } else { self.side.min(most) };
            let list = egui::SidePanel::left("songs").default_width(self.side).width_range(least..=most).show_separator_line(false).frame(egui::Frame::none().fill(colour::panel()).inner_margin(egui::Margin { left: LIST, right: LIST, top: 0.0, bottom: 10.0 + high - HIGH[0] })).show(ctx, |ui| self.song_list(ui));
            if dragged {
                self.side = list.response.rect.width();
            }
            let screen = ctx.screen_rect();
            let column = Rect::from_min_max(pos2(screen.left(), screen.bottom() - high - 4.0), pos2(list.response.rect.right().max(below), screen.bottom()));
            let mut ui = Ui::new(ctx.clone(), egui::LayerId::background(), egui::Id::new("player"), egui::UiBuilder::new().max_rect(column.with_max_y(column.bottom() - 8.0)));
            ui.set_clip_rect(column);
            self.player(&mut ui, high);
            widgets::edge(&ui, column.with_min_y(screen.bottom() - high), &mut self.high, [HIGH[0], highest]);
        }
        egui::TopBottomPanel::top("header").exact_height(HEADER).show_separator_line(false).frame(plain(colour::panel(), EDGE, 10.0)).show(ctx, |ui| self.header(ui, list));
        egui::CentralPanel::default().frame(plain(colour::background(), EDGE, EDGE)).show(ctx, |ui| {
            theme::ground(ui.painter(), ui.max_rect().expand(EDGE));
            let shown = self.live.as_ref().map(Live::take_shown).unwrap_or_default();
            self.scopes.feed(ui, shown, self.panels[0] || self.panels[1]);
            self.left = ui.max_rect().left();
            self.pictures(ui);
        });

        if let Some(text) = self.message(ctx, list) {
            egui::Area::new("message".into()).anchor(Align2::CENTER_BOTTOM, vec2(0.0, -94.0)).show(ctx, |ui| {
                egui::Frame::none().fill(colour::message()).stroke(if theme::now() == theme::Theme::Usual { Stroke::NONE } else { Stroke::new(1.0_f32, colour::line()) }).rounding(theme::round(6.0)).inner_margin(12.0).show(ui, |ui| ui.label(text));
            });
        }
        self.about(ctx);
        self.settings(ctx);
        self.history(ctx);
    }

    /// What there is to say, if anything. `list` tells whether the list of songs is there, which shows by itself that it is being filled.
    fn message(&self, ctx: &egui::Context, list: bool) -> Option<String> {
        let now = ctx.input(|i| i.time);
        let trouble = self.live.as_ref().err().map(|e| format!("{}: {e}", text::NO_SOUND));
        let looking = self.reading.as_ref().filter(|_| self.then_play && !list).map(|_| text::LOOKING.to_owned());
        // What has just happened comes before what is always so.
        self.message.as_ref().filter(|m| m.1 > now).map(|m| m.0.clone()).or(looking).or(trouble)
    }

    /// Asks for the next picture, if there is anything to see in it. All that changes without being asked for has to be told here.
    fn next_picture(&mut self, ctx: &egui::Context) {
        let (now, touched, hidden) = ctx.input(|i| (i.time, !i.events.is_empty(), i.viewport().minimized == Some(true)));
        if let Some(left) = theme::turns_in() {
            ctx.request_repaint_after(std::time::Duration::from_secs(left));
        }
        // In a window that is minimised there is nothing to see, and only the songs have to go on.
        self.runs = self.playing && !hidden;
        if self.runs {
            if self.visuals.still() && !self.visuals.goes() && self.scopes.lies() {
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(visuals::SELDOM));
            } else {
                ctx.request_repaint();
            }
            return;
        }
        let sound = self.live.as_ref().is_ok_and(|l| l.lost() || l.moved());
        let window = self.song_window.open && (self.portraits.busy() || !self.song_window.settled());
        let written = self.historian.as_ref().is_some_and(Historian::busy);
        let busy = self.playing || self.loading.is_some() || self.reading.is_some() || sound || window || written || self.scopes.moves() || self.visuals.goes();
        let ends = [self.message.as_ref().map_or(0.0, |m| m.1), self.gaps.ends()];
        let next = self.rest.next(now, touched || ctx.requested_repaint_last_pass(), busy, &ends);
        if let Some(after) = next.and_then(|s| std::time::Duration::try_from_secs_f64(s).ok()) {
            ctx.request_repaint_after(after);
        }
    }

    /// Pictures are taken in silence.
    fn loudness(&self) -> f32 {
        if self.shot.is_some() { 0.0 } else { self.volume }
    }

    fn screenshot(&mut self, ctx: &egui::Context) {
        if self.clicks.is_empty() && self.shot.as_ref().is_some_and(|s| ctx.input(|i| i.time) > s.1 - 1.0) {
            if let Some(path) = self.keep.take() {
                self.keep_list(path, ctx);
            }
        }
        // A window that waits for something to change would let go of a button too late for a click.
        if self.clicks.first().map(|c| c.2).or(self.presses.first().map(|p| p.1)) == Some(true) {
            ctx.request_repaint_of(song_window::id());
        }
        let Some((path, after)) = &mut self.shot else { return };
        self.pictures += 1;
        if self.export.is_some() || !self.clicks.is_empty() || !self.presses.is_empty() || self.until_measured && !self.song_window.measured() {
            *after = after.max(ctx.input(|i| i.time) + self.wait);
        }
        // Not counting how long it takes to appear, nor when there was nothing to draw.
        if self.runs && ctx.input(|i| i.time) > 2.0 && *after != f64::MAX {
            self.still = self.still.max(ctx.input(|i| i.unstable_dt));
        }
        // A window that is minimised has no size, and nothing to picture.
        if ctx.input(|i| i.time) > *after && ctx.input(|i| i.viewport().minimized) != Some(true) && (!self.inside || self.song_window.drawn()) {
            let drops = self.live.as_ref().map_or(0, |l| l.state().drops);
            eprintln!("{} pictures, stood still for at most {:.0} ms, visuals paused {} times, sound dropped out {drops} times", self.pictures, self.still * 1000.0, self.visuals.times);
            *after = f64::MAX;
            if self.inside { song_window::picture(ctx) } else { ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot) }
        }
        let image = if self.inside { self.song_window.picture() } else { None }.or_else(|| ctx.input(|i| i.raw.events.iter().find_map(|e| if let egui::Event::Screenshot { image, .. } = e { Some(image.clone()) } else { None })));
        if let Some(image) = image {
            let mut b = format!("P6 {} {} 255\n", image.width(), image.height()).into_bytes();
            b.extend(image.pixels.iter().flat_map(|c| [c.r(), c.g(), c.b()]));
            if let Err(e) = std::fs::write(path, b) {
                eprintln!("{e}");
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        // Between those that anybody would see, it has only to look at the clock.
        let now = ctx.input(|i| i.time);
        let waits = !self.clicks.is_empty() || !self.presses.is_empty() || self.export.is_some() || self.until_measured || self.inside;
        let next = if waits { 0.05 } else if *after == f64::MAX { 0.0 } else { (*after - now).clamp(0.0, 1.0) };
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(next));
        if self.inside {
            ctx.request_repaint_of(song_window::id());
        }
    }

    /// Does what was asked for in the window about the song.
    fn asked(&mut self, ctx: &egui::Context) {
        for ask in self.song_window.asks() {
            match ask {
                Ask::Close if self.song_window.open => self.song_window.turn(None),
                Ask::Close => {}
                Ask::Press(key) => self.pressed.push(key),
                Ask::Copy => if let Some((path, tune)) = self.loaded.as_ref().map(|l| (l.path.clone(), l.tune)) {
                    self.copy(path, tune, ctx);
                }
            }
        }
    }

    /// Shows that window, if it is open, and measures what it tells.
    fn about_the_song(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        let state = self.live.as_ref().map(Live::state).unwrap_or_default();
        // The music comes first, also when it only begins.
        let waits = self.loading.is_some() || self.playing && (state.waiting.is_some() || state.time < 2.0 && !state.finished);
        let jobs = self.loaded.as_ref().map(|l| self.compared(l, self.song_window.measures())).unwrap_or_default();
        let curves = [0, 1, 2].map(|i| jobs.get(i).map_or(portraits::Found::Nothing, |j| self.portraits.of(j)));
        self.portraits.work(jobs, waits, ctx.input(|i| i.time));
        if !self.song_window.open {
            return;
        }
        let view = self.loaded.as_ref().map(|l| self.view(l, curves));
        let title = SongWindow::title(view.as_ref());
        self.song_window.show(ctx, view, self.loading.is_some(), self.shot.is_some());
        #[cfg(windows)]
        if !self.song_window.owned && self.song_window.drawn() {
            self.song_window.owned = taskbar::belongs(&title, frame, self.scale);
        }
        if self.song_window.drawn() && self.song_window.dressed != Some(theme::look()) {
            ctx.send_viewport_cmd_to(song_window::id(), theme::frame());
            #[cfg(windows)]
            if taskbar::titled_too(&title, theme::title_bar()) {
                self.song_window.dressed = Some(theme::look());
            }
            #[cfg(not(windows))]
            {
                self.song_window.dressed = Some(theme::look());
            }
        }
        #[cfg(not(windows))]
        let _ = (title, frame);
    }

    /// The song as it is now in the first few of `song_sound::MODES`, whatever is heard at the moment.
    fn compared(&self, l: &Loaded, ways: usize) -> Vec<Job> {
        let long = if l.song.recorded() { f64::MAX } else { 3600.0 };
        song_sound::MODES.into_iter().take(ways).filter_map(|mode| {
            let o = portraits::turned_for(mode, self.sound(l, Choice { mode, ..self.chosen() }));
            Job::new(l, mode, Options { max_seconds: long, ..o })
        }).collect()
    }

    fn view(&self, l: &Loaded, curves: [portraits::Found; 3]) -> View {
        let recorded = l.song.recorded();
        let (heard, better) = self.groups.heard(self.options, self.better);
        let does = self.work.as_ref().and_then(Working::found).map(|w| better::does(&l.analysis, w, heard.room, better.0[better::REBUILT]));
        let edited = self.turned() != self.presets[self.preset].sound;
        // As coarse as it is shown, or the window would be drawn again and again for nothing.
        let coarse = |f| if let portraits::Found::So(at) = f { portraits::Found::So(at.floor()) } else { f };
        View {
            title: l.called(),
            artist: l.artist.clone(),
            line: text::in_short(l.song.format(l.tune), (!recorded).then(|| l.song.channels(l.tune)), &clock(l.seconds)),
            mode: self.mode,
            preset: format!("{}{}", self.presets[self.preset].name, if edited { text::EDITED } else { "" }),
            deeds: does.map(|d| song_window::deeds(&l.analysis.sounds, l.analysis.edge[0], &d, better, recorded)),
            curves: curves.map(coarse),
            seen: self.portraits.seen(),
            dots: self.dots && !self.visuals.still(),
            false_above: song_window::ends(&l.analysis.sounds, recorded),
            seconds: l.seconds,
            facts: l.facts.clone(),
            sounds: self.work.as_ref().and_then(Working::found).map_or(0, |w| w.sounds),
            work: self.work.as_ref().and_then(Working::found).cloned(),
            unlisted: self.work.as_ref().and_then(Working::listed).cloned().unwrap_or_default(),
            on: better,
            tunes: l.tunes.len() > 1,
            song: Some(song_patterns::Written(l.song.clone())),
            place: self.song_window.rolls().then(|| self.live.as_ref().map(Live::state).unwrap_or_default().place),
        }
    }
}

/// For the desktop to scale. Windows gets its own; see `taskbar`.
fn icon() -> egui::IconData {
    // On a Mac it is in the bundle, in more sizes. Whoever starts the program without one gets this.
    let bundled = || std::env::current_exe().is_ok_and(|p| p.parent().is_some_and(|p| p.ends_with("Contents/MacOS")));
    if cfg!(windows) || cfg!(target_os = "macos") && bundled() {
        return egui::IconData::default();
    }
    eframe::icon_data::from_png_bytes(include_bytes!("../../packaging/wavelodia.png")).unwrap_or_default()
}

/// Says why there is no window, also to whoever started us from a menu and has no terminal to look in.
fn give_up(why: &str, quietly: bool) -> ! {
    eprintln!("{why}");
    if !quietly {
        // On Linux it is read as markup.
        let why = if cfg!(target_os = "linux") { why.replace('&', "&amp;").replace('<', "&lt;") } else { why.into() };
        failures::any();
        rfd::MessageDialog::new().set_level(rfd::MessageLevel::Error).set_title("Wavelodia").set_description(&why).show();
        // Without zenity, a small desktop may still have this.
        if failures::any() {
            std::process::Command::new("notify-send").args(["--app-name=Wavelodia", "--icon=wavelodia", "Wavelodia", &why]).status().ok();
        }
    }
    std::process::exit(1)
}

fn main() {
    let mut viewport = egui::ViewportBuilder::default().with_app_id("wavelodia").with_inner_size(USUAL).with_min_inner_size(SMALLEST).with_drag_and_drop(true).with_icon(icon());
    let quietly = std::env::args_os().any(|a| a == "--shot");
    if quietly {
        // Whoever sits at the computer is doing something else.
        viewport = viewport.with_active(false).with_position([-20_000.0, 0.0]);
    }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    let run = || eframe::run_native("Wavelodia", options, Box::new(|cc| Ok(Box::new(App::new(cc)))));
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)) {
        Ok(Ok(())) => {}
        Ok(Err(e)) => give_up(&format!("{}\n\n{e}", text::NO_WINDOW), quietly),
        Err(e) => {
            let what = e.downcast_ref::<String>().map(String::as_str).or(e.downcast_ref::<&str>().copied()).unwrap_or_default();
            // A library that is missing on Linux is met with a panic below us.
            let help = if what.contains("could not be loaded") { text::NO_LIBRARY } else { text::BROKEN };
            give_up(&format!("{what}\n\n{help}"), quietly)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Again, again, text, to_beginning};

    #[test]
    fn thousands_are_told_apart() {
        assert_eq!([0, 7, 170, 999, 1000, 5684, 123_456, 1_234_567].map(text::number), ["0", "7", "170", "999", "1,000", "5,684", "123,456", "1,234,567"]);
    }

    #[test]
    fn a_click_leaves_the_song_that_plays_alone() {
        assert_eq!(again(false, false, true, 60.0), Again::Nothing);
        assert_eq!(again(true, false, true, 60.0), Again::Beginning);
        assert_eq!(again(true, false, true, 0.2), Again::Nothing, "the first of the two has just begun it");
        assert_eq!(again(false, false, false, 60.0), Again::Go, "after a pause");
        assert_eq!([false, true].map(|twice| again(twice, true, true, 60.0)), [Again::Nothing; 2], "it is on its way");
    }

    #[test]
    fn back_goes_to_the_beginning_first() {
        assert!(to_beginning(true, 3.1, true));
        assert!(!to_beginning(true, 0.4, true), "a second press goes to the song before");
        assert!(to_beginning(true, 0.4, false), "the first song has none before it");
        assert!(!to_beginning(false, 60.0, true), "another song is on its way already");
    }
}
