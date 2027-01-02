use wavelodia::engine::{Amiga, Analysis, Mode, Stage, analyse, Options, Quality, dsp::loudness, file_gain, loudness::Level, length, master::true_peak, render};
use wavelodia::{Audible, Song, file, preset, tags::{Made, Tags}};
use std::path::{Path, PathBuf};

const HELP: &str = "wavelodia - plays AHX, Art of Noise, MusicLine, Future Composer, TFMX, ProTracker, Scream Tracker 3,
            FastTracker 2 and Impulse Tracker songs as they were, or taken further,
            and WAV, FLAC, MP3 and OGG Vorbis recordings

  wavelodia info    SONG                a TFMX song is two files, mdat.NAME and smpl.NAME: give the first
  wavelodia play    SONG [options]
  wavelodia render  SONG [options]      one WAV or FLAC, by the name in --out
  wavelodia compare SONG [options]      all three modes, at equal loudness
  wavelodia stages  SONG [options]      every output stage, at equal loudness
  wavelodia presets SONG [options]      every preset, at equal loudness
  wavelodia voices  SONG [options]      every voice by itself, each as strong as it is in the song

  --mode original|clean|enhanced   default enhanced
  --quality live|best|max        default best for files, live for play; max is for files: 512-point sinc and 16 times
                                 the rate inside, in about twice the time of best
  --out PATH                 file for render, folder for the others
  --format wav|flac          for those, default wav
  --rate HZ                  44100..192000, default 48000 (files)
  --bits 16|24               of the same files, default 24
  --equal-loudness on|off    files at -18 LUFS, measured as EBU R 128 says, or a little softer if their peaks are too
                             high for that; default off, which makes them as loud as their peaks allow
  --subsong N  --loops N
  --seconds S                when a song that goes on fades out, default 3600
  --volume 0..1              for play, default 1
  --preset NAME              all the settings below at once: neutral, standard, warm-tape, valve,
                             power-amp, close-up, wide-room, late-night, or one saved in the window;
                             default neutral; options after it change it further
  --amiga a1200|a500         which Amiga original sounds like, default a1200
  --width 0..1               0 mono, 0.6 a recording as it is, 1 hard Amiga stereo, default 1 in original and 0.6 in the
                             others; a recording in original is always as it is
  --room 0..2                reverb in enhanced, default 0.35
  --depth 0..1               near and far voices in enhanced, default 0.3; not for recordings
  --stage off|tape|triode|pushpull|transformer
                             what the sound passes through in enhanced, default off
  --warmth 0..1              how hard the stage is driven, default 0.5
  --bass 0..1                deeper bass in enhanced, default 0
  --body 0..1                resonance of an instrument's body in enhanced, default 0; not for recordings
  --strings 0..1             strings tuned to the song that ring along in enhanced, default 0; not for recordings
  --punch 0..1               sharper beginnings of notes in enhanced, default 0
  --movement on|off          long notes that stand still slowly change their colour in enhanced, never their pitch,
                             default on; not for recordings
  --varied-hits on|off       repeated notes and drums differ a little, as played by hand, in enhanced, default on;
                             not for recordings
  --early-reflections on|off each voice has the first echoes of its own place in the room, in enhanced, default on;
                             not for recordings
  --distant-echoes on|off    echoes that the composer wrote as softer notes stand further back, in enhanced, default on;
                             not for recordings
  --ringing-drums on|off     drums die away by themselves when something else takes their voice, in enhanced, default on;
                             only in songs of up to 8 voices
  --fixed-places on|off      each instrument has its own place in the room, whichever voice plays it, in enhanced,
                             default on; not for recordings
  --click-free-loops on|off  takes out clicks where the loops of samples are joined, in enhanced, default on;
                             not for recordings
  --flowing-loops on|off     strings and choirs whose loop is heard to begin again go on without it, in enhanced,
                             default off; not for recordings
  --full-tails on|off        drums that were cut short to save memory die away, in enhanced, default off;
                             not for recordings
  --full-peaks on|off        rebuilds peaks that were clipped when a sample was recorded, in enhanced, default off;
                             not for recordings
  --rebuilt-synths on|off    a synthesizer plays the samples that have a clear tone, note by note, in enhanced,
                             default off; not for recordings
  --fuller-synths on|off     with --rebuilt-synths on, gives thin synths several voices, a little out of tune, and more
                             overtones, in enhanced, default off; not for recordings
  --stereo-synths on|off     with --rebuilt-synths on, synths that have several voices play each of them by itself, in stereo,
                             in enhanced, default off; not for recordings
  --stereo-samples on|off    samples in stereo are heard in stereo in enhanced, default on; only a few songs for Impulse
                             Tracker and FastTracker 2 have any, and clean always plays them so
  --less-hiss on|off         turns down the hiss that goes round in the loops of sampled strings, choirs and the like,
                             in enhanced, default off; not for recordings
  --steady-hiss on|off       that hiss stays as strong as it is, but does not come round with the loop, in enhanced,
                             default off; not for recordings
  --true-tuning on|off       notes that the Amiga could only play nearly right are right, in enhanced, default off;
                             not for PC trackers, MusicLine and recordings
  --balance on|off           evens out the song's tone in enhanced, default on
  --treble on|off            grows a new top where the treble was cut off, as in small MP3s, in enhanced, default on
  --headphones on|off        sound around the head, clean and enhanced, default off
  --voices 1,3               only these voices of the song, all others silent";

type Error = Box<dyn std::error::Error>;

struct Args {
    command: String,
    song: PathBuf,
    mode: Mode,
    out: Option<PathBuf>,
    format: String,
    bits: u16,
    volume: f32,
    balance: bool,
    treble: bool,
    fixed_places: bool,
    written_echoes: bool,
    equal: bool,
    /// Whether a length was asked for.
    limited: bool,
    options: Options,
}

fn parse(mut args: impl Iterator<Item = String>) -> Result<Args, Error> {
    let (Some(command), Some(song)) = (args.next(), args.next()) else { return Err(HELP.into()) };
    let quality = if command == "play" { Quality::Live } else { Quality::Best };
    let mut a = Args { command, song: song.into(), mode: Mode::Enhanced, out: None, format: "wav".into(), bits: 24, volume: 1.0, balance: true, treble: true, fixed_places: true, written_echoes: true, equal: false, limited: false, options: preset::first(Options { quality, ..Options::default() }) };
    while let Some(flag) = args.next() {
        let value = args.next().ok_or_else(|| format!("{flag} needs a value"))?;
        match flag.as_str() {
            // Where there are two, the second is what it was called until 1.0.0-rc.1, and scripts may have that.
            "--mode" => {
                a.mode = Mode::ALL.into_iter().find(|m| m.name() == value).ok_or_else(|| format!("unknown mode {value}"))?;
            }
            "--format" if matches!(value.as_str(), "wav" | "flac") => a.format = value,
            "--quality" => {
                a.options.quality = match value.as_str() {
                    "live" => Quality::Live,
                    "best" => Quality::Best,
                    "max" => Quality::Utmost,
                    _ => return Err(format!("unknown quality {value}").into()),
                }
            }
            "--preset" => a.options = preset::find(&value).ok_or_else(|| format!("unknown preset {value}"))?.sound.on(a.options),
            "--depth" => a.options.depth = value.parse::<f32>()?.clamp(0.0, 1.0),
            "--stage" => a.options.stage = Stage::ALL.into_iter().find(|s| s.name() == value).ok_or_else(|| format!("unknown stage {value}"))?,
            "--warmth" => a.options.warmth = value.parse::<f32>()?.clamp(0.0, 1.0),
            "--bass" => a.options.bass = value.parse::<f32>()?.clamp(0.0, 1.0),
            "--body" => a.options.body = value.parse::<f32>()?.clamp(0.0, 1.0),
            "--strings" => a.options.strings = value.parse::<f32>()?.clamp(0.0, 1.0),
            "--punch" => a.options.punch = value.parse::<f32>()?.clamp(0.0, 1.0),
            "--movement" if matches!(value.as_str(), "on" | "off") => a.options.movement = value == "on",
            "--varied-hits" if matches!(value.as_str(), "on" | "off") => a.options.variation = value == "on",
            "--early-reflections" | "--placed-echoes" if matches!(value.as_str(), "on" | "off") => a.options.placed = value == "on",
            "--fixed-places" if matches!(value.as_str(), "on" | "off") => a.fixed_places = value == "on",
            "--distant-echoes" | "--written-echoes" if matches!(value.as_str(), "on" | "off") => a.written_echoes = value == "on",
            "--ringing-drums" if matches!(value.as_str(), "on" | "off") => a.options.ringing = value == "on",
            "--click-free-loops" | "--clean-loops" if matches!(value.as_str(), "on" | "off") => a.options.clean_loops = value == "on",
            "--flowing-loops" if matches!(value.as_str(), "on" | "off") => a.options.flowing_loops = value == "on",
            "--full-tails" if matches!(value.as_str(), "on" | "off") => a.options.full_tails = value == "on",
            "--full-peaks" if matches!(value.as_str(), "on" | "off") => a.options.full_peaks = value == "on",
            "--rebuilt-synths" if matches!(value.as_str(), "on" | "off") => a.options.rebuilt = value == "on",
            "--fuller-synths" if matches!(value.as_str(), "on" | "off") => a.options.fuller = value == "on",
            "--stereo-synths" | "--separate-voices" if matches!(value.as_str(), "on" | "off") => a.options.voices = value == "on",
            "--stereo-samples" | "--both-sides" if matches!(value.as_str(), "on" | "off") => a.options.both_sides = value == "on",
            "--equal-loudness" if matches!(value.as_str(), "on" | "off") => a.equal = value == "on",
            "--less-hiss" if matches!(value.as_str(), "on" | "off") => a.options.less_hiss = value == "on",
            "--steady-hiss" | "--fresh-hiss" if matches!(value.as_str(), "on" | "off") => a.options.fresh_hiss = value == "on",
            "--true-tuning" if matches!(value.as_str(), "on" | "off") => a.options.true_tuning = value == "on",
            "--balance" if matches!(value.as_str(), "on" | "off") => a.balance = value == "on",
            "--treble" if matches!(value.as_str(), "on" | "off") => a.treble = value == "on",
            "--headphones" if matches!(value.as_str(), "on" | "off") => a.options.headphones = value == "on",
            "--voices" => {
                let all: Vec<usize> = value.split(',').map(|v| v.trim().parse()).collect::<Result<_, _>>()?;
                a.options.heard = Audible::only(|v| all.contains(&(v + 1)));
            }
            "--room" => a.options.room = value.parse::<f32>()?.clamp(0.0, 2.0),
            "--out" => a.out = Some(value.into()),
            "--rate" => a.options.rate = value.parse()?,
            "--bits" => a.bits = value.parse()?,
            "--subsong" => a.options.subsong = value.parse()?,
            "--loops" => a.options.loops = value.parse()?,
            "--seconds" => {
                a.options.max_seconds = value.parse()?;
                a.limited = true;
            }
            "--volume" => a.volume = value.parse()?,
            "--width" => {
                a.options.width = value.parse()?;
                a.options.amiga_width = a.options.width;
            }
            "--amiga" => a.options.amiga = Amiga::ALL.into_iter().find(|m| m.name().eq_ignore_ascii_case(&value)).ok_or_else(|| format!("unknown Amiga {value}"))?,
            _ => return Err(format!("unknown option {flag}\n\n{HELP}").into()),
        }
    }
    if a.command == "play" && a.options.quality == Quality::Utmost {
        return Err("--quality max is for files; play has live and best".into());
    }
    if !(44_100..=192_000).contains(&a.options.rate) || !(0.0..=1.0).contains(&a.options.width) {
        return Err("--rate must be 44100..192000 and --width 0..1".into());
    }
    if ![16, 24].contains(&a.bits) {
        return Err("--bits must be 16 or 24".into());
    }
    Ok(a)
}

fn scale(x: &mut [[f32; 2]], g: f32) {
    x.iter_mut().flatten().for_each(|s| *s *= g);
}

/// Highest peak in written files, about -1 dBFS.
const CEILING: f32 = 0.89;

fn main() {
    if let Err(e) = wavelodia::guarded(run).unwrap_or_else(|e| Err(e.into())) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Error> {
    let mut a = parse(std::env::args().skip(1))?;
    let song = Song::open(&a.song).map_err(|e| e.to_string())?;
    let analysis = if a.command == "info" { Analysis::default() } else { analyse(&song, a.options.subsong) };
    if a.balance {
        a.options.tone = analysis.tone;
    }
    a.options.level = analysis.level;
    a.options.tuned = analysis.tuned;
    a.options.struck = analysis.struck;
    a.options.usual = analysis.usual;
    if a.fixed_places {
        a.options.chairs = analysis.chairs;
    }
    if a.written_echoes {
        a.options.written = analysis.written;
    }
    a.options.edge = if a.treble { analysis.edge } else { [0.0; 2] };
    // Recordings may be longer than any song, and are played as long as they are. Several takes at once would be too much.
    if song.recorded() && !a.limited && matches!(a.command.as_str(), "render" | "play") {
        a.options.max_seconds = f64::MAX;
    }
    let stem = wavelodia::title(&a.song);
    match a.command.as_str() {
        "info" => {
            println!("{}: {}, {:.0} s", if song.name().is_empty() { &stem } else { song.name() }, song.describe(), length(&song, a.options.subsong, 3600.0));
        }
        "render" => {
            let out = a.out.unwrap_or_else(|| format!("{stem}_{}.wav", a.mode.name()).into());
            if out.canonicalize().ok().is_some_and(|p| a.song.canonicalize().ok() == Some(p)) {
                return Err("--out is the song itself".into());
            }
            if song.recorded() {
                file::fits(length(&song, 0, 0.0).min(a.options.max_seconds), a.options.rate)?;
            }
            let mut x = render(&song, a.mode, &a.options);
            let level = Level::of(a.options.rate, &x);
            let gain = level.filter(|_| a.equal).map_or_else(|| file_gain(&song, a.mode, &x), Level::gain);
            if let Some(l) = level {
                println!("loudness {:.1} LUFS, peak {:.1} dBTP, and {:+.1} dB for the file", l.loud, l.peak, 20.0 * gain.log10());
            }
            scale(&mut x, gain);
            let loud = level.map(|l| l.loud + 20.0 * gain.log10());
            let tags = Tags::of(&Made { song: &song, path: &a.song, mode: a.mode, options: &a.options, kind: file::kind(&out), bits: a.bits, seconds: length(&song, a.options.subsong, 3600.0), loud });
            file::write_told(&out, a.options.rate, a.bits, &x, &tags)?;
            println!("{} ({:.1} s)", out.display(), x.len() as f64 / f64::from(a.options.rate));
        }
        "compare" => {
            let takes = Mode::ALL.map(|m| (m.name(), m, a.options));
            compare((&song, &a.song), &takes, &stem, a.out, &a.format, a.bits)?;
        }
        "stages" => {
            let takes = Stage::ALL.map(|stage| (stage.name(), Mode::Enhanced, Options { stage, ..a.options }));
            compare((&song, &a.song), &takes, &stem, a.out, &a.format, a.bits)?;
        }
        "presets" => {
            let all = preset::built_in();
            let names: Vec<String> = all.iter().map(|p| p.name.to_lowercase().replace(' ', "-")).collect();
            let takes: Vec<_> = all.iter().zip(&names).map(|(p, name)| (name.as_str(), Mode::Enhanced, p.sound.on(a.options))).collect();
            compare((&song, &a.song), &takes, &stem, a.out, &a.format, a.bits)?;
        }
        "voices" => voices((&song, &a.song), &a, &stem)?,
        "play" => play(song, &a, analysis.gain)?,
        other => return Err(format!("unknown command {other}\n\n{HELP}").into()),
    }
    Ok(())
}

/// Writes several takes of a song that differ in nothing but their sound.
fn compare((song, path): (&Song, &Path), takes: &[(&str, Mode, Options)], stem: &str, dir: Option<PathBuf>, format: &str, bits: u16) -> Result<(), Error> {
    let dir = dir.unwrap_or_else(|| ".".into());
    std::fs::create_dir_all(&dir)?;
    // Independent jobs.
    let mut all: Vec<_> = std::thread::scope(|t| {
        let jobs: Vec<_> = takes.iter().map(|(_, m, o)| t.spawn(move || render(song, *m, o))).collect();
        jobs.into_iter().map(|j| j.join().expect("rendering failed")).collect()
    });
    // Some ring for longer than others, and that is not to count.
    let shared = all.iter().map(Vec::len).min().unwrap_or(0);
    for (x, (_, _, o)) in all.iter_mut().zip(takes) {
        let g = 10f64.powf((-20.0 - loudness(&x[..shared], f64::from(o.rate))) / 20.0);
        scale(x, g as f32);
    }
    let seconds = length(song, takes[0].2.subsong, 3600.0);
    let common = (CEILING / all.iter().map(|x| true_peak(x)).fold(0.0, f32::max)).min(4.0);
    for (x, (name, mode, options)) in all.iter_mut().zip(takes) {
        scale(x, common);
        let out = dir.join(format!("{stem}_{name}.{format}"));
        let made = Made { song, path, mode: *mode, options, kind: file::kind(&out), bits, seconds, loud: Level::of(options.rate, x).map(|l| l.loud) };
        file::write_told(&out, options.rate, bits, x, &Tags::of(&made))?;
        println!("{} ({:.1} s, peak {:.2})", out.display(), x.len() as f64 / f64::from(options.rate), true_peak(x));
    }
    Ok(())
}

/// Writes the song and then every voice of it by itself, all turned up as much as the song is. One that would be clipped then is turned
/// up less, and that is told.
fn voices((song, path): (&Song, &Path), a: &Args, stem: &str) -> Result<(), Error> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let dir = a.out.clone().unwrap_or_else(|| ".".into());
    std::fs::create_dir_all(&dir)?;
    let seconds = length(song, a.options.subsong, 3600.0);
    let write = |name: &str, options: &Options, x: &mut [[f32; 2]], gain: f32| -> Result<(), Error> {
        let gain = gain.min(CEILING / true_peak(x).max(1e-9));
        scale(x, gain);
        let out = dir.join(format!("{stem}_{name}.{}", a.format));
        let made = Made { song, path, mode: a.mode, options, kind: file::kind(&out), bits: a.bits, seconds, loud: Level::of(options.rate, x).map(|l| l.loud) };
        file::write_told(&out, options.rate, a.bits, x, &Tags::of(&made))?;
        println!("{name}: {:+.1} dB for the file, {}", 20.0 * gain.log10(), out.display());
        Ok(())
    };
    let whole = Options { heard: Audible::ALL, ..a.options };
    let mut all = render(song, a.mode, &whole);
    let gain = file_gain(song, a.mode, &all);
    write("song", &whole, &mut all, gain)?;
    drop(all);
    // A few at a time, for each takes as much memory as the whole song.
    let (next, last) = (AtomicUsize::new(0), song.channels(a.options.subsong));
    let some = || -> Result<(), String> {
        loop {
            let v = next.fetch_add(1, Ordering::Relaxed);
            if v >= last {
                return Ok(());
            }
            if !a.options.heard.has(v) {
                continue;
            }
            let options = Options { heard: Audible::only(|w| w == v), ..a.options };
            let mut x = render(song, a.mode, &options);
            if x.iter().flatten().any(|s| s.abs() > 1e-5) {
                write(&format!("voice{}", v + 1), &options, &mut x, gain).map_err(|e| e.to_string())?;
            }
        }
    };
    std::thread::scope(|t| {
        let hands: Vec<_> = (0..3).map(|_| t.spawn(some)).collect();
        hands.into_iter().try_for_each(|h| h.join().expect("rendering failed"))
    })?;
    Ok(())
}

/// Plays until the song is over.
#[cfg(feature = "play")]
fn play(song: Song, a: &Args, gain: f32) -> Result<(), Error> {
    use wavelodia::live::{Live, Order};
    let mut live = Live::new()?;
    let name = wavelodia::title(&a.song);
    println!("{} [{}] {} Hz, Ctrl+C stops", if song.name().is_empty() { &name } else { song.name() }, a.mode.name(), live.rate);
    if live.rate < wavelodia::live::FULL_RATE {
        println!("The sound output runs at only {} Hz, so the treble is missing. A headset does this while its microphone is in use.", live.rate);
    }
    live.volume(a.volume);
    let order = Order { song: std::sync::Arc::new(song), mode: a.mode, options: a.options, gain };
    live.play(order.clone(), 0.0);
    while !live.state().finished {
        if live.lost() {
            return Err("the sound output is gone".into());
        }
        if live.moved() {
            let at = live.state().time;
            // Closed first, for some cards have room for one only.
            drop(live);
            live = Live::new()?;
            live.volume(a.volume);
            live.play(order.clone(), at);
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    println!("gaps in the sound: {}", live.state().gaps);
    if live.state().eased.is_some() {
        println!("That quality took longer than the song, so it was played in a simpler one.");
    }
    Ok(())
}

#[cfg(not(feature = "play"))]
fn play(_: Song, _: &Args, _: f32) -> Result<(), Error> {
    Err("built without the play feature".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What two words after a song ask for.
    fn asked(flag: &str, value: &str) -> String {
        let a = parse(["render", "a.mod", flag, value].into_iter().map(String::from)).unwrap_or_else(|e| panic!("{flag}: {e}"));
        format!("{:?}", (a.balance, a.treble, a.fixed_places, a.written_echoes, a.equal, a.options))
    }

    #[test]
    fn every_switch_in_the_help_is_taken() {
        let all: Vec<&str> = HELP.lines().filter_map(|l| l.trim_start().split_once(" on|off")).map(|(name, _)| name).collect();
        assert!(all.len() >= 20, "{all:?}");
        for name in all {
            assert_ne!(asked(name, "on"), asked(name, "off"), "{name}");
        }
    }

    #[test]
    fn what_was_renamed_is_taken_by_its_old_name() {
        for (old, new) in [("placed-echoes", "early-reflections"), ("written-echoes", "distant-echoes"), ("clean-loops", "click-free-loops"), ("fresh-hiss", "steady-hiss"), ("separate-voices", "stereo-synths"), ("both-sides", "stereo-samples")] {
            assert!(HELP.contains(&format!("--{new} on|off")) && !HELP.contains(&format!("--{old} ")), "{new}");
            for value in ["on", "off"] {
                assert_eq!(asked(&format!("--{old}"), value), asked(&format!("--{new}"), value), "{old} {value}");
            }
        }
    }
}
