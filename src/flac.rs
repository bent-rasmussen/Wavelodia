//! Writes FLAC, the same sound in less space, as RFC 9639 describes it. Each block of 4096 frames is predicted from what
//! came just before, and only the error of the prediction is written, in as few bits as its size asks for. Loud sound in
//! 24 bits has errors of 16 bits and more, which the older of the two ways to write them (`Rice::wide`) has no room for.
use std::io::{self, Seek, SeekFrom, Write};
use std::thread::{Builder, available_parallelism, scope};

/// The highest sample rate that all players take.
const HIGHEST: u32 = 655_350;
/// Frames in every block but the last.
const BLOCK: usize = 4096;
/// Blocks that a thread takes at a time.
const SHARE: usize = 32;
/// Bits for each number of a prediction, the most there is room for.
const PRECISION: u32 = 15;
/// An error is written in up to `1 << PARTS` parts, each with a size of its own.
const PARTS: u32 = 8;

/// Whether there is room for that sample rate.
pub fn takes(rate: u32) -> io::Result<()> {
    if (1..=HIGHEST).contains(&rate) { Ok(()) } else { Err(io::Error::other("FLAC has no room for that sample rate; choose WAV")) }
}

/// `sample` gives the whole numbers, left and right, of `bits` bits each, which are 16 or 24. `words` are what the file tells of itself, as
/// Vorbis writes comments, or nothing.
pub fn write<T: Sync>(out: &mut (impl Write + Seek), rate: u32, bits: u32, words: &[u8], sound: &[T], sample: impl Fn(&T) -> [i32; 2] + Sync) -> io::Result<()> {
    takes(rate)?;
    let start = out.stream_position()?;
    let mut about = About { rate, bits, frames: sound.len() as u64, shortest: 0, longest: 0, md5: [0; 16], alone: words.is_empty() };
    out.write_all(&about.bytes())?;
    if !words.is_empty() {
        // The last part, of the fourth kind.
        let long = u32::try_from(words.len()).ok().filter(|n| *n < 1 << 24).ok_or_else(|| io::Error::other("FLAC has no room for so many words"))?;
        out.write_all(&(0x8400_0000 | long).to_be_bytes())?;
        out.write_all(words)?;
    }
    let mut md5 = Md5::new();
    let threads = available_parallelism().map_or(1, |n| n.get());
    let sample = &sample;
    for (turn, part) in sound.chunks(BLOCK * SHARE * threads).enumerate() {
        let made: Vec<Vec<Vec<u8>>> = scope(|s| {
            let jobs: Vec<_> = part.chunks(BLOCK * SHARE).enumerate().map(|(i, x)| {
                let job = move || share(x, sample, (turn * threads + i) * SHARE, rate, bits);
                // Without a thread to spare we do it ourselves.
                Builder::new().spawn_scoped(s, job).map_err(|_| job())
            }).collect();
            part.iter().flat_map(sample).for_each(|v| md5.add(&v.to_le_bytes()[..bits as usize / 8]));
            jobs.into_iter().map(|j| j.map_or_else(|done| done, |j| j.join().expect("a block of FLAC failed"))).collect()
        });
        for block in made.iter().flatten() {
            out.write_all(block)?;
            let size = block.len() as u32;
            about.shortest = if about.shortest == 0 { size } else { about.shortest.min(size) };
            about.longest = about.longest.max(size);
        }
    }
    about.md5 = md5.end();
    let end = out.stream_position()?;
    out.seek(SeekFrom::Start(start))?;
    out.write_all(&about.bytes())?;
    out.seek(SeekFrom::Start(end))?;
    out.flush()
}

/// What stands at the front of the file.
struct About {
    rate: u32,
    bits: u32,
    frames: u64,
    shortest: u32,
    longest: u32,
    md5: [u8; 16],
    /// Whether the sound comes right after it.
    alone: bool,
}

impl About {
    fn bytes(&self) -> Vec<u8> {
        let mut b = Bits::default();
        b.out.extend(b"fLaC");
        // The highest bit says that it is the last of its kind. It is 34 bytes long.
        b.put(if self.alone { 0x8000_0022 } else { 0x22 }, 32);
        // The shortest block does not count the last one, which is as short as it has to be. Told otherwise, some
        // players look for blocks of changing length and find none.
        b.put(BLOCK as u32, 16);
        b.put(BLOCK as u32, 16);
        b.put(self.shortest, 24);
        b.put(self.longest, 24);
        b.put(self.rate, 20);
        b.put(1, 3);
        b.put(self.bits - 1, 5);
        // Nought stands for a length that is not known.
        let frames = if self.frames < 1 << 36 { self.frames } else { 0 };
        b.put((frames >> 32) as u32, 4);
        b.put(frames as u32, 32);
        let mut out = b.end();
        out.extend(self.md5);
        out
    }
}

/// The blocks of a stretch of sound. `first` is the number of the first of them.
fn share<T>(sound: &[T], sample: impl Fn(&T) -> [i32; 2], first: usize, rate: u32, bits: u32) -> Vec<Vec<u8>> {
    let mut windows = Windows::default();
    sound.chunks(BLOCK).enumerate().map(|(i, x)| {
        let [left, right]: [Vec<i32>; 2] = [0, 1].map(|side| x.iter().map(|f| sample(f)[side]).collect());
        block(left, right, (first + i) as u32, rate, bits, &mut windows)
    }).collect()
}

fn block(left: Vec<i32>, right: Vec<i32>, number: u32, rate: u32, bits: u32, windows: &mut Windows) -> Vec<u8> {
    let n = left.len();
    let mid = left.iter().zip(&right).map(|(l, r)| (l + r) >> 1).collect();
    let side = left.iter().zip(&right).map(|(l, r)| l - r).collect();
    let mut made = [(left, bits), (right, bits), (mid, bits), (side, bits + 1)].map(|(x, width)| Some(Channel::new(x, width, rate, windows)));
    // Two of the four are enough to know both sides.
    let pairs = [(1, 0, 1), (8, 0, 3), (9, 3, 1), (10, 2, 3)];
    let size = |i: usize| made[i].as_ref().map_or(0, |c: &Channel| c.bits);
    let (code, a, b) = pairs.into_iter().min_by_key(|(_, a, b)| size(*a) + size(*b)).unwrap_or(pairs[0]);

    let mut out = Bits::default();
    out.out.reserve((size(a) + size(b)) as usize / 8 + 32);
    out.put(0xfff8, 16);
    let long = match n {
        BLOCK => 12,
        ..=256 => 6,
        _ => 7,
    };
    out.put(long, 4);
    let (fast, more, wide) = speed(rate);
    out.put(fast, 4);
    out.put(code, 4);
    out.put(if bits == 16 { 0b1000 } else { 0b1100 }, 4);
    counted(number, &mut out);
    match long {
        6 => out.put(n as u32 - 1, 8),
        7 => out.put(n as u32 - 1, 16),
        _ => {}
    }
    out.put(more, wide);
    out.even();
    let check = out.out.iter().fold(0, |c, b| CRC8[usize::from(c ^ b)]);
    out.put(check.into(), 8);
    for channel in [a, b].into_iter().filter_map(|i| made[i].take()) {
        channel.write(&mut out);
    }
    out.even();
    let check = out.out.iter().fold(0u16, |c, b| c << 8 ^ CRC16[usize::from((c >> 8) as u8 ^ b)]);
    out.put(check.into(), 16);
    out.end()
}

/// How a block tells its sample rate: a code, and for some a number after it of so many bits.
fn speed(rate: u32) -> (u32, u32, u32) {
    let known = [88_200, 176_400, 192_000, 8_000, 16_000, 22_050, 24_000, 32_000, 44_100, 48_000, 96_000];
    if let Some(i) = known.iter().position(|r| *r == rate) {
        return (i as u32 + 1, 0, 0);
    }
    match rate {
        ..=0xffff => (13, rate, 16),
        _ if rate % 10 == 0 => (14, rate / 10, 16),
        // It is told at the front of the file only.
        _ => (0, 0, 0),
    }
}

/// The number of a block, written as UTF-8 writes letters.
fn counted(number: u32, out: &mut Bits) {
    if number < 128 {
        return out.put(number, 8);
    }
    let more = (1..5).find(|m| number < 1 << (6 + 5 * m)).unwrap_or(5);
    out.put((0xff00 >> (more + 1) & 0xff) | number >> (6 * more), 8);
    (0..more).rev().for_each(|i| out.put(0x80 | (number >> (6 * i) & 0x3f), 8));
}

/// One channel of a block, and the shortest way that was found to write it.
struct Channel {
    x: Vec<i32>,
    /// Bits in each number, without the lowest few that are nought in all of them.
    width: u32,
    empty: u32,
    way: Way,
    /// All that it takes.
    bits: u64,
}

enum Way {
    /// The same number all the time.
    Still,
    Plain,
    /// Predicted as a straight line or a simple curve would go on.
    Curve(Rest),
    /// Predicted by numbers made for it.
    Made(Vec<i32>, u32, Rest),
}

impl Channel {
    fn new(mut x: Vec<i32>, width: u32, rate: u32, windows: &mut Windows) -> Self {
        if x.iter().all(|v| *v == x[0]) {
            return Self { x, width, empty: 0, way: Way::Still, bits: u64::from(8 + width) };
        }
        // Sound that came from 16 bits has eight empty ones.
        let empty = x.iter().fold(0, |a, v| a | v).trailing_zeros();
        x.iter_mut().for_each(|v| *v >>= empty);
        let width = width - empty;
        let mut best = (u64::from(width) * x.len() as u64, Way::Plain);
        if let Some(rest) = curve(&x) {
            let bits = rest.order as u64 * u64::from(width) + rest.rice.bits;
            if bits < best.0 {
                best = (bits, Way::Curve(rest));
            }
        }
        for (q, shift) in predictions(&x, width, rate, windows) {
            let Some(rest) = predict(&x, &q, shift) else { continue };
            let bits = 9 + rest.order as u64 * u64::from(width + PRECISION) + rest.rice.bits;
            if bits < best.0 {
                best = (bits, Way::Made(q, shift, rest));
            }
        }
        Self { x, width, empty, way: best.1, bits: 8 + u64::from(empty) + best.0 }
    }

    fn write(&self, out: &mut Bits) {
        let (kind, first) = match &self.way {
            Way::Still => (0, 1),
            Way::Plain => (1, self.x.len()),
            Way::Curve(r) => (8 | r.order as u32, r.order),
            Way::Made(_, _, r) => (31 + r.order as u32, r.order),
        };
        out.put(kind << 1 | u32::from(self.empty > 0), 8);
        if self.empty > 0 {
            out.put(1, self.empty);
        }
        for v in &self.x[..first] {
            out.signed(*v, self.width);
        }
        if let Way::Made(q, shift, _) = &self.way {
            out.put(PRECISION - 1, 4);
            out.put(*shift, 5);
            // The nearest first.
            q.iter().rev().for_each(|q| out.signed(*q, PRECISION));
        }
        if let Way::Curve(r) | Way::Made(_, _, r) = &self.way {
            r.write(out);
        }
    }
}

/// The errors of a prediction that looks `order` numbers back. The signs are folded in: 0, −1, 1, −2 are 0, 1, 2, 3.
struct Rest {
    order: usize,
    folded: Vec<u32>,
    rice: Rice,
}

fn fold(v: i32) -> u32 {
    (v << 1 ^ v >> 31) as u32
}

impl Rest {
    fn new(order: usize, folded: Vec<u32>) -> Self {
        Self { order, rice: Rice::new(&folded, order), folded }
    }

    fn write(&self, out: &mut Bits) {
        let Rice { parts, wide, sizes, .. } = &self.rice;
        out.put(u32::from(*wide), 2);
        out.put(*parts, 4);
        let each = (self.folded.len() + self.order) >> parts;
        let mut from = 0;
        for (i, k) in sizes.iter().enumerate() {
            out.put(*k, if *wide { 5 } else { 4 });
            let until = (i + 1) * each - self.order;
            self.folded[from..until].iter().for_each(|v| out.rice(*v, *k));
            from = until;
        }
    }
}

/// How to write errors: each part has a size, and what an error has above so many bits is counted out in noughts.
struct Rice {
    /// All that it takes.
    bits: u64,
    /// There are `1 << parts` of them.
    parts: u32,
    /// Sizes above 14 need the newer way to write them.
    wide: bool,
    sizes: Vec<u32>,
}

impl Rice {
    fn new(folded: &[u32], order: usize) -> Self {
        let n = folded.len() + order;
        let finest = (0..=PARTS).rev().find(|p| n % (1 << p) == 0 && n >> p > order).unwrap_or(0);
        let each = n >> finest;
        let cut = |i: usize| &folded[(i * each).saturating_sub(order)..(i + 1) * each - order];
        // Sizes near the average are the only ones worth a try.
        let (mut low, mut high) = (30, 0);
        for i in 0..1 << finest {
            let x = cut(i);
            let about = (x.iter().map(|v| u64::from(*v)).sum::<u64>() / x.len() as u64).checked_ilog2().unwrap_or(0);
            low = low.min(about.saturating_sub(2));
            high = high.max((about + 1).min(30));
        }
        let kinds = (high - low + 1) as usize;
        // What is counted out in each part with each size.
        let mut counted: Vec<u64> = (0..1 << finest).flat_map(|i| (low..=high).map(move |k| cut(i).iter().map(|v| u64::from(v >> k)).sum())).collect();
        let mut best = Self { bits: u64::MAX, parts: 0, wide: false, sizes: Vec::new() };
        for parts in (0..=finest).rev() {
            for (wide, most) in [(false, 14), (true, 30)] {
                if low > most || (wide && high <= 14) {
                    continue;
                }
                let mut bits = 6;
                let sizes = counted.chunks(kinds).enumerate().map(|(i, c)| {
                    let long = (n >> parts) - if i == 0 { order } else { 0 };
                    let (b, k) = (low..=high.min(most)).zip(c).map(|(k, c)| (c + long as u64 * u64::from(k + 1), k)).min().unwrap_or((0, low));
                    bits += b + if wide { 5 } else { 4 };
                    k
                }).collect();
                if bits < best.bits {
                    best = Self { bits, parts, wide, sizes };
                }
            }
            // Two and two together.
            counted = counted.chunks_exact(2 * kinds).flat_map(|c| (0..kinds).map(|k| c[k] + c[k + kinds])).collect();
        }
        best
    }
}

/// The best of the predictions that need no numbers: the last one again, a straight line, and so on.
fn curve(x: &[i32]) -> Option<Rest> {
    let mut d = x.to_vec();
    let mut best: Option<(u64, usize, Vec<i32>)> = None;
    for order in 0..=4.min(x.len() - 1) {
        // The first few are not compared, for not all have them.
        let sum = d.iter().skip(4 - order).map(|v| u64::from(v.unsigned_abs())).sum();
        if best.as_ref().is_none_or(|b| sum < b.0) {
            best = Some((sum, order, d.clone()));
        }
        d = d.windows(2).map(|w| w[1] - w[0]).collect();
    }
    best.map(|(_, order, d)| Rest::new(order, d.into_iter().map(fold).collect()))
}

/// The errors with these numbers, the nearest last. `None` when one is too large for players to add.
fn predict(x: &[i32], q: &[i32], shift: u32) -> Option<Rest> {
    let order = q.len();
    let mut folded = Vec::with_capacity(x.len() - order);
    for w in x.windows(order + 1) {
        let sum: i64 = w.iter().zip(q).map(|(x, q)| i64::from(*x) * i64::from(*q)).sum();
        let r = i64::from(w[order]) - (sum >> shift);
        if r.unsigned_abs() >= 1 << 30 {
            return None;
        }
        folded.push(fold(r as i32));
    }
    Some(Rest::new(order, folded))
}

/// Shapes that fade a block in and out, for the length it has: the whole of it, and each half, for a note may begin in
/// the middle.
#[derive(Default)]
struct Windows {
    len: usize,
    all: Vec<Vec<f64>>,
}

impl Windows {
    fn of(&mut self, n: usize) -> &[Vec<f64>] {
        if self.len != n {
            self.len = n;
            self.all = [(0.0, 1.0, 0.5), (0.0, 0.5, 0.3), (0.5, 1.0, 0.3)].map(|(from, until, fade)| {
                (0..n).map(|i| {
                    let at = (i as f64 + 0.5) / n as f64;
                    let near = (at - from).min(until - at).max(0.0);
                    0.5 - 0.5 * (std::f64::consts::PI * (near / (fade * (until - from))).min(1.0)).cos()
                }).collect()
            }).into();
        }
        &self.all
    }
}

/// A prediction for each window that may suit this block, the nearest number last, and how far down its sum is moved.
fn predictions(x: &[i32], width: u32, rate: u32, windows: &mut Windows) -> Vec<(Vec<i32>, u32)> {
    let n = x.len();
    windows.of(n).iter().filter_map(|window| {
        let mut faded: Vec<f64> = x.iter().zip(window).map(|(x, w)| f64::from(*x) * w).collect();
        faded.resize(n + 32, 0.0);
        // Simple players are only asked for 12 up to 48 kHz. Above that, more of them save much.
        let like = if rate > 48_000 { alike::<33>(&faded).to_vec() } else { alike::<13>(&faded).to_vec() };
        // What each length would take, by its error and by what it costs itself.
        let cost = |order: usize, error: f64| 0.5 * (error * 0.5 / n as f64).log2().max(0.0) * (n - order) as f64 + (order as u32 * (width + PRECISION)) as f64;
        let all = solve(&like[..n.min(like.len())]);
        all.iter().filter_map(|c| rounded(c)).map(|(q, shift)| (cost(q.len(), left(&like, &q, shift)), q, shift)).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, q, shift)| (q, shift))
    }).collect()
}

/// How alike the sound is to itself, 0 to N − 1 numbers later. It has that many noughts after it.
fn alike<const N: usize>(x: &[f64]) -> [f64; N] {
    let mut out = [0.0; N];
    for w in x.windows(N) {
        for i in 0..N {
            out[i] += w[0] * w[i];
        }
    }
    out
}

/// The energy that a prediction leaves, the nearest number last. Longer ones are better, but lose more when they are
/// rounded, and at 96 kHz that may be most of what is left.
fn left(like: &[f64], q: &[i32], shift: u32) -> f64 {
    let part = f64::from(1 << shift).recip();
    // As if the number itself belonged to it.
    let all: Vec<f64> = q.iter().map(|q| -f64::from(*q) * part).chain([1.0]).collect();
    (0..all.len()).map(|later| all.iter().zip(&all[later..]).map(|(a, b)| a * b).sum::<f64>() * like[later] * if later > 0 { 2.0 } else { 1.0 }).sum()
}

/// The best predictions of every length (Levinson and Durbin), the nearest number first.
fn solve(like: &[f64]) -> Vec<Vec<f64>> {
    let mut error = like[0];
    let mut now: Vec<f64> = Vec::new();
    let mut out = Vec::new();
    for next in &like[1..] {
        let missing = next - now.iter().zip(like[1..=now.len()].iter().rev()).map(|(c, l)| c * l).sum::<f64>();
        let k = missing / error;
        let turned: Vec<f64> = now.iter().rev().copied().collect();
        now.iter_mut().zip(turned).for_each(|(c, t)| *c -= k * t);
        now.push(k);
        error *= 1.0 - k * k;
        // Nothing is left, or the numbers are too small to go on with.
        if !(error > 0.0) {
            break;
        }
        out.push(now.clone());
    }
    out
}

/// Whole numbers for a prediction, the nearest last. What one loses by it the next one makes up for.
fn rounded(c: &[f64]) -> Option<(Vec<i32>, u32)> {
    let most = f64::from((1 << (PRECISION - 1)) - 1);
    let highest = c.iter().fold(0.0, |m: f64, v| m.max(v.abs()));
    // Players do not take a shift the other way.
    let shift = (0..16).rev().find(|s| highest * f64::from(1 << s) <= most)?;
    let mut lost = 0.0;
    let mut q: Vec<i32> = c.iter().map(|v| {
        lost += v * f64::from(1 << shift);
        let whole = lost.round().clamp(-most - 1.0, most);
        lost -= whole;
        whole as i32
    }).collect();
    q.reverse();
    Some((q, shift))
}

/// Takes numbers of any length in bits, the highest bit first.
#[derive(Default)]
struct Bits {
    out: Vec<u8>,
    hold: u64,
    held: u32,
}

impl Bits {
    /// `v` has no bits above the lowest `n`, which are 32 at most.
    fn put(&mut self, v: u32, n: u32) {
        self.hold = self.hold << n | u64::from(v);
        self.held += n;
        if self.held >= 32 {
            self.held -= 32;
            self.out.extend(((self.hold >> self.held) as u32).to_be_bytes());
        }
    }

    fn signed(&mut self, v: i32, n: u32) {
        self.put(v as u32 & (u32::MAX >> (32 - n)), n);
    }

    fn rice(&mut self, v: u32, k: u32) {
        let mut high = v >> k;
        let low = v & ((1 << k) - 1) | 1 << k;
        while high + k + 1 > 32 {
            let some = high.min(32);
            self.put(0, some);
            high -= some;
        }
        self.put(low, high + k + 1);
    }

    /// Fills the last byte, and gives all that is held away.
    fn even(&mut self) {
        self.put(0, self.held.wrapping_neg() % 8);
        while self.held > 0 {
            self.held -= 8;
            self.out.push((self.hold >> self.held) as u8);
        }
    }

    fn end(mut self) -> Vec<u8> {
        self.even();
        self.out
    }
}

const CRC8: [u8; 256] = {
    let mut t = [0; 256];
    let mut i = 0;
    while i < 2048 {
        let c: u8 = if i % 8 == 0 { (i / 8) as u8 } else { t[i / 8] };
        t[i / 8] = c << 1 ^ if c & 0x80 != 0 { 0x07 } else { 0 };
        i += 1;
    }
    t
};

const CRC16: [u16; 256] = {
    let mut t = [0; 256];
    let mut i = 0;
    while i < 2048 {
        let c: u16 = if i % 8 == 0 { (i as u16 / 8) << 8 } else { t[i / 8] };
        t[i / 8] = c << 1 ^ if c & 0x8000 != 0 { 0x8005 } else { 0 };
        i += 1;
    }
    t
};

/// The sum by which a player can tell that it got everything right (RFC 1321).
struct Md5 {
    state: [u32; 4],
    waiting: [u8; 64],
    count: u64,
}

const MD5_ADDED: [u32; 64] = [
    0xd76a_a478, 0xe8c7_b756, 0x2420_70db, 0xc1bd_ceee, 0xf57c_0faf, 0x4787_c62a, 0xa830_4613, 0xfd46_9501,
    0x6980_98d8, 0x8b44_f7af, 0xffff_5bb1, 0x895c_d7be, 0x6b90_1122, 0xfd98_7193, 0xa679_438e, 0x49b4_0821,
    0xf61e_2562, 0xc040_b340, 0x265e_5a51, 0xe9b6_c7aa, 0xd62f_105d, 0x0244_1453, 0xd8a1_e681, 0xe7d3_fbc8,
    0x21e1_cde6, 0xc337_07d6, 0xf4d5_0d87, 0x455a_14ed, 0xa9e3_e905, 0xfcef_a3f8, 0x676f_02d9, 0x8d2a_4c8a,
    0xfffa_3942, 0x8771_f681, 0x6d9d_6122, 0xfde5_380c, 0xa4be_ea44, 0x4bde_cfa9, 0xf6bb_4b60, 0xbebf_bc70,
    0x289b_7ec6, 0xeaa1_27fa, 0xd4ef_3085, 0x0488_1d05, 0xd9d4_d039, 0xe6db_99e5, 0x1fa2_7cf8, 0xc4ac_5665,
    0xf429_2244, 0x432a_ff97, 0xab94_23a7, 0xfc93_a039, 0x655b_59c3, 0x8f0c_cc92, 0xffef_f47d, 0x8584_5dd1,
    0x6fa8_7e4f, 0xfe2c_e6e0, 0xa301_4314, 0x4e08_11a1, 0xf753_7e82, 0xbd3a_f235, 0x2ad7_d2bb, 0xeb86_d391,
];

/// The MD5 of a whole file, piece by piece, for a recording may be large.
pub fn md5_of(path: &std::path::Path) -> io::Result<[u8; 16]> {
    let (mut file, mut md5, mut piece) = (std::fs::File::open(path)?, Md5::new(), vec![0; 1 << 16]);
    loop {
        match io::Read::read(&mut file, &mut piece)? {
            0 => return Ok(md5.end()),
            n => md5.add(&piece[..n]),
        }
    }
}

impl Md5 {
    fn new() -> Self {
        Self { state: [0x6745_2301, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476], waiting: [0; 64], count: 0 }
    }

    fn add(&mut self, bytes: &[u8]) {
        for b in bytes {
            let at = (self.count % 64) as usize;
            self.waiting[at] = *b;
            self.count += 1;
            if at == 63 {
                self.stir();
            }
        }
    }

    fn stir(&mut self) {
        let mut m = [0; 16];
        for (m, b) in m.iter_mut().zip(self.waiting.chunks_exact(4)) {
            *m = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        }
        let [mut a, mut b, mut c, mut d] = self.state;
        for i in 0..64 {
            let (f, g, turns) = match i / 16 {
                0 => (b & c | !b & d, i, [7, 12, 17, 22]),
                1 => (d & b | !d & c, 5 * i + 1, [5, 9, 14, 20]),
                2 => (b ^ c ^ d, 3 * i + 5, [4, 11, 16, 23]),
                _ => (c ^ (b | !d), 7 * i, [6, 10, 15, 21]),
            };
            let sum = a.wrapping_add(f).wrapping_add(MD5_ADDED[i]).wrapping_add(m[g % 16]);
            (a, d, c, b) = (d, c, b, b.wrapping_add(sum.rotate_left(turns[i % 4])));
        }
        for (s, v) in self.state.iter_mut().zip([a, b, c, d]) {
            *s = s.wrapping_add(v);
        }
    }

    fn end(mut self) -> [u8; 16] {
        let long = self.count * 8;
        self.add(&[0x80]);
        while self.count % 64 != 56 {
            self.add(&[0]);
        }
        self.add(&long.to_le_bytes());
        let mut out = [0; 16];
        out.chunks_exact_mut(4).zip(self.state).for_each(|(o, s)| o.copy_from_slice(&s.to_le_bytes()));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use symphonia::core::codecs::CodecParameters;
    use symphonia::core::codecs::audio::AudioDecoderOptions;
    use symphonia::core::formats::{TrackType, probe::Hint};
    use symphonia::core::io::MediaSourceStream;

    type Sound = Vec<[i32; 2]>;

    fn made(rate: u32, bits: u32, x: &Sound) -> Vec<u8> {
        let mut out = Cursor::new(Vec::new());
        write(&mut out, rate, bits, &[], x, |f| *f).unwrap();
        out.into_inner()
    }

    /// What Symphonia reads, which also compares the MD5 and the sums of every block.
    fn read(file: &[u8]) -> (u32, u32, Sound) {
        let stream = MediaSourceStream::new(Box::new(Cursor::new(file.to_vec())), Default::default());
        let mut format = symphonia::default::get_probe().probe(&Hint::new(), stream, Default::default(), Default::default()).unwrap();
        let track = format.default_track(TrackType::Audio).unwrap().clone();
        let Some(CodecParameters::Audio(codec)) = &track.codec_params else { panic!() };
        let mut decoder = symphonia::default::get_codecs().make_audio_decoder(codec, &AudioDecoderOptions::default().verify(true)).unwrap();
        let (mut all, mut some) = (Vec::new(), Vec::<i32>::new());
        while let Some(p) = format.next_packet().unwrap() {
            decoder.decode(&p).unwrap().copy_to_vec_interleaved(&mut some);
            all.extend_from_slice(&some);
        }
        assert_eq!(decoder.finalize().verify_ok, Some(true));
        let bits = codec.bits_per_sample.unwrap();
        assert_eq!(track.num_frames, Some(all.len() as u64 / 2));
        // It gives all numbers 32 bits.
        (codec.sample_rate.unwrap(), bits, all.chunks_exact(2).map(|f| [f[0] >> (32 - bits), f[1] >> (32 - bits)]).collect())
    }

    /// Writes it, reads it in two ways, and gives its part of what a WAV takes.
    fn there_and_back(name: &str, rate: u32, bits: u32, x: &Sound) -> f64 {
        let file = made(rate, bits, x);
        let blocks = x.len().div_ceil(BLOCK);
        let wav = x.len() * bits as usize / 4;
        assert!(file.len() <= 42 + 18 * blocks + wav, "{name}: {} bytes, and {wav} as a WAV", file.len());
        assert_eq!(file[8..12], [16, 0, 16, 0], "{name}");
        if !x.is_empty() {
            assert!(read(&file) == (rate, bits, x.clone()), "{name}, {rate} Hz, {bits} bits, {} frames", x.len());
            let mut other = claxon::FlacReader::new(&file[..]).unwrap();
            let back: Vec<i32> = other.samples().map(Result::unwrap).collect();
            assert!(back == x.concat(), "{name}, {rate} Hz, {bits} bits, {} frames", x.len());
        }
        file.len() as f64 / (44 + wav) as f64
    }

    /// The same numbers every time, all over the 32 bits.
    fn noise(i: usize) -> i32 {
        let x = (i as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        ((x ^ x >> 29).wrapping_mul(0xbf58_476d_1ce4_e5b9) >> 32) as i32
    }

    /// Every kind of sound that could be a trouble, in so many bits.
    fn kinds(n: usize, bits: u32) -> Vec<(&'static str, Sound)> {
        let top = (1i32 << (bits - 1)) - 1;
        let tone = |i: usize, step: f64| ((i as f64 * step).sin() * f64::from(top)).round() as i32;
        let any = |i: usize| noise(i) >> (32 - bits);
        let all = |f: &dyn Fn(usize) -> [i32; 2]| (0..n).map(f).collect();
        vec![
            ("silence", all(&|_| [0; 2])),
            ("a still number", all(&|_| [-top - 1, top])),
            ("noise", all(&|i| [any(2 * i), any(2 * i + 1)])),
            ("noise in the middle", all(&|i| [any(i); 2])),
            ("noise against itself", all(&|i| [any(i).max(-top), -any(i).max(-top)])),
            ("a tone", all(&|i| [tone(i, 0.057), tone(i, 0.031)])),
            ("nearly one side", all(&|i| [tone(i, 0.057), tone(i, 0.057) / 2 + (noise(i) >> 29)])),
            ("one side only", all(&|i| [tone(i, 0.2), 0])),
            ("from end to end", all(&|i| if i % 2 == 0 { [top, -top - 1] } else { [-top - 1, top] })),
            ("slowly from end to end", all(&|i| if i / 50 % 2 == 0 { [top, -top - 1] } else { [-top - 1, top] })),
            ("one click", all(&|i| if i == n / 2 { [top, -top - 1] } else { [0; 2] })),
            ("a click in noise", all(&|i| if i == n / 3 { [-top - 1; 2] } else { [noise(i) >> 30, noise(i + n) >> 28] })),
            ("loud after quiet", all(&|i| if i > n / 2 { [any(i), any(i + n)] } else { [noise(i) >> 31, 0] })),
            ("fewer bits", all(&|i| [any(i) >> 5 << 5, tone(i, 0.01) >> 3 << 3])),
            ("the lowest bit", all(&|i| [noise(i) & 1, -(noise(i) >> 3 & 1)])),
        ]
    }

    #[test]
    fn every_number_comes_back() {
        for (rate, bits) in [(44_100, 24), (48_000, 24), (96_000, 24), (44_100, 16), (48_000, 16), (96_000, 16)] {
            for (name, x) in kinds(3 * BLOCK + 777, bits) {
                there_and_back(name, rate, bits, &x);
            }
        }
    }

    #[test]
    fn however_short_it_is() {
        for n in (0..70).chain([255, 256, 257, 4095, 4096, 4097, 4096 + 5, 8192]) {
            for (rate, bits) in [(48_000, 24), (96_000, 16)] {
                for (name, x) in kinds(n, bits) {
                    there_and_back(name, rate, bits, &x);
                }
            }
        }
    }

    /// Long enough for every thread to have work more than once, and for the number of a block to need three bytes.
    #[test]
    fn the_parts_come_in_order() {
        let n = BLOCK * 2100 + 3;
        let x: Sound = (0..n).map(|i| [(i as i32).wrapping_mul(77) >> 12, noise(i) >> 27]).collect();
        there_and_back("long", 48_000, 24, &x);
    }

    #[test]
    fn any_rate_that_there_is_room_for() {
        let x: Sound = (0..5000).map(|i| [noise(i) >> 20, i as i32]).collect();
        for rate in [1, 8_000, 11_025, 12_345, 22_050, 65_535, 65_536, 88_200, 176_400, 192_000, 352_800, 384_000, 384_001, HIGHEST] {
            there_and_back("rates", rate, 24, &x);
        }
        for rate in [0, HIGHEST + 1, 1_536_000] {
            assert!(write(&mut Cursor::new(Vec::new()), rate, 24, &[], &x, |f| *f).is_err());
        }
    }

    #[test]
    fn it_saves_what_it_should() {
        let n = 48_000;
        let part = |f: &dyn Fn(usize) -> [f64; 2], bits: u32| {
            let x: Sound = (0..n).map(|i| f(i).map(|v| (v * f64::from((1i32 << (bits - 1)) - 1)).round() as i32)).collect();
            there_and_back("size", 48_000, bits, &x)
        };
        let still = part(&|_| [0.0; 2], 24);
        assert!(still < 0.001, "silence {still}");
        // Loud, with hiss 60 dB below: some 14 bits of the 24 are needed, and mostly once for both sides.
        let hiss = |i: usize| f64::from(noise(i)) / 2f64.powi(31) * 0.001;
        let tones = |i: usize| (i as f64 * 0.05).sin() * 0.6 + (i as f64 * 0.013).sin() * 0.3;
        let two = part(&|i| [tones(i) + hiss(i), tones(i) + hiss(i + n)], 24);
        assert!((0.55..0.64).contains(&two), "two sides {two}");
        let one = part(&|i| [tones(i) + hiss(i); 2], 24);
        assert!(one < 0.52 * two, "both sides the same {one}, else {two}");
        // Sound of 16 bits in a file of 24 takes hardly more room than in one of 16: one bit in the middle at most.
        let x: Sound = (0..n).map(|i| [tones(i) + hiss(i), tones(i) - hiss(i)].map(|v| (v * 32_767.0).round() as i32)).collect();
        let more = x.iter().map(|f| f.map(|v| v << 8)).collect();
        let sizes = [made(48_000, 16, &x).len(), made(48_000, 24, &more).len()];
        assert!(sizes[1] * 100 < sizes[0] * 104, "{sizes:?}");
    }

    #[test]
    fn the_sums_are_right() {
        let md5 = |x: &str| {
            let mut m = Md5::new();
            m.add(x.as_bytes());
            m.end().map(|b| format!("{b:02x}")).concat()
        };
        // From RFC 1321.
        assert_eq!(md5(""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(md5("message digest"), "f96b697d7cb7938d525a2f31aaf161d0");
        assert_eq!(md5(&"1234567890".repeat(8)), "57edf4a22be3c955ac49da2e2107b67a");
        // As the catalogue of such sums has them.
        assert_eq!(b"123456789".iter().fold(0, |c, b| CRC8[usize::from(c ^ b)]), 0xf4);
        assert_eq!(b"123456789".iter().fold(0u16, |c, b| c << 8 ^ CRC16[usize::from((c >> 8) as u8 ^ b)]), 0xfee8);
    }

    #[test]
    fn the_size_of_a_block_is_known_before_it_is_written() {
        for (name, x) in kinds(BLOCK, 24).into_iter().chain(kinds(1000, 24)).chain(kinds(7, 24)) {
            for side in 0..2 {
                let channel = Channel::new(x.iter().map(|f| f[side]).collect(), 24, 48_000, &mut Windows::default());
                let mut out = Bits::default();
                channel.write(&mut out);
                assert_eq!(out.out.len() as u64 * 8 + u64::from(out.held), channel.bits, "{name}");
            }
        }
    }
}
