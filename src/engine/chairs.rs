//! Every instrument has a chair of its own in the room, and keeps it.
//!
//! On the Amiga, place belongs to the voice and not to the instrument: two voices are left, and two right. A voice
//! plays many instruments in turn, so that they all stand on the same spot, and an instrument that has to make do with
//! whichever voice is free jumps from one side to the other. Here the song is listened to first: who plays, where the
//! composer had them, how high, how loud, and with whom. Then each gets a chair near that place, those that play
//! together as far from each other as that allows. As in a studio, what is low sits nearer to the middle than what is
//! high (Perez Gonzalez and Reiss, DAFx 2007). Drums and short notes are near, where they stay clear, and so is what is
//! loud; what is soft and long may be further back.
//!
//! In songs for the PC the composer has said how far to the side each sound is, and so only the distance is ours.
use super::dsp::smoothstep;
use super::front::{Note, Sound};
use std::collections::HashMap;

/// More would not be told apart. The rest stay where their voice is.
pub const MOST: usize = 64;
const NEAREST: f32 = 0.1;
const FARTHEST: f32 = 0.8;
/// Farther to the side than the Amiga's own voices, or there would be no room beside them.
const WIDEST: f32 = 1.2;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Chair {
    /// `Note::who`; nought is an empty chair.
    pub who: u32,
    /// -1 is where the Amiga has its left voices, and 1 its right ones.
    pub side: f32,
    /// 0 near to 1 far.
    pub depth: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Chairs([Chair; MOST]);

/// Nobody has one: each voice has its place, as on the Amiga.
impl Default for Chairs {
    fn default() -> Self {
        Self([Chair::default(); MOST])
    }
}

impl Chairs {
    pub fn all(&self) -> impl Iterator<Item = &Chair> {
        self.0.iter().take_while(|c| c.who != 0)
    }

    pub fn of(&self, who: u32) -> Option<&Chair> {
        self.all().find(|c| c.who == who)
    }

    pub fn none(&self) -> bool {
        self.0[0].who == 0
    }
}

/// What has been heard of an instrument.
#[derive(Debug, Clone, Copy, Default)]
struct Player {
    who: u32,
    /// How long and loud, and that times its side, its distance as it was, and its pitch in octaves.
    much: f64,
    side: f64,
    /// That times the side twice, which is how wide it was.
    wide: f64,
    far: f64,
    high: f64,
    /// The same for what has no pitch, seconds, and notes.
    drum: f64,
    long: f64,
    notes: f64,
}

/// What a voice is doing.
#[derive(Clone, Copy, Default)]
struct Voice {
    loud: f32,
    /// Seconds times points per second until its sample is over, if it ever is.
    left: Option<f64>,
    /// Who was heard in it last.
    last: Option<usize>,
}

/// Somebody who listens to the song before it is played.
#[derive(Default)]
pub struct Usher {
    players: Vec<Player>,
    /// How much two of them sound at the same time.
    together: HashMap<(usize, usize), f64>,
    /// How often one takes over the voice of the other, and how often each of them takes over any.
    after: HashMap<(usize, usize), f64>,
    takes: HashMap<usize, f64>,
    voices: Vec<Voice>,
    /// Whether the composer has said how far to the side they are.
    told: bool,
}

/// Roughly how loud a sound is when its volume is full.
fn loudness(sound: &Sound) -> f32 {
    match sound {
        Sound::Pcm { now: Some(now), .. } => {
            let step = (now.len / 512).max(1);
            let part = now.data.get(now.start..now.start + now.len).unwrap_or_default().iter().step_by(step);
            let n = part.len().max(1) as f32;
            (part.map(|v| v * v).sum::<f32>() / n).sqrt()
        }
        Sound::Silence => 0.0,
        _ => 0.4,
    }
}

impl Usher {
    /// `notes` last for `long` seconds. Voice by voice, `sides` is where the Amiga has them, and `depths` how far away.
    pub fn hear(&mut self, notes: &[Option<Note>], long: f64, sides: &[f32], depths: &[f32]) {
        self.voices.resize(self.voices.len().max(notes.len()), Voice::default());
        let mut now: Vec<(usize, f64)> = Vec::new();
        for (c, (note, v)) in notes.iter().zip(&mut self.voices).enumerate() {
            let Some(note) = note else { continue };
            match &note.sound {
                Sound::Pcm { now, then, .. } => {
                    if let Some(now) = now {
                        *v = Voice { loud: loudness(&note.sound), left: Some(now.len as f64), ..*v };
                    }
                    if then.as_ref().is_some_and(|t| t.len > 0) {
                        v.left = None;
                    }
                }
                other => *v = Voice { loud: loudness(other), left: None, ..*v },
            }
            if note.who == 0 || v.left.is_some_and(|l| l <= 0.0) {
                continue;
            }
            if let (Some(left), Sound::Pcm { speed, .. }) = (&mut v.left, &note.sound) {
                *left -= speed * long;
            }
            let much = long * f64::from(note.gain * v.loud).powi(2);
            if much <= 0.0 {
                continue;
            }
            let i = self.players.iter().position(|p| p.who == note.who).unwrap_or_else(|| {
                self.players.push(Player { who: note.who, ..Player::default() });
                self.players.len() - 1
            });
            let (side, channel) = note.seat.map_or((sides.get(c).copied().unwrap_or(0.0), c), |s| (s.pan, s.channel));
            self.told |= note.seat.is_some();
            let p = &mut self.players[i];
            p.much += much;
            p.side += much * f64::from(side);
            p.wide += much * f64::from(side * side);
            p.far += much * f64::from(depths[channel % depths.len()]);
            p.high += much * f64::from(note.heard.max(20.0)).log2();
            p.drum += if note.tone == 0.0 { much } else { 0.0 };
            p.long += long;
            p.notes += f64::from(u8::from(note.start || note.struck));
            now.push((i, much));
            if let Some(b) = v.last.replace(i).filter(|b| *b != i) {
                *self.after.entry((i.min(b), i.max(b))).or_default() += 1.0;
                [i, b].into_iter().for_each(|i| *self.takes.entry(i).or_default() += 1.0);
            }
        }
        for (n, &(a, much)) in now.iter().enumerate() {
            for &(b, other) in now[..n].iter().filter(|(b, _)| *b != a) {
                *self.together.entry((a.min(b), a.max(b))).or_default() += much.min(other);
            }
        }
    }

    pub fn seat(self) -> Chairs {
        let mut order: Vec<usize> = (0..self.players.len()).collect();
        order.sort_by(|a, b| self.players[*b].much.total_cmp(&self.players[*a].much));
        order.truncate(MOST);
        let Some(first) = order.first() else { return Chairs::default() };
        let most = self.players[*first].much;
        // Where each would like to sit: to the side, and how far away.
        let wish = |i: usize| {
            let p = &self.players[i];
            let (side, high) = ((p.side / p.much) as f32, 2f64.powf(p.high / p.much) as f32);
            let side = if self.told { side } else { side * (0.7 + 0.55 * smoothstep(150.0, 2000.0, high)) };
            let short = p.drum > 0.5 * p.much || p.long < 0.15 * p.notes;
            [side, if short { 0.2 } else { 0.75 - 0.45 * (p.much / most).powf(0.25) as f32 }]
        };
        let near = |a: usize, b: usize| {
            let both = self.together.get(&(a.min(b), a.max(b))).copied().unwrap_or(0.0);
            // Those that take turns in a voice would be in the same spot on the Amiga.
            let turns = self.after.get(&(a.min(b), a.max(b))).map_or(0.0, |n| n / self.takes[&a].min(self.takes[&b]));
            let (a, b) = (self.players[a].much, self.players[b].much);
            // Somebody loud does not move for somebody soft.
            (0.3 + 2.0 * (both / a.min(b)).min(1.0) as f32 + 2.0 * turns as f32) * (b / a).min(1.0).sqrt() as f32
        };
        let mut chairs: Vec<(usize, [f32; 2])> = Vec::with_capacity(order.len());
        // The loudest first. Then each may think again, now that everybody has a chair.
        for round in 0..4 {
            for (n, &i) in order.iter().enumerate() {
                let want = wish(i);
                let others: Vec<(f32, [f32; 2])> = chairs.iter().filter(|(b, _)| *b != i).map(|(b, at)| (near(i, *b), *at)).collect();
                let price = |[side, far]: [f32; 2]| {
                    let away = ((side - want[0]) / 0.45).powi(2) + ((far - want[1]) / 0.3).powi(2) + if side * want[0] < -0.01 && want[0].abs() > 0.3 { 4.0 } else { 0.0 };
                    away + others.iter().map(|(much, at)| much * (-0.5 * (((side - at[0]) / 0.3).powi(2) + ((far - at[1]) / 0.25).powi(2))).exp()).sum::<f32>()
                };
                let sides: Vec<f32> = if self.told { vec![want[0]] } else { (-12..=12).map(|s| s as f32 * 0.1).collect() };
                let best = sides.iter().flat_map(|s| (1..=8).map(|d| [*s, d as f32 * 0.1])).min_by(|a, b| price(*a).total_cmp(&price(*b))).unwrap_or(want);
                if round == 0 { chairs.push((i, best)) } else { chairs[n].1 = best }
            }
        }
        // As far away as they were, all in all, so that the room is as strong as before.
        let all: f64 = order.iter().map(|&i| self.players[i].much).sum();
        let far = order.iter().map(|&i| self.players[i].far).sum::<f64>() / all;
        let mut more = 0.0;
        for _ in 0..8 {
            let is = chairs.iter().map(|(i, at)| self.players[*i].much * f64::from((at[1] + more).clamp(NEAREST, FARTHEST))).sum::<f64>() / all;
            more += (far - is) as f32;
        }
        // And about as wide, though not at the price of all of them ending at the walls. Bass is in the middle anyway.
        let mut wider = 1.0;
        if !self.told {
            let part = |i: usize| self.players[i].much * f64::from(0.1 + smoothstep(90.0, 350.0, 2f64.powf(self.players[i].high / self.players[i].much) as f32));
            let was: f64 = chairs.iter().map(|&(i, _)| part(i) * self.players[i].wide / self.players[i].much).sum();
            for _ in 0..8 {
                let is: f64 = chairs.iter().map(|&(i, at)| part(i) * f64::from((at[0] * wider).clamp(-WIDEST, WIDEST)).powi(2)).sum();
                wider = (wider * (was / is.max(1e-9)).sqrt() as f32).clamp(0.8, 1.2);
            }
        }
        let mut out = Chairs::default();
        for (chair, (i, [side, depth])) in out.0.iter_mut().zip(chairs) {
            *chair = Chair { who: self.players[i].who, side: (side * wider).clamp(-WIDEST, WIDEST), depth: (depth + more).clamp(NEAREST, FARTHEST) };
        }
        out
    }
}

/// For measuring: who has which chair, and how often an instrument begins a note on another side than its last one.
pub fn explain(song: &crate::Song, subsong: usize, chairs: &Chairs) -> Vec<String> {
    let mut front = super::front(song, super::Mode::Clean, &super::Quality::Live.grade(48_000).for_notes(), subsong, 0);
    let (mut usher, sides) = (Usher::default(), song.sides(subsong));
    let (mut clocks, mut last): (u64, HashMap<u32, (f32, f32)>) = (0, HashMap::new());
    let (mut playing, mut before): (Vec<u32>, Vec<f32>) = (Vec::new(), Vec::new());
    let mut count = [0usize; 4];
    // Those that are not alone: begun together, softer than the one that still sounds, and the rest. Then how often
    // another instrument takes over a voice, and how often it has another place there.
    let (mut why, mut taken) = ([0usize; 3], [0usize; 2]);
    front.hurry(true);
    while (clocks as f64) < 600.0 * front.clock() && front.loops() == 0 {
        let Some(c) = front.advance() else { break };
        clocks += c;
        let notes = front.notes();
        usher.hear(&notes, c as f64 / front.clock(), sides, &super::modern::DEPTHS);
        playing.resize(notes.len(), 0);
        before.resize(notes.len(), 0.0);
        for (c, n) in notes.iter().enumerate() {
            let Some(n) = n.as_ref().filter(|n| n.who != 0 && n.gain > 0.0 && (n.start || n.struck || n.who != playing[c])) else { continue };
            if playing[c] != 0 && playing[c] != n.who && n.seat.is_none() {
                taken[0] += 1;
                if let (Some(a), Some(b)) = (chairs.of(playing[c]), chairs.of(n.who)) {
                    taken[1] += usize::from((a.side - b.side).hypot(a.depth - b.depth) > 0.25);
                }
            }
            playing[c] = n.who;
            let voice = n.seat.map_or(sides.get(c).copied().unwrap_or(0.0), |s| s.pan);
            let sounds = |i: usize, o: &Note| o.who == n.who && o.gain > 0.0 && (o.start || usher.voices[i].left.is_none_or(|l| l > 0.0));
            let alone = !notes.iter().enumerate().any(|(i, o)| i != c && o.as_ref().is_some_and(|o| sounds(i, o)));
            if !alone {
                let with = || notes.iter().enumerate().filter(|(i, _)| *i != c).filter_map(|(i, o)| o.as_ref().filter(|o| sounds(i, o)));
                let louder = with().map(|o| o.gain).fold(0.0, f32::max);
                why[if with().any(|o| o.start) { 0 } else if n.gain < 0.7 * louder { 1 } else { 2 }] += 1;
            }
            let now = if n.seat.is_none() && alone { chairs.of(n.who).map_or(voice, |c| c.side) } else { voice };
            let old = last.insert(n.who, (voice, now)).unwrap_or((voice, now));
            count[0] += 1;
            count[1] += usize::from(alone);
            count[2] += usize::from((old.0 - voice).abs() > 0.3);
            count[3] += usize::from((old.1 - now).abs() > 0.3);
        }
    }
    let all: f64 = usher.players.iter().map(|p| p.much).sum();
    let mut players = usher.players.clone();
    players.sort_by(|a, b| b.much.total_cmp(&a.much));
    let mut out: Vec<String> = players.iter().take(14).map(|p| {
        let c = chairs.of(p.who).copied().unwrap_or_default();
        format!("{:7} {:5.1} % of the sound, {:6.0} Hz, {} side {:+.2} -> {:+.2}, depth {:.2} -> {:.2}", p.who, 100.0 * p.much / all, 2f64.powf(p.high / p.much), if p.drum > 0.5 * p.much { "drum " } else if p.long < 0.15 * p.notes { "short" } else { "     " }, p.side / p.much, c.side, p.far / p.much, c.depth)
    }).collect();
    let part = |n: usize| 100.0 * n as f64 / count[0].max(1) as f64;
    out.push(format!("not alone: {:.0} % begin together, {:.0} % are softer, {:.0} % other; {} times a voice is taken over, {:.0} % to another place", part(why[0]), part(why[1]), part(why[2]), taken[0], 100.0 * taken[1] as f64 / taken[0].max(1) as f64));
    // Of the time that two are heard together, how much they stand in about the same spot.
    let (mut both, mut near) = (0.0, [0.0; 2]);
    for (&(a, b), much) in &usher.together {
        let at = [a, b].map(|i| {
            let p = &usher.players[i];
            let was = [(p.side / p.much) as f32, (p.far / p.much) as f32];
            [was, chairs.of(p.who).map_or(was, |c| [c.side, c.depth])]
        });
        both += much;
        for (n, near) in near.iter_mut().enumerate() {
            *near += if (at[0][n][0] - at[1][n][0]).hypot(at[0][n][1] - at[1][n][1]) < 0.25 { *much } else { 0.0 };
        }
    }
    out.push(format!("two at a time stand in the same spot {:.0} % -> {:.0} %", 100.0 * near[0] / f64::max(both, 1e-9), 100.0 * near[1] / f64::max(both, 1e-9)));
    out.push(format!("{} instruments, {} notes, {:.0} % alone; {:.0} % on another side than the last one, {:.0} % with chairs", players.len(), count[0], part(count[1]), part(count[2]), part(count[3])));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Song;
    use std::sync::Arc;

    const SIDES: [f32; 4] = [-1.0, 1.0, 1.0, -1.0];
    const DEPTHS: [f32; 4] = [0.15, 0.7, 0.3, 0.55];

    /// A note of half a second at so many Hz.
    fn note(who: u32, hz: f32, gain: f32) -> Option<Note> {
        let wave = Arc::<[f32]>::from([0.5; 64]);
        Some(Note { heard: hz, tone: hz, gain, start: true, sound: Sound::Cycle { hz: hz.into(), from: wave.clone(), to: wave, span: [1.0; 2] }, seat: None, who, struck: false })
    }

    fn seated(song: &[Vec<Option<Note>>]) -> Chairs {
        let mut u = Usher::default();
        song.iter().for_each(|notes| u.hear(notes, 0.5, &SIDES, &DEPTHS));
        u.seat()
    }

    #[test]
    fn those_who_play_together_sit_apart_on_the_side_they_had() {
        let c = seated(&vec![vec![note(1, 900.0, 0.9), note(2, 900.0, 0.8), note(3, 900.0, 0.8), note(4, 900.0, 0.9)]; 20]);
        let at = |who| *c.of(who).unwrap();
        assert!(at(1).side < -0.2 && at(4).side < -0.2 && at(2).side > 0.2 && at(3).side > 0.2, "{c:?}");
        for (a, b) in [(1, 4), (2, 3)] {
            let (a, b) = (at(a), at(b));
            assert!((a.side - b.side).hypot(a.depth - b.depth) > 0.25, "{a:?} {b:?}");
        }
        assert!(c.of(0).is_none() && c.of(5).is_none() && !c.none());
    }

    #[test]
    fn bass_sits_nearer_to_the_middle_and_drums_near() {
        let mut drum = note(3, 1500.0, 0.6);
        drum.as_mut().unwrap().tone = 0.0;
        let c = seated(&vec![vec![note(1, 60.0, 0.9), note(2, 3000.0, 0.9), drum, note(4, 800.0, 0.2)]; 20]);
        let at = |who| *c.of(who).unwrap();
        assert!(at(1).side.abs() < at(2).side.abs(), "{c:?}");
        assert!(at(3).depth < at(4).depth, "{c:?}");
    }

    /// Whoever is in all voices belongs in the middle, and nobody at all is no trouble.
    #[test]
    fn nobody_and_everybody() {
        assert!(Usher::default().seat().none());
        assert!(seated(&[vec![None; 4], vec![note(0, 500.0, 1.0); 4], vec![note(1, 500.0, 0.0); 4]]).none());
        let c = seated(&vec![vec![note(7, 500.0, 0.5); 4]; 4]);
        assert!(c.of(7).unwrap().side.abs() < 0.15, "{c:?}");
        // More than there are chairs.
        let many: Vec<_> = (1..200).map(|n| vec![note(n, 100.0 + n as f32, 0.5), None, None, None]).collect();
        assert_eq!(seated(&many).all().count(), MOST);
    }

    /// Every format says who plays, no song makes a chair stand anywhere odd, and in songs for the PC the side is as the
    /// composer said.
    #[test]
    fn chairs_for_every_kind_of_song() {
        let mut heard = 0;
        for file in std::fs::read_dir(format!("{}/testdata", env!("CARGO_MANIFEST_DIR"))).unwrap() {
            let path = file.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            let Ok(song) = Song::load(&std::fs::read(&path).unwrap()) else { continue };
            if song.recorded() || !name.starts_with("demo") && !name.starts_with("torture1") {
                continue;
            }
            let (_, c, ..) = super::super::listen(&song, 0, 20.0);
            for c in c.all() {
                assert!(c.side.abs() <= WIDEST && (NEAREST..=FARTHEST).contains(&c.depth), "{name}: {c:?}");
            }
            if name.starts_with("demo") {
                assert!(c.all().count() > 1, "{name}: {c:?}");
                heard += 1;
            }
        }
        assert!(heard >= 11, "{heard}");
    }
}
