//! Sends the game's log, and any panic, to the app's.

use crate::abi::Log;
use std::sync::{Mutex, Once};

static SINK: Mutex<Log> = Mutex::new(None);
static INSTALL: Once = Once::new();

struct Bridge;

fn send(level: log::Level, text: &str) {
    let sink = *SINK.lock().unwrap_or_else(|e| e.into_inner());
    match sink {
        // SAFETY: the app promised a function that reads `len` bytes and may be called from any thread.
        Some(sink) => unsafe { sink(level as u32, text.as_ptr().cast(), text.len() as u32) },
        None => eprintln!("[{level}] {text}"),
    }
}

impl log::Log for Bridge {
    fn enabled(&self, m: &log::Metadata) -> bool {
        // The graphics library has a lot to say below a warning.
        m.level() <= log::Level::Warn || m.target().starts_with("guns")
    }
    fn log(&self, r: &log::Record) {
        if self.enabled(r.metadata()) {
            send(r.level(), &r.args().to_string());
        }
    }
    fn flush(&self) {}
}

/// Safe to call again; the newest sink wins.
pub fn install(sink: Log) {
    *SINK.lock().unwrap_or_else(|e| e.into_inner()) = sink;
    INSTALL.call_once(|| {
        if log::set_logger(&Bridge).is_ok() {
            log::set_max_level(log::LevelFilter::Info);
        }
        std::panic::set_hook(Box::new(|info| send(log::Level::Error, &info.to_string())));
    });
}
