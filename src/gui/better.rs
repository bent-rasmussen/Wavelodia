//! The parts of Enhanced that are turned on and off one by one, for not everybody wants all of them.
use crate::text;
use wavelodia::engine::{Analysis, Options, chairs::Chairs, work::Work, written::Written};

pub struct Part {
    /// What it is called in the settings. It stays when the name in the window changes, so that nobody loses what he chose, and an older
    /// program reads it too.
    pub key: &'static str,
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

pub const PARTS: [Part; 19] = [
    part("balance", text::BALANCE, [true; 2], 3),
    part("movement", text::MOVEMENT, [true, false], 1),
    part("varied hits", text::VARIED_HITS, [true, false], 2),
    part("placed echoes", text::EARLY_REFLECTIONS, [true, false], 2),
    part("written echoes", text::DISTANT_ECHOES, [true, false], 1),
    part("ringing drums", text::RINGING_DRUMS, [true, false], 1),
    // Hard to hear in most songs, and how a drum goes on is a guess.
    Part { usual: false, ..part("full tails", text::FULL_TAILS, [true, false], 1) },
    part("fixed places", text::FIXED_PLACES, [true, false], 3),
    part("clean loops", text::CLICK_FREE_LOOPS, [true, false], 1),
    // Somebody may want the beat of a loop.
    Part { usual: false, ..part("flowing loops", text::FLOWING_LOOPS, [true, false], 1) },
    // It takes some of the breath with it, so it has to be asked for.
    Part { usual: false, ..part("less hiss", text::LESS_HISS, [true, false], 1) },
    // It is heard at soft places at most.
    Part { usual: false, ..part("fresh hiss", text::STEADY_HISS, [true, false], 1) },
    // The composer heard it otherwise.
    Part { usual: false, ..part("true tuning", text::TRUE_TUNING, [true, false], 1) },
    Part { usual: false, ..part("rebuilt synths", text::REBUILT, [true, false], 3) },
    // Only a few songs have any of them.
    part("both sides", text::STEREO_SAMPLES, [true, false], 2),
    // What was cut off is a guess.
    Part { usual: false, ..part("full peaks", text::FULL_PEAKS, [true, false], 1) },
    part("new treble", text::TREBLE, [false, true], 2),
    // A matter of taste. It stands last here, and is shown after what it belongs to.
    Part { usual: false, ..part("fuller synths", text::FULLER_SYNTHS, [true, false], 2) },
    Part { usual: false, ..part("separate voices", text::STEREO_SYNTHS, [true, false], 2) },
];

/// Where among them the one is that has a list of its own.
pub const REBUILT: usize = 13;
/// Those that do nothing without that.
pub const FULLER: usize = 17;
pub const APART: usize = 18;

/// What one of them finds to do in a song, whether it is on or not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Does {
    Nothing,
    Something,
    /// In so many of all samples.
    In(usize, usize),
    /// It would do something if Rebuilt synths was on.
    Waits,
}

/// The same for all of `PARTS`, with so much room. Less than half a decibel of balance nobody hears. If synths are `rebuilt`, nothing
/// is left to do in samples that they make from the beginning.
pub fn does(a: &Analysis, w: &Work, room: f32, rebuilt: bool) -> [Does; PARTS.len()] {
    let some = |is: bool| if is { Does::Something } else { Does::Nothing };
    let of = |n: usize| if n > 0 { Does::In(n, w.sounds) } else { Does::Nothing };
    let waits = |n: usize| if n > 0 && !rebuilt { Does::Waits } else { of(n) };
    let [loops, hiss, fresh, flows, tails, peaks] = w.gone.map(|n| if rebuilt { n } else { 0 });
    [some(a.tone.iter().any(|t| t.abs() >= 0.5)), some(w.movement), some(w.varied), some(room > 0.0), some(!a.written.none()), some(w.ringing), of(w.tails - tails), some(!a.chairs.none()), of(w.loops - loops), of(w.flows - flows), of(w.hiss - hiss), of(w.fresh - fresh), some(w.untrue), of(w.rebuilt), of(w.stereo), of(w.peaks - peaks), some(a.edge[0] > 0.0), waits(w.fuller), waits(w.several)]
}

/// The order they are shown in, column by column: what usually changes most comes first, and otherwise as above. One
/// that belongs to another comes right after it.
pub fn shown() -> [usize; PARTS.len()] {
    let mut order = std::array::from_fn(|i| i);
    let place = |i| if matches!(i, FULLER | APART) { REBUILT } else { i };
    order.sort_by_key(|&i| (std::cmp::Reverse(PARTS[place(i)].weight), place(i)));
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
        let [balance, movement, variation, placed, written, ringing, full_tails, places, clean_loops, flowing_loops, less_hiss, fresh_hiss, true_tuning, rebuilt, both_sides, full_peaks, treble, fuller, voices] = self.0;
        let nothing = Options { tone: [0.0; 5], edge: [0.0; 2], chairs: Chairs::default(), written: Written::default(), ..o };
        Options { chairs: if places { a.chairs } else { nothing.chairs }, written: if written { a.written } else { nothing.written }, tone: if balance { a.tone } else { nothing.tone }, edge: if treble { a.edge } else { nothing.edge }, struck: a.struck, usual: a.usual, movement, variation, placed, ringing, full_tails, clean_loops, flowing_loops, less_hiss, fresh_hiss, true_tuning, rebuilt, fuller, voices, both_sides, full_peaks, ..o }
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

    /// How many of those that are on find something to do.
    pub fn busy(self, recorded: bool, does: &[Does; PARTS.len()]) -> usize {
        (0..PARTS.len()).filter(|&i| self.0[i] && Self::idle(i, recorded).is_none() && !matches!(does[i], Does::Nothing | Does::Waits)).count()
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
        assert_eq!([REBUILT, FULLER, APART].map(|i| PARTS[i].key), ["rebuilt synths", "fuller synths", "separate voices"]);
        // One after the other in the list.
        assert!(shown().windows(3).any(|w| w == [REBUILT, FULLER, APART]));
        for text in ["", "movement", "movement = maybe\n\n= off\n", "\u{0}==="] {
            assert_eq!(Better::read(text), Better::default());
        }
        assert_eq!((Better::default().count(false), Better::default().count(true)), ((9, 18), (2, 2)));
    }

    /// Everybody who had them by other names has this in his settings. If one of these is changed, it is forgotten what he chose.
    #[test]
    fn what_was_chosen_under_an_old_name_stays_so() {
        for (old, now) in [("placed echoes", "Early reflections"), ("written echoes", "Distant echoes"), ("clean loops", "Click-free loops"), ("fresh hiss", "Steady hiss"), ("separate voices", "Stereo synths"), ("both sides", "Stereo samples")] {
            let i = PARTS.iter().position(|p| p.name == now).unwrap();
            for (said, on) in [("on", true), ("off", false)] {
                let mut b = Better::default();
                b.0[i] = on;
                assert_eq!(Better::read(&format!("balance = on\n{old} = {said}\n")), b, "{now}");
                assert!(b.write().contains(&format!("{old} = {said}\n")), "{now}");
            }
        }
    }

    /// An exported file has to name every one of them, also those that come later.
    #[test]
    fn a_file_tells_which_are_on() {
        let folder = std::fs::read_dir(format!("{}/testdata", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let songs: Vec<Analysis> = folder.filter_map(|f| wavelodia::Song::open(&f.unwrap().path()).ok()).filter(|s| !s.recorded()).map(|s| wavelodia::engine::analyse(&s, 0)).collect();
        let chairs = songs.iter().map(|a| a.chairs).find(|c| !c.none()).unwrap();
        let written = songs.iter().map(|a| a.written).find(|w| !w.none()).unwrap();
        let a = Analysis { tone: [1.0; 5], edge: [9000.0, 6.0], chairs, written, ..Analysis::default() };
        let told = |b: Better, recorded| wavelodia::tags::improved(&b.on(Options::default(), &a), recorded);
        for (i, p) in PARTS.iter().enumerate() {
            let alone = Better(std::array::from_fn(|n| n == i));
            // Without the synthesizer there is nothing for these.
            let works = |recorded: bool| p.works[usize::from(recorded)] && !matches!(i, FULLER | APART);
            for (recorded, works) in [(false, works(false)), (true, works(true))] {
                assert_eq!(told(alone, recorded), if works { vec![p.name.to_lowercase()] } else { vec![] }, "{} {recorded}", p.name);
            }
        }
        assert_eq!(told(Better(std::array::from_fn(|n| matches!(n, REBUILT | FULLER | APART))), false), [REBUILT, FULLER, APART].map(|i| PARTS[i].name.to_lowercase()));
        assert!(told(Better([false; PARTS.len()]), false).is_empty());
    }

    #[test]
    fn those_with_nothing_to_do_are_told_apart() {
        let a = Analysis { tone: [0.0, 0.4, 0.0, -0.6, 0.0], ..Analysis::default() };
        let w = Work { movement: true, sounds: 9, loops: 2, rebuilt: 9, ..Work::default() };
        let now = does(&a, &w, 1.0, false);
        let working = |now: [Does; PARTS.len()]| (0..PARTS.len()).filter(|&i| now[i] != Does::Nothing).map(|i| PARTS[i].key).collect::<Vec<_>>();
        assert_eq!(working(now), ["balance", "movement", "placed echoes", "clean loops", "rebuilt synths"]);
        assert_eq!((now[8], now[REBUILT]), (Does::In(2, 9), Does::In(9, 9)));
        assert_eq!(working(does(&Analysis::default(), &Work::default(), 0.0, true)), [""; 0]);
        // Hiss of a sample that a synthesizer makes from the beginning.
        let w = Work { sounds: 3, hiss: 2, rebuilt: 1, gone: [0, 1, 0, 0, 0, 0], ..Work::default() };
        assert_eq!([false, true].map(|on| does(&a, &w, 0.0, on)[10]), [Does::In(2, 3), Does::In(1, 3)]);
        // One that needs another says so, and does nothing until then.
        let w = Work { sounds: 9, rebuilt: 5, fuller: 4, several: 1, ..Work::default() };
        let both = [false, true].map(|on| does(&a, &w, 0.0, on));
        assert_eq!(both.map(|d| [d[FULLER], d[APART]]), [[Does::Waits; 2], [Does::In(4, 9), Does::In(1, 9)]]);
        let on = Better(std::array::from_fn(|i| i == FULLER));
        assert_eq!(both.map(|d| on.busy(false, &d)), [0, 1]);
        // Rebuilt synths are off until somebody turns them on.
        let mut b = Better::default();
        assert_eq!((b.busy(false, &now), b.count(false).0, b.busy(true, &now)), (4, 9, 1));
        b.0[REBUILT] = true;
        assert_eq!(b.busy(false, &now), 5);
    }

    #[test]
    fn all_are_turned_off_and_on_at_once() {
        for (recorded, able, others) in [(false, 18, 1), (true, 2, 17)] {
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
            [o.tone == a.tone, o.movement, o.variation, o.placed, o.written == a.written, o.ringing, o.full_tails, o.chairs == a.chairs, o.clean_loops, o.flowing_loops, o.less_hiss, o.fresh_hiss, o.true_tuning, o.rebuilt, o.both_sides, o.full_peaks, o.edge == a.edge, o.fuller, o.voices]
        };
        assert_eq!(told(Better::default()), Better::default().0);
        for i in 0..PARTS.len() {
            let mut b = Better([true; PARTS.len()]);
            b.0[i] = false;
            assert_eq!(told(b), b.0);
        }
    }
}
