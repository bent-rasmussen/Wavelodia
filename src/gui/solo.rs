//! Which voices of the song are to be heard: S for those that are heard alone, M for those that are not.
use wavelodia::Audible;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Solo {
    alone: u64,
    silent: u64,
}

fn bit(voice: usize) -> u64 {
    1u64.checked_shl(voice as u32).unwrap_or(0)
}

impl Solo {
    /// Hears this voice alone, together with others that are chosen so, or no longer. `only` takes the others away, and
    /// pressed once more it lets all be heard.
    pub fn solo(&mut self, voice: usize, only: bool) {
        let b = bit(voice);
        *self = match only {
            true if self.alone == b => Self::default(),
            true => Self { alone: b, silent: 0 },
            // Whoever wants to hear it does not want it silent.
            false => Self { alone: self.alone ^ b, silent: self.silent & !b },
        };
    }

    pub fn mute(&mut self, voice: usize) {
        let b = bit(voice);
        *self = Self { alone: self.alone & !b, silent: self.silent ^ b };
    }

    pub fn is_alone(self, voice: usize) -> bool {
        self.alone & bit(voice) != 0
    }

    pub fn is_silent(self, voice: usize) -> bool {
        self.silent & bit(voice) != 0
    }

    pub fn has(self, voice: usize) -> bool {
        self.heard().has(voice)
    }

    pub fn heard(self) -> Audible {
        Audible::only(|v| if self.alone != 0 { self.is_alone(v) } else { !self.is_silent(v) })
    }

    /// Those that are heard, as a file may be called; nothing if that is all of them.
    pub fn named(self, voices: &[usize]) -> Option<String> {
        let (on, off): (Vec<usize>, Vec<usize>) = voices.iter().partition(|v| self.has(**v));
        let list = |all: Vec<usize>| all.iter().map(|v| (v + 1).to_string()).collect::<Vec<_>>().join("+");
        match (on.len(), off.len()) {
            (_, 0) => None,
            (0, _) => Some("silent".into()),
            (a, b) if b < a => Some(format!("without CH {}", list(off))),
            _ => Some(format!("CH {}", list(on))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on(s: Solo) -> Vec<usize> {
        (0..4).filter(|v| s.has(*v)).collect()
    }

    #[test]
    fn solo_and_mute_go_together() {
        let mut s = Solo::default();
        assert_eq!((on(s), s.named(&[0, 1, 2, 3])), (vec![0, 1, 2, 3], None));
        s.mute(1);
        assert_eq!((on(s), s.named(&[0, 1, 2, 3]).unwrap().as_str()), (vec![0, 2, 3], "without CH 2"));
        s.solo(1, false);
        assert_eq!(on(s), [1], "what is muted is heard when somebody wants it alone");
        s.solo(3, false);
        assert_eq!((on(s), s.named(&[0, 1, 2, 3]).unwrap().as_str()), (vec![1, 3], "CH 2+4"));
        s.mute(3);
        assert_eq!(on(s), [1]);
        s.solo(1, false);
        assert_eq!(on(s), [0, 1, 2], "the one that was muted stays so");
        s.solo(2, true);
        assert_eq!(on(s), [2]);
        // From one to the next, and it takes S off those that have it.
        s.solo(0, false);
        s.solo(3, true);
        assert_eq!((on(s), s.is_alone(0), s.is_alone(2)), (vec![3], false, false));
        s.solo(3, true);
        assert_eq!(s, Solo::default());
        // One that nobody sees is not counted.
        s.mute(1);
        assert_eq!((s.named(&[0, 2]), s.named(&[0, 1]).unwrap().as_str()), (None, "CH 1"));
        s.mute(63);
        assert!(!s.has(63) && s.has(0));
    }
}
