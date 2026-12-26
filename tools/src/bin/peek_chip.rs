//! Prints what each voice of a TFMX or ProTracker song does: SONG TUNE FROM TO, in ticks.
use wavelodia::{Song, engine};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let path = std::path::Path::new(&a[1]);
    let song = Song::open(path).unwrap();
    let mut r = engine::on_chip(&song, a[2].parse().unwrap()).unwrap();
    let (from, to): (usize, usize) = (a[3].parse().unwrap(), a[4].parse().unwrap());
    for t in 0..to {
        let Some(n) = r.tick() else { break };
        let v = r.voices();
        if t >= from {
            println!("tick {t} ({n} clocks) at {:?}", r.place());
            v.iter().enumerate().for_each(|(i, v)| println!("   {i}: {} period {} volume {:.2} start {:?} next {:?}", if v.on { "on " } else { "off" }, v.period, v.volume, v.start.map(|s| (s.start, s.len)), (v.next.start, v.next.len)));
        }
    }
}
