//! Which songs the list is to show, written down for the next time. What is typed into the search is not: it is for once.
use crate::PLAYED;
use crate::songs::{Filter, Played, Songs, TOPS};

pub fn write(s: &Songs) -> String {
    let f = &s.filter;
    let some = |on: &[bool]| on.iter().enumerate().filter(|o| *o.1).map(|(i, _)| (i + 1).to_string()).collect::<Vec<_>>().join(" ");
    let yes = |on| if on { "yes" } else { "no" };
    let played = match f.played {
        Played::Any => String::new(),
        Played::Never => "never".to_owned(),
        Played::Within(days) => days.to_string(),
    };
    let [from, to] = f.tops.map(|i| TOPS[i]);
    format!(
        "stars = {}\nformats = {}\nkinds = {}\ntreble = {from} {to}\nplayed = {played}\nsizes = {}\nchip sound = {}\nvoices = {}\nrebuilt = {}\nopen = {}\n",
        s.stars, s.only.join(" "), some(&f.kinds), some(&f.sizes), some(&f.chips), some(&f.voices), yes(f.rebuilt), yes(f.open),
    )
}

/// What is missing or makes no sense leaves no song out.
pub fn read(text: &str, s: &mut Songs) {
    let value = |key: &str| text.lines().filter_map(|l| l.split_once('=')).find(|(k, _)| k.trim() == key).map_or("", |(_, v)| v.trim());
    fn some<const N: usize>(said: &str) -> [bool; N] {
        let all: Vec<usize> = said.split_whitespace().filter_map(|n| n.parse().ok()).collect();
        std::array::from_fn(|i| all.contains(&(i + 1)))
    }
    let top = |n: usize| value("treble").split_whitespace().nth(n).and_then(|v| v.parse::<f32>().ok()).and_then(|v| TOPS.iter().position(|t| *t == v));
    let usual = Filter::default();
    let played = match value("played") {
        "never" => Played::Never,
        days => days.parse().map_or(Played::Any, Played::Within),
    };
    s.stars = value("stars").parse().ok().filter(|n| *n <= 5).unwrap_or(0);
    s.only.clear();
    // The names of the formats are those that files have at their end.
    for format in value("formats").split_whitespace().filter_map(|f| Some(wavelodia::typed(&format!("song.{f}"))?.1)) {
        if !s.only.contains(&format) {
            s.only.push(format);
        }
    }
    s.filter = Filter {
        open: value("open") == "yes",
        kinds: some(value("kinds")),
        tops: match (top(0), top(1)) {
            (Some(from), Some(to)) if from < to => [from, to],
            _ => usual.tops,
        },
        // Only what there is a button for, or it could not be turned off.
        played: if PLAYED.contains(&played) { played } else { Played::Any },
        sizes: some(value("sizes")),
        chips: some(value("chip sound")),
        voices: some(value("voices")),
        rebuilt: value("rebuilt") == "yes",
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    fn back(s: &Songs) -> Songs {
        let mut new = Songs::default();
        read(&write(s), &mut new);
        new
    }

    #[test]
    fn filters_are_there_the_next_time() {
        let mut s = Songs::default();
        (s.stars, s.find) = (3, "once".into());
        s.only = vec!["AHX", "AON", "ML", "FC", "TFMX", "MOD", "IT", "XM", "S3M", "WAV", "FLAC", "MP3", "OGG"];
        s.filter = Filter { open: true, kinds: [true, false, true], tops: [8, 20], played: Played::Within(6), sizes: [true, false, false, false, true], chips: [false, true, false], voices: [false, false, false, true, true], rebuilt: true };
        let new = back(&s);
        assert_eq!((new.stars, &new.only, new.filter, new.find.as_str()), (3, &s.only, s.filter, ""));
        for played in PLAYED {
            s.filter = Filter { played, tops: [0, 5], ..Filter::default() };
            assert_eq!(back(&s).filter, s.filter);
        }
    }

    #[test]
    fn nothing_is_left_out_by_mistake() {
        assert!(!back(&Songs::default()).filtered());
        for text in ["", "stars = 9\nformats = XYZ\nkinds = 0 7 x\ntreble = 9 2\nplayed = 12\nsizes = 6\nopen", "treble = NaN inf\nplayed = -1"] {
            let mut s = Songs::default();
            (s.stars, s.only) = (2, vec!["ML"]);
            read(text, &mut s);
            assert!(!s.filtered(), "{text}");
        }
    }
}
