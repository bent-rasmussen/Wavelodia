//! AHX for the engines: its waveforms redrawn from their formulas instead of from 4 to 128 bytes.
//!
//! The filter is AHX's own: same recursion, same clipping, same four passes from
//! rest. It just runs on thousands of points in floating point.
//!
//! On so few points as AHX had it does something else, though, the more the higher it is set. And of a pulse AHX took only
//! every second to thirty-second point after that, so that what was left of an edge became as many times longer. So the
//! overtones that the points can hold are as strong as they were there.
use super::cycle::{Cycles, FINE, Table};
use super::tuning::{self, Tuning};
use super::dsp::{from_spectrum, spectrum};
use super::front::{Action, Front, Note, Place, Played, Regs, Sound, Stretch};
use super::{Grade, Mode, PAULA_HZ};
use crate::formats::ahx::waves::{NOISE_LEN, VOICE_LEN, Waves, noise};
use crate::formats::ahx::{Replayer, Shape, Song, Tick, WaveSel};
use std::collections::HashMap;
use std::sync::Arc;

fn filtered(x: &[f64], filter: u8, samples_per_cycle: f64) -> Vec<f64> {
    if filter == 32 {
        return x.to_vec();
    }
    let high_pass = filter > 32;
    let index = f64::from(if high_pass { filter - 33 } else { filter - 1 });
    let g = (25.0 + 9.0 * index) / 256.0 * samples_per_cycle / x.len() as f64;
    let (mut band, mut low) = (0.0f64, 0.0f64);
    let mut out = Vec::with_capacity(x.len());
    for pass in 0..4 {
        for &s in x {
            let high = (s - band - low).clamp(-1.0, 1.0);
            band = (band + high * g).clamp(-1.0, 1.0);
            low = (low + band * g).clamp(-1.0, 1.0);
            if pass == 3 {
                out.push(if high_pass { high } else { low });
            }
        }
    }
    out
}

fn cycle_len(w: &WaveSel) -> f64 {
    f64::from(4u32 << w.wavelength)
}

/// Cycles per second of a tonal waveform.
pub fn frequency(w: &WaveSel, period: f64) -> f64 {
    PAULA_HZ / (period * cycle_len(w))
}

fn draw(w: &WaveSel) -> Vec<f64> {
    let x: Vec<f64> = (0..FINE)
        .map(|n| {
            let t = (n as f64 + 0.5) / FINE as f64;
            match w.shape {
                Shape::Triangle => 1.0 - 4.0 * ((t + 0.25).fract() - 0.5).abs(),
                Shape::Sawtooth => 2.0 * t - 1.0,
                Shape::Square => if t < 1.0 - f64::from(w.duty + 1) / 64.0 { -1.0 } else { 1.0 },
                Shape::Noise => 0.0,
            }
        })
        .collect();
    // AHX filters pulses at 128 samples and thins them out afterwards.
    let square = w.shape == Shape::Square;
    let y = filtered(&x, w.filter, if square { 128.0 } else { cycle_len(w) });
    if w.filter == 32 || w.shape == Shape::Noise {
        return y;
    }
    let len = 4usize << w.wavelength;
    let points = if square { 128 } else { len };
    let own: Vec<f64> = (0..points).map(|n| match w.shape {
        Shape::Square => if n + 2 * (usize::from(w.duty) + 1) < 128 { -1.0 } else { 1.0 },
        Shape::Sawtooth => 2.0 * n as f64 / (len - 1) as f64 - 1.0,
        // From nought, as the points are.
        _ => 1.0 - 4.0 * ((n as f64 / len as f64 + 0.25).fract() - 0.5).abs(),
    }).collect();
    let own = filtered(&own, w.filter, points as f64);
    let held = spectrum(&(0..FINE).map(|n| own[n * len / FINE * (points / len)]).collect::<Vec<_>>());
    let mut all = spectrum(&y);
    all[1..len / 2].copy_from_slice(&held[1..len / 2]);
    from_spectrum(&all).into_iter().map(|v| v / FINE as f64).collect()
}

pub fn table(cycles: &mut Cycles<WaveSel>, w: &WaveSel, hz: f64) -> Table {
    let w = WaveSel { noise_at: 0, ..*w };
    cycles.table(&w, hz, cycle_len(&w) as usize, || draw(&w))
}

pub struct AhxFront<'a> {
    song: &'a Song,
    replayer: Replayer<'a>,
    tick: Option<Tick>,
    waves: Waves,
    cycles: Cycles<WaveSel>,
    noise: HashMap<u8, Arc<[f32]>>,
    glide: bool,
    last: [Option<WaveSel>; 4],
    /// By which table the notes are put right, if they are.
    tuning: Option<&'static Tuning>,
}

impl<'a> AhxFront<'a> {
    pub fn new(song: &'a Song, subsong: usize, mode: Mode, grade: &Grade) -> Self {
        Self {
            song,
            replayer: Replayer::new(song, subsong),
            tick: None,
            waves: Waves::new(),
            cycles: Cycles::new(grade.top_hz, grade.tables_per_octave),
            noise: HashMap::new(),
            glide: mode == Mode::Enhanced,
            last: [None; 4],
            tuning: None,
        }
    }

    /// AHX's noise with the filter in floating point. `shift` picks another stretch of it.
    fn noise(&mut self, w: &WaveSel, shift: usize) -> Stretch {
        let all = self.noise.entry(w.filter).or_insert_with(|| {
            let x: Vec<f64> = noise().iter().map(|&b| f64::from(b) / 128.0).collect();
            let y = filtered(&x, w.filter, NOISE_LEN as f64);
            // Runs on past the end, so that any stretch is in one piece.
            y.iter().chain(&y[..VOICE_LEN]).map(|&v| v as f32).collect()
        });
        Stretch { data: all.clone(), start: (w.noise_at + shift) % NOISE_LEN, len: VOICE_LEN }
    }
}

impl Front for AhxFront<'_> {
    fn advance(&mut self) -> Option<u64> {
        if self.replayer.stopped {
            return None;
        }
        self.tick = Some(self.replayer.tick());
        Some(self.song.tick_clocks())
    }

    fn loops(&self) -> u32 {
        self.replayer.loops
    }

    fn place(&self) -> Place {
        self.replayer.place()
    }

    fn played(&self, voice: usize) -> Option<Played> {
        let v = self.tick.as_ref()?.get(voice)?;
        Some(Played { id: v.instrument, rate: 0.0, lies: None })
    }

    fn regs(&mut self) -> Vec<Regs> {
        let waves = &self.waves;
        self.tick.iter().flatten().map(|v| {
            let action = if v.new_wave {
                let mut bytes = [0i8; VOICE_LEN];
                waves.fill(&v.wave, &mut bytes);
                Action::Swap(Stretch { data: bytes.iter().map(|&b| f32::from(b) / 128.0).collect(), start: 0, len: VOICE_LEN })
            } else {
                Action::Keep
            };
            Regs { period: v.period, volume: f32::from(v.volume) / 64.0, action, late: [0.0; 3] }
        }).collect()
    }

    fn true_tuning(&mut self, on: bool) {
        self.tuning = on.then(|| &*tuning::USUAL);
    }

    fn notes(&mut self) -> Vec<Option<Note>> {
        let Some(tick) = self.tick else { return Vec::new() };
        let mut out = Vec::with_capacity(4);
        for (c, v) in tick.iter().enumerate() {
            let last = self.last[c].replace(v.wave);
            let gain = if self.glide { v.fine_volume } else { f32::from(v.volume) / 64.0 };
            let (sound, heard, tone) = if v.wave.shape == Shape::Noise {
                let buffers = v.new_wave.then(|| [0, 960].map(|shift| self.noise(&v.wave, shift)));
                (Sound::Noise { period: v.period, buffers }, 1000.0, 0.0)
            } else {
                let hz = frequency(&v.wave, tuning::period(self.tuning, 0, v.period));
                let to = table(&mut self.cycles, &v.wave, hz);
                // A sweep glides across the whole tick; a new sound starts at once.
                let sweep = last.filter(|w| self.glide && w.shape == v.wave.shape && w.wavelength == v.wave.wavelength);
                let from = sweep.map_or(to.clone(), |w| table(&mut self.cycles, &w, hz));
                (Sound::Cycle { hz, from, to, span: [0.0, 1.0] }, hz as f32, hz as f32)
            };
            out.push(Some(Note { heard, tone, gain, start: false, sound, seat: None, who: v.instrument, struck: v.struck }));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::super::cycle::read;
    use super::*;

    #[test]
    fn open_waves_keep_their_shape() {
        let mut c = Cycles::new(20_000.0, 6.0);
        let w = WaveSel { shape: Shape::Triangle, wavelength: 5, filter: 32, duty: 0, noise_at: 0 };
        let t = table(&mut c, &w, 20.0);
        for (phase, want) in [(0.0, 0.0), (0.25, 1.0), (0.5, 0.0), (0.75, -1.0), (0.125, 0.5)] {
            // The tip lies between two of the 128 points, so nobody ever heard all of it.
            assert!((read(&t, phase) - want).abs() < 0.015, "{phase}: {}", read(&t, phase));
        }
    }

    /// They were up to 11 dB weaker with the filter set high.
    #[test]
    fn filtered_waves_are_as_strong_as_their_points() {
        let waves = Waves::new();
        for shape in [Shape::Triangle, Shape::Sawtooth, Shape::Square] {
            for (wavelength, filter, duty) in (2..6).flat_map(|w| [1, 8, 24, 31, 33, 45, 63].into_iter().flat_map(move |f| [3, 31].map(|d| (w, f, d)))) {
                let w = WaveSel { shape, wavelength, filter, duty, noise_at: 0 };
                let (mut played, len) = ([0i8; VOICE_LEN], 4usize << wavelength);
                waves.fill(&w, &mut played);
                let held: Vec<f64> = (0..FINE).map(|n| f64::from(played[n * len / FINE]) / 128.0).collect();
                let strong = |x: &[f64]| 10.0 * spectrum(x)[1..len / 2].iter().map(|v| v.0 * v.0 + v.1 * v.1).sum::<f64>().log10();
                let (was, is) = (strong(&held), strong(&draw(&w)));
                // Hardly anything is left of the shortest ones, and that is rounded to whole steps.
                let loud = 20.0 * f64::from(played[..len].iter().map(|v| v.unsigned_abs()).max().unwrap_or(0)).log10();
                assert!(loud < 20.0 || (was - is).abs() < 0.8, "{w:?}: {is:.1} for {was:.1} dB");
            }
        }
    }

    #[test]
    fn high_notes_are_pure_sines() {
        let mut c = Cycles::new(20_000.0, 6.0);
        let w = WaveSel { shape: Shape::Sawtooth, wavelength: 2, filter: 32, duty: 0, noise_at: 0 };
        let t = table(&mut c, &w, 15_000.0);
        let peak = 2.0 / std::f32::consts::PI;
        assert!((read(&t, 0.25) + peak).abs() < 1e-3 && (read(&t, 0.75) - peak).abs() < 1e-3);
    }
}
