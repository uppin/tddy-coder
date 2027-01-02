use std::sync::{Arc, Mutex};

use tddy_task_api::api::TaskStatus;
use tddy_task_terminal::TerminalCapture;
use tokio::sync::watch;

/// A running terminal of a session, as its starter watches it.
pub trait SessionTerminal: Send + Sync {
    /// The PID of the spawned process.
    fn pid(&self) -> u32;
    /// Becomes `true`, and its sender drops, once the terminal has ended.
    fn ended(&self) -> watch::Receiver<bool>;
    /// How the process ended, once it has.
    fn task_status(&self) -> TaskStatus;
    /// The rolling capture of what the terminal printed.
    fn capture(&self) -> Arc<Mutex<TerminalCapture>>;
}
