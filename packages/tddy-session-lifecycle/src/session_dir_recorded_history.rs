//! The daemon's recordings of its sessions' agent terminals, read from the session directory.
//!
//! A session's `main` terminal is recorded at `<tddy_data_dir>/sessions/<id>/terminals/main.capture`
//! (see [`MAIN_CAPTURE_RECORDING`]). That file is what a stopped session's history is served from,
//! by this daemon or by a later one over the same data dir. No other terminal is recorded.

use std::path::PathBuf;

use async_trait::async_trait;
use tddy_task_terminal::CaptureRecording;
use tddy_terminal_rpc::bridge::MAIN_TERMINAL_ID;
use tddy_terminal_rpc::RecordedTerminalHistory;

// Defined beside the recorder that writes the file, and re-exported for the readers.
pub use tddy_cli_sessions::cli_session_manager::{
    main_capture_recording_path, MAIN_CAPTURE_RECORDING,
};

/// [`RecordedTerminalHistory`] over this daemon's session directories.
pub struct SessionDirRecordedHistory {
    tddy_data_dir: PathBuf,
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
}

impl SessionDirRecordedHistory {
    #[must_use]
    pub fn new(tddy_data_dir: PathBuf, fs: std::sync::Arc<dyn tddy_fs_contract::Fs>) -> Self {
        SessionDirRecordedHistory { tddy_data_dir, fs }
    }
}

#[async_trait]
impl RecordedTerminalHistory for SessionDirRecordedHistory {
    /// The recording of the session's `main` terminal. No other terminal is recorded, and a `main`
    /// with no recording yet has none.
    ///
    /// A recording that is present but cannot be read answers `None` too, because the port cannot
    /// carry the reason; the log is where that reason is kept.
    async fn recorded(
        &self,
        _os_user: &str,
        session_id: &str,
        terminal_id: &str,
    ) -> Option<CaptureRecording> {
        if terminal_id != MAIN_TERMINAL_ID {
            return None;
        }
        let path = main_capture_recording_path(&self.tddy_data_dir, session_id);
        match CaptureRecording::read_on(&*self.fs, &path) {
            Ok(recording) => Some(recording),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => {
                log::warn!(
                    "the main terminal's recording at {} cannot be read, so its history is not served: {error}",
                    path.display()
                );
                None
            }
        }
    }
}
