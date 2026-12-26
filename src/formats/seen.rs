//! Finds out when a song that jumps back into itself starts over.

/// Where the song has gone on from: positions and rows it jumped to or ran on into. Nothing in these
/// songs remembers more than that, so the second time around it will do the same again.
#[derive(Default)]
pub struct Seen(Vec<(usize, usize)>);

impl Seen {
    /// Tells whether the song has come this way before, and if so begins anew.
    pub fn again(&mut self, position: usize, row: usize) -> bool {
        let again = self.0.contains(&(position, row));
        if again {
            self.0.clear();
        }
        self.0.push((position, row));
        again
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }
}
