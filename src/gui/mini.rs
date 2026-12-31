//! The small player: the display, the transport, how loud it is and the three ways to hear a song. It is the same window without
//! its frame, so the music, the list and the keys go on as before. Only what is drawn is another.
use super::*;
use eframe::egui::{Pos2, Vec2, ViewportCommand, ViewportInfo, WindowLevel};

/// How large it is.
const SIZE: Vec2 = vec2(380.0, 212.0);
/// From its edge to what is in it, and from the edge of the large window, where it comes up first.
const IN: f32 = 12.0;
const OFF: f32 = 24.0;
/// As round as Windows makes the corners of a window.
const ROUND: f32 = 8.0;

/// Where everything is.
struct Places {
    /// Always in front, back to the large window, and close.
    signs: [Rect; 3],
    display: Rect,
    spectrum: Rect,
    seek: Rect,
    keys: Rect,
    volume: Rect,
    modes: Rect,
}

/// How large the three keys of the transport are, and the room between them.
const KEYS: [f32; 3] = [32.0, 46.0, 32.0];
const APART: f32 = 10.0;

fn places(r: Rect) -> Places {
    let (left, right) = (r.left() + IN, r.right() - IN);
    let across = |from: f32, to: f32, top: f32, bottom: f32| Rect::from_min_max(pos2(from, r.top() + top), pos2(to, r.top() + bottom));
    let display = across(left, right, 34.0, 122.0);
    let keys = across(left, left + KEYS.iter().sum::<f32>() + 2.0 * APART, 152.0, 198.0);
    let modes = across(right - ways::SMALL.x, right, 175.0 - ways::SMALL.y * 0.5, 175.0 + ways::SMALL.y * 0.5);
    Places {
        // The cross ends where the display does.
        signs: [2.0, 1.0, 0.0].map(|i| Rect::from_center_size(pos2(right - 4.0 - 28.0 * i, r.top() + 17.0), Vec2::splat(24.0))),
        display,
        spectrum: Rect::from_min_max(pos2(display.left() + 13.0, display.bottom() - 35.0), display.max - vec2(13.0, 9.0)),
        // Its line is a little shorter than the room it asks for.
        seek: across(left - 6.0, right + 6.0, 125.0, 151.0),
        volume: across(keys.right() + 20.0, modes.left() - 20.0, 165.0, 185.0),
        keys,
        modes,
    }
}

/// Whether the window is small now, and where it was before.
pub struct Mini {
    pub on: bool,
    /// Somebody asked for the other size.
    pub turns: bool,
    /// Whether it stays in front of all other windows while it is small, and whether there is any way to do that here.
    pub front: bool,
    able: bool,
    /// Where the large one was and how large, and whether it filled the screen. This and the next are in pixels, for a point may
    /// have another size by then.
    large: Option<(Vec2, Vec2)>,
    filled: bool,
    /// Where the small one was.
    small: Option<Vec2>,
    pixels: f32,
}

impl Default for Mini {
    fn default() -> Self {
        Self { on: false, turns: false, front: true, able: !cfg!(target_os = "linux") || !wayland(|name| std::env::var_os(name)), large: None, filled: false, small: None, pixels: 0.0 }
    }
}

/// Whether the window will be one of Wayland's, where no program can put itself in front. This is how winit chooses.
fn wayland(named: impl Fn(&str) -> Option<std::ffi::OsString>) -> bool {
    ["WAYLAND_DISPLAY", "WAYLAND_SOCKET"].into_iter().filter_map(named).any(|v| !v.is_empty())
}

impl Mini {
    /// What the window has to do now. One that is only here for a picture stays where it is, for nobody is to see it.
    fn commands(&mut self, v: &ViewportInfo, pixels: f32, unseen: bool) -> Vec<ViewportCommand> {
        let filled = v.maximized == Some(true);
        if let (Some(outer), Some(inner), false) = (v.outer_rect, v.inner_rect, filled || v.minimized == Some(true)) {
            let (at, size) = (outer.min.to_vec2() * pixels, inner.size() * pixels);
            // It takes a moment until a window has the size it was given.
            let small = inner.width() < SMALLEST.x * 0.5;
            if self.on && small {
                self.small = Some(at);
            } else if !self.on && !small {
                self.large = Some((at, size));
            }
        }
        let mut all = Vec::new();
        let place = |at: Vec2| (!unseen).then(|| ViewportCommand::OuterPosition((at / pixels).to_pos2()));
        if std::mem::take(&mut self.turns) {
            self.on = !self.on;
            if self.on {
                self.filled = filled;
                let first = v.outer_rect.map(|o| pos2(o.right() - SIZE.x - OFF, o.top() + OFF).to_vec2() * pixels);
                if filled {
                    all.push(ViewportCommand::Maximized(false));
                }
                all.extend([ViewportCommand::Decorations(false), ViewportCommand::MinInnerSize(SIZE)]);
                all.extend(self.small.or(first).and_then(place));
                all.extend([ViewportCommand::InnerSize(SIZE), ViewportCommand::Resizable(false)]);
            } else {
                all.extend([ViewportCommand::Resizable(true), ViewportCommand::Decorations(true), ViewportCommand::MinInnerSize(SMALLEST)]);
                all.extend(self.large.and_then(|l| place(l.0)));
                all.push(ViewportCommand::InnerSize(self.large.map_or(USUAL, |l| l.1 / pixels)));
                if self.filled {
                    all.push(ViewportCommand::Maximized(true));
                }
            }
            if !unseen {
                all.push(self.level());
            }
        } else if self.on && pixels != self.pixels {
            // Everything in it was made larger or smaller.
            all.extend([ViewportCommand::MinInnerSize(SIZE), ViewportCommand::InnerSize(SIZE)]);
        }
        self.pixels = pixels;
        all
    }

    fn level(&self) -> ViewportCommand {
        ViewportCommand::WindowLevel(if self.on && self.front { WindowLevel::AlwaysOnTop } else { WindowLevel::Normal })
    }
}

impl App {
    /// Makes the window small or large, if that was asked for. The next picture is the first that is drawn the other way, for the
    /// window has its new size by then.
    pub fn resize(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        let was = self.mini.on;
        let commands = self.mini.commands(&ctx.input(|i| i.viewport().clone()), ctx.pixels_per_point(), self.shot.is_some());
        if commands.is_empty() {
            return;
        }
        commands.into_iter().for_each(|c| ctx.send_viewport_cmd(c));
        if self.mini.on != was {
            // These have no room in it, and the keys are for the list only as long as one sees it.
            (self.about, self.settings, self.past, self.keys) = (false, false, false, false);
            #[cfg(windows)]
            taskbar::rounded(frame, self.mini.on);
        }
        #[cfg(not(windows))]
        let _ = frame;
        ctx.request_repaint();
    }

    pub fn small(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default().frame(egui::Frame::none().fill(colour::panel())).show(ctx, |ui| {
            let shown = self.live.as_ref().map(Live::take_shown).unwrap_or_default();
            self.scopes.feed(ui, shown, true);
            let r = Rect::from_min_size(ui.max_rect().min, SIZE);
            let at = places(r);
            shade(ui.painter(), ui.max_rect());
            ui.painter().rect_stroke(r.shrink(0.5), ROUND, Stroke::new(1.0_f32, colour::line()));
            // Without a frame it is moved by all that is no button.
            if ui.interact(r, ui.id().with("move"), Sense::click_and_drag()).drag_started_by(egui::PointerButton::Primary) {
                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
            }
            if lamp::on() {
                lamp::galaxy(ui.painter(), pos2(at.keys.left() + KEYS[0] + APART + KEYS[1] * 0.5, at.keys.center().y), 0.55, 1.0);
            }
            self.small_signs(ui, &at);
            self.small_display(ui, &at);
            let inside = |r: Rect| egui::UiBuilder::new().max_rect(r).layout(Layout::left_to_right(Align::Center));
            ui.allocate_new_ui(inside(at.seek), |ui| self.seek(ui, at.seek.width()));
            ui.allocate_new_ui(inside(at.keys), |ui| {
                ui.spacing_mut().item_spacing.x = APART;
                self.keys_of_transport(ui, KEYS);
            });
            if widgets::volume(ui, at.volume, &mut self.volume) {
                if let Ok(l) = &self.live {
                    l.volume(self.loudness());
                }
            }
            let mode = ui.allocate_new_ui(inside(at.modes), |ui| ways::small(ui, self.mode, |i| text::MODE_KEYS[i])).inner;
            if let Some(m) = mode {
                self.mode = m;
                self.change();
            }
        });
    }

    fn small_signs(&mut self, ui: &Ui, at: &Places) {
        let [pin, back, close] = at.signs;
        let name = widgets::level(ui.painter(), pos2(at.display.left(), pin.center().y), Align::Min, "Wavelodia", 13.0, colour::quiet());
        if theme::case() {
            // Where the machine has them too, and nothing else is.
            theme::vents(ui.painter(), Rect::from_min_max(pos2(name.right() + 16.0, pin.center().y - 6.0), pos2(pin.left() - 8.0, pin.center().y + 6.0)));
        }
        let front = self.mini.front;
        let sign = |zone: Rect, name: &str, hint: &str, draw: &dyn Fn(&egui::Painter, Pos2, Color32)| {
            widgets::icon(ui, zone, ui.id().with(name), true, draw).on_hover_text(hint).clicked()
        };
        if self.mini.able && sign(pin, "front", if front { text::IN_FRONT } else { text::TO_FRONT }, &|p, c, ink| widgets::pin(p, c, 7.5, front, if front { colour::accent() } else { ink })) {
            self.mini.front = !front;
            if self.shot.is_none() {
                ui.ctx().send_viewport_cmd(self.mini.level());
            }
        }
        self.mini.turns |= sign(back, "large", text::LARGE, &|p, c, ink| widgets::apart(p, c, 5.5, ink));
        if sign(close, "close", text::CLOSE_ALL, &|p, c, ink| widgets::cross(p, c, 5.5, true, ink)) {
            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
        }
    }

    fn small_display(&mut self, ui: &Ui, at: &Places) {
        let lcd = at.display;
        glass(ui.painter(), lcd);
        let _glass = theme::on_glass();
        let (state, waits, trouble) = self.hitches(ui);
        let message = self.message(ui.ctx(), false);
        let (glow, clip) = (theme::letters(), ui.painter().with_clip_rect(lcd.shrink(4.0)));
        let dim = glow.gamma_multiply(0.65);
        let (left, right) = (lcd.left() + 13.0, lcd.right() - 13.0);
        let Some(l) = &self.loaded else {
            let words = message.unwrap_or_else(|| if self.reading.is_some() { text::LOOKING } else { text::EMPTY }.to_owned());
            let g = widgets::fitted(&clip, &words, &[16.0, 14.0, 12.5], glow, right - left);
            clip.galley(widgets::centred(&g, lcd.center()), g, glow);
            return;
        };
        // On whole points of the screen, as in the large display.
        let fine = ui.ctx().pixels_per_point();
        let write = |x: f32, base: f32, words: &str, sizes: &[f32], ink: Color32, end: f32| {
            let g = widgets::fitted(&clip, words, sizes, ink, end - x);
            let r = Rect::from_min_size(pos2(x, ((lcd.top() + base) * fine).round() / fine - foot(&g)), g.size());
            clip.galley(r.min, g, ink);
            r
        };
        // While somebody holds the handle, it tells where that is.
        let time = self.held.map_or(if self.live.is_ok() { state.time } else { self.left_at }, |h| f64::from(h) * l.seconds.max(0.1));
        let g = clip.layout_no_wrap(clock(time), FontId::monospace(18.0), glow);
        let clock_at = right - g.size().x.max(clip.layout_no_wrap("00:00".into(), FontId::monospace(18.0), glow).size().x) - 8.0;
        clip.galley(pos2(right - g.size().x, ((lcd.top() + 25.0) * fine).round() / fine - foot(&g)), g, glow);
        // The star and its number stand between them.
        let last = clock_at - 40.0;
        let name = l.called();
        let title = write(left, 25.0, &name, &[18.0, 16.0, 15.0], glow, last);
        if clip.layout_no_wrap(name.clone(), FontId::proportional(15.0), glow).size().x > last - left {
            ui.interact(title, ui.id().with("title"), Sense::hover()).on_hover_text(&name);
        }
        if let Some(i) = self.playing_now() {
            let c = pos2(title.right() + 16.0, lcd.top() + 19.0);
            let stars = self.star(ui, &clip, c, i);
            if stars > 1 {
                write(c.x + 11.0, 25.0, &stars.to_string(), &[13.0], glow, clock_at);
            }
        }
        // One line has to do for what is always so and for what one has to know now.
        let kind = l.song.format(self.options.subsong);
        let kind = l.artist.as_deref().map_or_else(|| kind.to_owned(), |artist| format!("{artist}  ·  {kind}"));
        let (words, more, ink, warns) = if let Some(m) = message {
            (m.clone(), m, glow, false)
        } else if let Some((short, long, loud)) = trouble {
            (short.to_owned(), long, if loud { glow } else { dim }, true)
        } else if let Some(w) = waits.as_ref().and_then(|w| w.words.clone()) {
            (w, String::new(), glow, false)
        } else {
            (kind.clone(), kind, dim, false)
        };
        let from = left + if warns { 18.0 } else { 0.0 };
        let line = write(from, 43.0, &words, &[12.5], ink, right);
        if warns {
            widgets::warning(&clip, pos2(left + 6.0, line.center().y), 6.0, glow);
        }
        if more != words || clip.layout_no_wrap(words, FontId::proportional(12.5), ink).size().x > right - from {
            ui.interact(line.with_min_x(left).expand2(vec2(4.0, 1.0)), ui.id().with("line"), Sense::hover()).on_hover_text(more);
        }
        self.scopes.low(&clip, at.spectrum);
        if let Some(w) = &waits {
            w.show(ui.painter(), Rect::from_min_max(pos2(left, lcd.bottom() - 7.0), pos2(right, lcd.bottom() - 4.0)));
            ui.ctx().request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_has_a_place_of_its_own() {
        let r = Rect::from_min_size(Pos2::ZERO, SIZE);
        let p = places(r);
        let all = [p.signs[0], p.signs[1], p.signs[2], p.display, p.seek, p.keys, p.volume, p.modes];
        for (i, a) in all.iter().enumerate() {
            assert!(r.shrink(3.0).contains_rect(*a) && a.is_positive(), "{i}: {a:?}");
            assert!(all[..i].iter().all(|b| !a.intersects(*b)), "{i}: {a:?} lies over something in {all:?}");
        }
        assert!(p.display.contains_rect(p.spectrum) && p.volume.width() > 60.0);
    }

    fn window(at: [f32; 2], size: Vec2, filled: bool) -> ViewportInfo {
        let inner = Rect::from_min_size(pos2(at[0], at[1]), size);
        ViewportInfo { outer_rect: Some(inner.expand2(vec2(0.0, 15.0)).translate(vec2(0.0, 15.0))), inner_rect: Some(inner), maximized: Some(filled), minimized: Some(false), ..ViewportInfo::default() }
    }

    fn turn(m: &mut Mini, v: &ViewportInfo, unseen: bool) -> Vec<ViewportCommand> {
        m.turns = true;
        m.commands(v, 1.5, unseen)
    }

    #[test]
    fn both_come_back_where_they_were() {
        let (mut m, large) = (Mini::default(), window([200.0, 120.0], vec2(1360.0, 800.0), false));
        assert!(m.commands(&large, 1.5, false).is_empty());
        let there = turn(&mut m, &large, false);
        assert!(m.on && there.contains(&ViewportCommand::InnerSize(SIZE)) && there.contains(&ViewportCommand::Decorations(false)));
        assert!(there.contains(&ViewportCommand::WindowLevel(WindowLevel::AlwaysOnTop)));
        // At first in the corner where the sign for it is.
        assert!(there.contains(&ViewportCommand::OuterPosition(pos2(1560.0 - SIZE.x - OFF, 120.0 + OFF))), "{there:?}");
        // The size it had before is seen once more, and is not taken for its own.
        assert!(m.commands(&large, 1.5, false).is_empty() && m.small.is_none());
        let small = window([30.0, 900.0], SIZE, false);
        assert!(m.commands(&small, 1.5, false).is_empty());
        let back = turn(&mut m, &small, false);
        for c in [ViewportCommand::InnerSize(vec2(1360.0, 800.0)), ViewportCommand::OuterPosition(pos2(200.0, 120.0)), ViewportCommand::Decorations(true), ViewportCommand::Resizable(true), ViewportCommand::MinInnerSize(SMALLEST), ViewportCommand::WindowLevel(WindowLevel::Normal)] {
            assert!(!m.on && back.contains(&c), "{c:?} is not in {back:?}");
        }
        assert!(m.commands(&small, 1.5, false).is_empty() && m.commands(&large, 1.5, false).is_empty());
        assert!(turn(&mut m, &large, false).contains(&ViewportCommand::OuterPosition(pos2(30.0, 900.0))));
    }

    #[test]
    fn one_that_filled_the_screen_does_so_again() {
        let mut m = Mini::default();
        m.commands(&window([200.0, 120.0], vec2(1360.0, 800.0), false), 1.5, false);
        let there = turn(&mut m, &window([-7.0, -7.0], vec2(1720.0, 1000.0), true), false);
        assert_eq!(there[0], ViewportCommand::Maximized(false));
        let back = turn(&mut m, &window([30.0, 900.0], SIZE, false), false);
        // And has the size from before that, when it no longer does.
        assert!(back.contains(&ViewportCommand::InnerSize(vec2(1360.0, 800.0))) && back.contains(&ViewportCommand::Maximized(true)), "{back:?}");
    }

    #[test]
    fn it_grows_with_its_letters() {
        let mut m = Mini::default();
        turn(&mut m, &window([200.0, 120.0], vec2(1360.0, 800.0), false), false);
        let small = window([30.0, 900.0], SIZE, false);
        assert!(m.commands(&small, 1.5, false).is_empty());
        assert!(m.commands(&small, 1.8, false).contains(&ViewportCommand::InnerSize(SIZE)));
        assert!(m.commands(&small, 1.8, false).is_empty());
    }

    #[test]
    fn there_is_no_pin_where_it_could_do_nothing() {
        let on = |set: &'static [(&str, &str)]| wayland(|name| set.iter().find(|s| s.0 == name).map(|s| s.1.into()));
        assert!(on(&[("WAYLAND_DISPLAY", "wayland-0"), ("DISPLAY", ":0")]) && on(&[("WAYLAND_SOCKET", "7")]));
        assert!(!on(&[("DISPLAY", ":0")]) && !on(&[("WAYLAND_DISPLAY", ""), ("DISPLAY", ":0")]));
    }

    /// Tests run while somebody works at the computer.
    #[test]
    fn one_that_nobody_is_to_see_stays_away() {
        let mut m = Mini::default();
        let all: Vec<_> = [vec2(1360.0, 800.0), SIZE].into_iter().flat_map(|s| turn(&mut m, &window([-20_000.0, 0.0], s, false), true)).collect();
        assert!(!all.iter().any(|c| matches!(c, ViewportCommand::OuterPosition(_) | ViewportCommand::WindowLevel(_) | ViewportCommand::Focus)), "{all:?}");
    }
}
