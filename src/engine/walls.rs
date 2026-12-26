//! The first echoes of a room, worked out for the place where a voice stands.
//!
//! A sound reaches us straight on, and a little later by way of the walls and the ceiling. Which echoes come first, from
//! where, and how late tells the ear where it stands. Each wall is taken for a mirror (Allen and Berkley, 1979), with
//! another room behind it, and the loudest of the voices heard from in there are kept. All of them together are as
//! strong as those that voices share when this is off, for more would only blur the song.
use std::f32::consts::PI;

/// Metres from wall to wall, from the back to the front, and from the floor to the ceiling.
const ROOM: [f32; 3] = [8.3, 10.7, 4.1];
/// Where the listener sits. Not in the middle, or echoes from left and right would come at the same time.
const SEAT: [f32; 3] = [3.8, 4.6, 1.25];
/// Metres to the nearest voice, and how much further the farthest is.
const NEAR: f32 = 1.5;
const FAR: f32 = 3.4;
const SPEED: f32 = 343.0;
/// What is left of a sound after a wall, and after a ceiling.
const WALL: f32 = 0.78;
const CEILING: f32 = 0.6;
/// So many are kept, and none that are later than this many seconds.
const ECHOES: usize = 14;
pub const LATEST: f32 = 0.056;
/// Power in both ears together. That of the shared echoes in `Reverb`.
const POWER: f32 = 0.66;
/// Metres from the middle of a head to an ear.
const EAR: f32 = 0.0875;

/// For both ears: how many samples later than the voice itself, and how strong.
type Echoes = [[(usize, f32); ECHOES]; 2];

fn echoes(pan: f32, depth: f32, headphones: bool, rate: f32) -> Echoes {
    let side = pan * if headphones { 75.0 } else { 45.0 } / 180.0 * PI;
    let far = NEAR + FAR * depth.clamp(0.0, 1.0);
    let voice = [SEAT[0] + far * side.sin(), SEAT[1] + far * side.cos(), SEAT[2]].map(|v| v.max(0.3));
    let voice = [voice[0].min(ROOM[0] - 0.3), voice[1].min(ROOM[1] - 0.3), voice[2]];
    let straight = (0..3).map(|k| (voice[k] - SEAT[k]).powi(2)).sum::<f32>().sqrt();
    let mut all: Vec<(f32, f32, f32)> = Vec::new();
    // There is a carpet on the floor.
    for (x, y, up) in (-2i32..=2).flat_map(|x| (-2i32..=2).flat_map(move |y| [(x, y, false), (x, y, true)])) {
        let mirror = |n: i32, at: f32, long: f32| n as f32 * long + if n % 2 == 0 { at } else { long - at };
        let to = [mirror(x, voice[0], ROOM[0]) - SEAT[0], mirror(y, voice[1], ROOM[1]) - SEAT[1], if up { 2.0 * ROOM[2] - voice[2] } else { voice[2] } - SEAT[2]];
        let long = to.iter().map(|v| v * v).sum::<f32>().sqrt();
        let late = (long - straight) / SPEED;
        if (x, y, up) != (0, 0, false) && late < LATEST - 0.001 {
            all.push((late, WALL.powi(x.abs() + y.abs()) * if up { CEILING } else { 1.0 } / long, to[0] / long));
        }
    }
    all.sort_by(|a, b| b.1.total_cmp(&a.1));
    all.truncate(ECHOES);
    let mut out = [[(0, 0.0); ECHOES]; 2];
    for (n, &(late, loud, right)) in all.iter().enumerate() {
        for (ear, towards) in [-right, right].into_iter().enumerate() {
            // Every other one upside down, which leaves the colour of the whole as it was.
            let turned = if n % 2 == 0 { loud } else { -loud };
            out[ear][n] = (((late + EAR / SPEED * (1.0 - towards)) * rate).round() as usize, turned * (0.62 + 0.38 * towards));
        }
    }
    let power = out.iter().flatten().map(|e| e.1 * e.1).sum::<f32>();
    let even = (POWER / power.max(1e-9)).sqrt();
    out.iter_mut().flatten().for_each(|e| e.1 *= even);
    out
}

/// Samples from the beginning of a tick until its last echo is over.
pub fn reach(n: usize, rate: f64) -> usize {
    n + (f64::from(LATEST) * rate) as usize + 2
}

/// The echoes of one voice.
pub struct Walls {
    rate: f32,
    headphones: bool,
    place: [f32; 2],
    now: Echoes,
}

impl Walls {
    pub fn new(rate: f64, headphones: bool, pan: f32, depth: f32) -> Self {
        Self { rate: rate as f32, headphones, place: [pan, depth], now: echoes(pan, depth, headphones, rate as f32) }
    }

    /// Adds the echoes of `x` to what both ears will hear, from now on. If the voice has moved, those from its old place
    /// fade into the ones from the new.
    pub fn send(&mut self, x: &[f32], pan: f32, depth: f32, to: &mut [Vec<f32>; 2]) {
        let moved = (pan - self.place[0]).abs() > 0.01 || (depth - self.place[1]).abs() > 0.01;
        let add = |echoes: &Echoes, x: &[f32], to: &mut [Vec<f32>; 2]| {
            for (to, echoes) in to.iter_mut().zip(echoes) {
                for &(late, g) in echoes {
                    to[late..][..x.len()].iter_mut().zip(x).for_each(|(t, x)| *t += x * g);
                }
            }
        };
        if !moved {
            return add(&self.now, x, to);
        }
        let new = echoes(pan, depth, self.headphones, self.rate);
        let step = 1.0 / x.len().max(1) as f32;
        let going: Vec<f32> = x.iter().enumerate().map(|(i, x)| x * (1.0 - i as f32 * step)).collect();
        let coming: Vec<f32> = x.iter().zip(&going).map(|(x, g)| x - g).collect();
        add(&self.now, &going, to);
        add(&new, &coming, to);
        (self.now, self.place) = (new, [pan, depth]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 48_000.0;

    /// What both ears get from a click, from half a millisecond's worth of samples together.
    fn click(pan: f32, depth: f32) -> [Vec<f32>; 2] {
        let mut to = [vec![0.0; reach(1, RATE)], vec![0.0; reach(1, RATE)]];
        Walls::new(RATE, false, pan, depth).send(&[1.0], pan, depth, &mut to);
        to
    }

    /// 1 if two places have the same echoes, and 0 if they have none in common.
    fn alike(a: &[Vec<f32>; 2], b: &[Vec<f32>; 2]) -> f32 {
        // As coarse as an ear would tell them apart, a quarter of a millisecond.
        let blur = |x: &[Vec<f32>; 2]| x.iter().flat_map(|x| x.chunks(12).map(|c| c.iter().map(|v| v * v).sum::<f32>().sqrt())).collect::<Vec<_>>();
        let (a, b) = (blur(a), blur(b));
        let sum = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f32>();
        sum(&a, &b) / (sum(&a, &a) * sum(&b, &b)).sqrt()
    }

    #[test]
    fn every_place_has_its_own_echoes_and_all_are_as_strong() {
        let places: Vec<(f32, f32)> = [-0.7, -0.35, 0.0, 0.35, 0.7].into_iter().flat_map(|p| [0.1, 0.35, 0.6].map(|d| (p, d))).collect();
        let all: Vec<_> = places.iter().map(|&(p, d)| click(p, d)).collect();
        let (mut most, mut sum, mut n) = (0.0f32, 0.0, 0);
        for (i, a) in all.iter().enumerate() {
            let power: f32 = a.iter().flatten().map(|v| v * v).sum();
            assert!((10.0 * (power / POWER).log10()).abs() < 0.8, "{:?}: {power}", places[i]);
            let first = a.iter().map(|e| e.iter().position(|v| *v != 0.0).unwrap()).min().unwrap() as f64 / RATE;
            assert!((0.004..0.025).contains(&first), "{:?}: {first}", places[i]);
            for b in &all[..i] {
                let same = alike(a, b);
                (most, sum, n) = (most.max(same), sum + same, n + 1);
            }
        }
        println!("two places have {:.2} in common on average, {most:.2} at most", sum / n as f32);
        assert!(sum / (n as f32) < 0.35 && most < 0.75);
        // What stands to the left has its first echoes there.
        let early = |pan: f32| {
            let e = click(pan, 0.3);
            let p = e.map(|e| e[..960].iter().map(|v| v * v).sum::<f32>());
            10.0 * (p[0] / p[1]).log10()
        };
        assert!(early(-0.7) > 1.0 && early(0.7) < -1.0, "{} {}", early(-0.7), early(0.7));
    }

    #[test]
    fn a_voice_that_moves_does_not_click() {
        let x: Vec<f32> = (0..9600).map(|i| (std::f64::consts::TAU * 300.0 * i as f64 / RATE).sin() as f32).collect();
        let mut w = Walls::new(RATE, true, -0.5, 0.2);
        let mut to = [vec![0.0; reach(x.len(), RATE)], vec![0.0; reach(x.len(), RATE)]];
        for (k, x) in x.chunks(960).enumerate() {
            let mut part = [vec![0.0; reach(960, RATE)], vec![0.0; reach(960, RATE)]];
            w.send(x, if k < 5 { -0.5 } else { 0.5 }, 0.2, &mut part);
            for (to, part) in to.iter_mut().zip(&part) {
                to[k * 960..].iter_mut().zip(part).for_each(|(t, p)| *t += p);
            }
        }
        // A click is a break in the curve. If it jumped from one place to the other, this would be about 1.
        for ear in &to {
            let broken = ear[3000..9000].windows(5).map(|w| (w[0] - 4.0 * w[1] + 6.0 * w[2] - 4.0 * w[3] + w[4]).abs()).fold(0.0, f32::max);
            assert!(broken < 0.003, "{broken}");
        }
    }
}
