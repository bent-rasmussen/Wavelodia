//! Threads that help with a sound that has to be ready in time. They stay, for one that is new has to get in line behind
//! everything else on a busy computer before it can do anything, fifty times a second.
use crate::urgent::Urgency;
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, mpsc::channel};

type Work = Box<dyn FnOnce() + Send>;

#[derive(Default)]
struct Line {
    waiting: VecDeque<Work>,
    closed: bool,
}

pub struct Hands(Arc<(Mutex<Line>, Condvar)>);

fn lock(line: &Mutex<Line>) -> MutexGuard<'_, Line> {
    line.lock().unwrap_or_else(|e| e.into_inner())
}

impl Hands {
    /// They are as urgent as the thread that asks for them.
    pub fn new(count: usize) -> Self {
        let line: Arc<(Mutex<Line>, Condvar)> = Arc::default();
        let urgency = Urgency::mine();
        for _ in 0..count {
            let line = line.clone();
            // With fewer of them it takes longer, and that is all.
            std::thread::Builder::new().spawn(move || {
                urgency.take();
                loop {
                    let mut l = lock(&line.0);
                    let work = loop {
                        if let Some(w) = l.waiting.pop_front() {
                            break w;
                        }
                        if l.closed {
                            return;
                        }
                        l = line.1.wait(l).unwrap_or_else(|e| e.into_inner());
                    };
                    drop(l);
                    work();
                }
            }).ok();
        }
        Self(line)
    }

    /// Does all of these, and returns what came of them in the same order. Fails as they do.
    pub fn share<T: Send + 'static>(&self, all: Vec<impl FnOnce() -> T + Send + 'static>) -> Vec<T> {
        let mut out: Vec<Option<T>> = all.iter().map(|_| None).collect();
        let (send, done) = channel();
        lock(&self.0.0).waiting.extend(all.into_iter().enumerate().map(|(n, job)| {
            let send = send.clone();
            Box::new(move || _ = send.send((n, crate::guarded(job)))) as Work
        }));
        drop(send);
        self.0.1.notify_all();
        // We take from the line as well, so nothing in it ever waits for somebody who is late.
        loop {
            let next = lock(&self.0.0).waiting.pop_front();
            let Some(work) = next else { break };
            work();
        }
        for (n, result) in done {
            out[n] = Some(result.expect("a helper failed"));
        }
        out.into_iter().flatten().collect()
    }
}

impl Drop for Hands {
    fn drop(&mut self) {
        lock(&self.0.0).closed = true;
        self.0.1.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_is_done_in_order_however_many_help() {
        for count in [0, 1, 5] {
            let hands = Hands::new(count);
            for round in 0..200 {
                let jobs: Vec<_> = (0..round % 9).map(|n| move || n * round).collect();
                assert_eq!(hands.share(jobs), (0..round % 9).map(|n| n * round).collect::<Vec<_>>());
            }
            // One that fails is heard of, and the next ones are done all the same.
            let failing: Vec<_> = (0..6).map(|n| move || assert!(n != 3, "a mistake on purpose")).collect();
            assert!(crate::guarded(|| hands.share(failing)).is_err());
            assert_eq!(hands.share(vec![|| 7]), [7]);
        }
    }

    #[test]
    fn they_leave_with_their_owner() {
        let hands = Hands::new(3);
        let line = Arc::downgrade(&hands.0);
        drop(hands);
        assert!((0..5000).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(1));
            line.strong_count() == 0
        }));
    }
}
