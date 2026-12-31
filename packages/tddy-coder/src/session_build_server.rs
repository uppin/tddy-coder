//! The port over the build server a session's room participant serves, implemented by the binary's
//! wiring.

use std::path::PathBuf;

/// The session a build server answers for.
pub struct BuildServerSession {
    pub session_dir: PathBuf,
    pub repo_root: PathBuf,
    pub tddy_data_dir: PathBuf,
}

/// Makes the build server a session's room participant serves.
pub trait SessionBuildServer: Send + Sync {
    /// The service entry to mount for `session`.
    fn service_entry(&self, session: BuildServerSession) -> tddy_rpc::ServiceEntry;
}
