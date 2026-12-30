//! One kind of host a daemon derives, and the ids of the hosts it derives.

use async_trait::async_trait;

pub use tddy_service_interface::proto::host::{DerivedHost, DerivedHostKind};

/// The segment of a derived host's id that names its kind, e.g. `ssh` in `daemon-a/ssh/buildbox`.
///
/// `None` for [`DerivedHostKind::Unspecified`]: a host of no kind has no id.
#[must_use]
pub fn kind_segment(kind: DerivedHostKind) -> Option<&'static str> {
    match kind {
        DerivedHostKind::Ssh => Some("ssh"),
        DerivedHostKind::Unspecified => None,
        DerivedHostKind::Coder => Some("coder"),
        DerivedHostKind::Vm => Some("vm"),
    }
}

/// The id of the SSH host `alias` reached from the daemon `parent_instance_id`:
/// `<parent_instance_id>/ssh/<alias>`.
///
/// `parent_instance_id` is the parent as `KnownHostEntry.routing_instance_id` names it — the
/// value per-host RPCs are keyed on — so the id's first segment addresses the daemon that
/// reaches the host.
#[must_use]
pub fn ssh_derived_host_id(parent_instance_id: &str, alias: &str) -> String {
    format!("{parent_instance_id}/ssh/{alias}")
}

/// One kind of host a daemon derives: where they are listed from, and what kind they are.
#[async_trait]
pub trait DerivedHostSource: Send + Sync {
    /// The kind every host of this source is.
    fn kind(&self) -> DerivedHostKind;

    /// The hosts `os_user` can reach from this daemon, in the source's own order, each with its
    /// id, its label, its parent and the target that starts a session on it.
    ///
    /// `Ok` and empty is a user who reaches none. `Err` is a source that could not be read, with
    /// the reason an operator is shown.
    async fn list(&self, os_user: &str) -> Result<Vec<DerivedHost>, String>;
}
