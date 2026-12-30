//! What a voice has just played, for those who mix it in again a little later.

/// So many points of a voice are worked out at a time. What does not depend on the point before can then be done for several at
/// once, and all that is needed for it stays close at hand.
pub const PIECE: usize = 256;

pub struct Past {
    /// All of it twice, one after the other, so that any stretch is in one piece.
    line: Vec<f32>,
    at: usize,
}

impl Past {
    /// `most` is the furthest that anybody looks back.
    pub fn new(most: usize) -> Self {
        Self { line: vec![0.0; 2 * (most + PIECE).next_power_of_two()], at: 0 }
    }

    /// The next points, `PIECE` at most.
    pub fn hear(&mut self, x: &[f32]) {
        let size = self.line.len() / 2;
        let (now, rest) = x.split_at(x.len().min(size - self.at));
        for line in self.line.chunks_exact_mut(size) {
            line[self.at..][..now.len()].copy_from_slice(now);
            line[..rest.len()].copy_from_slice(rest);
        }
        self.at = (self.at + x.len()) & (size - 1);
    }

    /// Of the `n` points that were heard last, what lies `late` points before each.
    pub fn before(&self, n: usize, late: usize) -> &[f32] {
        let size = self.line.len() / 2;
        &self.line[(self.at + 2 * size - n - late) & (size - 1)..][..n]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_finds_what_was_heard_however_it_came() {
        let mut p = Past::new(300);
        let (mut heard, mut n) = (vec![0.0f32; 300], 1);
        for _ in 0..200 {
            n = n * 7 % 257;
            let from = heard.len();
            heard.extend((from..from + n).map(|i| i as f32));
            p.hear(&heard[from..]);
            for late in [0, 1, 2, 99, 300] {
                assert_eq!(p.before(n, late), &heard[from - late..heard.len() - late], "{n} points, {late} back");
            }
        }
    }
}
