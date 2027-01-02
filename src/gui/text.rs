//! Every word in the window, so that another language is one more of these.
use wavelodia::Audible;
use wavelodia::engine::{Sounds, patch::{Colour, Patch, Wave}, restore::Recipe, work::Rebuilt};
use wavelodia::formats::pt::Tracker;
use wavelodia::listed::Maker;

pub const TAGLINE: &str = "Tracker music player";
pub const ABOUT: &str = "About Wavelodia";
pub const ABOUT_WHAT: &str = "Plays Amiga and PC tracker music\nas the original programs did, or takes it further.";
pub const SETTINGS: &str = "Settings";
pub const SMALL: &str = "Small player, for when you do something else (key M)";
/// What the signs of the small player are for. They have to be short, for they lie over it.
pub const LARGE: &str = "Back to the large window (key M)";
pub const TO_FRONT: &str = "Keep in front of other windows";
pub const IN_FRONT: &str = "Stays in front of other windows";
pub const CLOSE_ALL: &str = "Close Wavelodia";
pub const MODE_KEYS: [&str; 3] = ["Original (key 1)", "Clean (key 2)", "Enhanced (key 3)"];
pub const EVEN: &str = "Normalize";
pub const EVEN_WHAT: &str = "Brings songs and saved files to -18 LUFS, measured as EBU R 128 says, without squeezing any peaks. New songs are estimated until they have been measured.";
pub const FULLER: &str = "Fuller bass";
pub const FULLER_WHAT: &str = "The ear hears less bass in quiet music. The further you turn down the volume in this window, the more bass is added. Saved files are not touched.";
/// The settings by what they are about, in this order.
pub const SETTING_GROUPS: [&str; 5] = ["Appearance", "Playback", "Performance", "History", "Updates"];
pub const STEADY: &str = "Keep playing while the sound changes";
pub const STEADY_WHAT: &str = "When you turn a knob or a switch, play on in the old sound until the new one is buffered, and then go over to it. This avoids gaps when there is much to calculate, but the change is heard a little later.";
pub const TWICE: &str = "Double-click a song to play it";
pub const TWICE_WHAT: &str = "One click then selects it, for the arrow keys and for the stars of + and -. When this is off, one click plays it.";
pub const RESUME: &str = "Resume playing on start";
pub const DOTS: &str = "Animate the diagrams while a song is analyzed";
pub const DOTS_WHAT: &str = "In the song window, dots dance to what is heard, and settle into the curve when it's done. When this is off, it only says Analyzing\u{2026}";
pub const ENOUGH: &str = "A song counts as heard after";
pub const OR: &str = "or";
pub const ENOUGH_WHAT: &str = "Whichever comes first. The dot in the list then goes, and the history counts the song. Click a number or roll the wheel to change it. 0\u{a0}leaves it out; with 0 in both, the whole song must be heard.";
pub const REMEMBER: &str = "Remember what is played";
pub const REMEMBER_WHAT: &str = "Log played songs, times and the parts you go back to, in history.txt next to your presets. It stays on this computer.";
pub const RESUME_WHAT: &str = "When the program opens, continue playback from where you left off. Otherwise, wait until play is pressed.";
pub const CROSSFADE: &str = "Crossfade";
pub const NO_CROSSFADE: &str = "Off";
pub const CROSSFADE_WHAT: &str = "Fade the end of a song into the beginning of the next. Not when you go to another song yourself, when Repeat is on or while you compare with A/B.";
pub const VERSION: &str = "Version";
/// The two lamps of the A500.
pub const POWER: &str = "As on the Amiga, this lamp is bright while the treble filter is on and dimmer while it is off. Some songs switch it.";
pub const EDGE_HINT: &str = "Drag to make this part higher or lower. A double click makes it low again.";
pub const DISK: &str = "Lit while a song is read and its samples are prepared.";

/// The number of this version as it stands beside the name: 1.0.0 is 1.0 there, and 1.0.1 stays as it is.
pub fn version() -> String {
    shortened(env!("CARGO_PKG_VERSION"))
}

fn shortened(version: &str) -> String {
    let (number, trial) = version.split_at(version.find('-').unwrap_or(version.len()));
    format!("{}{trial}", number.strip_suffix(".0").filter(|n| n.contains('.')).unwrap_or(number))
}

pub const RIGHTS: &str = "© 2026 Bent Rasmussen  ·  MIT licence  ·  vibe-coded with Claude";
pub const OUTPUT_WHAT: &str = "How strong the sound is left and right, before the volume here and on your computer. The line marks the strongest of the last moments, and the right end is the most a file can hold. It cannot tell how loud it is in your ears.";
pub const HOME: &str = "https://github.com/bent-rasmussen/Wavelodia";
pub const HOME_WHAT: &str = "Guide, source code and new versions";
pub const THE_NEWEST: &str = "the newest";
pub const LOOK: &str = "Look for a newer one";
pub const LOOK_WHAT: &str = "Asks GitHub for the number of the newest release";
pub const ASKING: &str = "asking GitHub\u{2026}";
pub const NO_ANSWER: &str = "GitHub did not answer";
pub const DAILY: &str = "Look for new versions";
pub const DAILY_WHAT: &str = "Ask GitHub once a day for the number of the newest release. If it is newer than yours, a sign appears beside the version. Nothing is downloaded, and nothing about you or your music is sent. GitHub sees your IP address, as when you open a web page.";

pub fn ahead(latest: &str) -> String {
    format!("newer than the latest release, {latest}")
}

pub fn out(newest: &str) -> String {
    format!("{newest} is out")
}

pub fn out_what(newest: &str) -> String {
    format!("Wavelodia {newest} is out. Click to see what is new and to download it.")
}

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
pub const VOICES_ONLY: &str = "Needs separate voices, and a recording only has the finished mix";
pub const ENHANCED: &str = "Clean, plus depth, warmth, smooth transitions and room (key 3)";
pub const VOLUME: &str = "Volume";
pub const WIDTH: &str = "Width";
pub const ROOM: &str = "Room";
pub const DEPTH: &str = "Depth";
/// The panel with all the knobs.
pub const PANEL: &str = "DSP & ENHANCEMENTS";
pub const LISTENING: &str = "LISTENING";
pub const STAGE_TOO: &str = "Stage";
pub const GROUP_OFF: &str = "Switch this group off. Its settings are kept";
pub const GROUP_ON: &str = "Switch this group on again, as it was";
pub const ALL_OFF: &str = "off";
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
pub const BALANCE: (&str, &str) = ("Balance", "Evens out bass and mids, and lifts weak treble");
pub const MOVEMENT: (&str, &str) = ("Movement", "Long, static notes slowly change in tone");
pub const VARIED_HITS: (&str, &str) = ("Varied hits", "Repeated notes and drum hits vary slightly, like a live player");
pub const EARLY_REFLECTIONS: (&str, &str) = ("Early reflections", "Each voice gets its own echoes in the room");
pub const DISTANT_ECHOES: (&str, &str) = ("Distant echoes", "Echoes written as quieter notes sit further back");
pub const RINGING_DRUMS: (&str, &str) = ("Ringing drums", "Drums ring out instead of being cut off by the next note");
pub const FULL_TAILS: (&str, &str) = ("Full tails", "Drums that were trimmed to save memory fade out");
pub const AB: &str = "A/B";
pub const SIDES: [&str; 2] = ["A", "B"];
pub const AB_HINT: &str = "Compares two sounds. A is what you hear now, and what you change next is B. Both are made at the same time, so you can go from one to the other without a break (B)";
pub const AB_SLOW: &str = "This computer has no time for two sounds at once, so there is a short wait between them";
pub const AB_END: &str = "Stop comparing, and keep the one you hear";
pub const SIDE_HINT: &str = "Hear this one. What you change belongs to the one you hear (B)";
pub const WEIGHT: &str = "How much it usually changes the sound";
/// Stands in the list while a recording plays, where most of it can not be turned on.
pub const NO_VOICES: &str = "The dimmed ones need separate voices, as in a MOD or XM";
pub const FIXED_PLACES: (&str, &str) = ("Fixed places", "Each instrument keeps its own place in the room");
pub const CLICK_FREE_LOOPS: (&str, &str) = ("Click-free loops", "Removes clicks where samples loop");
pub const FLOWING_LOOPS: (&str, &str) = ("Flowing loops", "Long strings and choirs loop without stuttering");
pub const LESS_HISS: (&str, &str) = ("Less hiss", "Turns down the hiss in sampled strings and choirs");
pub const STEADY_HISS: (&str, &str) = ("Steady hiss", "Keeps the hiss in strings and choirs, but stops it from looping");
pub const TRUE_TUNING: (&str, &str) = ("True tuning", "Corrects the Amiga's notes, which are up to 6 cents off");
pub const REBUILT: (&str, &str) = ("Rebuilt synths", "Plays samples with a clear tone on a synthesizer instead");
pub const FULLER_SYNTHS: (&str, &str) = ("Fuller synths", "Several voices for thin synths, slightly out of tune");
pub const STEREO_SYNTHS: (&str, &str) = ("Stereo synths", "Each voice of a synth is played by itself, in stereo");
pub const FULL_PEAKS: (&str, &str) = ("Full peaks", "Rebuilds peaks that were cut off flat in the sample");
pub const STEREO_SAMPLES: (&str, &str) = ("Stereo samples", "Plays both sides of them, not just the left one");
/// For all of them at once.
pub const ALL: (&str, &str) = ("All of them", "Turn all off and then one on, to hear what it does");
pub const TREBLE: (&str, &str) = ("New treble", "Adds new treble where it was cut off, as in small MP3s");
/// The same for a song in which some of it finds nothing to do.
pub const DIM_ONES: &str = "The dimmed ones don't apply to this song";
pub const RECORDINGS_ONLY: &str = "Only for recordings: WAV, FLAC, MP3 and OGG";
pub const HEADPHONES: &str = "Headphones";
pub const HEADPHONES_HINT: &str = if cfg!(windows) { "Places the voices around your head. Turns itself on when the sound comes out of headphones" } else { "Places the voices around your head" };
pub const AROUND: &str = "Headphones: the voices are placed around your head now";
pub const AHEAD: &str = "Loudspeakers: the voices are placed in front of you again";
pub const BEST: &str = "Best live";
pub const BEST_HINT: &str = "Best quality while you listen; asks more of the computer. Files have a choice of their own.";
pub const EASED: &str = "This song asks too much of the computer for Best live, so it plays in a simpler quality for now. Export still gives the best.";
pub const EASED_SHORT: &str = "simpler quality: too heavy for Best live";
pub const BUSY_SHORT: &str = "simpler quality: the computer is busy";
pub const BUSY: &str = "This takes longer to calculate than to play, so it plays in a simpler quality until there is time again. Export still gives the best.";
pub const SIMPLER: &str = "Lower the quality when the computer is busy";
pub const SIMPLER_WHAT: &str = "If a song takes longer to calculate than to play, play it in a simpler quality until there is time again. When this is off, the sound may drop out instead. The display always tells you if it does.";
/// When the pictures of the sound get nothing new, so that it does not drop out.
pub const VISUALS: &str = "Visuals paused";
pub const VISUALS_WHY: &str = "Your computer is busy, so music playback is prioritized";
pub const VISUALS_SHORT: &str = "visuals paused: the computer is busy";
pub const VISUALS_LONG: &str = "The spectrum and the waveforms rest until there is time again. You can turn this off in the settings.";
pub const THEME: &str = "Theme";
pub const THEME_WHAT: &str = "How all windows look, the small player too.";
pub const SIDE: &str = "Dark or light";
/// `place` is where the sun turns it round, and `up` and `down` when it rises and sets there.
pub fn side_what(place: &str, up: &str, down: &str) -> String {
    format!("This theme has both. Day/Night follows the sun in {place}: at this time of year it is light from {up} to {down} by your clock.")
}
/// In the order of `Side::ALL`.
pub const DARK_OR_LIGHT: [&str; 4] = ["Dark", "Light", "System", "Day/Night"];
/// In the order of `Theme::ALL`.
pub const THEMES: [&str; 6] = ["Horizon", "A500", "Glenz", "Giza", "Sandstone", "Nexus"];
pub const GIVES_WAY: &str = "Pause the visuals when the computer is busy";
pub const GIVES_WAY_WHAT: &str = "If the sound is about to fall behind, the spectrum and the waveforms rest until there is time again. That leaves more of the processor for the music.";
/// When the sound dropped out: how often, why, and what helps.
pub const DROPPED: &str = "sound dropped out: the computer is too busy";
pub fn dropped(times: u32) -> String {
    let times = if times == 1 { "once".to_owned() } else { format!("{} times", number(times as usize)) };
    format!("The sound dropped out {times} in this song.")
}
pub const NEEDS_MORE: &str = "needs more processor time than is free right now.";
pub const HELD_UP: &str = "Something else kept the computer busy for a moment.";
pub const HELP_BUSY: &str = "It helps to close other programs.";
pub const HELP_CLEAN: &str = "It helps to close other programs, or to choose Clean, which needs less.";
pub const HELP_BEST: &str = "It helps to turn off Best live, which needs the most.";
pub const HELP_ALLOW: &str = "It helps to close other programs, or to allow a lower quality in Settings.";
pub const REPEAT: [&str; 2] = ["Repeat this song: it goes on for ever", "The song repeats. Click to let it end"];
pub const SHUFFLE: [&str; 2] = ["Shuffle: play the songs of the list in random order", "Songs come in random order, each once before any comes again. Click to follow the list"];
pub const QUEUE: &str = "Queue";
pub const QUEUE_HINT: &str = "The songs in the queue, which are played next";
pub const QUEUE_EMPTY: &str = "The queue is empty. Right-click a song in the list to play it next or to add it here.";
pub const QUEUE_LINE: &str = "Click to play it now, drag to move it";
pub const CLEAR_QUEUE: &str = "Clear the queue";
pub const PLAY_NEXT: &str = "Play next";
pub const TO_QUEUE: &str = "Add to queue";
/// And then the name of the song.
pub const COMES_NEXT: &str = "Next:";
pub const QUEUED: &str = "In the queue:";
pub const OPEN: &str = "Open";
pub const OPEN_SONG: &str = "A song or a playlist…";
pub const OPEN_FOLDER: &str = "A folder and all below it…";
pub const ADD_FOLDER: &str = "One more folder…";
pub const ADD_FOLDER_TITLE: &str = "Open one more folder with songs, beside those that are open";
pub const OPEN_TITLE: &str = "Open a song";
pub const OPEN_FOLDER_TITLE: &str = "Open a folder with songs, also in the folders below it";
pub const LOOKING: &str = "Looking for songs…";
/// While the folders are read, and then the files in them.
pub const READING: &str = "Reading the folders…";
pub fn songs(n: usize) -> String {
    format!("{} {}", number(n), if n == 1 { "song" } else { "songs" })
}
pub fn part_of(some: usize, all: usize) -> String {
    format!("{} {OF} {}", number(some), number(all))
}
/// With a comma between the thousands.
pub fn number(n: usize) -> String {
    let digits = n.to_string();
    let first = digits.len() % 3;
    digits.chars().enumerate().flat_map(|(i, c)| (i > 0 && i % 3 == first).then_some(',').into_iter().chain([c])).collect()
}
pub const NO_SONGS: &str = "There are no songs in";
pub const NO_FOLDER: &str = "This cannot be read:";
pub const ALL_HIDDEN: &str = "The filter lets no song through from";
/// Of a list, before how many they are.
pub const MISSING: &str = "Songs that are not there:";
pub const AWAY: &str = "It cannot be read now.";
pub const REFRESH: &str = "Look for new songs in what is open (F5). The list also does it by itself.";
/// Before the name of the folder.
pub const UP: &str = "One folder up (Alt and up), to";
pub const ADD: &str = "Open one more folder beside this one. You can also drop folders on the window.";
pub const KEEP: &str = "Save the songs shown here as a playlist. It holds just these, whatever the filter is later.";
pub const KEEP_TITLE: &str = "Save the songs that are shown as a playlist";
/// Before how many songs could not be written.
pub const NOT_KEPT: &str = "without songs whose names cannot be written:";
/// Before what was asked for when the program was started.
pub const NOT_CALLED: &str = "There is no such song in what is open:";
pub const NO_OPTION: &str = "Unknown option:";
pub const HISTORY: &str = "What was played";
/// Where the song that plays is in the list.
pub const SHOW_NOW: &str = "Show the song that plays";
pub const NOT_IN_LIST: &str = "The song that plays is not in this list";
pub const UNHEARD: &str = "Not heard yet";
pub const GUEST: &str = "The filter leaves this song out. It is only shown because it plays.";
pub const HISTORY_HINT: &str = "What was played, day by day";
pub const NO_HISTORY: &str = "Nothing yet. How much of a song has to be heard is in the settings.";
/// The button with the bar and the arrow to the left.
/// The other when songs come in no order.
pub const TO_BEGINNING: [&str; 2] = ["To the beginning of the song; near its beginning, the song above it in the list", "To the beginning of the song; near its beginning, the song before it"];
pub const BEFORE: &str = "Back to the song you heard before";
pub const BEFORE_MORE: &str = "Hold it or right-click for the last ones";
pub const LATEST: &str = "Heard before";
pub const ALL_PLAYED: &str = "Day by day…";
pub const LOST: &str = "This is not there any more:";
/// Under the time line.
/// With the time after it.
pub const PART_HINT: &str = "Other instruments from here:";
pub const WARM_HINT: &str = "You often go back to this part";
/// Before the first three of these.
pub const WHEN: &str = "Played";
/// What a button says, what it says by itself, and what it does.
pub const PLAYED: [(&str, &str, &str); 4] = [
    ("today", "Played today", "Songs that were played today"),
    ("7 days", "Played in 7 days", "Songs that were played in the last 7 days"),
    ("30 days", "Played in 30 days", "Songs that were played in the last 30 days"),
    ("never", "Never played", "Songs that have not been played yet"),
];

/// How often a song was played.
pub fn times(n: usize, last: &str) -> String {
    match n {
        1 => format!("Played once, on {last}"),
        n => format!("Played {n} times, the last on {last}"),
    }
}

/// Above several folders.
pub const CLOSE_FOLDER: &str = "Close this folder. Nothing on the disk is touched.";
/// For a folder below one that was opened.
pub const LEAVE_OUT: &str = "Leave this folder out of the list. Nothing on the disk is touched.";
pub const LEFT_OUT: &str = "Folders that you left out of the list. Click to bring one back.";
pub const BRING_BACK: &str = "Bring back:";
pub fn left_out(n: usize) -> String {
    format!("{} left out", number(n))
}
pub const CLOSE_LIST: &str = "Close this playlist. Nothing on the disk is touched.";

/// How many of both are open.
pub fn open(folders: usize, lists: usize) -> String {
    let some = |n: usize, one: &str| (n > 0).then(|| format!("{n} {one}{}", if n == 1 { "" } else { "s" }));
    some(folders, "folder").into_iter().chain(some(lists, "playlist")).collect::<Vec<_>>().join(", ")
}
pub const FIND: &str = "Find";
/// What a playlist of several folders is called at first.
pub const SEVERAL: &str = "Songs";
pub const OF: &str = "of";
pub const SONGS: &str = "songs";
pub const NOTHING: &str = "No songs like that here";
/// Those with so many stars or more, and what that means.
pub const STARS: [(&str, &str); 5] = [("", "Only songs with a star"), ("2+", "Songs with 2 stars or more"), ("3+", "Songs with 3 stars or more"), ("4+", "Songs with 4 stars or more"), ("5", "Songs with 5 stars")];
pub const THIS_TUNE: &str = "Give this tune a star, and the song begins with it. The keys + and - give 1 to 5";
pub const NO_TUNE: &str = "Take the stars of this tune away. The keys + and - give 1 to 5";
pub const TUNE_FAVOURITE: &str = "One of its tunes has stars, and it begins with that";
pub const FILTER: &str = "Filter";
/// The menu beside it, for how the list is arranged.
pub const ARRANGE: &str = "Group and sort";
pub const GROUP: &str = "Group by";
/// Each with what is said of it when it is not the usual one.
pub const UNDER: [(&str, &str); 3] = [("Folder", ""), ("Artist", "Artists"), ("None", "Ungrouped")];
pub const NO_ARTIST: &str = "Unknown artist";
pub const SORT: &str = "Sort by";
/// Each one way and the other.
pub const SORTS: [[&str; 2]; 4] = [["Name, A to Z", "Name, Z to A"], ["Newest file first", "Oldest file first"], ["Format, A to Z", "Format, Z to A"], ["Largest first", "Smallest first"]];
/// The same in short, for the button. The usual one needs no word.
pub const SORTED: [[&str; 2]; 4] = [["", "Z to A"], ["Newest", "Oldest"], ["Format", "Format, Z to A"], ["Largest", "Smallest"]];
pub const TURN_ROUND: &str = "Click again to reverse";
pub const OWN_ORDER: &str = "Playlists keep their own order when grouped by folder.";
/// The dot beside the star.
pub const ONLY_NEW: &str = "Show only songs that you have not heard yet";
pub const ALL_HEARD: &str = "Show songs that you have heard again";
/// The star beside the filter.
pub const ONLY_STARS: &str = "Show only songs with stars. Hold it or right-click to choose how many";
pub const ALL_STARS: &str = "Show songs without stars again. Hold it or right-click to choose how many";
pub const OR_MORE: [&str; 5] = ["or more", "or more", "or more", "or more", "only"];
pub const FILTER_HINT: &str = "Show only some songs: favourites, formats, sizes, voices, and what they are made of";
pub const CLEAR: &str = "Clear";
pub const CLEAR_HINT: &str = "Show all songs again";
pub const NOT_THIS: &str = "Click to leave this out again";
/// What a song is made of, and what that means.
pub const KINDS: [(&str, &str); 3] = [("Synths", "Songs where a synthesizer makes all sounds. Of several tunes only those are shown that fit"), ("Samples", "Songs that only play samples"), ("Both", "Songs that have both synths and samples")];
/// Beside the kinds.
pub const REBUILDABLE: (&str, &str) = ("For Rebuilt synths", "Songs where that enhancement has much to do: a synthesizer can play at least half of what you hear, for the samples have a clear tone");
/// How much of a chiptune a song is: what a button says, what it says by itself, and what it does.
pub const CHIP: &str = "Chip";
pub const CHIPS: [(&str, &str, &str); 3] = [
    ("none", "No chip sound", "Songs with long samples or recordings"),
    ("some", "Some chip sound", "Songs with a few chip voices, or with synths that sound like more than a chip"),
    ("much", "Chiptunes", "Songs made of the shortest samples or of plain synths, with fast arpeggios"),
];
/// The same for its size.
pub const SIZE: &str = "Size";
pub const SIZES: [(&str, &str, &str); 5] = [
    ("<20 KB", "Under 20 KB", "The very smallest"),
    ("20–100", "20–100 KB", "Between 20 and 100 KB"),
    ("100–500", "100–500 KB", "Between 100 and 500 KB"),
    ("0.5–2 MB", "0.5–2 MB", "Between half a megabyte and two"),
    (">2 MB", "Over 2 MB", "The giants, and most recordings"),
];
/// The same for how many voices are heard.
pub const VOICES: &str = "Voices";
pub const VOICE_COUNTS: [(&str, &str, &str); 5] = [
    ("1–4", "1–4 voices", "Songs where at most 4 voices play something, as on an Amiga"),
    ("5–8", "5–8 voices", "Songs where 5 to 8 voices play something"),
    ("9–16", "9–16 voices", "Songs where 9 to 16 voices play something"),
    ("17–32", "17–32 voices", "Songs where 17 to 32 voices play something"),
    (">32", "Over 32 voices", "The largest: more than 32 voices play something"),
];
pub const TOPS_HINT: &str = "Songs where the treble of the samples ends between these two. A song without samples has none";
pub const GONE_THROUGH: &str = "songs gone through";
pub const FAVOURITE: &str = "Give it a star (key F for the song that plays). The keys + and - give 1 to 5";
pub const NO_FAVOURITE: &str = "Take the stars away (key F for the song that plays). The keys + and - give 1 to 5";
pub const COPY: &str = "Copy details";
pub const COPIED: &str = "Copied:";
pub const NOT_COPIED: &str = "The details could not be read";
pub const NOT_MARKED: &str = "This could not be written down";
/// While the sound waits for the computer.
pub const BUFFERING: &str = "Buffering";
pub const PREPARING_SOUND: &str = "Preparing the sound";
pub const PREPARING: &str = "Preparing the sounds";
#[cfg(windows)]
pub const SONG_FILES: &str = "Songs and recordings";
#[cfg(windows)]
pub const ALL_FILES: &str = "All files";
pub const EXPORT: &str = "Export";
pub const EXPORT_TITLE: &str = "Save the sound";
pub const EXPORT_HINT: &str = "Save as a FLAC or WAV file";
pub const BITS: &str = "BITS";
pub const DEPTHS: [(u16, &str, &str); 2] = [
    (24, "24 bit", "For keeping, and for further work"),
    (16, "16 bit", "As on a CD, in files of half the size or less. What is left out becomes a hiss far too soft to be heard at usual loudness"),
];
pub const QUALITY: &str = "QUALITY";
/// For files: what the menu says and what it means.
pub const QUALITIES: [(&str, &str); 3] = [
    ("Quick", "As it plays without Best live. The file is ready soonest."),
    ("Best", "128-point sinc, and 8 times the rate inside. False tones are at least 100 dB down, where nobody hears them."),
    ("Maximum", "512-point sinc, and 16 times the rate inside. False tones are at least 115 dB down, and 145 dB in Original and Clean. Takes about twice as long as Best."),
];
/// Above the files, where there is only one way to hear them.
pub const FILE: &str = "FILE";
pub const SPEAKERS: &str = "FOR SPEAKERS";
pub const HEADPHONES_ON: &str = "FOR HEADPHONES";
/// Goes into the name of the file.
pub const FOR_HEADPHONES: &str = ", headphones";
/// File type, sample rate and what the menu says.
pub const EXPORTS: [(&str, u32, &str); 6] = [
    ("flac", 44_100, "FLAC, 44.1 kHz (CD)"), ("flac", 48_000, "FLAC, 48 kHz"), ("flac", 96_000, "FLAC, 96 kHz (studio)"),
    ("wav", 44_100, "WAV, 44.1 kHz (CD)"), ("wav", 48_000, "WAV, 48 kHz"), ("wav", 96_000, "WAV, 96 kHz (studio)"),
];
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
/// Before the number of a voice, and the two of a recording.
pub const CHANNEL: &str = "CH";
pub const SOLO: &str = "Solo: hear only this voice, together with others that have S on. Hold Shift to hear this one alone and turn S off on the others. Shift-click it again, and all are back.";
pub const MUTE: &str = "Mute: leave this voice out. The others play on as they were.";
pub const ONLY_HEARD: &str = "Only what you hear:";
pub const BOTH: [&str; 2] = ["LEFT", "RIGHT"];
pub const SPECTRUM: &str = "Spectrum";
pub const SPECTROGRAM: &str = "Spectrogram";
/// Those above the channels, from left to right.
pub const PANELS: [&str; 3] = [SPECTROGRAM, SPECTRUM, STEREO];
pub const PANELS_ABOVE: &str = "Panels above the channels";
pub const PANELS_WHAT: &str = "The channels get the space of those you hide. You can also hide and show them by right-clicking a panel or a channel.";
pub const HIDE: &str = "Hide";

pub fn hide_or_show(panel: usize, on: bool) -> String {
    format!("{} {}", if on { HIDE } else { "Show" }, PANELS[panel].to_lowercase())
}

pub fn hidden(panel: usize) -> String {
    format!("{} is hidden. Right-click a channel to show it again.", PANELS[panel])
}
pub const STEREO: &str = "Stereo image";
pub const STEREO_WHAT: &str = "How the sound is spread. M is the middle: the same on both sides. S is the sides: what is different left and right. L and R are one side alone.\n\nThe dot below stands to the right when both sides go together. To the left of the middle it changes colour, and some of the sound would be lost on a single speaker.";
pub const LOW_RATE: &str = "Your sound output runs below 44.1 kHz, so the treble is missing. A headset does this while its microphone is in use.";
pub const PRESET_BACK: &str = "Previous preset";
pub const PRESET_NEXT: &str = "Next preset";
/// Follows the name when a knob has been turned since.
pub const EDITED: &str = " (edited)";
pub const OWN_PRESETS: &str = "YOUR OWN";
pub const SAVE: &str = "Save";
pub const SAVE_HINT: &str = "Keep the knobs as they are now under a name of your own";
/// Why there is nothing to save. What is changed elsewhere does not count, and somebody may have done just that.
pub fn nothing_to_save(preset: &str) -> String {
    format!("Nothing to save: the knobs are as in \u{201c}{preset}\u{201d}. Turn one first. The enhancements are not part of a preset.")
}

pub const PRESET_NAME: &str = "Name of your preset";
pub const NAME_TAKEN: &str = "That name belongs to a preset that came with the program";
pub const OWN_NAME_TAKEN: &str = "You already have a preset with that name";
pub const NOT_SAVED: &str = "Could not save the presets";
pub const RENAME: &str = "Rename";
pub const DELETE: &str = "Delete";
pub const NEW_TREBLE: &str = "Treble rebuilt above";

/// The window about the song that plays, and the sign beside the star that opens it.
pub const SONG_WINDOW: &str = "Song info";
pub const SONG_WINDOW_CLOSE: &str = "Close song info";
pub const PAGES: [&str; 4] = ["Overview", "Samples", "Sound", "Patterns"];
pub const NO_SONG: &str = "No song open";
pub const OPENING: &str = "Opening\u{2026}";
pub fn titled(song: &str) -> String {
    format!("{song} \u{2013} Wavelodia")
}
/// The second line of its display.
pub fn in_short(format: &str, channels: Option<usize>, long: &str) -> String {
    // Some formats tell the voices in their names.
    let voices = channels.filter(|_| !format.contains("voices")).map(|n| so_many(n, "channel"));
    [Some(format.to_owned()), voices, Some(long.to_owned())].into_iter().flatten().collect::<Vec<_>>().join("  \u{b7}  ")
}

pub const DOES_NOW: &str = "What Enhanced does to this song";
pub const WOULD_DO: &str = "What Enhanced would do to this song";
/// Beside those two: how it is set, or what is heard instead.
pub fn with_preset(name: &str) -> String {
    format!("Preset: {name}")
}
pub fn you_hear(mode: &str) -> String {
    format!("Now playing: {mode}")
}
/// What no switch is for: new treble above that of the samples, which end at so many kHz.
pub const TREBLE_MADE: &str = "Treble";
pub fn treble_made(top: u32) -> String {
    format!("The samples stop at {top} kHz, so the rest is rebuilt")
}
/// The same for a recording whose treble was cut off.
pub fn treble_regrown(top: u32) -> String {
    format!("The recording stops at {top} kHz, so the rest is rebuilt")
}
pub fn above(khz: u32) -> String {
    format!("above {khz} kHz")
}
/// Before the names of those that have no line of their own.
pub const ALSO_AT_WORK: &str = "Also active";
pub const ALSO_THERE: &str = "Also";
pub const OFF_NOW: &str = "Off, but would change this song";
pub const LOOKING_THROUGH: &str = "Checking the song\u{2026}";
pub const NONE_AT_WORK: &str = "None of the enhancements that are on apply to this song. The knobs still work.";
pub const NONE_AT_ALL: &str = "No enhancements apply to this song. The knobs still work.";

/// The page with the sounds of a song.
pub const LISTED_HEADS: [&str; 7] = ["No.", "Name", "Waveform", "Length", "Loop start", "Played at", "In Enhanced"];
/// The same if none of them is a sample.
pub const MADE_HEADS: [&str; 7] = ["No.", "Name", "Made of", "", "", "", ""];
pub const INSTRUMENTS: &str = "Instruments";
pub const NOT_HEARD: &str = "unused";
pub const NOT_IN_TUNE: &str = "not in this tune";
/// What is done to a sample: to its loop, its hiss, the same without a repeat, long loops, its end, its other side and its peaks.
pub const FOUND_IN: [&str; 7] = ["Loop click removed", "Less hiss", "Hiss doesn't loop", "Smoother loop", "Fades out naturally", "In stereo", "Peaks rebuilt"];
/// So many waveforms with so many points each.
pub fn waves(n: usize, each: usize) -> String {
    format!("{} \u{d7} {}", number(n), number(each))
}
/// From the fewest to the most points in a second.
pub fn played_at([low, high]: [f64; 2]) -> String {
    let khz = |v: f64| format!("{:.1}", v / 1000.0);
    if khz(low) == khz(high) { format!("{} kHz", khz(low)) } else { format!("{}\u{2013}{} kHz", khz(low), khz(high)) }
}
pub fn made_by(m: Maker) -> String {
    let all = |is: &[bool], names: [&str; 4]| names.iter().zip(is).filter(|n| *n.1).map(|n| *n.0).collect::<Vec<_>>().join(", ");
    match m {
        Maker::Ahx(waves) => all(&waves, ["triangle", "sawtooth", "square", "noise"]),
        Maker::StarTrekker(n) => format!("made by StarTrekker: {}", ["sine", "sawtooth", "square", "noise"][n % 4]),
        Maker::Opl => "FM chip on the sound card".to_owned(),
    }
}
pub const HIGHLIGHTED: &str = "Highlighted:";
/// What comes after that word, or stands alone if nothing is. `synths` is whether all that is dimmed are synthesizers.
pub fn highlighted(lit: bool, dimmed: bool, synths: bool) -> String {
    let now = if lit { "active." } else { "Nothing here is active." };
    let then = match (dimmed, synths) {
        (false, _) => "",
        (_, true) => "Dimmed: needs Rebuilt synths.",
        _ => "Dimmed: switched off.",
    };
    [now, then].into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}
/// Whether something that is done to a sample is that a synthesizer plays it.
pub fn is_synth(what: &str) -> bool {
    !FOUND_IN.contains(&what)
}
pub fn dimmed_is(mode: &str, any: bool) -> String {
    if any { format!("Now playing: {mode}. Dimmed: what Enhanced would do.") } else { format!("Now playing: {mode}.") }
}
pub const NOTHING_IN_SAMPLES: &str = "No clicks, hiss or synth sounds found in these samples.";
pub const READ_LETTER: &str = "Song message";
pub const THE_LETTER: &str = "Written by the composer and saved in the song.";
pub const TO_SAMPLES: &str = "Back to samples";
pub const NO_LETTER: &str = "No song message.";
pub const NO_ROOM_IN_MOD: &str = "MOD files can't hold a message, so composers used the names.";
pub const NO_ROOM_IN_XM: &str = "XM files can't hold a message, so composers used the names.";
pub const NO_ROOM_IN_S3M: &str = "S3M files can't hold a message, so composers used the names.";
pub const NO_NAMES_IN_FC: &str = "Future Composer doesn't save sample names.";
pub const NO_NAMES_IN_TFMX: &str = "TFMX doesn't save sample names, so they're listed by address.";
pub const NO_SAMPLES_IN_AHX: &str = "AHX has no samples. It generates its sounds while it plays.";
/// Where there is nothing to list: what is missing, and why.
pub const NO_SAMPLES_RECORDED: [&str; 2] = ["No samples", "This is a recording, so there are no separate sounds."];
pub const NO_SAMPLES_ATARI: [&str; 2] = ["No samples", "Everything here is generated by the Atari ST's sound chip."];
pub const NO_SAMPLES: [&str; 2] = ["No samples", "This song doesn't have any."];

pub const TWO_CURVES: &str = "Original vs Enhanced";
/// What the two curves show. `false_above` is where the samples of the song end, in kHz.
pub fn curves(false_above: Option<u32>) -> String {
    let false_tones = false_above.map_or(String::new(), |khz| format!(" Above {khz} kHz, Original is mostly artefacts."));
    format!("Average level in dB, matched for loudness.{false_tones}")
}
/// In each picture that has no curve yet, or not all of them.
pub const ANALYZING: &str = "Analyzing\u{2026}";
pub const MEASURE_SOON: &str = "Waiting to analyze\u{2026}";
pub fn measuring(what: &str, at: &str, long: &str) -> String {
    format!("Analyzing {what}: {at} of {long}")
}
pub const NOTHING_HEARD: &str = "This song is silent, so there's nothing to measure.";
pub fn at_frequency(hz: f64) -> String {
    if hz < 995.0 { format!("{:.0} Hz", (hz / 5.0).round() * 5.0) } else { format!("{:.1} kHz", hz / 1000.0) }
}
/// The letters of the window have no other minus, and one from another font lies too low.
pub const MINUS: char = '\u{2013}';
pub fn decibels(v: f32) -> String {
    let v = (v * 10.0).round() / 10.0;
    if v < 0.0 { format!("{MINUS}{:.1}", -v) } else { format!("{:.1}", v.abs()) }
}
/// With a sign on what is more than nought as well.
pub fn apart(v: f32) -> String {
    let words = decibels(v);
    if v >= 0.05 { format!("+{words}") } else { words }
}
/// A number on a scale.
pub fn whole(v: f32, signed: bool) -> String {
    let sign = if v < 0.0 { MINUS.to_string() } else if signed && v > 0.0 { "+".to_owned() } else { String::new() };
    format!("{sign}{:.0}", v.abs())
}
/// Something that lies below or above what is drawn.
pub fn beyond(edge: &str, below: bool) -> String {
    format!("{} {edge}", if below { '<' } else { '>' })
}
pub fn alike(v: f32) -> String {
    let v = (v * 100.0).round() / 100.0;
    if v < 0.0 { format!("{MINUS}{:.2}", -v) } else { format!("{:.2}", v.abs()) }
}
pub const LUFS: &str = "LUFS";

pub const AGAINST: &str = "Enhanced vs Original, dB";
pub fn false_above(khz: u32) -> String {
    format!("Above {khz} kHz, Original is mostly artefacts")
}
pub const IN_NUMBERS: &str = "Measurements";
/// What is measured, in what, and what it means.
pub const NUMBERS: [[&str; 3]; 4] = [
    ["Loudness", "LUFS", LOUDNESS_WHAT],
    ["True peak", "dBTP", "The highest peak, including between samples. Above 0 won't clip: Wavelodia turns it down before it plays or exports."],
    ["Peak to loudness", "dB", "The gap between the highest peak and the average loudness. It's small in heavily compressed music."],
    ["Stereo correlation", "1 = mono", "1: left and right are the same. 0: they have nothing in common. Below 0: they partly cancel out in mono."],
];
pub const NO_MARKS: &str = "Louder or wider isn't always better.";
pub const THROUGH: &str = "Loudness over time";
pub const ACROSS: &str = "Stereo width";
pub const ACROSS_WHAT: &str = "dB, higher = wider";
/// What the pictures show, for those who point at their names.
pub const SPECTRUM_HINT: &str = "Average level from bass (left) to treble (right), matched for loudness. The bars show where Enhanced is stronger or weaker than Original.";
pub const THROUGH_HINT: &str = "Averaged over 3 seconds, in LUFS. Closer to 0 is louder. Enhanced can last a little longer because of the reverb.";
pub const ACROSS_HINT: &str = "How wide the stereo sound is, from bass (left) to treble (right). 0 is full left/right separation, like on an Amiga. The lower the curve, the closer to mono.";
pub const MEASURED: &str = "Measured over the whole song";

pub const DETAILS: &str = "Details";
pub const COPIED_NOW: &str = "Copied";
pub const TITLE: &str = "Title";
pub const ARTIST: &str = "Artist";
pub const FROM_FILE: &str = "from the file name";
pub const FROM_SAMPLES: &str = "from the sample names";
pub const FORMAT: &str = "Format";
pub const TRACKER: &str = "Tracker";
pub const FILE_NAME: &str = "File";
pub const LENGTH: &str = "Length";
/// The page with the notes.
pub const AT_POSITION: &str = "Position";
pub const AT_PATTERN: &str = "Pattern";
pub fn in_all(positions: usize) -> String {
    format!(", {positions} in all")
}
pub const ROLLS: &str = "The line in the middle is what you hear. The notes roll past it.";
pub const POINT_AT_COMMAND: &str = "Point at a command to see what it does.";
pub const NO_PATTERNS: &str = "A recording has no patterns.";
pub fn patterns_later(format: &str) -> String {
    format!("Patterns can't be shown for {format} songs yet.")
}
const NO_EFFECT: &str = "Does nothing here";
const NO_VALUE: &str = "Does nothing without a value";
const NO_NOTE: &str = "Does nothing without a note";

/// What a command does, told in the way ProTracker writes it. `note` tells whether there is one in the same row, and `target` which
/// position it goes to, if it is one that does so.
pub fn mod_command(does: Option<(u8, u8)>, note: bool, made_with: Tracker, target: usize) -> String {
    let Some((command, value)) = does else { return NO_EFFECT.into() };
    let (x, y) = (value >> 4, value & 15);
    let slide = if x != 0 { format!("up {x} per tick") } else { format!("down {y} per tick") };
    let also = if value == 0 { String::new() } else { format!(", volume {slide}") };
    // Where one half is nought, that one stays as it was. StarTrekker only looks whether all of it is.
    let swing = |name: &str| match (x, y) {
        (0, 0) => format!("{name}, same speed and depth as before"),
        (0, _) if made_with != Tracker::StarTrekker => format!("{name}, depth {y}, same speed as before"),
        (_, 0) if made_with != Tracker::StarTrekker => format!("{name}, speed {x}, same depth as before"),
        _ => format!("{name}, speed {x}, depth {y}"),
    };
    let shape = |name: &str| {
        let shape = ["sine", "ramp", "square", "square"][usize::from(y & 3)];
        format!("{name} shape: {shape}{}", if y & 4 != 0 { ", not restarted by new notes" } else { "" })
    };
    let after = |n: u8| if n == 0 { "at once".to_owned() } else { format!("after {}", so_many(n.into(), "tick")) };
    match (command, x) {
        (1 | 2 | 0xa, _) if value == 0 => NO_VALUE.into(),
        (0, _) => format!("Arpeggio: the note, +{x} and +{y} semitones in turn"),
        (1, _) => format!("Slides the pitch up, {value} per tick"),
        (2, _) => format!("Slides the pitch down, {value} per tick"),
        (3, _) if value == 0 => "Slides to the target note, as fast as before".into(),
        (3, _) => format!("Slides to {} note, {value} per tick", if note { "this" } else { "the target" }),
        (4, _) => swing("Vibrato"),
        (5, _) => format!("Keeps sliding to the target note{also}"),
        (6, _) => format!("Keeps the vibrato going{also}"),
        (7, _) => swing("Tremolo"),
        (9, _) if value == 0 => "Starts as far into the sample as the last 9xx".into(),
        (9, _) if note => format!("Starts {} points into the sample", number(usize::from(value) * 256)),
        (9, _) => format!("Sample offset of {} points, for a later note", number(usize::from(value) * 256)),
        (0xa, _) => format!("Volume {slide}"),
        (0xb, _) => format!("Jumps to position {target:02}"),
        (0xc, _) => format!("Sets the volume to {} of 64", value.min(64)),
        (0xd, _) if value == 0 => "Goes to the next position".into(),
        (0xd, _) => format!("Goes to row {:02} of the next position", x * 10 + y),
        // The first programs have a slide there that goes on by itself.
        (0xe, _) if made_with == Tracker::Early => match (value, note) {
            (_, false) => NO_NOTE.into(),
            (0, _) => NO_VALUE.into(),
            _ => format!("Volume {slide}, and it goes on after this row"),
        },
        (0xe, 0) => format!("Turns the Amiga's sound filter {}", if y & 1 == 0 { "on" } else { "off" }),
        (0xe, 3) => if y == 0 { "Slides to notes smoothly again" } else { "Slides to notes in semitones" }.into(),
        (0xe, 4) => shape("Vibrato"),
        (0xe, 5) => format!("Sets the finetune to {}", match y { 0 => "0".to_owned(), 1..8 => format!("+{y}"), _ => format!("\u{2212}{}", 16 - y) }),
        (0xe, 6) if y == 0 => "The loop starts here".into(),
        (0xe, 6) => format!("Goes back to the start of the loop, {}", so_many(y.into(), "time")),
        (0xe, 7) => shape("Tremolo"),
        (0xe, 0xc) => format!("Cuts the note {}", after(y)),
        (0xe, 0xd) if !note => NO_NOTE.into(),
        (0xe, 0xd) => format!("Starts the note {}", after(y)),
        (0xe, 0xf) if y == 0 => "Stops inverting the loop of the sample".into(),
        (0xe, 0xf) => format!("Inverts the loop of the sample byte by byte, speed {y}"),
        (0xe, _) if y == 0 => NO_VALUE.into(),
        (0xe, 1) => format!("Pitch up {y}, once"),
        (0xe, 2) => format!("Pitch down {y}, once"),
        (0xe, 9) => format!("Starts the note again every {}", if y == 1 { "tick".to_owned() } else { format!("{y} ticks") }),
        (0xe, 0xa) => format!("Volume up {y}, once"),
        (0xe, 0xb) => format!("Volume down {y}, once"),
        (0xe, 0xe) => format!("Holds this row as long as {} more", so_many(y.into(), "row")),
        (0xf, _) if value == 0 => "Stops the song".into(),
        (0xf, _) if value < 32 => format!("Speed: {} per row", so_many(value.into(), "tick")),
        (0xf, _) => format!("Tempo: {value} BPM"),
        _ => NO_EFFECT.into(),
    }
}

pub const LOUDNESS: &str = "Loudness";
pub const LOUDNESS_WHAT: &str = "Average loudness of the whole song (EBU R 128), before Normalize and volume. Closer to 0 is louder.";
pub const CHANNELS: &str = "Channels";
pub const ORDER: &str = "Order";
pub const FILE_SIZE: &str = "Size";
/// What there can be several of: one of it.
pub const POSITIONS: &str = "position";
pub const PATTERNS: &str = "pattern";
pub const PARTS: &str = "part";
pub const SAMPLE: &str = "sample";
pub const INSTRUMENT: &str = "instrument";
pub const FM_INSTRUMENT: &str = "FM instrument";
pub const SYNTH: &str = "synth";
pub const WAVE: &str = "wave";
pub const KB: &str = "KB";
pub fn so_many(n: usize, one: &str) -> String {
    format!("{} {one}{}", number(n), if n == 1 || one == KB { "" } else { "s" })
}
/// Beside how many samples the file has, for what is told of them is told of those that the song uses.
pub fn samples_heard(n: usize) -> String {
    format!("{} used", so_many(n, SAMPLE))
}

pub fn so_many_heard(n: usize) -> String {
    format!("{n} used")
}
pub fn of_tunes(n: usize) -> String {
    format!("this tune, {n} in the file")
}
pub fn of_rows(positions: &str, rows: usize) -> String {
    format!("{positions} of {rows} rows")
}
pub fn of_samples(size: &str) -> String {
    format!("{size} of samples")
}
pub fn signed_with(format: &str, sign: &str) -> String {
    format!("{format} ({sign})")
}
pub fn made_for(format: &str, card: &str) -> String {
    format!("{format} for {card}")
}
pub fn revision(format: &str, n: u8) -> String {
    format!("{format}, revision {n}")
}
pub fn size(bytes: u64, two: bool) -> String {
    let kb = bytes as f64 / 1024.0;
    let size = if kb < 9999.5 { so_many(kb.round().max(1.0) as usize, KB) } else { format!("{:.1} MB", kb / 1024.0) };
    if two { format!("{size} in two files") } else { size }
}

/// How many enhancements are on, and how many of them find something to do in this song once that is known.
pub fn on_of(on: usize, of: usize, busy: Option<usize>) -> String {
    match busy.filter(|_| on > 0) {
        Some(n) if n == on => format!("{on} on, all at work"),
        Some(n) => format!("{on} on, {n} at work"),
        None => format!("{on} of {of} on"),
    }
}

/// What an enhancement finds to do in this song, whether it is on or not.
pub const WORKS: &str = "applies";
pub const NOTHING_HERE: &str = "does not apply";
pub const NEEDS_SYNTHS: &str = "needs Rebuilt synths";
/// The same for a new treble, or one might take it for broken.
pub const NOT_CUT: &str = "treble not cut off here";

/// The list of what a synthesizer can play in this song.
pub const REBUILT_SHOW: &str = "Show which sounds in this song";
pub const REBUILT_BACK: &str = "Back to the enhancements";
pub const REBUILT_WHAT: &str = "A synthesizer plays these when Rebuilt synths is on. All others stay samples.";
pub const REBUILT_HEADS: [&str; 4] = ["No.", "In the song", "What it became", "Voices"];
pub const NAMELESS: &str = "no name";
pub const QUOTE: char = '\u{201c}';

/// What the composer wrote beside a sample, as somebody else's words: it need not say anything about the sound.
pub fn quoted(name: &str) -> String {
    format!("{QUOTE}{}\u{201d}", name.trim())
}

/// The synthesizer that a sound became, and how it is set.
pub fn became(s: &Rebuilt) -> String {
    made_anew(s.known, s.patch.as_ref())
}
/// The same for what it goes by.
pub fn made_anew(known: Recipe, patch: Option<&Patch>) -> String {
    let Some(p) = patch.filter(|_| known == Recipe::Overtones) else {
        return match known {
            Recipe::Numbers(name, from) => format!("FM synth: {name} ({from})"),
            Recipe::Oscillators(name, from) => format!("Analogue synth: {name} ({from})"),
            Recipe::Overtones => "Additive synth".to_owned(),
        };
    };
    let like = p.wave.map(|w| match w {
        Wave::Sine => "sine",
        Wave::Saw => "like a sawtooth",
        Wave::Square => "like a square wave",
        Wave::Triangle => "like a triangle",
        Wave::Pulse => "like a pulse wave",
    });
    let overtones = (p.wave != Some(Wave::Sine)).then(|| if p.overtones == 1 { "1 overtone".to_owned() } else { format!("{} overtones", p.overtones) });
    let colour = match p.colour {
        Colour::Stays => None,
        Colour::Darker => Some("gets darker"),
        Colour::Brighter => Some("gets brighter"),
    };
    let set: Vec<String> = [like.map(str::to_owned), overtones, colour.map(str::to_owned)].into_iter().flatten().collect();
    format!("Additive synth: {}", set.join(", "))
}

/// Numbers of voices, those that follow each other together.
pub fn voices(which: Audible, of: usize) -> String {
    let mut runs: Vec<[usize; 2]> = Vec::new();
    for v in (1..=of).filter(|v| which.has(v - 1)) {
        match runs.last_mut() {
            Some(r) if r[1] + 1 == v => r[1] = v,
            _ => runs.push([v; 2]),
        }
    }
    runs.iter().map(|[a, b]| if a == b { a.to_string() } else if a + 1 == *b { format!("{a}, {b}") } else { format!("{a}\u{2013}{b}") }).collect::<Vec<_>>().join(", ")
}

/// What the key with a small keyboard on it, beside the name of a voice, is for.
pub fn synth_in_voice(now: bool) -> &'static str {
    if now { "Rebuilt synths in this voice, one of them now: show them" } else { "Rebuilt synths in this voice: show them" }
}
pub const SYNTHS_HERE: &str = "Rebuilt synths";
pub const SYNTHS_WHAT: &str = "A synthesizer plays these samples, each note for its own pitch and strength.";
pub const OVERTONES_WHAT: &str = "How strong the overtones are, the lowest on the left";
pub const ADDITIVE_WHAT: &str = "Additive: put together from pure tones, as strong as they were in the sample.";
pub const FM_WHAT: &str = "FM: waves that bend each other, as in the Yamaha synths of the 1980s. The sample was recognised as one of them.";
pub const ANALOGUE_WHAT: &str = "Analogue: two oscillators, a filter and a stereo chorus, built as in the synth itself. The sample was recognised as one from it, and only tells how to set it.";

/// Where else a synth of this voice is heard. `which` are all its voices.
pub fn also_in(which: Audible, here: usize, of: usize) -> String {
    let all = voices(Audible::only(|v| v != here && which.has(v)), of);
    match all.is_empty() {
        true => "only in this voice".to_owned(),
        false if all.parse::<usize>().is_ok() => format!("also in voice {all}"),
        false => format!("also in voices {all}"),
    }
}

pub fn in_samples(some: usize, all: usize) -> String {
    format!("in {some} of {all} samples")
}

/// What a song is made of, in short and in whole sentences. `to` is the rate at which it is played now.
///
/// The short one says how high the samples sound. It said how fast they are read, but who hears of 85 kHz looks for as much
/// treble, and there is none: a dark sample that is played far above its own pitch is read very fast and is still dark.
pub fn sounds(s: &Sounds, recorded: bool, to: u32) -> [String; 2] {
    let khz = |hz: f64, digits: i32| (hz / 1000.0 * 10f64.powi(digits)).round() / 10f64.powi(digits);
    let out = khz(f64::from(to), 3);
    let [low, high] = s.rates.map(f64::from);
    let to = f64::from(to);
    let made = format!("Its synthesizer sounds are made at {out} kHz from the start.");
    if high <= 0.0 {
        return if s.synths { [format!("synths at {out} kHz"), made] } else { [format!("{out} kHz"), String::new()] };
    }
    // That of a recording is a whole number. A song has many that are not, and there one digit is enough.
    let from = match [low, high].map(|r| khz(r, 1)) {
        _ if low == high && low.fract() == 0.0 => format!("{}", khz(low, 3)),
        [a, b] if a == b => format!("{a:.1}"),
        [a, b] => format!("{a:.1}–{b:.1}"),
    };
    let becomes = if high <= to { "upsampled" } else if low >= to { "downsampled" } else { "resampled" };
    if recorded {
        return if low == to { [format!("{out} kHz"), String::new()] } else { [format!("{from} kHz"), format!("Recorded at {from} kHz and {becomes} to {out} kHz.")] };
    }
    let top = khz(f64::from(s.top), 0).max(1.0);
    let samples = format!("Nearly all that is in its samples sounds below {top} kHz.\nThey are read at {from} kHz, faster the higher a note is, and {becomes} to {out} kHz.");
    if s.synths { [format!("synths + samples  ·  treble to {top} kHz"), format!("{samples}\n{made}")] } else { [format!("samples  ·  treble to {top} kHz"), samples] }
}

/// Where the treble of the songs that are looked for ends, in kHz.
pub fn span([from, to]: [Option<f32>; 2]) -> String {
    match (from, to) {
        (None, None) => "Any treble".into(),
        (Some(a), None) => format!("Treble to {a} kHz or higher"),
        (None, Some(b)) => format!("Treble to {b} kHz at most"),
        (Some(a), Some(b)) if a == b => format!("Treble to {a} kHz"),
        (Some(a), Some(b)) => format!("Treble to {a}–{b} kHz"),
    }
}

#[cfg(test)]
mod tests {
    use super::Sounds;

    /// What is orange in one theme is red in the next, and not every theme has a glow. The two lamps are only there in A500.
    #[test]
    fn no_words_belong_to_one_theme() {
        const LOOKS: [&str; 21] = ["orange", "amber", "red", "green", "blue", "violet", "purple", "yellow", "pink", "brown", "grey", "gray", "white", "black", "glow", "glows", "glowing", "lit", "shines", "lamp", "golden"];
        let all = include_str!("text.rs");
        let all = &all[..all.find("#[cfg(test)]").unwrap()];
        let mut seen = 0;
        for line in all.lines().map(str::trim_start).filter(|l| !l.starts_with("//") && ![super::POWER, super::DISK].iter().any(|lamp| l.contains(lamp))) {
            // Every second piece is between quotes.
            for words in line.split('"').skip(1).step_by(2) {
                seen += 1;
                let found = words.split(|c: char| !c.is_alphabetic()).find(|w| LOOKS.contains(&w.to_lowercase().as_str()));
                assert!(found.is_none(), "{found:?} in {words:?}");
            }
        }
        assert!(seen > 400, "{seen}");
    }

    #[test]
    fn a_version_has_no_nought_at_its_end() {
        assert_eq!(["1.0.0", "1.0.1", "1.10.0", "0.9.0", "1.0.0-rc.1"].map(super::shortened), ["1.0", "1.0.1", "1.10", "0.9", "1.0-rc.1"]);
    }

    #[test]
    fn voices_that_follow_each_other_are_told_together() {
        let told = |on: &[usize]| super::voices(wavelodia::Audible::only(|v| on.contains(&(v + 1))), 32);
        assert_eq!([told(&[]), told(&[3]), told(&[1, 2]), told(&[1, 3, 4, 5, 6, 9, 32])], ["", "3", "1, 2", "1, 3\u{2013}6, 9, 32"]);
        let also = |on: &[usize]| super::also_in(wavelodia::Audible::only(|v| on.contains(&(v + 1))), 1, 4);
        assert_eq!([also(&[2]), also(&[2, 3]), also(&[1, 2, 3, 4])], ["only in this voice", "also in voice 3", "also in voices 1, 3, 4"]);
    }

    #[test]
    fn the_sounds_are_told_by_their_right_names() {
        let made = "Its synthesizer sounds are made at 48 kHz from the start.";
        let read = |top, from, becomes| format!("Nearly all that is in its samples sounds below {top} kHz.\nThey are read at {from} kHz, faster the higher a note is, and {becomes} kHz.");
        for (top, rates, synths, to, short, long) in [
            (6420.0, [4143.0, 16574.3], false, 48_000, "samples  ·  treble to 6 kHz", read(6, "4.1–16.6", "upsampled to 48")),
            (3600.0, [8287.1, 8287.1], false, 44_100, "samples  ·  treble to 4 kHz", read(4, "8.3", "upsampled to 44.1")),
            (10_600.0, [2_500.0, 85_200.0], false, 48_000, "samples  ·  treble to 11 kHz", read(11, "2.5–85.2", "resampled to 48")),
            (200.0, [15_800.0, 16_700.0], true, 48_000, "synths + samples  ·  treble to 1 kHz", read(1, "15.8–16.7", "upsampled to 48") + "\n" + made),
            (0.0, [0.0; 2], true, 48_000, "synths at 48 kHz", made.into()),
            (0.0, [0.0; 2], false, 48_000, "48 kHz", String::new()),
        ] {
            assert_eq!(super::sounds(&Sounds { top, rates, synths, ..Sounds::default() }, false, to), [short.to_owned(), long]);
        }
        for (rate, to, short, long) in [(44_100.0, 48_000, "44.1 kHz", "Recorded at 44.1 kHz and upsampled to 48 kHz."), (11_025.0, 48_000, "11.025 kHz", "Recorded at 11.025 kHz and upsampled to 48 kHz."), (96_000.0, 48_000, "96 kHz", "Recorded at 96 kHz and downsampled to 48 kHz."), (48_000.0, 48_000, "48 kHz", "")] {
            assert_eq!(super::sounds(&Sounds { top: 9000.0, rates: [rate; 2], ..Sounds::default() }, true, to), [short, long]);
        }
    }
}
