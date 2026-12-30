//! How the pictures of the voices are arranged.
use eframe::egui::{Vec2, vec2};

/// How the voices stand beside and above each other. Each is large enough that one can see what it does, and if there is
/// not room for all of them, they roll.
#[derive(Debug, PartialEq)]
pub struct Rack {
    pub across: usize,
    pub rows: usize,
    pub close: f32,
    /// How much of the window all of them take, and how large one is.
    pub height: f32,
    pub one: Vec2,
    pub rolls: bool,
}

impl Rack {
    const LEAST: Vec2 = vec2(100.0, 46.0);
    pub const BAR: f32 = 14.0;

    /// `rest` is the height that the pictures above and the voices share, if there are any pictures.
    pub fn new(voices: usize, width: f32, rest: f32, pictures: bool) -> Self {
        let voices = voices.max(1);
        let wanted = match voices {
            // Four of them would be higher than they are wide.
            4 if !pictures => 2,
            ..=4 => 1,
            ..=16 => 2,
            ..=24 => 3,
            ..=40 => 4,
            _ => 6,
        };
        let close = if voices.div_ceil(wanted) > 4 { 6.0 } else { 10.0 };
        let fit = |long: f32, least: f32| (((long + close) / (least + close)) as usize).max(1);
        let across = voices.div_ceil(wanted).min(fit(width, Self::LEAST.x));
        let rows = voices.div_ceil(across);
        let tall = |rows: usize, one: f32| rows as f32 * (one + close) - close;
        // Many of them may take a little from the pictures above before anything has to roll.
        let usual = (rest * if rows > 1 { 0.5 } else { 0.38 }).max(60.0);
        let height = if pictures { usual.max(tall(rows, Self::LEAST.y).min(rest * 0.6)) } else { rest };
        let rolls = tall(rows, Self::LEAST.y) > height + 0.5;
        // Where they roll, whole ones are seen, and not half of the last.
        let (across, width) = if rolls { (across.min(fit(width - Self::BAR, Self::LEAST.x)), width - Self::BAR) } else { (across, width) };
        let rows = voices.div_ceil(across);
        let seen = if rolls { fit(height, Self::LEAST.y) } else { rows };
        let one = vec2((width - close * (across - 1) as f32) / across as f32, (height - close * (seen - 1) as f32) / seen as f32);
        Self { across, rows, close, height, one, rolls }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_voice_is_large_enough_to_see() {
        for (width, rest) in [(660.0, 250.0), (870.0, 460.0), (1500.0, 800.0)] {
            for (voices, pictures) in (1..=64).flat_map(|v| [(v, true), (v, false)]) {
                let r = Rack::new(voices, width, rest, pictures);
                assert!(r.one.x >= Rack::LEAST.x && r.one.y >= Rack::LEAST.y - 0.01, "{voices} in {width} x {rest}: {r:?}");
                assert!(r.across * r.rows >= voices && r.across as f32 * (r.one.x + r.close) - r.close <= width + 0.01, "{voices}: {r:?}");
                // Without rolling all of them are there.
                assert!(r.rolls || r.rows as f32 * (r.one.y + r.close) - r.close <= r.height + 0.01, "{voices}: {r:?}");
                assert!(r.height <= rest * if pictures { 0.6 } else { 1.0 } + 0.01, "{voices}: {r:?}");
            }
        }
        assert!(!Rack::new(32, 870.0, 460.0, true).rolls && Rack::new(32, 660.0, 250.0, true).rolls);
    }
}
