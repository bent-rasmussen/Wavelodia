//! The parts of Enhanced that are turned on and off one by one, for not everybody wants all of them.
use crate::text;
use wavelodia::engine::{Analysis, Options, chairs::Chairs, written::Written};

pub struct Part {
    /// What it is called where it is written down.
    key: &'static str,
    pub name: &'static str,
    pub hint: &'static str,
    /// Whether it does anything to modules, and to recordings.
    works: [bool; 2],
    /// Whether it is on until somebody says otherwise.
    usual: bool,
    /// How much it usually changes, 1-3; measured as told of in docs/techniques.md.
    pub weight: u8,
}

const fn part(key: &'static str, (name, hint): (&'static str, &'static str), works: [bool; 2], weight: u8) -> Part {
    Part { key, name, hint, works, usual: true, weight }
}

pub const PARTS: [Part; 12] = [
    part("balance", text::BALANCE, [true; 2], 3),
    part("movement", text::MOVEMENT, [true, false], 1),
    part("varied hits", text::VARIED_HITS, [true, false], 2),
    part("placed echoes", text::PLACED_ECHOES, [true, false], 2),
    part("written echoes", text::WRITTEN_ECHOES, [true, false], 1),
    part("ringing drums", text::RINGING_DRUMS, [true, false], 1),
    // Hard to hear in most songs, and how a drum goes on is a guess.
    Part { usual: false, ..part("full tails", text::FULL_TAILS, [true, false], 1) },
    part("fixed places", text::FIXED_PLACES, [true, false], 3),
    part("clean loops", text::CLEAN_LOOPS, [true, false], 1),
    // It takes some of the breath with it, so it has to be asked for.
    Part { usual: false, ..part("less hiss", text::LESS_HISS, [true, false], 1) },
    // Only a few songs have any of them.
    Part { usual: false, ..part("rebuilt synths", text::REBUILT, [true, false], 3) },
    part("new treble", text::TREBLE, [false, true], 2),
];

/// The order they are shown in, column by column: what usually changes most comes first, and otherwise as above.
pub fn shown() -> [usize; PARTS.len()] {
    let mut order = std::array::from_fn(|i| i);
    order.sort_by_key(|&i| std::cmp::Reverse(PARTS[i].weight));
    order
}

/// Which of them are on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Better(pub [bool; PARTS.len()]);

impl Default for Better {
    fn default() -> Self {
        Self(std::array::from_fn(|i| PARTS[i].usual))
    }
}

impl Better {
    pub fn on(self, o: Options, a: &Analysis) -> Options {
        let [balance, movement, variation, placed, written, ringing, full_tails, places, clean_loops, less_hiss, rebuilt, treble] = self.0;
        let nothing = Options { tone: [0.0; 5], edge: [0.0; 2], chairs: Chairs::default(), written: Written::default(), ..o };
        Options { chairs: if places { a.chairs } else { nothing.chairs }, written: if written { a.written } else { nothing.written }, tone: if balance { a.tone } else { nothing.tone }, edge: if treble { a.edge } else { nothing.edge }, struck: a.struck, usual: a.usual, movement, variation, placed, ringing, full_tails, clean_loops, less_hiss, rebuilt, ..o }
    }

    /// Why one of them does nothing to this kind of song, if so.
    pub fn idle(which: usize, recorded: bool) -> Option<&'static str> {
        (!PARTS[which].works[usize::from(recorded)]).then_some(if recorded { text::VOICES_ONLY } else { text::RECORDINGS_ONLY })
    }

    /// How many are on, of how many that do something to this kind of song.
    pub fn count(self, recorded: bool) -> (usize, usize) {
        let mut able = (0..PARTS.len()).filter(|&i| Self::idle(i, recorded).is_none()).map(|i| self.0[i]);
        able.try_fold((0, 0), |(on, all), v| Some((on + usize::from(v), all + 1))).unwrap_or_default()
    }

    /// Turns off all that do something to this kind of song, or on if none of them is.
    pub fn turn_all(&mut self, recorded: bool) {
        let on = self.count(recorded).0 == 0;
        (0..PARTS.len()).filter(|&i| Self::idle(i, recorded).is_none()).for_each(|i| self.0[i] = on);
    }

    pub fn write(self) -> String {
        PARTS.iter().zip(self.0).map(|(p, on)| format!("{} = {}\n", p.key, if on { "on" } else { "off" })).collect()
    }

    /// What is missing or makes no sense is as it is from the beginning.
    pub fn read(text: &str) -> Self {
        let said = |p: &Part| text.lines().filter_map(|l| l.split_once('=')).filter(|(name, _)| name.trim() == p.key).find_map(|(_, v)| match v.trim() {
            "on" => Some(true),
            "off" => Some(false),
            _ => None,
        });
        Self(std::array::from_fn(|i| said(&PARTS[i]).unwrap_or(PARTS[i].usual)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_chosen_is_remembered() {
        for n in 0..1 << PARTS.len() {
            let b = Better(std::array::from_fn(|i| n >> i & 1 == 1));
            assert_eq!(Better::read(&b.write()), b);
        }
        for text in ["", "movement", "movement = maybe\n\n= off\n", "\u{0}==="] {
            assert_eq!(Better::read(text), Better::default());
        }
        assert_eq!((Better::default().count(false), Better::default().count(true)), ((8, 11), (2, 2)));
    }

    #[test]
    fn all_are_turned_off_and_on_at_once() {
        for (recorded, able, others) in [(false, 11, 1), (true, 2, 10)] {
            let before = Better::default();
            let mut b = before;
            for on in [0, able, 0] {
                b.turn_all(recorded);
                assert_eq!(b.count(recorded), (on, able));
                // What does nothing here is not touched.
                assert_eq!((0..PARTS.len()).filter(|&i| Better::idle(i, recorded).is_some() && b.0[i] == before.0[i]).count(), others);
            }
        }
    }

    /// A module with one voice, where each note comes again three rows later and softer.
    fn echoing() -> Vec<u8> {
        let mut b = vec![0u8; 20 + 31 * 30];
        b[42..50].copy_from_slice(&[3, 232, 0, 64, 0, 0, 3, 232]);
        b.extend([1, 127]);
        b.extend([0; 128]);
        b.extend(b"M.K.");
        let mut notes = [0u8; 1024];
        for n in 0..16 {
            let [high, low] = [428u16, 381, 339, 285, 320][n % 5].to_be_bytes();
            for (row, loud) in [(n * 4, 64), (n * 4 + 3, 20)] {
                notes[row * 16..][..4].copy_from_slice(&[high, low, 0x1c, loud]);
            }
        }
        b.extend(notes);
        b.extend((0..2000).map(|i| (i % 40 * 5 - 100) as i8 as u8));
        b
    }

    #[test]
    fn each_turns_off_its_own_part_and_no_other() {
        let read = |bytes: &[u8]| wavelodia::engine::analyse(&wavelodia::Song::load(bytes).map_err(|e| e.to_string()).unwrap(), 0);
        let a = Analysis { tone: [1.0; 5], edge: [2.0; 2], written: read(&echoing()).written, ..read(include_bytes!("../../testdata/demo.mod")) };
        assert!(!a.chairs.none() && !a.written.none());
        let told = |b: Better| {
            let o = b.on(Options::default(), &a);
            [o.tone == a.tone, o.movement, o.variation, o.placed, o.written == a.written, o.ringing, o.full_tails, o.chairs == a.chairs, o.clean_loops, o.less_hiss, o.rebuilt, o.edge == a.edge]
        };
        assert_eq!(told(Better::default()), Better::default().0);
        for i in 0..PARTS.len() {
            let mut b = Better([true; PARTS.len()]);
            b.0[i] = false;
            assert_eq!(told(b), b.0);
        }
    }
}
