//! Every word in the window, so that another language is one more of these.
pub const TAGLINE: &str = "Tracker music player";
pub const ABOUT: &str = "About Wavelodia";
pub const ABOUT_WHAT: &str = "Plays Amiga and PC tracker music\nas the original programs did, or takes it further.";
pub const VERSION: &str = "Version";
pub const RIGHTS: &str = "© 2026 Bent Rasmussen  ·  MIT licence  ·  vibe-coded with Claude";
pub const THANKS: &str = "WITH THANKS TO";
/// Whose work the program builds on, and what it is.
pub const THANKED: [(&str, &str); 4] = [
    ("Olav Sørensen", "The players for AHX, ProTracker, FastTracker 2, Impulse Tracker and Scream Tracker 3 are translations of his."),
    ("Thomas Neumann and Peter Fors", "Art of Noise and MusicLine began with their NostalgicPlayer."),
    ("The people behind UADE", "With it the Amiga players could be checked against the real ones."),
    ("Philip Deljanov", "Symphonia reads the recordings."),
];
pub const LICENCES: &str = "Everybody else, and all the licences, are in the folder “licenses” that came with the program.";
pub const CLOSE: &str = "Close";
pub const EMPTY: &str = "Drop a song or a folder here";
pub const FAILED: &str = "something in this song could not be played";
pub const POSITION: &str = "pos";
pub const ROW: &str = "row";
pub const ORIGINAL: &str = "As it was then: the samples, the mixing and the filters of its time (key 1)";
pub const CLEAN: &str = "The same sounds redrawn in full quality (key 2)";
/// The same for recordings, which have no voices of their own to work on.
pub const RECORDED: [&str; 3] = [
    "The recording exactly as it is (key 1)",
    "The recording as it is, with width and headphones to choose (key 2)",
    "The recording with more depth, warmth and life (key 3)",
];
pub const VOICES_ONLY: &str = "Needs the voices one by one, and a recording has only the sum of them";
pub const ENHANCED: &str = "Clean, plus depth, warmth, smooth transitions and room (key 3)";
pub const VOLUME: &str = "Volume";
pub const WIDTH: &str = "Width";
pub const ROOM: &str = "Room";
pub const DEPTH: &str = "Depth";
pub const OUTPUT: &str = "OUTPUT";
pub const SPACE: &str = "SPACE";
pub const TONE: &str = "TONE";
pub const STAGE: &str = "STAGE";
pub const STAGES: [&str; 5] = ["Off", "Tape", "Triode", "Push-pull", "Transformer"];
pub const STAGE_HINTS: [&str; 5] = [
    "Nothing between the voices and you",
    "Magnetic tape: round tops, soft treble and a little extra bass",
    "One 12AX7 valve: soft and close, mostly the octave",
    "Two EL34 valves in turns, with feedback and a transformer: tight and strong",
    "Only the iron core: overtones in the deepest bass",
];
/// For `Original`, where the stage is the way out of the Amiga.
pub const AMIGA_HINTS: [&str; 2] = ["Amiga 1200: hardly any filter", "Amiga 500: a fixed filter that softens the treble from 4 kHz"];
pub const BASS: &str = "Bass";
pub const WARMTH: &str = "Warmth";
pub const BODY: &str = "Body";
pub const STRINGS: &str = "Strings";
pub const STRINGS_HINT: &str = "Strings that nobody plays, tuned to this song, ring along with it";
pub const PUNCH: &str = "Punch";
pub const ENHANCEMENTS: &str = "Enhancements";
pub const ENHANCEMENTS_HINT: &str = "Choose what Enhanced does to the sound besides the knobs. Files are made with the same.";
pub const ENHANCED_ONLY: &str = "Original and Clean leave all of this out";
/// Name and what it does.
pub const BALANCE: (&str, &str) = ("Balance", "Evens out bass and middle, and lifts weak treble");
pub const MOVEMENT: (&str, &str) = ("Movement", "Long notes that stand still slowly change their colour");
pub const VARIED_HITS: (&str, &str) = ("Varied hits", "Repeated notes and drums differ a little, as played by hand");
pub const PLACED_ECHOES: (&str, &str) = ("Placed echoes", "Each voice has the echoes of its own place in the room");
pub const WRITTEN_ECHOES: (&str, &str) = ("Written echoes", "Echoes written as softer notes stand further back");
pub const RINGING_DRUMS: (&str, &str) = ("Ringing drums", "Drums die away when a note takes their voice");
pub const FULL_TAILS: (&str, &str) = ("Full tails", "Drums that were cut short to save memory die away");
pub const AB: &str = "A/B";
pub const SIDES: [&str; 2] = ["A", "B"];
pub const AB_HINT: &str = "Compares two sounds. A is what you hear now, and what you change next is B. Both are made at the same time, so you can go from one to the other without a break (B)";
pub const AB_SLOW: &str = "This computer has no time for two sounds at once, so there is a short wait between them";
pub const SIDE_HINT: &str = "Hear this one. What you change belongs to the one that is lit (B)";
pub const WEIGHT: &str = "How much it usually changes the sound";
/// Stands in the list while a recording plays, where most of it can not be turned on.
pub const GREY_ONES: &str = "The grey ones need separate voices, as in a MOD or XM";
pub const FIXED_PLACES: (&str, &str) = ("Fixed places", "Each instrument has its own place in the room");
pub const CLEAN_LOOPS: (&str, &str) = ("Clean loops", "Takes out clicks where the loops of samples are joined");
pub const LESS_HISS: (&str, &str) = ("Less hiss", "Turns down the hiss in sampled strings and choirs");
pub const REBUILT: (&str, &str) = ("Rebuilt synths", "A synthesizer plays famous sounds instead of their samples");
/// For all of them at once.
pub const ALL: (&str, &str) = ("All of them", "Turn all off and then one on, to hear what it does");
pub const TREBLE: (&str, &str) = ("New treble", "Grows a new top on recordings that lost theirs, as MP3 does");
pub const RECORDINGS_ONLY: &str = "Only for recordings: WAV, FLAC, MP3 and OGG";
pub const HEADPHONES: &str = "Headphones";
pub const HEADPHONES_HINT: &str = if cfg!(windows) { "Places the voices around your head. Turns itself on when the sound comes out of headphones" } else { "Places the voices around your head" };
pub const AROUND: &str = "Headphones: the voices are placed around your head now";
pub const AHEAD: &str = "Loudspeakers: the voices are placed in front of you again";
pub const BEST: &str = "Best live";
pub const BEST_HINT: &str = "Best quality while you listen; asks more of the computer. Files have a choice of their own.";
pub const EASED: &str = "This song asks too much of the computer for Best live, so it plays in a simpler quality for now. Export still gives the best.";
pub const EASED_SHORT: &str = "too heavy for Best live";
pub const BUSY_SHORT: &str = "simpler while the computer is busy";
pub const REPEAT: &str = "Repeat";
pub const OPEN: &str = "Open";
pub const OPEN_SONG: &str = "A song…";
pub const OPEN_FOLDER: &str = "A folder and all below it…";
pub const OPEN_TITLE: &str = "Open a song";
pub const OPEN_FOLDER_TITLE: &str = "Open a folder with songs, also in the folders below it";
pub const LOOKING: &str = "Looking for songs…";
pub const NO_SONGS: &str = "There are no songs in";
pub const NO_FOLDER: &str = "The folder cannot be read";
pub const REFRESH: &str = "Look for new songs in this folder (F5). The list also does it by itself.";
pub const FIND: &str = "Find";
pub const OF: &str = "of";
pub const SONGS: &str = "songs";
pub const NOTHING: &str = "No songs like that here";
pub const ONLY_FAVOURITES: &str = "Only favourites";
pub const FAVOURITE: &str = "Make it a favourite (key F for the song that plays)";
pub const NO_FAVOURITE: &str = "No longer a favourite (key F for the song that plays)";
pub const NOT_MARKED: &str = "This could not be written down";
/// While the sound waits for the computer.
pub const BUFFERING: &str = "Buffering";
pub const PREPARING: &str = "Preparing the sounds";
#[cfg(windows)]
pub const SONG_FILES: &str = "Songs and recordings";
#[cfg(windows)]
pub const ALL_FILES: &str = "All files";
pub const EXPORT: &str = "Export";
pub const EXPORT_TITLE: &str = "Save the sound";
pub const EXPORT_HINT: &str = "Save as a 24-bit file";
pub const QUALITY: &str = "QUALITY";
/// For files: what the menu says and what it means.
pub const QUALITIES: [(&str, &str); 3] = [
    ("Quick", "As it plays without Best live. The file is ready soonest."),
    ("Best", "128-point sinc, and 8 times the rate inside. False tones are at least 100 dB down, where nobody hears them."),
    ("Maximum", "512-point sinc, and 16 times the rate inside. False tones are at least 115 dB down, and 145 dB in Original and Clean. Takes about twice as long as Best."),
];
/// Above the files, where there is only one way to hear them.
pub const FILE: &str = "FILE, 24 BIT";
pub const SPEAKERS: &str = "FOR SPEAKERS, 24 BIT";
pub const HEADPHONES_ON: &str = "FOR HEADPHONES, 24 BIT";
/// Goes into the name of the file.
pub const FOR_HEADPHONES: &str = ", headphones";
/// File type, sample rate and what the menu says.
pub const EXPORTS: [(&str, u32, &str); 4] = [("flac", 48_000, "FLAC, 48 kHz"), ("flac", 96_000, "FLAC, 96 kHz (studio)"), ("wav", 48_000, "WAV, 48 kHz"), ("wav", 96_000, "WAV, 96 kHz (studio)")];
pub const AS_RECORDED: [&str; 2] = ["FLAC, unchanged", "WAV, unchanged"];
pub const SAME_FILE: &str = "That is the recording itself. Choose another name.";
pub const NO_DIALOG: &str = "This desktop has no file dialog for programs. Install xdg-desktop-portal or zenity, or start with a folder: wavelodia-gui FOLDER";
pub const NO_LIBRARY: &str = "The window needs it. On X11, Debian and Ubuntu have it as libxkbcommon-x11-0, Fedora and Arch as libxkbcommon-x11.";
pub const NO_WINDOW: &str = "The window could not be opened. It needs a desktop with OpenGL 2.0 or later.";
pub const BROKEN: &str = "Wavelodia had to stop.";
pub const EXISTS: &str = "is already there. Choose another name.";
pub const STOP: &str = "stop";
pub const STOPPED: &str = "Export stopped";
pub const SAVED: &str = "Saved";
pub const GONE: &str = "it went away";
pub const NO_SOUND: &str = "No sound";
pub const TUNE: &str = "Tune";
pub const SPECTRUM: &str = "Spectrum";
pub const SPECTROGRAM: &str = "Spectrogram";
pub const STEREO: &str = "Stereo image";
pub const LOW_RATE: &str = "Your sound output runs below 44.1 kHz, so the treble is missing. A headset does this while its microphone is in use.";
pub const PRESET_BACK: &str = "Previous preset";
pub const PRESET_NEXT: &str = "Next preset";
/// Follows the name when a knob has been turned since.
pub const EDITED: &str = " (edited)";
pub const OWN_PRESETS: &str = "YOUR OWN";
pub const SAVE: &str = "Save";
pub const SAVE_HINT: &str = "Keep the knobs as they are now under a name of your own";
pub const PRESET_NAME: &str = "Name of your preset";
pub const NAME_TAKEN: &str = "That name belongs to a preset that came with the program";
pub const NOT_SAVED: &str = "Could not save the presets";
pub const DELETE: &str = "Delete";
pub const NEW_TREBLE: &str = "Treble rebuilt above";

/// How many enhancements are on.
pub fn on_of(on: usize, of: usize) -> String {
    format!("{on} of {of} on")
}

/// How fast the song's own samples are played, or a recording was made, and what becomes of that. `rates` is the lowest
/// and the highest of them, and nought if there are none.
pub fn rate(rates: [f32; 2], to: u32) -> String {
    let khz = |hz: f64, digits: i32| (hz / 1000.0 * 10f64.powi(digits)).round() / 10f64.powi(digits);
    let out = khz(f64::from(to), 3);
    let [low, high] = rates.map(f64::from);
    let to = f64::from(to);
    if high <= 0.0 || low == to && high == to {
        return format!("{out} kHz");
    }
    // That of a recording is a whole number. A song has many that are not, and there one digit is enough.
    let from = match [low, high].map(|r| khz(r, 1)) {
        _ if low == high && low.fract() == 0.0 => format!("{}", khz(low, 3)),
        [a, b] if a == b => format!("{a:.1}"),
        [a, b] => format!("{a:.1}–{b:.1}"),
    };
    let becomes = if high <= to { "upsampled" } else if low >= to { "downsampled" } else { "resampled" };
    format!("{from} kHz {becomes} to {out} kHz")
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_rate_is_told_by_its_right_name() {
        for (rates, to, says) in [
            ([4143.0, 16574.3], 48_000, "4.1–16.6 kHz upsampled to 48 kHz"),
            ([8287.1, 8287.1], 44_100, "8.3 kHz upsampled to 44.1 kHz"),
            ([44_100.0; 2], 48_000, "44.1 kHz upsampled to 48 kHz"),
            ([11_025.0; 2], 48_000, "11.025 kHz upsampled to 48 kHz"),
            ([96_000.0; 2], 48_000, "96 kHz downsampled to 48 kHz"),
            ([48_000.0; 2], 48_000, "48 kHz"),
            ([0.0; 2], 48_000, "48 kHz"),
            ([22_050.0, 61_000.0], 48_000, "22.1–61.0 kHz resampled to 48 kHz"),
        ] {
            assert_eq!(super::rate(rates, to), says);
        }
    }
}
