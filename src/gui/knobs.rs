//! How the knobs and switches stood, so that the program sounds the next time as it did when it was left. What is told
//! in files of their own is not here: the enhancements and the headphones.
use crate::{HIGH, SIDES};
use crate::groups::Groups;
use crate::history::Enough;
use crate::songs::{Arranged, Sort, Under};
use crate::theme::{Side, Theme};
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
    /// Whether songs come in no order.
    pub shuffle: bool,
    /// For how many seconds the next song is heard over the end of the one before.
    pub crossfade: f32,
    /// Whether the program goes on playing when it opens.
    pub resume: bool,
    /// Whether it writes down what is played.
    pub remember: bool,
    /// Whether the old sound plays on until the new one is ready.
    pub steady: bool,
    /// Whether it takes two clicks to play a song in the list.
    pub twice: bool,
    /// Which of `text::PANELS` are shown.
    pub panels: [bool; 3],
    /// Whether something moves in the diagrams until their curves are there.
    pub dots: bool,
    /// Whether something simpler plays while the computer is too busy.
    pub simpler: bool,
    /// Whether the pictures of the sound stand still when it needs the processor itself.
    pub gives_way: bool,
    /// Whether the program looks for a newer one of itself.
    pub daily: bool,
    /// Whether all songs are brought to the same loudness.
    pub even: bool,
    pub volume: f32,
    /// Whether there is more bass when it is down.
    pub fuller: bool,
    /// Whether the small player stays in front of other windows.
    pub small_in_front: bool,
    /// Of files.
    pub finish: Quality,
    pub bits: u16,
    /// When a song has been heard.
    pub enough: Enough,
    /// How wide the list of songs is.
    pub list: f32,
    /// How high the place with the keys is below it.
    pub player: f32,
    /// How it is arranged.
    pub arranged: Arranged,
    /// Which groups of knobs are on.
    pub groups: Groups,
    /// How the windows look.
    pub theme: Theme,
    pub side: Side,
}

const MODES: [Mode; 3] = [Mode::Original, Mode::Clean, Mode::Enhanced];
const AMIGAS: [(&str, Amiga); 2] = [("1200", Amiga::A1200), ("500", Amiga::A500)];
const FILES: [(&str, Quality); 3] = [("quick", Quality::Live), ("best", Quality::Best), ("maximum", Quality::Utmost)];
/// What can be chosen for `Enough`.
pub const SECONDS: [f32; 2] = [0.0, 3600.0];
/// What can be chosen in the settings. In the file it can be anything up to the last.
pub const CROSSFADES: [f32; 7] = [0.0, 1.0, 2.0, 3.0, 5.0, 8.0, 12.0];
pub const PERCENT: [f32; 2] = [0.0, 100.0];
const BITS: [(&str, u16); 2] = [("16", 16), ("24", 24)];
const UNDER: [(&str, Under); 3] = [("folder", Under::Folders), ("artist", Under::Artists), ("nothing", Under::Nothing)];
const SORTS: [(&str, Sort); 4] = [("name", Sort::Name), ("newest", Sort::Newest), ("format", Sort::Format), ("largest", Sort::Largest)];
/// By these names a theme is known in the file, and after `--theme`. Horizon, Giza and Nexus keep the names they had at first, so that whoever
/// has chosen one of them still has it.
pub const THEMES: [(&str, Theme); 6] = [("usual", Theme::Usual), ("a500", Theme::A500), ("glenz", Theme::Glenz), ("sand", Theme::Sand), ("sandstone", Theme::Stone), ("lamplight", Theme::Lamp)];
pub const TWO_SIDES: [(&str, Side); 4] = [("dark", Side::Dark), ("light", Side::Light), ("system", Side::System), ("day and night", Side::Sun)];
const ANSWERS: [(&str, bool); 2] = [("on", true), ("off", false)];

fn called<T: Copy + PartialEq>(all: &[(&'static str, T)], what: T) -> &'static str {
    all.iter().find(|a| a.1 == what).map_or("", |a| a.0)
}

impl Knobs {
    pub fn write(&self) -> String {
        format!(
            "mode = {}\npreset = {}\nsound = {}\namiga = {}\namiga width = {:.3}\nbest live = {}\nrepeat = {}\nshuffle = {}\ncrossfade = {:.1}\nvolume = {:.3}\nfiles = {}\nbits = {}\nheard after = {}\nheard percent = {}\nlist = {:.0}\nplayer = {:.0}\nplay at start = {}\nremember = {}\nkeep playing = {}\nsimpler when busy = {}\nvisuals pause when busy = {}\nlook for new versions = {}\ndouble click = {}\nspectrogram = {}\nspectrum = {}\nstereo image = {}\ndancing dots = {}\nequally loud = {}\nfuller bass = {}\nsmall player in front = {}\ngrouped by = {}\nsorted by = {}\nturned round = {}\ntheme = {}\ndark or light = {}\noff = {}\n",
            self.mode.name(), self.preset, self.sound.write(), called(&AMIGAS, self.amiga), self.amiga_width, called(&ANSWERS, self.best),
            called(&ANSWERS, self.repeat), called(&ANSWERS, self.shuffle), self.crossfade, self.volume, called(&FILES, self.finish), called(&BITS, self.bits), self.enough.seconds, self.enough.percent, self.list, self.player, called(&ANSWERS, self.resume), called(&ANSWERS, self.remember), called(&ANSWERS, self.steady), called(&ANSWERS, self.simpler), called(&ANSWERS, self.gives_way), called(&ANSWERS, self.daily), called(&ANSWERS, self.twice), called(&ANSWERS, self.panels[0]), called(&ANSWERS, self.panels[1]), called(&ANSWERS, self.panels[2]), called(&ANSWERS, self.dots), called(&ANSWERS, self.even), called(&ANSWERS, self.fuller), called(&ANSWERS, self.small_in_front), called(&UNDER, self.arranged.under), called(&SORTS, self.arranged.sort), called(&ANSWERS, self.arranged.turned), called(&THEMES, self.theme), called(&TWO_SIDES, self.side), self.groups.write(),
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
            shuffle: one(&ANSWERS, value("shuffle"), self.shuffle),
            crossfade: number("crossfade", [0.0, 12.0], self.crossfade),
            resume: one(&ANSWERS, value("play at start"), self.resume),
            remember: one(&ANSWERS, value("remember"), self.remember),
            steady: one(&ANSWERS, value("keep playing"), self.steady),
            twice: one(&ANSWERS, value("double click"), self.twice),
            panels: [("spectrogram", 0), ("spectrum", 1), ("stereo image", 2)].map(|(key, i)| one(&ANSWERS, value(key), self.panels[i])),
            dots: one(&ANSWERS, value("dancing dots"), self.dots),
            simpler: one(&ANSWERS, value("simpler when busy"), self.simpler),
            gives_way: one(&ANSWERS, value("visuals pause when busy"), self.gives_way),
            daily: one(&ANSWERS, value("look for new versions"), self.daily),
            even: one(&ANSWERS, value("equally loud"), self.even),
            fuller: one(&ANSWERS, value("fuller bass"), self.fuller),
            small_in_front: one(&ANSWERS, value("small player in front"), self.small_in_front),
            volume: part("volume", self.volume),
            finish: one(&FILES, value("files"), self.finish),
            bits: one(&BITS, value("bits"), self.bits),
            enough: Enough { seconds: number("heard after", SECONDS, self.enough.seconds), percent: number("heard percent", PERCENT, self.enough.percent) },
            theme: one(&THEMES, value("theme"), self.theme),
            side: one(&TWO_SIDES, value("dark or light"), self.side),
            groups: value("off").map_or(self.groups, Groups::read),
            list: number("list", SIDES, self.list),
            player: number("player", HIGH, self.player),
            arranged: Arranged { under: one(&UNDER, value("grouped by"), self.arranged.under), sort: one(&SORTS, value("sorted by"), self.arranged.sort), turned: one(&ANSWERS, value("turned round"), self.arranged.turned) },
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
        Knobs { mode: Mode::Enhanced, preset: "Neutral".into(), sound: Sound::of(&o), amiga: o.amiga, amiga_width: 1.0, best: false, resume: false, remember: true, steady: false, simpler: true, gives_way: true, daily: true, twice: true, panels: [true; 3], dots: true, even: false, fuller: false, small_in_front: true, repeat: false, shuffle: false, crossfade: 0.0, volume: 0.8, finish: Quality::Best, bits: 24, enough: Enough::default(), list: 380.0, player: 80.0, arranged: Arranged::default(), groups: Groups::default(), theme: Theme::Usual, side: Side::Dark }
    }

    #[test]
    fn a_theme_that_was_chosen_under_an_old_name_stays_so() {
        for (old, new) in [("sand", "Giza"), ("lamplight", "Nexus"), ("usual", "Horizon"), ("sandstone", "Sandstone")] {
            let (_, theme) = THEMES.into_iter().find(|t| t.0 == old).unwrap();
            let at = Theme::ALL.iter().position(|t| *t == theme).unwrap();
            assert_eq!(crate::text::THEMES[at], new);
        }
    }

    #[test]
    fn all_stands_as_it_was_left() {
        let presets = preset::built_in();
        for (i, p) in presets.iter().enumerate() {
            for (n, mode) in MODES.into_iter().enumerate() {
                let k = Knobs { mode, preset: p.name.clone(), sound: p.sound, amiga: AMIGAS[i % 2].1, amiga_width: 0.25, best: i % 3 == 0, resume: i % 2 == 0, remember: i % 2 == 1, steady: i % 3 == 1, simpler: i % 4 > 1, gives_way: i % 3 < 2, daily: i % 4 < 2, twice: i % 5 > 2, panels: [i % 2 == 0, i % 3 == 0, i % 5 == 0], dots: i % 5 < 2, even: i % 3 == 2, fuller: i % 4 == 1, small_in_front: i % 3 == 0, repeat: i % 2 == 1, shuffle: i % 4 == 2, crossfade: CROSSFADES[i % 7], volume: 0.125 * i as f32, finish: FILES[n].1, bits: BITS[i % 2].1, enough: Enough { seconds: 7.0 * i as f32, percent: i as f32 }, list: 200.0 + 40.0 * i as f32, player: 80.0 + 7.0 * i as f32, arranged: Arranged { under: UNDER[n].1, sort: SORTS[i % 4].1, turned: i % 2 == 1 }, groups: Groups::read(["", "tone", "space, stage"][n]), theme: THEMES[i % THEMES.len()].1, side: TWO_SIDES[i % 4].1 };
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
