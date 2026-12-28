//! The port behind each user's one daemon socket: a service served **for that user**.

use tddy_rpc::ServiceEntry;

/// A service served on each user's one daemon socket **for that user** (`#agent-tools` 31/32): the
/// host-session service, which answers only sessions registered for the socket's OS user. The
/// roster is the same on every socket; these entries are made per socket.
pub trait UserScopedService: Send + Sync {
    /// The entry to serve on `os_user`'s socket.
    fn entry_for(&self, os_user: &str) -> ServiceEntry;
}
