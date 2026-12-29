//! Echoes that the composer wrote note by note.
//!
//! The Amiga had no echo, so composers wrote their own: the same notes again a few rows later, softer, often in the gaps
//! of the melody itself. From the chip they come from the same spot as the melody and with all of its treble. A real echo
//! has been further, and the walls and the air have taken some of its treble. So here they stand further back.
//!
//! A softer note is not always an echo; it may be a soft stroke. An echo says again what was said, so the song is looked
//! through first: where at least `LEAST` notes in a row in a voice repeat the notes a fixed number of rows before, softer,
//! and not all at one pitch, they are echoes, and that instrument has echoes at that distance.
use super::front::{Note, Place, Sound};
use std::collections::{HashMap, HashSet, VecDeque};

/// Instruments and distances that are remembered.
const MOST: usize = 24;
/// The longest distance, in rows. What comes back after a whole bar is the tune itself.
const REACH: u64 = 12;
/// So many notes in a row have to be echoes, with no more than so many others between them, nor so many rows.
const LEAST: usize = 3;
const OTHERS: usize = 2;
const GAP: u64 = 24;
/// How loud an echo is at most, against what it repeats.
const SOFTER: f32 = 0.76;
/// How far apart two pitches may be. Some echoes are a little out of tune on purpose.
const NEAR: f64 = 0.01;
/// So many are needed in a song, and so large a part of all softer repeats of that instrument at that distance.
const ENOUGH: usize = 6;
const SURE: f64 = 0.5;
/// And so large a part of what that instrument has at the distance where it has most.
const BESIDE: f64 = 0.125;

/// `Note::who`, and how many rows after a note its echo comes.
type Habit = (u32, u8);

/// Which instruments have echoes, and how late they are. Nobody has any at first.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Written([Habit; MOST]);

impl Written {
    pub fn all(&self) -> impl Iterator<Item = &Habit> {
        self.0.iter().take_while(|h| h.1 != 0)
    }

    pub fn none(&self) -> bool {
        self.0[0].1 == 0
    }
}

/// A note that has begun.
#[derive(Debug, Clone, Copy)]
struct Begun {
    row: u64,
    voice: usize,
    who: u32,
    pitch: f64,
    gain: f32,
    /// 0 for a note, 1 for its echo, 2 for the echo of that.
    times: u8,
}

impl Begun {
    fn repeats(&self, other: &Self) -> bool {
        self.who == other.who && (self.pitch - other.pitch).abs() <= other.pitch * NEAR && self.gain <= other.gain * SOFTER
    }
}

/// Counts rows, for the place in the song says nothing about how many have passed.
#[derive(Default)]
struct Rows {
    last: Option<Place>,
    row: u64,
}

impl Rows {
    fn begun(&mut self, notes: &[Option<Note>], place: Place) -> Vec<Begun> {
        if self.last.is_some_and(|l| l != place) {
            self.row += 1;
        }
        self.last = Some(place);
        notes.iter().enumerate().filter_map(|(voice, note)| {
            let note = note.as_ref().filter(|n| (n.start || n.struck) && n.gain > 0.0 && n.who != 0)?;
            let pitch = match &note.sound {
                // Drums have none, and a softer stroke on one is no echo.
                Sound::Pcm { speed, now: Some(_), .. } if note.tone > 0.0 => *speed,
                Sound::Cycle { hz, .. } => *hz,
                Sound::Synth(shot) => shot.hz,
                _ => return None,
            };
            Some(Begun { row: self.row, voice, who: note.who, pitch, gain: note.gain, times: 0 })
        }).collect()
    }
}

/// Looks through a song before it is played.
#[derive(Default)]
pub struct Reader {
    rows: Rows,
    all: Vec<Begun>,
}

impl Reader {
    pub fn hear(&mut self, notes: &[Option<Note>], place: Place) {
        self.all.extend(self.rows.begun(notes, place));
    }

    pub fn read(self) -> Written {
        let mut at: HashMap<(u64, u32), Vec<usize>> = HashMap::new();
        let mut voices: HashMap<usize, Vec<usize>> = HashMap::new();
        for (i, n) in self.all.iter().enumerate() {
            at.entry((n.row, n.who)).or_default().push(i);
            voices.entry(n.voice).or_default().push(i);
        }
        let mut found: Vec<(Habit, Vec<usize>)> = Vec::new();
        for rows in 1..=REACH {
            let repeats = |i: usize| {
                let n = &self.all[i];
                n.row.checked_sub(rows).and_then(|r| at.get(&(r, n.who))).is_some_and(|b| b.iter().any(|&b| n.repeats(&self.all[b])))
            };
            let mut echoes: HashSet<usize> = HashSet::new();
            let mut softer: HashMap<u32, usize> = HashMap::new();
            for voice in voices.values() {
                let mut run: Vec<usize> = Vec::new();
                let mut others = 0;
                let mut close = |run: &mut Vec<usize>| {
                    let one = run.first().map_or(0.0, |&i| self.all[i].pitch);
                    if run.len() >= LEAST && run.iter().any(|&i| (self.all[i].pitch - one).abs() > one * NEAR) {
                        echoes.extend(run.iter());
                    }
                    run.clear();
                };
                for &i in voice {
                    let far = run.last().is_some_and(|&l| self.all[i].row - self.all[l].row > GAP);
                    if repeats(i) {
                        *softer.entry(self.all[i].who).or_default() += 1;
                        if far {
                            close(&mut run);
                        }
                        run.push(i);
                        others = 0;
                    } else {
                        others += 1;
                        if others > OTHERS || far {
                            close(&mut run);
                        }
                    }
                }
                close(&mut run);
            }
            for (who, all) in softer {
                let own: Vec<usize> = echoes.iter().copied().filter(|&i| self.all[i].who == who).collect();
                if own.len() >= ENOUGH && own.len() as f64 >= SURE * all as f64 {
                    found.push(((who, rows as u8), own));
                }
            }
        }
        found.sort_by_key(|(habit, own)| (std::cmp::Reverse(own.len()), *habit));
        // A tune that comes back to a pitch seems to have echoes at other distances too. Those are the same notes again.
        let mut known: HashSet<usize> = HashSet::new();
        let mut most: HashMap<u32, usize> = HashMap::new();
        found.retain(|((who, _), own)| {
            let new = own.iter().filter(|i| !known.contains(i)).count();
            let most = *most.entry(*who).or_insert(own.len()) as f64;
            let new = new >= ENOUGH && new as f64 >= (SURE * own.len() as f64).max(BESIDE * most);
            if new {
                known.extend(own);
            }
            new
        });
        let mut out = Written::default();
        out.0.iter_mut().zip(found).for_each(|(o, (habit, _))| *o = habit);
        out
    }
}

/// Knows the echoes when they come.
pub struct Echoes {
    written: Written,
    rows: Rows,
    lately: VecDeque<Begun>,
}

impl Echoes {
    pub fn new(written: Written) -> Self {
        Self { written, rows: Rows::default(), lately: VecDeque::new() }
    }

    /// Voice by voice: 0 for what is no echo, 1 for an echo, 2 for the echo of an echo, and so on.
    pub fn hear(&mut self, notes: &[Option<Note>], place: Place) -> Vec<u8> {
        let mut out = vec![0; notes.len()];
        let begun = self.rows.begun(notes, place);
        while self.lately.front().is_some_and(|b| b.row + REACH < self.rows.row) {
            self.lately.pop_front();
        }
        for mut n in begun {
            let source = |&(who, rows): &Habit| {
                let row = n.row.checked_sub(rows.into()).filter(|_| who == n.who)?;
                self.lately.iter().filter(|b| b.row == row && n.repeats(b)).map(|b| b.times).max()
            };
            n.times = self.written.all().filter_map(source).max().map_or(0, |t| t.saturating_add(1));
            out[n.voice] = n.times;
            self.lately.push_back(n);
        }
        out
    }
}

/// How far away the echo of somebody at `depth` is, where 1 is as far as anybody sits.
pub fn further(depth: f32, times: u8) -> f32 {
    depth + (1.0 - depth).max(0.0) * match times {
        0 => 0.0,
        1 => 0.7,
        _ => 1.0,
    }
}

/// How much more of its treble it has lost, on top of what the distance takes. It goes with more of the room.
pub fn duller(times: u8) -> f32 {
    [0.0, 0.4, 0.5][usize::from(times.min(2))]
}

/// For measuring: how many notes a song begins the first time round, in at most ten minutes, and how many of them are echoes.
pub fn count(song: &crate::Song, subsong: usize, written: Written) -> [usize; 2] {
    let mut front = super::front(song, super::Mode::Clean, &super::Quality::Live.grade(48_000).for_notes(), subsong, 0);
    let (mut echoes, mut clocks, mut count) = (Echoes::new(written), 0, [0; 2]);
    front.hurry(true);
    while (clocks as f64) < 600.0 * front.clock() && front.loops() == 0 {
        let Some(c) = front.advance().filter(|_| front.loops() == 0) else { break };
        clocks += c;
        let notes = front.notes();
        count[1] += echoes.hear(&notes, front.place()).iter().filter(|t| **t > 0).count();
        count[0] += notes.iter().flatten().filter(|n| (n.start || n.struck) && n.gain > 0.0).count();
    }
    count
}

#[cfg(test)]
mod tests {
    use super::super::front::Stretch;
    use super::*;
    use std::sync::Arc;

    /// Rows with what each voice begins there: who, pitch and volume.
    type Tune = Vec<Vec<Option<(u32, f64, f32)>>>;

    fn notes(row: &[Option<(u32, f64, f32)>], tone: f32) -> Vec<Option<Note>> {
        let data: Arc<[f32]> = vec![0.5; 8].into();
        row.iter().map(|v| v.map(|(who, speed, gain)| {
            let now = Some(Stretch { data: data.clone(), start: 0, len: 8 });
            Note { heard: 400.0, tone, gain, start: true, sound: Sound::Pcm { speed, now, then: None, part: 0.0, own: None, side: None }, seat: None, who, struck: false }
        })).collect()
    }

    fn place(row: usize) -> Place {
        Place { position: row / 64, row: row % 64 }
    }

    /// What is written in the song, and what is found while it plays.
    fn play(tune: &Tune, tone: f32) -> (Written, Vec<Vec<u8>>) {
        let mut reader = Reader::default();
        for (r, row) in tune.iter().enumerate() {
            reader.hear(&notes(row, tone), place(r));
        }
        let written = reader.read();
        let mut echoes = Echoes::new(written);
        (written, tune.iter().enumerate().map(|(r, row)| echoes.hear(&notes(row, tone), place(r))).collect())
    }

    const TUNE: [f64; 8] = [8000.0, 9000.0, 10_000.0, 8000.0, 12_000.0, 10_600.0, 9000.0, 10_000.0];

    #[test]
    fn a_tune_between_its_own_echoes_is_told_apart() {
        // A note on every fourth row, and three rows after each its echo in the same voice.
        let tune: Tune = (0..128).map(|r| vec![match r % 4 {
            0 => Some((5, TUNE[r / 4 % 8], 1.0)),
            3 => Some((5, TUNE[r / 4 % 8], 0.4)),
            _ => None,
        }]).collect();
        let (written, found) = play(&tune, 400.0);
        assert_eq!(written.all().collect::<Vec<_>>(), [&(5, 3)]);
        for (r, f) in found.iter().enumerate() {
            assert_eq!(f[0], u8::from(r % 4 == 3), "row {r}");
        }
        // Drums are left alone.
        assert!(play(&tune, 0.0).0.none());
    }

    #[test]
    fn the_echo_of_an_echo_is_further_away() {
        let mut tune: Tune = vec![vec![None; 3]; 140];
        for n in 0..32 {
            for (voice, gain) in [1.0, 0.5, 0.25].into_iter().enumerate() {
                tune[n * 4 + voice * 2][voice] = Some((9, TUNE[n % 8], gain));
            }
        }
        let (written, found) = play(&tune, 400.0);
        assert!(written.all().any(|h| *h == (9, 2)));
        for n in 1..32 {
            assert_eq!([0, 1, 2].map(|v| found[n * 4 + v * 2][v]), [0, 1, 2], "note {n}");
        }
        assert!(further(0.3, 0) == 0.3 && further(0.3, 1) > 0.7 && further(0.3, 2) > further(0.3, 1) && further(0.3, 200) <= 1.0);
        assert!(duller(0) == 0.0 && duller(1) < duller(2) && duller(2) == duller(200));
    }

    #[test]
    fn soft_strokes_are_no_echoes() {
        // One pitch, loud and soft in turn, as a bass or a hi-hat has it.
        let pulse: Tune = (0..128).map(|r| vec![(r % 2 == 0).then_some((3, 8000.0, if r % 4 == 0 { 1.0 } else { 0.5 }))]).collect();
        assert!(play(&pulse, 400.0).0.none());
        // A tune that is loud and soft, but says nothing again until long after.
        let tune: Tune = (0..128).map(|r| vec![Some((3, 6000.0 * 1.06f64.powi((r * 5 % 17) as i32), if r % 2 == 0 { 1.0 } else { 0.5 }))]).collect();
        assert!(play(&tune, 400.0).0.none());
        assert!(play(&Vec::new(), 400.0).0.none());
        // A figure that goes round with its echo beside it, and then goes on softer. Only what is beside it is an echo.
        let figure = |r: usize| TUNE[r % 8] * 1.01f64.powi((r % 8) as i32);
        let tune: Tune = (0..128).map(|r| vec![Some((3, figure(r), if r < 64 { 1.0 } else { 0.7 })), (r > 0).then(|| (3, figure(r - 1), if r <= 64 { 0.5 } else { 0.35 }))]).collect();
        let (written, found) = play(&tune, 400.0);
        assert_eq!(written.all().collect::<Vec<_>>(), [&(3, 1)]);
        assert!(found.iter().skip(1).all(|f| *f == [0, 1]), "{found:?}");
    }
}
