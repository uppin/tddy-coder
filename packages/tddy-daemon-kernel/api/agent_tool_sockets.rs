//! The ports of each user's one daemon socket: binding it, and a service served on it **for that
//! user**.

use std::path::{Path, PathBuf};

use tddy_rpc::ServiceEntry;

/// Gives each OS user's sessions the daemon socket they report and call tools over.
pub trait AgentToolSocketBinder: Send + Sync {
    /// The path of `os_user`'s socket, bound and served first when it is not yet. Must run inside
    /// a tokio runtime. Refuses a user no owner-only socket can be given to, naming the setting.
    fn ensure_bound_blocking(&self, os_user: &str, data_dir: &Path) -> anyhow::Result<PathBuf>;
}

/// A service served on each user's one daemon socket **for that user** (`#agent-tools` 31/32): the
/// host-session service, which answers only sessions registered for the socket's OS user. The
/// roster is the same on every socket; these entries are made per socket.
pub trait UserScopedService: Send + Sync {
    /// The entry to serve on `os_user`'s socket.
    fn entry_for(&self, os_user: &str) -> ServiceEntry;
}
