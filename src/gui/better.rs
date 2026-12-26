//! The parts of Enhanced that are turned on and off one by one, for not everybody wants all of them.
use crate::text;
use wavelodia::engine::{Analysis, Options, chairs::Chairs};

pub struct Part {
    /// What it is called where it is written down.
    key: &'static str,
    pub name: &'static str,
    pub hint: &'static str,
    /// Whether it does anything to modules, and to recordings.
    works: [bool; 2],
}

const fn part(key: &'static str, (name, hint): (&'static str, &'static str), works: [bool; 2]) -> Part {
    Part { key, name, hint, works }
}

pub const PARTS: [Part; 7] = [
    part("balance", text::BALANCE, [true; 2]),
    part("movement", text::MOVEMENT, [true, false]),
    part("varied hits", text::VARIED_HITS, [true, false]),
    part("placed echoes", text::PLACED_ECHOES, [true, false]),
    part("fixed places", text::FIXED_PLACES, [true, false]),
    part("clean loops", text::CLEAN_LOOPS, [true, false]),
    part("new treble", text::TREBLE, [false, true]),
];

/// Which of them are on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Better(pub [bool; PARTS.len()]);

impl Default for Better {
    fn default() -> Self {
        Self([true; PARTS.len()])
    }
}

impl Better {
    pub fn on(self, o: Options, a: &Analysis) -> Options {
        let [balance, movement, variation, placed, places, clean_loops, treble] = self.0;
        let nothing = Options { tone: [0.0; 5], edge: [0.0; 2], chairs: Chairs::default(), ..o };
        Options { chairs: if places { a.chairs } else { nothing.chairs }, tone: if balance { a.tone } else { nothing.tone }, edge: if treble { a.edge } else { nothing.edge }, movement, variation, placed, clean_loops, ..o }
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

    pub fn write(self) -> String {
        PARTS.iter().zip(self.0).map(|(p, on)| format!("{} = {}\n", p.key, if on { "on" } else { "off" })).collect()
    }

    /// What is missing or makes no sense is on, as it is from the beginning.
    pub fn read(text: &str) -> Self {
        let said = |p: &Part| text.lines().filter_map(|l| l.split_once('=')).filter(|(name, _)| name.trim() == p.key).find_map(|(_, v)| match v.trim() {
            "on" => Some(true),
            "off" => Some(false),
            _ => None,
        });
        Self(std::array::from_fn(|i| said(&PARTS[i]).unwrap_or(true)))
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
        assert_eq!((Better::default().count(false), Better::default().count(true)), ((6, 6), (2, 2)));
    }

    #[test]
    fn each_turns_off_its_own_part_and_no_other() {
        let song = wavelodia::Song::load(include_bytes!("../../testdata/demo.mod")).map_err(|e| e.to_string()).unwrap();
        let a = Analysis { tone: [1.0; 5], edge: [2.0; 2], ..wavelodia::engine::analyse(&song, 0) };
        assert!(!a.chairs.none());
        let told = |b: Better| {
            let o = b.on(Options::default(), &a);
            [o.tone == a.tone, o.movement, o.variation, o.placed, o.chairs == a.chairs, o.clean_loops, o.edge == a.edge]
        };
        assert_eq!(told(Better::default()), Better::default().0);
        for i in 0..PARTS.len() {
            let mut b = Better([true; PARTS.len()]);
            b.0[i] = false;
            assert_eq!(told(b), b.0);
        }
    }
}
