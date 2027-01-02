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

/// The first is for the usual theme and for the glass of the A500, the second for its light case, and the others for Glenz, Giza,
/// Sandstone and Nexus.
fn pick([usual, case, glenz, sand, stone, lamp, day]: [[f32; 3]; 7]) -> Color32 {
    let [l, c, h] = match theme::now() {
        Theme::Glenz => glenz,
        Theme::Sand if theme::day() => day,
        Theme::Sand => sand,
        Theme::Stone => stone,
        Theme::Lamp => lamp,
        Theme::A500 if theme::case() => case,
        _ => usual,
    };
    oklch(l, c, h)
}

/// A shade of the ground, for all that is a little nearer or farther than it. `l` is how light it is where the ground is dark; on a light
/// one it is as much darker.
pub fn shade(l: f32, c: f32) -> Color32 {
    pick([[l, c, 275.0], [(0.93 - 1.1 * (l - 0.2)).clamp(0.3, 0.96), 0.03, 86.0], [l * 0.98, (0.3 * l).min(0.11), 266.0], [l * 0.94, 0.026, 265.0], [(0.905 - 0.6 * (l - 0.2)).clamp(0.3, 0.95), 0.022, 78.0], [l - 0.045, 0.014, 288.0], [if l < 0.35 { 0.99 - 0.35 * (l - 0.2) } else { 0.9375 - 1.1 * (l - 0.35) }.clamp(0.3, 0.99), 0.012, 240.0]])
}

/// The same with a tinge of the accent, for what is chosen.
pub fn lit(l: f32, c: f32) -> Color32 {
    pick([[l, c, 72.0], [0.87, 0.055, 45.0], if l < 0.2 { [l, 0.045, 268.0] } else { [l + 0.05, 0.13, 264.0] }, if l < 0.2 { [l, 0.021, 264.0] } else { [l - 0.04, 0.035, 82.0] }, [0.845, 0.045, 62.0], if l < 0.2 { [l * 0.65, 0.009, 290.0] } else { [l - 0.07, 0.022, 58.0] }, if l < 0.2 { [0.935, 0.014, 240.0] } else { [0.9, 0.055, 86.0] }])
}

pub fn background() -> Color32 { pick([[0.17, 0.018, 275.0], [0.815, 0.03, 86.0], [0.15, 0.05, 268.0], [0.155, 0.022, 264.0], [0.888, 0.021, 80.0], [0.137, 0.012, 288.0], [0.945, 0.013, 238.0]]) }
pub fn panel() -> Color32 { pick([[0.215, 0.022, 275.0], [0.88, 0.026, 88.0], [0.18, 0.055, 268.0], [0.18, 0.024, 264.0], [0.892, 0.02, 81.0], [0.137, 0.012, 288.0], [0.953, 0.012, 238.0]]) }
/// What lies on the background, a little nearer. On the A500 it is glass, and darker than the ground of other themes.
pub fn card() -> Color32 {
    if theme::now() == Theme::A500 && !theme::case() { oklch(0.13, 0.012, 250.0) } else { pick([[0.2, 0.021, 275.0], [0.92, 0.02, 90.0], [0.175, 0.056, 267.0], [0.135, 0.022, 264.0], [0.918, 0.016, 84.0], [0.106, 0.01, 290.0], [0.961, 0.01, 236.0]]) }
}
/// What the songs are listed on.
pub fn list() -> Color32 { pick([[0.215, 0.022, 275.0], [0.905, 0.022, 89.0], [0.18, 0.055, 268.0], [0.18, 0.024, 264.0], [0.895, 0.02, 81.0], [0.122, 0.011, 289.0], [0.953, 0.012, 238.0]]) }
/// The plate around a setting.
pub fn setting(near: bool) -> Color32 {
    pick([[if near { 0.265 } else { 0.245 }, 0.026, 270.0], [if near { 0.95 } else { 0.92 }, 0.02, 90.0], [if near { 0.265 } else { 0.235 }, 0.07, 266.0], [if near { 0.245 } else { 0.225 }, 0.026, 265.0], [if near { 0.935 } else { 0.915 }, 0.017, 84.0], [if near { 0.215 } else { 0.185 }, 0.014, 288.0], [if near { 0.99 } else { 0.972 }, 0.006, 240.0]])
}
/// The top of a window, and where it ends below.
pub fn band() -> [Color32; 2] {
    [pick([[0.29, 0.024, 275.0], [0.905, 0.024, 88.0], [0.2, 0.07, 268.0], [0.225, 0.03, 266.0], [0.92, 0.018, 84.0], [0.185, 0.018, 282.0], [0.9, 0.036, 239.0]]), pick([[0.215, 0.022, 275.0], [0.88, 0.026, 88.0], [0.2, 0.07, 268.0], [0.18, 0.025, 265.0], [0.905, 0.019, 82.0], [0.14, 0.013, 288.0], [0.94, 0.014, 238.0]])]
}
/// The plate that the filters lie on.
pub fn sieve() -> Color32 { pick([[0.18, 0.02, 275.0], [0.85, 0.028, 87.0], [0.145, 0.05, 268.0], [0.15, 0.022, 264.0], [0.865, 0.023, 79.0], [0.11, 0.01, 290.0], [0.932, 0.014, 238.0]]) }
/// The plate behind a message.
pub fn message() -> Color32 { pick([[0.3, 0.05, 72.0], [0.955, 0.018, 90.0], [0.3, 0.12, 275.0], [0.3, 0.045, 80.0], [0.95, 0.018, 86.0], [0.24, 0.035, 55.0], [0.94, 0.045, 88.0]]) }
/// Where something moves in, and what lights up in it.
pub fn well() -> Color32 { pick([[0.135, 0.016, 275.0], [0.4, 0.025, 72.0], [0.11, 0.04, 268.0], [0.11, 0.02, 264.0], [0.8, 0.03, 74.0], [0.078, 0.009, 290.0], [0.865, 0.017, 242.0]]) }
/// What one writes on.
pub fn field() -> Color32 { pick([[0.135, 0.016, 275.0], [0.95, 0.016, 90.0], [0.12, 0.045, 268.0], [0.11, 0.02, 264.0], [0.93, 0.015, 84.0], [0.085, 0.009, 290.0], [0.972, 0.008, 238.0]]) }
/// The face of a button.
pub fn face() -> Color32 { pick([[0.255, 0.025, 275.0], [0.93, 0.02, 90.0], [0.24, 0.075, 266.0], [0.235, 0.027, 265.0], [0.915, 0.02, 81.0], [0.19, 0.014, 288.0], [0.975, 0.007, 238.0]]) }
/// What a knob has not reached yet.
pub fn track() -> Color32 { pick([[0.295, 0.026, 275.0], [0.75, 0.03, 84.0], [0.3, 0.07, 265.0], [0.27, 0.024, 264.0], [0.78, 0.03, 72.0], [0.25, 0.015, 288.0], [0.85, 0.02, 242.0]]) }
pub fn line() -> Color32 { pick([[0.31, 0.025, 275.0], [0.7, 0.035, 82.0], [0.4, 0.1, 262.0], [0.255, 0.026, 264.0], [0.76, 0.03, 72.0], [0.235, 0.015, 288.0], [0.89, 0.017, 240.0]]) }
pub fn text() -> Color32 { pick([[0.93, 0.012, 85.0], [0.3, 0.02, 70.0], [0.96, 0.012, 230.0], [0.92, 0.018, 85.0], [0.31, 0.03, 50.0], [0.92, 0.016, 75.0], [0.29, 0.03, 262.0]]) }
pub fn quiet() -> Color32 { pick([[0.68, 0.02, 275.0], [0.43, 0.025, 72.0], [0.76, 0.05, 250.0], [0.67, 0.025, 265.0], [0.455, 0.033, 58.0], [0.665, 0.018, 290.0], [0.49, 0.03, 258.0]]) }
pub fn accent() -> Color32 { pick([[0.8, 0.145, 72.0], [0.51, 0.195, 28.0], [0.86, 0.12, 210.0], [0.86, 0.075, 82.0], [0.5, 0.125, 38.0], [0.8, 0.1, 58.0], [0.55, 0.108, 68.0]]) }
/// Knobs for what makes a sound softer and wider, and for what gives it force.
pub fn soft() -> Color32 { pick([[0.7, 0.125, 285.0], [0.52, 0.13, 262.0], [0.72, 0.14, 290.0], [0.75, 0.075, 255.0], [0.5, 0.085, 262.0], [0.68, 0.06, 305.0], [0.5, 0.1, 258.0]]) }
pub fn force() -> Color32 { pick([[0.7, 0.14, 2.0], [0.64, 0.16, 52.0], [0.7, 0.2, 335.0], [0.72, 0.1, 45.0], [0.58, 0.1, 62.0], [0.66, 0.1, 25.0], [0.58, 0.14, 42.0]]) }
/// Where one goes back to in a song.
pub fn warm() -> Color32 { pick([[0.7, 0.19, 8.0], [0.66, 0.16, 55.0], [0.7, 0.2, 335.0], [0.86, 0.07, 82.0], [0.6, 0.13, 45.0], [0.68, 0.06, 305.0], [0.58, 0.11, 68.0]]) }

/// The three ways to hear a song, where they are held against each other. They can be told apart by those who see colours differently.
pub fn mode(m: Mode) -> Color32 {
    match m {
        Mode::Original => pick([[0.62, 0.14, 275.0], [0.5, 0.14, 275.0], [0.62, 0.17, 270.0], [0.68, 0.09, 270.0], [0.47, 0.09, 268.0], [0.6, 0.07, 295.0], [0.5, 0.11, 272.0]]),
        Mode::Clean => pick([[0.66, 0.11, 190.0], [0.5, 0.09, 190.0], [0.88, 0.1, 200.0], [0.74, 0.07, 180.0], [0.49, 0.075, 190.0], [0.68, 0.045, 235.0], [0.49, 0.08, 185.0]]),
        Mode::Enhanced => pick([[0.8, 0.145, 72.0], [0.51, 0.195, 28.0], [0.74, 0.18, 335.0], [0.86, 0.075, 82.0], [0.5, 0.125, 38.0], [0.8, 0.1, 58.0], [0.55, 0.108, 68.0]]),
    }
}

/// Each voice has its own hue. In Glenz they go from cyan over blue to pink. In Giza four of them are sand, embers, leaves and sky.
pub fn voice(i: usize, of: usize) -> Color32 {
    let hue = 72.0 + 360.0 * i as f32 / of.max(1) as f32;
    let sand = if of <= 4 { [82.0, 42.0, 170.0, 255.0][i % 4] } else { hue + 10.0 };
    let day = if of <= 4 { [68.0, 38.0, 170.0, 255.0][i % 4] } else { hue };
    // On the light stone they are dark, and those four are clay, moss, slate and plum.
    let stone = if of <= 4 { [[0.52, 0.125, 40.0], [0.47, 0.075, 190.0], [0.47, 0.08, 262.0], [0.5, 0.1, 350.0]][i % 4] } else { [0.5, 0.1, hue + 330.0] };
    let lamp = if of <= 4 { [[0.88, 0.045, 78.0], [0.76, 0.095, 45.0], [0.72, 0.07, 310.0], [0.77, 0.05, 235.0]][i % 4] } else { [0.78, 0.07, hue] };
    pick([[0.8, 0.13, hue], [0.5, 0.13, hue], [0.8, 0.13, 200.0 + 145.0 * i as f32 / of.max(2).saturating_sub(1) as f32], [0.8, 0.085, sand], stone, lamp, [0.56, 0.11, day]])
}

/// From the deepest to the highest tone.
pub fn pitch(t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    oklch(0.64 + 0.14 * t, 0.17 - 0.03 * t, 350.0 + 80.0 * t)
}

/// From silence to full strength.
pub fn heat(t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    if theme::now() == Theme::Glenz {
        return oklch(0.13 + 0.84 * t, 0.045 + 0.15 * (t * 1.3).min(1.0) * (1.0 - (t - 0.7).max(0.0) * 2.6), 292.0 - 84.0 * t);
    }
    if theme::now() == Theme::Sand && theme::day() {
        // The haze where there is nothing, and wet sand where it is loud.
        return oklch(0.965 - 0.6 * t, 0.008 + 0.12 * (t * 1.6).min(1.0) * (1.0 - (t - 0.7).max(0.0) * 1.3), 84.0 - 36.0 * t);
    }
    if theme::now() == Theme::Sand {
        // Out of the dark blue of the night, over embers, to light sand.
        return oklch(0.115 + 0.85 * t, 0.02 + 0.1 * (t * 1.6).min(1.0) * (1.0 - (t - 0.6).max(0.0) * 1.9), if t < 0.12 { 264.0 + 1050.0 * t } else { 30.0 + 58.0 * (t - 0.12) });
    }
    if theme::now() == Theme::Stone {
        // The stone where there is nothing, and burnt clay where it is loud.
        return oklch(0.9 - 0.6 * t, 0.018 + 0.125 * (t * 1.5).min(1.0) * (1.0 - (t - 0.7).max(0.0) * 1.6), 78.0 - 44.0 * t);
    }
    if theme::now() == Theme::Lamp {
        // Dim violet in the dark, and the colour of the lamp where it is loud.
        return oklch(0.106 + 0.86 * t, 0.01 + 0.075 * (t * 2.0).min(1.0) * (1.0 - (t - 0.65).max(0.0) * 1.6), 290.0 + 145.0 * t);
    }
    oklch(0.135 + 0.83 * t, 0.016 + 0.17 * (t * 1.15).min(1.0) * (1.0 - (t - 0.75).max(0.0) * 2.6), 285.0 + 150.0 * t)
}
