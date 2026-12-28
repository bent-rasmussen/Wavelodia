//! How the knobs and switches stood, so that the program sounds the next time as it did when it was left. What is told
//! in files of their own is not here: the enhancements and the headphones.
use crate::SIDES;
use crate::groups::Groups;
use wavelodia::engine::{Amiga, Mode, Options, Quality};
use wavelodia::preset::{Preset, Sound};

#[derive(Clone, Debug, PartialEq)]
pub struct Knobs {
    pub mode: Mode,
    /// The preset that was chosen last. The knobs may have been turned since.
    pub preset: String,
    pub sound: Sound,
    pub amiga: Amiga,
    pub amiga_width: f32,
    pub best: bool,
    pub repeat: bool,
    /// Whether the program goes on playing when it opens.
    pub resume: bool,
    /// Whether it writes down what is played.
    pub remember: bool,
    /// Whether the old sound plays on until the new one is ready.
    pub steady: bool,
    pub volume: f32,
    /// Of files.
    pub finish: Quality,
    /// How wide the list of songs is.
    pub list: f32,
    /// Which groups of knobs are on.
    pub groups: Groups,
}

const MODES: [Mode; 3] = [Mode::Original, Mode::Clean, Mode::Enhanced];
const AMIGAS: [(&str, Amiga); 2] = [("1200", Amiga::A1200), ("500", Amiga::A500)];
const FILES: [(&str, Quality); 3] = [("quick", Quality::Live), ("best", Quality::Best), ("maximum", Quality::Utmost)];
const ANSWERS: [(&str, bool); 2] = [("on", true), ("off", false)];

fn called<T: Copy + PartialEq>(all: &[(&'static str, T)], what: T) -> &'static str {
    all.iter().find(|a| a.1 == what).map_or("", |a| a.0)
}

impl Knobs {
    pub fn write(&self) -> String {
        format!(
            "mode = {}\npreset = {}\nsound = {}\namiga = {}\namiga width = {:.3}\nbest live = {}\nrepeat = {}\nvolume = {:.3}\nfiles = {}\nlist = {:.0}\nplay at start = {}\nremember = {}\nkeep playing = {}\noff = {}\n",
            self.mode.name(), self.preset, self.sound.write(), called(&AMIGAS, self.amiga), self.amiga_width, called(&ANSWERS, self.best),
            called(&ANSWERS, self.repeat), self.volume, called(&FILES, self.finish), self.list, called(&ANSWERS, self.resume), called(&ANSWERS, self.remember), called(&ANSWERS, self.steady), self.groups.write(),
        )
    }

    /// What is missing or makes no sense is as in `self`.
    pub fn read(self, text: &str) -> Self {
        let value = |key: &str| text.lines().filter_map(|l| l.split_once('=')).find(|(k, _)| k.trim() == key).map(|(_, v)| v.trim());
        fn one<T: Copy>(all: &[(&str, T)], said: Option<&str>, usual: T) -> T {
            all.iter().find(|a| Some(a.0) == said).map_or(usual, |a| a.1)
        }
        let number = |key, [least, most]: [f32; 2], usual| value(key).and_then(|v| v.parse::<f32>().ok()).filter(|v| (least..=most).contains(v)).unwrap_or(usual);
        let part = |key, usual| number(key, [0.0, 1.0], usual);
        Self {
            mode: one(&MODES.map(|m| (m.name(), m)), value("mode"), self.mode),
            sound: value("sound").map_or(self.sound, Sound::read),
            amiga: one(&AMIGAS, value("amiga"), self.amiga),
            amiga_width: part("amiga width", self.amiga_width),
            best: one(&ANSWERS, value("best live"), self.best),
            repeat: one(&ANSWERS, value("repeat"), self.repeat),
            resume: one(&ANSWERS, value("play at start"), self.resume),
            remember: one(&ANSWERS, value("remember"), self.remember),
            steady: one(&ANSWERS, value("keep playing"), self.steady),
            volume: part("volume", self.volume),
            finish: one(&FILES, value("files"), self.finish),
            groups: value("off").map_or(self.groups, Groups::read),
            list: number("list", SIDES, self.list),
            preset: value("preset").map_or(self.preset, str::to_owned),
        }
    }

    pub fn on(&self, o: Options) -> Options {
        Options { amiga: self.amiga, amiga_width: self.amiga_width, quality: if self.best { Quality::Best } else { Quality::Live }, ..self.sound.on(o) }
    }

    /// Which preset that was; the first if it is gone.
    pub fn place(&self, all: &[Preset]) -> usize {
        all.iter().position(|p| p.name == self.preset).unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavelodia::preset;

    fn usual() -> Knobs {
        let o = preset::first(Options::default());
        Knobs { mode: Mode::Enhanced, preset: "Neutral".into(), sound: Sound::of(&o), amiga: o.amiga, amiga_width: 1.0, best: false, resume: false, remember: true, steady: false, repeat: false, volume: 0.8, finish: Quality::Best, list: 380.0, groups: Groups::default() }
    }

    #[test]
    fn all_stands_as_it_was_left() {
        let presets = preset::built_in();
        for (i, p) in presets.iter().enumerate() {
            for (n, mode) in MODES.into_iter().enumerate() {
                let k = Knobs { mode, preset: p.name.clone(), sound: p.sound, amiga: AMIGAS[i % 2].1, amiga_width: 0.25, best: i % 3 == 0, resume: i % 2 == 0, remember: i % 2 == 1, steady: i % 3 == 1, repeat: i % 2 == 1, volume: 0.125 * i as f32, finish: FILES[n].1, list: 200.0 + 40.0 * i as f32, groups: Groups::read(["", "tone", "space, stage"][n]) };
                let again = usual().read(&k.write());
                assert_eq!((again.place(&presets), &again), (i, &k));
                let o = again.on(Options::default());
                assert!(Sound::of(&o) == p.sound && o.amiga == k.amiga && o.amiga_width == 0.25 && (o.quality == Quality::Best) == k.best);
            }
        }
    }

    #[test]
    fn what_makes_no_sense_is_as_usual() {
        for text in ["", "mode", "mode = loud\nvolume = 7\namiga = 4000\nlist = 5\n", "volume = NaN\namiga width = -1\nrepeat = perhaps\n= on\n", "\u{0}=\u{1}\nfiles =\n"] {
            assert_eq!(usual().read(text), usual(), "{text:?}");
        }
        // A preset that somebody has taken away.
        assert_eq!(usual().read("preset = Gone").place(&preset::built_in()), 0);
        // Of the knobs, only what is wrong is as usual.
        assert_eq!(usual().read("volume = 0.5\nmode = nonsense"), Knobs { volume: 0.5, ..usual() });
    }
}
