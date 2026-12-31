//! Plays through the sound card while it computes, and tells what is being heard.
use crate::{Audible, Song};
use crate::engine::{Block, Mode, Options, Place, Player, Quality, master::Limiter};
use crate::urgent::Urgency;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

#[derive(Clone)]
pub struct Order {
    pub song: Arc<Song>,
    pub mode: Mode,
    pub options: Options,
    /// From `engine::level`; the limiter takes what is still too much.
    pub gain: f32,
}

enum What {
    Play(f64),
    /// Another song from its beginning, over the end of the one that is heard.
    Follow,
    /// Same song from where it is, in another sound.
    Change,
    /// The same as it was, but in the quality that this computer has time for.
    Ease,
}

struct Command {
    what: What,
    order: Order,
    /// Which order to play it belongs to, as `Queue::run` counts them.
    run: u64,
    /// As `Queue::asked` counts them.
    number: u64,
}

/// Sound ready to be heard, with what the display needs.
struct Ready {
    block: Block,
    /// Its first frame, counted from the start of the song.
    start: usize,
    /// From `Song::faster`. Time is that of `Original` for all of them.
    faster: f64,
    /// With this one another song begins, without anybody having asked for it now.
    follows: bool,
}

/// Whether a second sound is made beside the one that is heard, to go to it at once.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Beside {
    #[default]
    Off,
    /// It is on its way.
    Coming,
    Ready,
    /// The computer has no time for both.
    TooMuch,
}

/// The sound that is not heard. It has its own worker, and is kept as far ahead as the other.
#[derive(Default)]
struct Other {
    ready: VecDeque<Ready>,
    frames: usize,
    ended: bool,
    /// If it is to take the place of the one that is heard, and what was asked for was too much.
    eased: Option<Eased>,
    /// Before this frame it does not sound as it should yet.
    begins: usize,
}

/// A song that is to come in over the end of the one that is heard.
struct Follow {
    which: Which,
    /// Where the one that is heard ends, and for how long the two are to sound together before that, in seconds.
    end: f64,
    seconds: f64,
    /// Its beginning has been made.
    ready: bool,
}

/// The end of a song that another one has come in over. It is made by the worker that made the rest of it, and mixed in by whoever
/// makes the new one.
#[derive(Default)]
struct Tail {
    /// Its first frame sounds together with the first one of the new song.
    frames: Vec<[f32; 2]>,
    /// Frames in which the one turns into the other.
    long: usize,
    /// Nothing more comes.
    whole: bool,
    /// The song that ends here, for as long as somebody may want it back.
    order: Option<Order>,
    /// The new song, and whether it is heard by now.
    which: Which,
    heard: bool,
}

impl Tail {
    /// Ends here, without a click. Whoever mixes it in leaves enough frames for that.
    fn close(&mut self) {
        if !std::mem::replace(&mut self.whole, true) {
            let n = TURN.min(self.frames.len());
            let from = self.frames.len() - n;
            for (i, f) in self.frames[from..].iter_mut().enumerate() {
                *f = f.map(|s| s * (1.0 - (i as f32 + 0.5) / n as f32));
            }
        }
    }
}

/// Tells songs apart, without keeping them.
type Which = (usize, usize);

fn which(o: &Order) -> Which {
    (Arc::as_ptr(&o.song) as usize, o.options.subsong)
}

/// Seconds after which a song is on its way, though there was never all of what it wants to have ready.
const SETTLES: f64 = 3.0;

#[derive(Default)]
struct Queue {
    /// Which of the two workers makes what is heard. The other one makes `other`, or nothing.
    main: usize,
    other: Other,
    /// The other sound is to take the place of this one as soon as enough of it is ready.
    over: Option<Order>,
    /// What is heard, and what comes after it.
    which: Which,
    follow: Option<Follow>,
    tail: Tail,
    /// How many commands each worker has been sent.
    asked: [u64; 2],
    ready: VecDeque<Ready>,
    frames: usize,
    /// How far into the first of `ready` we are.
    at: usize,
    paused: bool,
    /// The song has been computed to its end.
    ended: bool,
    /// Counts orders to play, to tell old sound from new.
    run: u64,
    volume: f32,
    volume_now: f32,
    /// Whether bass is to go down less than the rest.
    fuller: bool,
    bass: Bass,
    started: bool,
    /// The sound ran out, and waits until so many frames are ready again.
    short: Option<f64>,
    /// What was heard last, which fades when the sound runs out, and how far it is back.
    last: [f32; 2],
    back: f32,
    heard: State,
    /// Frame of the song being heard, and how fast that goes.
    frame: usize,
    faster: f64,
    shown: VecDeque<Shown>,
    /// The sound card is gone, and this output with it.
    lost: bool,
    /// The system now sends its sound somewhere else, as when a headset has been connected.
    moved: bool,
    /// Errors since it last asked for sound.
    troubles: u32,
    /// We are closing it.
    leaving: bool,
    /// Seconds computed ahead, if that has to be more than usual.
    lead: f64,
    /// Seconds that are usually computed ahead of what is heard. A better quality has more, but only once it got there.
    usual: f64,
    /// Nothing simpler is to take the place of what is too much.
    firm: bool,
    /// It had all that it wanted since somebody last asked for something, or has gone on for a while. Before that, it only begins.
    settled: bool,
    /// It ran out while it only began, which happens where samples have to be made ready first, and has not had all it wanted since.
    forgiven: bool,
    /// Frames heard since then.
    since: usize,
    /// Seconds before trying what was too much again.
    patience: f64,
    /// How often the sound has been changed on the way.
    #[cfg(test)]
    spliced: usize,
    /// The worker has made enough for now.
    #[cfg(test)]
    resting: bool,
    /// The song that comes in waits for the end of the one before.
    #[cfg(test)]
    waits: bool,
}

/// What has just been heard, for the display.
pub struct Shown {
    pub frames: Vec<[f32; 2]>,
    pub voices: Vec<Vec<f32>>,
    /// See `Block`.
    pub synths: Audible,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct State {
    pub time: f64,
    pub place: Place,
    /// Whether the filter of the Amiga is on, see `Block`.
    pub filter: bool,
    pub finished: bool,
    /// It ended because of a mistake of ours.
    pub failed: bool,
    pub gaps: u32,
    /// It waits for more to be ready, and so much of that is, from 0 to 1. Every song does before it begins.
    pub waiting: Option<f32>,
    /// How many times it has had to wait on the way.
    pub stops: u32,
    /// How often the sound card ran out because we came too late with what we had.
    pub dry: u32,
    /// How often either of the two happened while the song was well on its way. After a jump, or a change of the sound, it has to
    /// begin anew, and one stop there is no sign of trouble.
    pub drops: u32,
    /// What was asked for takes longer than the song itself, so for now it is played in something simpler.
    pub eased: Option<Eased>,
    /// What comes now takes longer to calculate than to play.
    pub slow: bool,
    /// How much is ready of what is usually ready ahead: 1 is all of it, and there may be more. Nothing while the song begins, turns
    /// into another sound or ends, for then it is little for a moment, and no sign of trouble.
    pub supply: Option<f32>,
    pub beside: Beside,
    /// How far it is with the song that is to come in over the end of this one, see `Live::follow`. Off again once that is heard.
    pub next: Beside,
    /// How many songs have come in that way since `Live::play`. What else is told here belongs to the last of them.
    pub followed: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Eased {
    pub mode: Mode,
    pub asked: Quality,
    pub to: Quality,
}

/// What takes less time. The usual quality is as simple as it gets, except in `Enhanced`.
fn easier(mode: Mode, quality: Quality) -> Option<Quality> {
    match (mode, quality) {
        (_, Quality::Utmost | Quality::Best) => Some(Quality::Live),
        (Mode::Enhanced, Quality::Live) => Some(Quality::Light),
        _ => None,
    }
}

/// How many times longer it takes in `asked` than in `to`, at most.
fn harder(asked: Quality, to: Quality) -> f64 {
    match (asked, to) {
        (Quality::Live, Quality::Light) => 2.5,
        (_, Quality::Light) => 15.0,
        _ => 6.0,
    }
}

type Shared = Arc<(Mutex<Queue>, Condvar)>;

pub struct Live {
    pub rate: u32,
    /// Whether it comes out of headphones, if the system knows.
    pub worn: Option<bool>,
    commands: [Sender<Command>; 2],
    queue: Shared,
    /// Always there, until it is closed.
    stream: Option<cpal::Stream>,
}

impl Drop for Live {
    fn drop(&mut self) {
        lock(&self.queue).leaving = true;
        // The library panics when its sound thread has, and that is no reason for us to stop.
        let stream = std::panic::AssertUnwindSafe(self.stream.take());
        std::panic::catch_unwind(move || drop({ stream }.0)).ok();
    }
}

/// The lowest rate that holds everything the ear can hear.
pub const FULL_RATE: u32 = 44_100;
/// Seconds computed ahead. The best quality has little to spare, so it gets a long lead.
fn ahead(quality: Quality) -> f64 {
    if quality == Quality::Best { 3.0 } else { 1.2 }
}
/// Seconds that must be ready before a song begins. That is also the time there is to find out that it is too much.
fn head_start(quality: Quality, pace: &Pace) -> f64 {
    if quality == Quality::Best || pace.took > pace.made * 0.8 { 0.6 } else { 0.2 }
}
/// Seconds that must be ready again once the sound has run out, the first time and later in the same song. One stop is
/// better than a stutter.
const AGAIN: [f64; 2] = [0.4, 1.0];
/// Below this many seconds ahead, it has to keep up.
fn low(quality: Quality) -> f64 {
    if quality == Quality::Best { 1.0 } else { 0.6 }
}
/// Seconds after which something simpler may give way to what was asked for. Twice as many each time that fails.
const PATIENCE: [f64; 2] = [15.0, 240.0];
/// Where the sound nearly ran out, more is computed ahead from then on, but no more than this many seconds and bytes.
const MOST: f64 = 10.0;
const ROOM: f64 = 64e6;
/// Seconds a changed sound plays unheard first, so that its reverb is filled.
const WARM_UP: f64 = 0.6;
/// Frames in which one sound turns into another.
const TURN: usize = 1200;
/// Where there are fewer seconds left of a song, the next one does not come in over its end.
const SHORTEST: f64 = 0.25;
/// Seconds of a song that are made before it comes in over another, at most, to find out whether there is time for both.
const PUT_BY: f64 = 4.0;
/// Below this many seconds ahead, nothing is worth waiting for.
const HURRY: f64 = 0.3;
/// Blocks kept for a display that is not looking.
const SHOWN: usize = 64;

fn lock(q: &Shared) -> MutexGuard<'_, Queue> {
    q.0.lock().unwrap_or_else(|e| e.into_inner())
}

/// What we can give a sound card, the best last.
const KNOWN: [cpal::SampleFormat; 3] = [cpal::SampleFormat::I16, cpal::SampleFormat::I32, cpal::SampleFormat::F32];

fn whole(s: f32) -> i32 {
    (f64::from(s) * 2_147_483_648.0) as i32
}

/// Two dice added, so that what is lost in rounding to 16 bits is an even hiss and not a distortion.
struct Dither(u32);

impl Dither {
    fn short(&mut self, s: f32) -> i16 {
        // Silence is silence.
        if s == 0.0 {
            return 0;
        }
        let mut die = || {
            self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (self.0 >> 8) as f32 / (1 << 24) as f32
        };
        (s * 32_768.0 + die() - die()).round() as i16
    }
}

/// Goes with what the sound thread owns, so it is dropped when that thread ends, whatever made it end.
struct Watch(Shared);

impl Drop for Watch {
    fn drop(&mut self) {
        lock(&self.0).lost = true;
    }
}

/// How often to look at where the system sends its sound. A look takes a few milliseconds of a thread of its own.
#[cfg(windows)]
const LOOK: Duration = Duration::from_millis(500);
/// So many looks must agree. A headset can be more than one device, and they do not all come at once.
#[cfg(any(windows, test))]
const AGREE: u32 = 2;

/// Looks now and then at whether the system still sends its sound to where we do, until it does not or `queue` is closed.
/// `elsewhere` is `None` when there is nowhere to send it.
#[cfg(any(windows, test))]
fn follow(queue: &Shared, look: Duration, mut elsewhere: impl FnMut() -> Option<bool>) {
    let mut agreed = 0;
    loop {
        std::thread::sleep(look);
        if { let q = lock(queue); q.leaving || q.lost } {
            return;
        }
        agreed = if elsewhere() == Some(true) { agreed + 1 } else { 0 };
        if agreed == AGREE {
            lock(queue).moved = true;
            return;
        }
    }
}

/// Whether two are the same. Two of a kind may have the same name.
#[cfg(windows)]
fn same(a: &cpal::Device, b: &cpal::Device) -> bool {
    use cpal::platform::DeviceInner::Wasapi;
    let (Wasapi(a), Wasapi(b)) = (a.as_inner(), b.as_inner());
    a == b
}

/// Whether what the system sends its sound to is worn on the head. Such a thing says what it is made as; a cable in a
/// socket does so on most computers too.
#[cfg(windows)]
fn worn() -> Option<bool> {
    use windows::Win32::Media::Audio::{EndpointFormFactor, Headphones, Headset, IMMDeviceEnumerator, MMDeviceEnumerator, PKEY_AudioEndpoint_FormFactor, eConsole, eRender};
    use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, STGM_READ};
    // SAFETY: plain calls of what the system offers, and what they return cleans up after itself. The sound library has
    // made this thread ready for them.
    let form = unsafe {
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let store = all.GetDefaultAudioEndpoint(eRender, eConsole).ok()?.OpenPropertyStore(STGM_READ).ok()?;
        store.GetValue(&PKEY_AudioEndpoint_FormFactor).ok()?
    };
    let form = EndpointFormFactor(u32::try_from(&form).ok()? as i32);
    Some(form == Headphones || form == Headset)
}

/// So many in a row, and it will not work again. On Windows the first is also the last.
const TROUBLES: u32 = if cfg!(windows) { 1 } else { 3 };

fn open<T: cpal::SizedSample + Send + 'static>(device: &cpal::Device, config: &cpal::StreamConfig, ours: Shared, mut to: impl FnMut(f32) -> T + Send + 'static) -> Result<cpal::Stream, cpal::BuildStreamError> {
    let (rate, channels) = (config.sample_rate.0, usize::from(config.channels));
    let (theirs, watch) = (ours.clone(), Watch(ours));
    // On Windows it asks for as much as there is room for, and that is all of it only when nothing was left.
    let mut room = 0;
    let mut first = true;
    device.build_output_stream(
        config,
        move |data: &mut [T], _: &_| {
            if std::mem::take(&mut first) {
                // The library means to do this, but tells Windows the wrong thread.
                Urgency::NOW.take();
            }
            let frames = data.len() / channels;
            let mut q = lock(&watch.0);
            q.troubles = 0;
            if cfg!(windows) && frames >= room {
                if room > 0 {
                    q.came_late();
                }
                room = frames;
            }
            for frame in data.chunks_mut(channels) {
                let f = q.next(rate);
                for (i, s) in frame.iter_mut().enumerate() {
                    *s = to(if channels == 1 { (f[0] + f[1]) * 0.5 } else { f.get(i).copied().unwrap_or(0.0) });
                }
            }
            drop(q);
            watch.0.1.notify_one();
        },
        move |e| {
            let mut q = lock(&theirs);
            q.troubles += 1;
            if q.troubles >= TROUBLES && !std::mem::replace(&mut q.lost, true) {
                eprintln!("sound output: {e}");
            }
            let hangs = q.leaving && q.troubles > 20;
            drop(q);
            // On Linux it says so again and again, as fast as it can, and may never look at whether it should stop.
            if hangs {
                std::panic::resume_unwind(Box::new(()));
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        },
        None,
    )
}

impl Live {
    /// Plays where the system sends its sound.
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        // The library gives up with a panic when a device goes away while it is being opened, and we open one just when
        // they come and go.
        crate::guarded(|| Self::on(cpal::default_host().default_output_device().ok_or("no sound output")?)).unwrap_or_else(|_| Err("the sound output could not be opened".into()))
    }

    fn on(device: cpal::Device) -> Result<Self, Box<dyn std::error::Error>> {
        let mut config = device.default_output_config()?;
        // The rate of the device itself, so that nobody converts the sound after us. But if that
        // cannot hold all we hear, as with a headset whose microphone is on, ask for a better one.
        let known = |f| KNOWN.iter().position(|k| *k == f);
        if config.sample_rate().0 < FULL_RATE || known(config.sample_format()).is_none() {
            let better = device.supported_output_configs()?.filter(|c| known(c.sample_format()).is_some() && c.max_sample_rate().0 >= FULL_RATE);
            if let Some(c) = better.max_by_key(|c| (c.channels().min(2), known(c.sample_format()))) {
                config = c.with_sample_rate(cpal::SampleRate(c.min_sample_rate().0.max(FULL_RATE)));
            }
        }
        // On Linux nobody tells what the device itself runs at. It is nearly always this, and what it says it would
        // like best may be 16 bits.
        if cfg!(target_os = "linux") {
            let usual = |c: cpal::SupportedStreamConfigRange| c.try_with_sample_rate(cpal::SampleRate(48_000));
            let all = device.supported_output_configs()?.filter(|c| known(c.sample_format()).is_some());
            // Two channels before any other number, and more before one.
            if let Some(c) = all.filter_map(usual).max_by_key(|c| (c.channels() == 2, c.channels() > 1, known(c.sample_format()))) {
                config = c;
            }
        }
        #[cfg(windows)]
        let worn = worn();
        #[cfg(not(windows))]
        let worn = None;
        let format = config.sample_format();
        let config: cpal::StreamConfig = config.into();
        let rate = config.sample_rate.0;
        let queue: Shared = Arc::new((Mutex::new(Queue { volume: 1.0, volume_now: 1.0, ..Queue::default() }), Condvar::new()));
        let commands = workers(rate, &queue);
        let ours = queue.clone();
        let stream = match format {
            cpal::SampleFormat::F32 => open(&device, &config, ours, |s| s)?,
            cpal::SampleFormat::I32 => open(&device, &config, ours, whole)?,
            cpal::SampleFormat::I16 => {
                let mut dither = Dither(1);
                open(&device, &config, ours, move |s| dither.short(s))?
            }
            f => return Err(format!("the sound output wants {f}, which is not supported").into()),
        };
        stream.play()?;
        // On Linux the sound server moves us along by itself.
        #[cfg(windows)]
        {
            let queue = queue.clone();
            let elsewhere = move || cpal::default_host().default_output_device().map(|now| !same(&now, &device));
            std::thread::spawn(move || crate::guarded(|| follow(&queue, LOOK, elsewhere)));
        }
        Ok(Self { rate, worn, commands, queue, stream: Some(stream) })
    }

    pub fn play(&self, order: Order, from: f64) {
        let mut q = lock(&self.queue);
        // What is still waiting belongs to the past; let it go without a click.
        let last: Vec<[f32; 2]> = (0..200).map(|i| q.take().unwrap_or_default().map(|s| s * (1.0 - i as f32 / 200.0))).collect();
        q.run += 1;
        q.ready.clear();
        (q.other, q.over) = (Other::default(), None);
        (q.follow, q.tail, q.which) = (None, Tail::default(), which(&order));
        q.faster = order.song.faster(order.mode);
        q.frame = (from / q.faster * f64::from(self.rate)) as usize;
        let (start, faster) = (q.frame, q.faster);
        q.ready.push_back(Ready { block: Block { frames: last, ..Block::default() }, start, faster, follows: false });
        (q.frames, q.at, q.ended, q.paused, q.started) = (200, 0, false, false, false);
        (q.short, q.back) = (None, 1.0);
        q.begins_anew();
        q.heard = State { time: from, gaps: q.heard.gaps, dry: q.heard.dry, drops: q.heard.drops, waiting: Some(0.0), ..State::default() };
        let main = q.main;
        self.send(q, main, What::Play(from), order);
    }

    /// Sent under the lock, so that the worker sees orders in the order of `run`.
    fn send(&self, mut q: MutexGuard<Queue>, to: usize, what: What, order: Order) {
        self.tell(&mut q, to, what, order);
        drop(q);
        self.queue.1.notify_all();
    }

    fn tell(&self, q: &mut Queue, to: usize, what: What, order: Order) {
        q.asked[to] += 1;
        self.commands[to].send(Command { what, order, run: q.run, number: q.asked[to] }).ok();
    }

    /// Lets another song come in over the last `seconds` of the one that is heard, which ends at `end`, in its own time. It is made
    /// ready at once, so this is for when the end is near. `State::followed` tells when it is heard. Whatever is asked for in the
    /// meantime, as another place or another sound, makes this one go on alone, and `State::next` is off again. It does so too if
    /// the computer has no time for two, or the next one is not ready before the end.
    pub fn follow(&self, order: Order, end: f64, seconds: f64) {
        let mut q = lock(&self.queue);
        self.stay_with(&mut q);
        if q.double() || q.ended || !q.started || seconds < SHORTEST {
            return;
        }
        q.follow = Some(Follow { which: which(&order), end, seconds, ready: false });
        q.heard.next = Beside::Coming;
        let other = 1 - q.main;
        self.send(q, other, What::Follow, order);
    }

    /// Nothing is to follow this song any more, if it is not heard yet.
    pub fn stay(&self) {
        self.stay_with(&mut lock(&self.queue));
        self.queue.1.notify_all();
    }

    /// Whether this song had ended for those who make it, and is being made again now.
    fn stay_with(&self, q: &mut Queue) -> bool {
        let Some(first) = q.stay() else { return false };
        let main = q.main;
        self.tell(q, main, What::Change, first);
        true
    }

    /// The same as `change`, but this sound goes on being made until enough of the other is ready. That takes both
    /// workers, so with a sound beside this one, or no time for two, it is a change like any other.
    pub fn go_over(&self, order: Order) {
        let mut q = lock(&self.queue);
        if q.which != which(&order) {
            return;
        }
        if q.unheard() || q.heard.beside != Beside::Off || q.heard.eased.is_some() {
            drop(q);
            return self.change(order);
        }
        q.stay();
        q.other = Other::default();
        q.over = Some(order.clone());
        let other = 1 - q.main;
        self.send(q, other, What::Change, order);
    }

    /// Goes on in another sound. Nothing happens if this is not the song that is heard any more, see `follow`.
    pub fn change(&self, order: Order) {
        let mut q = lock(&self.queue);
        if q.which != which(&order) {
            return;
        }
        q.stay();
        if q.over.take().is_some() {
            q.other = Other::default();
        }
        q.begins_anew();
        let main = q.main;
        self.send(q, main, What::Change, order);
    }

    /// Makes this sound of the same song beside the one that is heard, for `swap`; or no longer. It ends with the song.
    pub fn beside(&self, order: Option<Order>) {
        let mut q = lock(&self.queue);
        if q.over.is_some() && order.is_none() {
            // There is none, and the other worker is busy with something else.
            return;
        }
        if let Some(order) = &order {
            if q.which != which(order) {
                return;
            }
            self.stay_with(&mut q);
        }
        if let Some(first) = q.over.take() {
            // Both are wanted now, so the change has to be made by the one who makes this sound.
            q.other = Other::default();
            let main = q.main;
            self.tell(&mut q, main, What::Change, first);
        }
        // What has no time for one has none for two.
        q.heard.beside = match order {
            None => Beside::Off,
            Some(_) if q.heard.eased.is_some() => Beside::TooMuch,
            Some(_) => Beside::Coming,
        };
        if q.heard.beside != Beside::Coming {
            q.other = Other::default();
        } else if let Some(order) = order {
            let other = 1 - q.main;
            self.send(q, other, What::Change, order);
        }
    }

    /// Lets the sound beside be heard, and keeps the one that was, from this moment on. False if it is not ready.
    pub fn swap(&self) -> bool {
        let done = lock(&self.queue).swap();
        self.queue.1.notify_all();
        done
    }

    /// Whether the sound card has gone away. Only a new `Live` can play again.
    pub fn lost(&self) -> bool {
        lock(&self.queue).lost
    }

    /// Whether the system sends its sound somewhere else by now. This one still plays where it did; a new `Live` follows.
    pub fn moved(&self) -> bool {
        lock(&self.queue).moved
    }

    pub fn pause(&self, on: bool) {
        lock(&self.queue).paused = on;
    }

    /// 0..=1
    pub fn volume(&self, v: f32) {
        lock(&self.queue).volume = v.clamp(0.0, 1.0);
    }

    /// Whether bass goes down less than the rest when the volume does, for the ear hears less of it then.
    pub fn fuller_bass(&self, on: bool) {
        lock(&self.queue).fuller = on;
    }

    /// Whether the sound is to stay as good as it was asked for, though it may drop out then. Counts from the next order on.
    pub fn keep_quality(&self, on: bool) {
        lock(&self.queue).firm = on;
    }

    pub fn state(&self) -> State {
        let q = lock(&self.queue);
        State { supply: q.supply(self.rate), ..q.heard }
    }

    /// Looks at the same from another thread, and at whether this output is of no use any more. Nothing once it is closed.
    pub fn look(&self) -> impl Fn() -> Option<(State, bool)> + Send + 'static {
        let queue = Arc::downgrade(&self.queue);
        move || {
            let queue = queue.upgrade()?;
            let q = lock(&queue);
            (!q.leaving).then_some((q.heard, q.lost || q.moved))
        }
    }

    /// Everything heard since last asked.
    pub fn take_shown(&self) -> Vec<Shown> {
        lock(&self.queue).shown.drain(..).collect()
    }
}

/// More bass the further the volume is down, as much as makes up for the ear: by the curves of equal loudness in ISO 226, from 80
/// phon at full volume. How loud that is in the room nobody knows here.
#[derive(Default)]
struct Bass {
    low: [f32; 2],
    /// How much more of it there is now.
    more: f32,
    /// For which volume, and what is wanted there.
    of: (f32, f32),
}

impl Bass {
    /// Below this it is lifted.
    const EDGE: f32 = 80.0;

    /// How many dB it is lifted when the volume is so many dB down. It is always less, so nothing gets louder than at full volume.
    fn lift(down: f32) -> f32 {
        let down = down.clamp(0.0, 40.0);
        down * (0.6 - 0.0048 * down)
    }

    fn next(&mut self, f: [f32; 2], volume: f32, rate: u32) -> [f32; 2] {
        if self.of.0 != volume {
            self.of = (volume, 10f32.powf(Self::lift(-20.0 * volume.max(1e-4).log10()) / 20.0) - 1.0);
        }
        self.more += (self.of.1 - self.more) * 0.004;
        let step = 1.0 - (-std::f32::consts::TAU * Self::EDGE / rate as f32).exp();
        std::array::from_fn(|i| {
            self.low[i] += (f[i] - self.low[i]) * step;
            // As it is to the last bit when there is nothing to do.
            if self.more.abs() < 1e-5 { f[i] } else { f[i] + self.low[i] * self.more }
        })
    }
}

impl Queue {
    fn take(&mut self) -> Option<[f32; 2]> {
        while let Some(front) = self.ready.front() {
            if let Some(f) = front.block.frames.get(self.at) {
                (self.frame, self.faster) = (front.start + self.at, front.faster);
                if front.follows && !self.tail.heard {
                    (self.tail.heard, self.which) = (true, self.tail.which);
                    (self.heard.next, self.heard.followed) = (Beside::Off, self.heard.followed + 1);
                }
                self.at += 1;
                return Some(*f);
            }
            self.at = 0;
            if let Some(Ready { block, .. }) = self.ready.pop_front() {
                self.frames -= block.frames.len();
                if block.voices.is_empty() {
                    continue;
                }
                (self.heard.place, self.heard.filter) = (block.place, block.filter);
                if self.shown.len() == SHOWN {
                    self.shown.pop_front();
                }
                self.shown.push_back(Shown { frames: block.frames, voices: block.voices, synths: block.synths });
            }
        }
        None
    }

    fn next(&mut self, rate: u32) -> [f32; 2] {
        // Volume and pause fade over a few milliseconds.
        let wanted = if self.paused { 0.0 } else { self.volume };
        self.volume_now += (wanted - self.volume_now) * 0.004;
        if self.paused && self.volume_now < 1e-4 {
            return [0.0; 2];
        }
        // Before the start only the end of the last song may pass.
        let ending = self.ready.front().is_some_and(|r| r.block.voices.is_empty() && self.at < r.block.frames.len());
        if !self.started && !self.ended && !ending {
            return [0.0; 2];
        }
        if self.ended {
            // There is nothing more to wait for.
            (self.short, self.heard.waiting) = (None, None);
        }
        if let Some(f) = self.short.is_none().then(|| self.take()).flatten() {
            self.heard.time = self.frame as f64 / f64::from(rate) * self.faster;
            self.back = (self.back + 0.004).min(1.0);
            self.since += 1;
            if self.since as f64 > SETTLES * f64::from(rate) {
                (self.settled, self.forgiven) = (true, false);
            }
            let f = self.bass.next(f, if self.fuller { self.volume } else { 1.0 }, rate);
            self.last = f.map(|s| s * self.volume_now * self.back);
            return self.last;
        }
        if self.ended {
            self.heard.finished = true;
            return [0.0; 2];
        }
        if self.started {
            self.heard.gaps += 1;
            if self.short.is_none() {
                self.short = Some(AGAIN[usize::from(self.heard.stops > 0)] * f64::from(rate));
                self.heard.stops += 1;
                // One is forgiven while it begins, and not the next.
                self.forgiven = !std::mem::replace(&mut self.settled, true);
                if self.forgiven {
                    self.since = 0;
                } else {
                    self.heard.drops += 1;
                }
                self.heard.waiting = Some(0.0);
            }
            // Without a click, now and when it is back.
            self.back = 0.0;
            self.last = self.last.map(|s| s * 0.98);
            return self.last;
        }
        [0.0; 2]
    }

    /// See `State`.
    fn supply(&self, rate: u32) -> Option<f32> {
        if !self.settled || self.forgiven || self.ended || self.paused || self.over.is_some() || self.usual <= 0.0 {
            return None;
        }
        // Once it has run out, what comes is not heard yet.
        let ready = if self.short.is_some() { 0 } else { self.frames.saturating_sub(self.at) };
        Some((ready as f64 / f64::from(rate) / self.usual) as f32)
    }

    /// More is ready now, of which `most` seconds are wanted.
    fn reaches(&mut self, most: f64, rate: u32) {
        self.usual = self.usual.max(self.frames as f64 / f64::from(rate)).clamp(ahead(Quality::Live), most);
    }

    /// Somebody asked for another place or another sound.
    fn begins_anew(&mut self) {
        (self.settled, self.forgiven, self.since, self.usual) = (false, false, 0, 0.0);
    }

    /// The sound card had nothing left when it asked for more.
    fn came_late(&mut self) {
        self.heard.dry += u32::from(self.started);
        self.heard.drops += u32::from(self.started && self.settled);
    }

    fn add(&mut self, r: Ready, enough: f64) {
        self.frames += r.block.frames.len();
        self.ready.push_back(r);
        let ready = self.frames as f64;
        self.started |= ready >= enough;
        self.short = self.short.filter(|s| ready < *s);
        let wanted = if self.started { self.short } else { Some(enough) };
        self.heard.waiting = wanted.map(|w| (ready / w) as f32);
    }

    /// The frame being heard as one that goes so fast would count it.
    fn frame_of(&self, faster: f64) -> usize {
        if self.faster == faster { self.frame } else { (self.frame as f64 * self.faster / faster) as usize }
    }

    /// Swaps what is waiting for the same stretch of the song in a new sound, and gives back what is left of it.
    fn splice(&mut self, mut new: Vec<Ready>) -> VecDeque<Ready> {
        let now = new.first().map_or(0, |r| self.frame_of(r.faster)) + 1;
        new.retain(|r| r.start + r.block.frames.len() > now);
        let Some(first) = new.first_mut() else { return VecDeque::new() };
        let skip = now.saturating_sub(first.start);
        let mut old = Vec::new();
        while old.len() < TURN {
            let Some(f) = self.take() else { break };
            old.push(f);
        }
        let n = old.len();
        let mut fresh = new.iter_mut().flat_map(|r| &mut r.block.frames).skip(skip);
        for (i, o) in old.into_iter().enumerate() {
            let Some(f) = fresh.next() else { break };
            let t = (i as f32 + 0.5) / n as f32;
            *f = [0, 1].map(|s| o[s] + (f[s] - o[s]) * t);
        }
        let left = std::mem::replace(&mut self.ready, new.into());
        self.frames = self.ready.iter().map(|r| r.block.frames.len()).sum();
        self.at = skip;
        self.ended = false;
        #[cfg(test)]
        (self.spliced += 1);
        left
    }

    /// Whether the song that is being made has come in over the end of another, but is not heard yet.
    fn unheard(&self) -> bool {
        self.tail.order.is_some() && !self.tail.heard
    }

    /// For how many frames the next song may sound together with this one, if it is to come in with this block.
    fn meets(&self, r: &Ready, rate: u32) -> Option<usize> {
        let f = self.follow.as_ref().filter(|f| f.ready)?;
        let at = |seconds: f64| (seconds.max(0.0) / r.faster * f64::from(rate)) as usize;
        let left = at(f.end).saturating_sub(r.start);
        (r.start >= at(f.end - f.seconds) && left as f64 >= SHORTEST * f64::from(rate)).then_some(left)
    }

    /// The next song begins with this block, which is the first one of the end of `order`. Who made that makes the end.
    fn meet(&mut self, r: Ready, long: usize, order: Order) {
        if let Some(f) = self.follow.take() {
            let mut frames = Vec::with_capacity(long + r.block.frames.len());
            frames.extend(r.block.frames);
            self.tail = Tail { frames, long, order: Some(order), which: f.which, ..Tail::default() };
            self.main = 1 - self.main;
        }
    }

    /// Nothing follows. If the next song had begun already, but is not heard, this is what has to be made again, by `main`.
    fn stay(&mut self) -> Option<Order> {
        (self.follow, self.heard.next) = (None, Beside::Off);
        if !self.unheard() {
            return None;
        }
        self.ready.truncate(self.ready.iter().position(|r| r.follows).unwrap_or(self.ready.len()));
        self.frames = self.ready.iter().map(|r| r.block.frames.len()).sum();
        (self.main, self.ended) = (1 - self.main, false);
        std::mem::take(&mut self.tail).order
    }

    /// Whether two sounds are being made.
    fn double(&self) -> bool {
        self.over.is_some() || self.follow.is_some() || matches!(self.heard.beside, Beside::Coming | Beside::Ready)
    }

    /// Lets go of what lies behind us in the sound that is not heard.
    fn trim(&mut self) {
        while let Some(r) = self.other.ready.front() {
            if r.start + r.block.frames.len() > self.frame_of(r.faster) {
                break;
            }
            self.other.frames -= r.block.frames.len();
            self.other.ready.pop_front();
        }
    }

    /// The two sounds change places, and so do those who make them. Not when there is too little of the other to turn into.
    fn swap(&mut self) -> bool {
        self.trim();
        let here = self.other.ready.front().is_some_and(|r| r.start <= self.frame_of(r.faster));
        if self.heard.beside != Beside::Ready || !here || self.other.frames < TURN * 3 {
            return false;
        }
        self.turn();
        true
    }

    /// The sound that was to take the place of this one does so, if there are `enough` frames of it or no more to come.
    fn arrive(&mut self, enough: f64) {
        self.trim();
        // When the song has to wait, there is nothing to wait for.
        let early = self.short.is_none() && self.other.ready.front().is_some_and(|r| self.frame_of(r.faster) < self.other.begins);
        if early || self.over.is_none() || self.other.ready.is_empty() || !self.other.ended && (self.other.frames as f64) < enough {
            return;
        }
        self.turn();
        self.heard.eased = self.other.eased;
        (self.other, self.over) = (Other::default(), None);
    }

    fn turn(&mut self) {
        let (new, ended) = (std::mem::take(&mut self.other.ready), std::mem::replace(&mut self.other.ended, self.ended));
        self.other.ready = self.splice(new.into());
        self.other.frames = self.other.ready.iter().map(|r| r.block.frames.len()).sum();
        // There is enough of it to begin with, and who makes it may be ahead already and add nothing for a while.
        (self.ended, self.started, self.short, self.heard.waiting) = (ended, true, None, None);
        self.begins_anew();
        self.main = 1 - self.main;
    }

    /// There is no time for two. The one that is heard goes on.
    fn give_up(&mut self) {
        if self.follow.take().is_some() {
            self.heard.next = Beside::TooMuch;
            return;
        }
        (self.heard.beside, self.other) = (Beside::TooMuch, Other::default());
    }
}

/// How long it takes to make sound, as a part of how long it lasts, over the last second or so.
#[derive(Default)]
struct Pace {
    took: f64,
    made: f64,
    /// The longest single stop in it, which says nothing about how fast it goes otherwise.
    stop: f64,
    all: f64,
}

impl Pace {
    fn note(&mut self, took: f64, made: f64) {
        self.all += made;
        // The first of it has things to prepare.
        if self.all > 0.1 {
            let keep = 1.0 - made.min(1.0);
            (self.took, self.made, self.stop) = (self.took * keep + took, self.made * keep + made, (self.stop * keep).max(took));
        }
    }

    fn too_slow(&self) -> bool {
        self.made > 0.25 && self.took - self.stop > self.made * 0.97
    }

    fn catches_up_slowly(&self) -> bool {
        self.made > 0.25 && self.took - self.stop > self.made * 0.6
    }

    /// Whether there is time enough, and to spare, for something that takes so many times longer.
    fn has_time_for(&self, harder: f64) -> bool {
        self.made > 0.25 && self.took * harder < self.made * 0.7
    }
}

/// Where the end of the song before is to be found, and for whom.
struct Joins<'a> {
    queue: &'a Shared,
    id: usize,
    run: u64,
    number: u64,
}

impl Joins<'_> {
    /// Mixes the end of the song before into this block of the new one. Both are as loud together as each is alone.
    fn mix(&self, r: &mut Ready, rate: f64) {
        let (from, to) = (r.start, r.start + r.block.frames.len());
        let mut q = lock(self.queue);
        loop {
            if from >= q.tail.long || q.run != self.run || q.asked[self.id] != self.number {
                return;
            }
            // Enough stays behind to end it without a click.
            if q.tail.whole || q.tail.frames.len() >= to + TURN {
                break;
            }
            if q.main == self.id && (q.frames as f64) < HURRY * rate {
                q.tail.close();
                break;
            }
            #[cfg(test)]
            (q.waits = true);
            q = self.queue.1.wait_timeout(q, Duration::from_millis(20)).map_or_else(|e| e.into_inner().0, |r| r.0);
            #[cfg(test)]
            (q.waits = false);
        }
        let long = q.tail.long;
        let old = q.tail.frames.get(from..to.min(q.tail.frames.len())).unwrap_or_default().to_vec();
        drop(q);
        for (i, f) in r.block.frames.iter_mut().enumerate().take(long - from) {
            let (new, gone) = (((from + i) as f32 + 0.5) / long as f32 * std::f32::consts::FRAC_PI_2).sin_cos();
            let o = old.get(i).copied().unwrap_or_default();
            *f = [0, 1].map(|s| f[s] * new + o[s] * gone);
        }
    }
}

struct Maker<'a> {
    pace: Pace,
    rate: f64,
    faster: f64,
    #[cfg(test)]
    slow: Option<fn(Quality, f64) -> f64>,
    #[cfg(test)]
    quality: Quality,
    gain: f32,
    player: Player<'a>,
    limiter: Limiter,
    /// Made before anybody wanted it, and neither mixed nor limited yet.
    stock: VecDeque<Ready>,
    joins: Option<Joins<'a>>,
    /// Frames to leave out, as the limiter begins with some that are silent.
    skip: usize,
}

impl<'a> Maker<'a> {
    fn new(order: &'a Order, rate: u32, from: f64) -> Self {
        #[cfg(test)]
        assert!(order.gain > 0.0, "a mistake on purpose");
        let mut player = Player::new(&order.song, order.mode, &Options { rate, ..order.options });
        let faster = order.song.faster(order.mode);
        player.seek(from / faster);
        Self {
            faster,
            pace: Pace::default(),
            rate: f64::from(rate),
            #[cfg(test)]
            slow: tests::takes(order.gain),
            #[cfg(test)]
            quality: order.options.quality,
            gain: order.gain,
            player,
            limiter: Limiter::new(f64::from(rate), 0.95),
            stock: VecDeque::new(),
            joins: None,
            skip: 0,
        }
    }

    fn next(&mut self) -> Option<Ready> {
        if let Some(r) = self.stock.pop_front() {
            return Some(self.finish(r));
        }
        let begun = Instant::now();
        let r = self.raw()?;
        let made = (r.start, r.block.frames.len(), begun.elapsed());
        // The time it waits for the song before is not its own.
        let begun = Instant::now();
        let (r, waited) = self.join(r);
        let r = self.limit(r);
        self.note(made.0, made.1, (made.2 + begun.elapsed()).saturating_sub(waited));
        Some(r)
    }

    /// Makes a block for later. False at the end of the song.
    fn put_by(&mut self) -> bool {
        let begun = Instant::now();
        let Some(r) = self.raw() else { return false };
        self.note(r.start, r.block.frames.len(), begun.elapsed());
        self.stock.push_back(r);
        true
    }

    fn raw(&mut self) -> Option<Ready> {
        let mut block = Block::default();
        let start = self.player.frame();
        self.player.next_block(&mut block).then(|| {
            block.frames.iter_mut().flatten().for_each(|s| *s *= self.gain);
            Ready { block, start, faster: self.faster, follows: false }
        })
    }

    fn finish(&mut self, r: Ready) -> Ready {
        let r = self.join(r).0;
        self.limit(r)
    }

    fn join(&self, mut r: Ready) -> (Ready, Duration) {
        let begun = Instant::now();
        let Some(j) = &self.joins else { return (r, Duration::ZERO) };
        j.mix(&mut r, self.rate);
        (r, begun.elapsed())
    }

    fn limit(&mut self, mut r: Ready) -> Ready {
        self.limiter.run(&mut r.block.frames);
        let n = self.skip.min(r.block.frames.len());
        if n > 0 {
            r.block.frames.drain(..n);
            (r.start, self.skip) = (r.start + n, self.skip - n);
        }
        r
    }

    #[cfg_attr(not(test), expect(unused_variables))]
    fn note(&mut self, start: usize, frames: usize, took: Duration) {
        let lasts = frames as f64 / self.rate;
        #[cfg_attr(not(test), expect(unused_mut))]
        let mut took = took.as_secs_f64();
        #[cfg(test)]
        if let Some(slow) = self.slow {
            took = lasts * slow(self.quality, start as f64 / self.rate);
            tests::pass(took);
        }
        self.pace.note(took, lasts);
    }
}

/// One for the sound that is heard and one for the sound beside it.
fn workers(rate: u32, queue: &Shared) -> [Sender<Command>; 2] {
    [0, 1].map(|id| {
        let (commands, receive) = channel();
        let theirs = queue.clone();
        std::thread::spawn(move || {
            Urgency::SOON.take();
            #[cfg(test)]
            tests::listen(&theirs, id);
            work(rate, &receive, &theirs, id);
        });
        commands
    })
}

fn work(rate: u32, receive: &Receiver<Command>, queue: &Shared, id: usize) {
    let mut run = 0;
    let mut pending = receive.recv().ok();
    while pending.is_some() {
        if crate::guarded(|| make(&mut pending, &mut run, rate, receive, queue, id)).is_err() {
            let mut q = lock(queue);
            if q.run == run {
                // Whoever waits for more of it waits in vain.
                q.tail.close();
                if q.main == id || q.over.take().is_some() {
                    // It was all that was to come.
                    (q.main, q.ended, q.heard.failed) = (id, true, true);
                } else if q.double() {
                    q.give_up();
                }
            }
        }
        if pending.is_none() {
            pending = receive.recv().ok();
        }
    }
}

/// Whether there is something else to do now: the next command, or nothing more because this output is being closed.
fn called(receive: &Receiver<Command>, pending: &mut Option<Command>) -> bool {
    match receive.try_recv() {
        Err(TryRecvError::Empty) => false,
        next => {
            *pending = next.ok();
            true
        }
    }
}

/// Makes the end of a song that another one has come in over, as fast as it can.
fn ring_out(mut maker: Maker, run: u64, receive: &Receiver<Command>, pending: &mut Option<Command>, queue: &Shared) {
    loop {
        let next = if called(receive, pending) { None } else { maker.next() };
        let mut q = lock(queue);
        if q.run != run || q.tail.order.is_none() || q.tail.whole {
            return;
        }
        match next {
            Some(r) => q.tail.frames.extend(r.block.frames),
            None => q.tail.close(),
        }
        q.tail.whole |= q.tail.frames.len() >= q.tail.long;
        drop(q);
        queue.1.notify_all();
    }
}

/// Carries out one command, until the song ends or the next command comes.
fn make(pending: &mut Option<Command>, run: &mut u64, rate: u32, receive: &Receiver<Command>, queue: &Shared, id: usize) {
    if let Some(Command { what, order: asked, run: ours, number }) = pending.take() {
        *run = ours;
        let run = ours;
        // Which of the two sounds this is may change at any time.
        let main = |q: &Queue| q.main == id;
        let wanted = |q: &Queue| q.run == run && (main(q) || q.double() && q.asked[id] == number);
        let mut q = lock(queue);
        if !wanted(&q) {
            // A newer order is already waiting, or nobody wants a second sound any more.
            return;
        }
        let change = matches!(what, What::Change | What::Ease);
        if change && q.heard.finished {
            // Nobody hears this one any more. The next begins in the new sound.
            return;
        }
        let from = match what {
            What::Play(from) => from,
            What::Follow => 0.0,
            What::Change | What::Ease => (q.frame as f64 / f64::from(rate) * q.faster - WARM_UP).max(0.0),
        };
        let from = if from.is_finite() { from } else { 0.0 };
        // What was too much a moment ago still is, until somebody asks for something else.
        let eased = if main(&q) || matches!(what, What::Follow) { q.heard.eased } else { q.other.eased }.filter(|e| !q.firm && e.mode == asked.mode && e.asked == asked.options.quality);
        let firm = q.firm;
        if main(&q) {
            q.heard.eased = eased;
            if !change || q.patience == 0.0 {
                q.patience = PATIENCE[0];
            }
        }
        drop(q);
        let mut order = asked.clone();
        if let Some(e) = eased {
            order.options.quality = e.to;
        }
        let quality = order.options.quality;
        let simpler = easier(order.mode, quality).filter(|_| !firm);
        let mut full = false;
        let mut late = false;
        // What it makes follows on what is ready.
        let mut joined = !change;
        let mut maker = Maker::new(&order, rate, from);
        let mut begins = matches!(what, What::Follow);
        if begins {
            // While both are heard, there are two songs to make. So all of this one that is needed until then is made beforehand, and
            // only while the one that is heard has enough. With as much as the usual quality has ahead, it may begin.
            maker.skip = maker.limiter.delay();
            let (mut made, mut bytes, mut more) = (0.0, 0.0, true);
            loop {
                if called(receive, pending) {
                    return;
                }
                let mut q = lock(queue);
                if main(&q) {
                    break;
                }
                if !wanted(&q) {
                    return;
                }
                // Many songs have things to prepare at the beginning, which says little about the rest, so one that seems too slow
                // goes on for a while.
                let slow = maker.pace.too_slow();
                if q.ended || slow && made > PUT_BY {
                    return q.give_up();
                }
                let Some(f) = &mut q.follow else { return };
                if !more {
                    // Of a song as short as this, something is to be left when the one before is gone.
                    f.seconds = f.seconds.min(made / 2.0);
                    if f.seconds < SHORTEST {
                        return q.give_up();
                    }
                }
                let enough = made > f.seconds + ahead(Quality::Live) || bytes > ROOM;
                if !more || !slow && made > ahead(Quality::Live) {
                    f.ready = true;
                    q.heard.next = Beside::Ready;
                }
                if !more || enough || (q.frames as f64) < low(Quality::Live) * f64::from(rate) {
                    drop(queue.1.wait_timeout(q, Duration::from_millis(20)));
                    continue;
                }
                drop(q);
                more = maker.put_by();
                if let Some(r) = maker.stock.back().filter(|_| more) {
                    made += r.block.frames.len() as f64 / f64::from(rate);
                    bytes += (r.block.frames.len() * 4 * (r.block.voices.len() + 2)) as f64;
                }
            }
        }
        maker.joins = (lock(queue).tail.long > 0).then_some(Joins { queue, id, run, number });
        if change {
            let mut made = Vec::new();
            let (mut begins, mut ahead_of_it) = (0, false);
            loop {
                let next = maker.next();
                let over = next.is_none();
                made.extend(next);
                let mut q = lock(queue);
                late = (simpler.is_some() || q.double()) && maker.pace.too_slow();
                if late || !wanted(&q) {
                    break;
                }
                let here = q.frame_of(maker.faster);
                let second = rate as usize;
                let behind = made.last().is_some_and(|r| r.start + second < here);
                if q.over.is_some() && !over && here >= begins && (behind || !ahead_of_it && maker.pace.catches_up_slowly()) {
                    // While everything was prepared for it, the song went on, or it is hardly faster than the song. It
                    // skips what nobody will hear, and waits for the song further on.
                    drop(q);
                    made.clear();
                    (begins, ahead_of_it) = (here + second * 3 / 2, true);
                    maker.player.seek(begins as f64 / f64::from(rate) - WARM_UP);
                    continue;
                }
                let enough = here + (0.12 * f64::from(rate)) as usize;
                if over || made.last().is_some_and(|r: &Ready| r.start > enough) {
                    if main(&q) {
                        q.splice(made);
                        if matches!(what, What::Change) {
                            // The other sound was all that was wanted until now, and may have been there for long.
                            q.begins_anew();
                        }
                    } else {
                        q.other = Other { frames: made.iter().map(|r| r.block.frames.len()).sum(), ready: made.into(), ended: over, eased, begins };
                        if q.over.is_none() {
                            q.heard.beside = Beside::Ready;
                        } else if over {
                            q.arrive(0.0);
                        }
                    }
                    joined = true;
                    break;
                }
            }
        }
        loop {
            if called(receive, pending) {
                return;
            }
            let mut q = lock(queue);
            if !main(&q) && !wanted(&q) {
                return;
            }
            if q.tail.heard && q.frame > q.tail.long + 2 * rate as usize {
                q.tail = Tail::default();
            }
            // Before it is heard, there is nothing to go on from in something simpler.
            let unheard = q.unheard();
            late &= !unheard;
            if late && q.over.is_some() {
                if main(&q) {
                    // The new one needs all the time there is, and what is ready of this one is to last until then.
                    return;
                }
                q.other = Other { eased: simpler.map(|to| Eased { mode: asked.mode, asked: asked.options.quality, to }), ..Other::default() };
                if simpler.is_none() {
                    // Nothing takes less time, so it is a change like any other, by us alone.
                    (q.main, q.over) = (id, None);
                }
                *pending = Some(Command { what: What::Change, order: asked, run, number });
                return;
            }
            if late && q.double() {
                // Before anything gets simpler, the one that is not heard has to go.
                q.give_up();
                if !main(&q) {
                    return;
                }
                if !joined {
                    // It never got as far as being heard, so once more.
                    *pending = Some(Command { what, order: asked, run, number });
                    return;
                }
                late = false;
                maker.pace = Pace::default();
            }
            if let (true, Some(to)) = (late, simpler) {
                if q.run == run {
                    q.heard.eased = Some(Eased { mode: asked.mode, asked: asked.options.quality, to });
                    *pending = Some(Command { what: What::Ease, order: asked, run, number });
                }
                return;
            }
            if let Some(e) = eased {
                if q.run == run && !unheard && full && maker.pace.all > q.patience && maker.pace.has_time_for(harder(e.asked, e.to)) {
                    // Whatever kept the computer busy may be over.
                    q.heard.eased = None;
                    q.patience = (q.patience * 2.0).min(PATIENCE[1]);
                    *pending = Some(Command { what: What::Ease, order: asked, run, number });
                    return;
                }
            }
            drop(q);
            let Some(mut ready) = maker.next() else {
                let mut q = lock(queue);
                if q.run == run {
                    if main(&q) {
                        q.ended = true;
                    } else if wanted(&q) {
                        q.other.ended = true;
                        q.arrive(0.0);
                    }
                }
                break;
            };
            let mut q = lock(queue);
            let lead = q.lead.max(ahead(quality));
            while wanted(&q) && if main(&q) { q.frames } else { q.other.frames } as f64 > lead * f64::from(rate) {
                full = true;
                if main(&q) {
                    (q.settled, q.forgiven) = (true, false);
                }
                #[cfg(test)]
                (q.resting = true);
                q = queue.1.wait_timeout(q, Duration::from_millis(20)).map_or_else(|e| e.into_inner().0, |r| r.0);
                if called(receive, pending) {
                    return;
                }
                q.trim();
            }
            if !wanted(&q) {
                continue;
            }
            if !main(&q) {
                q.other.frames += ready.block.frames.len();
                q.other.ready.push_back(ready);
                q.trim();
                if q.over.is_some() {
                    // As much as the usual quality has. Better ones get the rest when they are alone, which is faster. And
                    // before the old one runs out, less will do.
                    let hurry = (q.frames as f64) < HURRY * f64::from(rate);
                    q.arrive(f64::from(rate) * if hurry { head_start(quality, &maker.pace) } else { ahead(Quality::Live) });
                    if main(&q) {
                        continue;
                    }
                }
                late = maker.pace.too_slow() && (q.other.frames as f64) < low(quality) * f64::from(rate);
                continue;
            }
            if let Some(long) = q.meets(&ready, rate) {
                q.meet(ready, long, asked);
                drop(q);
                queue.1.notify_all();
                return ring_out(maker, run, receive, pending, queue);
            }
            ready.follows = begins && !ready.block.frames.is_empty();
            begins &= !ready.follows;
            let bytes = f64::from(rate) * 4.0 * (ready.block.voices.len() + 2) as f64;
            q.add(ready, head_start(quality, &maker.pace) * f64::from(rate));
            q.reaches(ahead(quality), rate);
            q.heard.slow = maker.pace.too_slow();
            late = (simpler.is_some() || q.double()) && q.started && maker.pace.too_slow() && (q.frames as f64) < low(quality) * f64::from(rate);
            if full && (q.frames as f64) < lead * 0.5 * f64::from(rate) {
                // Something held us up. The next time it may take longer.
                q.lead = (lead * 2.0).min(ROOM / bytes).clamp(ahead(quality), MOST);
                full = false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tell(what: What, order: Order, run: u64) -> Command {
        Command { what, order, run, number: 0 }
    }

    #[test]
    fn whole_numbers_say_the_same() {
        assert_eq!([0.0, 0.5, -1.0, 1.0, -3.0, 7.0].map(whole), [0, 1 << 30, i32::MIN, i32::MAX, i32::MIN, i32::MAX]);
        let mut d = Dither(1);
        assert_eq!([0.0, 2.0, -2.0].map(|s| d.short(s)), [0, i16::MAX, i16::MIN]);
        // Far less than one step, and still there on average.
        let soft = 0.2 / 32_768.0;
        let sum: i32 = (0..200_000).map(|_| i32::from(d.short(soft))).sum();
        assert!((f64::from(sum) / 200_000.0 - 0.2).abs() < 0.01, "{sum}");
    }

    /// 20 dB down, the ear wants 6 to 8 dB more of 50 to 63 Hz and nothing more of 1 kHz. Nothing gets louder than at full volume,
    /// and there it is not touched.
    #[test]
    fn bass_goes_down_less_than_the_rest() {
        const RATE: u32 = 48_000;
        let level = |hz: f32, volume: f32| {
            let mut b = Bass::default();
            let x = |i: usize| (std::f32::consts::TAU * hz * i as f32 / RATE as f32).sin();
            let y: Vec<f32> = (0..2 * RATE as usize).map(|i| b.next([x(i); 2], volume, RATE)[1] * volume).collect();
            // Not by its highest point: at 8 kHz there are only six to a turn.
            10.0 * (y[RATE as usize..].iter().map(|v| v * v).sum::<f32>() / RATE as f32 * 2.0).log10()
        };
        for (hz, down, more, off) in [(40.0, 0.1, 8.8, 1.5), (50.0, 0.1, 8.2, 1.5), (100.0, 0.1, 6.2, 1.5), (250.0, 0.1, 3.2, 1.6), (1000.0, 0.1, 0.0, 0.5), (50.0, 0.316, 4.5, 1.0), (8000.0, 0.01, 0.0, 0.3)] {
            let is = level(hz, down) - 20.0 * f32::log10(down);
            assert!((is - more).abs() < off, "{hz} at {down}: {is}");
        }
        for volume in [0.001, 0.03, 0.2, 0.5, 0.8, 0.95] {
            assert!(level(20.0, volume) < 0.0, "{volume}");
        }
        let mut b = Bass::default();
        assert!((0..1000).all(|i| b.next([i as f32 * 1e-3, -0.7], 1.0, RATE) == [i as f32 * 1e-3, -0.7]));
    }

    #[test]
    fn what_only_begins_is_no_trouble() {
        const RATE: u32 = 1000;
        let mut q = Queue { volume: 1.0, volume_now: 1.0, back: 1.0, ..Queue::default() };
        let mut at = 0;
        // As much as it needs to go on, all of which is heard, and then nothing for a while.
        let mut runs_out = |q: &mut Queue, blocks: usize| {
            for _ in 0..blocks {
                q.add(Ready { block: Block { frames: vec![[0.5; 2]; 100], voices: vec![Vec::new()], ..Block::default() }, start: at, faster: 1.0, follows: false }, 200.0);
                at += 100;
            }
            for _ in 0..blocks * 100 + 50 {
                q.next(RATE);
            }
            q.heard.drops
        };
        // One stop at the beginning is forgiven, a second is not.
        assert_eq!([runs_out(&mut q, 10), runs_out(&mut q, 10), runs_out(&mut q, 10)], [0, 1, 2]);
        // After a jump or a change it begins anew. The sound card may come too late then, too.
        q.begins_anew();
        q.came_late();
        assert_eq!((runs_out(&mut q, 10), q.heard.stops, q.heard.dry), (2, 4, 1));
        // Once it had all it wanted, each of the two counts.
        q.begins_anew();
        q.settled = true;
        q.came_late();
        assert_eq!(runs_out(&mut q, 10), 4);
        // So it does when it has gone on for a while, though there was never much to spare.
        q.begins_anew();
        assert_eq!(runs_out(&mut q, (SETTLES * 10.0) as usize + 10), 5);
    }

    #[test]
    fn it_waits_for_enough_when_the_sound_runs_out() {
        const RATE: u32 = 1000;
        let block = |start: usize| Ready { block: Block { frames: vec![[0.5; 2]; 100], voices: vec![Vec::new()], ..Block::default() }, start, faster: 1.0, follows: false };
        let mut q = Queue { volume: 1.0, volume_now: 1.0, back: 1.0, ..Queue::default() };
        let play = |q: &mut Queue, n: usize| (0..n).map(|_| q.next(RATE)[0]).collect::<Vec<f32>>();
        // Before a song begins it waits too, but that is no stop.
        q.add(block(0), 200.0);
        assert_eq!((q.heard.waiting, play(&mut q, 10)), (Some(0.5), vec![0.0; 10]));
        q.add(block(100), 200.0);
        assert_eq!((q.heard.waiting, q.heard.stops), (None, 0));
        assert_eq!(play(&mut q, 200), [0.5; 200]);
        // It fades away and comes back without a jump, and not before there is enough.
        let mut at = 200;
        for (stop, blocks) in [4, 10, 10].into_iter().enumerate() {
            let mut heard = play(&mut q, 300);
            assert_eq!((q.heard.waiting, q.heard.stops), (Some(0.0), stop as u32 + 1));
            assert!(heard[299].abs() < 0.01);
            for n in 1..=blocks {
                q.add(block(at), 200.0);
                at += 100;
                assert_eq!(q.heard.waiting, (n < blocks).then_some(n as f32 / blocks as f32));
                heard.extend(play(&mut q, usize::from(n < blocks) * 5));
            }
            heard.extend(play(&mut q, blocks * 100));
            assert!(heard.windows(2).all(|w| (w[1] - w[0]).abs() < 0.011), "a jump");
            assert_eq!(heard.last(), Some(&0.5));
        }
        // What is left at the end is played, however little.
        play(&mut q, 10);
        q.add(block(at), 200.0);
        q.ended = true;
        let last = play(&mut q, 101);
        assert!(last[99] > 0.15 && last[100] == 0.0);
        assert_eq!((q.heard.waiting, q.heard.finished), (None, true));
    }

    #[test]
    fn it_follows_when_the_system_sends_its_sound_elsewhere() {
        let looks = |all: &[Option<bool>], leave: bool| {
            let queue: Shared = Arc::default();
            let mut left = all.iter();
            follow(&queue, Duration::ZERO, || {
                let look = left.next().copied();
                // Whoever finds nothing more to see has been closed.
                lock(&queue).leaving = leave && left.len() == 0;
                look.expect("it looks for too long")
            });
            (lock(&queue).moved, left.len())
        };
        let (here, there, nowhere) = (Some(false), Some(true), None);
        assert_eq!(looks(&[here, here, there, there, here], false), (true, 1));
        // Only on its way, or gone for a moment.
        assert_eq!(looks(&[there, here, there, nowhere, there, here], true), (false, 0));
        let queue: Shared = Arc::default();
        lock(&queue).lost = true;
        follow(&queue, Duration::ZERO, || panic!("nobody needs to know any more"));
        assert!(!lock(&queue).moved);
    }

    /// With two real sound cards, and silent. Not for every computer, so it has to be asked for.
    #[test]
    #[ignore = "needs two sound outputs"]
    #[cfg(windows)]
    fn it_follows_a_real_sound_card() {
        let host = cpal::default_host();
        let usual = host.default_output_device().expect("a sound output");
        // Opening the telephone side of a headset would spoil what somebody hears in it.
        let music = |d: &cpal::Device| d.default_output_config().is_ok_and(|c| c.sample_rate().0 >= FULL_RATE && c.channels() > 1);
        let other = host.output_devices().unwrap().find(|d| !same(d, &usual) && music(d)).expect("another sound output");
        println!("{} rather than {}", other.name().unwrap(), usual.name().unwrap());
        let begun = Instant::now();
        assert!(host.default_output_device().is_some_and(|d| same(&d, &usual)));
        println!("a look takes {:?}", begun.elapsed());
        let (stays, moves) = (Live::on(usual).unwrap(), Live::on(other).unwrap());
        std::thread::sleep(LOOK * (AGREE + 2));
        assert!((stays.moved(), stays.lost(), moves.moved(), moves.lost()) == (false, false, true, false));
    }

    /// Not for every computer either, and it wants half of the processor for 20 seconds. Another song may be named by
    /// SONG, and by CROWD how many others want that half.
    #[test]
    #[ignore = "needs a sound output, and disturbs what else is going on"]
    #[cfg(windows)]
    fn a_busy_computer_is_no_reason_to_stutter() {
        unsafe extern "system" {
            fn GetCurrentProcess() -> *mut std::ffi::c_void;
            fn SetProcessAffinityMask(process: *mut std::ffi::c_void, mask: usize) -> i32;
        }
        let cores = std::thread::available_parallelism().unwrap().get();
        // SAFETY: this only says where this program itself may run.
        assert!(unsafe { SetProcessAffinityMask(GetCurrentProcess(), ((1 << cores) - 1) ^ ((1 << (cores / 2)) - 1)) } != 0);
        let song = std::env::var("SONG").map_or_else(|_| Song::load(include_bytes!("../testdata/demo.s3m")).unwrap(), |p| Song::open(p.as_ref()).unwrap());
        let crowd = std::env::var("CROWD").map_or(cores, |n| n.parse().unwrap());
        // The window does this before it plays a song.
        let (_, about) = crate::engine::measure(&song, 0);
        let live = Live::new().unwrap();
        live.volume(0.0);
        live.play(Order { song: Arc::new(song), mode: Mode::Enhanced, options: Options { rate: live.rate, tuned: about.tuned, ..Options::default() }, gain: about.gain }, 20.0);
        while live.state().time < 20.5 {
            std::thread::sleep(Duration::from_millis(16));
        }
        let before = live.state();
        let over = std::sync::atomic::AtomicBool::new(false);
        std::thread::scope(|t| {
            for _ in 0..crowd {
                t.spawn(|| while !over.load(std::sync::atomic::Ordering::Relaxed) { std::hint::spin_loop() });
            }
            // As the window does.
            let begun = Instant::now();
            while begun.elapsed().as_secs() < 20 {
                _ = live.take_shown();
                std::thread::sleep(Duration::from_millis(16));
            }
            over.store(true, std::sync::atomic::Ordering::Relaxed);
        });
        let heard = live.state();
        println!("{:.1} s played, {} ms without sound, {} times too late", heard.time - before.time, (heard.gaps - before.gaps) * 1000 / live.rate, heard.dry - before.dry);
        assert_eq!((heard.gaps, heard.dry), (before.gaps, before.dry));
    }

    /// With this gain the best quality takes longer than the song, by a clock of our own: a busy computer would spoil a real one.
    pub const SLOW: f32 = 1.3;
    /// With this one the usual quality does, but only until ten seconds in.
    const BUSY: f32 = 1.31;
    /// And with this one there is time enough, but the computer stops for a moment now and then, each time for longer.
    const JERKY: f32 = 1.32;
    /// Here there is time enough for one song, but not for two.
    const HALF: f32 = 1.33;

    /// How long a second of sound takes, by quality and by where in the song it is.
    pub fn takes(gain: f32) -> Option<fn(Quality, f64) -> f64> {
        match gain {
            SLOW => Some(|q, _| match q { Quality::Light => 0.2, Quality::Live => 0.4, _ => 1.25 }),
            BUSY => Some(|q, at| if at > 10.0 { 0.15 } else if q == Quality::Light { 0.6 } else { 1.25 }),
            HALF => Some(|_, _| 0.7),
            JERKY => Some(|_, at| {
                // Only one block begins in so short a time, for this song's last 0.017 seconds.
                let stop = |from: f64, long: f64| if at >= from && at < from + 0.0165 { long / 0.0165 } else { 0.0 };
                0.2 + stop(5.0, 0.8) + stop(12.0, 1.8) + stop(20.0, 3.5)
            }),
            _ => None,
        }
    }

    thread_local!(static CARD: std::cell::RefCell<Option<(Shared, usize)>> = const { std::cell::RefCell::new(None) });

    /// So much time goes by while sound is being made, and the sound card plays on.
    pub fn pass(seconds: f64) {
        CARD.with_borrow(|card| {
            let (queue, id) = card.as_ref().unwrap();
            let mut q = lock(queue);
            for n in 0..(seconds * 48_000.0) as usize {
                // This time is not the real one. Whoever makes the song that is heard may not have had its turn yet on a busy computer,
                // and gets it first if it has something to do.
                let begun = Instant::now();
                while n % 480 == 0 && q.main != *id && q.started && !q.ended && !q.waits && q.frames - q.at < 28_800 && begun.elapsed().as_secs() < 5 {
                    q = queue.1.wait_timeout(q, Duration::from_millis(1)).unwrap().0;
                }
                q.next(48_000);
            }
        });
    }

    pub fn listen(queue: &Shared, id: usize) {
        CARD.set(Some((queue.clone(), id)));
    }

    /// A player with a sound card of our own, which plays when `next` is called.
    fn quiet_live() -> Live {
        let queue: Shared = Arc::new((Mutex::new(Queue { volume: 1.0, volume_now: 1.0, ..Queue::default() }), Condvar::new()));
        Live { rate: 48_000, worn: None, commands: workers(48_000, &queue), queue, stream: None }
    }

    /// Plays so many frames, and waits for a busy computer when there are too few.
    fn hear(live: &Live, frames: usize) -> Vec<[f32; 2]> {
        let (begun, mut heard) = (Instant::now(), Vec::new());
        while heard.len() < frames {
            assert!(begun.elapsed().as_secs() < 60, "{:?}", live.state());
            let mut q = lock(&live.queue);
            if q.started && (q.frames - q.at > 4800 || q.ended) {
                heard.extend((0..480).map(|_| q.next(48_000)));
            }
            drop(q);
            live.queue.1.notify_all();
            std::thread::sleep(Duration::from_millis(1));
        }
        heard
    }

    fn until(live: &Live, what: fn(&Live) -> bool) {
        let begun = Instant::now();
        while !what(live) {
            assert!(begun.elapsed().as_secs() < 60, "{:?}", live.state());
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn two_sounds_beside_each_other_change_places_at_once() {
        const RATE: usize = 48_000;
        let song = Arc::new(Song::load(include_bytes!("../testdata/demo8.aon")).unwrap());
        let order = |mode| Order { song: song.clone(), mode, options: Options::default(), gain: 1.4 };
        let alone = |mode| {
            let (order, mut all) = (order(mode), Vec::new());
            let mut maker = Maker::new(&order, RATE as u32, 0.0);
            while all.len() < RATE * 5 {
                all.extend(maker.next().unwrap().block.frames);
            }
            all
        };
        let [a, b] = [Mode::Clean, Mode::Original].map(alone);
        let live = quiet_live();
        assert!(!live.swap());
        live.play(order(Mode::Clean), 0.0);
        live.beside(Some(order(Mode::Original)));
        let mut heard = hear(&live, 480);
        until(&live, |l| l.state().beside == Beside::Ready);
        heard.extend(hear(&live, RATE - 480));
        // To the other and back, and that a few times. Nobody has to wait for anything.
        let mut turns = Vec::new();
        for frames in [RATE, RATE / 2, RATE / 2, 1920, 1920, RATE] {
            // This one is as slow as our card, for the computer may be busy.
            until(&live, |l| { let mut q = lock(&l.queue); q.trim(); q.other.frames > TURN * 4 });
            assert!(live.swap(), "{:?}", live.state());
            turns.push(heard.len());
            heard.extend(hear(&live, frames));
        }
        assert_eq!((live.state().gaps, live.state().beside), (0, Beside::Ready));
        turns.push(heard.len());
        // Each is what it would have been alone, but for the turns.
        for (n, w) in turns.windows(2).enumerate() {
            let own = if n % 2 == 0 { &b } else { &a };
            // The one that began on the way does not have the very same echoes.
            let near = if n % 2 == 0 { 0.02 } else { 1e-6 };
            // Before the song there are 200 frames for the end of the last one.
            let most = (w[0] + TURN..w[1]).map(|i| (heard[i][0] - own[i - 200][0]).abs()).fold(0.0, f32::max);
            assert!(most < near, "turn {n}: {most}");
        }
        let jump = |x: &[[f32; 2]]| x.windows(2).map(|w| (w[1][0] - w[0][0]).abs()).fold(0.0, f32::max);
        assert!(jump(&heard) <= jump(&a[..heard.len()]).max(jump(&b[..heard.len()])) * 1.05);
        // What is changed now is the one that is heard; the other stays.
        live.swap();
        live.change(order(Mode::Original));
        until(&live, |l| lock(&l.queue).spliced == 8);
        hear(&live, 4800);
        until(&live, |l| l.swap());
        // Another song, or another place, begins with one.
        live.play(order(Mode::Clean), 0.0);
        assert_eq!((live.state().beside, live.swap()), (Beside::Off, false));
        let again = hear(&live, 960);
        assert!((200..960).all(|i| (again[i][0] - a[i - 200][0]).abs() < 1e-6));
        live.beside(Some(order(Mode::Original)));
        until(&live, |l| l.state().beside == Beside::Ready);
        live.beside(None);
        assert_eq!((live.state().beside, live.swap()), (Beside::Off, false));
        hear(&live, RATE);
        assert_eq!(live.state().gaps, 0);
    }

    /// Two songs, and what each of them is alone. The second begins loud.
    fn two_songs(gain: f32, seconds: usize) -> ([Order; 2], [Vec<[f32; 2]>; 2]) {
        let songs: [&[u8]; 2] = [include_bytes!("../testdata/demo8.aon"), include_bytes!("../testdata/demo.s3m")];
        let orders = songs.map(|b| Order { song: Arc::new(Song::load(b).unwrap()), mode: Mode::Clean, options: Options::default(), gain });
        let alone = [0, 1].map(|i| {
            let (mut all, mut maker) = (Vec::new(), Maker::new(&orders[i], 48_000, 0.0));
            while all.len() < 48_000 * seconds {
                all.extend(maker.next().unwrap().block.frames);
            }
            all
        });
        (orders, alone)
    }

    fn jump(x: &[[f32; 2]]) -> f32 {
        x.windows(2).map(|w| (w[1][0] - w[0][0]).abs()).fold(0.0, f32::max)
    }

    #[test]
    fn a_song_comes_in_over_the_end_of_the_one_before() {
        const RATE: usize = 48_000;
        let ([a, b], [x, y]) = two_songs(0.4, 9);
        let live = quiet_live();
        live.play(a.clone(), 0.0);
        let mut heard = hear(&live, RATE);
        live.follow(b.clone(), 5.0, 2.0);
        assert_eq!(live.state().next, Beside::Coming);
        until(&live, |l| l.state().next == Beside::Ready);
        while live.state().followed == 0 {
            heard.extend(hear(&live, 480));
        }
        assert_eq!((live.state().next, live.state().gaps), (Beside::Off, 0));
        let long = lock(&live.queue).tail.long;
        // It takes the block that begins at the right time or just after, and until where the song ends.
        assert!((RATE * 2 - RATE / 20..=RATE * 2).contains(&long), "{long}");
        let first = (5.0 * RATE as f64 / a.song.faster(a.mode)) as usize - long;
        heard.extend(hear(&live, RATE * 6));
        let late = Limiter::new(RATE as f64, 0.95).delay();
        // Before the song there are 200 frames for the end of the last one.
        let near = |i: usize, want: [f32; 2]| (0..2).all(|s| (heard[200 + i][s] - want[s]).abs() < 1e-5);
        assert!((0..first).all(|i| near(i, x[i])), "not the first song");
        for i in 0..RATE * 6 {
            let (new, gone) = ((i as f32 + 0.5) / long as f32 * std::f32::consts::FRAC_PI_2).sin_cos();
            let want = if i < long { [0, 1].map(|s| x[first + i][s] * gone + y[late + i][s] * new) } else { y[late + i] };
            assert!(near(first + i, want), "{i} of {long}: {:?} and not {want:?}", heard[200 + first + i]);
        }
        let time = (heard.len() - 200 - first) as f64 / RATE as f64 * b.song.faster(b.mode);
        assert!((live.state().time - time).abs() < 0.01, "{} and not {time}", live.state().time);
        assert_eq!((live.state().gaps, live.state().followed, live.state().finished), (0, 1, false));
        // What is left of the first one is let go.
        until(&live, |l| { hear(l, 480); lock(&l.queue).tail.order.is_none() });
    }

    #[test]
    fn two_songs_at_once_take_no_more_time_than_there_is() {
        let ([a, b], _) = two_songs(HALF, 0);
        let live = quiet_live();
        live.play(a, 0.0);
        // Eight seconds of both are more than there is time for in eight seconds, so most of it has to be there before.
        let (begun, mut cut) = (Instant::now(), false);
        while live.state().followed == 0 || live.state().time < 12.0 {
            assert!(begun.elapsed().as_secs() < 60, "{:?}", live.state());
            if live.state().next == Beside::Off && live.state().followed == 0 && lock(&live.queue).started {
                live.follow(b.clone(), 38.0, 8.0);
            }
            // As in `by_the_clock`, time goes by here only while there is nothing to do.
            let mut q = lock(&live.queue);
            if std::mem::take(&mut q.resting) {
                (0..960).for_each(|_| _ = q.next(48_000));
            }
            // Before there is a gap, the one that ends is broken off.
            cut |= q.tail.whole && q.tail.frames.len() < q.tail.long;
            drop(q);
            live.queue.1.notify_all();
            std::thread::sleep(Duration::from_micros(500));
        }
        assert_eq!((cut, live.state().gaps, live.state().stops, live.state().eased), (false, 0, 0, None));
    }

    /// A tone as a WAV file, and nothing before or after it.
    fn tone(gain: f32, seconds: f64) -> Order {
        let n = (seconds * 48_000.0) as u32;
        let mut w = [b"RIFF", &(n * 2 + 36).to_le_bytes()[..], b"WAVEfmt \x10\0\0\0\x01\0\x01\0", &48_000u32.to_le_bytes(), &96_000u32.to_le_bytes(), b"\x02\0\x10\0data", &(n * 2).to_le_bytes()].concat();
        w.extend((0..n).flat_map(|i| (((f64::from(i) * 0.05).sin() * 9000.0) as i16).to_le_bytes()));
        Order { song: Arc::new(Song::load(&w).unwrap()), mode: Mode::Original, options: Options::default(), gain }
    }

    /// Of the next song there has to be something left when the one before is gone.
    #[test]
    fn a_short_song_comes_in_over_less() {
        const RATE: usize = 48_000;
        let ([a, _], _) = two_songs(0.4, 0);
        let live = quiet_live();
        live.play(a, 0.0);
        hear(&live, 4800);
        live.follow(tone(0.4, 3.0), 8.0, 5.0);
        until(&live, |l| lock(&l.queue).follow.as_ref().is_some_and(|f| f.seconds < 2.0));
        let mut long = 0;
        while !live.state().finished {
            hear(&live, 480);
            long = long.max(lock(&live.queue).tail.long);
        }
        assert_eq!((live.state().followed, live.state().gaps), (1, 0));
        assert!((RATE..RATE * 2).contains(&long), "{long}");
    }

    #[test]
    fn two_loud_songs_together_are_not_too_loud() {
        let ([a, b], _) = two_songs(3.0, 0);
        let live = quiet_live();
        live.play(a, 0.0);
        hear(&live, 4800);
        live.follow(b, 4.0, 3.0);
        let heard = hear(&live, 48_000 * 6);
        let most = heard.iter().flatten().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!((0.8..0.96).contains(&most), "{most}");
        assert_eq!((live.state().followed, live.state().gaps), (1, 0));
    }

    /// Whatever somebody does before the next song is heard, or while both are, the right one goes on, without a gap or a click.
    #[test]
    fn whatever_is_pressed_while_one_song_turns_into_the_next() {
        const RATE: usize = 48_000;
        let ([a, b], [x, y]) = two_songs(0.4, 9);
        let other = |o: &Order| Order { mode: Mode::Original, ..o.clone() };
        let most = jump(&x).max(jump(&y)) * 1.6;
        let begin = || {
            let live = quiet_live();
            live.play(a.clone(), 0.0);
            hear(&live, 4800);
            live.follow(b.clone(), 5.0, 2.0);
            until(&live, |l| l.state().next == Beside::Ready);
            live
        };
        let press: [(&str, &dyn Fn(&Live, &Order)); 5] = [
            ("change", &|l, o| l.change(other(o))),
            ("go over", &|l, o| l.go_over(other(o))),
            ("beside", &|l, o| l.beside(Some(other(o)))),
            ("stay", &|l, _| l.stay()),
            ("nothing", &|l, _| l.pause(false)),
        ];
        for (name, press) in press {
            // While it is only ready, when it has been made but is not heard, and when both are heard.
            for stage in 0..3 {
                let live = begin();
                let mut heard = Vec::new();
                let begun = Instant::now();
                while match stage { 0 => false, 1 => !lock(&live.queue).unheard(), _ => live.state().followed == 0 } {
                    assert!(begun.elapsed().as_secs() < 60, "{name} {stage}: {:?}", live.state());
                    heard.extend(hear(&live, 480));
                }
                if stage == 2 {
                    heard.extend(hear(&live, 9600));
                }
                let now = if stage == 2 { &b } else { &a };
                let time = live.state().time;
                press(&live, now);
                heard.extend(hear(&live, RATE));
                let state = live.state();
                let goes_on = name == "nothing";
                assert_eq!((state.gaps, state.followed), (0, u32::from(stage == 2 || goes_on && state.followed == 1)), "{name} {stage}");
                if stage == 2 || !goes_on {
                    assert!((state.time - time - 1.0).abs() < 0.05, "{name} {stage}: from {time} to {}", state.time);
                }
                if stage < 2 && !goes_on {
                    // It can be asked for again, unless the other worker is busy with something else.
                    assert_eq!(state.next, Beside::Off, "{name} {stage}");
                    live.beside(None);
                    until(&live, |l| lock(&l.queue).over.is_none() || { hear(l, 480); false });
                    live.follow(b.clone(), 6.5, 1.0);
                    let begun = Instant::now();
                    while live.state().followed == 0 {
                        assert!(begun.elapsed().as_secs() < 60, "{name} {stage}: {:?}", live.state());
                        heard.extend(hear(&live, 480));
                    }
                }
                heard.extend(hear(&live, RATE));
                assert_eq!(live.state().gaps, 0, "{name} {stage}");
                assert!(jump(&heard) < most, "{name} {stage}: {} and not {most}", jump(&heard));
            }
        }
        // An order that comes too late, for the song that is not heard any more, changes nothing.
        let live = begin();
        while live.state().followed == 0 {
            hear(&live, 480);
        }
        live.change(other(&a));
        live.beside(Some(other(&a)));
        hear(&live, RATE);
        assert_eq!((live.state().beside, lock(&live.queue).spliced), (Beside::Off, 0));
        // Another place begins with that song alone.
        live.play(b.clone(), 1.0);
        assert_eq!(live.state().followed, 0);
        let again = hear(&live, 9600);
        assert!((0..9400).all(|i| again[200 + i][0].abs() < 1.0) && live.state().time > 1.0);
    }

    #[test]
    fn a_song_that_nothing_can_follow_ends_as_ever() {
        let ([a, b], _) = two_songs(0.4, 0);
        let end = |next: Option<(Order, f64)>| {
            let live = quiet_live();
            live.play(Order { options: Options { max_seconds: 3.0, ..a.options }, ..a.clone() }, 0.0);
            let mut heard = hear(&live, 4800);
            if let Some((next, end)) = next {
                live.follow(next, end, 2.0);
            }
            while !live.state().finished {
                heard.extend(hear(&live, 480));
            }
            until(&live, |l| l.state().next != Beside::Coming && l.state().next != Beside::Ready);
            assert_eq!(live.state().gaps, 0);
            (heard, live.state().next, live.state().followed)
        };
        let alone = end(None).0;
        // One that breaks, one that is too much for the computer, one for which it is too late already, and one that is nothing.
        let best = Options { quality: Quality::Best, ..b.options };
        for (n, (next, at, told)) in [(Order { gain: 0.0, ..b.clone() }, 5.0, Beside::TooMuch), (Order { gain: SLOW, options: best, ..b.clone() }, 5.0, Beside::TooMuch), (b.clone(), 0.2, Beside::TooMuch), (tone(0.4, 0.3), 5.0, Beside::TooMuch)].into_iter().enumerate() {
            let (heard, next, followed) = end(Some((next, at)));
            assert_eq!((next, followed), (told, 0), "{n}");
            // With the one that is too much, our card plays on while it is made, and not all of that gets here.
            assert!(n == 1 || heard == alone, "{n}: the song itself is another");
        }
    }

    /// Lets each of the songs in the file SONGS come in over the one before it, at the pace of a sound card and with everything on, and
    /// tells how that went. FADE is for how many seconds, BEST for the best quality, and with ALONE each plays without the next one, to
    /// see what is not the fault of that. Several at once make the computer busy.
    #[test]
    #[ignore = "needs songs"]
    fn how_songs_turn_into_each_other() {
        let list = std::fs::read_to_string(std::env::var("SONGS").unwrap()).unwrap();
        let fade: f64 = std::env::var("FADE").map_or(4.0, |f| f.parse().unwrap());
        let quality = if std::env::var("BEST").is_ok() { Quality::Best } else { Quality::Live };
        let live = quiet_live();
        let mut before = false;
        for path in list.lines().filter(|l| !l.is_empty()) {
            let Ok(song) = Song::open(path.as_ref()) else { continue };
            let song = Arc::new(song);
            let a = crate::engine::analyse(&song, 0);
            let order = Order { song, mode: Mode::Enhanced, gain: a.gain, options: Options { rebuilt: true, voices: true, tone: a.tone, edge: a.edge, chairs: a.chairs, struck: a.struck, usual: a.usual, movement: true, variation: true, placed: true, ringing: true, full_tails: true, clean_loops: true, flowing_loops: true, less_hiss: true, quality, ..Options::default() } };
            let alone = std::env::var("ALONE").is_ok();
            if alone || !std::mem::replace(&mut before, true) {
                live.play(order.clone(), 0.0);
                until(&live, |l| lock(&l.queue).started);
                if !alone {
                    continue;
                }
            }
            // As if the song before ended eight seconds from now.
            let (was, end) = (live.state(), live.state().time + 6.0 + fade);
            if !alone {
                live.follow(order, end, fade);
            }
            let (mut silent, mut gaps) = (Vec::new(), was.gaps);
            let (begun, mut played, mut ready, mut most, mut least, mut last, mut leap) = (Instant::now(), 0usize, 0.0, 0.0f32, f64::MAX, [0.0; 2], 0.0f32);
            while begun.elapsed().as_secs_f64() < if alone { 20.0 } else { 8.0 + fade } {
                std::thread::sleep(Duration::from_millis(5));
                let s = live.state();
                if s.gaps > gaps && silent.len() < 5 {
                    silent.push(format!("{:.1} s{}", begun.elapsed().as_secs_f64(), if s.followed > was.followed { " (new)" } else { "" }));
                }
                gaps = s.gaps;
                if s.next == Beside::Ready && ready == 0.0 {
                    ready = begun.elapsed().as_secs_f64();
                }
                while played < (begun.elapsed().as_secs_f64() * 48_000.0) as usize {
                    let mut q = lock(&live.queue);
                    let f = q.next(48_000);
                    least = least.min(q.frames.saturating_sub(q.at) as f64 / 48_000.0);
                    drop(q);
                    (most, leap) = (most.max(f[0].abs()).max(f[1].abs()), leap.max((f[0] - last[0]).abs()));
                    (last, played) = (f, played + 1);
                }
                live.queue.1.notify_all();
            }
            let s = live.state();
            let name = path.rsplit(['/', '\\']).next().unwrap_or_default();
            println!("{}{:?} at {:.1} s, {} stops, ready after {ready:.2} s, over {:.2} s, at least {least:.2} s ahead, {} gaps {silent:?}, peak {most:.2}, leap {leap:.2}, eased {}, {name}", if s.gaps > was.gaps || s.followed == was.followed && !alone { "!! " } else { "" }, s.next, s.time, s.stops, lock(&live.queue).tail.long as f64 / 48_000.0, s.gaps - was.gaps, s.eased.is_some());
            if s.followed == was.followed {
                before = false;
            }
        }
    }

    /// Goes from one sound to the other again and again in SONG as the window does, at the pace of a sound card, and tells when nothing is
    /// heard. SOLO is one voice alone. Several at once make the computer busy.
    #[test]
    #[ignore = "needs a song"]
    fn a_song_goes_on_while_somebody_compares() {
        let song = Arc::new(Song::load(&std::fs::read(std::env::var("SONG").unwrap()).unwrap()).unwrap());
        let a = crate::engine::analyse(&song, 0);
        let number = |name: &str, usual: f64| std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(usual);
        let mut heard = Options::default().heard;
        if let Some(v) = std::env::var("SOLO").ok().and_then(|v| v.parse::<usize>().ok()) {
            heard = crate::Audible::only(|i| i + 1 == v);
        }
        let order = |rebuilt: bool| Order { song: song.clone(), mode: Mode::Enhanced, gain: a.gain, options: Options { heard, rebuilt, voices: rebuilt, tone: a.tone, edge: a.edge, chairs: a.chairs, struck: a.struck, usual: a.usual, movement: true, variation: true, placed: true, ringing: true, full_tails: true, clean_loops: true, flowing_loops: true, less_hiss: true, ..Options::default() } };
        let live = quiet_live();
        live.play(order(true), number("FROM", 0.0));
        let (begun, mut now, mut turn, mut swaps, mut played) = (Instant::now(), true, false, 0, 0usize);
        let (mut sum, mut quiet, mut bad) = (0.0f32, 0, 0);
        while begun.elapsed().as_secs_f64() < number("LONG", 50.0) {
            std::thread::sleep(Duration::from_millis(5));
            while played < (begun.elapsed().as_secs_f64() * 48_000.0) as usize {
                let f = lock(&live.queue).next(48_000);
                played += 1;
                bad += usize::from(!f[0].is_finite());
                sum += f[0] * f[0] + f[1] * f[1];
                if played % 24_000 == 0 {
                    quiet = if sum < 1e-3 { quiet + 1 } else { 0 };
                    let q = lock(&live.queue);
                    println!("{:5.1} s: at {:6.2}, swaps {swaps}, main {}, loud {:.4}{}, bad {bad}, frames {} other {} ended {}, gaps {} beside {:?} eased {} failed {} waiting {:?} lead {:.2} started {} short {:?}", played as f64 / 48_000.0, q.heard.time, q.main, (sum / 48_000.0).sqrt(), if quiet > 2 && q.frames > 9600 { " STUCK" } else if quiet > 2 { " QUIET" } else { "" }, q.frames, q.other.frames, q.ended, q.heard.gaps, q.heard.beside, q.heard.eased.is_some(), q.heard.failed, q.heard.waiting, q.lead, q.started, q.short);
                    sum = 0.0;
                    let q_time = q.heard.time;
                    drop(q);
                    if played % 72_000 == 0 && played >= 96_000 {
                        turn = true;
                        if swaps == 0 { live.beside(Some(order(!now))); }
                        // Now and then somebody jumps, too.
                        if swaps % 4 == 3 {
                            live.play(order(now), q_time + 5.0);
                            live.beside(Some(order(!now)));
                        }
                    }
                }
            }
            live.queue.1.notify_all();
            if turn {
                let (done, s) = (live.swap(), live.state());
                if !done && matches!(s.beside, Beside::Coming | Beside::Ready) && !s.finished { continue; }
                (turn, now, swaps) = (false, !now, swaps + 1);
                if !done { live.go_over(order(now)); }
            }
        }
    }

    /// The window lets its pictures stand still when there is little of it. While a song begins, ends or rests there is little too, and
    /// that is no trouble.
    #[test]
    fn the_supply_is_told_only_where_it_means_something() {
        const RATE: u32 = 48_000;
        let block = |start: usize| Ready { block: Block { frames: vec![[0.5; 2]; 4800], voices: vec![Vec::new()], ..Block::default() }, start, faster: 1.0, follows: false };
        let mut q = Queue { volume: 1.0, ..Queue::default() };
        (0..12).for_each(|i| {
            q.add(block(i * 4800), 9600.0);
            q.reaches(3.0, RATE);
        });
        assert_eq!(q.supply(RATE), None, "it only begins");
        q.settled = true;
        // Best live wants more, but nothing is wrong while it is on its way there.
        assert!((q.supply(RATE).unwrap() - 1.0).abs() < 1e-3);
        (0..28_800).for_each(|_| _ = q.next(RATE));
        assert!((q.supply(RATE).unwrap() - 0.5).abs() < 1e-3);
        for (ended, paused) in [(true, false), (false, true)] {
            (q.ended, q.paused) = (ended, paused);
            assert_eq!(q.supply(RATE), None);
        }
        (q.ended, q.paused) = (false, false);
        // It runs out, and what comes then is not heard before there is enough.
        (0..30_000).for_each(|_| _ = q.next(RATE));
        q.add(block(12 * 4800), 9600.0);
        assert_eq!(q.supply(RATE), Some(0.0));
        q.begins_anew();
        assert_eq!(q.supply(RATE), None);
        // It runs out before it is on its way, for its samples are not ready yet. That does not tell that the computer is busy.
        (q.started, q.short) = (true, None);
        (0..10_000).for_each(|_| _ = q.next(RATE));
        assert_eq!((q.heard.waiting, q.supply(RATE)), (Some(0.0), None));
        let goes_on = |q: &mut Queue, from: usize, blocks: usize| {
            q.short = None;
            (from..from + blocks).for_each(|i| q.add(block(i * 4800), 9600.0));
            q.reaches(1.2, RATE);
        };
        goes_on(&mut q, 13, 12);
        assert_eq!(q.supply(RATE), None);
        // It does when that happens once more, and it is told how much there is when some seconds went well.
        (0..60_000).for_each(|_| _ = q.next(RATE));
        assert_eq!(q.supply(RATE), Some(0.0));
        q.begins_anew();
        q.short = None;
        (0..10).for_each(|_| _ = q.next(RATE));
        goes_on(&mut q, 25, 40);
        (0..(SETTLES * f64::from(RATE)) as usize + 10).for_each(|_| _ = q.next(RATE));
        assert!(q.supply(RATE).is_some_and(|s| s > 0.5));
    }

    /// Whoever turns to the sound beside this one before the song has begun hears that one begin. It lay there, and nobody let it begin.
    #[test]
    fn a_song_begins_in_the_other_sound_too() {
        let block = |start: usize| Ready { block: Block { frames: vec![[0.5; 2]; 1200], voices: vec![Vec::new()], ..Block::default() }, start, faster: 1.0, follows: false };
        for over in [false, true] {
            let mut q = Queue { volume: 1.0, volume_now: 1.0, back: 1.0, ..Queue::default() };
            q.other = Other { frames: 6000, ready: (0..5).map(|i| block(i * 1200)).collect(), ..Other::default() };
            if over {
                q.over = Some(Order { song: Arc::new(Song::load(include_bytes!("../testdata/demo8.aon")).unwrap()), mode: Mode::Clean, options: Options::default(), gain: 1.0 });
                q.arrive(4800.0);
            } else {
                q.heard.beside = Beside::Ready;
                assert!(q.swap());
            }
            let heard: Vec<f32> = (0..4800).map(|_| q.next(48_000)[0]).collect();
            assert!(heard[4000..].iter().all(|v| *v > 0.4), "{over}: {:?}", q.heard);
        }
    }

    /// Whatever is pressed, and however soon after the last, the sound goes on.
    #[test]
    fn whatever_is_pressed_the_sound_goes_on() {
        let song = Arc::new(Song::load(include_bytes!("../testdata/demo8.aon")).unwrap());
        let live = quiet_live();
        let mut chance = 1u32;
        let mut any = |n: u32| {
            chance = chance.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (chance >> 16) % n
        };
        let order = |mode: u32| Order { song: song.clone(), mode: Mode::ALL[mode as usize % 3], options: Options { loops: 1000, ..Options::default() }, gain: 1.4 };
        live.play(order(0), 0.0);
        let mut pressed = Vec::new();
        for _ in 0..400 {
            let (what, which) = (any(8), any(3));
            pressed.push((what, which));
            match what {
                0 => {
                    live.play(order(which), f64::from(which));
                    live.beside(Some(order(which + 1)));
                }
                1 => live.beside(Some(order(which))),
                2 => live.beside(None),
                3 => live.change(order(which)),
                4 => live.go_over(order(which)),
                _ => _ = live.swap(),
            }
            // Often the next comes before anything is heard.
            std::thread::sleep(Duration::from_millis([0, 1, 4, 15][any(4) as usize]));
            if any(3) > 0 {
                continue;
            }
            let (begun, wanted, mut heard) = (Instant::now(), 480 * (1 + any(12) as usize), 0);
            while heard < wanted {
                let mut q = lock(&live.queue);
                assert!(begun.elapsed().as_secs() < 20, "silent after {:?}: {:?}, {} ready, begun: {}", &pressed[pressed.len().saturating_sub(12)..], q.heard, q.frames, q.started);
                if q.started && q.frames - q.at > 4800 {
                    heard += (0..480).filter(|_| { q.next(48_000); true }).count();
                }
                drop(q);
                live.queue.1.notify_all();
                std::thread::sleep(Duration::from_micros(300));
            }
        }
        assert!(!live.state().failed);
    }

    #[test]
    fn the_old_sound_goes_on_until_the_new_one_is_ready() {
        const RATE: usize = 48_000;
        let song = Arc::new(Song::load(include_bytes!("../testdata/demo8.aon")).unwrap());
        let order = |mode| Order { song: song.clone(), mode, options: Options { loops: 100, ..Options::default() }, gain: 1.4 };
        let alone = |mode| {
            let (order, mut all) = (order(mode), Vec::new());
            let mut maker = Maker::new(&order, RATE as u32, 0.0);
            while all.len() < RATE * 8 {
                all.extend(maker.next().unwrap().block.frames);
            }
            all
        };
        let [a, b] = [Mode::Clean, Mode::Original].map(alone);
        let live = quiet_live();
        live.play(order(Mode::Clean), 0.0);
        let mut heard = hear(&live, RATE);
        // One right after the other: the last one counts.
        live.go_over(order(Mode::Enhanced));
        live.go_over(order(Mode::Original));
        until(&live, |l| lock(&l.queue).spliced == 1);
        {
            let q = lock(&live.queue);
            assert!(q.frames as f64 > (ahead(Quality::Live) - 0.1) * RATE as f64 && q.over.is_none() && q.other.ready.is_empty());
        }
        let turned = heard.len();
        heard.extend(hear(&live, RATE));
        let off = |own: &[[f32; 2]], from: usize, to: usize| (from..to).map(|i| (heard[i][0] - own[i - 200][0]).abs()).fold(0.0, f32::max);
        assert!(off(&a, 200, turned) < 1e-6 && off(&b, turned + TURN, heard.len()) < 0.02);
        // Whoever compares two sounds on the way gets the changed one, and the other beside it.
        live.go_over(order(Mode::Clean));
        live.beside(Some(order(Mode::Original)));
        until(&live, |l| lock(&l.queue).spliced == 2 && l.state().beside == Beside::Ready);
        let from = heard.len();
        heard.extend(hear(&live, RATE));
        assert!((from + TURN..heard.len()).map(|i| (heard[i][0] - a[i - 200][0]).abs()).fold(0.0, f32::max) < 0.02);
        // With two of them it is a change like any other, and so is one that is not to wait.
        live.go_over(order(Mode::Original));
        until(&live, |l| lock(&l.queue).spliced == 3);
        live.beside(None);
        live.go_over(order(Mode::Clean));
        live.beside(None);
        live.change(order(Mode::Original));
        until(&live, |l| lock(&l.queue).spliced == 4);
        hear(&live, RATE);
        assert!(live.state().gaps == 0 && lock(&live.queue).over.is_none());
        // Another place in the song forgets it, and what goes wrong ends like any change that does.
        live.go_over(order(Mode::Clean));
        live.play(order(Mode::Clean), 0.0);
        hear(&live, 4800);
        assert!(lock(&live.queue).over.is_none());
        live.go_over(Order { gain: -1.0, ..order(Mode::Clean) });
        until(&live, |l| l.state().failed);
        live.play(order(Mode::Clean), 0.0);
        hear(&live, 4800);
        assert!(!live.state().failed);
    }

    #[test]
    fn what_is_too_much_beside_the_old_sound_is_made_simpler() {
        let song = Arc::new(Song::load(include_bytes!("../testdata/demo4.aon")).unwrap());
        let order = |quality, gain| Order { song: song.clone(), mode: Mode::Clean, options: Options { quality, loops: 100, ..Options::default() }, gain };
        let live = quiet_live();
        live.play(order(Quality::Live, 1.0), 0.0);
        until(&live, |l| lock(&l.queue).frames > 48_000);
        live.go_over(order(Quality::Best, SLOW));
        until(&live, |l| l.state().eased.is_some());
        hear(&live, 96_000);
        let s = live.state();
        assert!(s.eased == Some(Eased { mode: Mode::Clean, asked: Quality::Best, to: Quality::Live }) && !s.failed && s.stops == 0, "{s:?}");
    }

    /// A sound that has begun can skip ahead, and is then what it would have been.
    #[test]
    fn it_skips_ahead_on_the_way() {
        let songs: [&[u8]; 4] = [include_bytes!("../testdata/demo8.aon"), include_bytes!("../testdata/demo.it"), include_bytes!("../testdata/demo.ahx"), include_bytes!("../testdata/fm.s3m")];
        for (n, song) in songs.into_iter().enumerate() {
            let song = Arc::new(Song::load(song).unwrap());
            for mode in Mode::ALL {
                let order = Order { song: song.clone(), mode, options: Options { loops: 100, ..Options::default() }, gain: 0.5 };
                let made = |skips: bool, from: f64| {
                    let (mut maker, mut all) = (Maker::new(&order, 48_000, from), Vec::new());
                    let first = maker.next().unwrap();
                    if skips {
                        maker.player.seek(3.0 / maker.faster);
                    } else {
                        all.extend(first.block.frames);
                    }
                    let start = if from > 0.0 { maker.player.frame() - all.len() } else { 0 };
                    while all.len() + start < 6 * 48_000 {
                        all.extend(maker.next().unwrap().block.frames);
                    }
                    all.split_off(4 * 48_000 - start)
                };
                let [whole, skipped, fresh] = [(false, 0.0), (true, 1.0), (false, 3.0)].map(|(s, from)| made(s, from));
                let power = |x: &mut dyn Iterator<Item = f32>| x.map(|v| f64::from(v).powi(2)).sum::<f64>();
                // No two times are quite the same in Enhanced, wherever they begin.
                let [skipped, fresh] = [skipped, fresh].map(|x| 10.0 * (power(&mut whole.iter().zip(&x).map(|(a, b)| a[0] - b[0])) / power(&mut whole.iter().map(|a| a[0])).max(1e-9)).log10());
                println!("{n} {mode:?}: {skipped:.1} dB, and {fresh:.1} from its beginning there");
                assert!(skipped < f64::max(fresh + 3.0, -100.0), "song {n} {mode:?}: {skipped:.1} dB, {fresh:.1}");
            }
        }
    }

    /// The same for the keys of the voices, all enhancements on: SONG=file FROM=seconds BUSY=threads PRESSES=n.
    #[test]
    #[ignore]
    fn how_a_voice_alone_goes() {
        let get = |name: &str, usual: f64| std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(usual);
        let path = std::env::var("SONG").unwrap();
        let load = || Arc::new(Song::open(std::path::Path::new(&path)).unwrap());
        let (busy, presses, from) = (get("BUSY", 0.0) as usize, get("PRESSES", 1.0) as usize, get("FROM", 0.0));
        let a = crate::engine::analyse(&load(), 0);
        let on = std::sync::atomic::AtomicBool::new(true);
        std::thread::scope(|s| {
            for _ in 0..busy {
                s.spawn(|| while on.load(std::sync::atomic::Ordering::Relaxed) { std::hint::spin_loop() });
            }
            for over in [true, false] {
                let song = load();
                let first = Options { loops: 100, max_seconds: f64::MAX, tone: a.tone, chairs: a.chairs, written: a.written, struck: a.struck, usual: a.usual, level: a.level, movement: true, variation: true, placed: true, ringing: true, full_tails: true, clean_loops: true, flowing_loops: true, less_hiss: true, rebuilt: true, ..Options::default() };
                let order = |heard| Order { song: song.clone(), mode: Mode::Enhanced, options: Options { heard, ..first }, gain: a.gain };
                let live = quiet_live();
                let begun = Instant::now();
                live.play(order(crate::Audible::ALL), from);
                until(&live, |l| lock(&l.queue).frames as f64 > 1.1 * 48_000.0);
                println!("over {over}: ready to play after {:.2} s", begun.elapsed().as_secs_f64());
                let (begun, mut played, mut asked, mut told) = (Instant::now(), 0, 0, 0);
                while begun.elapsed().as_secs_f64() < 12.0 {
                    let now = begun.elapsed().as_secs_f64();
                    if asked < presses && now > 1.0 + asked as f64 * 0.4 {
                        asked += 1;
                        let heard = if asked % 2 == 1 { crate::Audible::only(|v| v == 2) } else { crate::Audible::ALL };
                        if over { live.go_over(order(heard)) } else { live.change(order(heard)) }
                        live.beside(None);
                    }
                    let mut q = lock(&live.queue);
                    while played < (now * 48_000.0) as usize {
                        q.next(48_000);
                        played += 1;
                    }
                    if now > f64::from(told) * 0.25 {
                        told += 1;
                        println!("  {now:5.2} s: song {:.2}, {:.2} s ready, other {:.2} from {:.2}, over {}, main {}, waiting {:?}, stops {}, gaps {:.2} s, eased {:?}, changes {}", q.heard.time, q.frames as f64 / 48e3, q.other.frames as f64 / 48e3, q.other.begins as f64 / 48e3, q.over.is_some(), q.main, q.heard.waiting, q.heard.stops, q.heard.gaps as f64 / 48e3, q.heard.eased.map(|e| e.to), q.spliced);
                    }
                    drop(q);
                    live.queue.1.notify_all();
                    std::thread::sleep(Duration::from_millis(5));
                }
            }
            on.store(false, std::sync::atomic::Ordering::Relaxed);
        });
    }

    /// How long a change takes, and whether the sound runs out, by a real clock: SONG=file.
    #[test]
    #[ignore]
    fn how_a_change_goes() {
        let song = Arc::new(Song::open(std::path::Path::new(&std::env::var("SONG").unwrap())).unwrap());
        for over in [false, true] {
            for (name, quality, rebuilt) in [("bass", Quality::Live, false), ("rebuilt", Quality::Live, true), ("best", Quality::Best, false), ("best, rebuilt", Quality::Best, true)] {
                // Not what was made ready for the last one.
                let song = Arc::new(Song::open(std::path::Path::new(&std::env::var("SONG").unwrap())).unwrap_or_else(|_| panic!("{}", song.name())));
                let order = |o| Order { song: song.clone(), mode: Mode::Enhanced, options: o, gain: 1.4 };
                let first = Options { loops: 100, max_seconds: f64::MAX, ..Options::default() };
                let live = quiet_live();
                live.play(order(first), 60.0);
                until(&live, |l| lock(&l.queue).frames as f64 > 1.1 * 48_000.0);
                let new = order(Options { bass: 0.9, quality, rebuilt, ..first });
                let (begun, mut played, mut asked, mut done) = (Instant::now(), 0, false, None);
                while begun.elapsed().as_secs_f64() < done.map_or(15.0, |d: f64| d + 4.0) {
                    if !asked && begun.elapsed().as_secs_f64() > 1.0 {
                        if over { live.go_over(new.clone()) } else { live.change(new.clone()) }
                        asked = true;
                    }
                    let mut q = lock(&live.queue);
                    while played < (begun.elapsed().as_secs_f64() * 48_000.0) as usize {
                        q.next(48_000);
                        played += 1;
                    }
                    if done.is_none() && q.spliced > 0 {
                        done = Some(begun.elapsed().as_secs_f64() - 1.0);
                    }
                    drop(q);
                    live.queue.1.notify_all();
                    std::thread::sleep(Duration::from_millis(5));
                }
                let s = live.state();
                println!("{} {name}: heard after {:.2} s, {:.0} ms of silence, {} stops, eased {}", if over { "over" } else { "at once" }, done.unwrap_or(f64::NAN), s.gaps as f64 / 48.0, s.stops, s.eased.is_some());
            }
        }
    }

    #[test]
    fn with_no_time_for_two_sounds_the_one_that_is_heard_goes_on() {
        let song = Arc::new(Song::load(include_bytes!("../testdata/demo4.aon")).unwrap());
        let order = |quality, gain| Order { song: song.clone(), mode: Mode::Clean, options: Options { quality, loops: 100, ..Options::default() }, gain };
        let live = quiet_live();
        live.play(order(Quality::Live, 1.0), 0.0);
        until(&live, |l| lock(&l.queue).frames > 48_000);
        live.beside(Some(order(Quality::Best, SLOW)));
        until(&live, |l| l.state().beside == Beside::TooMuch);
        let before = live.state().time;
        hear(&live, 96_000);
        let after = live.state();
        assert!(!live.swap() && after.eased.is_none() && !after.failed && after.time > before + 1.9, "{after:?}");
        // One that goes wrong is no better.
        live.beside(Some(order(Quality::Live, -1.0)));
        until(&live, |l| l.state().beside == Beside::TooMuch);
        hear(&live, 48_000);
        assert!(!live.state().failed);
    }

    #[test]
    fn what_is_too_much_for_the_computer_is_made_simpler_without_a_gap() {
        const RATE: u32 = 48_000;
        let song = Arc::new(Song::load(include_bytes!("../testdata/demo4.aon")).unwrap());
        let order = |quality| Order { song: song.clone(), mode: Mode::Clean, options: Options { quality, ..Options::default() }, gain: SLOW };
        for first in [Quality::Best, Quality::Live] {
            let queue: Shared = Arc::new((Mutex::new(Queue { volume: 1.0, volume_now: 1.0, run: 1, ..Queue::default() }), Condvar::new()));
            let (commands, receive) = channel();
            let theirs = queue.clone();
            let worker = std::thread::spawn(move || {
                listen(&theirs, 0);
                work(RATE, &receive, &theirs, 0);
            });
            commands.send(tell(What::Play(0.0), order(first), 1)).unwrap();
            // Time also goes by when there is enough to wait for, but not sooner. Otherwise it would go on while the
            // worker waits for a busy computer, and take from the lead that the program always has.
            let enough = (ahead(Quality::Live) * f64::from(RATE)) as usize;
            let begun = Instant::now();
            let mut asked = first == Quality::Best;
            while lock(&queue).heard.time < 6.0 {
                assert!(begun.elapsed().as_secs() < 100);
                if !asked && lock(&queue).heard.time > 2.0 {
                    asked = true;
                    commands.send(tell(What::Change, order(Quality::Best), 1)).unwrap();
                }
                let mut q = lock(&queue);
                if q.frames > enough {
                    (0..480).for_each(|_| _ = q.next(RATE));
                }
                drop(q);
                queue.1.notify_one();
                std::thread::sleep(Duration::from_millis(1));
            }
            let heard = lock(&queue).heard;
            assert_eq!((heard.gaps, heard.eased), (0, Some(Eased { mode: Mode::Clean, asked: Quality::Best, to: Quality::Live })), "from {first:?}");
            // Asked for less, it forgets.
            commands.send(tell(What::Change, order(Quality::Live), 1)).unwrap();
            let begun = Instant::now();
            while lock(&queue).heard.eased.is_some() {
                assert!(begun.elapsed().as_secs() < 30);
                std::thread::sleep(Duration::from_millis(5));
            }
            drop(commands);
            worker.join().unwrap();
        }
    }

    /// Plays by the clock of `takes` until `till` seconds, and tells what was heard on the way and how far ahead it was.
    fn by_the_clock(gain: f32, till: f64, firm: bool) -> (Vec<State>, f64) {
        const RATE: u32 = 48_000;
        let song = Arc::new(Song::load(include_bytes!("../testdata/demo4.aon")).unwrap());
        let options = Options { loops: 100, ..Options::default() };
        let queue: Shared = Arc::new((Mutex::new(Queue { firm, volume: 1.0, volume_now: 1.0, run: 1, ..Queue::default() }), Condvar::new()));
        let (commands, receive) = channel();
        let theirs = queue.clone();
        let worker = std::thread::spawn(move || {
            listen(&theirs, 0);
            work(RATE, &receive, &theirs, 0);
        });
        commands.send(tell(What::Play(0.0), Order { song, mode: Mode::Enhanced, options, gain }, 1)).unwrap();
        let (begun, mut all) = (Instant::now(), Vec::new());
        loop {
            assert!(begun.elapsed().as_secs() < 100);
            let mut q = lock(&queue);
            if q.heard.time >= till {
                break;
            }
            all.push(q.heard);
            // Time goes by here only while the worker has nothing to do. It has to say so itself: on a busy computer, sound
            // would be taken from it here before it ever saw that there was enough.
            if std::mem::take(&mut q.resting) {
                (0..960).for_each(|_| _ = q.next(RATE));
            }
            drop(q);
            queue.1.notify_one();
            std::thread::sleep(Duration::from_micros(500));
        }
        let lead = lock(&queue).lead;
        drop(commands);
        worker.join().unwrap();
        (all, lead)
    }

    #[test]
    fn a_busy_computer_gets_something_simpler_until_it_has_time_again() {
        let (all, _) = by_the_clock(BUSY, 40.0, false);
        assert_eq!(all.last().unwrap().gaps, 0);
        let eased = Some(Eased { mode: Mode::Enhanced, asked: Quality::Live, to: Quality::Light });
        let mut seen: Vec<_> = all.iter().map(|s| s.eased).collect();
        seen.dedup();
        assert_eq!(seen, [None, eased, None]);
        // Not before it can be done, and not much later.
        let back = all.iter().rfind(|s| s.eased.is_some()).unwrap().time;
        assert!((10.0..20.0).contains(&back), "{back}");
    }

    #[test]
    fn the_quality_stays_if_somebody_wants_it_to() {
        let (all, _) = by_the_clock(BUSY, 8.0, true);
        let last = all.last().unwrap();
        println!("{last:?}");
        assert!(all.iter().all(|s| s.eased.is_none()) && all.iter().any(|s| s.slow));
        assert!(last.stops > 0 && last.gaps > 0 && last.drops > 0);
    }

    #[test]
    fn it_looks_further_ahead_after_a_hitch() {
        let (all, lead) = by_the_clock(JERKY, 26.0, false);
        let last = all.last().unwrap();
        assert_eq!((last.gaps, last.eased), (0, None));
        assert!((4.0..=MOST).contains(&lead), "{lead}");
        // Those with many voices take more room.
        assert!(ROOM / (48_000.0 * 4.0 * 66.0) > 2.0);
    }

    #[test]
    fn a_song_that_goes_wrong_ends_and_the_next_one_plays() {
        let song = Arc::new(Song::load(include_bytes!("../testdata/demo4.aon")).unwrap());
        let order = |gain| Order { song: song.clone(), mode: Mode::Original, options: Options::default(), gain };
        let queue: Shared = Arc::new((Mutex::new(Queue { volume: 1.0, volume_now: 1.0, run: 1, ..Queue::default() }), Condvar::new()));
        let (commands, receive) = channel();
        let theirs = queue.clone();
        let worker = std::thread::spawn(move || work(48_000, &receive, &theirs, 0));
        let wait = |what: fn(&Queue) -> bool| (0..5000).any(|_| {
            std::thread::sleep(Duration::from_millis(1));
            what(&lock(&queue))
        });
        commands.send(tell(What::Play(0.0), order(-1.0), 1)).unwrap();
        assert!(wait(|q| q.ended && q.heard.failed));
        assert_eq!(lock(&queue).next(48_000), [0.0; 2]);
        assert!(lock(&queue).heard.finished);
        {
            let mut q = lock(&queue);
            (q.run, q.ended, q.heard) = (2, false, State::default());
        }
        commands.send(tell(What::Play(0.0), order(1.0), 2)).unwrap();
        assert!(wait(|q| q.started && !q.heard.failed));
        // Once it is over, another sound does not wake it.
        lock(&queue).heard.finished = true;
        let had = lock(&queue).ready.len();
        commands.send(tell(What::Change, order(-1.0), 2)).unwrap();
        std::thread::sleep(Duration::from_millis(100));
        assert!(!lock(&queue).heard.failed && lock(&queue).ready.len() >= had);
        drop(commands);
        worker.join().unwrap();
    }

    /// A sound card of our own, listening to `work`.
    #[test]
    fn changing_the_sound_leaves_no_gap_and_keeps_the_place() {
        const RATE: u32 = 48_000;
        let song = Arc::new(Song::load(include_bytes!("../testdata/demo8.aon")).unwrap());
        let order = |mode| Order { song: song.clone(), mode, options: Options::default(), gain: 1.4 };
        let plain_order = order(Mode::Clean);
        let mut plain = Maker::new(&plain_order, RATE, 0.0);
        let mut wanted = Vec::new();
        while wanted.len() < RATE as usize * 4 {
            wanted.extend(plain.next().unwrap().block.frames);
        }

        let queue: Shared = Arc::new((Mutex::new(Queue { volume: 1.0, volume_now: 1.0, run: 1, ..Queue::default() }), Condvar::new()));
        let (commands, receive) = channel();
        let theirs = queue.clone();
        let worker = std::thread::spawn(move || work(RATE, &receive, &theirs, 0));
        commands.send(tell(What::Play(0.0), order(Mode::Clean), 1)).unwrap();
        while !lock(&queue).started {
            std::thread::sleep(Duration::from_millis(1));
        }
        let mut heard = Vec::new();
        while heard.len() < RATE as usize * 3 {
            // To another sound after a second, and back after two.
            if heard.len() == RATE as usize {
                commands.send(tell(What::Change, order(Mode::Original), 1)).unwrap();
            } else if heard.len() == RATE as usize * 2 {
                commands.send(tell(What::Change, order(Mode::Clean), 1)).unwrap();
            }
            // A busy machine may be late, so our card waits for it. But what was waiting is never taken away.
            let mut q = lock(&queue);
            let begun = Instant::now();
            // The same goes for a change it should have made by now.
            let due = [RATE as usize, RATE as usize * 2].iter().filter(|&&sent| heard.len() >= sent + 19_200).count();
            while q.frames - q.at < 4800 || q.spliced < due {
                assert!(q.frames - q.at >= 4000, "only {} frames left", q.frames - q.at);
                assert!(begun.elapsed().as_secs() < 60);
                queue.1.notify_one();
                drop(q);
                std::thread::sleep(Duration::from_millis(1));
                q = lock(&queue);
            }
            heard.extend((0..480).map(|_| q.next(RATE)));
            drop(q);
            queue.1.notify_one();
            std::thread::sleep(Duration::from_millis(8));
        }
        assert_eq!(lock(&queue).heard.gaps, 0);
        assert!(lock(&queue).since <= RATE as usize, "it begins anew with each change");
        let off = |range: std::ops::Range<usize>| range.map(|i| (heard[i][0] - wanted[i][0]).abs()).fold(0.0, f32::max);
        // Untouched before the change, different during it, and exactly back in place after.
        assert!(off(0..47_000) < 1e-6);
        assert!(off(70_000..90_000) > 0.01);
        assert!(off(130_000..140_000) < 0.02, "{}", off(130_000..140_000));
        drop(commands);
        worker.join().unwrap();
    }
}
