//! Lists of songs as M3U, which nearly every player can read. What only this program knows is written in lines that the
//! others take for remarks: which folders the songs were taken from, and which tune of a song is meant.
use std::io::Read;
use std::path::{Component, Path, PathBuf};

const FOLDER: &str = "#WAVELODIA-FOLDER:";
/// The first tune is 1. It is about the song after it.
const TUNE: &str = "#WAVELODIA-TUNE:";
/// No list is longer than this, in bytes. What claims to be one might be anything.
const LONG: u64 = 16 << 20;

pub const TYPES: [&str; 2] = ["m3u8", "m3u"];

/// Whether this file is one, by its name. There is nothing in it that would tell.
pub fn is(path: &Path) -> bool {
    path.extension().is_some_and(|e| TYPES.iter().any(|t| e.eq_ignore_ascii_case(t)))
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entry {
    pub path: PathBuf,
    /// Which of its tunes, from nought.
    pub tune: Option<usize>,
}

#[derive(Debug, Default, PartialEq)]
pub struct List {
    pub songs: Vec<Entry>,
    /// Those that the songs were chosen from.
    pub folders: Vec<PathBuf>,
}

pub fn read(path: &Path) -> std::io::Result<List> {
    let mut data = Vec::new();
    std::fs::File::open(path)?.take(LONG).read_to_end(&mut data)?;
    // Old lists have the letters of the computer they were made on, and that was most often a western one.
    let text = String::from_utf8(data).unwrap_or_else(|e| e.into_bytes().into_iter().map(char::from).collect());
    Ok(parse(&text, path.parent().unwrap_or(Path::new(""))))
}

fn parse(text: &str, beside: &Path) -> List {
    let (mut list, mut tune) = (List::default(), None);
    for line in text.trim_start_matches('\u{feff}').lines().filter(|l| !l.trim().is_empty()) {
        if let Some(folder) = line.strip_prefix(FOLDER) {
            list.folders.extend(place(folder, beside));
        } else if let Some(n) = line.strip_prefix(TUNE) {
            tune = n.trim().parse::<usize>().ok().and_then(|n| n.checked_sub(1));
        } else if !line.starts_with('#') {
            let tune = tune.take();
            list.songs.extend(place(line, beside).map(|path| Entry { path, tune }));
        }
    }
    list
}

/// Where this is, seen from the folder of the list. Nothing for what is somewhere on the web.
fn place(line: &str, beside: &Path) -> Option<PathBuf> {
    let there = match line.split_once("://") {
        Some((kind, rest)) if kind.eq_ignore_ascii_case("file") => {
            let path = decoded(rest);
            // file:///D:/songs, but file:///home/songs.
            PathBuf::from(path.strip_prefix('/').filter(|p| cfg!(windows) && p.as_bytes().get(1) == Some(&b':')).unwrap_or(&path))
        }
        Some(_) => return None,
        None => PathBuf::from(line),
    };
    let there = beside.join(there);
    // Made on Windows and read elsewhere.
    let turned = Some(line.replace('\\', "/")).filter(|l| !cfg!(windows) && l != line && !there.exists()).map(|l| beside.join(l));
    Some(tidy(&turned.unwrap_or(there)))
}

/// With %20 as a space and so on.
fn decoded(text: &str) -> String {
    let (bytes, mut out, mut i) = (text.as_bytes(), Vec::new(), 0);
    while i < bytes.len() {
        let code = Some(i).filter(|_| bytes[i] == b'%').and_then(|i| u8::from_str_radix(text.get(i + 1..i + 3)?, 16).ok());
        out.push(code.unwrap_or(bytes[i]));
        i += if code.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Without going into folders and out again, so that the same file always has the same name.
fn tidy(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir if matches!(out.components().next_back(), Some(Component::Normal(_))) => drop(out.pop()),
            c => out.push(c),
        }
    }
    out
}

/// A song as it goes into a list, with what other players are to call it.
pub struct Named {
    pub song: Entry,
    pub title: String,
}

/// The text of a list, and how many songs cannot be in it for their name is no text or has a line break in it.
fn written(songs: &[Named], folders: &[PathBuf], beside: &Path) -> (String, usize) {
    let name = |p: &Path| -> Option<String> {
        // What lies below the list is found again when all of it is moved.
        let text = match p.strip_prefix(beside).ok().filter(|_| !beside.as_os_str().is_empty()) {
            Some(p) => {
                let parts: Option<Vec<&str>> = p.components().map(|c| c.as_os_str().to_str()).collect();
                let path = parts?.join("/");
                if path.is_empty() { ".".into() } else if path.starts_with('#') || path.contains("://") { format!("./{path}") } else { path }
            }
            None => p.to_str()?.to_owned(),
        };
        Some(text).filter(|t| !t.contains(['\n', '\r']))
    };
    let (mut text, mut lost) = (String::from("#EXTM3U\n"), 0);
    folders.iter().filter_map(|f| name(f)).for_each(|f| text += &format!("{FOLDER}{f}\n"));
    for Named { song, title } in songs {
        let Some(path) = name(&song.path) else {
            lost += 1;
            continue;
        };
        text += &format!("#EXTINF:-1,{}\n", title.replace(['\n', '\r'], " "));
        if let Some(t) = song.tune {
            text += &format!("{TUNE}{}\n", t + 1);
        }
        text += &(path + "\n");
    }
    (text, lost)
}

/// Writes a list, and tells how many songs could not be in it.
pub fn write(path: &Path, songs: &[Named], folders: &[PathBuf]) -> std::io::Result<usize> {
    let (text, lost) = written(songs, folders, path.parent().unwrap_or(Path::new("")));
    // Beside the old one first, so that a failure cannot leave half of a list.
    let mut new = path.as_os_str().to_owned();
    new.push(".new");
    std::fs::write(&new, text)?;
    std::fs::rename(&new, path).inspect_err(|_| drop(std::fs::remove_file(&new)))?;
    Ok(lost)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root() -> PathBuf {
        PathBuf::from(if cfg!(windows) { "D:\\music" } else { "/music" })
    }

    fn songs(l: &List) -> Vec<(PathBuf, Option<usize>)> {
        l.songs.iter().map(|s| (s.path.clone(), s.tune)).collect()
    }

    #[test]
    fn what_is_saved_comes_back() {
        let beside = root();
        let far = root().parent().unwrap().join("else where").join("æøå & co.xm");
        let named = |p: PathBuf, tune| Named { song: Entry { path: p, tune }, title: "Someone - some\nthing".into() };
        let all = [named(beside.join("a").join("b.mod"), None), named(far.clone(), Some(1)), named(beside.join("#1.ahx"), None), named(beside.join("bad\nname"), None), named(beside.join(" mdat. two  spaces "), None)];
        let (text, lost) = written(&all, &[beside.join("a"), beside.clone()], &beside);
        assert_eq!((lost, text.lines().take(5).collect::<Vec<_>>()), (1, vec!["#EXTM3U", "#WAVELODIA-FOLDER:a", "#WAVELODIA-FOLDER:.", "#EXTINF:-1,Someone - some thing", "a/b.mod"]));
        let list = parse(&text, &beside);
        assert_eq!(songs(&list), [(beside.join("a").join("b.mod"), None), (far, Some(1)), (beside.join("#1.ahx"), None), (beside.join(" mdat. two  spaces "), None)]);
        assert_eq!(list.folders, [beside.join("a"), beside.clone()]);
        // It has moved, and what lies beside it has moved along.
        let new = beside.join("new");
        assert_eq!(parse(&text, &new).songs[0].path, new.join("a").join("b.mod"));
    }

    #[test]
    fn lists_of_other_players_can_be_read() {
        let beside = root();
        let text = "\u{feff}#EXTM3U\r\n#EXTINF:123,Title\r\na/../b/./c.mod\r\n\r\nhttp://example.org/radio\r\n#WAVELODIA-TUNE:x\r\nd.mod\r\n#WAVELODIA-TUNE:3\r\n../e.mod\r\n";
        let out = |p: &str| beside.parent().unwrap().join(p);
        assert_eq!(songs(&parse(text, &beside)), [(beside.join("b").join("c.mod"), None), (beside.join("d.mod"), None), (out("e.mod"), Some(2))]);
        let there = if cfg!(windows) { ("file:///D:/two%20words/100%.mod", "D:\\two words\\100%.mod") } else { ("file:///two%20words/100%.mod", "/two words/100%.mod") };
        assert_eq!(songs(&parse(there.0, &beside)), [(there.1.into(), None)]);
        for text in ["", "#", "\u{feff}", "\r\n\r\n", "#WAVELODIA-TUNE:0", "#WAVELODIA-FOLDER:http://a", "://", "%", "file://%", "\u{0}\u{1}"] {
            parse(text, &beside);
        }
        assert!(is(Path::new("a/B.M3U")) && is(Path::new("b.m3u8")) && !is(Path::new("m3u")) && !is(Path::new("a.mod")));
    }

    #[test]
    fn a_list_in_old_letters_is_no_trouble() {
        let path = std::env::temp_dir().join(format!("wavelodia-list-{}.m3u", std::process::id()));
        std::fs::write(&path, b"bl\xe5.mod\n\xff\xfe").unwrap();
        assert_eq!(read(&path).unwrap().songs[0].path, path.with_file_name("blå.mod"));
        let one = [Named { song: Entry { path: path.with_file_name("new.mod"), tune: None }, title: "new".into() }];
        assert_eq!((write(&path, &one, &[]).unwrap(), read(&path).unwrap().songs.len()), (0, 1));
        std::fs::remove_file(path).unwrap();
        assert!(read(Path::new("not/here.m3u")).is_err());
    }
}
