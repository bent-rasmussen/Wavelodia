//! What is known about a song, as plain text for the clipboard.
use crate::clock;
use std::path::Path;
use wavelodia::{Song, engine::length};

/// One line for each thing that is known. Reads the song, and that may take a while.
pub fn of(path: &Path, tune: usize) -> Result<String, String> {
    let song = Song::open(path).map_err(|e| e.to_string())?;
    let artist = wavelodia::artist(&song, path);
    let bytes = std::fs::metadata(path).map(|m| m.len()).unwrap_or_default();
    Ok(written(path, song.name(), artist.as_deref(), &song.describe(), length(&song, tune, 3600.0), bytes))
}

fn written(path: &Path, title: &str, artist: Option<&str>, format: &str, seconds: f64, bytes: u64) -> String {
    let file = path.file_name().unwrap_or_default().to_string_lossy();
    let place = path.parent().map(|p| p.display().to_string()).unwrap_or_default();
    let (title, long, size) = (title.trim(), clock(seconds), format!("{:.0} KB", (bytes as f64 / 1024.0).max(1.0)));
    let lines = [("File", &*file), ("Folder", &place), ("Title", title), ("Artist", artist.unwrap_or_default()), ("Format", format), ("Length", &long), ("Size", &size)];
    // What is not known is left out, and a line stays a line whatever a song is called.
    let line = |(what, is): &(&str, &str)| format!("{what}: {}", is.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>());
    lines.iter().filter(|l| !l.1.is_empty()).map(line).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_thing_that_is_known_has_a_line() {
        let path = Path::new("music").join("a song.mod");
        assert_eq!(written(&path, " One\ntwo ", Some("Me"), "ProTracker, 4 channels", 125.2, 2048), "File: a song.mod\nFolder: music\nTitle: One two\nArtist: Me\nFormat: ProTracker, 4 channels\nLength: 2:05\nSize: 2 KB");
        let short = written(&path, "  ", None, "AHX", 1.0, 10);
        assert!(!short.contains("Title") && !short.contains("Artist") && short.ends_with("Size: 1 KB"), "{short}");
    }

    #[test]
    fn a_song_tells_what_it_is_and_nothing_else_does() {
        let data = |n: &str| std::path::PathBuf::from(format!("{}/testdata/{n}", env!("CARGO_MANIFEST_DIR")));
        let all = of(&data("demo.xm"), 0).unwrap();
        assert!(all.starts_with("File: demo.xm\nFolder: ") && all.contains("\nFormat: ") && all.contains("\nLength: "), "{all}");
        assert!(of(&data("nothing.mod"), 0).is_err());
    }
}
