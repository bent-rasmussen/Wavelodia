//! Where the instruments of a song get their places: how much of what is heard each one is, where its voices are, and
//! where its chair is. Then how many of the notes are on another side than the one before by the same instrument.
//! usage: chairs SONG...
use wavelodia::Song;
use wavelodia::engine::{analyse, chairs};

fn main() {
    for path in std::env::args().skip(1) {
        let song = Song::open(path.as_ref()).unwrap();
        let t = std::time::Instant::now();
        let a = analyse(&song, 0);
        println!("{}, looked at in {:.2} s", wavelodia::title(path.as_ref()), t.elapsed().as_secs_f64());
        for line in chairs::explain(&song, 0, &a.chairs) {
            println!("  {line}");
        }
    }
}
