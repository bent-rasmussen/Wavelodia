//! Writes down what the program is to know the next time.
use std::sync::{Arc, Mutex};
use wavelodia::preset;

/// Away from the window, which must not wait for a disk.
pub struct Keeper {
    name: &'static str,
    kept: Option<String>,
    waiting: Arc<Mutex<Option<String>>>,
    writing: Arc<Mutex<()>>,
}

impl Keeper {
    pub fn new(name: &'static str) -> Self {
        Self { name, kept: None, waiting: Arc::default(), writing: Arc::default() }
    }

    /// At once, for there may be no later.
    pub fn keep_now(&mut self, text: String) {
        if let Ok(mut w) = self.waiting.lock() {
            *w = None;
        }
        let _turn = self.writing.lock();
        preset::keep(self.name, &text).ok();
        self.kept = Some(text);
    }

    pub fn keep(&mut self, text: String) {
        if self.kept.as_ref() == Some(&text) {
            return;
        }
        if let Ok(mut w) = self.waiting.lock() {
            *w = Some(text.clone());
        }
        self.kept = Some(text);
        let (name, waiting, writing) = (self.name, self.waiting.clone(), self.writing.clone());
        std::thread::spawn(move || {
            // One at a time, and always the newest.
            let _turn = writing.lock();
            let text = waiting.lock().ok().and_then(|mut w| w.take());
            // It is no loss worth a message if this cannot be written.
            text.map(|t| preset::keep(name, &t));
        });
    }
}
