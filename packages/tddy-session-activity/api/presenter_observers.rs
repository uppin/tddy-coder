//! Starting the presenter observer of a freshly spawned workflow session.

/// Who follows a workflow session's presenter once it is spawned.
pub trait PresenterObservers: Send + Sync {
    /// Start the observer of `session_id`, whose presenter serves on `grpc_port`.
    fn maybe_spawn_presenter_observer(&self, os_user: &str, session_id: &str, grpc_port: u16);
}
