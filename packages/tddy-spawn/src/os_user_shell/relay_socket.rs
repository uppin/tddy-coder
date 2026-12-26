//! The private unix socket a relayed command's streams come back on.

use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

/// The longest socket path both Linux (108) and macOS (104) accept, with room for the NUL.
const MAX_SOCKET_PATH: usize = 100;

/// A listening socket only this process may hand the supervisor, removed with itself.
pub(super) struct RelaySocket {
    pub(super) listener: tokio::net::UnixListener,
    pub(super) path: PathBuf,
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
}

impl Drop for RelaySocket {
    fn drop(&mut self) {
        // The socket is bound on the real disk by `tokio` below, so the port handed to the shell
        // must be the disk the socket is bound on — never a memory one.
        let _ = self.fs.remove_file(&self.path);
    }
}

/// Bind a private relay socket for the supervisor to connect to: in a directory this process
/// owns, owner-only, as `coding_agent_relay` binds the daemon's coding-agent relays. The daemon's
/// own relay directory is what its wiring passes there; until the key loader is wired through it,
/// one is made under the temp directory.
///
/// TODO(agent-key-loader): take the directory from the daemon's wiring (the
/// `RelayEndpoint::socket_dir` the coding-agent relays are given) rather than a per-process temp
/// one.
pub(super) fn bind_private_relay_socket(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
) -> io::Result<RelaySocket> {
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!("tddy-relay-{}", std::process::id()));
    fs.create_dir_all_with_mode(&dir, 0o700)?;
    let path = dir.join(format!(
        "r{}-{}.sock",
        std::process::id(),
        SEQUENCE.fetch_add(1, Ordering::Relaxed)
    ));
    if path.as_os_str().len() > MAX_SOCKET_PATH {
        return Err(io::Error::other(
            "the relay socket path is longer than a unix socket path may be",
        ));
    }
    Ok(RelaySocket {
        listener: tokio::net::UnixListener::bind(&path)?,
        path,
        fs: std::sync::Arc::clone(fs),
    })
}
