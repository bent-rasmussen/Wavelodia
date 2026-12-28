//! Pictures of the sound.
use super::{colour, text, widgets};
use eframe::egui::{Align2, Color32, ColorImage, FontId, Mesh, Painter, Pos2, Rect, Shape, Stroke, TextureHandle, TextureOptions, Ui, pos2, vec2};
use wavelodia::engine::dsp::fft;
use wavelodia::Audible;
use wavelodia::live::Shown;

const HISTORY: usize = 8192;
const LOW: f32 = 30.0;
const HIGH: f32 = 20_000.0;
const BANDS: usize = 120;
const FLOOR: f32 = -84.0;
const COLUMNS: usize = 640;
const ROWS: usize = 220;

struct Trace {
    history: Vec<f32>,
    /// What was drawn last, to line the next picture up with.
    drawn: Vec<f32>,
    level: f32,
    peak: f32,
    /// Scale of the picture; follows the level slowly.
    zoom: f32,
    /// Held level that is not sound; pulled out of the picture.
    dc: f32,
    /// It has been heard.
    sounds: bool,
}

pub struct Scopes {
    voices: Vec<Trace>,
    mix: Vec<[f32; 2]>,
    rate: f32,
    bands: Vec<f32>,
    peaks: Vec<f32>,
    pending: usize,
    picture: Option<TextureHandle>,
    column: usize,
    correlation: f32,
    sides: bool,
}

/// Points across a voice's picture, two samples apart.
const POINTS: usize = 480;
const STRIDE: usize = 2;

/// Whether there is only little room for a voice.
pub fn tight(r: Rect) -> bool {
    r.width() < 130.0 || r.height() < 70.0
}

impl Scopes {
    /// `sides` when the two are left and right, and not two voices.
    pub fn new(voices: usize, rate: u32, sides: bool) -> Self {
        Self {
            voices: (0..voices).map(|_| Trace { history: vec![0.0; HISTORY], drawn: vec![0.0; POINTS], level: 0.0, peak: 0.0, zoom: 1.0, dc: 0.0, sounds: false }).collect(),
            mix: vec![[0.0; 2]; HISTORY],
            rate: rate as f32,
            bands: vec![FLOOR; BANDS],
            peaks: vec![FLOOR; BANDS],
            pending: 0,
            picture: None,
            column: 0,
            correlation: 1.0,
            sides,
        }
    }

    pub fn feed(&mut self, ui: &Ui, shown: Vec<Shown>) {
        let dt = ui.input(|i| i.stable_dt).min(0.1);
        for t in &mut self.voices {
            t.level *= (-dt * 9.0).exp();
            t.peak = (t.peak - dt * 0.35).max(0.0);
        }
        for p in self.peaks.iter_mut() {
            *p = (*p - dt * 14.0).max(FLOOR);
        }
        for b in self.bands.iter_mut() {
            *b = (*b - dt * 70.0).max(FLOOR);
        }
        let picture = self.picture.get_or_insert_with(|| ui.ctx().load_texture("spectrogram", ColorImage::new([COLUMNS, ROWS], colour::heat(0.0)), TextureOptions::LINEAR));
        for s in shown {
            let speed = std::f32::consts::TAU * 2.5 / self.rate;
            for (t, v) in self.voices.iter_mut().zip(s.voices) {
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
            if self.pending >= 512 {
                self.pending = 0;
                let db = spectrum(&self.mix, self.rate);
                for ((b, p), new) in self.bands.iter_mut().zip(&mut self.peaks).zip(&db) {
                    *b = b.max(*new);
                    *p = p.max(*new);
                }
                let mut column = ColorImage::new([1, ROWS], Color32::BLACK);
                for (y, c) in column.pixels.iter_mut().enumerate() {
                    let at = (1.0 - (y as f32 + 0.5) / ROWS as f32) * (BANDS - 1) as f32;
                    let (i, f) = (at as usize, at.fract());
                    let v = db[i] + (db[(i + 1).min(BANDS - 1)] - db[i]) * f;
                    *c = colour::heat((v - FLOOR) / (-12.0 - FLOOR));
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
        self.correlation += (lr / (ll * rr).sqrt() - self.correlation) * (dt * 6.0).min(1.0);
    }

    /// Those that are shown: the ones that the song uses, and any that is heard all the same. Of a silent song all are.
    pub fn shown(&self, used: Audible) -> Vec<usize> {
        let shown: Vec<usize> = (0..self.voices.len()).filter(|v| used.has(*v) || self.voices[*v].sounds).collect();
        if shown.is_empty() { (0..self.voices.len()).collect() } else { shown }
    }

    /// `at` is its place among those that are shown, and how many there are.
    pub fn voice(&mut self, p: &Painter, r: Rect, i: usize, at: (usize, usize), heard: bool) {
        let of = self.voices.len();
        let t = &mut self.voices[i];
        let hue = colour::voice(at.0, at.1).gamma_multiply(if heard { 1.0 } else { 0.28 });
        widgets::card(p, r);
        let tight = tight(r);
        let (side, right, edge) = if tight { (7.0, 14.0, 5.0) } else { (12.0, 28.0, 10.0) };
        // Its name stands above the picture, unless there are so many that there is no room for that.
        let head = if r.height() < 44.0 { edge } else if tight { 17.0 } else { 27.0 };
        let picture = Rect::from_min_max(r.min + vec2(side, head), r.max - vec2(right, edge));
        for (part, strong) in [(0.0, 0.45), (0.25, 0.3), (0.5, 1.0), (0.75, 0.3), (1.0, 0.45)] {
            if part == 0.5 || picture.height() > 40.0 {
                p.hline(picture.x_range(), picture.top() + picture.height() * part, Stroke::new(1.0_f32, colour::line().gamma_multiply(strong)));
            }
        }

        // Start where the picture changes least from the last one: a steady tone stands still.
        let width = POINTS * STRIDE;
        let slack = HISTORY - width - 1;
        let from = slack - 2400.min(slack);
        let score = |at: usize| (0..POINTS).step_by(6).map(|k| t.history[at + k * STRIDE] * t.drawn[k]).sum::<f32>();
        let coarse = (from..slack).step_by(6).max_by(|a, b| score(*a).total_cmp(&score(*b))).unwrap_or(from);
        let best = (coarse.saturating_sub(6)..coarse + 6).max_by(|a, b| score(*a).total_cmp(&score(*b))).unwrap_or(coarse).min(slack);
        let quiet = t.drawn.iter().all(|v| v.abs() < 1e-4);
        // Nothing to line up with yet: begin at a rise through zero.
        let best = if quiet { (from..slack).find(|&k| t.history[k] <= 0.0 && t.history[k + 1] > 0.0).unwrap_or(from) } else { best };
        for (k, d) in t.drawn.iter_mut().enumerate() {
            *d = *d * 0.35 + t.history[best + k * STRIDE] * 0.65;
        }

        let peak = t.history[best..best + width].iter().fold(0.02f32, |m, s| m.max(s.abs()));
        let wanted = 0.88 / peak.max(0.18);
        t.zoom = if wanted < t.zoom { wanted } else { t.zoom + (wanted - t.zoom) * 0.05 };
        let y = |v: f32| picture.center().y - (v * t.zoom).clamp(-1.0, 1.0) * picture.height() * 0.5;
        let points: Vec<Pos2> = (0..POINTS).map(|k| pos2(picture.left() + picture.width() * k as f32 / (POINTS - 1) as f32, y(t.history[best + k * STRIDE]))).collect();
        p.add(Shape::line(points.clone(), Stroke::new(4.0_f32, hue.gamma_multiply(0.13))));
        p.add(Shape::line(points, Stroke::new(1.5_f32, hue)));

        let bar = Rect::from_min_max(pos2(picture.right() + right - if tight { 8.0 } else { 17.0 }, picture.top()), pos2(picture.right() + right - if tight { 5.0 } else { 11.0 }, picture.bottom()));
        p.rect_filled(bar, 2.0, colour::well());
        // The meter shows the last 48 dB.
        let height = |v: f32| ((20.0 * v.max(1e-5).log10() + 48.0) / 48.0).clamp(0.0, 1.0) * bar.height();
        p.rect_filled(Rect::from_min_max(pos2(bar.left(), bar.bottom() - height(t.level)), bar.max), 2.0, hue);
        let top = bar.bottom() - height(t.peak);
        if t.peak > 0.005 {
            p.hline(bar.x_range(), top, Stroke::new(1.5_f32, colour::text()));
        }
        let (at, size) = if tight { (vec2(7.0, 4.0), 10.0) } else { (vec2(12.0, 8.0), 13.0) };
        let name = if self.sides && of == 2 { text::BOTH[i].to_owned() } else if r.height() < 44.0 { format!("{}", i + 1) } else { format!("{} {}", text::CHANNEL, i + 1) };
        p.text(r.min + at, Align2::LEFT_TOP, name, FontId::proportional(size), hue);
    }

    pub fn spectrum(&self, p: &Painter, r: Rect) {
        let inner = named(p, r, text::SPECTRUM);
        let plot = Rect::from_min_max(inner.min, inner.max - vec2(0.0, 14.0));
        grid(p, plot, true);
        let w = plot.width() / BANDS as f32;
        let space = if w > 5.0 { 0.5 } else { 0.0 };
        let height = |db: f32| ((db - FLOOR) / -FLOOR).clamp(0.0, 1.0) * plot.height();
        for (i, (b, peak)) in self.bands.iter().zip(&self.peaks).enumerate() {
            let x = plot.left() + i as f32 * w;
            let top = plot.bottom() - height(*b);
            if *b > FLOOR + 0.5 {
                let mut m = Mesh::default();
                let bar = Rect::from_min_max(pos2(x + space, top), pos2(x + w - space, plot.bottom()));
                let (hi, lo) = (colour::heat(0.35 + 0.6 * (*b - FLOOR) / -FLOOR), colour::heat(0.3));
                m.colored_vertex(bar.left_top(), hi);
                m.colored_vertex(bar.right_top(), hi);
                m.colored_vertex(bar.right_bottom(), lo);
                m.colored_vertex(bar.left_bottom(), lo);
                m.add_triangle(0, 1, 2);
                m.add_triangle(0, 2, 3);
                p.add(m);
            }
            if *peak > FLOOR + 1.0 {
                p.hline(x + space..=x + w - space, plot.bottom() - height(*peak), Stroke::new(1.0_f32, colour::quiet()));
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
        let points: Vec<Pos2> = recent.iter().map(at).collect();
        p.add(Shape::line(points, Stroke::new(1.0_f32, colour::accent().gamma_multiply(0.45))));
        let bar = Rect::from_min_max(pos2(r.left() + 12.0, r.bottom() - 14.0), pos2(r.right() - 12.0, r.bottom() - 9.0));
        p.rect_filled(bar, 2.0, colour::well());
        let x = bar.center().x + self.correlation.clamp(-1.0, 1.0) * bar.width() * 0.5;
        p.circle_filled(pos2(x, bar.center().y), 4.5, if self.correlation < 0.0 { colour::oklch(0.68, 0.2, 25.0) } else { colour::accent() });
    }
}

/// Something to draw a picture on, with its name above; and where the picture goes.
fn named(p: &Painter, r: Rect, name: &str) -> Rect {
    widgets::card(p, r);
    p.text(pos2(r.right() - 12.0, r.top() + 8.0), Align2::RIGHT_TOP, name, FontId::proportional(12.0), colour::quiet());
    Rect::from_min_max(r.min + vec2(11.0, 28.0), r.max - vec2(11.0, 11.0))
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

fn grid(p: &Painter, plot: Rect, labels: bool) {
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

/// Level in dB for each band, by the strongest bin in it.
fn spectrum(mix: &[[f32; 2]], rate: f32) -> Vec<f32> {
    let n = HISTORY;
    let mut a: Vec<(f64, f64)> = mix.iter().enumerate().map(|(i, f)| {
        let w = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n as f64).cos();
        // Left and right as one complex signal: one transform serves both.
        (f64::from(f[0]) * w, f64::from(f[1]) * w)
    }).collect();
    fft(&mut a, false);
    let power = |k: usize| {
        let (p, q) = (a[k], a[n - k]);
        (p.0 * p.0 + p.1 * p.1 + q.0 * q.0 + q.1 * q.1) as f32
    };
    let bin = |x: f32| LOW * (HIGH / LOW).powf(x) * n as f32 / rate;
    (0..BANDS).map(|i| {
        let (lo, hi) = (bin(i as f32 / BANDS as f32), bin((i + 1) as f32 / BANDS as f32));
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
