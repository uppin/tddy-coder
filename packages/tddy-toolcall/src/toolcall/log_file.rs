//! The toolcall listener's debug log: the file it appends to and the filesystem that holds it.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tddy_fs_contract::Fs;

/// The log file and the filesystem it is appended to, once [`set_toolcall_log_dir`] named them.
static TOOLCALL_LOG: Mutex<Option<(Arc<dyn Fs>, PathBuf)>> = Mutex::new(None);

pub(super) fn toolcall_log(msg: &str) {
    let (fs, path) = match TOOLCALL_LOG.lock().ok().and_then(|g| g.clone()) {
        Some(target) => target,
        None => return,
    };
    let now = chrono::Local::now().format("%H:%M:%S%.3f");
    let line = format!("{} {}\n", now, msg);
    let _ = fs.append(&path, line.as_bytes());
}

/// Set the log file path for toolcall debug logging.
pub fn set_toolcall_log_dir(fs: Arc<dyn Fs>, log_dir: &std::path::Path) {
    let _ = fs.create_dir_all(log_dir);
    let path = log_dir.join("toolcall.log");
    if let Ok(mut guard) = TOOLCALL_LOG.lock() {
        *guard = Some((fs, path));
    }
}
