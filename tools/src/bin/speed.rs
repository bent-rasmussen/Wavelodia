//! How many times faster than the song itself the sound is made, in the worst second of eight, a little way in: below 1
//! it cannot be played live.
//! usage: speed SONG...
use std::time::Instant;
use wavelodia::Song;
use wavelodia::engine::{Block, Mode, Options, Player, Quality};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("{:>6} {:>8} {:>8} {:>8} {:>8}", "voices", "original", "clean", "enhanced", "best");
    for name in std::env::args().skip(1) {
        let song = Song::open(name.as_ref()).map_err(|e| format!("{name}: {e}"))?;
        let worst = [(Mode::Original, Quality::Live), (Mode::Clean, Quality::Live), (Mode::Enhanced, Quality::Live), (Mode::Enhanced, Quality::Best)].map(|(mode, quality)| {
            let mut p = Player::new(&song, mode, &Options { quality, ..Options::default() });
            let (mut block, mut worst) = (Block::default(), f64::MAX);
            p.seek(20.0);
            while p.time() < 28.0 {
                let (from, begun) = (p.time(), Instant::now());
                while p.time() < from + 1.0 && p.next_block(&mut block) {}
                if p.time() < from + 0.5 {
                    break;
                }
                worst = worst.min((p.time() - from) / begun.elapsed().as_secs_f64());
            }
            worst
        });
        println!("{:>6} {:>8.1} {:>8.1} {:>8.1} {:>8.1}  {}", song.channels(0), worst[0], worst[1], worst[2], worst[3], wavelodia::title(name.as_ref()));
    }
    Ok(())
}
