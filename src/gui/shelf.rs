//! Memory for the window. For each picture egui needs some large pieces of memory and gives them back right after. Windows then takes them
//! away, and has to clear them when they are asked for again a moment later: that took several times as long as to work out what goes into
//! them. Here a few of them are kept until the next picture. All smaller ones go to the system as before.
use std::alloc::{GlobalAlloc, Layout, System};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicPtr, Ordering::*};

/// From this size on they are kept, and up to that.
const LEAST: usize = 1 << LOW;
const MOST: usize = 1 << HIGH;
const LOW: u32 = 14;
const HIGH: u32 = 21;
/// Each size and the double have so many steps from one to the other.
const STEPS: usize = 4;
const SIZES: usize = (HIGH - LOW) as usize * STEPS + 1;
/// At most so many of each size are kept.
const EACH: usize = 6;

pub struct Shelf([[AtomicPtr<u8>; EACH]; SIZES]);

/// Which place on the shelf, and how large the pieces there are.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Size {
    place: usize,
    bytes: usize,
}

/// Nothing for what is not kept.
fn size(l: Layout) -> Option<Size> {
    let n = l.size();
    if !(LEAST..=MOST).contains(&n) || l.align() > 16 {
        return None;
    }
    let octave = (n - 1).max(LEAST).ilog2();
    let step = (1 << octave) / STEPS;
    let steps = n.div_ceil(step);
    Some(Size { place: (octave - LOW) as usize * STEPS + steps - STEPS, bytes: steps * step })
}

impl Size {
    /// So many of these are kept. Of the large ones one picture needs one or two, and they would take up too much. Even with all places
    /// taken it is no more than 25 MB.
    fn most(self) -> usize {
        match self.bytes >> 18 {
            0 => EACH,
            1..4 => 2,
            _ => 1,
        }
    }

    fn whole(self) -> Layout {
        Layout::from_size_align(self.bytes, 16).unwrap_or(Layout::new::<u128>())
    }
}

impl Shelf {
    pub const fn new() -> Self {
        Self([const { [const { AtomicPtr::new(null_mut()) }; EACH] }; SIZES])
    }

    fn take(&self, s: Size) -> Option<*mut u8> {
        // Whoever takes it out has it alone.
        self.0[s.place].iter().filter(|p| !p.load(Relaxed).is_null()).map(|p| p.swap(null_mut(), Acquire)).find(|p| !p.is_null())
    }

    /// False if there is no room for it.
    fn put(&self, s: Size, piece: *mut u8) -> bool {
        self.0[s.place][..s.most()].iter().any(|p| p.load(Relaxed).is_null() && p.compare_exchange(null_mut(), piece, Release, Relaxed).is_ok())
    }
}

// SAFETY: every piece comes from the system. One of a size that is kept is always asked for, and given back, with the whole size of its
// place, which follows from the layout alone. What lies on the shelf belongs to nobody, and is taken by one thread only.
unsafe impl GlobalAlloc for Shelf {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        match size(l) {
            Some(s) => self.take(s).unwrap_or_else(|| unsafe { System.alloc(s.whole()) }),
            None => unsafe { System.alloc(l) },
        }
    }

    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        let Some(s) = size(l) else { return unsafe { System.alloc_zeroed(l) } };
        match self.take(s) {
            Some(p) => {
                unsafe { p.write_bytes(0, l.size()) };
                p
            }
            None => unsafe { System.alloc_zeroed(s.whole()) },
        }
    }

    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        match size(l) {
            Some(s) if self.put(s, p) => {}
            Some(s) => unsafe { System.dealloc(p, s.whole()) },
            None => unsafe { System.dealloc(p, l) },
        }
    }

    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        let Ok(new) = Layout::from_size_align(n, l.align()) else { return null_mut() };
        match (size(l), size(new)) {
            (None, None) => unsafe { System.realloc(p, l, n) },
            // There is room for it where it is.
            (a, b) if a == b => p,
            _ => unsafe {
                let to = self.alloc(new);
                if !to.is_null() {
                    to.copy_from_nonoverlapping(p, l.size().min(n));
                    self.dealloc(p, l);
                }
                to
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_piece_is_as_large_as_what_was_asked_for() {
        let of = |n| size(Layout::from_size_align(n, 8).unwrap());
        assert_eq!((of(LEAST - 1), of(MOST + 1)), (None, None));
        let mut before = Size { place: 0, bytes: LEAST };
        for n in (LEAST..=MOST).step_by(16) {
            let s = of(n).unwrap();
            assert!(s.bytes >= n && s.bytes < n + n / 3 + 16 && s.place < SIZES, "{n}: {s:?}");
            assert!(s == before || s.place == before.place + 1 && s.bytes > before.bytes, "{n}: {before:?} {s:?}");
            before = s;
        }
        assert_eq!(before.place, SIZES - 1);
        let all: usize = (LEAST..=MOST).step_by(LEAST / STEPS).filter_map(of).fold(vec![], |mut v: Vec<Size>, s| {
            v.extend(Some(s).filter(|s| v.last() != Some(s)));
            v
        }).iter().map(|s| s.bytes * s.most()).sum();
        assert!(all < 25 << 20, "{all}");
    }

    #[test]
    fn nobody_gets_what_somebody_else_has() {
        static SHELF: Shelf = Shelf::new();
        std::thread::scope(|threads| for t in 1..=8usize {
            threads.spawn(move || {
                let mut dice = t;
                let mut mine: Vec<(*mut u8, Layout, u8)> = Vec::new();
                let whole = |(p, l, mark): (*mut u8, Layout, u8)| unsafe { std::slice::from_raw_parts(p, l.size()) }.iter().step_by(97).all(|b| *b == mark);
                for _ in 0..4000 {
                    dice = dice.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
                    let (n, what, mark) = (1000 + (dice >> 40) % 90_000, (dice >> 33) % 4, (dice >> 25) as u8);
                    let l = Layout::from_size_align(n, 8).unwrap();
                    let old = if mine.len() > 5 || what == 0 { mine.pop() } else { None };
                    let p = match old {
                        Some(o) if what > 1 => {
                            assert!(whole(o));
                            let p = unsafe { SHELF.realloc(o.0, o.1, n) };
                            assert!(whole((p, Layout::from_size_align(n.min(o.1.size()), 8).unwrap(), o.2)));
                            p
                        }
                        old => {
                            if let Some(o) = old {
                                assert!(whole(o));
                                unsafe { SHELF.dealloc(o.0, o.1) };
                            }
                            let p = unsafe { if what == 1 { SHELF.alloc_zeroed(l) } else { SHELF.alloc(l) } };
                            assert!(!p.is_null() && (what != 1 || whole((p, l, 0))));
                            p
                        }
                    };
                    unsafe { p.write_bytes(mark, n) };
                    mine.push((p, l, mark));
                }
                mine.into_iter().for_each(|m| unsafe { SHELF.dealloc(m.0, m.1) });
            });
        });
        // What was given back is there for the next.
        assert!(SHELF.0.iter().flatten().any(|p| !p.load(Relaxed).is_null()));
    }
}
