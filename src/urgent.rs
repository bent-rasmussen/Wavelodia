//! Sound has to be ready in time, whatever else the computer is doing.

/// How a thread stands in line for the processor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Urgency(i32);

#[cfg(windows)]
mod system {
    use std::ffi::c_void;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        pub fn GetCurrentThread() -> *mut c_void;
        pub fn GetThreadPriority(thread: *mut c_void) -> i32;
        pub fn SetThreadPriority(thread: *mut c_void, priority: i32) -> i32;
    }
}

#[cfg(target_os = "linux")]
unsafe extern "C" {
    fn setpriority(which: i32, who: u32, nice: i32) -> i32;
}

/// For what may take its time, such as a file that is being made while something plays. On Windows the sound goes before it
/// by itself, but on Linux nothing can be put in front, so the rest has to step back. Threads begun later follow along.
pub fn give_way() {
    #[cfg(target_os = "linux")]
    // SAFETY: this takes numbers alone. 0 and 0 are the thread that calls; if it is refused, all is as it was.
    unsafe {
        setpriority(0, 0, 10);
    }
}

impl Urgency {
    /// For what makes the sound: before ordinary work, but behind what the system itself has to do.
    #[cfg(any(feature = "play", test))]
    pub const SOON: Self = Self(2);
    /// For what hands it to the sound card, which takes next to no time and cannot wait at all.
    #[cfg(feature = "play")]
    pub const NOW: Self = Self(15);

    /// For what nobody waits for: behind ordinary work, such as drawing the window. On Linux see `give_way`.
    pub const LATER: Self = Self(-1);

    /// That of this thread, for others that help it. On Linux they have it by themselves.
    pub fn mine() -> Self {
        #[cfg(windows)]
        // SAFETY: this is about the thread that calls, which is there as long as it does.
        return Self(unsafe { system::GetThreadPriority(system::GetCurrentThread()) });
        #[cfg(not(windows))]
        Self(0)
    }

    /// Gives it to this thread. On Linux only the system's own services may ask for more than others have.
    pub fn take(self) {
        #[cfg(windows)]
        // SAFETY: as above. If it is refused, all is as it was.
        unsafe {
            system::SetThreadPriority(system::GetCurrentThread(), self.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_helps_is_as_urgent() {
        std::thread::spawn(|| {
            let before = Urgency::mine();
            Urgency::SOON.take();
            let mine = Urgency::mine();
            assert_eq!(mine, if cfg!(windows) { Urgency::SOON } else { before });
            std::thread::spawn(move || {
                mine.take();
                assert_eq!(Urgency::mine(), mine);
                Urgency::LATER.take();
                assert_eq!(Urgency::mine() == Urgency::LATER, cfg!(windows));
            }).join().unwrap();
        }).join().unwrap();
    }
}
