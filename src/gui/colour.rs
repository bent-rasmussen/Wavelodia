//! Colours picked in OKLCH, so equal steps look equal.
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

pub fn background() -> Color32 { oklch(0.17, 0.018, 275.0) }
pub fn panel() -> Color32 { oklch(0.215, 0.022, 275.0) }
/// What lies on the background, a little nearer.
pub fn card() -> Color32 { oklch(0.2, 0.021, 275.0) }
pub fn well() -> Color32 { oklch(0.135, 0.016, 275.0) }
pub fn line() -> Color32 { oklch(0.31, 0.025, 275.0) }
pub fn text() -> Color32 { oklch(0.93, 0.012, 85.0) }
pub fn quiet() -> Color32 { oklch(0.68, 0.02, 275.0) }
pub fn accent() -> Color32 { oklch(0.8, 0.145, 72.0) }
/// Knobs for what makes a sound softer and wider, and for what gives it force.
pub fn soft() -> Color32 { oklch(0.7, 0.125, 285.0) }
pub fn force() -> Color32 { oklch(0.7, 0.14, 2.0) }
/// Where one goes back to in a song.
pub fn warm() -> Color32 { oklch(0.7, 0.19, 8.0) }

/// The three ways to hear a song, where they are held against each other. They can be told apart by those who see colours differently.
pub fn mode(m: Mode) -> Color32 {
    match m {
        Mode::Original => oklch(0.62, 0.14, 275.0),
        Mode::Clean => oklch(0.66, 0.11, 190.0),
        Mode::Enhanced => accent(),
    }
}

/// Each voice has its own hue.
pub fn voice(i: usize, of: usize) -> Color32 {
    oklch(0.8, 0.13, 72.0 + 360.0 * i as f32 / of.max(1) as f32)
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
