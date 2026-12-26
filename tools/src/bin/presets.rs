//! Loudness of each preset against `Original`, and what single knobs do to it.
//! usage: presets SECONDS SONG...
use wavelodia::engine::{Mode, Options, Stage, analyse, dsp::loudness, render};
use wavelodia::{Song, preset};

fn main() {
    let mut args = std::env::args().skip(1);
    let max_seconds: f64 = args.next().and_then(|s| s.parse().ok()).expect("seconds");
    let songs: Vec<_> = args.map(|p| Song::open(p.as_ref()).unwrap()).map(|s| { let a = analyse(&s, 0); (s, a) }).collect();
    let usual = Options::default();
    let mut takes: Vec<(String, Options)> = preset::built_in().into_iter().map(|p| (p.name, p.sound.on(usual))).collect();
    let knobs: [(&str, fn(&mut Options, f32), f32); 8] = [
        ("width", |o, v| o.width = v, 1.0), ("depth", |o, v| o.depth = v, 1.0), ("room", |o, v| o.room = v, 2.0), ("bass", |o, v| o.bass = v, 1.0),
        ("body", |o, v| o.body = v, 1.0), ("strings", |o, v| o.strings = v, 1.0), ("punch", |o, v| o.punch = v, 1.0), ("warmth", |o, v| o.warmth = v, 1.0),
    ];
    // Only the presets, unless PRESETS_ALL is set.
    let all = std::env::var_os("PRESETS_ALL").is_some();
    for (name, set, top) in knobs.into_iter().filter(|_| all) {
        for v in [0.0, top] {
            let mut o = usual;
            set(&mut o, v);
            takes.push((format!("{name} {v}"), o));
        }
    }
    for stage in Stage::ALL.into_iter().filter(|_| all) {
        for warmth in [0.0, 1.0] {
            takes.push((format!("{} {warmth}", stage.name()), Options { stage, warmth, ..usual }));
        }
    }
    let level = |s: &Song, m, o: &Options| loudness(&render(s, m, o), 48_000.0);
    let normal: Vec<f64> = songs.iter().map(|(s, _)| level(s, Mode::Original, &Options { max_seconds, ..usual })).collect();
    // Three at a time: each render uses more than one core itself.
    let next = std::sync::atomic::AtomicUsize::new(0);
    let lines = std::sync::Mutex::new(vec![String::new(); takes.len()]);
    std::thread::scope(|t| for _ in 0..3 {
        t.spawn(|| while let Some((i, (name, o))) = { let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed); takes.get(i).map(|t| (i, t)) } {
            let d: Vec<f64> = songs.iter().zip(&normal).map(|((s, a), n)| level(s, Mode::Enhanced, &Options { tone: a.tone, tuned: a.tuned, max_seconds, ..*o }) - n).collect();
            let all = d.iter().map(|v| format!("{v:+.1}")).collect::<Vec<_>>().join(" ");
            lines.lock().unwrap()[i] = format!("{name:16} {:+.1} dB   {all}", d.iter().sum::<f64>() / d.len() as f64);
        });
    });
    println!("{}", lines.into_inner().unwrap().join("\n"));
}
