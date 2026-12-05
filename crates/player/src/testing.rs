//! A fake audio output for tests: it records what it is asked to do and reports scripted
//! events, without any sound device.

use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use crate::playback::{AudioOutput, OutputEvent};

/// What the fake output was asked to do, and what it will report.
#[derive(Debug, Default)]
pub struct FakeLog {
    /// Calls such as `start song.wav`, `pause`, `seek 42` (seconds), `stop`.
    pub calls: Vec<String>,
    /// Events reported by `poll_event`, first one first.
    pub events: Vec<OutputEvent>,
    /// The position reported by `position`; `start` resets it.
    pub position: Duration,
    /// The last volume set.
    pub volume: f32,
    /// How many times the output was asked to look for a device again.
    pub reconnects: usize,
    /// Whether a device appears when the output looks again.
    pub device_after_reconnect: bool,
}

/// An [`AudioOutput`] that records calls in a shared [`FakeLog`].
pub struct FakeOutput {
    pub log: Arc<Mutex<FakeLog>>,
    /// What `is_available` answers.
    pub available: bool,
}

impl FakeOutput {
    /// A fake output and a handle on its log.
    pub fn with_log() -> (Self, Arc<Mutex<FakeLog>>) {
        let log = Arc::new(Mutex::new(FakeLog::default()));
        (
            Self {
                log: Arc::clone(&log),
                available: true,
            },
            log,
        )
    }

    fn log(&self) -> MutexGuard<'_, FakeLog> {
        self.log.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn record(&self, call: String) {
        self.log().calls.push(call);
    }
}

impl AudioOutput for FakeOutput {
    fn is_available(&self) -> bool {
        self.available
    }

    fn start(&mut self, path: &Path) {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.record(format!("start {name}"));
        self.log().position = Duration::ZERO;
    }

    fn pause(&mut self) {
        self.record("pause".to_owned());
    }

    fn resume(&mut self) {
        self.record("resume".to_owned());
    }

    fn stop(&mut self) {
        self.record("stop".to_owned());
    }

    fn seek(&mut self, position: Duration) {
        self.record(format!("seek {}", position.as_secs()));
    }

    fn set_volume(&mut self, volume: f32) {
        self.log().volume = volume;
    }

    fn position(&self) -> Duration {
        self.log().position
    }

    fn reconnect(&mut self) {
        let mut log = self.log();
        log.reconnects += 1;
        let appears = log.device_after_reconnect;
        drop(log);
        if appears {
            self.available = true;
        }
    }

    fn poll_event(&mut self) -> Option<OutputEvent> {
        let mut log = self.log();
        if log.events.is_empty() {
            None
        } else {
            Some(log.events.remove(0))
        }
    }
}
