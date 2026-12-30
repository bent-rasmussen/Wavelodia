//! What a song has written down, for whoever wants to show it as its tracker did.
use crate::Song;
use crate::formats::pt;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Note {
    #[default]
    None,
    /// Half tones above C-0.
    Key(u8),
    /// Something is written that is no note.
    Unknown,
}

/// A command and its value, as they are written and as ProTracker would write what the player does with them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Command {
    pub written: (u8, u8),
    /// None if the player it was made for takes no notice of it.
    pub does: Option<(u8, u8)>,
}

/// What one voice has in one row.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Cell {
    pub note: Note,
    /// Counted from 1.
    pub sample: Option<u8>,
    pub command: Option<Command>,
}

/// A song position after position.
pub struct Score<'a> {
    song: &'a pt::Song,
}

impl Song {
    /// Nothing for those that have no rows, and for those that cannot be shown yet.
    pub fn score(&self) -> Option<Score<'_>> {
        match self {
            Self::Pt(song) => Some(Score { song }),
            _ => None,
        }
    }
}

impl Score<'_> {
    pub fn voices(&self) -> usize {
        4
    }

    pub fn positions(&self) -> usize {
        self.song.positions()
    }

    /// Which pattern a position plays.
    pub fn pattern(&self, position: usize) -> Option<usize> {
        self.song.pattern(position)
    }

    pub fn rows(&self, _position: usize) -> usize {
        pt::ROWS
    }

    /// Empty where there is nothing.
    pub fn cell(&self, position: usize, row: usize, voice: usize) -> Cell {
        self.song.cell(position, row, voice)
    }

    /// Where a command goes on that names a position.
    pub fn target(&self, position: u8) -> usize {
        Some(usize::from(position)).filter(|p| *p < self.positions()).unwrap_or(0)
    }

    /// A few commands do not mean the same in all programs.
    pub fn made_with(&self) -> pt::Tracker {
        self.song.made_with
    }

    /// So many rows before or after a place, over the ends of patterns. The song is not followed where it leaps.
    pub fn beside(&self, position: usize, row: usize, by: isize) -> Option<(usize, usize)> {
        let (mut position, mut row) = (position, row as isize + by);
        while row < 0 {
            position = position.checked_sub(1)?;
            row += self.rows(position) as isize;
        }
        while row >= self.rows(position) as isize {
            row -= self.rows(position) as isize;
            position += 1;
        }
        (position < self.positions()).then_some((position, row as usize))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A song with these signs whose first pattern begins with these notes in the first voice, and with two positions.
    fn song(sign: &[u8; 4], rows: &[[u16; 2]]) -> Song {
        let mut b = vec![0u8; pt::SIGNATURE + 4 + 2 * 1024];
        b[pt::SIGNATURE..][..4].copy_from_slice(sign);
        (b[950], b[953]) = (2, 1);
        for (r, [a, c]) in rows.iter().enumerate() {
            b[pt::SIGNATURE + 4 + 16 * r..][..2].copy_from_slice(&a.to_be_bytes());
            b[pt::SIGNATURE + 6 + 16 * r..][..2].copy_from_slice(&c.to_be_bytes());
        }
        Song::load(&b).unwrap()
    }

    fn cells(song: &Song, n: usize) -> Vec<Cell> {
        (0..n).map(|r| song.score().unwrap().cell(0, r, 0)).collect()
    }

    #[test]
    fn notes_have_the_names_of_the_tracker() {
        // C-1, C-2, B-3, one between two notes, one that is too high, and none.
        let rows = [856u16, 428, 113, 427, 50, 0].map(|p| [p, 0]);
        let [low, middle, high] = [Note::Key(12), Note::Key(24), Note::Key(47)];
        let of = |sign| cells(&song(sign, &rows), 6).iter().map(|c| c.note).collect::<Vec<_>>();
        // It takes the next one that is in its table.
        assert_eq!(of(b"M.K."), [low, middle, high, Note::Key(25), Note::Unknown, Note::None]);
        // This one plays every pitch as it is.
        assert_eq!(of(b"FLT4"), [low, middle, high, middle, Note::Key(61), Note::None]);
    }

    #[test]
    fn a_command_is_shown_as_written_and_told_as_played() {
        let rows = [[0xf000 | 428, 0xf906], [0, 0x0d32], [0, 0x0e93], [0, 0]];
        let all = |sign| cells(&song(sign, &rows), 4);
        let of = |sign| all(sign).iter().map(|c| c.command.map(|c| (c.written, c.does))).collect::<Vec<_>>();
        // It has room for more than there can be.
        assert_eq!([b"M.K.", b"FLT4"].map(|sign| all(sign)[0].sample), [Some(31), Some(255)]);
        assert_eq!(all(b"M.K.")[1].sample, None);
        let same = |c| Some((c, Some(c)));
        assert_eq!(of(b"M.K."), [same((9, 6)), same((13, 0x32)), same((14, 0x93)), None]);
        // It goes to the top, whatever is written.
        assert_eq!(of(b"N.T.")[1], Some(((13, 0x32), Some((13, 0)))));
        assert_eq!(of(b"FLT4"), [Some(((9, 6), None)), Some(((13, 0x32), Some((13, 0)))), Some(((14, 0x93), None)), None]);
    }

    #[test]
    fn rows_follow_each_other_over_the_ends_of_patterns() {
        let song = song(b"M.K.", &[]);
        let s = song.score().unwrap();
        assert_eq!((s.positions(), s.pattern(1), s.pattern(2)), (2, Some(1), None));
        assert_eq!([-1, 0, 63, 64, 127, 128].map(|by| s.beside(0, 0, by)), [None, Some((0, 0)), Some((0, 63)), Some((1, 0)), Some((1, 63)), None]);
        assert_eq!([s.beside(1, 2, -3), s.beside(9, 0, 0), s.beside(1, 0, -64)], [Some((0, 63)), None, Some((0, 0))]);
        // Nothing lies outside.
        assert_eq!([s.cell(7, 0, 0), s.cell(0, 64, 0), s.cell(0, 0, 4)], [Cell::default(); 3]);
    }
    /// Set `SONGS` to a file of paths. Goes through all that is written in them, and tells how much of it does nothing.
    #[test]
    #[ignore]
    fn all_that_is_written_can_be_read() {
        let list = std::fs::read_to_string(std::env::var("SONGS").unwrap()).unwrap();
        let mut found = std::collections::BTreeMap::<String, [usize; 6]>::new();
        for path in list.lines() {
            let Ok(song) = Song::open(path.as_ref()) else { continue };
            let Some(s) = song.score() else { continue };
            let n = found.entry(song.format(0).to_owned()).or_default();
            n[0] += 1;
            for (position, row, voice) in (0..s.positions()).flat_map(|p| (0..s.rows(p)).flat_map(move |r| (0..4).map(move |v| (p, r, v)))) {
                let c = s.cell(position, row, voice);
                n[1] += usize::from(matches!(c.note, Note::Key(_)));
                n[2] += usize::from(c.note == Note::Unknown);
                n[3] += usize::from(matches!(c.note, Note::Key(k) if !(12..48).contains(&k)));
                n[4] += usize::from(c.command.is_some());
                n[5] += usize::from(c.command.is_some_and(|c| c.does.is_none()));
            }
        }
        found.iter().for_each(|(f, [songs, notes, unknown, far, commands, nothing])| println!("{f}: {songs} songs, {notes} notes, {unknown} unknown and {far} outside three octaves, {commands} commands, {nothing} do nothing"));
        assert!(!found.is_empty());
    }
}
