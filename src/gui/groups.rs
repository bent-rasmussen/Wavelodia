//! Groups of knobs that can be switched off together. The knobs stay where they are, and count again when the group is on.
use crate::better::{Better, PARTS};
use wavelodia::engine::{Options, Stage};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Group {
    Space,
    Tone,
    Stage,
    /// Everything in the list of enhancements.
    Better,
}

const NAMES: [&str; 4] = ["space", "tone", "stage", "enhancements"];

/// Which of them are on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Groups([bool; NAMES.len()]);

impl Default for Groups {
    fn default() -> Self {
        Self([true; NAMES.len()])
    }
}

impl Groups {
    pub fn has(self, g: Group) -> bool {
        self.0[g as usize]
    }

    pub fn set(&mut self, g: Group, on: bool) {
        self.0[g as usize] = on;
    }

    /// Those that a preset has something to say about.
    pub fn for_preset(self) -> Self {
        Self([true, true, true, self.has(Group::Better)])
    }

    /// What is heard while the knobs stand like this.
    pub fn heard(self, mut o: Options, better: Better) -> (Options, Better) {
        if !self.has(Group::Space) {
            // Not mono: as wide as the song has it.
            let usual = Options::default();
            (o.width, o.amiga_width, o.depth, o.room) = (usual.width, usual.amiga_width, 0.0, 0.0);
        }
        if !self.has(Group::Tone) {
            (o.bass, o.body, o.strings, o.punch) = (0.0, 0.0, 0.0, 0.0);
        }
        if !self.has(Group::Stage) {
            o.stage = Stage::Off;
        }
        (o, if self.has(Group::Better) { better } else { Better([false; PARTS.len()]) })
    }

    /// The names of those that are off.
    pub fn write(self) -> String {
        let off: Vec<_> = NAMES.iter().zip(self.0).filter(|(_, on)| !on).map(|(n, _)| *n).collect();
        off.join(", ")
    }

    pub fn read(text: &str) -> Self {
        Self(NAMES.map(|n| !text.split(',').any(|t| t.trim() == n)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavelodia::preset::Sound;

    #[test]
    fn a_group_that_is_off_is_not_heard_and_the_others_are() {
        let o = Options { width: 0.9, amiga_width: 0.3, depth: 0.8, room: 1.7, bass: 0.5, body: 0.4, strings: 0.2, punch: 0.6, stage: Stage::Triode, warmth: 0.7, ..Options::default() };
        let all = Better([true; PARTS.len()]);
        let told = |g: Groups| {
            let (n, b) = g.heard(o, all);
            [(n.width, n.amiga_width, n.depth, n.room) == (0.9, 0.3, 0.8, 1.7), (n.bass, n.body, n.strings, n.punch) == (0.5, 0.4, 0.2, 0.6), n.stage == Stage::Triode, b == all]
        };
        assert_eq!(told(Groups::default()), [true; 4]);
        assert!(Sound::of(&Groups::default().heard(o, all).0) == Sound::of(&o));
        for n in 0..16 {
            let g = Groups(std::array::from_fn(|i| n >> i & 1 == 1));
            assert_eq!((told(g), Groups::read(&g.write())), (g.0, g));
        }
        let (n, b) = Groups([false; 4]).heard(o, all);
        assert_eq!((n.width, n.amiga_width, n.depth, n.room), (0.6, 1.0, 0.0, 0.0));
        assert_eq!((n.bass, n.body, n.strings, n.punch, n.stage, b.count(false).0), (0.0, 0.0, 0.0, 0.0, Stage::Off, 0));
        for text in ["", ",", "spaces", "\u{0}"] {
            assert_eq!(Groups::read(text), Groups::default());
        }
    }
}
