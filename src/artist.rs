//! Who made a song. Hardly any format has a place for it, but collections are named "Artist - Title", and composers
//! signed their songs in the names of the samples. Nothing is better than somebody else, so what is not clear is left out.
use crate::song::{Song, title};
use std::path::Path;

/// Words that may stand before "by" when it tells who made the song.
const MADE: [&str; 34] = [
    "a", "and", "arranged", "coded", "composed", "created", "done", "is", "made", "mixed", "mod", "module", "msx", "music", "musix", "muzak", "performed", "song", "the", "this", "track",
    "tracked", "tracking", "tune", "was", "were", "written", "wrote", "zak", "zax", "produced", "tekno", "techno", "sound",
];
/// Where a name ends: at a group, an address or a year.
const ENDS: [&str; 6] = [" of ", " in ", " from ", " for ", " and the ", " on "];
/// Not a name, and two who took songs out of games and signed them.
const NOBODY: [&str; 16] = ["me", "myself", "us", "my", "mine", "we", "you", "the", "a", "an", "his", "her", "their", "gryzor", "asle", "mr.styckx"];
const LONGEST: usize = 40;

/// Where a name was found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Song,
    File,
    Samples,
}

/// From what the song says itself, or the name of its file, or the names of its samples.
pub fn artist(song: &Song, path: &Path) -> Option<String> {
    artist_from(song, path).map(|a| a.0)
}

/// The same, with the one of the three that told it.
pub fn artist_from(song: &Song, path: &Path) -> Option<(String, Source)> {
    let from = |who: Option<String>, source| who.map(|w| (w, source));
    from(said(song.author()), Source::Song).or_else(|| from(named(&title(path), song.name()), Source::File)).or_else(|| from(signed(&song.words()), Source::Samples))
}

/// The name in a field that is for it, where some wrote more than that.
fn said(field: &str) -> Option<String> {
    let field = field.split('|').next()?.trim().trim_start_matches("(c) ").trim_start_matches("\u{a9} ");
    let low = field.to_lowercase();
    if ["converted", "ripped"].iter().any(|w| low.starts_with(w)) {
        return None;
    }
    // What is in brackets tells of the one before them, and is left out if it gets long.
    let end = field.find(['(', '[']).filter(|i| *i > 0 && field.chars().count() > 28).unwrap_or(field.len());
    Some(field[..end].trim().to_owned()).filter(|n| n.chars().any(char::is_alphanumeric))
}

fn letters(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Who made it and what it is called, if the name of the file is "Artist - Title". This does not look into the song, which
/// might tell that it is the other way round.
pub fn artist_and_title(path: &Path) -> Option<(String, String)> {
    let (who, what) = halves(&title(path))?;
    (who.chars().any(char::is_alphabetic) && who.chars().count() <= LONGEST).then_some((who, what))
}

/// "Artist - Title", with or without a number in front.
fn named(file: &str, own: &str) -> Option<String> {
    let (first, rest) = halves(file)?;
    let second = rest.split(" - ").next()?;
    let own = letters(own);
    // Some have it the other way round.
    let who = if !own.is_empty() && own == letters(&first) && own != letters(second) { second } else { &first };
    (who.chars().any(char::is_alphabetic) && who.chars().count() <= LONGEST).then(|| who.to_owned())
}

/// What stands before the first dash and what comes after it. Numbers alone do not count.
fn halves(file: &str) -> Option<(String, String)> {
    let file = if file.contains(' ') { file.to_owned() } else { file.replace('_', " ") };
    let mut parts = file.split(" - ").map(str::trim).filter(|p| !p.is_empty() && !p.chars().all(|c| c.is_ascii_digit() || c == '.'));
    let (first, rest) = (parts.next()?, parts.collect::<Vec<_>>().join(" - "));
    // "03. Artist", but not "4-Mat" or "808 State".
    let bare = first.trim_start_matches(|c: char| c.is_ascii_digit());
    let first = if bare.len() < first.len() { bare.strip_prefix(". ").or(bare.strip_prefix(") ")).unwrap_or(first) } else { first };
    (!rest.is_empty()).then(|| (first.to_owned(), rest))
}

/// "composed by", with the name behind it or in the next line that has one.
fn signed(lines: &[&str]) -> Option<String> {
    let mut plain = None;
    for (i, line) in lines.iter().enumerate() {
        let line = line.replace('_', " ");
        let Some((before, after)) = apart(&line) else { continue };
        let mut words = before.split(|c: char| !c.is_alphanumeric() && c != '\'').filter(|w| !w.is_empty()).peekable();
        let more = words.peek().is_some();
        if !words.all(|w| MADE.contains(&w.to_lowercase().as_str())) {
            continue;
        }
        let next = || lines[i + 1..].iter().take(2).find(|l| l.chars().any(char::is_alphanumeric)).map_or(String::new(), |l| l.replace('_', " "));
        let after = if after.chars().any(char::is_alphanumeric) { after.to_owned() } else { next() };
        let Some(who) = name(&after) else { continue };
        if more {
            return Some(who);
        }
        plain.get_or_insert(who);
    }
    plain
}

/// What stands before and after the word "by".
fn apart(line: &str) -> Option<(&str, &str)> {
    let b = line.as_bytes();
    let word = |c: Option<&u8>| c.is_some_and(|c| c.is_ascii_alphanumeric() || *c >= 128);
    (0..b.len().saturating_sub(1)).find(|&i| b[i..i + 2].eq_ignore_ascii_case(b"by") && !word(i.checked_sub(1).and_then(|k| b.get(k))) && !word(b.get(i + 2))).map(|i| (&line[..i], &line[i + 2..]))
}

fn name(after: &str) -> Option<String> {
    let edge = |c: char| !c.is_alphanumeric() && c != '$';
    let text = after.trim_start_matches(edge);
    let mut end = text.find(['/', '^', '(', '<', '@', '[', '|', ',', '*', '!', '=', '~', ':', '>', '\\', '"', '\'']).unwrap_or(text.len());
    end = ENDS.iter().chain(&[" -", "- ", "..", "  ", " 19", " 20", " +"]).filter_map(|e| text.to_ascii_lowercase().find(e)).fold(end, usize::min);
    let text = text[..end].trim_end_matches(edge);
    let words: Vec<&str> = text.split_whitespace().collect();
    let fits = (1..=3).contains(&words.len()) && (2..=24).contains(&text.chars().count()) && text.chars().filter(|c| c.is_alphabetic()).count() >= 2;
    if !fits || NOBODY.contains(&words[0].to_lowercase().as_str()) {
        return None;
    }
    if text.chars().any(char::is_uppercase) {
        return Some(words.join(" "));
    }
    // The Amiga's composers wrote everything small.
    let mut last = ' ';
    Some(words.join(" ").chars().map(|c| {
        let big = !last.is_alphanumeric() && last != '\'';
        last = c;
        if big { c.to_uppercase().next().unwrap_or(c) } else { c }
    }).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_field_for_it_may_say_more() {
        for (field, who) in [
            ("Jean-Michel Jarre", Some("Jean-Michel Jarre")),
            ("twice/lego|see remark!", Some("twice/lego")),
            ("(c) PiNk/abYSs", Some("PiNk/abYSs")),
            ("Freddie (Original Rob Hubbard  \u{a9} 1985 Martech)", Some("Freddie")),
            ("Simon (feat. Garfunkel)", Some("Simon (feat. Garfunkel)")),
            ("(somebody whose name is all in brackets)", Some("(somebody whose name is all in brackets)")),
            ("Converted by Chorus.", None),
            ("  ", None),
            ("|", None),
            ("...", None),
        ] {
            assert_eq!(said(field).as_deref(), who, "{field}");
        }
    }

    #[test]
    fn the_name_of_the_file_tells() {
        for (file, own, who) in [
            ("Skaven - beyond the network", "Beyond the network", Some("Skaven")),
            ("Richard Joseph - james pond 2 - codename robocod - title", "", Some("Richard Joseph")),
            ("03 - Jester - elysium", "elysium", Some("Jester")),
            ("4-Mat - space journey", "", Some("4-Mat")),
            ("07. Moby - drag", "", Some("Moby")),
            ("808 State - pacific", "", Some("808 State")),
            ("jester_-_elysium", "elysium", Some("jester")),
            ("Elysium - Jester", "elysium", Some("Jester")),
            ("012 - 3", "", None),
            ("elysium", "elysium", None),
            ("231 overture", "", None),
            ("4-mat's.madness", "", None),
            ("", "", None),
            (" - ", "", None),
        ] {
            assert_eq!(named(file, own).as_deref(), who, "{file}");
        }
    }

    #[test]
    fn composers_sign_their_samples() {
        for (lines, who) in [
            (&["overture", "by jogeir liljedahl"][..], Some("Jogeir Liljedahl")),
            (&["composed by:", "", "Moby of Alcatraz"], Some("Moby")),
            (&["-composed by-", "dr.awesome/crusaders"], Some("Dr.Awesome")),
            (&["by 4-mat of anarchy"], Some("4-Mat")),
            (&["_ by subject/balance"], Some("Subject")),
            (&["by s.l.l of hydronic", "protracker format by xy"], Some("S.L.L")),
            (&["...by slaze/defiance"], Some("Slaze")),
            (&["by somebody", "music by laxity"], Some("Laxity")),
            // Not who made the song.
            (&["all samples by nuke!"], None),
            (&["(99% of samples by me)", "this tune is by me"], None),
            (&["Ripped By", "Gryzor"], None),
            (&["_ written by Gryzor!"], None),
            (&["25kb compo held by", "maxi"], None),
            (&["CC-BY-NC-SA 2016", "by"], None),
            (&["baby", "standby", "byte"], None),
            (&["by 1992", "by ......"], None),
            (&["sampled by me, with", "an Amiga"], None),
            (&["by été", "\u{e9}by"], Some("Été")),
            (&[], None),
        ] {
            assert_eq!(signed(lines).as_deref(), who, "{lines:?}");
        }
    }

    #[test]
    fn anything_may_be_written_there() {
        let mut chance = 7u32;
        let letters: Vec<char> = "by BY-/ .:ßİé€'_of in19(>".chars().collect();
        for _ in 0..20_000 {
            let mut line = || (0..12).map(|_| { chance = chance.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); letters[(chance >> 16) as usize % letters.len()] }).collect::<String>();
            let (a, b) = (line(), line());
            named(&a, &b);
            signed(&[&a, &b]);
        }
    }
}
