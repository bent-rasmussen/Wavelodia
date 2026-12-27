//! Whether the voices are placed around the head. Headphones and loudspeakers each have their own answer, for what is
//! right for one is wrong for the other; the one that is used is that of what the sound comes out of.

/// For loudspeakers, and for headphones.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ears([bool; 2]);

impl Default for Ears {
    fn default() -> Self {
        Self([false, true])
    }
}

const KEYS: [&str; 2] = ["with loudspeakers", "with headphones"];

impl Ears {
    pub fn on(self, worn: bool) -> bool {
        self.0[usize::from(worn)]
    }

    pub fn choose(&mut self, worn: bool, on: bool) {
        self.0[usize::from(worn)] = on;
    }

    pub fn write(self) -> String {
        KEYS.iter().zip(self.0).map(|(k, on)| format!("{k} = {}\n", if on { "on" } else { "off" })).collect()
    }

    pub fn read(text: &str) -> Self {
        let said = |key: &str| text.lines().filter_map(|l| l.split_once('=')).filter(|(k, _)| k.trim() == key).find_map(|(_, v)| match v.trim() {
            "on" => Some(true),
            "off" => Some(false),
            _ => None,
        });
        let usual = Self::default().0;
        Self(std::array::from_fn(|i| said(KEYS[i]).unwrap_or(usual[i])))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_has_its_own_answer() {
        let mut e = Ears::default();
        assert_eq!((e.on(false), e.on(true)), (false, true));
        // Somebody who does not like it in headphones, and has not said anything of loudspeakers.
        e.choose(true, false);
        assert_eq!((e.on(false), e.on(true)), (false, false));
        for e in [[false, false], [false, true], [true, false], [true, true]].map(Ears) {
            assert_eq!(Ears::read(&e.write()), e);
        }
        for text in ["", "with headphones", "with headphones = perhaps", "= on\n\u{0}"] {
            assert_eq!(Ears::read(text), Ears::default());
        }
    }
}
