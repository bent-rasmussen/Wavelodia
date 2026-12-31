//! Colours picked in OKLCH, so equal steps look equal. What they are depends on the theme.
use super::theme::{self, Theme};
use eframe::egui::Color32;
use std::cell::RefCell;
use wavelodia::engine::Mode;

/// Lightness 0..=1, chroma about 0..=0.3, hue in degrees.
pub fn oklch(l: f32, c: f32, h: f32) -> Color32 {
    // The same few are asked for hundreds of times in every picture of the window, and take long to work out.
    thread_local!(static KNOWN: RefCell<[([f32; 3], Color32); 256]> = const { RefCell::new([([0.0; 3], Color32::BLACK); 256]) });
    let mixed = [l, c, h].iter().fold(0u32, |m, v| (m ^ v.to_bits()).wrapping_mul(0x9e37_79b1).rotate_left(15));
    KNOWN.with_borrow_mut(|known| {
        let (of, ink) = &mut known[mixed as usize % 256];
        if *of != [l, c, h] {
            let [r, g, b] = crate::oklch::rgb(l, c, h);
            (*of, *ink) = ([l, c, h], Color32::from_rgb(r, g, b));
        }
        *ink
    })
}

/// The first is for all that is dark, and the second for the light case of the A500.
fn either(dark: [f32; 3], case: [f32; 3]) -> Color32 {
    let [l, c, h] = if theme::case() { case } else { dark };
    oklch(l, c, h)
}

/// A shade of the ground, for all that is a little nearer or farther than it. `l` is how light it is where the ground is dark; on a light
/// one it is as much darker.
pub fn shade(l: f32, c: f32) -> Color32 {
    either([l, c, 275.0], [(0.93 - 1.1 * (l - 0.2)).clamp(0.3, 0.96), 0.03, 86.0])
}

/// The same with a tinge of the accent, for what is chosen.
pub fn lit(l: f32, c: f32) -> Color32 { either([l, c, 72.0], [0.87, 0.055, 45.0]) }

pub fn background() -> Color32 { either([0.17, 0.018, 275.0], [0.815, 0.03, 86.0]) }
pub fn panel() -> Color32 { either([0.215, 0.022, 275.0], [0.88, 0.026, 88.0]) }
/// What lies on the background, a little nearer. On the A500 it is glass, and darker than the ground of other themes.
pub fn card() -> Color32 {
    if theme::now() == Theme::A500 && !theme::case() { oklch(0.13, 0.012, 250.0) } else { either([0.2, 0.021, 275.0], [0.92, 0.02, 90.0]) }
}
/// What the songs are listed on.
pub fn list() -> Color32 { either([0.215, 0.022, 275.0], [0.905, 0.022, 89.0]) }
/// The plate around a setting.
pub fn setting(near: bool) -> Color32 {
    either([if near { 0.265 } else { 0.245 }, 0.026, 270.0], [if near { 0.95 } else { 0.92 }, 0.02, 90.0])
}
/// The top of a window, and where it ends below.
pub fn band() -> [Color32; 2] { [either([0.29, 0.024, 275.0], [0.905, 0.024, 88.0]), either([0.215, 0.022, 275.0], [0.88, 0.026, 88.0])] }
/// The plate that the filters lie on.
pub fn sieve() -> Color32 { either([0.18, 0.02, 275.0], [0.85, 0.028, 87.0]) }
/// The plate behind a message.
pub fn message() -> Color32 { either([0.3, 0.05, 72.0], [0.955, 0.018, 90.0]) }
/// Where something moves in, and what lights up in it.
pub fn well() -> Color32 { either([0.135, 0.016, 275.0], [0.4, 0.025, 72.0]) }
/// What one writes on.
pub fn field() -> Color32 { either([0.135, 0.016, 275.0], [0.95, 0.016, 90.0]) }
/// The face of a button.
pub fn face() -> Color32 { either([0.255, 0.025, 275.0], [0.93, 0.02, 90.0]) }
/// What a knob has not reached yet.
pub fn track() -> Color32 { either([0.295, 0.026, 275.0], [0.75, 0.03, 84.0]) }
pub fn line() -> Color32 { either([0.31, 0.025, 275.0], [0.7, 0.035, 82.0]) }
pub fn text() -> Color32 { either([0.93, 0.012, 85.0], [0.3, 0.02, 70.0]) }
pub fn quiet() -> Color32 { either([0.68, 0.02, 275.0], [0.43, 0.025, 72.0]) }
pub fn accent() -> Color32 { either([0.8, 0.145, 72.0], [0.51, 0.195, 28.0]) }
/// Knobs for what makes a sound softer and wider, and for what gives it force.
pub fn soft() -> Color32 { either([0.7, 0.125, 285.0], [0.52, 0.13, 262.0]) }
pub fn force() -> Color32 { either([0.7, 0.14, 2.0], [0.64, 0.16, 52.0]) }
/// Where one goes back to in a song.
pub fn warm() -> Color32 { either([0.7, 0.19, 8.0], [0.66, 0.16, 55.0]) }

/// The three ways to hear a song, where they are held against each other. They can be told apart by those who see colours differently.
pub fn mode(m: Mode) -> Color32 {
    match m {
        Mode::Original => either([0.62, 0.14, 275.0], [0.5, 0.14, 275.0]),
        Mode::Clean => either([0.66, 0.11, 190.0], [0.5, 0.09, 190.0]),
        Mode::Enhanced => accent(),
    }
}

/// Each voice has its own hue.
pub fn voice(i: usize, of: usize) -> Color32 {
    let hue = 72.0 + 360.0 * i as f32 / of.max(1) as f32;
    either([0.8, 0.13, hue], [0.5, 0.13, hue])
}

/// From the deepest to the highest tone.
pub fn pitch(t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    oklch(0.64 + 0.14 * t, 0.17 - 0.03 * t, 350.0 + 80.0 * t)
}

/// From silence to full strength.
pub fn heat(t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    oklch(0.135 + 0.83 * t, 0.016 + 0.17 * (t * 1.15).min(1.0) * (1.0 - (t - 0.75).max(0.0) * 2.6), 285.0 + 150.0 * t)
}
