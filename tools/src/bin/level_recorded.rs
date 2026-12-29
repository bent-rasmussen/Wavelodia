//! How much louder or softer each setting makes recordings; the numbers in `makeup_recorded` come from here.
//! Songs given to it are first played in `Enhanced` and kept as recordings.
use wavelodia::engine::{Mode, Options, Stage, dsp::loudness, measure, render};
use wavelodia::{Song, file};

fn main() {
    let songs: Vec<Song> = std::env::args().skip(1).map(|p| {
        let song = Song::open(p.as_ref()).unwrap_or_else(|e| panic!("{p}: {e}"));
        if song.recorded() {
            return song;
        }
        let mut x = render(&song, Mode::Enhanced, &Options { max_seconds: 20.0, ..Options::default() });
        x.drain(..x.len().min(48_000 * 3));
        let peak = x.iter().flatten().fold(1e-6f32, |m, s| m.max(s.abs()));
        x.iter_mut().flatten().for_each(|s| *s *= 0.9 / peak);
        let path = std::env::temp_dir().join(format!("wavelodia-level-{}.wav", std::process::id()));
        file::write(&path, 48_000, 24, &x).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        Song::load(&bytes).unwrap_or_else(|e| panic!("{e}"))
    }).collect();
    let usual = Options { max_seconds: f64::MAX, ..Options::default() };
    let kinds: Vec<(Mode, Options, String)> = [
        (Mode::Clean, Options { headphones: true, ..usual }, "clean, headphones"),
        (Mode::Enhanced, usual, "usual"),
        (Mode::Enhanced, Options { headphones: true, ..usual }, "headphones"),
        (Mode::Enhanced, Options { bass: 0.0, ..usual }, "bass 0"),
        (Mode::Enhanced, Options { bass: 1.0, ..usual }, "bass 1"),
        (Mode::Enhanced, Options { punch: 0.0, ..usual }, "punch 0"),
        (Mode::Enhanced, Options { punch: 1.0, ..usual }, "punch 1"),
        (Mode::Enhanced, Options { room: 0.0, ..usual }, "room 0"),
        (Mode::Enhanced, Options { room: 2.0, ..usual }, "room 2"),
        (Mode::Enhanced, Options { width: 0.0, ..usual }, "width 0"),
        (Mode::Enhanced, Options { width: 1.0, ..usual }, "width 1"),
    ].map(|(m, o, n)| (m, o, n.to_owned())).into_iter().chain(Stage::ALL.into_iter().flat_map(|stage| [0.0, 0.5, 1.0].map(|warmth| (Mode::Enhanced, Options { stage, warmth, ..usual }, format!("{} {warmth}", stage.name()))))).collect();
    let all: Vec<Vec<f64>> = songs.iter().map(|s| {
        let (_, a) = measure(s, 0);
        let plain = loudness(&render(s, Mode::Original, &usual), 48_000.0);
        std::thread::scope(|t| {
            let (a, kinds) = (&a, &kinds);
            let jobs: Vec<_> = (0..4).map(|k| t.spawn(move || kinds.iter().skip(k).step_by(4).map(|(m, o, _)| loudness(&render(s, *m, &Options { level: a.level, tone: a.tone, ..*o }), 48_000.0) - plain).collect::<Vec<_>>())).collect();
            let parts: Vec<Vec<f64>> = jobs.into_iter().map(|j| j.join().unwrap()).collect();
            (0..kinds.len()).map(|i| parts[i % 4][i / 4]).collect()
        })
    }).collect();
    for (i, (_, _, name)) in kinds.iter().enumerate() {
        let v: Vec<f64> = all.iter().map(|a| a[i]).collect();
        println!("{name:20} {:+.2} dB   {}", v.iter().sum::<f64>() / v.len() as f64, v.iter().map(|v| format!("{v:+.2}")).collect::<Vec<_>>().join(" "));
    }
}
