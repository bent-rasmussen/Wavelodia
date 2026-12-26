//! From OKLCH to sRGB.

/// Lightness 0..=1, chroma about 0..=0.3, hue in degrees.
pub fn rgb(l: f32, c: f32, h: f32) -> [u8; 3] {
    let (sin, cos) = h.to_radians().sin_cos();
    // Out-of-range colours lose chroma, not lightness or hue.
    let mut c = c;
    loop {
        let (a, b) = (c * cos, c * sin);
        let l_ = (l + 0.396_337_8 * a + 0.215_803_76 * b).powi(3);
        let m_ = (l - 0.105_561_35 * a - 0.063_854_17 * b).powi(3);
        let s_ = (l - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
        let rgb = [4.076_741_7 * l_ - 3.307_711_6 * m_ + 0.230_969_94 * s_, -1.268_438 * l_ + 2.609_757_4 * m_ - 0.341_319_4 * s_, -0.004_196_086 * l_ - 0.703_418_6 * m_ + 1.707_614_7 * s_];
        if c < 0.002 || rgb.iter().all(|v| (-0.001..=1.001).contains(v)) {
            return rgb.map(|v| {
                let v = v.clamp(0.0, 1.0);
                ((if v <= 0.003_130_8 { 12.92 * v } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }) * 255.0).round() as u8
            });
        }
        c *= 0.94;
    }
}
