//! Pictures of the sound.
use super::theme::{self, Plates as _, Theme};
use super::{colour, glenz, lamp, line, sand, stone, text, widgets};
use eframe::egui::{Align, Align2, Color32, ColorImage, FontId, Mesh, Painter, Rect, Shape, Stroke, TextureHandle, TextureOptions, Ui, pos2, vec2};
use wavelodia::Audible;
use wavelodia::live::Shown;
use std::f64::consts::TAU;
use std::sync::LazyLock;

const HISTORY: usize = 8192;
const LOW: f32 = 30.0;
const HIGH: f32 = 20_000.0;
const BANDS: usize = 120;
const FLOOR: f32 = -84.0;
const COLUMNS: usize = 640;
const ROWS: usize = 220;

struct Trace {
    history: Vec<f32>,
    /// What was drawn last, to line the next picture up with, and where in the history that begins.
    drawn: Vec<f32>,
    begins: usize,
    /// What was drawn at some earlier moments, the latest first, and whether the next picture is one of them.
    before: Vec<Vec<f32>>,
    keeps: bool,
    level: f32,
    peak: f32,
    /// Scale of the picture; follows the level slowly.
    zoom: f32,
    /// Held level that is not sound; pulled out of the picture.
    dc: f32,
    /// It has been heard.
    sounds: bool,
    /// A synthesizer has it now, in place of a sample.
    synth: bool,
}

pub struct Scopes {
    voices: Vec<Trace>,
    mix: Vec<[f32; 2]>,
    rate: f32,
    /// Where each band of the spectrum begins, in bins, and the last one ends.
    edges: Vec<f32>,
    bands: Vec<f32>,
    peaks: Vec<f32>,
    pending: usize,
    picture: Option<TextureHandle>,
    /// What is in it, as places in `heat`, for when another theme is put on; and the one whose colours it has now.
    heard: Vec<u16>,
    dressed: (Theme, bool),
    column: usize,
    correlation: f32,
    /// Left and right: how loud, and the most of the last moments.
    output: [(f32, f32); 2],
    sides: bool,
    moves: bool,
    /// They get nothing new, see `visuals`: the bars fall and the curves lie down. Only the meters of the output go on.
    pub still: bool,
    /// How far the curves have lain down, which comes and goes softly, from 0 to 1.
    pub down: f32,
}

/// Softer than this is not seen in the meters, nor is a peak below that.
const SOFT: f32 = 2e-3;
const PEAK: f32 = 5e-3;

/// The colours of the spectrogram and of the spectrum. To work them out takes longer than all else that is done with them.
type Heat = LazyLock<[Color32; 4096]>;
static HEAT: Heat = LazyLock::new(hot);
static GLENZ: Heat = LazyLock::new(hot);
static SAND: Heat = LazyLock::new(hot);
static SAND_BY_DAY: Heat = LazyLock::new(hot);
static STONE: Heat = LazyLock::new(hot);
static LAMP: Heat = LazyLock::new(hot);
static INKS: LazyLock<[Color32; BANDS]> = LazyLock::new(|| std::array::from_fn(|i| colour::pitch(i as f32 / BANDS as f32)));

fn hot() -> [Color32; 4096] {
    std::array::from_fn(|i| colour::heat(i as f32 / 4095.0))
}

/// Those for the theme that is on now. Each is worked out when it is needed first, and then its theme is on.
fn heat() -> &'static [Color32; 4096] {
    match theme::now() {
        Theme::Glenz => &GLENZ,
        Theme::Sand if theme::day() => &SAND_BY_DAY,
        Theme::Sand => &SAND,
        Theme::Stone => &STONE,
        Theme::Lamp => &LAMP,
        _ => &HEAT,
    }
}

/// Points across a voice's picture, two samples apart.
const POINTS: usize = 480;
const STRIDE: usize = 2;

/// Whether there is only little room for a voice.
pub fn tight(r: Rect) -> bool {
    r.width() < 130.0 || r.height() < 70.0
}

/// How far below the top of a voice its picture begins. Without room for its name above that, both share the place.
fn head(r: Rect) -> f32 {
    if r.height() < 44.0 { 5.0 } else if tight(r) { 17.0 } else { 27.0 }
}

/// The middle of the line above the picture, for its name and its keys.
pub fn head_line(r: Rect) -> f32 {
    r.top() + if r.height() < 44.0 { 9.0 } else { head(r) * 0.5 }
}

impl Scopes {
    /// `sides` when the two are left and right, and not two voices.
    pub fn new(voices: usize, rate: u32, sides: bool) -> Self {
        Self {
            voices: (0..voices).map(|_| Trace { history: vec![0.0; HISTORY], drawn: vec![0.0; POINTS], begins: 0, before: Vec::new(), keeps: false, level: 0.0, peak: 0.0, zoom: 1.0, dc: 0.0, sounds: false, synth: false }).collect(),
            mix: vec![[0.0; 2]; HISTORY],
            rate: rate as f32,
            edges: edges(rate as f32),
            bands: vec![FLOOR; BANDS],
            peaks: vec![FLOOR; BANDS],
            pending: 0,
            picture: None,
            heard: Vec::new(),
            dressed: (Theme::default(), false),
            column: 0,
            correlation: 1.0,
            output: [(0.0, 0.0); 2],
            sides,
            moves: false,
            still: false,
            down: 0.0,
        }
    }

    /// Whether all has fallen that falls when nothing new comes.
    pub fn lies(&self) -> bool {
        self.bands.iter().chain(&self.peaks).all(|b| *b <= FLOOR) && self.voices.iter().all(|t| t.level <= SOFT && t.peak <= PEAK)
    }

    /// Whether the next picture will be another one, also if nothing more is heard: meters fall for some seconds.
    pub fn moves(&self) -> bool {
        self.moves
    }

    /// `spectra` tells whether anybody looks at the spectrum or the spectrogram, which take most of the work.
    pub fn feed(&mut self, ui: &Ui, shown: Vec<Shown>, spectra: bool) {
        let dt = ui.input(|i| i.stable_dt).min(0.1);
        for (level, peak) in &mut self.output {
            *level *= (-dt * 9.0).exp();
            *peak = (*peak - dt * 0.35).max(0.0);
        }
        for s in &shown {
            for (side, (level, peak)) in self.output.iter_mut().enumerate() {
                let (sum, most) = s.frames.iter().fold((0.0f32, 0.0f32), |(sum, most), f| (sum + f[side] * f[side], most.max(f[side].abs())));
                *level = level.max((sum / s.frames.len().max(1) as f32).sqrt());
                *peak = peak.max(most).min(1.0);
            }
        }
        if (lamp::on() || sand::on()) && !self.still {
            lamp::hear((self.output[0].0 + self.output[1].0) * 0.5, dt);
        }
        let shown = if self.still { Vec::new() } else { shown };
        for t in &mut self.voices {
            t.level *= (-dt * 9.0).exp();
            t.peak = (t.peak - dt * if self.still { 2.0 } else { 0.35 }).max(0.0);
        }
        for (p, b) in self.peaks.iter_mut().zip(&mut self.bands) {
            *b = (*b - dt * 70.0).max(FLOOR);
            *p = (*p - dt * if self.still { 90.0 } else { 14.0 }).max(*b);
        }
        if !spectra {
            // What was in it is too old when it comes back.
            (self.picture, self.column) = (None, 0);
        }
        self.moves = !shown.is_empty();
        if spectra && self.picture.is_none() {
            self.heard = vec![0; COLUMNS * ROWS];
        }
        let again = spectra && std::mem::replace(&mut self.dressed, theme::look()) != theme::look();
        let mut picture = spectra.then(|| self.picture.get_or_insert_with(|| ui.ctx().load_texture("spectrogram", ColorImage::new([COLUMNS, ROWS], colour::heat(0.0)), TextureOptions::LINEAR)));
        if let Some(picture) = picture.as_mut().filter(|_| again) {
            let inks = heat();
            picture.set(ColorImage { size: [COLUMNS, ROWS], pixels: self.heard.iter().map(|h| inks[usize::from(*h)]).collect() }, TextureOptions::LINEAR);
        }
        for s in shown {
            let speed = std::f32::consts::TAU * 2.5 / self.rate;
            for (i, (t, v)) in self.voices.iter_mut().zip(s.voices).enumerate() {
                t.synth = s.synths.has(i);
                let v: Vec<f32> = v.into_iter().map(|s| {
                    t.dc += (s - t.dc) * speed;
                    s - t.dc
                }).collect();
                push(&mut t.history, &v);
                let rms = (v.iter().map(|s| s * s).sum::<f32>() / v.len().max(1) as f32).sqrt();
                t.level = t.level.max(rms);
                t.sounds |= rms > 1e-4;
                t.peak = t.peak.max(v.iter().fold(0.0, |m, s| m.max(s.abs()))).min(1.0);
            }
            push(&mut self.mix, &s.frames);
            self.pending += s.frames.len();
            if let Some(picture) = picture.as_mut().filter(|_| self.pending >= 512) {
                self.pending = 0;
                let db = spectrum(&self.mix, &self.edges);
                for ((b, p), new) in self.bands.iter_mut().zip(&mut self.peaks).zip(&db) {
                    *b = b.max(*new);
                    *p = p.max(*new);
                }
                let (mut column, inks) = (ColorImage::new([1, ROWS], Color32::BLACK), heat());
                for (y, c) in column.pixels.iter_mut().enumerate() {
                    let at = (1.0 - (y as f32 + 0.5) / ROWS as f32) * (BANDS - 1) as f32;
                    let (i, f) = (at as usize, at.fract());
                    let v = db[i] + (db[(i + 1).min(BANDS - 1)] - db[i]) * f;
                    let strong = (((v - FLOOR) / (-12.0 - FLOOR) * (inks.len() - 1) as f32 + 0.5) as usize).min(inks.len() - 1);
                    self.heard[y * COLUMNS + self.column] = strong as u16;
                    *c = inks[strong];
                }
                picture.set_partial([self.column, 0], column, TextureOptions::LINEAR);
                self.column = (self.column + 1) % COLUMNS;
            }
        }
        let (mut lr, mut ll, mut rr) = (0.0f32, 1e-9f32, 1e-9f32);
        for f in &self.mix[HISTORY - 4096..] {
            lr += f[0] * f[1];
            ll += f[0] * f[0];
            rr += f[1] * f[1];
        }
        let off = if self.still { 0.0 } else { lr / (ll * rr).sqrt() - self.correlation };
        self.correlation += off * (dt * 6.0).min(1.0);
        let falls = |level: f32, peak: f32| level > SOFT || peak > PEAK;
        self.moves |= off.abs() > 1e-3 || self.voices.iter().any(|t| falls(t.level, t.peak)) || self.output.iter().any(|o| falls(o.0, o.1)) || self.bands.iter().chain(&self.peaks).any(|b| *b > FLOOR);
    }

    /// Those that are shown: the ones that the song uses, and any that is heard all the same. Of a silent song all are.
    pub fn shown(&self, used: Audible) -> Vec<usize> {
        let shown: Vec<usize> = (0..self.voices.len()).filter(|v| used.has(*v) || self.voices[*v].sounds).collect();
        if shown.is_empty() { (0..self.voices.len()).collect() } else { shown }
    }

    /// Whether a synthesizer is heard in it now, in place of a sample.
    pub fn synth(&self, voice: usize) -> bool {
        self.voices.get(voice).is_some_and(|t| t.synth && t.level > SOFT)
    }

    /// `at` is its place among those that are shown, and how many there are. Tells where its name is, and its colour.
    pub fn voice(&mut self, p: &Painter, r: Rect, i: usize, at: (usize, usize), heard: bool) -> (Rect, Color32) {
        let of = self.voices.len();
        let t = &mut self.voices[i];
        let hue = colour::voice(at.0, at.1).gamma_multiply(if heard { 1.0 } else { 0.28 });
        widgets::card(p, r);
        if lamp::on() {
            lamp::floor(p, r, hue, ((20.0 * t.level.max(1e-5).log10() + 48.0) / 48.0).clamp(0.0, 1.0), 0.34);
        }
        let tight = tight(r);
        let (side, right, edge) = if tight { (7.0, 14.0, 5.0) } else { (12.0, 28.0, 10.0) };
        // Its name stands above the picture, unless there are so many that there is no room for that.
        let picture = Rect::from_min_max(r.min + vec2(side, head(r)), r.max - vec2(right, edge));
        for (part, strong) in [(0.0, 0.45), (0.25, 0.3), (0.5, 1.0), (0.75, 0.3), (1.0, 0.45)] {
            if part == 0.5 || picture.height() > 40.0 {
                p.hline(picture.x_range(), picture.top() + picture.height() * part, Stroke::new(1.0_f32, colour::line().gamma_multiply(strong)));
            }
        }

        // Start where the picture changes least from the last one: a steady tone stands still.
        let width = POINTS * STRIDE;
        let slack = HISTORY - width - 1;
        let from = slack - 2400.min(slack);
        let best = if self.still {
            t.begins
        } else if t.drawn.iter().all(|v| v.abs() < 1e-4) {
            // Nothing to line up with yet: begin at a rise through zero.
            (from..slack).find(|&k| t.history[k] <= 0.0 && t.history[k + 1] > 0.0).unwrap_or(from)
        } else {
            alike(&t.history, &t.drawn, from, slack)
        };
        self.moves |= std::mem::replace(&mut t.begins, best) != best;
        let echoes = if lamp::on() { lamp::echoes(of) } else { 0 };
        t.keeps = !t.keeps;
        if !self.still && t.keeps && echoes > 0 {
            // The oldest one makes room for the picture before this one.
            t.before.resize_with(echoes, || vec![0.0; POINTS]);
            t.before.rotate_right(1);
            t.before[0].copy_from_slice(&t.drawn);
        }
        if !self.still {
            for (k, d) in t.drawn.iter_mut().enumerate() {
                *d = *d * 0.35 + t.history[best + k * STRIDE] * 0.65;
            }
        }

        let peak = t.history[best..best + width].iter().fold(0.02f32, |m, s| m.max(s.abs()));
        let wanted = 0.88 / peak.max(0.18);
        t.zoom = if self.still { t.zoom } else if wanted < t.zoom { wanted } else { t.zoom + (wanted - t.zoom) * 0.05 };
        self.moves |= wanted - t.zoom > t.zoom * 2e-3;
        let high = picture.height() * 0.5 * (1.0 - self.down);
        let y = |v: f32| picture.center().y - (v * t.zoom).clamp(-1.0, 1.0) * high;
        let points = |k: usize| pos2(picture.left() + picture.width() * k as f32 / (POINTS - 1) as f32, y(t.history[best + k * STRIDE]));
        if glenz::on() {
            let n = (picture.width() / 6.0).clamp(12.0, 60.0) as usize;
            let some: Vec<_> = (0..=n).map(|i| points(i * (POINTS - 1) / n)).collect();
            glenz::under(p, &some, y(0.0), hue);
        }
        if sand::on() {
            let mut g = sand::Grains::new(p, 620);
            g.falls(&(0..POINTS).map(points).collect::<Vec<_>>(), y(0.0), picture.height(), hue);
            g.done(p);
        }
        if stone::on() {
            stone::raked(p, &(0..POINTS).map(points).collect::<Vec<_>>(), y(0.0), stone::furrows(of, picture.height()));
            stone::lower((0..POINTS).map(points), p);
        }
        for (i, old) in t.before.iter().take(echoes).enumerate().rev() {
            let at = |k: usize| pos2(picture.left() + picture.width() * k as f32 / (POINTS - 1) as f32, y(old[k]));
            lamp::echo(p, &(0..POINTS).map(at).collect::<Vec<_>>(), i, hue);
        }
        let thin = [Stroke::new(if stone::on() { 1.5_f32 } else { 1.2 }, hue)];
        let both = [Stroke::new(4.0_f32, hue.gamma_multiply(0.13)), Stroke::new(1.5_f32, hue)];
        line::draw(p, (0..POINTS).map(points), if sand::on() || stone::on() || lamp::on() { &thin } else { &both });

        if theme::now() == Theme::A500 {
            theme::lines(p, picture);
        }
        let bar = Rect::from_min_max(pos2(picture.right() + right - if tight { 8.0 } else { 17.0 }, picture.top()), pos2(picture.right() + right - if tight { 5.0 } else { 11.0 }, picture.bottom()));
        // In sand it is a thin line.
        let bar = if sand::on() { bar.shrink2(vec2(bar.width() * 0.5 - 1.0, 0.0)) } else { bar };
        if !stone::on() && !lamp::on() {
            p.rect_filled(bar, 2.0, if sand::on() { colour::track() } else { colour::well() });
        }
        // The meter shows the last 48 dB.
        let height = |v: f32| ((20.0 * v.max(1e-5).log10() + 48.0) / 48.0).clamp(0.0, 1.0) * bar.height();
        let full = Rect::from_min_max(pos2(bar.left(), bar.bottom() - height(t.level)), bar.max);
        if glenz::on() {
            glenz::level(p, full, hue);
        } else if stone::on() {
            stone::level(p, bar, full.top(), hue);
        } else if lamp::on() {
            lamp::level(p, bar, full.top(), hue);
        } else {
            p.rect_filled(full, 2.0, hue);
        }
        let top = bar.bottom() - height(t.peak);
        if t.peak > PEAK {
            p.hline(if sand::on() { bar.expand(2.0) } else { bar }.x_range(), top, if lamp::on() { Stroke::new(1.0_f32, colour::quiet()) } else { Stroke::new(1.5_f32, colour::text()) });
        }
        let size = if tight { 10.0 } else { 13.0 };
        let name = if self.sides && of == 2 { text::BOTH[i].to_owned() } else if r.height() < 44.0 { format!("{}", i + 1) } else { format!("{} {}", text::CHANNEL, i + 1) };
        let name = p.layout_no_wrap(name, FontId::proportional(size), hue);
        let at = pos2(r.left() + side, widgets::centred(&name, pos2(0.0, head_line(r))).y);
        let place = Rect::from_min_size(at, name.size());
        p.galley(at, name, hue);
        (place, hue)
    }

    pub fn spectrum(&self, p: &Painter, r: Rect) {
        let inner = named(p, r, text::SPECTRUM);
        let plot = Rect::from_min_max(inner.min, inner.max - vec2(0.0, 14.0));
        let height = |db: f32| ((db - FLOOR) / -FLOOR).clamp(0.0, 1.0) * plot.height();
        let across = |i: f32| plot.left() + plot.width() * i / BANDS as f32;
        // Behind the bars a hill as high as the sound was a moment ago.
        let hill = hill(&self.peaks);
        if sand::on() {
            sand::sky(p, r.with_max_y(plot.bottom()), &hill.iter().enumerate().map(|(i, db)| pos2(across(edged(i)), plot.bottom() - height(*db))).collect::<Vec<_>>());
            if sand::day() {
                // The sky lies over it.
                name_of(p, r, text::SPECTRUM);
            }
        }
        grid(p, plot, true);
        if glenz::on() {
            if hill.iter().any(|db| *db > FLOOR + 1.0) {
                const EACH: usize = 6;
                let tops: Vec<_> = (0..=BANDS / EACH).map(|i| pos2(across((i * EACH) as f32), plot.bottom() - height(hill[(i * EACH).min(BANDS - 1)]))).collect();
                glenz::hills(p, &tops, plot.bottom());
            }
            self.bars(p, plot, [FLOOR, 0.0]);
            return;
        }
        if theme::now() == Theme::A500 {
            // Behind it the grid is hardly seen.
            let tops: Vec<_> = hill.iter().enumerate().map(|(i, db)| pos2(across(edged(i)), plot.bottom() - height(*db))).collect();
            let mut under = Mesh::default();
            for (i, top) in tops.into_iter().enumerate() {
                let ink = colour::oklch(0.13, 0.012, 250.0).gamma_multiply(0.62);
                under.colored_vertex(top, ink);
                under.colored_vertex(pos2(top.x, plot.bottom()), ink);
                if let Some(n) = (2 * i as u32).checked_sub(2) {
                    under.add_triangle(n, n + 1, n + 2);
                    under.add_triangle(n + 1, n + 2, n + 3);
                }
            }
            p.add(under);
            let (each, mut caps) = (each(plot), Mesh::default());
            for (i, db) in hill.chunks(each).map(|h| h.iter().copied().fold(FLOOR, f32::max)).enumerate().filter(|(_, db)| *db > FLOOR + 1.0) {
                let [from, to] = [i, i + 1].map(|i| across((i * each) as f32));
                theme::copper_cap(&mut caps, from + 0.5..=to - 0.5, height(db), plot);
            }
            p.add(caps);
            self.bars(p, plot, [FLOOR, 0.0]);
            return;
        }
        let mut under = Mesh::default();
        let mut crest = Vec::with_capacity(BANDS);
        for (i, db) in hill.iter().enumerate() {
            let x = across(edged(i));
            let (top, ink) = (pos2(x, plot.bottom() - height(*db)), if sand::on() { sand::ink().gamma_multiply(0.65) } else if stone::on() { stone::crest() } else if lamp::on() { lamp::cold() } else { INKS[i] });
            under.colored_vertex(top, ink.gamma_multiply(if stone::on() || lamp::on() { 0.1 } else { 0.2 }));
            under.colored_vertex(pos2(x, plot.bottom()), ink.gamma_multiply(0.03));
            if let Some(n) = (2 * i as u32).checked_sub(2) {
                under.add_triangle(n, n + 1, n + 2);
                under.add_triangle(n + 1, n + 2, n + 3);
            }
            crest.push((top, ink.gamma_multiply(0.75)));
        }
        p.add(under);
        if lamp::on() {
            let tops: Vec<_> = self::hill(&self.bands).iter().enumerate().map(|(i, db)| pos2(across(edged(i)), plot.bottom() - height(*db))).collect();
            lamp::veil(p, &tops, plot.bottom(), 1.0);
        }
        if hill.iter().any(|db| *db > FLOOR + 1.0) {
            if sand::on() {
                let mut g = sand::Grains::new(p, 420);
                g.blown(&crest.iter().map(|c| c.0).collect::<Vec<_>>());
                g.done(p);
            }
            for w in crest.windows(2) {
                p.line_segment([w[0].0, w[1].0], Stroke::new(1.3_f32, w[0].1));
            }
        }
        self.bars(p, plot, [FLOOR, 0.0]);
    }

    /// Its bars alone, for where there is little room. They show what is between hardly heard and loud, or all of them would be low.
    pub fn low(&self, p: &Painter, r: Rect) {
        self.bars(p, r, [-66.0, -18.0]);
    }

    fn bars(&self, p: &Painter, plot: Rect, [floor, top]: [f32; 2]) {
        let each = each(plot);
        let mut bars = Mesh::default();
        let mut sand = sand::on().then(|| sand::Grains::new(p, (plot.area() * 0.06) as usize));
        let within = p.with_clip_rect(p.clip_rect().intersect(plot));
        for (i, b) in self.bands.chunks(each).enumerate() {
            let db = b.iter().copied().fold(FLOOR, f32::max);
            if db <= floor + 0.5 {
                continue;
            }
            let [from, to] = [i, i + 1].map(|i| plot.left() + plot.width() * (i * each) as f32 / BANDS as f32);
            let bar = Rect::from_min_max(pos2(from + 0.5, plot.bottom() - ((db - floor) / (top - floor)).min(1.0) * plot.height()), pos2(to - 0.5, plot.bottom()));
            if glenz::on() {
                glenz::bar(&within, bar, (i * each) as f32 / BANDS as f32);
                continue;
            }
            if let Some(g) = &mut sand {
                g.bar(i, bar);
                continue;
            }
            if stone::on() {
                stone::bar(&mut bars, bar, (i * each) as f32 / BANDS as f32);
                continue;
            }
            if lamp::on() {
                // In the small player there is no room for more light than that of the bars.
                lamp::bar(&mut bars, bar, if plot.height() < 60.0 { 0.0 } else { bar.height() / plot.height() });
                if plot.height() >= 60.0 {
                    lamp::mirrored(&mut bars, bar);
                }
                continue;
            }
            if theme::now() == Theme::A500 {
                theme::copper_bar(&mut bars, bar, plot);
                continue;
            }
            let ink = INKS[i * each];
            widgets::graded(&mut bars, bar, ink, ink.gamma_multiply(0.42));
        }
        p.add(bars);
        if let Some(g) = sand {
            g.done(p);
            p.hline(plot.x_range(), plot.bottom() + 0.5, Stroke::new(1.0_f32, if sand::day() { colour::oklch(0.72, 0.07, 78.0) } else { colour::oklch(0.4, 0.04, 82.0) }));
        }
        if theme::now() == Theme::A500 {
            theme::lines(p, plot);
        }
    }

    /// How loud it is left and right, over the last 48 dB, with the most of the last moments.
    pub fn output(&self, p: &Painter, r: Rect) {
        for (i, (level, peak)) in self.output.iter().enumerate() {
            let y = r.center().y + if i == 0 { -4.0 } else { 4.0 };
            let bar = Rect::from_x_y_ranges(r.x_range(), y - 2.5..=y + 2.5);
            let bar = if sand::on() { bar.shrink2(vec2(0.0, 1.5)) } else { bar };
            let part = |v: f32| ((20.0 * v.max(1e-5).log10() + 48.0) / 48.0).clamp(0.0, 1.0);
            if theme::case() {
                theme::lamps(p, bar, part(*level));
                if *peak > PEAK {
                    p.vline(bar.left() + part(*peak) * bar.width(), bar.y_range(), Stroke::new(1.5_f32, Color32::WHITE));
                }
                continue;
            }
            let along = |v: f32| bar.left() + part(v) * bar.width();
            if stone::on() {
                stone::groove(p, bar, along(*level));
                if *peak > PEAK {
                    p.vline(along(*peak), bar.expand(1.0).y_range(), Stroke::new(1.5_f32, colour::text()));
                }
                continue;
            }
            if lamp::on() {
                lamp::thread(p, bar, along(*level));
                if *peak > PEAK {
                    p.vline(along(*peak), bar.y_range(), Stroke::new(1.0_f32, colour::quiet()));
                }
                continue;
            }
            p.rect_filled(bar, 2.0, if sand::on() { colour::track() } else { colour::well() });
            if glenz::on() {
                glenz::level(p, bar.with_max_x(along(*level)), colour::accent());
            } else {
                p.rect_filled(bar.with_max_x(along(*level)), 2.0, colour::accent());
            }
            if *peak > PEAK {
                p.vline(along(*peak), if sand::on() { bar.expand(1.5) } else { bar }.y_range(), Stroke::new(1.5_f32, colour::text()));
            }
        }
    }

    pub fn spectrogram(&self, p: &Painter, r: Rect) {
        let inner = named(p, r, text::SPECTROGRAM);
        // The frequencies stand beside the picture, so that nothing lies on it.
        let plot = inner.with_min_x(inner.left() + 42.0);
        p.rect_filled(plot, 0.0, colour::heat(0.0));
        if let Some(t) = &self.picture {
            // The texture is a ring; its oldest column comes first.
            let split = self.column as f32 / COLUMNS as f32;
            let x = plot.left() + plot.width() * (1.0 - split);
            let part = |x: std::ops::RangeInclusive<f32>, u: [f32; 2]| {
                let mut m = Mesh::with_texture(t.id());
                m.add_rect_with_uv(Rect::from_x_y_ranges(x, plot.y_range()), Rect::from_min_max(pos2(u[0], 0.0), pos2(u[1], 1.0)), Color32::WHITE);
                p.add(m);
            };
            part(plot.left()..=x, [split, 1.0]);
            part(x..=plot.right(), [0.0, split]);
        }
        // What was heard stays there, only dimmer.
        p.rect_filled(plot.expand(1.0), 0.0, colour::card().gamma_multiply(0.6 * self.down));
        for hz in [50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10_000.0] {
            let y = plot.bottom() - place(hz) * plot.height();
            // Where there is little room, only every tenfold has its number.
            let tenfold = [100.0, 1000.0, 10_000.0].contains(&hz);
            let numbered = tenfold || plot.height() > 135.0;
            p.hline(plot.left() - if numbered { 5.0 } else { 3.0 }..=plot.left() - 1.0, y, Stroke::new(1.0_f32, if tenfold { colour::quiet() } else { colour::line() }));
            if numbered {
                p.text(pos2(plot.left() - 8.0, y + 0.5), Align2::RIGHT_CENTER, label(hz), FontId::proportional(10.0), colour::quiet().gamma_multiply(if tenfold { 1.0 } else { 0.7 }));
            }
        }
    }

    /// Left against right, turned so that mono stands upright.
    pub fn stereo(&self, p: &Painter, r: Rect) {
        let plot = named(p, r, text::STEREO);
        let plot = plot.with_max_y(plot.bottom() - 12.0);
        // Room above for the M.
        let plot = plot.with_min_y(plot.top() + 4.0);
        let size = plot.width().min(plot.height()) * 0.5;
        let c = plot.center();
        let faint = Stroke::new(1.0_f32, colour::line());
        p.add(Shape::closed_line(vec![c + vec2(0.0, -size), c + vec2(size, 0.0), c + vec2(0.0, size), c + vec2(-size, 0.0)], faint));
        p.line_segment([c - vec2(0.0, size), c + vec2(0.0, size)], faint);
        // What is the same on both sides stands upright and what is opposite lies down. One side alone is halfway.
        let fainter = Stroke::new(1.0_f32, colour::line().gamma_multiply(0.5));
        let half = size * 0.5;
        for (from, to) in [(vec2(-size, 0.0), vec2(size, 0.0)), (vec2(-half, -half), vec2(half, half)), (vec2(half, -half), vec2(-half, half))] {
            p.line_segment([c + from, c + to], fainter);
        }
        let away = half + 8.0;
        for (name, at) in [("M", vec2(0.0, -size - 8.0)), ("L", vec2(-away, -away)), ("R", vec2(away, -away)), ("S", vec2(-size - 9.0, 0.0)), ("S", vec2(size + 9.0, 0.0))] {
            p.text(c + at + vec2(0.0, 0.8), Align2::CENTER_CENTER, name, FontId::proportional(11.0), colour::quiet());
        }
        let recent = &self.mix[HISTORY - 1536..];
        let peak = recent.iter().flatten().fold(0.25f32, |m, s| m.max(s.abs()));
        let at = |f: &[f32; 2]| c + vec2((f[1] - f[0]) * 0.5, -(f[0] + f[1]) * 0.5) / peak * size;
        // As in the spectrogram, what was heard stays there, only dimmer.
        let strong = 1.0 - 0.6 * self.down;
        if sand::on() {
            let mut g = sand::Grains::new(p, recent.len());
            let ink = colour::accent().gamma_multiply(0.8 * strong);
            recent.iter().for_each(|f| g.put(at(f), ink));
            g.done(p);
        } else {
            line::draw(p, recent.iter().map(at), &[Stroke::new(1.0_f32, colour::accent().gamma_multiply(0.45 * strong))]);
        }
        let bar = Rect::from_min_max(pos2(r.left() + 12.0, r.bottom() - 14.0), pos2(r.right() - 12.0, r.bottom() - 9.0));
        if lamp::on() {
            lamp::thread(p, bar, bar.left());
        } else {
            p.rect_filled(bar, 2.0, colour::well());
        }
        let x = bar.center().x + self.correlation.clamp(-1.0, 1.0) * bar.width() * 0.5;
        let (at, ink) = (pos2(x, bar.center().y), if self.correlation < 0.0 { colour::oklch(0.68, 0.2, 25.0) } else { colour::accent() }.gamma_multiply(strong));
        if glenz::on() {
            glenz::gem(p, at, vec2(5.5, 6.5), ink, ink);
        } else {
            p.circle_filled(at, 4.5, ink);
        }
    }
}

/// Says in the middle of `r` that the pictures are paused, and why. `strong` is how much of that is there, from 0 to 1.
pub fn paused(p: &Painter, r: Rect, strong: f32) {
    let mut p = p.clone();
    p.multiply_opacity(strong);
    let p = &p;
    const SIZES: [f32; 2] = [15.0, 12.5];
    let wide = |words: &str, size| p.layout_no_wrap(words.to_owned(), FontId::proportional(size), Color32::WHITE).size().x;
    // With little room it only says that. The display tells the rest.
    let both = r.height() > 66.0 && wide(text::VISUALS_WHY, SIZES[1]) + 44.0 < r.width();
    let (words, high) = if both { (text::VISUALS_WHY, 54.0) } else { (text::VISUALS, 28.0) };
    let box_ = Rect::from_center_size(r.center().round(), vec2(((wide(words, if both { SIZES[1] } else { SIZES[0] }) + 36.0) * 0.5).round() * 2.0, high));
    p.filled(box_, 8.0, colour::shade(0.25, 0.026));
    p.edged(box_.shrink(0.5), 8.0, Stroke::new(1.0_f32, colour::shade(0.4, 0.03)));
    let line = |y: f32, words: &str, size: f32, ink| widgets::level(p, pos2(box_.center().x, y), Align::Center, words, size, ink);
    if both {
        line(box_.top() + 18.5, text::VISUALS, SIZES[0], colour::text());
        line(box_.top() + 37.0, text::VISUALS_WHY, SIZES[1], colour::quiet());
    } else {
        line(box_.center().y, text::VISUALS, SIZES[0], colour::text());
    }
}

/// Something to draw a picture on, with its name above; and where the picture goes.
fn named(p: &Painter, r: Rect, name: &str) -> Rect {
    widgets::card(p, r);
    if theme::now() == Theme::A500 {
        theme::copper(p, r, true);
    }
    if lamp::on() {
        lamp::floor(p, r, lamp::glow(), 0.62 + 0.2 * lamp::beat(), 0.09);
    }
    name_of(p, r, name);
    Rect::from_min_max(r.min + vec2(11.0, 28.0), r.max - vec2(11.0, 11.0))
}

fn name_of(p: &Painter, r: Rect, name: &str) {
    p.text(pos2(r.right() - 12.0, r.top() + 8.0), Align2::RIGHT_TOP, name, FontId::proportional(12.0), colour::quiet());
}

fn push<T: Copy>(history: &mut [T], new: &[T]) {
    let new = &new[new.len().saturating_sub(history.len())..];
    history.copy_within(new.len().., 0);
    let at = history.len() - new.len();
    history[at..].copy_from_slice(new);
}

/// Where a frequency sits, 0..=1.
fn place(hz: f32) -> f32 {
    (hz / LOW).ln() / (HIGH / LOW).ln()
}

fn label(hz: f32) -> String {
    if hz >= 1000.0 { format!("{} kHz", hz / 1000.0) } else { format!("{hz} Hz") }
}

/// Two bands share a bar where one alone would be too thin to have a gap beside it.
fn each(plot: Rect) -> usize {
    if plot.width() / BANDS as f32 > 4.0 { 1 } else { 2 }
}

/// Where a band is in a line that goes from edge to edge, though a band is highest in its middle.
fn edged(i: usize) -> f32 {
    match i { 0 => 0.0, i if i == BANDS - 1 => BANDS as f32, i => i as f32 + 0.5 }
}

/// A soft line over all that stands out.
fn hill(bands: &[f32]) -> Vec<f32> {
    let near = |v: &[f32], i: usize, by: usize| i.saturating_sub(by)..(i + by + 1).min(v.len());
    let over: Vec<f32> = (0..bands.len()).map(|i| bands[near(bands, i, 1)].iter().copied().fold(f32::MIN, f32::max)).collect();
    (0..over.len()).map(|i| {
        let (sum, all) = near(&over, i, 2).map(|k| (over[k], 3.0 - i.abs_diff(k) as f32)).fold((0.0, 0.0), |(s, a), (v, w)| (s + v * w, a + w));
        sum / all
    }).collect()
}

fn grid(p: &Painter, plot: Rect, labels: bool) {
    for hz in [100.0, 1000.0, 10_000.0].into_iter().flat_map(|ten| (1..10).map(move |i| ten * i as f32)).filter(|hz| *hz < HIGH) {
        p.vline(plot.left() + place(hz) * plot.width(), plot.y_range(), Stroke::new(1.0_f32, colour::line().gamma_multiply(0.25)));
    }
    for hz in [50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10_000.0] {
        let x = plot.left() + place(hz) * plot.width();
        p.vline(x, plot.y_range(), Stroke::new(1.0_f32, colour::line().gamma_multiply(0.5)));
        // In a narrow picture only every other number fits.
        if labels && (plot.width() > 400.0 || [100.0, 1000.0, 5000.0].contains(&hz)) {
            p.text(pos2(x, plot.bottom() + 3.0), Align2::CENTER_TOP, label(hz), FontId::proportional(10.0), colour::quiet());
        }
    }
    for db in [-60.0, -40.0, -20.0] {
        let y = plot.bottom() - (db - FLOOR) / -FLOOR * plot.height();
        p.hline(plot.x_range(), y, Stroke::new(1.0_f32, colour::line().gamma_multiply(0.5)));
    }
}

/// Where in the history between `from` and `to` the sound is most like what was `drawn`.
fn alike(history: &[f32], drawn: &[f32], from: usize, to: usize) -> usize {
    // Every sixth point is enough to find it, first at every sixth place.
    const SOME: usize = 6;
    let drawn: Vec<f32> = drawn.iter().step_by(SOME).copied().collect();
    let best = |scores: &mut dyn Iterator<Item = (usize, f32)>| scores.max_by(|a, b| a.1.total_cmp(&b.1)).map(|b| b.0);
    let every: Vec<f32> = history[from..].iter().step_by(SOME).copied().collect();
    // Points of the picture are so many of these apart. Side by side they are compared much faster.
    let lanes: [Vec<f32>; STRIDE] = std::array::from_fn(|lane| every[lane..].iter().step_by(STRIDE).copied().collect());
    let coarse = best(&mut (0..(to - from).div_ceil(SOME)).map(|i| (from + i * SOME, product(&lanes[i % STRIDE][i / STRIDE..], &drawn)))).unwrap_or(from);
    let near = |at: usize| drawn.iter().enumerate().map(|(k, d)| history[at + k * SOME * STRIDE] * d).sum::<f32>();
    best(&mut (coarse.saturating_sub(SOME)..coarse + SOME).map(|at| (at, near(at)))).unwrap_or(coarse).min(to)
}

/// The sum of the products, for as long as `b` is.
fn product(a: &[f32], b: &[f32]) -> f32 {
    let (a, b) = (a[..b.len()].chunks_exact(8), b.chunks_exact(8));
    let rest: f32 = a.remainder().iter().zip(b.remainder()).map(|(a, b)| a * b).sum();
    let mut sums = [0.0f32; 8];
    for (a, b) in a.zip(b) {
        for ((s, a), b) in sums.iter_mut().zip(a).zip(b) {
            *s += a * b;
        }
    }
    sums.iter().sum::<f32>() + rest
}

/// Turns the two into their spectrum, as one complex signal. For pictures this is exact enough, and it is a good deal faster than the one
/// for the sound.
fn transform(re: &mut [f32; HISTORY], im: &mut [f32; HISTORY]) {
    static TURNS: LazyLock<Vec<[Vec<f32>; 2]>> = LazyLock::new(|| {
        let turn = |half: usize, part: fn(f64) -> f64| (0..half).map(|i| part(-TAU * i as f64 / (2 * half) as f64) as f32).collect();
        (2..HISTORY.ilog2()).map(|s| [turn(1 << s, f64::cos), turn(1 << s, f64::sin)]).collect()
    });
    for i in 0..HISTORY {
        let j = i.reverse_bits() >> (usize::BITS - HISTORY.ilog2());
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    // The first two steps at once, for they turn nothing by more than quarters.
    for (r, i) in re.as_chunks_mut::<4>().0.iter_mut().zip(im.as_chunks_mut::<4>().0) {
        let two = |[a, b, c, d]: [f32; 4]| [a + b, a - b, c + d, c - d];
        let ([a, b, c, d], [e, f, g, h]) = (two(*r), two(*i));
        (*r, *i) = ([a + c, b + h, a - c, b - h], [e + g, f - d, e - g, f + d]);
    }
    for [cos, sin] in &*TURNS {
        let half = cos.len();
        for (re, im) in re.chunks_exact_mut(2 * half).zip(im.chunks_exact_mut(2 * half)) {
            let ((a, c), (b, d)) = (re.split_at_mut(half), im.split_at_mut(half));
            let all = a.as_chunks_mut::<4>().0.iter_mut().zip(b.as_chunks_mut::<4>().0).zip(c.as_chunks_mut::<4>().0.iter_mut().zip(d.as_chunks_mut::<4>().0));
            for (((a, b), (c, d)), (cos, sin)) in all.zip(cos.as_chunks::<4>().0.iter().zip(sin.as_chunks::<4>().0)) {
                for k in 0..4 {
                    let (x, y) = (c[k] * cos[k] - d[k] * sin[k], c[k] * sin[k] + d[k] * cos[k]);
                    (a[k], b[k], c[k], d[k]) = (a[k] + x, b[k] + y, a[k] - x, b[k] - y);
                }
            }
        }
    }
}

fn edges(rate: f32) -> Vec<f32> {
    (0..=BANDS).map(|i| LOW * (HIGH / LOW).powf(i as f32 / BANDS as f32) * HISTORY as f32 / rate).collect()
}

/// Level in dB for each band, by the strongest bin in it.
fn spectrum(mix: &[[f32; 2]], edges: &[f32]) -> Vec<f32> {
    // It is needed about a hundred times a second.
    static SOFTLY: LazyLock<Vec<f32>> = LazyLock::new(|| (0..HISTORY).map(|i| (0.5 - 0.5 * (TAU * i as f64 / HISTORY as f64).cos()) as f32).collect());
    let n = HISTORY;
    // Left and right as one complex signal: one transform serves both.
    let (mut re, mut im) = ([0.0; HISTORY], [0.0; HISTORY]);
    for (([left, right], w), (re, im)) in mix.iter().zip(&*SOFTLY).zip(re.iter_mut().zip(&mut im)) {
        (*re, *im) = (left * w, right * w);
    }
    transform(&mut re, &mut im);
    let power = |k: usize| re[k] * re[k] + im[k] * im[k] + re[n - k] * re[n - k] + im[n - k] * im[n - k];
    edges.windows(2).map(|w| {
        let (lo, hi) = (w[0], w[1]);
        let most = if hi - lo < 2.0 {
            // Bands narrower than the bins: read between them.
            let at = (lo + hi) * 0.5;
            let k = (at as usize).max(1);
            power(k) + (power(k + 1) - power(k)) * at.fract()
        } else {
            (lo as usize..=(hi as usize).min(n / 2 - 1)).map(power).fold(0.0, f32::max)
        };
        // A full-scale sine in both channels reads 0 dB.
        10.0 * (most / (n as f32 / 4.0).powi(2) / 4.0 + 1e-12).log10()
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hill_lies_softly_over_what_stands_out() {
        let mut bands = vec![-60.0; BANDS];
        bands[40] = -20.0;
        let h = hill(&bands);
        assert!(h.len() == BANDS && (h[0], h[BANDS - 1]) == (-60.0, -60.0));
        assert!(h[40] > -30.0 && h.windows(2).all(|w| (w[1] - w[0]).abs() < 20.0), "{:?}", &h[34..47]);
    }

    /// A sound with a little of everything in it.
    fn sound(i: usize) -> f32 {
        let t = i as f32 / 48_000.0;
        (t * 700.0).sin() * 0.5 + (t * 9000.0).sin() * 0.1 + if i / 900 % 2 == 0 { 0.2 } else { -0.2 }
    }

    #[test]
    fn a_picture_begins_where_it_is_like_the_last_one() {
        let mut dice = 1u32;
        let history: Vec<f32> = (0..HISTORY).map(|i| {
            dice = dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            sound(i) + (dice >> 20) as f32 / 8192.0
        }).collect();
        let (from, to) = (4831, 7231);
        for place in [5000, 5003, 6100, 7229] {
            let drawn: Vec<f32> = (0..POINTS).map(|k| history[place + k * STRIDE]).collect();
            // The same without anything that makes it fast.
            let score = |at: usize| (0..POINTS).step_by(6).map(|k| history[at + k * STRIDE] * drawn[k]).sum::<f32>();
            let best = |places: &mut dyn Iterator<Item = usize>| places.max_by(|a, b| score(*a).total_cmp(&score(*b))).unwrap();
            let coarse = best(&mut (from..to).step_by(6));
            assert_eq!(alike(&history, &drawn, from, to), best(&mut (coarse - 6..coarse + 6)).min(to));
        }
    }

    #[test]
    fn a_tone_stands_in_its_band_as_loud_as_it_is() {
        // A tenth of full strength on both sides, in the middle of a bin.
        let hz = 48_000.0 * 171.0 / HISTORY as f64;
        let tone: Vec<[f32; 2]> = (0..HISTORY).map(|i| [(i as f64 * TAU * hz / 48_000.0).sin() as f32 * 0.1; 2]).collect();
        let s = spectrum(&tone, &edges(48_000.0));
        let at = (place(hz as f32) * BANDS as f32) as usize;
        assert!((s[at] + 20.0).abs() < 0.3, "{}", s[at]);
        assert!(s.iter().enumerate().all(|(i, db)| i.abs_diff(at) < 3 || *db < -90.0), "{s:?}");
    }
}
