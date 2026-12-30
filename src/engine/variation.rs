//! No two strokes on a drum are the same, but a sample is, every time.
//!
//! A note that has been heard before, the same sound at the same pitch, gets a colour of its own: a few faint echoes
//! within three thousandths of a second lift some frequencies and lower others. Only the body of the sound has these. A
//! click that is shorter than they are would turn into several, and sound like noise, so what is above the body has
//! echoes within a ten thousandth of a second, and stays as short and as loud as it is. The idea is from Fagerstrom, Schlecht
//! and Valimaki, "One-to-Many Conversion for Percussive Samples" (DAFx 2021), who measured thirty strokes on each of
//! several drums and had people judge the result. Ours keeps each note as loud as the composer wanted it, leaves the
//! bass alone, and lets the sound come back to itself as it rings on. The first of its kind is played as it is. When a
//! note begins, how long it lasts and its pitch are never touched.
//!
//! Musicians do not vary by chance either. In a hi-hat that Jeff Porcaro played, each phrase has the same pattern of
//! loud and soft, and the strokes drift slowly over many bars (Rasanen and others, PLOS ONE 2015). So a colour is made
//! of four parts: one that belongs to the place in the phrase, one that drifts, one for the other hand in a fast run,
//! and a little chance.
use super::cycle::Table;
use super::front::{Note, Place, Sound};
use super::past::{PIECE, Past};
use std::collections::VecDeque;
use std::f64::consts::TAU;
use std::sync::Arc;

const ECHOES: usize = 8;
/// Seconds within which they come. Longer ones would blur a sharp beginning.
const WITHIN: f64 = 0.003;
/// They are placed on a grid of this many a second, so that they are the same at any rate inside.
const GRID: f64 = 48_000.0;
/// How strong they are for drums, and for what has a pitch.
const DEEP: [f32; 2] = [0.26, 0.12];
/// Below this many Hz nothing changes.
const BASS: f64 = 130.0;
/// Hz where the body of a sound ends. What is above it has other echoes: when they come, in steps of the grid, and how
/// strong they are against the others.
const BODY: f64 = 2500.0;
const CLOSE: [(usize, f32); 3] = [(1, 0.39), (2, 0.31), (4, 0.23)];
/// How deep the echoes of the body are, as deep as they can be while it takes no more than this to keep it as loud.
const DEPTHS: [f64; 7] = [1.0, 0.7, 0.5, 0.35, 0.25, 0.15, 0.0];
const EVEN: [f64; 2] = [0.7, 1.45];
/// Seconds in which most of it is gone.
const FADE: f64 = 0.4;
/// So little of it is nothing.
const LEAST: f32 = 0.01;
/// How much of a colour belongs to the place in the phrase, drifts, is chance, and comes from the other hand.
const PARTS: [f64; 4] = [0.6, 0.55, 0.4, 0.8];
/// One hand is enough for strokes that are further apart than this many seconds.
const ONE_HAND: f64 = 0.19;
/// Drums that are hit less hard are duller: by so many dB above `BRIGHT` Hz for each dB, and by no more than so many.
const DULLER: [f32; 2] = [0.25, 3.0];
const BRIGHT: f64 = 3000.0;
/// Sounds that are remembered. More than any song plays at a time.
const KNOWN: usize = 96;

/// Holds on to the sound, so that nothing else can come to lie in its place in memory and be taken for it.
enum What {
    Data(Arc<[f32]>, usize),
    Chip([f64; 4], [u8; 2]),
}

impl What {
    fn of(sound: &Sound) -> Option<(Self, f64)> {
        match sound {
            Sound::Pcm { speed, now: Some(now), .. } => Some((Self::Data(now.data.clone(), now.start), *speed)),
            Sound::Cycle { hz, to, .. } => Some((Self::Data(to.clone(), 0), *hz)),
            Sound::Synth(s) => {
                let [a, b] = &s.parts;
                Some((Self::Chip([a.times, b.times, a.softer, s.feedback], [a.wave as u8, b.wave as u8]), s.hz))
            }
            // Noise is never the same as it is.
            Sound::Pcm { now: None, .. } | Sound::Noise { .. } | Sound::Silence => None,
        }
    }

    fn is(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Data(a, from), Self::Data(b, start)) => Arc::ptr_eq(a, b) && from == start,
            (Self::Chip(a, w), Self::Chip(b, x)) => a == b && w == x,
            _ => false,
        }
    }
}

struct Known {
    what: What,
    speed: f64,
    /// Which of the song's sounds it is, how often it has come back, and when that was.
    order: u64,
    count: u64,
    tick: u64,
    /// Seconds into the song, and whether it was the other hand.
    time: f64,
    other: bool,
    loudest: f32,
}

/// What is different about a note.
#[derive(Debug, Clone, PartialEq)]
pub struct Stroke {
    /// When each echo comes, in steps of the grid, and how strong it is.
    echoes: [(usize, f32); ECHOES],
    /// The same for what is above the body.
    close: [(usize, f32); CLOSE.len()],
    /// How strong the treble is, 1 being all of it.
    bright: f32,
}

/// The sounds a song has played lately.
#[derive(Default)]
pub struct Hits {
    known: VecDeque<Known>,
    all: u64,
    tick: u64,
}

impl Hits {
    /// For a new tick.
    pub fn next(&mut self) {
        self.tick += 1;
    }

    /// How a note is to be different, if it is. Two that begin at once, left and right, are different in the same way.
    pub fn of(&mut self, note: &Note, place: Place, time: f64) -> Option<Stroke> {
        let (what, speed) = What::of(&note.sound).filter(|_| note.start && note.gain > 0.0)?;
        // Within two cents.
        let found = self.known.iter().position(|k| (k.speed - speed).abs() <= speed * 0.0012 && k.what.is(&what));
        let mut k = match found {
            Some(at) => self.known.remove(at)?,
            None => {
                self.all += 1;
                Known { what, speed, order: self.all, count: 0, tick: self.tick, time, other: false, loudest: 0.0 }
            }
        };
        if k.tick != self.tick {
            k.other = !k.other && time - k.time < ONE_HAND;
            (k.count, k.tick, k.time) = (k.count + 1, self.tick, time);
        }
        k.loudest = k.loudest.max(note.gain);
        let drum = note.tone == 0.0 && matches!(note.sound, Sound::Pcm { .. });
        let softer = if drum { (20.0 * (k.loudest / note.gain).log10() * DULLER[0]).min(DULLER[1]) } else { 0.0 };
        let deep = if k.count > 0 { DEEP[usize::from(note.tone > 0.0)] } else { 0.0 };
        let stroke = (deep > 0.0 || softer > 0.1).then(|| Stroke { echoes: echoes(&k, place.row, deep), close: close(&k, place.row, deep), bright: 10f32.powf(-softer / 20.0) });
        self.known.push_back(k);
        if self.known.len() > KNOWN {
            self.known.pop_front();
        }
        stroke
    }
}

/// Numbers from 0 to 1 that look like chance and are the same every time.
fn chance(which: u64, n: u64) -> f64 {
    let mut z = which.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add((n + 1).wrapping_mul(0xD1B5_4A32_D192_ED03));
    for (shift, by) in [(30, 0xBF58_476D_1CE4_E5B9), (27, 0x94D0_49BB_1331_11EB)] {
        z = (z ^ (z >> shift)).wrapping_mul(by);
    }
    ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
}

/// The same, from -1.7 to 1.7 and 1 on average.
fn swing(which: u64, n: u64) -> f64 {
    (chance(which, n) * 2.0 - 1.0) * 3f64.sqrt()
}

/// Goes slowly up and down: fastest over 6 strokes, and slowest over 96, each as much as the others.
fn drift(which: u64, count: u64) -> f64 {
    (0..5).map(|k| {
        let at = count as f64 / f64::from(6 << k);
        let (from, t) = (at as u64, at.fract());
        let [a, b] = [0, 1].map(|e| swing(which ^ (k + 1) << 40, from + e));
        a + (b - a) * t * t * (3.0 - 2.0 * t)
    }).sum::<f64>() / 5f64.sqrt() * 1.15
}

/// What one part of a sound's colour is this time, 1 on average.
fn colour(k: &Known, row: usize, m: usize) -> f64 {
    let own = k.order << 8 | m as u64;
    let [phrase, slow, any, other] = PARTS;
    phrase * swing(own ^ 1 << 50, row as u64) + slow * drift(own, k.count) + any * swing(own ^ 1 << 51, k.count) + if k.other { other * swing(own, 1) } else { 0.0 }
}

/// The echoes of a sound always come at the same times, as a drum has its shape, and what changes is how strong they are.
fn echoes(k: &Known, row: usize, deep: f32) -> [(usize, f32); ECHOES] {
    let step = WITHIN * GRID / ECHOES as f64;
    std::array::from_fn(|m| {
        let late = (((m as f64 + chance(k.order << 8 | m as u64, 0)) * step) as usize).max(1);
        (late, deep * (10f64.powf(-(m as f64) / ECHOES as f64) * 1.32 * colour(k, row, m)) as f32)
    })
}

fn close(k: &Known, row: usize, deep: f32) -> [(usize, f32); CLOSE.len()] {
    std::array::from_fn(|m| (CLOSE[m].0, deep * CLOSE[m].1 * colour(k, row, ECHOES + m).clamp(-2.0, 2.0) as f32))
}

/// Of a sample as it will be played, or of a waveform that is read in turns: the beginning, at one place after another.
pub fn beginning<'a>(sound: &'a Sound, read: impl Fn(&Table, f64) -> f32 + 'a) -> Box<dyn Fn(f64) -> f32 + 'a> {
    match sound {
        Sound::Pcm { speed, now: Some(now), then, .. } => Box::new(move |t| {
            let mut at = (t * speed) as usize;
            let mut from = now;
            if at >= now.len {
                let Some(next) = then.as_ref().filter(|s| s.len > 0) else { return 0.0 };
                (at, from) = ((at - now.len) % next.len, next);
            }
            from.data.get(from.start + at).copied().unwrap_or(0.0)
        }),
        Sound::Cycle { hz, to, .. } => Box::new(move |t| read(to, (t * hz).fract())),
        _ => Box::new(|_| 0.0),
    }
}

/// Divides a sound. The two sides fall by 12 dB an octave, and what lies between them belongs to neither: otherwise a deep
/// tone would count as treble.
#[derive(Clone, Copy, Default)]
struct Parts([f64; 4]);

impl Parts {
    /// The next sample's body, the body without its bass, and what is above it.
    fn of(&mut self, x: f32, [body, bass]: [f64; 2]) -> [f32; 3] {
        let [a, b, low, c] = &mut self.0;
        let x = f64::from(x);
        *a += (x - *a) * body;
        *b += (*a - *b) * body;
        *low += (*b - *low) * bass;
        let upper = x - *a;
        *c += (upper - *c) * body;
        [*b as f32, (*b - *low) as f32, (upper - *c) as f32]
    }

    fn speeds(rate: f64) -> [f64; 2] {
        [BODY, BASS].map(|hz| 1.0 - (-TAU * hz / rate).exp())
    }
}

/// The sum of some echoes of what was heard until now. The line is as long as a power of two.
fn late(line: &[f32], at: usize, echoes: &[(usize, f32)]) -> f32 {
    echoes.iter().map(|&(late, g)| line[at.wrapping_sub(late) & (line.len() - 1)] * g).sum()
}

/// The colour of one note.
pub struct Variation {
    /// Of each copy, the body without its bass and what is above the body.
    lines: Vec<[Past; 2]>,
    parts: Vec<Parts>,
    speeds: [f64; 2],
    echoes: [(usize, f32); ECHOES],
    close: [(usize, f32); CLOSE.len()],
    bright: f32,
    dull: Vec<f64>,
    dull_speed: f64,
    /// What keeps the body as loud as it was, and what is above it.
    even: [f32; 2],
    amount: f32,
    fall: f32,
}

impl Variation {
    /// `copies` of the voice sound at once. `sound` is what will be heard so many seconds after it begins.
    pub fn new(stroke: &Stroke, copies: usize, rate: f64, sound: impl Fn(f64) -> f32) -> Self {
        let &Stroke { echoes, close, bright } = stroke;
        // For as long as a sharp beginning lasts: the sound, its body, the echoes of that, what is above it, and the echoes
        // of that. All that is needed to know is how strong they are and what each has in common with the others.
        const LOOK: usize = 1920;
        let (mut parts, speeds) = (Parts::default(), Parts::speeds(GRID));
        let (mut lines, mut common) = ([[0.0; 256]; 2], [[0.0f64; 5]; 5]);
        for i in 0..LOOK {
            // In the middle of each step, or a sample that is played at this very rate would be read twice at one place
            // and not at all at the next.
            let v = sound((i as f64 + 0.5) / GRID);
            let [body, inner, upper] = parts.of(v, speeds);
            let at = i & 255;
            (lines[0][at], lines[1][at]) = (inner, upper);
            let all = [v, body, late(&lines[0], at, &echoes), upper, late(&lines[1], at, &close)].map(f64::from);
            for (row, a) in common.iter_mut().zip(all) {
                row.iter_mut().zip(all).for_each(|(sum, b)| *sum += a * b);
            }
        }
        let both = |p: [f64; 5], q: [f64; 5]| common.iter().zip(p).map(|(row, p)| p * row.iter().zip(q).map(|(c, q)| c * q).sum::<f64>()).sum::<f64>();
        let usual = |g: f32| 1.0 / (1.0 + g).sqrt();
        let (mut depth, mut even) = (1.0, [usual(echoes.iter().map(|e| e.1 * e.1).sum()), usual(close.iter().map(|e| e.1 * e.1).sum())]);
        if common[0][0] > 1e-6 {
            // What is above the body is as strong as it was, and then the body is what makes the whole as loud as it was.
            let sharp = [0.0, 0.0, 0.0, 1.0, 1.0];
            let upper = (common[3][3] / both(sharp, sharp).max(1e-12)).sqrt().clamp(0.6, 1.5);
            let rest = [1.0, -1.0, 0.0, upper - 1.0, upper];
            // A sound with a single tone may be nearly doubled by its echoes, or nearly gone. It gets weaker ones.
            for d in DEPTHS {
                let body = [0.0, 1.0, d, 0.0, 0.0];
                let (a, half, c) = (both(body, body), both(rest, body), both(rest, rest) - common[0][0]);
                let root = half * half - a * c;
                let e = if a > 1e-9 { (root.max(0.0).sqrt() - half) / a } else { 1.0 };
                (depth, even) = (d as f32, [e.clamp(EVEN[0], EVEN[1]) as f32, upper as f32]);
                if root >= 0.0 && (EVEN[0]..=EVEN[1]).contains(&e) {
                    break;
                }
            }
        }
        let echoes = echoes.map(|(late, g)| (late, g * depth));
        let fine = |(late, g): (usize, f32)| (((late as f64 * rate / GRID).round() as usize).max(1), g);
        let most = (WITHIN * rate) as usize + 2;
        Self {
            lines: (0..copies).map(|_| [Past::new(most), Past::new(most)]).collect(),
            parts: vec![Parts::default(); copies],
            speeds: Parts::speeds(rate),
            echoes: echoes.map(fine),
            close: close.map(fine),
            bright,
            dull: vec![0.0; copies],
            dull_speed: 1.0 - (-TAU * BRIGHT / rate).exp(),
            even,
            amount: 1.0,
            fall: (-1.0 / (FADE * rate)).exp() as f32,
        }
    }

    /// Whether anything is left of it.
    pub fn is_over(&self) -> bool {
        self.amount <= LEAST
    }

    pub fn copies(&self) -> usize {
        self.lines.len()
    }

    /// Time passes unheard.
    pub fn pass(&mut self, seconds: f64) {
        self.amount *= (-seconds / FADE).exp() as f32;
    }

    /// The next points of all copies, `PIECE` at most and as many of each.
    pub fn run<const COPIES: usize>(&mut self, copies: [&mut [f32]; COPIES]) {
        let mut amount = [0.0f32; PIECE];
        for a in amount.iter_mut().take(copies.first().map_or(0, |x| x.len())) {
            *a = (self.amount - LEAST).max(0.0);
            self.amount *= self.fall;
        }
        for (((x, [line, above]), parts), dull) in copies.into_iter().zip(&mut self.lines).zip(&mut self.parts).zip(&mut self.dull) {
            let n = x.len();
            let [mut body, mut inner, mut upper] = [[0.0f32; PIECE]; 3];
            for (i, x) in x.iter().enumerate() {
                [body[i], inner[i], upper[i]] = parts.of(*x, self.speeds);
            }
            line.hear(&inner[..n]);
            above.hear(&upper[..n]);
            let (echoes, close) = (after(line, n, &self.echoes), after(above, n, &self.close));
            for i in 0..n {
                let new = x[i] - body[i] - upper[i] + (body[i] + echoes[i]) * self.even[0] + (upper[i] + close[i]) * self.even[1];
                x[i] += (new - x[i]) * amount[i];
            }
            // Not as loud either: the composer said how loud the whole is, and a softer stroke has less treble in it.
            for (x, amount) in x.iter_mut().zip(amount) {
                *dull += (f64::from(*x) - *dull) * self.dull_speed;
                *x -= (*x - *dull as f32) * (1.0 - self.bright) * amount;
            }
        }
    }
}

/// The same as `late`, for each of the `n` points heard last.
fn after(line: &Past, n: usize, echoes: &[(usize, f32)]) -> [f32; PIECE] {
    let mut sum = [0.0f32; PIECE];
    for &(late, g) in echoes {
        for (sum, x) in sum.iter_mut().zip(line.before(n, late)) {
            *sum += x * g;
        }
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::super::dsp::spectrum;
    use super::*;

    const RATE: f64 = 96_000.0;

    /// A stroke on something like a snare drum: two tones and a hiss that die away.
    fn stroke(t: f64) -> f32 {
        let hiss = chance(7, (t * 48_000.0) as u64) * 2.0 - 1.0;
        ((TAU * 190.0 * t).sin() * (-t / 0.06).exp() * 0.5 + (TAU * 330.0 * t).sin() * (-t / 0.04).exp() * 0.3 + hiss * (-t / 0.05).exp() * 0.5) as f32
    }

    /// The strokes of a sound that is played on every other row of a phrase of 32.
    fn strokes(tone: f32, gap: f64, gain: impl Fn(usize) -> f32) -> Vec<Stroke> {
        let data: Arc<[f32]> = vec![0.5; 100].into();
        let mut h = Hits::default();
        (0..97).filter_map(|n| {
            h.next();
            let now = super::super::front::Stretch { data: data.clone(), start: 0, len: 100 };
            let note = Note { heard: 0.0, tone, gain: gain(n), start: true, sound: Sound::Pcm { speed: 8000.0, now: Some(now), then: None, part: 0.0, own: None, side: None }, seat: None, who: 0, struck: false };
            h.of(&note, Place { position: n / 16, row: n % 16 * 2 }, n as f64 * gap)
        }).collect()
    }

    fn play(stroke: &Stroke, sound: impl Fn(f64) -> f32, seconds: f64) -> Vec<f32> {
        let mut v = Variation::new(stroke, 1, RATE, &sound);
        let mut x: Vec<f32> = (0..(seconds * RATE) as usize).map(|i| sound((i as f64 + 0.5) / RATE)).collect();
        x.chunks_mut(PIECE).for_each(|x| v.run([x]));
        x
    }

    /// Level in dB in bands of a third of an octave from 200 Hz to 10 kHz.
    fn bands(x: &[f32]) -> Vec<f64> {
        let mut x: Vec<f64> = x.iter().map(|&v| f64::from(v)).collect();
        x.resize(16_384, 0.0);
        let s = spectrum(&x);
        (0..17).map(|k| {
            let [from, to] = [0.0, 1.0].map(|e| (200.0 * ((f64::from(k) + e) / 3.0).exp2() * 16_384.0 / RATE) as usize);
            10.0 * s[from..to.max(from + 1)].iter().map(|(re, im)| re * re + im * im).sum::<f64>().log10()
        }).collect()
    }

    #[test]
    fn strokes_differ_in_colour_and_not_in_loudness() {
        let power = |x: &[f32]| 10.0 * x.iter().map(|v| f64::from(v * v)).sum::<f64>().log10();
        for (pitched, least, most) in [(false, 1.0, 2.6), (true, 0.5, 1.4)] {
            let all: Vec<Vec<f32>> = strokes(if pitched { 200.0 } else { 0.0 }, 0.25, |_| 1.0).iter().map(|s| play(s, stroke, 0.17)).collect();
            assert_eq!(all.len(), 96);
            let plain: Vec<f32> = (0..all[0].len()).map(|i| stroke((i as f64 + 0.5) / RATE)).collect();
            let (own, colours) = (bands(&plain), all.iter().map(|x| bands(x)).collect::<Vec<_>>());
            let off: Vec<f64> = colours.iter().flat_map(|c| c.iter().zip(&own).map(|(a, b)| a - b).collect::<Vec<_>>()).collect();
            let usual = (off.iter().map(|v| v * v).sum::<f64>() / off.len() as f64).sqrt();
            let mean = off.iter().sum::<f64>() / off.len() as f64;
            let louder = all.iter().map(|x| (power(x) - power(&plain)).abs()).fold(0.0, f64::max);
            // The nearest any two come to each other.
            let near = (1..96).map(|a| (a, a - 1)).map(|(a, b)| (colours[a].iter().zip(&colours[b]).map(|(x, y)| (x - y).powi(2)).sum::<f64>() / 17.0).sqrt()).fold(f64::MAX, f64::min);
            println!("pitched {pitched}: bands off by {usual:.2} dB, {mean:.2} on average, loudness {louder:.2} dB at most, the two most alike in a row {near:.2} dB");
            assert!((least..most).contains(&usual) && mean.abs() < 0.4 && louder < 0.5 && near > least * 0.3);
        }
    }

    #[test]
    fn the_beginning_stays_as_sharp_and_the_bass_as_it_was() {
        // How much of the first ten thousandths of a second is there after one.
        let early = |x: &[f32]| x[..96].iter().map(|v| v * v).sum::<f32>() / x[..960].iter().map(|v| v * v).sum::<f32>();
        let click = |t: f64| ((-t / 0.002).exp() * (chance(3, (t * 48_000.0) as u64) * 2.0 - 1.0)) as f32;
        let plain: Vec<f32> = (0..960).map(|i| click((i as f64 + 0.5) / RATE)).collect();
        let all = strokes(0.0, 0.1, |_| 1.0);
        let worst = all.iter().map(|s| 10.0 * (early(&play(s, click, 0.01)) / early(&plain)).log10()).fold(0.0f32, |m, v| m.min(v));
        let deep = |t: f64| (TAU * 50.0 * t).sin() as f32;
        let bass = all.iter().map(|s| bass_of(&play(s, deep, 0.1))).fold(0.0f64, |m, v| m.max(v.abs()));
        println!("a click has lost {worst:.2} dB of its first thousandth at most; bass is off by {bass:.2} dB at most");
        assert!(worst > -1.5 && bass < 0.8);
    }

    #[test]
    fn a_click_stays_one_click_and_as_bright() {
        // A tick as in dance music: a hiss that is over in a thousandth of a second, and nothing after it but a soft tail.
        let tick = |t: f64| ((-t / 0.0004).exp() * (chance(5, (t * 48_000.0) as u64) * 2.0 - 1.0) + (TAU * 400.0 * t).sin() * (-t / 0.03).exp() * 0.2) as f32;
        // What is above 5 kHz in the first thousandth of a second and in the four after it.
        let sharp = |x: &[f32]| {
            let mut parts = [0.0f64; 2];
            let high: Vec<f64> = x.iter().map(|&v| {
                parts[0] += (f64::from(v) - parts[0]) * (1.0 - (-TAU * 5000.0 / RATE).exp());
                let rest = f64::from(v) - parts[0];
                parts[1] += (rest - parts[1]) * (1.0 - (-TAU * 5000.0 / RATE).exp());
                rest - parts[1]
            }).collect();
            [&high[..96], &high[96..480]].map(|p| p.iter().map(|v| v * v).sum::<f64>())
        };
        let plain = sharp(&play(&Stroke { echoes: [(1, 0.0); ECHOES], close: [(1, 0.0); 3], bright: 1.0 }, tick, 0.01));
        let all: Vec<[f64; 2]> = strokes(0.0, 0.1, |_| 1.0).iter().map(|s| sharp(&play(s, tick, 0.01))).collect();
        let n = all.len() as f64;
        let [mean, tail] = [0, 1].map(|k| 10.0 * (all.iter().map(|s| s[k]).sum::<f64>() / n / plain[k]).log10());
        let most = all.iter().map(|s| 10.0 * ((s[0] + s[1]) / (plain[0] + plain[1])).log10()).fold(f64::MIN, f64::max);
        println!("the click is {mean:.2} dB louder on average, what follows it {tail:.2}, and the brightest stroke {most:.2}");
        assert!(mean.abs() < 0.3 && tail < 0.5 && most < 1.0);
        // A drum with a single tone, which the echoes could make much louder.
        for hz in [150.0, 400.0, 1200.0] {
            let tone = |t: f64| ((TAU * hz * t).sin() * (-t / 0.1).exp()) as f32;
            let power = |s: &Stroke| 10.0 * play(s, tone, 0.17).iter().map(|v| v * v).sum::<f32>().log10();
            let plain = power(&Stroke { echoes: [(1, 0.0); ECHOES], close: [(1, 0.0); 3], bright: 1.0 });
            let most = strokes(0.0, 0.25, |_| 1.0).iter().map(|s| (power(s) - plain).abs()).fold(0.0, f32::max);
            println!("a drum of {hz} Hz is {most:.2} dB louder or softer at most");
            assert!(most < 0.5);
        }
    }

    /// How far apart two strokes are, against what is usual between any two.
    fn apart(all: &[Stroke], pairs: impl Iterator<Item = (usize, usize)>) -> f32 {
        let far = |a: usize, b: usize| all[a].echoes.iter().zip(&all[b].echoes).map(|(a, b)| (a.1 - b.1).powi(2)).sum::<f32>();
        let mean = |pairs: &mut dyn Iterator<Item = (usize, usize)>| {
            let (sum, n) = pairs.fold((0.0, 0), |(s, n), (a, b)| (s + far(a, b), n + 1));
            sum / n as f32
        };
        let n = all.len();
        mean(&mut { pairs }) / mean(&mut (0..n).flat_map(|a| (0..a).map(move |b| (a, b))))
    }

    #[test]
    fn a_drummer_has_habits() {
        // The first one is as it is, so these begin with the second.
        let slow = strokes(0.0, 0.25, |_| 1.0);
        let phrase = apart(&slow, (16..96).map(|n| (n, n - 16)));
        let next = apart(&slow, (1..96).map(|n| (n, n - 1)));
        println!("the same place in the next phrase is {phrase:.2} as far away as any other, and the next stroke {next:.2}");
        assert!(phrase < 0.75 && (0.4..1.0).contains(&next));
        // In a fast run every other stroke is from the same hand.
        let fast = strokes(0.0, 0.1, |_| 1.0);
        let (same, other) = (apart(&fast, (2..96).map(|n| (n, n - 2))), apart(&fast, (1..96).map(|n| (n, n - 1))));
        println!("the same hand {same:.2}, the other {other:.2}");
        assert!(same < other * 0.8);
        // Softer ones are duller, and none is brighter than the sample.
        let soft = strokes(0.0, 0.25, |n| if n % 2 == 0 { 1.0 } else { 0.5 });
        assert!(soft.iter().enumerate().all(|(n, s)| if n % 2 == 0 { (0.8..0.87).contains(&s.bright) } else { s.bright == 1.0 }));
        assert!(strokes(200.0, 0.25, |n| if n % 2 == 0 { 1.0 } else { 0.5 }).iter().all(|s| s.bright == 1.0));
    }

    fn bass_of(x: &[f32]) -> f64 {
        let (n, mut c, mut s) = (x.len(), 0.0, 0.0);
        for (i, v) in x.iter().enumerate() {
            let a = TAU * 50.0 * i as f64 / RATE;
            (c, s) = (c + f64::from(*v) * a.cos(), s + f64::from(*v) * a.sin());
        }
        20.0 * ((c * c + s * s).sqrt() * 2.0 / n as f64).log10()
    }

    #[test]
    fn only_what_comes_back_varies() {
        let data: Arc<[f32]> = vec![0.5; 100].into();
        let note = |speed: f64, start: bool| {
            let now = super::super::front::Stretch { data: data.clone(), start: 0, len: 100 };
            Note { heard: 0.0, tone: 0.0, gain: 1.0, start, sound: Sound::Pcm { speed, now: Some(now), then: None, part: 0.0, own: None, side: None }, seat: None, who: 0, struck: false }
        };
        let (mut h, mut time) = (Hits::default(), 0.0);
        let mut tick = |notes: &[Note]| {
            h.next();
            time += 0.3;
            notes.iter().map(|n| h.of(n, Place::default(), time)).collect::<Vec<_>>()
        };
        assert_eq!(tick(&[note(8000.0, true)]), [None]);
        let two = tick(&[note(8000.0, true), note(8000.0, true), note(9000.0, true)]);
        assert!(two[0].is_some() && two[0] == two[1] && two[2].is_none());
        // It only goes on.
        assert_eq!(tick(&[note(8000.0, false)]), [None]);
        let next = tick(&[note(8000.0, true)]);
        assert!(next[0].is_some() && next[0] != two[0]);
    }

    #[test]
    fn it_is_the_same_however_many_points_come_at_a_time() {
        let all = strokes(0.0, 0.1, |_| 1.0);
        let x: Vec<f32> = (0..5000).map(|i| stroke((i as f64 + 0.5) / RATE)).collect();
        let run = |pieces: &[usize]| {
            let mut v = Variation::new(&all[5], 1, RATE, stroke);
            let mut x = x.clone();
            let (mut at, mut k) = (0, 0);
            while at < x.len() {
                let n = pieces[k % pieces.len()].min(x.len() - at);
                v.run([&mut x[at..at + n]]);
                (at, k) = (at + n, k + 1);
            }
            x
        };
        let one = run(&[1]);
        assert!(one != x && one == run(&[PIECE]) && one == run(&[3, 200, 17, PIECE]));
    }
}
